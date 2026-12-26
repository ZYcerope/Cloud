//! Persistent local metadata catalog.
//!
//! The catalog stores file metadata, favorites and recent activity timestamps only.
//! File contents remain in the vault. Scans are committed transactionally so
//! an interrupted filesystem walk cannot erase the last complete snapshot.

use std::{
    fs,
    io::{BufReader, Read},
    path::{Component, Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use rusqlite::{Connection, OptionalExtension, Row, TransactionBehavior, params};
use thiserror::Error;
use uuid::Uuid;

pub const MAX_LIST_ENTRIES: usize = 250;
const SCHEMA_VERSION: i64 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CatalogView {
    All,
    Recent,
    Favorites,
    Images,
    Documents,
    Media,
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
    pub duplicate_count: usize,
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
}

#[derive(Clone)]
pub struct Catalog {
    connection: Arc<Mutex<Connection>>,
    database_path: PathBuf,
}

struct HashCacheRecord {
    relative_path: String,
    size_bytes: u64,
    modified_unix_ns: i64,
    content_hash: String,
}

impl Catalog {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, CatalogError> {
        let database_path = path.as_ref().to_path_buf();
        if let Some(parent) = database_path.parent().filter(|p| !p.as_os_str().is_empty()) {
            fs::create_dir_all(parent)?;
        }

        let connection = Connection::open(&database_path)?;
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

            CREATE TABLE IF NOT EXISTS catalog_stats (
                id INTEGER PRIMARY KEY CHECK (id = 1),
                file_count INTEGER NOT NULL DEFAULT 0,
                folder_count INTEGER NOT NULL DEFAULT 0,
                used_bytes INTEGER NOT NULL DEFAULT 0
            );

            CREATE TRIGGER IF NOT EXISTS files_stats_insert
            AFTER INSERT ON files
            BEGIN
                UPDATE catalog_stats SET
                    file_count = file_count + CASE WHEN NEW.is_directory = 0 THEN 1 ELSE 0 END,
                    folder_count = folder_count + CASE WHEN NEW.is_directory = 1 THEN 1 ELSE 0 END,
                    used_bytes = used_bytes + CASE WHEN NEW.is_directory = 0 THEN NEW.size_bytes ELSE 0 END
                WHERE id = 1;
            END;

            CREATE TRIGGER IF NOT EXISTS files_stats_delete
            AFTER DELETE ON files
            BEGIN
                UPDATE catalog_stats SET
                    file_count = file_count - CASE WHEN OLD.is_directory = 0 THEN 1 ELSE 0 END,
                    folder_count = folder_count - CASE WHEN OLD.is_directory = 1 THEN 1 ELSE 0 END,
                    used_bytes = used_bytes - CASE WHEN OLD.is_directory = 0 THEN OLD.size_bytes ELSE 0 END
                WHERE id = 1;
            END;

            CREATE TRIGGER IF NOT EXISTS files_stats_update
            AFTER UPDATE OF is_directory, size_bytes ON files
            BEGIN
                UPDATE catalog_stats SET
                    file_count = file_count - CASE WHEN OLD.is_directory = 0 THEN 1 ELSE 0 END
                                + CASE WHEN NEW.is_directory = 0 THEN 1 ELSE 0 END,
                    folder_count = folder_count - CASE WHEN OLD.is_directory = 1 THEN 1 ELSE 0 END
                                 + CASE WHEN NEW.is_directory = 1 THEN 1 ELSE 0 END,
                    used_bytes = used_bytes
                        - CASE WHEN OLD.is_directory = 0 THEN OLD.size_bytes ELSE 0 END
                        + CASE WHEN NEW.is_directory = 0 THEN NEW.size_bytes ELSE 0 END
                WHERE id = 1;
            END;

            CREATE TABLE IF NOT EXISTS file_hash_cache (
                relative_path TEXT NOT NULL PRIMARY KEY,
                size_bytes INTEGER NOT NULL CHECK (size_bytes >= 0),
                modified_unix_ns INTEGER NOT NULL,
                content_hash TEXT NOT NULL,
                scan_generation TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_hash_cache_scan_digest
                ON file_hash_cache(scan_generation, content_hash);

            CREATE TRIGGER IF NOT EXISTS files_hash_invalidate_update
            AFTER UPDATE OF relative_path, size_bytes, modified_unix_ms ON files
            WHEN OLD.relative_path != NEW.relative_path
              OR OLD.size_bytes != NEW.size_bytes
              OR OLD.modified_unix_ms != NEW.modified_unix_ms
            BEGIN
                DELETE FROM file_hash_cache
                WHERE relative_path = OLD.relative_path
                   OR relative_path = NEW.relative_path;
            END;

            CREATE TRIGGER IF NOT EXISTS files_hash_invalidate_delete
            AFTER DELETE ON files
            BEGIN
                DELETE FROM file_hash_cache WHERE relative_path = OLD.relative_path;
            END;",
        )?;
        let stats_created = connection.execute(
            "INSERT OR IGNORE INTO catalog_stats (id, file_count, folder_count, used_bytes)
             VALUES (1, 0, 0, 0)",
            [],
        )?;
        if stats_created > 0 {
            let (files, folders, bytes): (i64, i64, i64) = connection.query_row(
                "SELECT
                    COALESCE(SUM(CASE WHEN is_directory = 0 THEN 1 ELSE 0 END), 0),
                    COALESCE(SUM(CASE WHEN is_directory = 1 THEN 1 ELSE 0 END), 0),
                    COALESCE(SUM(CASE WHEN is_directory = 0 THEN size_bytes ELSE 0 END), 0)
                 FROM files",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )?;
            connection.execute(
                "UPDATE catalog_stats
                 SET file_count = ?1, folder_count = ?2, used_bytes = ?3
                 WHERE id = 1",
                params![files, folders, bytes],
            )?;
        }
        connection.pragma_update(None, "user_version", SCHEMA_VERSION)?;

        Ok(Self {
            connection: Arc::new(Mutex::new(connection)),
            database_path,
        })
    }

    /// Indexes regular files and directories without following symlinks.
    /// A failed scan rolls back and leaves the previous complete snapshot intact.
    pub fn scan_root(&self, root: impl AsRef<Path>) -> Result<ScanSummary, CatalogError> {
        fs::create_dir_all(root.as_ref())?;
        let root = fs::canonicalize(root.as_ref())?;
        let generation = Uuid::new_v4().to_string();

        // Use a dedicated connection so normal catalog reads are not held behind
        // a filesystem walk. WAL readers keep seeing the last committed snapshot.
        let mut connection = Connection::open(&self.database_path)?;
        connection.busy_timeout(Duration::from_secs(10))?;
        connection.pragma_update(None, "synchronous", "NORMAL")?;
        connection.pragma_update(None, "cache_size", -1024_i64)?;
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

                if summary.indexed_entries >= 1_000_000 {
                    return Err(CatalogError::IndexLimitExceeded);
                }
                summary.indexed_entries += 1;
                summary.file_bytes = summary.file_bytes.saturating_add(size_bytes);
                if is_directory {
                    stack.push(entry_path);
                }
            }
        }

        drop(insert);
        transaction.execute(
            "DELETE FROM files WHERE scan_generation != ?1",
            params![generation],
        )?;
        transaction.commit()?;
        Ok(summary)
    }

    pub fn list(
        &self,
        parent_path: Option<&str>,
        query: &str,
        view: CatalogView,
    ) -> Result<CatalogListing, CatalogError> {
        self.list_after(parent_path, query, view, None)
    }

    /// Reads the next bounded page using the last row as a keyset cursor.
    /// Stable ordering prevents high-offset scans and avoids page drift when
    /// files are added or removed while the user browses.
    pub fn list_after(
        &self,
        parent_path: Option<&str>,
        query: &str,
        view: CatalogView,
        after: Option<&CatalogEntry>,
    ) -> Result<CatalogListing, CatalogError> {
        let connection = self.connection.lock().map_err(|_| CatalogError::Poisoned)?;
        let (ordering, type_filter, cursor_filter) = match view {
            CatalogView::All => (
                "CASE is_directory WHEN 1 THEN 0 ELSE 1 END, name COLLATE NOCASE, relative_path COLLATE BINARY",
                "",
                "AND (?3 IS NULL OR is_directory < ?5
                     OR (is_directory = ?5 AND (
                         name COLLATE NOCASE > ?4 COLLATE NOCASE
                         OR (name COLLATE NOCASE = ?4 COLLATE NOCASE
                             AND relative_path COLLATE BINARY > ?3 COLLATE BINARY)
                     )))",
            ),
            CatalogView::Recent => (
                "last_activity_unix_ms DESC, name COLLATE NOCASE, relative_path COLLATE BINARY",
                "",
                "AND (?3 IS NULL OR last_activity_unix_ms < ?6
                     OR (last_activity_unix_ms = ?6 AND (
                         name COLLATE NOCASE > ?4 COLLATE NOCASE
                         OR (name COLLATE NOCASE = ?4 COLLATE NOCASE
                             AND relative_path COLLATE BINARY > ?3 COLLATE BINARY)
                     )))",
            ),
            CatalogView::Favorites => (
                "CASE is_directory WHEN 1 THEN 0 ELSE 1 END, name COLLATE NOCASE, relative_path COLLATE BINARY",
                "",
                "AND (?3 IS NULL OR is_directory < ?5
                     OR (is_directory = ?5 AND (
                         name COLLATE NOCASE > ?4 COLLATE NOCASE
                         OR (name COLLATE NOCASE = ?4 COLLATE NOCASE
                             AND relative_path COLLATE BINARY > ?3 COLLATE BINARY)
                     )))",
            ),
            CatalogView::Images => (
                "name COLLATE NOCASE, relative_path COLLATE BINARY",
                "AND is_directory = 0 AND (lower(name) LIKE '%.png' OR lower(name) LIKE '%.jpg' OR lower(name) LIKE '%.jpeg' OR lower(name) LIKE '%.webp' OR lower(name) LIKE '%.gif' OR lower(name) LIKE '%.bmp' OR lower(name) LIKE '%.tif' OR lower(name) LIKE '%.tiff' OR lower(name) LIKE '%.heic' OR lower(name) LIKE '%.svg')",
                "AND (?3 IS NULL OR name COLLATE NOCASE > ?4 COLLATE NOCASE
                     OR (name COLLATE NOCASE = ?4 COLLATE NOCASE
                         AND relative_path COLLATE BINARY > ?3 COLLATE BINARY))",
            ),
            CatalogView::Documents => (
                "name COLLATE NOCASE, relative_path COLLATE BINARY",
                "AND is_directory = 0 AND (lower(name) LIKE '%.pdf' OR lower(name) LIKE '%.doc' OR lower(name) LIKE '%.docx' OR lower(name) LIKE '%.odt' OR lower(name) LIKE '%.rtf' OR lower(name) LIKE '%.txt' OR lower(name) LIKE '%.md' OR lower(name) LIKE '%.pages' OR lower(name) LIKE '%.csv' OR lower(name) LIKE '%.xls' OR lower(name) LIKE '%.xlsx')",
                "AND (?3 IS NULL OR name COLLATE NOCASE > ?4 COLLATE NOCASE
                     OR (name COLLATE NOCASE = ?4 COLLATE NOCASE
                         AND relative_path COLLATE BINARY > ?3 COLLATE BINARY))",
            ),
            CatalogView::Media => (
                "name COLLATE NOCASE, relative_path COLLATE BINARY",
                "AND is_directory = 0 AND (lower(name) LIKE '%.mp4' OR lower(name) LIKE '%.mov' OR lower(name) LIKE '%.mkv' OR lower(name) LIKE '%.webm' OR lower(name) LIKE '%.avi' OR lower(name) LIKE '%.mp3' OR lower(name) LIKE '%.wav' OR lower(name) LIKE '%.flac' OR lower(name) LIKE '%.aac' OR lower(name) LIKE '%.ogg' OR lower(name) LIKE '%.m4a')",
                "AND (?3 IS NULL OR name COLLATE NOCASE > ?4 COLLATE NOCASE
                     OR (name COLLATE NOCASE = ?4 COLLATE NOCASE
                         AND relative_path COLLATE BINARY > ?3 COLLATE BINARY))",
            ),
        };
        let sql = format!(
            "SELECT id, name, relative_path, parent_path, is_directory, size_bytes,
                    modified_unix_ms, last_activity_unix_ms, starred
             FROM files
             WHERE (?1 IS NULL OR parent_path = ?1)
               AND (?2 = '' OR instr(lower(name), lower(?2)) > 0)
               AND (?7 = 0 OR last_activity_unix_ms > 0)
               AND (?8 = 0 OR starred = 1)
               {type_filter}
               {cursor_filter}
             ORDER BY {ordering}
             LIMIT ?9"
        );
        let recent = if view == CatalogView::Recent { 1_i64 } else { 0_i64 };
        let favorites = if view == CatalogView::Favorites { 1_i64 } else { 0_i64 };
        let mut statement = connection.prepare(&sql)?;
        let rows = statement.query_map(
            params![
                parent_path,
                query.trim(),
                after.map(|entry| entry.relative_path.as_str()),
                after.map(|entry| entry.name.as_str()),
                after.map(|entry| if entry.is_directory { 1_i64 } else { 0_i64 }).unwrap_or(0),
                after.map(|entry| entry.last_activity_unix_ms.min(i64::MAX as u64) as i64).unwrap_or(0),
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

    /// Inserts or updates one filesystem entry without walking the rest of the vault.
    /// The caller should pass a normalized vault-relative path.
    pub fn upsert_path(
        &self,
        root: impl AsRef<Path>,
        relative_path: &str,
    ) -> Result<bool, CatalogError> {
        let relative = Path::new(relative_path);
        if relative.as_os_str().is_empty()
            || relative
                .components()
                .any(|component| !matches!(component, Component::Normal(_)))
        {
            return Ok(false);
        }

        let root = fs::canonicalize(root.as_ref())?;
        let candidate = root.join(relative);
        let link_metadata = match fs::symlink_metadata(&candidate) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
            Err(error) => return Err(error.into()),
        };
        let file_type = link_metadata.file_type();
        if file_type.is_symlink() || (!file_type.is_file() && !file_type.is_dir()) {
            return Ok(false);
        }

        let canonical = fs::canonicalize(&candidate)?;
        if !canonical.starts_with(&root) {
            return Ok(false);
        }
        let metadata = fs::metadata(&canonical)?;
        let relative_path = normalize_path(relative);
        let parent_path = relative.parent().map(normalize_path).unwrap_or_default();
        let name = relative
            .file_name()
            .map(|value| value.to_string_lossy().into_owned())
            .unwrap_or_default();
        let is_directory = metadata.is_dir();
        let size_bytes = if is_directory { 0 } else { metadata.len() };
        let modified_unix_ms = metadata
            .modified()
            .ok()
            .and_then(|value| value.duration_since(UNIX_EPOCH).ok())
            .map(|value| value.as_millis().min(i64::MAX as u128) as u64)
            .unwrap_or_default();

        let connection = self.connection.lock().map_err(|_| CatalogError::Poisoned)?;
        connection.execute(
            "INSERT INTO files (
                id, relative_path, parent_path, name, is_directory, size_bytes,
                modified_unix_ms, scan_generation
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'mutation')
             ON CONFLICT(relative_path) DO UPDATE SET
                parent_path = excluded.parent_path,
                name = excluded.name,
                is_directory = excluded.is_directory,
                size_bytes = excluded.size_bytes,
                modified_unix_ms = excluded.modified_unix_ms",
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
        Ok(true)
    }

    /// Indexes one restored folder subtree without scanning unrelated vault paths.
    pub fn upsert_subtree(
        &self,
        root: impl AsRef<Path>,
        relative_path: &str,
    ) -> Result<usize, CatalogError> {
        let root = fs::canonicalize(root.as_ref())?;
        let relative = Path::new(relative_path);
        if relative.as_os_str().is_empty()
            || relative
                .components()
                .any(|component| !matches!(component, Component::Normal(_)))
        {
            return Ok(0);
        }

        let first = root.join(relative);
        let metadata = fs::symlink_metadata(&first)?;
        if metadata.file_type().is_symlink() || (!metadata.is_file() && !metadata.is_dir()) {
            return Ok(0);
        }
        let canonical = fs::canonicalize(&first)?;
        if !canonical.starts_with(&root) {
            return Ok(0);
        }

        let mut stack = vec![relative.to_path_buf()];
        let mut indexed = 0usize;
        while let Some(current) = stack.pop() {
            let candidate = root.join(&current);
            let metadata = match fs::symlink_metadata(&candidate) {
                Ok(metadata) => metadata,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
                Err(error) => return Err(error.into()),
            };
            let file_type = metadata.file_type();
            if file_type.is_symlink() || (!file_type.is_file() && !file_type.is_dir()) {
                continue;
            }

            let normalized = normalize_path(&current);
            if self.upsert_path(&root, &normalized)? {
                indexed += 1;
            }
            if file_type.is_dir() {
                for entry in fs::read_dir(&candidate)? {
                    let entry = entry?;
                    let name = entry.file_name().to_string_lossy().into_owned();
                    if name.is_empty() || name.ends_with(".partial") || name == ".cloud" {
                        continue;
                    }
                    let child_type = entry.file_type()?;
                    if child_type.is_symlink() || (!child_type.is_file() && !child_type.is_dir()) {
                        continue;
                    }
                    stack.push(current.join(name));
                }
            }
        }
        Ok(indexed)
    }

    /// Removes a file or folder and every catalog entry below its path.
    pub fn remove_prefix(&self, relative_path: &str) -> Result<usize, CatalogError> {
        let path = relative_path.trim_matches('/');
        if path.is_empty()
            || Path::new(path)
                .components()
                .any(|component| !matches!(component, Component::Normal(_)))
        {
            return Ok(0);
        }

        let connection = self.connection.lock().map_err(|_| CatalogError::Poisoned)?;
        let removed = connection.execute(
            "DELETE FROM files
             WHERE relative_path = ?1
                OR substr(relative_path, 1, length(?1) + 1) = ?1 || '/'",
            params![path],
        )?;
        Ok(removed)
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

    /// Moves a catalog path prefix while retaining stable IDs, favorites and recent timestamps.
    pub fn rename_prefix(&self, from: &str, to: &str) -> Result<(), CatalogError> {
        let from = from.trim_end_matches('/');
        let to = to.trim_end_matches('/');
        if from.is_empty() || to.is_empty() || from == to {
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

        for old_path in affected {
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

        transaction.commit()?;
        Ok(())
    }

    fn store_hash_batch(
        &self,
        records: &[HashCacheRecord],
        scan_generation: &str,
    ) -> Result<(), CatalogError> {
        if records.is_empty() {
            return Ok(());
        }

        let mut connection = self.connection.lock().map_err(|_| CatalogError::Poisoned)?;
        let transaction =
            connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        {
            let mut statement = transaction.prepare_cached(
                "INSERT INTO file_hash_cache (
                    relative_path, size_bytes, modified_unix_ns, content_hash, scan_generation
                 ) VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(relative_path) DO UPDATE SET
                    size_bytes = excluded.size_bytes,
                    modified_unix_ns = excluded.modified_unix_ns,
                    content_hash = excluded.content_hash,
                    scan_generation = excluded.scan_generation",
            )?;
            for record in records {
                statement.execute(params![
                    record.relative_path,
                    record.size_bytes.min(i64::MAX as u64) as i64,
                    record.modified_unix_ns,
                    record.content_hash,
                    scan_generation
                ])?;
            }
        }
        transaction.commit()?;
        Ok(())
    }

    #[cfg(test)]
    fn hash_cache_count(&self) -> Result<usize, CatalogError> {
        let connection = self.connection.lock().map_err(|_| CatalogError::Poisoned)?;
        let count: i64 = connection.query_row(
            "SELECT COUNT(*) FROM file_hash_cache",
            [],
            |row| row.get(0),
        )?;
        Ok(count.max(0) as usize)
    }

    /// Finds exact-content duplicates using a size prefilter and a persistent hash cache.
    ///
    /// Candidate rows are fetched in small batches. File bytes are streamed through one
    /// reusable buffer, and a digest is reused only while both size and nanosecond mtime
    /// still match. The scan token prevents stale cache rows from appearing as matches
    /// when a file has been changed or removed outside Cloud.
    pub fn duplicate_listing(
        &self,
        root: impl AsRef<Path>,
        query: &str,
    ) -> Result<CatalogListing, CatalogError> {
        const HASH_BATCH: usize = 96;
        const HASH_BUFFER_BYTES: usize = 1024 * 1024;

        let root = fs::canonicalize(root.as_ref())?;
        let query = query.trim();
        let generation = Uuid::new_v4().to_string();

        let candidate_sizes = {
            let connection = self.connection.lock().map_err(|_| CatalogError::Poisoned)?;
            let mut statement = connection.prepare(
                "SELECT size_bytes
                 FROM files
                 WHERE is_directory = 0
                   AND (?1 = '' OR instr(lower(name), lower(?1)) > 0)
                 GROUP BY size_bytes
                 HAVING COUNT(*) > 1
                 ORDER BY size_bytes DESC",
            )?;
            statement
                .query_map(params![query], |row| row.get::<_, i64>(0))?
                .collect::<Result<Vec<_>, _>>()?
        };

        let mut buffer = vec![0_u8; HASH_BUFFER_BYTES];

        for size in candidate_sizes {
            let mut last_path: Option<String> = None;
            loop {
                let batch = {
                    let connection = self.connection.lock().map_err(|_| CatalogError::Poisoned)?;
                    let mut statement = connection.prepare(
                        "SELECT f.id, f.name, f.relative_path, f.parent_path, f.is_directory,
                                f.size_bytes, f.modified_unix_ms, f.last_activity_unix_ms,
                                f.starred, h.content_hash, h.modified_unix_ns
                         FROM files f
                         LEFT JOIN file_hash_cache h ON h.relative_path = f.relative_path
                         WHERE f.is_directory = 0
                           AND f.size_bytes = ?1
                           AND (?2 = '' OR instr(lower(f.name), lower(?2)) > 0)
                           AND (?3 IS NULL OR f.relative_path COLLATE BINARY > ?3 COLLATE BINARY)
                         ORDER BY f.relative_path COLLATE BINARY
                         LIMIT ?4",
                    )?;
                    let rows = statement.query_map(
                        params![size, query, last_path.as_deref(), HASH_BATCH as i64],
                        |row| {
                            let entry = row_to_entry(row)?;
                            let cached_hash: Option<String> = row.get(9)?;
                            let cached_modified: Option<i64> = row.get(10)?;
                            Ok((entry, cached_hash, cached_modified))
                        },
                    )?;
                    rows.collect::<Result<Vec<_>, _>>()?
                };

                if batch.is_empty() {
                    break;
                }

                last_path = batch.last().map(|(entry, _, _)| entry.relative_path.clone());
                let mut verified = Vec::with_capacity(batch.len());

                for (entry, cached_hash, cached_modified) in batch {
                    let candidate = root.join(&entry.relative_path);
                    let Ok(link_metadata) = fs::symlink_metadata(&candidate) else {
                        continue;
                    };
                    if link_metadata.file_type().is_symlink() || !link_metadata.is_file() {
                        continue;
                    }

                    let Ok(canonical) = fs::canonicalize(&candidate) else {
                        continue;
                    };
                    if !canonical.starts_with(&root) {
                        continue;
                    }

                    let Ok(before) = fs::metadata(&canonical) else {
                        continue;
                    };
                    if !before.is_file() || before.len() != entry.size_bytes {
                        continue;
                    }
                    let modified_ns = before
                        .modified()
                        .ok()
                        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                        .map(|time| time.as_nanos().min(i64::MAX as u128) as i64);
                    let Some(modified_ns) = modified_ns else {
                        continue;
                    };

                    let digest = match (cached_hash, cached_modified) {
                        (Some(digest), Some(cached_ns)) if cached_ns == modified_ns => digest,
                        _ => {
                            let Ok(file) = fs::File::open(&canonical) else {
                                continue;
                            };
                            let mut reader = BufReader::with_capacity(HASH_BUFFER_BYTES, file);
                            let mut hasher = blake3::Hasher::new();
                            let mut failed = false;
                            loop {
                                match reader.read(&mut buffer) {
                                    Ok(0) => break,
                                    Ok(read) => {
                                        hasher.update(&buffer[..read]);
                                    }
                                    Err(_) => {
                                        failed = true;
                                        break;
                                    }
                                }
                            }
                            if failed {
                                continue;
                            }

                            let Ok(after) = fs::metadata(&canonical) else {
                                continue;
                            };
                            let after_modified_ns = after
                                .modified()
                                .ok()
                                .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                                .map(|time| time.as_nanos().min(i64::MAX as u128) as i64);
                            if after.len() != before.len()
                                || after_modified_ns != Some(modified_ns)
                            {
                                continue;
                            }

                            hasher.finalize().to_hex().to_string()
                        }
                    };

                    verified.push(HashCacheRecord {
                        relative_path: entry.relative_path,
                        size_bytes: entry.size_bytes,
                        modified_unix_ns: modified_ns,
                        content_hash: digest,
                    });
                }

                self.store_hash_batch(&verified, &generation)?;
            }
        }

        let connection = self.connection.lock().map_err(|_| CatalogError::Poisoned)?;
        let mut statement = connection.prepare(
            "SELECT f.id, f.name, f.relative_path, f.parent_path, f.is_directory,
                    f.size_bytes, f.modified_unix_ms, f.last_activity_unix_ms, f.starred,
                    COUNT(*) OVER (PARTITION BY h.content_hash) AS duplicate_count
             FROM files f
             INNER JOIN file_hash_cache h ON h.relative_path = f.relative_path
             WHERE h.scan_generation = ?1
               AND h.content_hash IN (
                   SELECT content_hash
                   FROM file_hash_cache
                   WHERE scan_generation = ?1
                   GROUP BY content_hash
                   HAVING COUNT(*) > 1
               )
             ORDER BY duplicate_count DESC, f.size_bytes DESC, f.relative_path
             LIMIT ?2",
        )?;
        let rows = statement.query_map(
            params![generation, MAX_LIST_ENTRIES as i64 + 1],
            |row| {
                let mut entry = row_to_entry(row)?;
                entry.duplicate_count = row.get::<_, i64>(9)?.max(0) as usize;
                Ok(entry)
            },
        )?;
        let mut duplicates = rows.collect::<Result<Vec<_>, _>>()?;
        let truncated = duplicates.len() > MAX_LIST_ENTRIES;
        duplicates.truncate(MAX_LIST_ENTRIES);
        Ok(CatalogListing {
            entries: duplicates,
            truncated,
        })
    }

    pub fn stats(&self) -> Result<CatalogStats, CatalogError> {
        let connection = self.connection.lock().map_err(|_| CatalogError::Poisoned)?;
        let (files, folders, bytes): (i64, i64, i64) = connection.query_row(
            "SELECT file_count, folder_count, used_bytes
             FROM catalog_stats
             WHERE id = 1",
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
        duplicate_count: 0,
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
    fn smart_collections_filter_by_file_type() {
        let temporary = tempfile::tempdir().expect("temp dir");
        let root = temporary.path().join("vault");
        fs::create_dir_all(&root).expect("vault");
        fs::write(root.join("photo.png"), b"image").expect("image");
        fs::write(root.join("report.pdf"), b"document").expect("document");
        fs::write(root.join("movie.mp4"), b"media").expect("media");
        fs::write(root.join("archive.zip"), b"other").expect("archive");

        let catalog = Catalog::open(temporary.path().join("catalog.sqlite3")).expect("catalog");
        catalog.scan_root(&root).expect("scan");

        assert_eq!(
            catalog
                .list(None, "", CatalogView::Images)
                .expect("images")
                .entries[0]
                .name,
            "photo.png"
        );
        assert_eq!(
            catalog
                .list(None, "", CatalogView::Documents)
                .expect("documents")
                .entries[0]
                .name,
            "report.pdf"
        );
        assert_eq!(
            catalog
                .list(None, "", CatalogView::Media)
                .expect("media")
                .entries[0]
                .name,
            "movie.mp4"
        );
    }

    #[test]
    fn duplicate_detection_groups_exact_content_with_size_prefilter() {
        let temporary = tempfile::tempdir().expect("temp dir");
        let root = temporary.path().join("vault");
        fs::create_dir_all(&root).expect("vault");
        fs::write(root.join("first.bin"), b"same content").expect("first");
        fs::write(root.join("second.bin"), b"same content").expect("second");
        fs::write(root.join("different.bin"), b"other file!").expect("different");

        let catalog = Catalog::open(temporary.path().join("catalog.sqlite3")).expect("catalog");
        catalog.scan_root(&root).expect("scan");

        let duplicates = catalog.duplicate_listing(&root, "").expect("duplicates");
        assert_eq!(duplicates.entries.len(), 2);
        assert!(
            duplicates
                .entries
                .iter()
                .all(|entry| entry.duplicate_count == 2)
        );
        assert!(
            duplicates
                .entries
                .iter()
                .all(|entry| entry.name != "different.bin")
        );
    }

    #[test]
    fn duplicate_scan_persists_hashes_and_reuses_them() {
        let temporary = tempfile::tempdir().expect("temp dir");
        let root = temporary.path().join("vault");
        fs::create_dir_all(&root).expect("vault");
        fs::write(root.join("first.bin"), b"same content").expect("first");
        fs::write(root.join("second.bin"), b"same content").expect("second");
        let database = temporary.path().join("catalog.sqlite3");
        let catalog = Catalog::open(&database).expect("catalog");
        catalog.scan_root(&root).expect("catalog scan");

        let first = catalog.duplicate_listing(&root, "").expect("first scan");
        assert_eq!(first.entries.len(), 2);
        assert_eq!(catalog.hash_cache_count().expect("cache count"), 2);

        let second = catalog.duplicate_listing(&root, "").expect("cached scan");
        assert_eq!(second.entries.len(), 2);
        assert_eq!(catalog.hash_cache_count().expect("cache count"), 2);
    }

    #[test]
    fn content_hash_cache_is_invalidated_when_file_metadata_changes() {
        let temporary = tempfile::tempdir().expect("temp dir");
        let root = temporary.path().join("vault");
        fs::create_dir_all(&root).expect("vault");
        fs::write(root.join("same-a.bin"), b"same").expect("first");
        fs::write(root.join("same-b.bin"), b"same").expect("second");
        let catalog = Catalog::open(temporary.path().join("catalog.sqlite3")).expect("catalog");
        catalog.scan_root(&root).expect("scan");
        assert_eq!(
            catalog
                .duplicate_listing(&root, "")
                .expect("hash scan")
                .entries
                .len(),
            2
        );
        assert_eq!(catalog.hash_cache_count().expect("cache count"), 2);

        fs::write(root.join("same-b.bin"), b"new").expect("change file");
        catalog
            .upsert_path(&root, "same-b.bin")
            .expect("update catalog metadata");
        assert_eq!(catalog.hash_cache_count().expect("stale hash removed"), 1);
        assert!(
            catalog
                .duplicate_listing(&root, "")
                .expect("second hash scan")
                .entries
                .is_empty()
        );
    }

    #[test]
    fn catalog_pages_are_bounded_and_do_not_repeat_entries() {
        let temporary = tempfile::tempdir().expect("temp dir");
        let root = temporary.path().join("vault");
        fs::create_dir_all(&root).expect("vault");
        for index in 0..(MAX_LIST_ENTRIES * 2 + 7) {
            fs::write(root.join(format!("{index:05}.txt")), b"x").expect("file");
        }
        let catalog = Catalog::open(temporary.path().join("catalog.sqlite3")).expect("catalog");
        catalog.scan_root(&root).expect("scan");

        let first = catalog
            .list_page(Some(""), "", CatalogView::All, 0)
            .expect("first page");
        let second = catalog
            .list_page(Some(""), "", CatalogView::All, MAX_LIST_ENTRIES)
            .expect("second page");
        let third = catalog
            .list_page(
                Some(""),
                "",
                CatalogView::All,
                MAX_LIST_ENTRIES * 2,
            )
            .expect("third page");

        assert_eq!(first.entries.len(), MAX_LIST_ENTRIES);
        assert_eq!(second.entries.len(), MAX_LIST_ENTRIES);
        assert_eq!(third.entries.len(), 7);
        assert!(first.truncated);
        assert!(second.truncated);
        assert!(!third.truncated);
        assert_ne!(first.entries[0].relative_path, second.entries[0].relative_path);
        assert_ne!(second.entries[0].relative_path, third.entries[0].relative_path);
    }

    #[test]
    fn catalog_keyset_pages_are_bounded_and_do_not_repeat_entries() {
        let temporary = tempfile::tempdir().expect("temp dir");
        let root = temporary.path().join("vault");
        fs::create_dir_all(&root).expect("vault");
        for index in 0..(MAX_LIST_ENTRIES * 2 + 7) {
            fs::write(root.join(format!("{index:05}.txt")), b"x").expect("file");
        }
        let catalog = Catalog::open(temporary.path().join("catalog.sqlite3")).expect("catalog");
        catalog.scan_root(&root).expect("scan");

        let first = catalog
            .list_after(Some(""), "", CatalogView::All, None)
            .expect("first page");
        let after_first = first.entries.last().expect("cursor").clone();
        let second = catalog
            .list_after(Some(""), "", CatalogView::All, Some(&after_first))
            .expect("second page");
        let after_second = second.entries.last().expect("cursor").clone();
        let third = catalog
            .list_after(Some(""), "", CatalogView::All, Some(&after_second))
            .expect("third page");

        assert_eq!(first.entries.len(), MAX_LIST_ENTRIES);
        assert_eq!(second.entries.len(), MAX_LIST_ENTRIES);
        assert_eq!(third.entries.len(), 7);
        assert!(first.truncated);
        assert!(second.truncated);
        assert!(!third.truncated);
        assert!(
            first.entries.last().unwrap().relative_path.as_str()
                < second.entries[0].relative_path.as_str()
        );
        assert!(
            second.entries.last().unwrap().relative_path.as_str()
                < third.entries[0].relative_path.as_str()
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
    #[test]
    fn targeted_catalog_mutations_upsert_and_remove_subtrees() {
        let temporary = tempfile::tempdir().expect("temporary directory");
        let root = temporary.path().join("vault");
        fs::create_dir_all(root.join("Projects")).expect("project directory");
        fs::write(root.join("Projects/plan.md"), b"first").expect("file");

        let database = temporary.path().join("catalog.sqlite3");
        let catalog = Catalog::open(&database).expect("catalog opens");
        assert!(
            catalog
                .upsert_path(&root, "Projects")
                .expect("folder indexes")
        );
        assert!(
            catalog
                .upsert_path(&root, "Projects/plan.md")
                .expect("file indexes")
        );

        let listing = catalog
            .list(Some("Projects"), "", CatalogView::All)
            .expect("folder listing");
        assert_eq!(listing.entries.len(), 1);
        assert_eq!(listing.entries[0].name, "plan.md");
        assert_eq!(listing.entries[0].size_bytes, 5);
        assert_eq!(
            catalog.stats().expect("stats"),
            CatalogStats {
                file_count: 1,
                folder_count: 1,
                used_bytes: 5,
            }
        );

        fs::write(root.join("Projects/plan.md"), b"updated content").expect("file updated");
        catalog
            .upsert_path(&root, "Projects/plan.md")
            .expect("file metadata refreshes");
        let listing = catalog
            .list(Some("Projects"), "", CatalogView::All)
            .expect("updated folder listing");
        assert_eq!(listing.entries[0].size_bytes, 15);
        assert_eq!(catalog.stats().expect("updated stats").used_bytes, 15);

        assert_eq!(
            catalog.remove_prefix("Projects").expect("subtree removed"),
            2
        );
        let listing = catalog
            .list(None, "", CatalogView::All)
            .expect("empty catalog listing");
        assert!(listing.entries.is_empty());
        assert_eq!(
            catalog.stats().expect("empty stats"),
            CatalogStats::default()
        );
    }

    #[test]
    fn upgrades_legacy_catalog_and_backfills_stats() {
        let temporary = tempfile::tempdir().expect("temporary directory");
        let database = temporary.path().join("catalog.sqlite3");
        {
            let connection = Connection::open(&database).expect("legacy database opens");
            connection
                .execute_batch(
                    "CREATE TABLE files (
                        id TEXT NOT NULL PRIMARY KEY,
                        relative_path TEXT NOT NULL UNIQUE,
                        parent_path TEXT NOT NULL,
                        name TEXT NOT NULL,
                        is_directory INTEGER NOT NULL,
                        size_bytes INTEGER NOT NULL DEFAULT 0,
                        modified_unix_ms INTEGER NOT NULL DEFAULT 0,
                        last_activity_unix_ms INTEGER NOT NULL DEFAULT 0,
                        starred INTEGER NOT NULL DEFAULT 0,
                        scan_generation TEXT NOT NULL
                    );
                    INSERT INTO files (
                        id, relative_path, parent_path, name, is_directory,
                        size_bytes, scan_generation
                    ) VALUES ('legacy', 'legacy.txt', '', 'legacy.txt', 0, 7, 'old');
                    PRAGMA user_version = 1;",
                )
                .expect("legacy schema created");
        }

        let catalog = Catalog::open(&database).expect("legacy catalog upgrades");
        assert_eq!(
            catalog.stats().expect("migrated stats"),
            CatalogStats {
                file_count: 1,
                folder_count: 0,
                used_bytes: 7,
            }
        );

        let root = temporary.path().join("vault");
        fs::create_dir_all(&root).expect("vault created");
        fs::write(root.join("new.txt"), b"new").expect("new file");
        catalog
            .upsert_path(&root, "new.txt")
            .expect("new path indexed");
        assert_eq!(
            catalog.stats().expect("stats after mutation"),
            CatalogStats {
                file_count: 2,
                folder_count: 0,
                used_bytes: 10,
            }
        );
    }

    #[test]
    fn indexes_restored_folder_subtrees_without_following_symlinks() {
        let temporary = tempfile::tempdir().expect("temporary directory");
        let root = temporary.path().join("vault");
        fs::create_dir_all(root.join("Restored/nested")).expect("nested directories");
        fs::write(root.join("Restored/nested/note.txt"), b"restore").expect("file");
        let catalog = Catalog::open(temporary.path().join("catalog.sqlite3")).expect("catalog");

        assert_eq!(
            catalog
                .upsert_subtree(&root, "Restored")
                .expect("subtree indexing"),
            3
        );
        let listing = catalog
            .list(Some("Restored/nested"), "", CatalogView::All)
            .expect("nested listing");
        assert_eq!(listing.entries.len(), 1);
        assert_eq!(listing.entries[0].name, "note.txt");
        assert_eq!(
            catalog.stats().expect("stats"),
            CatalogStats {
                file_count: 1,
                folder_count: 2,
                used_bytes: 7,
            }
        );
    }
}
