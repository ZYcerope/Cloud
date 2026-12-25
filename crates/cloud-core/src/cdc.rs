//! Streaming content-defined chunking and per-chunk BLAKE3 descriptors.
//!
//! The FastCDC 2020 implementation reads from a bounded internal buffer. The
//! callback receives one chunk at a time, so callers can encrypt and upload it
//! without retaining the full file or a vector of chunk bodies in memory.
//! This function performs blocking reads; call it from a blocking worker when
//! using an async runtime.

use std::io::{self, Read};

use fastcdc::v2020::StreamCDC;

/// Default FastCDC settings. Tune these only with repeatable workload benchmarks.
pub const DEFAULT_MIN_CHUNK_BYTES: u32 = 256 * 1024;
pub const DEFAULT_AVERAGE_CHUNK_BYTES: u32 = 1024 * 1024;
pub const DEFAULT_MAX_CHUNK_BYTES: u32 = 4 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CdcConfig {
    pub min_bytes: u32,
    pub average_bytes: u32,
    pub max_bytes: u32,
}

impl Default for CdcConfig {
    fn default() -> Self {
        Self {
            min_bytes: DEFAULT_MIN_CHUNK_BYTES,
            average_bytes: DEFAULT_AVERAGE_CHUNK_BYTES,
            max_bytes: DEFAULT_MAX_CHUNK_BYTES,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChunkDescriptor {
    pub index: u64,
    pub offset: u64,
    pub length: usize,
    pub blake3: String,
}

/// Splits a reader into deterministic FastCDC 2020 chunks.
///
/// The callback is invoked synchronously for each chunk and receives its
/// descriptor plus the chunk bytes. Do not retain the byte slice after the
/// callback returns unless the caller deliberately copies it.
pub fn stream_chunk_reader<R, F>(
    reader: R,
    config: CdcConfig,
    mut on_chunk: F,
) -> io::Result<()>
where
    R: Read,
    F: FnMut(ChunkDescriptor, &[u8]) -> io::Result<()>,
{
    validate_config(config)?;

    let to_size = |size: u32| {
        usize::try_from(size).map_err(|_| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "FastCDC chunk size does not fit this platform",
            )
        })
    };
    let chunker = StreamCDC::new(
        reader,
        to_size(config.min_bytes)?,
        to_size(config.average_bytes)?,
        to_size(config.max_bytes)?,
    );

    for (index, result) in chunker.enumerate() {
        let chunk = result
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error.to_string()))?;
        let descriptor = ChunkDescriptor {
            index: index as u64,
            offset: chunk.offset,
            length: chunk.length,
            blake3: blake3::hash(&chunk.data).to_hex().to_string(),
        };
        on_chunk(descriptor, &chunk.data)?;
    }

    Ok(())
}

fn validate_config(config: CdcConfig) -> io::Result<()> {
    if config.min_bytes == 0
        || config.average_bytes < config.min_bytes
        || config.max_bytes < config.average_bytes
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "FastCDC chunk sizes must satisfy 0 < minimum <= average <= maximum",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn streams_deterministic_chunks_with_valid_offsets_and_digests() {
        let source = (0..512_000)
            .map(|index| ((index * 31 + index / 7) % 251) as u8)
            .collect::<Vec<_>>();
        let config = CdcConfig {
            min_bytes: 1024,
            average_bytes: 2048,
            max_bytes: 4096,
        };

        let collect = || {
            let mut descriptors = Vec::new();
            stream_chunk_reader(&source[..], config, |descriptor, bytes| {
                assert_eq!(descriptor.length, bytes.len());
                assert_eq!(
                    descriptor.blake3,
                    blake3::hash(bytes).to_hex().to_string()
                );
                descriptors.push(descriptor);
                Ok(())
            })
            .expect("chunk stream");
            descriptors
        };

        let first = collect();
        let second = collect();
        assert!(!first.is_empty());
        assert_eq!(first, second);

        let mut expected_offset = 0_u64;
        let mut total = 0_usize;
        for (index, chunk) in first.iter().enumerate() {
            assert_eq!(chunk.index, index as u64);
            assert_eq!(chunk.offset, expected_offset);
            assert!(chunk.length <= config.max_bytes as usize);
            if index + 1 < first.len() {
                assert!(chunk.length >= config.min_bytes as usize);
            }
            expected_offset += chunk.length as u64;
            total += chunk.length;
        }
        assert_eq!(total, source.len());
    }

    #[test]
    fn rejects_invalid_chunk_size_order() {
        let config = CdcConfig {
            min_bytes: 2048,
            average_bytes: 1024,
            max_bytes: 4096,
        };
        let result = stream_chunk_reader(&b"some bytes"[..], config, |_, _| Ok(()));
        assert_eq!(
            result.expect_err("invalid config").kind(),
            io::ErrorKind::InvalidInput
        );
    }
}
