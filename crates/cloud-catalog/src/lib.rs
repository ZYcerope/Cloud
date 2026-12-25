//! Persistent local metadata catalog.
//!
//! The catalog stores file metadata, favorites and recent activity timestamps only.
//! File contents remain in the vault. Scans are committed transactionally so
//! an interrupted filesystem walk cannot erase the last complete snapshot.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use rusqlite::{Connection, OptionalExtension, Row, TransactionBehavior, params};
use thiserror::Error;
use uuid::Uuid;

pub const MAX_LIST_ENTRIES: usize = 2_000;
const SCHEMA_VERSION: i64 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CatalogView {
    All,
    Recent,
    Favorites,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogEntry {
    pub id: String,
    pub name: String,
    pub relative_path: String,
    pub parent_path: String,
    pub is_directory: bool,
    pub size_bytes: u64,
    pub modified_unix_ms: u64,
    pub last_activity_unix_ms: u64,
    pub starred: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogListing {
    pub entries: Vec<CatalogEntry>,
    pub truncated: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CatalogStats {
    pub file_count: u64,
    pub folder_count: u64,
    pub used_bytes: u64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ScanSummary {
    pub indexed_entries: u64,
    pub file_bytes: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JournalOperation {
    Upsert,
    Remove,
    Rename,
    Rescan,
}

impl JournalOperation {
    fn as_db(self) -> &'static str {
        match self {
            Self::Upsert => "upsert",
            Self::Remove => "remove",
            Self::Rename => "rename",
            Self::Rescan => "rescan",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JournalStatus {
    Pending,
    InFlight,
    Retry,
    Committed,
    Conflict,
    Failed,
}

impl JournalStatus {
    fn from_db(value: &str) -> Self {
        match value {
            "in_flight" => Self::InFlight,
            "retry" => Self::Retry,
            "committed" => Self::Committed,
            "conflict" => Self::Conflict,
            "failed" => Self::Failed,
            _ => Self::Pending,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JournalEntry {
    pub sequence: i64,
    pub operation_id: String,
    pub operation: JournalOperation,
    pub source_path: Option<String>,
    pub target_path: Option<String>,
    pub status: JournalStatus,
    pub attempts: u32,
    pub not_before_ms: u64,
    pub created_at_ms: u64,
    pub last_error: Option<String>,
}

#[derive(Debug, Error)]
pub enum CatalogError {
    #[error("catalog database error: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("filesystem error: {0}")]
    Io(#[from] std::io::Error),
    #[error("catalog lock was poisoned")]
    Poisoned,
    #[error("catalog schema is newer than this application")]
    NewerSchema,
    #[error("vault contains more than the supported one-million indexed entries")]
    IndexLimitExceeded,
    #[error("change journal path must be a safe vault-relative path")]
    InvalidJournalPath,
}

#[derive(Clone)]
pub struct Catalog {
    connection: Arc<Mutex<Connection>>,
}

impl Catalog {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, CatalogError> {
        if let Some(parent) = path.as_ref().parent().filter(|p| !p.as_os_str().is_empty()) {
            fs::create_dir_all(parent)?;
        }

        let connection = Connection::open(path)?;
        connection.busy_timeout(Duration::from_secs(3))?;
        connection.pragma_update(None, "journal_mode", "WAL")?;
        connection.pragma_update(None, "synchronous", "NORMAL")?;
        connection.pragma_update(None, "foreign_keys", "ON")?;
        connection.pragma_update(None, "cache_size", -2048_i64)?;

        let schema_version: i64 =
            connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
        if schema_version > SCHEMA_VERSION {
            return Err(CatalogError::NewerSchema);
        }

        connection.execute_batch(
            "CREATE TABLE IF NOT EXISTS files (
                id TEXT NOT NULL PRIMARY KEY,
                relative_path TEXT NOT NULL UNIQUE,
                parent_path TEXT NOT NULL,
                name TEXT NOT NULL,
                is_directory INTEGER NOT NULL CHECK (is_directory IN (0, 1)),
                size_bytes INTEGER NOT NULL DEFAULT 0 CHECK (size_bytes >= 0),
                modified_unix_ms INTEGER NOT NULL DEFAULT 0,
                last_activity_unix_ms INTEGER NOT NULL DEFAULT 0,
                starred INTEGER NOT NULL DEFAULT 0 CHECK (starred IN (0, 1)),
                scan_generation TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_files_parent_name
                ON files(parent_path, is_directory DESC, name COLLATE NOCASE);
            CREATE INDEX IF NOT EXISTS idx_files_recent
                ON files(last_activity_unix_ms DESC);
            CREATE INDEX IF NOT EXISTS idx_files_starred
                ON files(starred, name COLLATE NOCASE);
            CREATE TABLE IF NOT EXISTS change_journal (
                sequence INTEGER PRIMARY KEY AUTOINCREMENT,
                operation_id TEXT NOT NULL UNIQUE,
                operation TEXT NOT NULL CHECK (operation IN ('upsert', 'remove', 'rename', 'rescan')),
                source_path TEXT,
                target_path TEXT,
                status TEXT NOT NULL DEFAULT 'pending'
                    CHECK (status IN ('pending', 'in_flight', 'retry', 'committed', 'conflict', 'failed')),
                attempts INTEGER NOT NULL DEFAULT 0 CHECK (attempts >= 0),
                not_before_ms INTEGER NOT NULL DEFAULT 0,
                created_at_ms INTEGER NOT NULL,
                last_error TEXT
            );
            CREATE INDEX IF NOT EXISTS idx_journal_pending
                ON change_journal(status, not_before_ms, sequence);",
        )?;
        connection.pragma_update(None, "user_version", SCHEMA_VERSION)?;

        Ok(Self {
            connection: Arc::new(Mutex::new(connection)),
        })
    }

    /// Indexes regular files and directories without following symlinks.
    /// A failed scan rolls back and leaves the previous complete snapshot intact.
    pub fn scan_root(&self, root: impl AsRef<Path>) -> Result<ScanSummary, CatalogError> {
        fs::create_dir_all(root.as_ref())?;
        let root = fs::canonicalize(root.as_ref())?;
        let generation = Uuid::new_v4().to_string();
        let mut connection = self.connection.lock().map_err(|_| CatalogError::Poisoned)?;
        let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut insert = transaction.prepare_cached(
            "INSERT INTO files (
                id, relative_path, parent_path, name, is_directory, size_bytes,
                modified_unix_ms, scan_generation
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT(relative_path) DO UPDATE SET
                parent_path = excluded.parent_path,
                name = excluded.name,
                is_directory = excluded.is_directory,
                size_bytes = excluded.size_bytes,
                modified_unix_ms = excluded.modified_unix_ms,
                scan_generation = excluded.scan_generation",
        )?;

        let mut stack = vec![root.clone()];
        let mut summary = ScanSummary::default();

        while let Some(directory) = stack.pop() {
            for result in fs::read_dir(&directory)? {
                let entry = result?;
                let file_type = entry.file_type()?;
                if file_type.is_symlink() || (!file_type.is_file() && !file_type.is_dir()) {
                    continue;
                }

                let name = entry.file_name().to_string_lossy().into_owned();
                if name.is_empty()
                    || name == "."
                    || name == ".."
                    || name.ends_with(".partial")
                    || name.ends_with(".tmp")
                    || name == ".cloud"
                {
                    continue;
                }

                let entry_path = entry.path();
                let metadata = fs::symlink_metadata(&entry_path)?;
                let relative = entry_path
                    .strip_prefix(&root)
                    .map_err(|_| CatalogError::Io(std::io::Error::other("path escaped vault")))?;
                let relative_path = normalize_path(relative);
                let parent_path = Path::new(&relative_path)
                    .parent()
                    .map(normalize_path)
                    .unwrap_or_default();
                let is_directory = file_type.is_dir();
                let size_bytes = if is_directory { 0 } else { metadata.len() };
                let modified_unix_ms = metadata
                    .modified()
                    .ok()
                    .and_then(|value| value.duration_since(UNIX_EPOCH).ok())
                    .map(|value| value.as_millis().min(i64::MAX as u128) as u64)
                    .unwrap_or_default();

                let previous = transaction
                    .query_row(
                        "SELECT is_directory, size_bytes, modified_unix_ms
                         FROM files WHERE relative_path = ?1",
                        params![relative_path],
                        |row| {
                            Ok((
                                row.get::<_, i64>(0)? != 0,
                                row.get::<_, i64>(1)?,
                                row.get::<_, i64>(2)?,
                            ))
                        },
                    )
                    .optional()?;
                let needs_upload =
                    previous.is_none_or(|(was_directory, old_size, old_modified)| {
                        was_directory != is_directory
                            || old_size != size_bytes.min(i64::MAX as u64) as i64
                            || old_modified != modified_unix_ms.min(i64::MAX as u64) as i64
                    });

                insert.execute(params![
                    Uuid::new_v4().to_string(),
                    relative_path,
                    parent_path,
                    name,
                    (if is_directory { 1_i64 } else { 0_i64 }),
                    size_bytes.min(i64::MAX as u64) as i64,
                    modified_unix_ms.min(i64::MAX as u64) as i64,
                    generation,
                ])?;

                if needs_upload {
                    transaction.execute(
                        "INSERT INTO change_journal (
                            operation_id, operation, source_path, created_at_ms
                         ) VALUES (?1, 'upsert', ?2, ?3)",
                        params![
                            Uuid::new_v4().to_string(),
                            relative_path,
                            unix_time_ms().min(i64::MAX as u64) as i64,
                        ],
                    )?;
                }
                summary.indexed_entries += 1;
                summary.file_bytes = summary.file_bytes.saturating_add(size_bytes);
                if is_directory {
                    stack.push(entry_path);
                }
            }
        }

        drop(insert);
        let stale_paths = {
            let mut statement = transaction
                .prepare_cached("SELECT relative_path FROM files WHERE scan_generation != ?1")?;
            let rows = statement.query_map(params![generation], |row| row.get::<_, String>(0))?;
            rows.collect::<Result<Vec<_>, _>>()?
        };
        for stale_path in stale_paths {
            transaction.execute(
                "INSERT INTO change_journal (
                    operation_id, operation, source_path, created_at_ms
                 ) VALUES (?1, 'remove', ?2, ?3)",
                params![
                    Uuid::new_v4().to_string(),
                    stale_path,
                    unix_time_ms().min(i64::MAX as u64) as i64,
                ],
            )?;
            transaction.execute(
                "DELETE FROM files WHERE relative_path = ?1",
                params![stale_path],
            )?;
        }
        transaction.commit()?;
        Ok(summary)
    }

    pub fn list(
        &self,
        parent_path: Option<&str>,
        query: &str,
        view: CatalogView,
    ) -> Result<CatalogListing, CatalogError> {
        let connection = self.connection.lock().map_err(|_| CatalogError::Poisoned)?;
        let ordering = match view {
            CatalogView::All => "CASE is_directory WHEN 1 THEN 0 ELSE 1 END, name COLLATE NOCASE",
            CatalogView::Recent => "last_activity_unix_ms DESC, name COLLATE NOCASE",
            CatalogView::Favorites => {
                "CASE is_directory WHEN 1 THEN 0 ELSE 1 END, name COLLATE NOCASE"
            }
        };
        let sql = format!(
            "SELECT id, name, relative_path, parent_path, is_directory, size_bytes,
                    modified_unix_ms, last_activity_unix_ms, starred
             FROM files
             WHERE (?1 IS NULL OR parent_path = ?1)
               AND (?2 = '' OR instr(lower(name), lower(?2)) > 0)
               AND (?3 = 0 OR last_activity_unix_ms > 0)
               AND (?4 = 0 OR starred = 1)
             ORDER BY {ordering}
             LIMIT ?5"
        );
        let mut statement = connection.prepare(&sql)?;
        let recent = if view == CatalogView::Recent {
            1_i64
        } else {
            0_i64
        };
        let favorites = if view == CatalogView::Favorites {
            1_i64
        } else {
            0_i64
        };
        let rows = statement.query_map(
            params![
                parent_path,
                query.trim(),
                recent,
                favorites,
                MAX_LIST_ENTRIES as i64 + 1
            ],
            row_to_entry,
        )?;
        let mut entries = rows.collect::<Result<Vec<_>, _>>()?;
        let truncated = entries.len() > MAX_LIST_ENTRIES;
        entries.truncate(MAX_LIST_ENTRIES);
        Ok(CatalogListing { entries, truncated })
    }

    pub fn set_starred(&self, path: &str, starred: bool) -> Result<bool, CatalogError> {
        let connection = self.connection.lock().map_err(|_| CatalogError::Poisoned)?;
        let changed = connection.execute(
            "UPDATE files SET starred = ?1 WHERE relative_path = ?2",
            params![if starred { 1_i64 } else { 0_i64 }, path],
        )?;
        Ok(changed > 0)
    }

    pub fn record_recent(&self, path: &str, timestamp_ms: u64) -> Result<bool, CatalogError> {
        let connection = self.connection.lock().map_err(|_| CatalogError::Poisoned)?;
        let changed = connection.execute(
            "UPDATE files SET last_activity_unix_ms = ?1
             WHERE relative_path = ?2 AND is_directory = 0",
            params![timestamp_ms.min(i64::MAX as u64) as i64, path],
        )?;
        Ok(changed > 0)
    }

    /// Atomically reconciles one watcher upsert with the durable upload journal.
    /// The path is checked against the canonical vault root and symlinks are ignored.
    pub fn record_upsert(
        &self,
        root: impl AsRef<Path>,
        relative_path: &str,
        now_ms: u64,
    ) -> Result<bool, CatalogError> {
        validate_journal_paths(JournalOperation::Upsert, Some(relative_path), None)?;
        let root = fs::canonicalize(root.as_ref())?;
        let path = root.join(relative_path);
        let metadata = match fs::symlink_metadata(&path) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return self.record_remove(relative_path, now_ms);
            }
            Err(error) => return Err(error.into()),
        };
        if metadata.file_type().is_symlink() || (!metadata.is_file() && !metadata.is_dir()) {
            return Ok(false);
        }
        let canonical = fs::canonicalize(&path)?;
        if !canonical.starts_with(&root) {
            return Err(CatalogError::InvalidJournalPath);
        }

        let name = path
            .file_name()
            .map(|value| value.to_string_lossy().into_owned())
            .unwrap_or_default();
        if name.is_empty() {
            return Err(CatalogError::InvalidJournalPath);
        }
        let parent_path = Path::new(relative_path)
            .parent()
            .map(normalize_path)
            .unwrap_or_default();
        let is_directory = metadata.is_dir();
        let size_bytes = if is_directory { 0 } else { metadata.len() };
        let modified_unix_ms = metadata
            .modified()
            .ok()
            .and_then(|value| value.duration_since(UNIX_EPOCH).ok())
            .map(|value| value.as_millis().min(i64::MAX as u128) as u64)
            .unwrap_or_default();

        let mut connection = self.connection.lock().map_err(|_| CatalogError::Poisoned)?;
        let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        transaction.execute(
            "INSERT INTO files (
                id, relative_path, parent_path, name, is_directory, size_bytes,
                modified_unix_ms, scan_generation
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'watcher')
             ON CONFLICT(relative_path) DO UPDATE SET
                parent_path = excluded.parent_path,
                name = excluded.name,
                is_directory = excluded.is_directory,
                size_bytes = excluded.size_bytes,
                modified_unix_ms = excluded.modified_unix_ms,
                scan_generation = excluded.scan_generation",
            params![
                Uuid::new_v4().to_string(),
                relative_path,
                parent_path,
                name,
                if is_directory { 1_i64 } else { 0_i64 },
                size_bytes.min(i64::MAX as u64) as i64,
                modified_unix_ms.min(i64::MAX as u64) as i64,
            ],
        )?;
        transaction.execute(
            "INSERT INTO change_journal (
                operation_id, operation, source_path, created_at_ms
             ) VALUES (?1, 'upsert', ?2, ?3)",
            params![
                Uuid::new_v4().to_string(),
                relative_path,
                now_ms.min(i64::MAX as u64) as i64,
            ],
        )?;
        transaction.commit()?;
        Ok(true)
    }

    /// Atomically removes a catalog path (including descendants) and journals
    /// the remote tombstone intent. File bytes are never deleted by this method.
    pub fn record_remove(&self, relative_path: &str, now_ms: u64) -> Result<bool, CatalogError> {
        validate_journal_paths(JournalOperation::Remove, Some(relative_path), None)?;
        let mut connection = self.connection.lock().map_err(|_| CatalogError::Poisoned)?;
        let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let changed = transaction.execute(
            "DELETE FROM files WHERE relative_path = ?1
                OR substr(relative_path, 1, length(?1) + 1) = ?1 || '/'",
            params![relative_path],
        )?;
        if changed > 0 {
            transaction.execute(
                "INSERT INTO change_journal (
                    operation_id, operation, source_path, created_at_ms
                 ) VALUES (?1, 'remove', ?2, ?3)",
                params![
                    Uuid::new_v4().to_string(),
                    relative_path,
                    now_ms.min(i64::MAX as u64) as i64,
                ],
            )?;
        }
        transaction.commit()?;
        Ok(changed > 0)
    }

    /// Moves a catalog path prefix while retaining stable IDs, favorites and recent timestamps.
    /// The rename and its journal record commit together.
    pub fn rename_prefix(&self, from: &str, to: &str) -> Result<(), CatalogError> {
        let from = from.trim_end_matches('/');
        let to = to.trim_end_matches('/');
        validate_journal_paths(JournalOperation::Rename, Some(from), Some(to))?;
        if from == to {
            return Ok(());
        }

        let mut connection = self.connection.lock().map_err(|_| CatalogError::Poisoned)?;
        let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut statement = transaction.prepare(
            "SELECT relative_path FROM files
             WHERE relative_path = ?1
                OR substr(relative_path, 1, length(?1) + 1) = ?1 || '/'",
        )?;
        let affected = statement
            .query_map(params![from], |row| row.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        drop(statement);

        if affected.is_empty() {
            transaction.commit()?;
            return Ok(());
        }

        for old_path in &affected {
            let new_path = if old_path == from {
                to.to_owned()
            } else {
                format!("{to}{}", &old_path[from.len()..])
            };
            let path = Path::new(&new_path);
            let name = path
                .file_name()
                .map(|value| value.to_string_lossy().into_owned())
                .unwrap_or_default();
            let parent = path.parent().map(normalize_path).unwrap_or_default();
            transaction.execute(
                "UPDATE files SET relative_path = ?1, parent_path = ?2, name = ?3
                 WHERE relative_path = ?4",
                params![new_path, parent, name, old_path],
            )?;
        }
        transaction.execute(
            "INSERT INTO change_journal (
                operation_id, operation, source_path, target_path, created_at_ms
             ) VALUES (?1, 'rename', ?2, ?3, ?4)",
            params![
                Uuid::new_v4().to_string(),
                from,
                to,
                unix_time_ms().min(i64::MAX as u64) as i64,
            ],
        )?;

        transaction.commit()?;
        Ok(())
    }

    /// Appends a durable local mutation before a transfer scheduler reports it as queued.
    /// Paths are stored relative to the vault; file contents and credentials never enter the journal.
    pub fn append_change(
        &self,
        operation: JournalOperation,
        source_path: Option<&str>,
        target_path: Option<&str>,
        now_ms: u64,
    ) -> Result<i64, CatalogError> {
        validate_journal_paths(operation, source_path, target_path)?;
        let connection = self.connection.lock().map_err(|_| CatalogError::Poisoned)?;
        connection.execute(
            "INSERT INTO change_journal (
                operation_id, operation, source_path, target_path, created_at_ms
             ) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                Uuid::new_v4().to_string(),
                operation.as_db(),
                source_path,
                target_path,
                now_ms.min(i64::MAX as u64) as i64,
            ],
        )?;
        Ok(connection.last_insert_rowid())
    }

    /// Returns due work in durable sequence order. The scheduler must claim entries
    /// with mark_processing before dispatching transfers.
    pub fn pending_changes(
        &self,
        now_ms: u64,
        limit: usize,
    ) -> Result<Vec<JournalEntry>, CatalogError> {
        let connection = self.connection.lock().map_err(|_| CatalogError::Poisoned)?;
        let mut statement = connection.prepare_cached(
            "SELECT sequence, operation_id, operation, source_path, target_path,
                    status, attempts, not_before_ms, created_at_ms, last_error
             FROM change_journal
             WHERE status IN ('pending', 'retry') AND not_before_ms <= ?1
             ORDER BY sequence
             LIMIT ?2",
        )?;
        let rows = statement.query_map(
            params![
                now_ms.min(i64::MAX as u64) as i64,
                limit.clamp(1, 1_000) as i64,
            ],
            row_to_journal_entry,
        )?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    pub fn mark_processing(&self, sequence: i64) -> Result<bool, CatalogError> {
        let connection = self.connection.lock().map_err(|_| CatalogError::Poisoned)?;
        let changed = connection.execute(
            "UPDATE change_journal SET status = 'in_flight', last_error = NULL
             WHERE sequence = ?1 AND status IN ('pending', 'retry')",
            params![sequence],
        )?;
        Ok(changed == 1)
    }

    pub fn mark_retry(
        &self,
        sequence: i64,
        now_ms: u64,
        delay_ms: u64,
        error: &str,
    ) -> Result<bool, CatalogError> {
        let connection = self.connection.lock().map_err(|_| CatalogError::Poisoned)?;
        let message = error.chars().take(512).collect::<String>();
        let not_before = now_ms.saturating_add(delay_ms).min(i64::MAX as u64);
        let changed = connection.execute(
            "UPDATE change_journal
             SET status = 'retry', attempts = attempts + 1,
                 not_before_ms = ?1, last_error = ?2
             WHERE sequence = ?3 AND status = 'in_flight'",
            params![not_before as i64, message, sequence],
        )?;
        Ok(changed == 1)
    }

    pub fn mark_committed(&self, sequence: i64) -> Result<bool, CatalogError> {
        self.mark_terminal(sequence, "committed")
    }

    pub fn mark_conflict(&self, sequence: i64, reason: &str) -> Result<bool, CatalogError> {
        let connection = self.connection.lock().map_err(|_| CatalogError::Poisoned)?;
        let message = reason.chars().take(512).collect::<String>();
        let changed = connection.execute(
            "UPDATE change_journal SET status = 'conflict', last_error = ?1
             WHERE sequence = ?2 AND status = 'in_flight'",
            params![message, sequence],
        )?;
        Ok(changed == 1)
    }

    pub fn mark_failed(&self, sequence: i64, reason: &str) -> Result<bool, CatalogError> {
        let connection = self.connection.lock().map_err(|_| CatalogError::Poisoned)?;
        let message = reason.chars().take(512).collect::<String>();
        let changed = connection.execute(
            "UPDATE change_journal SET status = 'failed', last_error = ?1
             WHERE sequence = ?2 AND status = 'in_flight'",
            params![message, sequence],
        )?;
        Ok(changed == 1)
    }

    /// A process crash must not strand jobs in the in-flight state forever.
    pub fn recover_in_flight(&self) -> Result<usize, CatalogError> {
        let connection = self.connection.lock().map_err(|_| CatalogError::Poisoned)?;
        connection
            .execute(
                "UPDATE change_journal SET status = 'pending'
                 WHERE status = 'in_flight'",
                [],
            )
            .map_err(Into::into)
    }

    fn mark_terminal(&self, sequence: i64, status: &'static str) -> Result<bool, CatalogError> {
        let connection = self.connection.lock().map_err(|_| CatalogError::Poisoned)?;
        let changed = connection.execute(
            "UPDATE change_journal SET status = ?1, last_error = NULL
             WHERE sequence = ?2 AND status = 'in_flight'",
            params![status, sequence],
        )?;
        Ok(changed == 1)
    }

    pub fn stats(&self) -> Result<CatalogStats, CatalogError> {
        let connection = self.connection.lock().map_err(|_| CatalogError::Poisoned)?;
        let (files, folders, bytes): (i64, i64, i64) = connection.query_row(
            "SELECT
                COALESCE(SUM(CASE WHEN is_directory = 0 THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN is_directory = 1 THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN is_directory = 0 THEN size_bytes ELSE 0 END), 0)
             FROM files",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )?;
        Ok(CatalogStats {
            file_count: files.max(0) as u64,
            folder_count: folders.max(0) as u64,
            used_bytes: bytes.max(0) as u64,
        })
    }

    pub fn get(&self, path: &str) -> Result<Option<CatalogEntry>, CatalogError> {
        let connection = self.connection.lock().map_err(|_| CatalogError::Poisoned)?;
        connection
            .query_row(
                "SELECT id, name, relative_path, parent_path, is_directory, size_bytes,
                        modified_unix_ms, last_activity_unix_ms, starred
                 FROM files WHERE relative_path = ?1",
                params![path],
                row_to_entry,
            )
            .optional()
            .map_err(Into::into)
    }
}

fn validate_journal_paths(
    operation: JournalOperation,
    source_path: Option<&str>,
    target_path: Option<&str>,
) -> Result<(), CatalogError> {
    let valid = |value: &str| {
        !value.is_empty()
            && !Path::new(value).is_absolute()
            && !value.contains('\\')
            && !value.chars().any(char::is_control)
            && value
                .split('/')
                .all(|part| !part.is_empty() && part != "." && part != "..")
    };

    let valid_shape = match operation {
        JournalOperation::Upsert | JournalOperation::Remove => {
            source_path.is_some_and(valid) && target_path.is_none()
        }
        JournalOperation::Rename => {
            source_path.is_some_and(valid) && target_path.is_some_and(valid)
        }
        JournalOperation::Rescan => source_path.is_none() && target_path.is_none(),
    };

    if valid_shape {
        Ok(())
    } else {
        Err(CatalogError::InvalidJournalPath)
    }
}

fn row_to_journal_entry(row: &Row<'_>) -> rusqlite::Result<JournalEntry> {
    let operation: String = row.get(2)?;
    let status: String = row.get(5)?;
    let attempts: i64 = row.get(6)?;
    let not_before: i64 = row.get(7)?;
    let created_at: i64 = row.get(8)?;
    Ok(JournalEntry {
        sequence: row.get(0)?,
        operation_id: row.get(1)?,
        operation: match operation.as_str() {
            "remove" => JournalOperation::Remove,
            "rename" => JournalOperation::Rename,
            "rescan" => JournalOperation::Rescan,
            _ => JournalOperation::Upsert,
        },
        source_path: row.get(3)?,
        target_path: row.get(4)?,
        status: JournalStatus::from_db(&status),
        attempts: attempts.max(0) as u32,
        not_before_ms: not_before.max(0) as u64,
        created_at_ms: created_at.max(0) as u64,
        last_error: row.get(9)?,
    })
}

fn row_to_entry(row: &Row<'_>) -> rusqlite::Result<CatalogEntry> {
    let size: i64 = row.get(5)?;
    let modified: i64 = row.get(6)?;
    let last_used: i64 = row.get(7)?;
    Ok(CatalogEntry {
        id: row.get(0)?,
        name: row.get(1)?,
        relative_path: row.get(2)?,
        parent_path: row.get(3)?,
        is_directory: row.get::<_, i64>(4)? != 0,
        size_bytes: size.max(0) as u64,
        modified_unix_ms: modified.max(0) as u64,
        last_activity_unix_ms: last_used.max(0) as u64,
        starred: row.get::<_, i64>(8)? != 0,
    })
}

fn normalize_path(path: &Path) -> String {
    path.components()
        .filter_map(|component| match component {
            std::path::Component::Normal(value) => Some(value.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("/")
}

pub fn default_catalog_path() -> PathBuf {
    if let Some(path) = std::env::var_os("CLOUD_INDEX_DB") {
        return PathBuf::from(path);
    }

    #[cfg(target_os = "windows")]
    {
        return std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir)
            .join("Cloud")
            .join("catalog.sqlite3");
    }

    #[cfg(target_os = "macos")]
    {
        return std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir)
            .join("Library")
            .join("Application Support")
            .join("Cloud")
            .join("catalog.sqlite3");
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME")
                    .map(PathBuf::from)
                    .map(|home| home.join(".local").join("share"))
            })
            .unwrap_or_else(std::env::temp_dir)
            .join("Cloud")
            .join("catalog.sqlite3")
    }

    #[cfg(not(any(unix, target_os = "windows")))]
    {
        std::env::temp_dir().join("Cloud").join("catalog.sqlite3")
    }
}

pub fn unix_time_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .min(i64::MAX as u128) as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn indexes_files_and_directories_and_supports_global_search() {
        let temporary = tempfile::tempdir().expect("temp dir");
        let root = temporary.path().join("vault");
        fs::create_dir_all(root.join("notes")).expect("notes folder");
        fs::write(root.join("notes").join("research.md"), "note").expect("note");
        fs::write(root.join("report.pdf"), "pdf").expect("report");

        let catalog =
            Catalog::open(temporary.path().join("catalog.sqlite3")).expect("catalog opens");
        catalog.scan_root(&root).expect("scan completes");

        let root_entries = catalog
            .list(Some(""), "", CatalogView::All)
            .expect("list root");
        assert_eq!(root_entries.entries.len(), 2);
        assert!(root_entries.entries[0].is_directory);

        let search = catalog
            .list(None, "research", CatalogView::All)
            .expect("global search");
        assert_eq!(search.entries.len(), 1);
        assert_eq!(search.entries[0].name, "research.md");
    }

    #[test]
    fn favorites_and_recent_items_survive_reopening_database() {
        let temporary = tempfile::tempdir().expect("temp dir");
        let root = temporary.path().join("vault");
        fs::create_dir_all(&root).expect("vault");
        fs::write(root.join("brief.md"), "brief").expect("brief");
        let database = temporary.path().join("catalog.sqlite3");

        {
            let catalog = Catalog::open(&database).expect("catalog opens");
            catalog.scan_root(&root).expect("scan");
            assert!(catalog.set_starred("brief.md", true).expect("favorite"));
            assert!(catalog.record_recent("brief.md", 1234).expect("recent"));
        }

        let catalog = Catalog::open(&database).expect("catalog reopens");
        let favorites = catalog
            .list(None, "", CatalogView::Favorites)
            .expect("favorites");
        let recent = catalog.list(None, "", CatalogView::Recent).expect("recent");
        assert_eq!(favorites.entries[0].name, "brief.md");
        assert_eq!(recent.entries[0].last_activity_unix_ms, 1234);
    }

    #[test]
    fn removes_deleted_items_only_after_a_complete_scan() {
        let temporary = tempfile::tempdir().expect("temp dir");
        let root = temporary.path().join("vault");
        fs::create_dir_all(&root).expect("vault");
        let file = root.join("remove-me.txt");
        fs::write(&file, "temporary").expect("file");
        let catalog =
            Catalog::open(temporary.path().join("catalog.sqlite3")).expect("catalog opens");
        catalog.scan_root(&root).expect("first scan");
        fs::remove_file(file).expect("remove source");
        catalog.scan_root(&root).expect("second scan");
        assert!(catalog.get("remove-me.txt").expect("lookup").is_none());
    }

    #[test]
    fn rename_preserves_favorites_and_recent_activity() {
        let temporary = tempfile::tempdir().expect("temp dir");
        let root = temporary.path().join("vault");
        fs::create_dir_all(root.join("before")).expect("folder");
        fs::write(root.join("before").join("notes.md"), "notes").expect("file");
        let catalog =
            Catalog::open(temporary.path().join("catalog.sqlite3")).expect("catalog opens");
        catalog.scan_root(&root).expect("scan");
        catalog
            .set_starred("before/notes.md", true)
            .expect("favorite");
        catalog
            .record_recent("before/notes.md", 9876)
            .expect("recent");

        catalog
            .rename_prefix("before", "after")
            .expect("rename catalog path");
        let renamed = catalog
            .get("after/notes.md")
            .expect("query")
            .expect("entry");
        assert!(renamed.starred);
        assert_eq!(renamed.last_activity_unix_ms, 9876);
        assert_eq!(renamed.parent_path, "after");
        assert!(catalog.get("before/notes.md").expect("query").is_none());
    }

    #[test]
    fn durable_journal_tracks_retry_and_recovers_in_flight_work() {
        let temporary = tempfile::tempdir().expect("temp dir");
        let database = temporary.path().join("catalog.sqlite3");
        let catalog = Catalog::open(&database).expect("catalog opens");
        let sequence = catalog
            .append_change(JournalOperation::Upsert, Some("docs/plan.md"), None, 1_000)
            .expect("append change");

        let pending = catalog.pending_changes(1_000, 16).expect("pending changes");
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].sequence, sequence);
        assert_eq!(pending[0].status, JournalStatus::Pending);

        assert!(catalog.mark_processing(sequence).expect("claim work"));
        assert!(
            catalog
                .mark_retry(sequence, 2_000, 5_000, "temporary network error")
                .expect("schedule retry")
        );
        assert!(
            catalog
                .pending_changes(6_999, 16)
                .expect("not due")
                .is_empty()
        );
        let due = catalog.pending_changes(7_000, 16).expect("retry due");
        assert_eq!(due[0].attempts, 1);
        assert_eq!(due[0].status, JournalStatus::Retry);

        assert!(catalog.mark_processing(sequence).expect("claim retry"));
        assert_eq!(catalog.recover_in_flight().expect("recover"), 1);
        let recovered = catalog.pending_changes(7_000, 16).expect("recovered");
        assert_eq!(recovered[0].status, JournalStatus::Pending);
    }

    #[test]
    fn journal_rejects_absolute_and_parent_traversal_paths() {
        let temporary = tempfile::tempdir().expect("temp dir");
        let catalog =
            Catalog::open(temporary.path().join("catalog.sqlite3")).expect("catalog opens");
        assert!(matches!(
            catalog.append_change(JournalOperation::Remove, Some("../outside.txt"), None, 1,),
            Err(CatalogError::InvalidJournalPath)
        ));
        assert!(matches!(
            catalog.append_change(
                JournalOperation::Rename,
                Some("safe.txt"),
                Some("/outside.txt"),
                1,
            ),
            Err(CatalogError::InvalidJournalPath)
        ));
    }

    #[test]
    fn watcher_upsert_updates_metadata_and_journals_in_one_operation() {
        let temporary = tempfile::tempdir().expect("temp dir");
        let root = temporary.path().join("vault");
        fs::create_dir_all(&root).expect("vault");
        let file = root.join("draft.md");
        fs::write(&file, "one").expect("write file");
        let catalog =
            Catalog::open(temporary.path().join("catalog.sqlite3")).expect("catalog opens");

        assert!(
            catalog
                .record_upsert(&root, "draft.md", 10)
                .expect("record upsert")
        );
        let entry = catalog.get("draft.md").expect("query").expect("entry");
        let pending = catalog.pending_changes(10, 10).expect("journal");
        assert_eq!(entry.size_bytes, 3);
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].operation, JournalOperation::Upsert);

        fs::write(&file, "updated").expect("rewrite file");
        catalog
            .record_upsert(&root, "draft.md", 20)
            .expect("record second upsert");
        let updated = catalog.get("draft.md").expect("query").expect("entry");
        assert_eq!(updated.id, entry.id);
        assert_eq!(updated.size_bytes, 7);
    }

    #[test]
    fn watcher_remove_records_tombstone_intent_without_touching_file_bytes() {
        let temporary = tempfile::tempdir().expect("temp dir");
        let root = temporary.path().join("vault");
        fs::create_dir_all(root.join("folder")).expect("folder");
        fs::write(root.join("folder").join("note.txt"), "preserved").expect("file");
        let catalog =
            Catalog::open(temporary.path().join("catalog.sqlite3")).expect("catalog opens");
        catalog.scan_root(&root).expect("scan");

        assert!(catalog.record_remove("folder", 100).expect("record remove"));
        assert!(catalog.get("folder/note.txt").expect("query").is_none());
        assert!(root.join("folder").join("note.txt").exists());
        let pending = catalog.pending_changes(100, 10).expect("journal");
        assert!(
            pending
                .iter()
                .any(|entry| entry.operation == JournalOperation::Remove)
        );
    }

    #[test]
    fn caps_directory_snapshots() {
        let temporary = tempfile::tempdir().expect("temp dir");
        let root = temporary.path().join("vault");
        fs::create_dir_all(&root).expect("vault");
        for index in 0..MAX_LIST_ENTRIES + 1 {
            fs::write(root.join(format!("{index:04}.txt")), b"x").expect("file");
        }
        let catalog =
            Catalog::open(temporary.path().join("catalog.sqlite3")).expect("catalog opens");
        catalog.scan_root(&root).expect("scan");
        let listing = catalog.list(Some(""), "", CatalogView::All).expect("list");
        assert_eq!(listing.entries.len(), MAX_LIST_ENTRIES);
        assert!(listing.truncated);
    }
}
