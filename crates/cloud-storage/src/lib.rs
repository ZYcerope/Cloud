//! Local-first storage boundary with path checks and streaming atomic writes.

use std::path::{Component, Path, PathBuf};

use thiserror::Error;
use tokio::{
    fs::{self, OpenOptions},
    io::{AsyncRead, AsyncReadExt, AsyncWriteExt},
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

    /// Convenience API for small files. Prefer §open_read§ for large objects.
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
