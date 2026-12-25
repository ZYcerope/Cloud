//! Local-first vault with safe paths, bounded streaming and directory operations.

use std::{
    path::{Component, Path, PathBuf},
    time::UNIX_EPOCH,
};

use thiserror::Error;
use tokio::{
    fs::{self, OpenOptions},
    io::{AsyncRead, AsyncReadExt},
};
use uuid::Uuid;

pub const MAX_DIRECTORY_ENTRIES: usize = 2_000;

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

        if fs::symlink_metadata(&destination).await.is_ok() {
            return Err(StorageError::AlreadyExists);
        }

        let mut input = fs::File::open(source).await?;
        self.write_stream(
            destination
                .strip_prefix(&self.root)
                .map_err(|_| StorageError::OutsideVault)?,
            &mut input,
        )
        .await
    }

    /// Stream into a bounded Tokio buffer and rename the completed file into place.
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
        let temporary = parent.join(format!(
            ".{}.{}.partial",
            file_name.to_string_lossy(),
            Uuid::new_v4()
        ));

        let write_result = async {
            let mut output = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&temporary)
                .await?;
            tokio::io::copy(reader, &mut output).await?;
            output.sync_all().await?;
            drop(output);
            fs::rename(&temporary, &destination).await?;
            Ok::<(), std::io::Error>(())
        }
        .await;

        if let Err(error) = write_result {
            let _ = fs::remove_file(&temporary).await;
            return Err(StorageError::Io(error));
        }

        Ok(())
    }

    /// Convenience API for small in-memory values.
    pub async fn write_atomic(
        &self,
        relative: impl AsRef<Path>,
        bytes: &[u8],
    ) -> Result<(), StorageError> {
        let mut reader = bytes;
        self.write_stream(relative, &mut reader).await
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
