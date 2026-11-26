use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce};
use anyhow::{anyhow, bail, Context, Result};
use argon2::Argon2;
use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use rand::RngCore;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};

const MAGIC: &[u8; 4] = b"TGV1";
const NONCE_LEN: usize = 12;
const CHECK_PLAINTEXT: &[u8] = b"timeguard-vault-check";
pub const MIN_PASSWORD_LEN: usize = 8;

/// Content-addressed, compressed and AES-256-GCM encrypted object store.
///
/// Objects are written under `objects/<first two hash chars>/<sha256>.tgv`.
/// Because the object name is the hash of the *plaintext*, saving the same
/// content twice costs no disk space (deduplicated deltas).
pub struct Vault {
    root: PathBuf,
    objects: PathBuf,
}

#[derive(Debug, Clone)]
pub struct StoredObject {
    pub content_hash: String,
    pub object_name: String,
    /// Bytes physically written for this object (zero when deduplicated).
    pub bytes_written: u64,
}

impl Vault {
    pub fn new(root: PathBuf) -> Result<Self> {
        let objects = root.join("objects");
        fs::create_dir_all(&objects)
            .with_context(|| format!("cannot create vault directory {}", objects.display()))?;
        Ok(Self { root, objects })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Compresses, encrypts and stores `data`, returning the object reference.
    pub fn store(&self, key: &[u8; 32], data: &[u8]) -> Result<StoredObject> {
        let content_hash = hash_bytes(data);
        let object_name = format!("{}/{}.tgv", &content_hash[0..2], content_hash);
        let path = self.objects.join(&object_name);

        let mut bytes_written = 0;
        if !path.exists() {
            let compressed =
                zstd::stream::encode_all(data, 3).context("cannot compress snapshot data")?;
            let encrypted = encrypt(key, &compressed)?;
            let parent = path
                .parent()
                .ok_or_else(|| anyhow!("invalid vault object path"))?;
            fs::create_dir_all(parent)?;
            let tmp = parent.join(format!("{content_hash}.tmp"));
            fs::write(&tmp, &encrypted)
                .with_context(|| format!("cannot write vault object {}", tmp.display()))?;
            fs::rename(&tmp, &path)
                .with_context(|| format!("cannot commit vault object {}", path.display()))?;
            bytes_written = encrypted.len() as u64;
        }

        Ok(StoredObject {
            content_hash,
            object_name,
            bytes_written,
        })
    }

    /// Reads and decrypts a stored object back into plaintext bytes.
    pub fn load(&self, key: &[u8; 32], object_name: &str) -> Result<Vec<u8>> {
        let path = self.objects.join(object_name);
        let raw = fs::read(&path)
            .with_context(|| format!("snapshot data is missing: {}", path.display()))?;
        let compressed = decrypt(key, &raw)?;
        let data =
            zstd::stream::decode_all(&compressed[..]).context("cannot decompress snapshot data")?;
        Ok(data)
    }

    /// Total size of every stored object in bytes.
    pub fn total_size(&self) -> u64 {
        directory_size(&self.objects)
    }
}

fn directory_size(path: &Path) -> u64 {
    let mut total = 0;
    let entries = match fs::read_dir(path) {
        Ok(entries) => entries,
        Err(_) => return 0,
    };
    for entry in entries.flatten() {
        let entry_path = entry.path();
        match entry.metadata() {
            Ok(meta) if meta.is_dir() => total += directory_size(&entry_path),
            Ok(meta) => total += meta.len(),
            Err(_) => {}
        }
    }
    total
}

/// SHA-256 of the plaintext content, as lowercase hex.
pub fn hash_bytes(data: &[u8]) -> String {
    let digest = Sha256::digest(data);
    let mut hex = String::with_capacity(digest.len() * 2);
    for byte in digest {
        hex.push_str(&format!("{byte:02x}"));
    }
    hex
}

/// 128-bit random salt for a new vault.
pub fn create_salt() -> [u8; 16] {
    let mut salt = [0u8; 16];
    rand::thread_rng().fill_bytes(&mut salt);
    salt
}

/// Argon2id key derivation (never stores or returns the password itself).
pub fn derive_key(password: &str, salt: &[u8]) -> Result<[u8; 32]> {
    let mut key = [0u8; 32];
    Argon2::default()
        .hash_password_into(password.as_bytes(), salt, &mut key)
        .map_err(|err| anyhow!("cannot derive the vault key: {err}"))?;
    Ok(key)
}

/// Small encrypted marker used to verify a password without storing it.
pub fn check_value(key: &[u8; 32]) -> Result<String> {
    Ok(B64.encode(encrypt(key, CHECK_PLAINTEXT)?))
}

pub fn verify_check(key: &[u8; 32], check: &str) -> bool {
    let raw = match B64.decode(check) {
        Ok(raw) => raw,
        Err(_) => return false,
    };
    match decrypt(key, &raw) {
        Ok(plain) => plain == CHECK_PLAINTEXT,
        Err(_) => false,
    }
}

pub fn encode_salt(salt: &[u8]) -> String {
    B64.encode(salt)
}

pub fn decode_salt(encoded: &str) -> Result<Vec<u8>> {
    B64.decode(encoded).context("vault salt is corrupted")
}

fn encrypt(key: &[u8; 32], plaintext: &[u8]) -> Result<Vec<u8>> {
    let cipher =
        Aes256Gcm::new_from_slice(key).map_err(|_| anyhow!("invalid encryption key length"))?;
    let mut nonce_bytes = [0u8; NONCE_LEN];
    rand::thread_rng().fill_bytes(&mut nonce_bytes);
    let nonce = Nonce::from_slice(&nonce_bytes);
    let ciphertext = cipher
        .encrypt(nonce, plaintext)
        .map_err(|_| anyhow!("encryption failed"))?;

    let mut out = Vec::with_capacity(MAGIC.len() + NONCE_LEN + ciphertext.len());
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&nonce_bytes);
    out.extend_from_slice(&ciphertext);
    Ok(out)
}

fn decrypt(key: &[u8; 32], data: &[u8]) -> Result<Vec<u8>> {
    if data.len() < MAGIC.len() + NONCE_LEN || &data[..MAGIC.len()] != MAGIC {
        bail!("this snapshot is not a valid TimeGuard object");
    }
    let nonce_start = MAGIC.len();
    let nonce_end = nonce_start + NONCE_LEN;
    let nonce = Nonce::from_slice(&data[nonce_start..nonce_end]);
    let cipher =
        Aes256Gcm::new_from_slice(key).map_err(|_| anyhow!("invalid encryption key length"))?;
    cipher
        .decrypt(nonce, &data[nonce_end..])
        .map_err(|_| anyhow!("wrong password or corrupted snapshot data"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vault_roundtrip_is_encrypted_and_deduplicated() {
        let dir = std::env::temp_dir().join(format!(
            "timeguard-vault-test-{}-{}",
            std::process::id(),
            crate::now_ms()
        ));
        let vault = Vault::new(dir.clone()).expect("vault");
        let salt = create_salt();
        let key = derive_key("correct horse battery staple", &salt).expect("key");
        let plaintext = b"the first version of an important school essay";

        let first = vault.store(&key, plaintext).expect("store");
        assert_eq!(first.content_hash, hash_bytes(plaintext));
        assert!(first.bytes_written > 0);
        assert_eq!(
            vault.load(&key, &first.object_name).expect("load"),
            plaintext.as_slice()
        );

        // The same content must reuse the object (content-addressed dedupe).
        let second = vault.store(&key, plaintext).expect("store again");
        assert_eq!(second.object_name, first.object_name);
        assert_eq!(second.bytes_written, 0);

        // A different password must never decrypt the snapshot.
        let wrong = derive_key("wrong password", &salt).expect("key");
        assert!(vault.load(&wrong, &first.object_name).is_err());

        // The encrypted file on disk must not contain the plaintext.
        let raw = std::fs::read(vault.objects.join(&first.object_name)).expect("raw object");
        assert!(!raw
            .windows(plaintext.len())
            .any(|window| window == plaintext.as_slice()));

        let check = check_value(&key).expect("check");
        assert!(verify_check(&key, &check));
        assert!(!verify_check(&wrong, &check));

        drop(vault);
        let _ = std::fs::remove_dir_all(dir);
    }
}
