//! Runtime-compatible domain primitives used by Cloud services and clients.

pub mod checksum;
pub mod chunk;

pub use checksum::{hash_reader, HASH_BUFFER_BYTES};
pub use chunk::{digest_chunks, ChunkDigest, DEFAULT_CHUNK_BYTES};
