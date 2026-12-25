use std::io;

use tokio::io::{AsyncRead, AsyncReadExt};

/// Fixed-size buffer used when hashing large streams.
pub const HASH_BUFFER_BYTES: usize = 1024 * 1024;

/// Hashes a stream without buffering the complete object in memory.
pub async fn hash_reader<R>(reader: &mut R) -> io::Result<String>
where
    R: AsyncRead + Unpin,
{
    let mut hasher = blake3::Hasher::new();
    let mut buffer = vec![0_u8; HASH_BUFFER_BYTES];

    loop {
        let read = reader.read(&mut buffer).await?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }

    Ok(hasher.finalize().to_hex().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn hashes_empty_stream() {
        let mut source = &b""[..];
        let digest = hash_reader(&mut source)
            .await
            .expect("empty stream is readable");
        assert_eq!(digest, blake3::hash(b"").to_hex().to_string());
    }

    #[tokio::test]
    async fn hashes_streamed_bytes() {
        let mut source = &b"cloud-stream"[..];
        let digest = hash_reader(&mut source).await.expect("stream is readable");
        assert_eq!(digest, blake3::hash(b"cloud-stream").to_hex().to_string());
    }
}
