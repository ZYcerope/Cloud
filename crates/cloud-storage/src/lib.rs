//! Local-first vault with safe paths, bounded streaming and directory operations.

use std::{
    path::{Component, Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use thiserror::Error;
use tokio::{
    fs::{self, OpenOptions},
    io::{AsyncRead, AsyncReadExt, AsyncWriteExt},
};
use uuid::Uuid;

pub const MAX_DIRECTORY_ENTRIES: usize = 2_000;
pub const MAX_PREVIEW_BYTES: usize = 32 * 1024;
pub const MAX_SNAPSHOTS_PER_FILE: usize = 25;

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("path must be a non-empty relative path without parent traversal")]
    UnsafePath,
    #[error("resolved path escaped the configured vault")]
    OutsideVault,
    #[error("the destination already exists")]
    AlreadyExists,
    #[error("the selected path is not a directory")]
    NotDirectory,
    #[error("trash item metadata is missing or invalid")]
    InvalidTrashEntry,
    #[error("version snapshot is missing or invalid")]
    InvalidSnapshot,
    #[error("snapshots can only be created for regular files")]
    SnapshotRequiresFile,
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirectoryEntry {
    pub name: String,
    pub relative_path: String,
    pub is_directory: bool,
    pub size_bytes: u64,
    pub modified_unix_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirectoryListing {
    pub entries: Vec<DirectoryEntry>,
    pub truncated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrashEntry {
    pub id: String,
    pub name: String,
    pub original_path: String,
    pub is_directory: bool,
    pub size_bytes: u64,
    pub modified_unix_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotEntry {
    pub id: String,
    pub name: String,
    pub original_path: String,
    pub size_bytes: u64,
    pub created_unix_ms: u64,
}

#[derive(Debug, Clone)]
pub struct LocalVault {
    root: PathBuf,
}

impl LocalVault {
    pub async fn open(root: impl AsRef<Path>) -> Result<Self, StorageError> {
        fs::create_dir_all(root.as_ref()).await?;
        let root = fs::canonicalize(root.as_ref()).await?;
        Ok(Self { root })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    fn resolve_relative(&self, relative: impl AsRef<Path>) -> Result<PathBuf, StorageError> {
        let relative = relative.as_ref();
        if relative.as_os_str().is_empty() || relative.is_absolute() {
            return Err(StorageError::UnsafePath);
        }

        for component in relative.components() {
            match component {
                Component::Normal(_) => {}
                _ => return Err(StorageError::UnsafePath),
            }
        }

        Ok(self.root.join(relative))
    }

    async fn checked_parent(&self, path: &Path) -> Result<PathBuf, StorageError> {
        let parent = path.parent().ok_or(StorageError::UnsafePath)?;
        fs::create_dir_all(parent).await?;
        let canonical = fs::canonicalize(parent).await?;
        if !canonical.starts_with(&self.root) {
            return Err(StorageError::OutsideVault);
        }
        Ok(canonical)
    }

    async fn checked_directory(&self, relative: impl AsRef<Path>) -> Result<PathBuf, StorageError> {
        let relative = relative.as_ref();
        let candidate = if relative.as_os_str().is_empty() {
            self.root.clone()
        } else {
            self.resolve_relative(relative)?
        };
        let canonical = fs::canonicalize(candidate).await?;
        if !canonical.starts_with(&self.root) {
            return Err(StorageError::OutsideVault);
        }
        if !fs::metadata(&canonical).await?.is_dir() {
            return Err(StorageError::NotDirectory);
        }
        Ok(canonical)
    }

    /// Returns a bounded, sorted snapshot of one directory. Symlinks are not followed.
    pub async fn list_directory(
        &self,
        relative: impl AsRef<Path>,
    ) -> Result<DirectoryListing, StorageError> {
        let directory = self.checked_directory(relative).await?;
        let mut reader = fs::read_dir(directory).await?;
        let mut entries = Vec::new();
        let mut truncated = false;

        while let Some(entry) = reader.next_entry().await? {
            let name = entry.file_name();
            if name == ".cloud" {
                continue;
            }

            let file_type = entry.file_type().await?;
            if file_type.is_symlink() {
                continue;
            }

            if entries.len() == MAX_DIRECTORY_ENTRIES {
                truncated = true;
                break;
            }

            let metadata = entry.metadata().await?;
            let relative_path = entry
                .path()
                .strip_prefix(&self.root)
                .map_err(|_| StorageError::OutsideVault)?
                .to_string_lossy()
                .into_owned();
            let modified_unix_ms = metadata
                .modified()
                .ok()
                .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                .map(|duration| duration.as_millis().min(u64::MAX as u128) as u64)
                .unwrap_or_default();

            entries.push(DirectoryEntry {
                name: name.to_string_lossy().into_owned(),
                relative_path,
                is_directory: file_type.is_dir(),
                size_bytes: if file_type.is_file() {
                    metadata.len()
                } else {
                    0
                },
                modified_unix_ms,
            });
        }

        entries.sort_by(|left, right| {
            right
                .is_directory
                .cmp(&left.is_directory)
                .then_with(|| left.name.to_lowercase().cmp(&right.name.to_lowercase()))
        });

        Ok(DirectoryListing { entries, truncated })
    }

    /// Creates a single directory inside an existing vault directory.
    pub async fn create_directory(&self, relative: impl AsRef<Path>) -> Result<(), StorageError> {
        let destination = self.resolve_relative(relative)?;
        let parent = self.checked_parent(&destination).await?;
        let name = destination.file_name().ok_or(StorageError::UnsafePath)?;
        let destination = parent.join(name);

        if fs::symlink_metadata(&destination).await.is_ok() {
            return Err(StorageError::AlreadyExists);
        }

        fs::create_dir(destination).await?;
        Ok(())
    }

    /// Renames or moves an item without following a symlink at the source.
    pub async fn rename(
        &self,
        from: impl AsRef<Path>,
        to: impl AsRef<Path>,
    ) -> Result<(), StorageError> {
        let source = self.resolve_relative(from)?;
        let destination = self.resolve_relative(to)?;
        let source_parent = self.checked_parent(&source).await?;
        let destination_parent = self.checked_parent(&destination).await?;
        let source_name = source.file_name().ok_or(StorageError::UnsafePath)?;
        let destination_name = destination.file_name().ok_or(StorageError::UnsafePath)?;
        let source = source_parent.join(source_name);
        let destination = destination_parent.join(destination_name);

        let metadata = fs::symlink_metadata(&source).await?;
        if metadata.file_type().is_symlink() {
            return Err(StorageError::OutsideVault);
        }
        if fs::symlink_metadata(&destination).await.is_ok() {
            return Err(StorageError::AlreadyExists);
        }

        fs::rename(source, destination).await?;
        Ok(())
    }

    /// Removes a file or an empty directory. Non-empty folders are never recursively deleted.
    pub async fn remove(&self, relative: impl AsRef<Path>) -> Result<(), StorageError> {
        let path = self.resolve_relative(relative)?;
        let parent = self.checked_parent(&path).await?;
        let name = path.file_name().ok_or(StorageError::UnsafePath)?;
        let path = parent.join(name);
        let metadata = fs::symlink_metadata(&path).await?;

        if metadata.file_type().is_symlink() {
            fs::remove_file(path).await?;
        } else if metadata.is_dir() {
            fs::remove_dir(path).await?;
        } else {
            fs::remove_file(path).await?;
        }

        Ok(())
    }

    /// Creates a recoverable entry in the hidden application trash.
    ///
    /// The original relative path is stored in a sidecar file and the item is moved
    /// atomically on the same filesystem. Symlinks are rejected rather than followed.
    pub async fn move_to_trash(&self, relative: impl AsRef<Path>) -> Result<String, StorageError> {
        let relative = relative.as_ref();
        let original_path = relative
            .to_str()
            .ok_or(StorageError::InvalidTrashEntry)?
            .to_owned();
        let source = self.resolve_relative(relative)?;
        let source_parent = self.checked_parent(&source).await?;
        let source_name = source.file_name().ok_or(StorageError::UnsafePath)?;
        let source = source_parent.join(source_name);
        let metadata = fs::symlink_metadata(&source).await?;
        if metadata.file_type().is_symlink() {
            return Err(StorageError::OutsideVault);
        }

        let trash_directory = self.checked_trash_directory().await?;
        let id = Uuid::new_v4().to_string();
        let item_path = trash_directory.join(&id);
        let metadata_path = trash_directory.join(format!("{id}.path"));

        fs::write(&metadata_path, original_path.as_bytes()).await?;
        if let Err(error) = fs::rename(&source, &item_path).await {
            let _ = fs::remove_file(&metadata_path).await;
            return Err(StorageError::Io(error));
        }

        Ok(id)
    }

    /// Lists recoverable items without exposing the hidden trash directory to normal browsing.
    pub async fn list_trash(&self) -> Result<Vec<TrashEntry>, StorageError> {
        let directory = self.checked_trash_directory().await?;
        let mut reader = fs::read_dir(&directory).await?;
        let mut entries = Vec::new();

        while let Some(entry) = reader.next_entry().await? {
            let id = entry.file_name().to_string_lossy().into_owned();
            if Uuid::parse_str(&id).is_err() {
                continue;
            }

            let file_type = entry.file_type().await?;
            if file_type.is_symlink() {
                continue;
            }

            let metadata_path = directory.join(format!("{id}.path"));
            let original_path = match fs::read(&metadata_path).await {
                Ok(bytes) => match String::from_utf8(bytes) {
                    Ok(path) => path,
                    Err(_) => continue,
                },
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
                Err(error) => return Err(StorageError::Io(error)),
            };
            let original = PathBuf::from(&original_path);
            if self.resolve_relative(&original).is_err() {
                continue;
            }

            let Some(name) = original
                .file_name()
                .map(|value| value.to_string_lossy().into_owned())
            else {
                continue;
            };
            let metadata = entry.metadata().await?;
            let modified_unix_ms = metadata
                .modified()
                .ok()
                .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                .map(|duration| duration.as_millis().min(u64::MAX as u128) as u64)
                .unwrap_or_default();

            entries.push(TrashEntry {
                id,
                name,
                original_path,
                is_directory: file_type.is_dir(),
                size_bytes: if file_type.is_file() {
                    metadata.len()
                } else {
                    0
                },
                modified_unix_ms,
            });
        }

        entries.sort_by_key(|entry| std::cmp::Reverse(entry.modified_unix_ms));
        Ok(entries)
    }

    /// Restores an item to its original relative path. Existing destinations are never overwritten.
    pub async fn restore_from_trash(&self, id: &str) -> Result<(), StorageError> {
        if Uuid::parse_str(id).is_err() {
            return Err(StorageError::InvalidTrashEntry);
        }

        let directory = self.checked_trash_directory().await?;
        let source = directory.join(id);
        let metadata_path = directory.join(format!("{id}.path"));
        let original_path = String::from_utf8(fs::read(&metadata_path).await?)
            .map_err(|_| StorageError::InvalidTrashEntry)?;
        let destination = self.resolve_relative(&original_path)?;
        let source_metadata = fs::symlink_metadata(&source).await?;
        if source_metadata.file_type().is_symlink() {
            return Err(StorageError::OutsideVault);
        }

        let destination_parent = self.checked_parent(&destination).await?;
        let destination_name = destination.file_name().ok_or(StorageError::UnsafePath)?;
        let destination = destination_parent.join(destination_name);
        match fs::symlink_metadata(&destination).await {
            Ok(_) => return Err(StorageError::AlreadyExists),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(StorageError::Io(error)),
        }

        fs::rename(&source, &destination).await?;
        fs::remove_file(metadata_path).await?;
        Ok(())
    }

    /// Permanently removes a trashed file or an empty directory.
    /// Non-empty directories remain protected by the same safe-delete policy as the vault.
    pub async fn remove_from_trash(&self, id: &str) -> Result<(), StorageError> {
        if Uuid::parse_str(id).is_err() {
            return Err(StorageError::InvalidTrashEntry);
        }

        let directory = self.checked_trash_directory().await?;
        let path = directory.join(id);
        let metadata_path = directory.join(format!("{id}.path"));
        let metadata = fs::symlink_metadata(&path).await?;
        if metadata.file_type().is_symlink() {
            return Err(StorageError::OutsideVault);
        }
        if metadata.is_dir() {
            fs::remove_dir(path).await?;
        } else {
            fs::remove_file(path).await?;
        }
        match fs::remove_file(metadata_path).await {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(StorageError::Io(error)),
        }
        Ok(())
    }

    /// Installs a stream through a temporary file without replacing an existing destination.
    ///
    /// The temporary is created in the destination directory, synced before installation,
    /// and persisted with no-clobber semantics. Dropping the temporary path cleans up failures.
    async fn install_stream_noclobber<R>(
        &self,
        parent: &Path,
        destination: &Path,
        reader: &mut R,
    ) -> Result<(), StorageError>
    where
        R: AsyncRead + Unpin,
    {
        let temporary = tempfile::Builder::new()
            .prefix(".cloud-write-")
            .suffix(".partial")
            .tempfile_in(parent)?;
        let (file, temporary_path) = temporary.into_parts();
        let mut output = tokio::fs::File::from_std(file);

        tokio::io::copy(reader, &mut output).await?;
        output.sync_all().await?;
        drop(output);

        temporary_path
            .persist_noclobber(destination)
            .map_err(|error| {
                if error.error.kind() == std::io::ErrorKind::AlreadyExists {
                    StorageError::AlreadyExists
                } else {
                    StorageError::Io(error.error)
                }
            })?;
        Ok(())
    }

    /// Creates an immutable local snapshot of a regular file.
    /// Snapshot bytes are installed atomically outside normal vault indexing.
    pub async fn create_snapshot(
        &self,
        relative: impl AsRef<Path>,
    ) -> Result<SnapshotEntry, StorageError> {
        let relative = relative.as_ref();
        let original_path = relative
            .to_str()
            .ok_or(StorageError::InvalidSnapshot)?
            .to_owned();
        let source = self.resolve_relative(relative)?;
        let parent = self.checked_parent(&source).await?;
        let name = source.file_name().ok_or(StorageError::UnsafePath)?;
        let source = parent.join(name);
        let metadata = fs::symlink_metadata(&source).await?;
        if metadata.file_type().is_symlink() {
            return Err(StorageError::OutsideVault);
        }
        if !metadata.is_file() {
            return Err(StorageError::SnapshotRequiresFile);
        }

        let directory = self.checked_versions_directory().await?;
        let id = Uuid::new_v4().to_string();
        let snapshot_path = directory.join(&id);
        let path_metadata = directory.join(format!("{id}.path"));
        let time_metadata = directory.join(format!("{id}.time"));
        let created_unix_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis()
            .min(u64::MAX as u128) as u64;

        let mut source_file = fs::File::open(&source).await?;
        if let Err(error) = self
            .install_stream_noclobber(&directory, &snapshot_path, &mut source_file)
            .await
        {
            return Err(error);
        }

        let time_text = created_unix_ms.to_string();
        let mut path_reader = original_path.as_bytes();
        let mut time_reader = time_text.as_bytes();
        let metadata_result = async {
            self.install_stream_noclobber(&directory, &path_metadata, &mut path_reader)
                .await?;
            self.install_stream_noclobber(&directory, &time_metadata, &mut time_reader)
                .await?;
            Ok::<(), StorageError>(())
        }
        .await;
        if let Err(error) = metadata_result {
            let _ = fs::remove_file(&snapshot_path).await;
            let _ = fs::remove_file(&path_metadata).await;
            let _ = fs::remove_file(&time_metadata).await;
            return Err(error);
        }

        let versions = match self.list_snapshots(&original_path).await {
            Ok(versions) => versions,
            Err(error) => {
                let _ = self.remove_snapshot_files(&id).await;
                return Err(error);
            }
        };
        for obsolete in versions.into_iter().skip(MAX_SNAPSHOTS_PER_FILE) {
            self.remove_snapshot_files(&obsolete.id).await?;
        }

        Ok(SnapshotEntry {
            id,
            name: name.to_string_lossy().into_owned(),
            original_path,
            size_bytes: metadata.len(),
            created_unix_ms,
        })
    }

    /// Lists immutable snapshots for one vault-relative file path.
    pub async fn list_snapshots(
        &self,
        relative: impl AsRef<Path>,
    ) -> Result<Vec<SnapshotEntry>, StorageError> {
        let original_path = relative
            .as_ref()
            .to_str()
            .ok_or(StorageError::InvalidSnapshot)?;
        let directory = self.checked_versions_directory().await?;
        let mut reader = fs::read_dir(&directory).await?;
        let mut entries = Vec::new();
        let name = Path::new(original_path)
            .file_name()
            .ok_or(StorageError::UnsafePath)?
            .to_string_lossy()
            .into_owned();

        while let Some(entry) = reader.next_entry().await? {
            let id = entry.file_name().to_string_lossy().into_owned();
            if Uuid::parse_str(&id).is_err() {
                continue;
            }
            let metadata = entry.metadata().await?;
            if !metadata.is_file() {
                continue;
            }
            let path_metadata = directory.join(format!("{id}.path"));
            let saved_path = match fs::read_to_string(&path_metadata).await {
                Ok(path) => path,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
                Err(error) => return Err(StorageError::Io(error)),
            };
            if saved_path != original_path {
                continue;
            }
            let time_metadata = directory.join(format!("{id}.time"));
            let created_unix_ms = match fs::read_to_string(&time_metadata).await {
                Ok(value) => value
                    .trim()
                    .parse::<u64>()
                    .map_err(|_| StorageError::InvalidSnapshot)?,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
                Err(error) => return Err(StorageError::Io(error)),
            };

            entries.push(SnapshotEntry {
                id,
                name: name.clone(),
                original_path: saved_path,
                size_bytes: metadata.len(),
                created_unix_ms,
            });
        }

        entries.sort_by_key(|entry| std::cmp::Reverse(entry.created_unix_ms));
        Ok(entries)
    }

    /// Restores a snapshot. If a current file exists, it is snapshotted first.
    /// The destination is replaced through a same-directory temporary file.
    pub async fn restore_snapshot(&self, id: &str) -> Result<(), StorageError> {
        if Uuid::parse_str(id).is_err() {
            return Err(StorageError::InvalidSnapshot);
        }

        let directory = self.checked_versions_directory().await?;
        let snapshot_path = directory.join(id);
        let path_metadata = directory.join(format!("{id}.path"));
        let original_path = String::from_utf8(
            fs::read(&path_metadata)
                .await
                .map_err(|_| StorageError::InvalidSnapshot)?,
        )
        .map_err(|_| StorageError::InvalidSnapshot)?;
        let destination = self.resolve_relative(&original_path)?;
        let source_metadata = fs::symlink_metadata(&snapshot_path).await?;
        if source_metadata.file_type().is_symlink() || !source_metadata.is_file() {
            return Err(StorageError::InvalidSnapshot);
        }

        let destination_parent = self.checked_parent(&destination).await?;
        let destination_name = destination.file_name().ok_or(StorageError::UnsafePath)?;
        let destination = destination_parent.join(destination_name);
        let current = match fs::symlink_metadata(&destination).await {
            Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_file() => {
                return Err(StorageError::SnapshotRequiresFile);
            }
            Ok(_) => true,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => false,
            Err(error) => return Err(StorageError::Io(error)),
        };

        let temporary =
            destination_parent.join(format!(".cloud-restore-{}.partial", Uuid::new_v4()));
        fs::copy(&snapshot_path, &temporary).await?;
        let restored = OpenOptions::new().write(true).open(&temporary).await?;
        restored.sync_all().await?;
        drop(restored);

        if current && let Err(error) = self.create_snapshot(&original_path).await {
            let _ = fs::remove_file(&temporary).await;
            return Err(error);
        }

        if current {
            let backup =
                destination_parent.join(format!(".cloud-restore-{}.backup", Uuid::new_v4()));
            fs::rename(&destination, &backup).await?;
            if let Err(error) = fs::rename(&temporary, &destination).await {
                let _ = fs::rename(&backup, &destination).await;
                let _ = fs::remove_file(&temporary).await;
                return Err(StorageError::Io(error));
            }
            fs::remove_file(backup).await?;
        } else if let Err(error) = fs::rename(&temporary, &destination).await {
            let _ = fs::remove_file(&temporary).await;
            return Err(StorageError::Io(error));
        }

        Ok(())
    }

    async fn remove_snapshot_files(&self, id: &str) -> Result<(), StorageError> {
        let directory = self.checked_versions_directory().await?;
        for path in [
            directory.join(id),
            directory.join(format!("{id}.path")),
            directory.join(format!("{id}.time")),
        ] {
            match fs::remove_file(path).await {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => return Err(StorageError::Io(error)),
            }
        }
        Ok(())
    }

    async fn checked_versions_directory(&self) -> Result<PathBuf, StorageError> {
        let control = self.root.join(".cloud");
        match fs::symlink_metadata(&control).await {
            Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_dir() => {
                return Err(StorageError::OutsideVault);
            }
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                fs::create_dir(&control).await?;
            }
            Err(error) => return Err(StorageError::Io(error)),
        }

        let versions = control.join("versions");
        match fs::symlink_metadata(&versions).await {
            Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_dir() => {
                return Err(StorageError::OutsideVault);
            }
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                fs::create_dir(&versions).await?;
            }
            Err(error) => return Err(StorageError::Io(error)),
        }

        let canonical = fs::canonicalize(&versions).await?;
        if !canonical.starts_with(&self.root) {
            return Err(StorageError::OutsideVault);
        }
        Ok(canonical)
    }

    /// Reads a bounded prefix for the inline text preview.
    pub async fn read_preview(
        &self,
        relative: impl AsRef<Path>,
        max_bytes: usize,
    ) -> Result<(Vec<u8>, bool), StorageError> {
        let limit = max_bytes.min(MAX_PREVIEW_BYTES);
        let mut input = self.open_read(relative).await?;
        let mut bytes = vec![0_u8; limit.saturating_add(1)];
        let read = input.read(&mut bytes).await?;
        bytes.truncate(read);
        let truncated = bytes.len() > limit;
        if truncated {
            bytes.truncate(limit);
        }
        Ok((bytes, truncated))
    }

    async fn checked_trash_directory(&self) -> Result<PathBuf, StorageError> {
        let control = self.root.join(".cloud");
        match fs::symlink_metadata(&control).await {
            Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_dir() => {
                return Err(StorageError::OutsideVault);
            }
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                fs::create_dir(&control).await?;
            }
            Err(error) => return Err(StorageError::Io(error)),
        }

        let trash = control.join("trash");
        match fs::symlink_metadata(&trash).await {
            Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_dir() => {
                return Err(StorageError::OutsideVault);
            }
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                fs::create_dir(&trash).await?;
            }
            Err(error) => return Err(StorageError::Io(error)),
        }

        let canonical = fs::canonicalize(&trash).await?;
        if !canonical.starts_with(&self.root) {
            return Err(StorageError::OutsideVault);
        }
        Ok(canonical)
    }

    /// Imports an external file through the same bounded, atomic write path as vault writes.
    pub async fn import_file(
        &self,
        source: impl AsRef<Path>,
        destination: impl AsRef<Path>,
    ) -> Result<(), StorageError> {
        let destination = self.resolve_relative(destination)?;
        let parent = self.checked_parent(&destination).await?;
        let name = destination.file_name().ok_or(StorageError::UnsafePath)?;
        let destination = parent.join(name);
        let mut input = fs::File::open(source).await?;
        self.write_stream(
            destination
                .strip_prefix(&self.root)
                .map_err(|_| StorageError::OutsideVault)?,
            &mut input,
        )
        .await
    }

    /// Stream into a bounded temporary file and install only if the destination is absent.
    pub async fn write_stream<R>(
        &self,
        relative: impl AsRef<Path>,
        reader: &mut R,
    ) -> Result<(), StorageError>
    where
        R: AsyncRead + Unpin,
    {
        let destination = self.resolve_relative(relative)?;
        let parent = self.checked_parent(&destination).await?;
        let file_name = destination.file_name().ok_or(StorageError::UnsafePath)?;
        let destination = parent.join(file_name);
        self.install_stream_noclobber(&parent, &destination, reader)
            .await
    }

    /// Atomically replaces a file with a small in-memory value.
    ///
    /// This API is intentionally different from `write_stream` and `import_file`,
    /// which reject an existing destination to prevent accidental import overwrites.
    pub async fn write_atomic(
        &self,
        relative: impl AsRef<Path>,
        bytes: &[u8],
    ) -> Result<(), StorageError> {
        let destination = self.resolve_relative(relative)?;
        let parent = self.checked_parent(&destination).await?;
        let file_name = destination.file_name().ok_or(StorageError::UnsafePath)?;
        let destination = parent.join(file_name);

        let temporary = tempfile::Builder::new()
            .prefix(".cloud-replace-")
            .suffix(".partial")
            .tempfile_in(&parent)?;
        let (file, temporary_path) = temporary.into_parts();
        let mut output = tokio::fs::File::from_std(file);
        output.write_all(bytes).await?;
        output.sync_all().await?;
        drop(output);

        temporary_path
            .persist(&destination)
            .map_err(|error| StorageError::Io(error.error))?;
        Ok(())
    }

    /// Opens a checked file path for bounded streaming reads.
    pub async fn open_read(
        &self,
        relative: impl AsRef<Path>,
    ) -> Result<tokio::fs::File, StorageError> {
        let path = self.resolve_relative(relative)?;
        let canonical = fs::canonicalize(&path).await?;
        if !canonical.starts_with(&self.root) {
            return Err(StorageError::OutsideVault);
        }
        Ok(OpenOptions::new().read(true).open(canonical).await?)
    }

    /// Convenience API for small files. Prefer open_read for large objects.
    pub async fn read(&self, relative: impl AsRef<Path>) -> Result<Vec<u8>, StorageError> {
        let mut input = self.open_read(relative).await?;
        let mut contents = Vec::new();
        input.read_to_end(&mut contents).await?;
        Ok(contents)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn writes_then_reads_file() {
        let directory = tempfile::tempdir().expect("temporary directory");
        let vault = LocalVault::open(directory.path())
            .await
            .expect("vault opens");

        vault
            .write_atomic("notes/hello.txt", b"hello cloud")
            .await
            .expect("write succeeds");

        assert_eq!(
            vault.read("notes/hello.txt").await.expect("read succeeds"),
            b"hello cloud"
        );
    }

    #[tokio::test]
    async fn writes_and_reads_using_streams() {
        let directory = tempfile::tempdir().expect("temporary directory");
        let vault = LocalVault::open(directory.path())
            .await
            .expect("vault opens");
        let mut source = &b"streamed cloud payload"[..];

        vault
            .write_stream("large/payload.bin", &mut source)
            .await
            .expect("stream write succeeds");

        let mut saved = vault
            .open_read("large/payload.bin")
            .await
            .expect("stream read opens");
        let mut restored = Vec::new();
        saved
            .read_to_end(&mut restored)
            .await
            .expect("stream read succeeds");

        assert_eq!(restored, b"streamed cloud payload");
    }

    #[tokio::test]
    async fn write_atomic_explicitly_replaces_an_existing_file() {
        let directory = tempfile::tempdir().expect("temporary directory");
        let vault = LocalVault::open(directory.path())
            .await
            .expect("vault opens");
        vault
            .write_atomic("replace.txt", b"old")
            .await
            .expect("initial write");
        vault
            .write_atomic("replace.txt", b"new")
            .await
            .expect("explicit atomic replacement");

        assert_eq!(vault.read("replace.txt").await.expect("read"), b"new");
    }

    #[tokio::test]
    async fn streaming_install_never_overwrites_existing_data() {
        let directory = tempfile::tempdir().expect("temporary directory");
        let vault = LocalVault::open(directory.path())
            .await
            .expect("vault opens");
        vault
            .write_atomic("report.txt", b"original")
            .await
            .expect("original file created");

        let mut replacement = &b"replacement"[..];
        let error = vault
            .write_stream("report.txt", &mut replacement)
            .await
            .expect_err("streaming install must not overwrite");
        assert!(matches!(error, StorageError::AlreadyExists));
        assert_eq!(
            vault.read("report.txt").await.expect("original remains"),
            b"original"
        );
    }

    #[tokio::test]
    async fn simultaneous_streaming_installs_have_exactly_one_winner() {
        let directory = tempfile::tempdir().expect("temporary directory");
        let vault = LocalVault::open(directory.path())
            .await
            .expect("vault opens");
        let mut first = &b"first writer"[..];
        let mut second = &b"second writer"[..];

        let (first_result, second_result) = tokio::join!(
            vault.write_stream("race.bin", &mut first),
            vault.write_stream("race.bin", &mut second),
        );
        assert_ne!(first_result.is_ok(), second_result.is_ok());
        let saved = vault.read("race.bin").await.expect("one writer committed");
        assert!(saved == b"first writer" || saved == b"second writer");
    }

    #[tokio::test]
    async fn lists_directories_with_folders_first() {
        let directory = tempfile::tempdir().expect("temporary directory");
        let vault = LocalVault::open(directory.path())
            .await
            .expect("vault opens");
        vault
            .create_directory("Zulu")
            .await
            .expect("folder created");
        vault
            .write_atomic("alpha.txt", b"x")
            .await
            .expect("file created");

        let listing = vault.list_directory("").await.expect("listing succeeds");
        assert_eq!(listing.entries.len(), 2);
        assert!(listing.entries[0].is_directory);
        assert_eq!(listing.entries[1].name, "alpha.txt");
    }

    #[tokio::test]
    async fn creates_renames_and_removes_empty_folders() {
        let directory = tempfile::tempdir().expect("temporary directory");
        let vault = LocalVault::open(directory.path())
            .await
            .expect("vault opens");
        vault
            .create_directory("Drafts")
            .await
            .expect("folder created");
        vault
            .rename("Drafts", "Archive")
            .await
            .expect("folder renamed");
        vault.remove("Archive").await.expect("empty folder removed");
        assert!(
            vault
                .list_directory("")
                .await
                .expect("listing succeeds")
                .entries
                .is_empty()
        );
    }

    #[tokio::test]
    async fn rejects_overwrite_during_import() {
        let directory = tempfile::tempdir().expect("temporary directory");
        let source_dir = tempfile::tempdir().expect("source directory");
        let source = source_dir.path().join("source.txt");
        tokio::fs::write(&source, b"new")
            .await
            .expect("source written");
        let vault = LocalVault::open(directory.path())
            .await
            .expect("vault opens");
        vault
            .write_atomic("existing.txt", b"old")
            .await
            .expect("target created");

        let error = vault
            .import_file(source, "existing.txt")
            .await
            .expect_err("overwrite is blocked");
        assert!(matches!(error, StorageError::AlreadyExists));
        assert_eq!(
            vault.read("existing.txt").await.expect("old file remains"),
            b"old"
        );
    }

    #[tokio::test]
    async fn trash_can_be_listed_and_restored_without_overwriting() {
        let directory = tempfile::tempdir().expect("temporary directory");
        let vault = LocalVault::open(directory.path())
            .await
            .expect("vault opens");
        vault
            .create_directory("Projects")
            .await
            .expect("folder created");
        vault
            .write_atomic("Projects/plan.md", b"important")
            .await
            .expect("file created");

        let id = vault
            .move_to_trash("Projects/plan.md")
            .await
            .expect("item moves to trash");
        let entries = vault.list_trash().await.expect("trash lists");
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].id, id);
        assert_eq!(entries[0].original_path, "Projects/plan.md");

        vault.restore_from_trash(&id).await.expect("item restores");
        assert_eq!(
            vault.read("Projects/plan.md").await.expect("file restored"),
            b"important"
        );
        assert!(vault.list_trash().await.expect("trash lists").is_empty());
    }

    #[tokio::test]
    async fn trash_restore_refuses_to_overwrite_an_existing_item() {
        let directory = tempfile::tempdir().expect("temporary directory");
        let vault = LocalVault::open(directory.path())
            .await
            .expect("vault opens");
        vault
            .write_atomic("note.txt", b"before")
            .await
            .expect("file created");
        let id = vault.move_to_trash("note.txt").await.expect("item trashed");
        vault
            .write_atomic("note.txt", b"new")
            .await
            .expect("replacement created");

        assert!(matches!(
            vault.restore_from_trash(&id).await,
            Err(StorageError::AlreadyExists)
        ));
        assert_eq!(
            vault.read("note.txt").await.expect("replacement survives"),
            b"new"
        );
        assert_eq!(
            vault.list_trash().await.expect("trash still lists").len(),
            1
        );
    }

    #[tokio::test]
    async fn trash_permanent_delete_preserves_non_empty_directory_safety() {
        let directory = tempfile::tempdir().expect("temporary directory");
        let vault = LocalVault::open(directory.path())
            .await
            .expect("vault opens");
        vault
            .create_directory("Archive")
            .await
            .expect("folder created");
        vault
            .write_atomic("Archive/keep.txt", b"keep")
            .await
            .expect("file created");
        let id = vault
            .move_to_trash("Archive")
            .await
            .expect("folder trashed");

        assert!(vault.remove_from_trash(&id).await.is_err());
        vault
            .restore_from_trash(&id)
            .await
            .expect("folder can be restored");
        assert_eq!(
            vault
                .read("Archive/keep.txt")
                .await
                .expect("child survives"),
            b"keep"
        );
    }

    #[tokio::test]
    async fn previews_are_bounded_and_report_truncation() {
        let directory = tempfile::tempdir().expect("temporary directory");
        let vault = LocalVault::open(directory.path())
            .await
            .expect("vault opens");
        vault
            .write_atomic("large.txt", b"0123456789")
            .await
            .expect("file written");

        let (preview, truncated) = vault.read_preview("large.txt", 5).await.expect("preview");
        assert_eq!(preview, b"01234");
        assert!(truncated);

        let (complete, truncated) = vault.read_preview("large.txt", 32).await.expect("preview");
        assert_eq!(complete, b"0123456789");
        assert!(!truncated);
    }

    #[tokio::test]
    async fn snapshots_restore_previous_content_and_preserve_current_version() {
        let directory = tempfile::tempdir().expect("temporary directory");
        let vault = LocalVault::open(directory.path())
            .await
            .expect("vault opens");
        vault
            .write_atomic("notes.md", b"version one")
            .await
            .expect("first version");
        let snapshot = vault
            .create_snapshot("notes.md")
            .await
            .expect("snapshot created");

        vault
            .write_atomic("notes.md", b"version two")
            .await
            .expect("second version");
        vault
            .restore_snapshot(&snapshot.id)
            .await
            .expect("snapshot restored");

        assert_eq!(
            vault.read("notes.md").await.expect("restored file"),
            b"version one"
        );
        let versions = vault
            .list_snapshots("notes.md")
            .await
            .expect("versions list");
        assert_eq!(versions.len(), 2);
        assert_eq!(versions[0].size_bytes, b"version two".len() as u64);
        assert_eq!(versions[1].size_bytes, b"version one".len() as u64);
    }

    #[tokio::test]
    async fn restoring_oldest_snapshot_survives_retention_eviction() {
        let directory = tempfile::tempdir().expect("temporary directory");
        let vault = LocalVault::open(directory.path())
            .await
            .expect("vault opens");
        vault
            .write_atomic("history.txt", b"version-0")
            .await
            .expect("initial file");

        let mut snapshots = Vec::new();
        for index in 0..MAX_SNAPSHOTS_PER_FILE {
            snapshots.push(
                vault
                    .create_snapshot("history.txt")
                    .await
                    .expect("snapshot created"),
            );
            vault
                .write_atomic("history.txt", format!("version-{}", index + 1).as_bytes())
                .await
                .expect("next version written");
        }

        assert_eq!(
            vault
                .list_snapshots("history.txt")
                .await
                .expect("list")
                .len(),
            MAX_SNAPSHOTS_PER_FILE
        );

        vault
            .restore_snapshot(&snapshots[0].id)
            .await
            .expect("oldest snapshot restores despite retention eviction");

        assert_eq!(
            vault.read("history.txt").await.expect("restored file"),
            b"version-0"
        );
        assert_eq!(
            vault
                .list_snapshots("history.txt")
                .await
                .expect("list")
                .len(),
            MAX_SNAPSHOTS_PER_FILE
        );
    }

    #[tokio::test]
    async fn snapshots_reject_directories() {
        let directory = tempfile::tempdir().expect("temporary directory");
        let vault = LocalVault::open(directory.path())
            .await
            .expect("vault opens");
        vault
            .create_directory("folder")
            .await
            .expect("folder created");
        assert!(matches!(
            vault.create_snapshot("folder").await,
            Err(StorageError::SnapshotRequiresFile)
        ));
    }

    #[tokio::test]
    async fn rejects_parent_traversal() {
        let directory = tempfile::tempdir().expect("temporary directory");
        let vault = LocalVault::open(directory.path())
            .await
            .expect("vault opens");

        assert!(matches!(
            vault.write_atomic("../outside.txt", b"no").await,
            Err(StorageError::UnsafePath)
        ));
    }
}
