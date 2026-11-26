use crate::{lock, now_ms};
use anyhow::{Context, Result};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use std::path::Path;
use std::sync::{Mutex, MutexGuard};

#[derive(Debug, Clone, Serialize)]
pub struct FolderInfo {
    pub id: i64,
    pub path: String,
    pub added_at: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct SnapshotEntry {
    pub id: i64,
    pub file_path: String,
    pub file_name: String,
    pub size: i64,
    pub created_at: i64,
    pub version: i64,
    pub entropy: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ThreatEntry {
    pub id: i64,
    pub created_at: i64,
    pub kind: String,
    pub detail: String,
    pub files_modified: i64,
}

#[derive(Debug, Clone)]
pub struct SnapshotRecord {
    pub id: i64,
    pub file_path: String,
    pub object_name: String,
    pub size: i64,
    pub created_at: i64,
}

/// Local SQLite metadata store. All content lives in the encrypted vault; this
/// database only keeps names, timestamps, versions and object references.
pub struct Database {
    conn: Mutex<Connection>,
}

impl Database {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).with_context(|| {
                format!("cannot create database directory {}", parent.display())
            })?;
        }
        let conn = Connection::open(path)
            .with_context(|| format!("cannot open database {}", path.display()))?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             CREATE TABLE IF NOT EXISTS settings (
                 key   TEXT PRIMARY KEY,
                 value TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS folders (
                 id       INTEGER PRIMARY KEY AUTOINCREMENT,
                 path     TEXT NOT NULL UNIQUE,
                 added_at INTEGER NOT NULL
             );
             CREATE TABLE IF NOT EXISTS snapshots (
                 id           INTEGER PRIMARY KEY AUTOINCREMENT,
                 file_path    TEXT NOT NULL,
                 file_name    TEXT NOT NULL,
                 size         INTEGER NOT NULL,
                 content_hash TEXT NOT NULL,
                 object_name  TEXT NOT NULL,
                 entropy      REAL NOT NULL DEFAULT 0,
                 version      INTEGER NOT NULL,
                 created_at   INTEGER NOT NULL
             );
             CREATE INDEX IF NOT EXISTS idx_snapshots_path
                 ON snapshots (file_path, created_at DESC);
             CREATE TABLE IF NOT EXISTS threats (
                 id             INTEGER PRIMARY KEY AUTOINCREMENT,
                 kind           TEXT NOT NULL,
                 detail         TEXT NOT NULL,
                 files_modified INTEGER NOT NULL,
                 created_at     INTEGER NOT NULL
             );",
        )
        .context("cannot initialise the TimeGuard database schema")?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    fn conn(&self) -> Result<MutexGuard<'_, Connection>> {
        lock(&self.conn)
    }

    pub fn get_setting(&self, key: &str) -> Result<Option<String>> {
        let conn = self.conn()?;
        let value = conn
            .query_row(
                "SELECT value FROM settings WHERE key = ?1",
                params![key],
                |row| row.get::<_, String>(0),
            )
            .optional()?;
        Ok(value)
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        let conn = self.conn()?;
        conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    pub fn add_folder(&self, path: &str) -> Result<FolderInfo> {
        let conn = self.conn()?;
        let added_at = now_ms();
        conn.execute(
            "INSERT INTO folders (path, added_at) VALUES (?1, ?2)",
            params![path, added_at],
        )
        .with_context(|| format!("this folder is already monitored: {path}"))?;
        Ok(FolderInfo {
            id: conn.last_insert_rowid(),
            path: path.to_string(),
            added_at,
        })
    }

    pub fn remove_folder(&self, id: i64) -> Result<()> {
        let conn = self.conn()?;
        conn.execute("DELETE FROM folders WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn list_folders(&self) -> Result<Vec<FolderInfo>> {
        let conn = self.conn()?;
        let mut stmt = conn.prepare("SELECT id, path, added_at FROM folders ORDER BY id")?;
        let rows = stmt.query_map([], |row| {
            Ok(FolderInfo {
                id: row.get(0)?,
                path: row.get(1)?,
                added_at: row.get(2)?,
            })
        })?;
        let mut folders = Vec::new();
        for row in rows {
            folders.push(row?);
        }
        Ok(folders)
    }

    /// Inserts a snapshot and returns its id and per-file version number.
    pub fn insert_snapshot(
        &self,
        file_path: &str,
        file_name: &str,
        size: i64,
        content_hash: &str,
        object_name: &str,
        entropy: f64,
    ) -> Result<(i64, i64)> {
        let conn = self.conn()?;
        let version: i64 = conn.query_row(
            "SELECT COALESCE(MAX(version), 0) + 1 FROM snapshots WHERE file_path = ?1",
            params![file_path],
            |row| row.get(0),
        )?;
        conn.execute(
            "INSERT INTO snapshots
                 (file_path, file_name, size, content_hash, object_name, entropy, version, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                file_path,
                file_name,
                size,
                content_hash,
                object_name,
                entropy,
                version,
                now_ms()
            ],
        )?;
        Ok((conn.last_insert_rowid(), version))
    }

    /// Hash and version of the newest snapshot for a path, if any.
    pub fn latest_snapshot(&self, file_path: &str) -> Result<Option<(String, i64)>> {
        let conn = self.conn()?;
        let row = conn
            .query_row(
                "SELECT content_hash, version FROM snapshots
                 WHERE file_path = ?1 ORDER BY id DESC LIMIT 1",
                params![file_path],
                |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?)),
            )
            .optional()?;
        Ok(row)
    }

    pub fn snapshot(&self, id: i64) -> Result<Option<SnapshotRecord>> {
        let conn = self.conn()?;
        let record = conn
            .query_row(
                "SELECT id, file_path, object_name, size, created_at
                 FROM snapshots WHERE id = ?1",
                params![id],
                |row| {
                    Ok(SnapshotRecord {
                        id: row.get(0)?,
                        file_path: row.get(1)?,
                        object_name: row.get(2)?,
                        size: row.get(3)?,
                        created_at: row.get(4)?,
                    })
                },
            )
            .optional()?;
        Ok(record)
    }

    pub fn list_snapshots(&self, limit: i64, filter: &str) -> Result<Vec<SnapshotEntry>> {
        let conn = self.conn()?;
        let pattern = format!("%{}%", filter.trim());
        let mut stmt = conn.prepare(
            "SELECT id, file_path, file_name, size, created_at, version, entropy
             FROM snapshots
             WHERE ?1 = '%%' OR file_path LIKE ?1
             ORDER BY id DESC
             LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![pattern, limit], |row| {
            Ok(SnapshotEntry {
                id: row.get(0)?,
                file_path: row.get(1)?,
                file_name: row.get(2)?,
                size: row.get(3)?,
                created_at: row.get(4)?,
                version: row.get(5)?,
                entropy: row.get(6)?,
            })
        })?;
        let mut snapshots = Vec::new();
        for row in rows {
            snapshots.push(row?);
        }
        Ok(snapshots)
    }

    pub fn snapshot_count(&self) -> Result<i64> {
        let conn = self.conn()?;
        let count = conn.query_row("SELECT COUNT(*) FROM snapshots", [], |row| row.get(0))?;
        Ok(count)
    }

    pub fn record_threat(&self, kind: &str, detail: &str, files_modified: i64) -> Result<i64> {
        let conn = self.conn()?;
        conn.execute(
            "INSERT INTO threats (kind, detail, files_modified, created_at)
             VALUES (?1, ?2, ?3, ?4)",
            params![kind, detail, files_modified, now_ms()],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn list_threats(&self, limit: i64) -> Result<Vec<ThreatEntry>> {
        let conn = self.conn()?;
        let mut stmt = conn.prepare(
            "SELECT id, created_at, kind, detail, files_modified
             FROM threats ORDER BY id DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit], |row| {
            Ok(ThreatEntry {
                id: row.get(0)?,
                created_at: row.get(1)?,
                kind: row.get(2)?,
                detail: row.get(3)?,
                files_modified: row.get(4)?,
            })
        })?;
        let mut threats = Vec::new();
        for row in rows {
            threats.push(row?);
        }
        Ok(threats)
    }

    pub fn threat_count(&self) -> Result<i64> {
        let conn = self.conn()?;
        let count = conn.query_row("SELECT COUNT(*) FROM threats", [], |row| row.get(0))?;
        Ok(count)
    }
}
