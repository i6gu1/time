use anyhow::{Context, Result};
use notify_debouncer_mini::notify::{RecommendedWatcher, RecursiveMode};
use notify_debouncer_mini::{new_debouncer, DebounceEventResult, Debouncer};
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio::sync::mpsc::UnboundedSender;

/// Extensions that are never worth a snapshot (temporary / lock files).
const IGNORED_EXTENSIONS: &[&str] = &[
    "tmp",
    "temp",
    "swp",
    "swx",
    "swo",
    "part",
    "crdownload",
    "download",
    "lnk",
    "lock",
    "lck",
    "tdb",
    "db-journal",
    "db-wal",
    "db-shm",
];

/// Noisy build/dependency folders: snapshotting them would flood the vault and
/// can easily look like a ransomware burst to the guard.
const IGNORED_DIRECTORIES: &[&str] = &[
    ".git",
    ".svn",
    ".hg",
    "node_modules",
    "target",
    "__pycache__",
    ".venv",
    "venv",
    ".next",
    ".nuxt",
    ".gradle",
    ".idea",
    ".vscode",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeKind {
    Created,
    Modified,
    Removed,
}

#[derive(Debug, Clone)]
pub struct WatchEvent {
    pub path: PathBuf,
    pub kind: ChangeKind,
    pub at: i64,
}

/// Keeps the debouncer (and therefore the watcher thread) alive. Dropping it
/// stops monitoring and closes the event channel.
pub struct WatcherHandle {
    _debouncer: Debouncer<RecommendedWatcher>,
}

pub fn start(
    folders: &[PathBuf],
    vault_dir: &Path,
    debounce: Duration,
    sender: UnboundedSender<WatchEvent>,
) -> Result<WatcherHandle> {
    let vault = std::fs::canonicalize(vault_dir).unwrap_or_else(|_| vault_dir.to_path_buf());

    let mut debouncer = new_debouncer(debounce, move |result: DebounceEventResult| match result {
        Ok(events) => {
            for event in events {
                if is_ignored(&event.path, &vault) {
                    continue;
                }
                // The mini debouncer only reports "something changed"; we
                // derive the kind from the path's current state.
                let kind = if event.path.exists() {
                    ChangeKind::Modified
                } else {
                    ChangeKind::Removed
                };
                let _ = sender.send(WatchEvent {
                    path: event.path,
                    kind,
                    at: crate::now_ms(),
                });
            }
        }
        Err(errors) => {
            // Watcher errors must never take the application down.
            eprintln!("timeguard: watcher error: {errors:?}");
        }
    })
    .context("cannot start the filesystem watcher")?;

    for folder in folders {
        debouncer
            .watcher()
            .watch(folder, RecursiveMode::Recursive)
            .with_context(|| format!("cannot monitor {}", folder.display()))?;
    }

    Ok(WatcherHandle {
        _debouncer: debouncer,
    })
}

/// The vault folder itself, hidden/temporary files and lock files are ignored.
/// Monitoring them would create an infinite backup loop.
fn is_ignored(path: &Path, vault: &Path) -> bool {
    if path.starts_with(vault) {
        return true;
    }

    if path.components().any(|component| {
        let name = component.as_os_str().to_string_lossy().to_ascii_lowercase();
        IGNORED_DIRECTORIES.contains(&name.as_str())
    }) {
        return true;
    }

    let name = match path.file_name().and_then(|name| name.to_str()) {
        Some(name) => name,
        None => return true,
    };
    let lower = name.to_ascii_lowercase();

    // Office lock files (~$report.docx), editor swap files, hidden files.
    if lower.starts_with("~$") || lower.starts_with('.') || lower.ends_with('~') {
        return true;
    }

    if let Some(extension) = lower.rsplit('.').next() {
        if lower.contains('.') && IGNORED_EXTENSIONS.contains(&extension) {
            return true;
        }
    }

    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignores_vault_temp_and_lock_files() {
        let vault = Path::new("C:/Users/me/AppData/Local/TimeGuard/vault");
        assert!(is_ignored(&vault.join("objects/ab/dead.tgv"), vault));
        assert!(is_ignored(
            Path::new("C:/Users/me/Desktop/~$report.docx"),
            vault
        ));
        assert!(is_ignored(Path::new("C:/Users/me/Desktop/file.tmp"), vault));
        assert!(is_ignored(Path::new("C:/Users/me/Desktop/.hidden"), vault));
        assert!(is_ignored(
            Path::new("C:/Users/me/project/node_modules/pkg/index.js"),
            vault
        ));
        assert!(is_ignored(
            Path::new("C:/Users/me/project/.git/HEAD"),
            vault
        ));
        assert!(is_ignored(
            Path::new("C:/Users/me/project/target/debug/app.exe"),
            vault
        ));
        assert!(!is_ignored(
            Path::new("C:/Users/me/Desktop/report.docx"),
            vault
        ));
        assert!(!is_ignored(
            Path::new("C:/Users/me/project/src/main.rs"),
            vault
        ));
    }
}
