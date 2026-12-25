//! Bounded local image thumbnails.
//!
//! Previews are local derivatives only. The cache key should be a content digest,
//! not a user-controlled file name. This crate rejects symlinks, limits input size,
//! caps decoder dimensions/allocation, and writes cache entries atomically.

use std::{
    fs::{self, File, OpenOptions},
    io::{Cursor, Read},
    path::{Path, PathBuf},
    time::SystemTime,
};

use image::{ImageFormat, ImageReader, Limits};
use thiserror::Error;
use uuid::Uuid;

const MAX_KEY_LENGTH: usize = 64;

#[derive(Debug, Clone, Copy)]
pub struct PreviewConfig {
    pub max_input_bytes: u64,
    pub max_source_dimension: u32,
    pub max_thumbnail_dimension: u32,
    pub max_cache_bytes: u64,
}

impl Default for PreviewConfig {
    fn default() -> Self {
        Self {
            max_input_bytes: 32 * 1024 * 1024,
            max_source_dimension: 4_096,
            max_thumbnail_dimension: 512,
            max_cache_bytes: 256 * 1024 * 1024,
        }
    }
}

#[derive(Debug, Error)]
pub enum PreviewError {
    #[error("the thumbnail source must be a regular file, not a symlink")]
    InvalidSource,
    #[error("preview input exceeds the configured size limit")]
    InputTooLarge,
    #[error("preview image dimensions or total pixel count exceed the configured limit")]
    DimensionsTooLarge,
    #[error("cache key must be a 64-character hexadecimal content digest")]
    InvalidCacheKey,
    #[error("thumbnail cache key does not match the source content")]
    DigestMismatch,
    #[error("source content does not match the supplied BLAKE3 digest")]
    DigestMismatch,
    #[error("thumbnail cache entry is not a regular file")]
    UnsafeCacheEntry,
    #[error("preview dimensions must be greater than zero")]
    InvalidDimensions,
    #[error("filesystem error: {0}")]
    Io(#[from] std::io::Error),
    #[error("image decoder or encoder error: {0}")]
    Image(#[from] image::ImageError),
}

#[derive(Debug, Clone)]
pub struct ThumbnailCache {
    root: PathBuf,
    config: PreviewConfig,
}

impl ThumbnailCache {
    pub fn open(
        root: impl AsRef<Path>,
        config: PreviewConfig,
    ) -> Result<Self, PreviewError> {
        if config.max_thumbnail_dimension == 0 || config.max_source_dimension == 0 {
            return Err(PreviewError::InvalidDimensions);
        }
        fs::create_dir_all(root.as_ref())?;
        let root = fs::canonicalize(root.as_ref())?;
        Ok(Self { root, config })
    }

    pub fn generate_from_path(
        &self,
        content_digest: &str,
        source: impl AsRef<Path>,
    ) -> Result<PathBuf, PreviewError> {
        validate_cache_key(content_digest)?;
        let source = source.as_ref();
        let metadata = fs::symlink_metadata(source)?;
        if !metadata.file_type().is_file() || metadata.file_type().is_symlink() {
            return Err(PreviewError::InvalidSource);
        }
        if metadata.len() > self.config.max_input_bytes {
            return Err(PreviewError::InputTooLarge);
        }

        let destination = self.cache_path(content_digest);
        match fs::symlink_metadata(&destination) {
            Ok(metadata) if metadata.file_type().is_file() => return Ok(destination),
            Ok(_) => return Err(PreviewError::UnsafeCacheEntry),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }

        let file = File::open(source)?;
        let read_limit = self.config.max_input_bytes.saturating_add(1);
        let mut source_bytes = Vec::with_capacity(
            metadata.len().min(self.config.max_input_bytes) as usize,
        );
        let mut limited = file.take(read_limit);
        limited.read_to_end(&mut source_bytes)?;
        if source_bytes.len() as u64 > self.config.max_input_bytes {
            return Err(PreviewError::InputTooLarge);
        }
        let actual_digest = blake3::hash(&source_bytes).to_hex().to_string();
        if !actual_digest.eq_ignore_ascii_case(content_digest) {
            return Err(PreviewError::DigestMismatch);
        }

        let dimensions = ImageReader::new(Cursor::new(source_bytes.as_slice()))
            .with_guessed_format()?
            .into_dimensions()?;
        let pixel_count = u64::from(dimensions.0).saturating_mul(u64::from(dimensions.1));
        if dimensions.0 > self.config.max_source_dimension
            || dimensions.1 > self.config.max_source_dimension
            || pixel_count > 16_000_000
        {
            return Err(PreviewError::DimensionsTooLarge);
        }

        let mut reader = ImageReader::new(Cursor::new(source_bytes)).with_guessed_format()?;
        let mut limits = Limits::default();
        limits.max_image_width = Some(self.config.max_source_dimension);
        limits.max_image_height = Some(self.config.max_source_dimension);
        limits.max_alloc = Some(self.config.max_input_bytes);
        reader.limits(limits);

        let decoded = reader.decode()?;
        let thumbnail = decoded.thumbnail(
            self.config.max_thumbnail_dimension,
            self.config.max_thumbnail_dimension,
        );
        let mut output = Cursor::new(Vec::new());
        thumbnail.write_to(&mut output, ImageFormat::WebP)?;
        let temporary = self.root.join(format!(
            ".{content_digest}.{}.partial",
            Uuid::new_v4()
        ));
        let write_result = (|| -> Result<(), PreviewError> {
            let mut file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&temporary)?;
            use std::io::Write;
            file.write_all(output.get_ref())?;
            file.sync_all()?;
            drop(file);
            fs::rename(&temporary, &destination)?;
            Ok(())
        })();

        if let Err(error) = write_result {
            let _ = fs::remove_file(&temporary);
            if destination.is_file() {
                return Ok(destination);
            }
            return Err(error);
        }
        self.prune()?;
        Ok(destination)
    }

    pub fn usage_bytes(&self) -> Result<u64, PreviewError> {
        let mut used = 0_u64;
        for entry in fs::read_dir(&self.root)? {
            let entry = entry?;
            let file_type = entry.file_type()?;
            if file_type.is_file() && entry.path().extension().is_some_and(|ext| ext == "webp") {
                used = used.saturating_add(entry.metadata()?.len());
            }
        }
        Ok(used)
    }

    fn cache_path(&self, digest: &str) -> PathBuf {
        self.root.join(format!("{digest}.webp"))
    }

    fn prune(&self) -> Result<(), PreviewError> {
        let mut entries = Vec::new();
        let mut total = 0_u64;

        for entry in fs::read_dir(&self.root)? {
            let entry = entry?;
            if !entry.file_type()?.is_file()
                || entry.path().extension().is_none_or(|ext| ext != "webp")
            {
                continue;
            }
            let metadata = entry.metadata()?;
            let modified = metadata.modified().unwrap_or(SystemTime::UNIX_EPOCH);
            total = total.saturating_add(metadata.len());
            entries.push((modified, metadata.len(), entry.path()));
        }

        if total <= self.config.max_cache_bytes {
            return Ok(());
        }

        entries.sort_by_key(|(modified, _, _)| *modified);
        for (_, bytes, path) in entries {
            if total <= self.config.max_cache_bytes {
                break;
            }
            fs::remove_file(path)?;
            total = total.saturating_sub(bytes);
        }
        Ok(())
    }
}

fn validate_cache_key(key: &str) -> Result<(), PreviewError> {
    if key.len() != MAX_KEY_LENGTH || !key.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(PreviewError::InvalidCacheKey);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{DynamicImage, ImageBuffer, Rgb};

    #[test]
    fn generates_and_reuses_a_bounded_webp_thumbnail() {
        let temporary = tempfile::tempdir().expect("temp dir");
        let source = temporary.path().join("source.png");
        let image = DynamicImage::ImageRgb8(ImageBuffer::from_pixel(
            1_200,
            800,
            Rgb([120, 160, 200]),
        ));
        image.save(&source).expect("source image");

        let cache = ThumbnailCache::open(
            temporary.path().join("cache"),
            PreviewConfig::default(),
        )
        .expect("cache");
        let source_bytes = fs::read(&source).expect("source bytes");
        let digest = blake3::hash(&source_bytes).to_hex().to_string();
        let first = cache
            .generate_from_path(&digest, &source)
            .expect("thumbnail");
        let second = cache
            .generate_from_path(&digest, &source)
            .expect("cached thumbnail");

        assert_eq!(first, second);
        assert!(first.is_file());
        assert!(cache.usage_bytes().expect("usage") > 0);
    }

    #[test]
    fn rejects_a_digest_that_does_not_match_the_source() {
        let temporary = tempfile::tempdir().expect("temp dir");
        let source = temporary.path().join("source.png");
        let image = DynamicImage::ImageRgb8(ImageBuffer::from_pixel(8, 8, Rgb([1, 2, 3])));
        image.save(&source).expect("source image");
        let cache = ThumbnailCache::open(
            temporary.path().join("cache"),
            PreviewConfig::default(),
        )
        .expect("cache");
        let wrong_digest = "a".repeat(64);
        assert!(matches!(
            cache.generate_from_path(&wrong_digest, &source),
            Err(PreviewError::DigestMismatch)
        ));
    }


    #[test]
    fn rejects_a_cache_key_that_does_not_match_source_bytes() {
        let temporary = tempfile::tempdir().expect("temp dir");
        let source = temporary.path().join("source.png");
        DynamicImage::ImageRgb8(ImageBuffer::from_pixel(8, 8, Rgb([20, 30, 40])))
            .save(&source)
            .expect("source image");
        let cache = ThumbnailCache::open(
            temporary.path().join("cache"),
            PreviewConfig::default(),
        )
        .expect("cache");
        assert!(matches!(
            cache.generate_from_path(&"a".repeat(64), &source),
            Err(PreviewError::DigestMismatch)
        ));
    }

    #[test]
    fn rejects_untrusted_cache_keys() {
        let temporary = tempfile::tempdir().expect("temp dir");
        let cache = ThumbnailCache::open(
            temporary.path().join("cache"),
            PreviewConfig::default(),
        )
        .expect("cache");
        assert!(matches!(
            cache.generate_from_path("../bad", temporary.path()),
            Err(PreviewError::InvalidCacheKey)
        ));
    }
}
