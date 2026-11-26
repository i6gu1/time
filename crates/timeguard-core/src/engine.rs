use crate::db::{Database, FolderInfo, SnapshotEntry, ThreatEntry};
use crate::guard::{Guard, GuardConfig};
use crate::vault::{self, Vault};
use crate::watcher::{self, ChangeKind, WatchEvent, WatcherHandle};
use crate::{lock, now_ms};
use anyhow::{anyhow, bail, Context, Result};
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;
use tokio::sync::mpsc;

const SETTING_SALT: &str = "vault_salt";
const SETTING_CHECK: &str = "vault_check";
const SETTING_PASSWORD_SET_AT: &str = "vault_password_set_at";

#[derive(Debug, Clone)]
pub struct EngineConfig {
    pub data_dir: PathBuf,
    /// Debounce before reading a file (Word saves several times in a row).
    pub debounce: Duration,
    /// Files per second that count as an attack.
    pub max_files_per_second: usize,
    /// Files larger than this are skipped to keep the guard light.
    pub max_file_bytes: u64,
}

impl EngineConfig {
    pub fn new(data_dir: impl Into<PathBuf>) -> Self {
        Self {
            data_dir: data_dir.into(),
            debounce: Duration::from_millis(500),
            max_files_per_second: 10,
            max_file_bytes: 64 * 1024 * 1024,
        }
    }

    pub fn vault_dir(&self) -> PathBuf {
        self.data_dir.join("vault")
    }

    pub fn database_path(&self) -> PathBuf {
        self.data_dir.join("timeguard.db")
    }

    pub fn logs_dir(&self) -> PathBuf {
        self.data_dir.join("logs")
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct VaultStatus {
    pub initialized: bool,
    pub unlocked: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct EngineStatus {
    pub initialized: bool,
    pub unlocked: bool,
    pub running: bool,
    pub emergency: bool,
    pub folders: i64,
    pub snapshots: i64,
    pub threats: i64,
    pub vault_bytes: u64,
    pub session_snapshots: u64,
    pub data_dir: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct RestoreResult {
    pub path: String,
    pub size: i64,
    pub created_at: i64,
}

struct Inner {
    config: EngineConfig,
    db: Database,
    vault: Vault,
    key: Mutex<Option<[u8; 32]>>,
    guard: Mutex<Guard>,
    watcher: Mutex<Option<WatcherHandle>>,
    worker: Mutex<Option<JoinHandle<()>>>,
    running: AtomicBool,
    emergency: AtomicBool,
    session_snapshots: AtomicU64,
    /// Cached size of the vault objects, refreshed when new data is written.
    vault_bytes: AtomicU64,
}

/// The TimeGuard engine. Cheap to clone: all state lives behind an `Arc`.
#[derive(Clone)]
pub struct Engine {
    inner: Arc<Inner>,
}

impl Engine {
    pub fn new(config: EngineConfig) -> Result<Self> {
        fs::create_dir_all(&config.data_dir).with_context(|| {
            format!(
                "cannot create the TimeGuard data folder {}",
                config.data_dir.display()
            )
        })?;
        fs::create_dir_all(config.logs_dir())?;

        let db = Database::open(&config.database_path())?;
        let vault = Vault::new(config.vault_dir())?;
        let vault_bytes = vault.total_size();

        Ok(Self {
            inner: Arc::new(Inner {
                db,
                vault,
                config: config.clone(),
                key: Mutex::new(None),
                guard: Mutex::new(Guard::new(GuardConfig {
                    max_files_per_second: config.max_files_per_second,
                    ..GuardConfig::default()
                })),
                watcher: Mutex::new(None),
                worker: Mutex::new(None),
                running: AtomicBool::new(false),
                emergency: AtomicBool::new(false),
                session_snapshots: AtomicU64::new(0),
                vault_bytes: AtomicU64::new(vault_bytes),
            }),
        })
    }

    pub fn data_dir(&self) -> &Path {
        &self.inner.config.data_dir
    }

    // ---------------------------------------------------------------- vault

    pub fn is_initialized(&self) -> Result<bool> {
        Ok(self.inner.db.get_setting(SETTING_SALT)?.is_some())
    }

    pub fn vault_status(&self) -> Result<VaultStatus> {
        Ok(VaultStatus {
            initialized: self.is_initialized()?,
            unlocked: lock(&self.inner.key)?.is_some(),
        })
    }

    /// Creates the master password and unlocks the vault.
    pub fn initialize_vault(&self, password: &str) -> Result<()> {
        if self.is_initialized()? {
            bail!("the vault already has a password; unlock it instead");
        }
        if password.chars().count() < vault::MIN_PASSWORD_LEN {
            bail!(
                "the password must contain at least {} characters",
                vault::MIN_PASSWORD_LEN
            );
        }

        let salt = vault::create_salt();
        let key = vault::derive_key(password, &salt)?;
        let check = vault::check_value(&key)?;

        self.inner
            .db
            .set_setting(SETTING_SALT, &vault::encode_salt(&salt))?;
        self.inner.db.set_setting(SETTING_CHECK, &check)?;
        self.inner
            .db
            .set_setting(SETTING_PASSWORD_SET_AT, &now_ms().to_string())?;

        *lock(&self.inner.key)? = Some(key);
        self.inner.log("vault created and unlocked");
        Ok(())
    }

    pub fn unlock_vault(&self, password: &str) -> Result<()> {
        let salt = self
            .inner
            .db
            .get_setting(SETTING_SALT)?
            .ok_or_else(|| anyhow!("the vault has not been set up yet"))?;
        let check = self
            .inner
            .db
            .get_setting(SETTING_CHECK)?
            .ok_or_else(|| anyhow!("the vault is missing its verification data"))?;

        let salt = vault::decode_salt(&salt)?;
        let key = vault::derive_key(password, &salt)?;
        if !vault::verify_check(&key, &check) {
            self.inner.log("failed unlock attempt: wrong password");
            bail!("wrong password");
        }

        *lock(&self.inner.key)? = Some(key);
        self.inner.log("vault unlocked");
        Ok(())
    }

    pub fn lock_vault(&self) -> Result<()> {
        self.stop()?;
        *lock(&self.inner.key)? = None;
        self.inner.log("vault locked");
        Ok(())
    }

    // -------------------------------------------------------------- folders

    pub fn list_folders(&self) -> Result<Vec<FolderInfo>> {
        self.inner.db.list_folders()
    }

    pub fn add_folder(&self, raw_path: &str) -> Result<FolderInfo> {
        let path = self.validate_folder(raw_path)?;
        let folder = self.inner.db.add_folder(&display_path(&path))?;
        self.inner
            .log(&format!("monitoring folder {}", folder.path));
        self.restart_if_running()?;
        Ok(folder)
    }

    pub fn remove_folder(&self, id: i64) -> Result<()> {
        self.inner.db.remove_folder(id)?;
        self.inner.log(&format!("removed folder #{id}"));
        self.restart_if_running()?;
        Ok(())
    }

    fn restart_if_running(&self) -> Result<()> {
        if self.inner.running.load(Ordering::SeqCst) {
            self.stop()?;
            self.start()?;
        }
        Ok(())
    }

    fn validate_folder(&self, raw_path: &str) -> Result<PathBuf> {
        let trimmed = raw_path.trim();
        if trimmed.is_empty() {
            bail!("choose a folder first");
        }
        let path = fs::canonicalize(trimmed)
            .with_context(|| format!("this folder does not exist: {trimmed}"))?;
        if !path.is_dir() {
            bail!("the selected path is not a folder");
        }
        if path.parent().is_none() {
            bail!("monitoring an entire drive is not allowed; pick a folder such as Documents or Desktop");
        }

        let vault_root = fs::canonicalize(self.inner.vault.root())
            .unwrap_or_else(|_| self.inner.vault.root().to_path_buf());
        if path.starts_with(&vault_root) || vault_root.starts_with(&path) {
            bail!(
                "the vault folder cannot be monitored (this would create an infinite backup loop)"
            );
        }

        let normalized = path
            .to_string_lossy()
            .replace('/', "\\")
            .to_ascii_lowercase();
        let system_component = normalized
            .split('\\')
            .any(|part| matches!(part, "windows" | "appdata" | "system volume information"));
        if system_component {
            bail!("system folders such as Windows and AppData are not monitored; choose Documents, Desktop or a project folder");
        }

        Ok(path)
    }

    // ----------------------------------------------------------- monitoring

    pub fn start(&self) -> Result<()> {
        if self.inner.running.load(Ordering::SeqCst) {
            return Ok(());
        }
        if lock(&self.inner.key)?.is_none() {
            bail!("unlock the vault before starting the guard");
        }

        let folders = self.inner.db.list_folders()?;
        if folders.is_empty() {
            bail!("add at least one folder to monitor");
        }

        let mut paths = Vec::new();
        for folder in &folders {
            let path = PathBuf::from(&folder.path);
            if path.is_dir() {
                paths.push(path);
            } else {
                self.inner
                    .log(&format!("folder no longer exists: {}", folder.path));
            }
        }
        if paths.is_empty() {
            bail!("none of the monitored folders exist anymore");
        }

        let (sender, mut receiver) = mpsc::unbounded_channel::<WatchEvent>();
        let handle = watcher::start(
            &paths,
            self.inner.vault.root(),
            self.inner.config.debounce,
            sender,
        )?;
        *lock(&self.inner.watcher)? = Some(handle);

        lock(&self.inner.guard)?.reset();
        self.inner.emergency.store(false, Ordering::SeqCst);
        self.inner.running.store(true, Ordering::SeqCst);

        let inner = Arc::clone(&self.inner);
        let worker = std::thread::Builder::new()
            .name("timeguard-guard".into())
            .spawn(move || {
                while let Some(event) = receiver.blocking_recv() {
                    if let Err(err) = inner.on_event(&event) {
                        inner.log(&format!("cannot process {}: {err:#}", event.path.display()));
                    }
                }
            })
            .context("cannot start the guard worker thread")?;
        *lock(&self.inner.worker)? = Some(worker);

        self.inner.log("guard started");
        Ok(())
    }

    pub fn stop(&self) -> Result<()> {
        self.inner.running.store(false, Ordering::SeqCst);

        // Dropping the watcher stops the watcher thread and closes the channel,
        // which lets the worker thread finish.
        let handle = lock(&self.inner.watcher)?.take();
        drop(handle);

        let worker = lock(&self.inner.worker)?.take();
        if let Some(worker) = worker {
            let _ = worker.join();
        }

        self.inner.log("guard stopped");
        Ok(())
    }

    pub fn clear_emergency(&self) -> Result<()> {
        lock(&self.inner.guard)?.clear_emergency();
        self.inner.emergency.store(false, Ordering::SeqCst);
        self.inner.log("emergency mode cleared by the user");
        Ok(())
    }

    // ---------------------------------------------------------------- views

    pub fn status(&self) -> Result<EngineStatus> {
        Ok(EngineStatus {
            initialized: self.is_initialized()?,
            unlocked: lock(&self.inner.key)?.is_some(),
            running: self.inner.running.load(Ordering::SeqCst),
            emergency: self.inner.emergency.load(Ordering::SeqCst),
            folders: self.inner.db.list_folders()?.len() as i64,
            snapshots: self.inner.db.snapshot_count()?,
            threats: self.inner.db.threat_count()?,
            vault_bytes: self.inner.vault_bytes.load(Ordering::Relaxed),
            session_snapshots: self.inner.session_snapshots.load(Ordering::SeqCst),
            data_dir: display_path(&self.inner.config.data_dir),
        })
    }

    pub fn list_snapshots(&self, limit: i64, filter: &str) -> Result<Vec<SnapshotEntry>> {
        let limit = limit.clamp(1, 2000);
        self.inner.db.list_snapshots(limit, filter)
    }

    pub fn list_threats(&self, limit: i64) -> Result<Vec<ThreatEntry>> {
        self.inner.db.list_threats(limit.clamp(1, 500))
    }

    // --------------------------------------------------------------- restore

    /// Restores a snapshot over the original file (asks for the vault key).
    pub fn restore_snapshot(&self, id: i64) -> Result<RestoreResult> {
        let key = lock(&self.inner.key)?
            .as_ref()
            .copied()
            .ok_or_else(|| anyhow!("unlock the vault first"))?;

        let snapshot = self
            .inner
            .db
            .snapshot(id)?
            .ok_or_else(|| anyhow!("this snapshot no longer exists"))?;

        let data = self.inner.vault.load(&key, &snapshot.object_name)?;
        let target = PathBuf::from(&snapshot.file_path);
        let parent = target
            .parent()
            .ok_or_else(|| anyhow!("cannot restore into a drive root"))?;
        fs::create_dir_all(parent)
            .with_context(|| format!("cannot create {}", parent.display()))?;

        let tmp = parent.join(format!(".timeguard-restore-{id}.tmp"));
        fs::write(&tmp, &data).with_context(|| format!("cannot write {}", tmp.display()))?;
        if target.exists() {
            fs::copy(&tmp, &target)
                .with_context(|| format!("cannot overwrite {}", target.display()))?;
            let _ = fs::remove_file(&tmp);
        } else {
            fs::rename(&tmp, &target)
                .with_context(|| format!("cannot restore {}", target.display()))?;
        }

        self.inner.log(&format!(
            "restored snapshot #{} of {} ({} bytes)",
            snapshot.id,
            target.display(),
            data.len()
        ));

        Ok(RestoreResult {
            path: display_path(&target),
            size: data.len() as i64,
            created_at: snapshot.created_at,
        })
    }
}

impl Inner {
    fn log(&self, message: &str) {
        let line = format!("[{}] {}\n", now_ms(), message);
        let path = self.config.logs_dir().join("timeguard.log");
        if let Ok(mut file) = fs::OpenOptions::new().create(true).append(true).open(path) {
            use std::io::Write;
            let _ = file.write_all(line.as_bytes());
        }
    }

    fn on_event(&self, event: &WatchEvent) -> Result<()> {
        if !self.running.load(Ordering::SeqCst) || event.kind == ChangeKind::Removed {
            return Ok(());
        }
        if self.emergency.load(Ordering::SeqCst) {
            return Ok(());
        }

        let data = match read_stable_file(&event.path, self.config.max_file_bytes)? {
            Some(data) => data,
            None => return Ok(()),
        };

        // Behavioural analysis happens before anything is written to the vault.
        if let Some(signal) = lock(&self.guard)?.observe(&event.path, &data) {
            self.emergency.store(true, Ordering::SeqCst);
            self.db.record_threat(
                "ransomware-burst",
                &signal.detail,
                signal.files_modified as i64,
            )?;
            self.log(&format!(
                "EMERGENCY: possible ransomware detected ({} files, avg entropy {:.2}); snapshots paused",
                signal.files_modified, signal.average_entropy
            ));
            return Ok(());
        }

        let key = match *lock(&self.key)? {
            Some(key) => key,
            None => return Ok(()),
        };

        let file_path = match fs::canonicalize(&event.path) {
            Ok(path) => display_path(&path),
            Err(_) => display_path(&event.path),
        };
        let content_hash = vault::hash_bytes(&data);
        if let Some((previous_hash, _)) = self.db.latest_snapshot(&file_path)? {
            if previous_hash == content_hash {
                return Ok(());
            }
        }

        let stored = self.vault.store(&key, &data)?;
        if stored.bytes_written > 0 {
            self.vault_bytes
                .fetch_add(stored.bytes_written, Ordering::Relaxed);
        }
        let file_name = event
            .path
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_else(|| file_path.clone());
        let entropy = crate::guard::shannon_entropy(&data);

        self.db.insert_snapshot(
            &file_path,
            &file_name,
            data.len() as i64,
            &stored.content_hash,
            &stored.object_name,
            entropy,
        )?;

        self.session_snapshots.fetch_add(1, Ordering::SeqCst);
        let total = self.session_snapshots.load(Ordering::SeqCst);
        if total <= 5 || total % 50 == 0 {
            self.log(&format!(
                "saved {} ({} bytes, version {}) - {} snapshots this session",
                file_name,
                data.len(),
                content_hash.get(..8).unwrap_or(&content_hash),
                total
            ));
        }

        Ok(())
    }
}

/// Reads a file with retries: a writer may hold it for a few milliseconds.
/// Returns `None` for folders, empty files and files above the size limit.
fn read_stable_file(path: &Path, max_bytes: u64) -> Result<Option<Vec<u8>>> {
    let mut last_error: Option<String> = None;

    for attempt in 0..3u64 {
        match fs::metadata(path) {
            Ok(metadata) => {
                if !metadata.is_file() || metadata.len() == 0 {
                    return Ok(None);
                }
                if metadata.len() > max_bytes {
                    return Ok(None);
                }
            }
            Err(err) => {
                last_error = Some(err.to_string());
                std::thread::sleep(Duration::from_millis(40 + attempt * 40));
                continue;
            }
        }

        match fs::read(path) {
            Ok(data) => return Ok(Some(data)),
            Err(err) => {
                last_error = Some(err.to_string());
                std::thread::sleep(Duration::from_millis(40 + attempt * 40));
            }
        }
    }

    Err(anyhow!(
        "file stayed locked by another program: {}",
        last_error.unwrap_or_default()
    ))
}

fn display_path(path: &Path) -> String {
    let text = path.to_string_lossy().to_string();
    if cfg!(windows) {
        if let Some(stripped) = text.strip_prefix("\\\\?\\") {
            return stripped.to_string();
        }
    }
    text
}
