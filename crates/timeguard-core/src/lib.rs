//! TimeGuard core engine.
//!
//! Four cooperating layers:
//! * [`watcher`]  - filesystem observation with debounce and ignore rules
//! * [`guard`]    - behavioural / entropy based ransomware detection
//! * [`vault`]    - compressing, AES-256-GCM encrypted on-disk object store
//! * [`db`]       - local SQLite metadata (versions, folders, threats)
//!
//! [`engine`] glues them together and is what the Tauri layer talks to.

pub mod db;
pub mod engine;
pub mod guard;
pub mod vault;
pub mod watcher;

pub use db::{FolderInfo, SnapshotEntry, ThreatEntry};
pub use engine::{Engine, EngineConfig, EngineStatus, RestoreResult, VaultStatus};

use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

/// Locks a mutex without ever panicking on a poisoned lock.
pub(crate) fn lock<T>(mutex: &Mutex<T>) -> anyhow::Result<MutexGuard<'_, T>> {
    mutex
        .lock()
        .map_err(|_| anyhow::anyhow!("internal state lock was poisoned"))
}

/// Current wall clock time in milliseconds since the Unix epoch.
pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}
