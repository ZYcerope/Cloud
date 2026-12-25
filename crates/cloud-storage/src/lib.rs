//! Safe local-vault primitives for Cloud.

use std::path::{Component, Path, PathBuf};

use thiserror::Error;
use tokio::{
    fs::{self, OpenOptions},
    io::AsyncWriteExt,
};
use uuid::Uuid;

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("path must be a non-empty relative path without parent traversal")]
    UnsafePath,
    #[error("resolved path escaped the configured vault")]
    OutsideVault,
    #[error(transparent)]
    Io(#[from] std::io::Error),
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

    /// Writes into the same directory as the destination, then renames the completed file.
    /// The temporary file is removed on failure. This is atomic-visibility only on filesystems
    /// that provide atomic same-volume rename semantics.
    pub async fn write_atomic(
        &self,
        relative: impl AsRef<Path>,
        bytes: &[u8],
    ) -> Result<(), StorageError> {
        let destination = self.resolve_relative(relative)?;
        let parent = self.checked_parent(&destination).await?;
        let file_name = destination.file_name().ok_or(StorageError::UnsafePath)?;
        let temporary = parent.join(format!(
            ".{}.{}.partial",
            file_name.to_string_lossy(),
            Uuid::new_v4()
        ));

        let write_result = async {
            let mut file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&temporary)
                .await?;
            file.write_all(bytes).await?;
            file.sync_all().await?;
            drop(file);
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

    pub async fn read(&self, relative: impl AsRef<Path>) -> Result<Vec<u8>, StorageError> {
        let path = self.resolve_relative(relative)?;
        let canonical = fs::canonicalize(&path).await?;
        if !canonical.starts_with(&self.root) {
            return Err(StorageError::OutsideVault);
        }
        Ok(fs::read(canonical).await?)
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
