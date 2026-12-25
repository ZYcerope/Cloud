//! Runtime-compatible domain primitives used by Cloud services and clients.

pub mod cdc;
pub mod checksum;
pub mod chunk;

pub use cdc::{ChunkDescriptor, CdcConfig, stream_chunk_reader};
pub use checksum::{HASH_BUFFER_BYTES, hash_reader};
pub use chunk::{ChunkDigest, DEFAULT_CHUNK_BYTES, digest_chunks};
