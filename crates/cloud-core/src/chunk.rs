use std::io;

use tokio::io::{AsyncRead, AsyncReadExt};

/// Default transfer chunk size. Tune only with benchmark evidence.
pub const DEFAULT_CHUNK_BYTES: usize = 8 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChunkDigest {
    pub index: u64,
    pub length: usize,
    pub blake3: String,
}

/// Reads and hashes bounded chunks. Only chunk metadata is retained after each read.
pub async fn digest_chunks<R>(reader: &mut R, chunk_bytes: usize) -> io::Result<Vec<ChunkDigest>>
where
    R: AsyncRead + Unpin,
{
    if chunk_bytes == 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "chunk size must be greater than zero",
        ));
    }

    let mut buffer = vec![0_u8; chunk_bytes];
    let mut chunks = Vec::new();
    let mut index = 0_u64;

    loop {
        let mut filled = 0;
        while filled < chunk_bytes {
            let read = reader.read(&mut buffer[filled..]).await?;
            if read == 0 {
                break;
            }
            filled += read;
        }

        if filled == 0 {
            break;
        }

        let digest = blake3::hash(&buffer[..filled]).to_hex().to_string();
        chunks.push(ChunkDigest {
            index,
            length: filled,
            blake3: digest,
        });
        index += 1;

        if filled < chunk_bytes {
            break;
        }
    }

    Ok(chunks)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn splits_stream_into_bounded_chunks() {
        let input = b"abcdefghij";
        let mut reader = &input[..];
        let chunks = digest_chunks(&mut reader, 4)
            .await
            .expect("chunking succeeds");

        assert_eq!(chunks.len(), 3);
        assert_eq!(chunks[0].length, 4);
        assert_eq!(chunks[1].length, 4);
        assert_eq!(chunks[2].length, 2);
        assert_eq!(chunks[2].index, 2);
    }

    #[tokio::test]
    async fn rejects_zero_chunk_size() {
        let mut reader = &b"x"[..];
        let result = digest_chunks(&mut reader, 0).await;
        assert_eq!(
            result.expect_err("zero size is invalid").kind(),
            io::ErrorKind::InvalidInput
        );
    }
}
