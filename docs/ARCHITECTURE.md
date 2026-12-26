# Architecture

## Goals

1. Keep UI, domain logic, persistence, local storage and network protocols independently testable.
2. Keep file contents on disk and use metadata-only database queries for navigation.
3. Process large files as streams and apply bounded concurrency.
4. Make data integrity, cancellation and recovery explicit.
5. Keep provider-specific behavior behind adapters.
6. Avoid a mandatory JavaScript runtime in the desktop application.

## Runtime layers

The desktop uses Iced's Tokio executor explicitly. UI tasks call Tokio filesystem APIs, timers and `spawn_blocking`; those calls must execute inside the Tokio reactor. A regression test verifies runtime entry and the blocking worker before the application is considered CI-ready.

```mermaid
flowchart TB
  subgraph Desktop
    VIEW["Iced view layer"]
    STATE["Application state"]
    CATALOG["cloud-catalog"]
    SQLITE["SQLite WAL"]
    VIEW --> STATE --> CATALOG --> SQLITE
    STATE --> VAULT["cloud-storage"]
    VAULT --> FS["Local filesystem"]
    STATE --> QUEUE["cloud-sync"]
  end
  subgraph Shared Rust crates
    CORE["cloud-core · BLAKE3 / chunks"]
    WIRE["cloud-protocol"]
  end
  subgraph Future service boundary
    HTTP["Axum HTTP boundary"]
    AUTH["Authentication"]
    META["Remote metadata + revision log"]
    BLOB["Object storage adapter"]
    HTTP --> AUTH --> META --> BLOB
  end
  STATE --> CORE
  QUEUE -. "future transport" .-> WIRE
  WIRE -. "future API" .-> HTTP
```

## Local catalog

The desktop renderer is split from application state: icon selection, original color SVG assets and SVG handle caching live in a dedicated icons module. This keeps view code smaller and lets the icon family be tested and replaced independently.


The `cloud-catalog` crate stores metadata, not file bytes. SQLite uses WAL journaling, a bounded cache, indexed parent/name lookup, recent timestamps and a favorites flag.

The desktop first loads the last committed catalog snapshot. A delayed background reconciliation then checks the vault, while explicit Refresh can request another scan. Routine app mutations update only affected catalog paths. A scan uses a generation token inside one transaction:

1. Walk the vault without following symbolic links.
2. Upsert paths and metadata while retaining existing row IDs, favorites and recent timestamps for unchanged paths.
3. Remove rows that were not seen in the completed scan.
4. Commit the snapshot atomically.

If traversal fails, the transaction rolls back and the previous complete catalog remains visible. UI-triggered scans and SQLite work run in a blocking worker, not inside the immediate Iced update handler.

A rename updates the path prefix in the same metadata catalog so directory descendants keep their IDs, favorite flags and recent timestamps. Catalog views use keyset pagination with a 250-row page bound. The v3 schema stores verified BLAKE3 hashes in a separate local cache keyed by relative path, byte size and nanosecond modification time; database triggers invalidate cached hashes on path/metadata changes and deletions. The catalog can be rebuilt from the vault, but rebuilding metadata is not a destructive file operation.

## Local storage and imports

The local vault owns filesystem paths. Imports use bounded streaming copy through a tempfile object created in the destination directory, sync the completed file and install with no-clobber persistence. The destination is never replaced if another writer creates it after the import begins. The no-clobber operation is not guaranteed to be atomic on every platform, so crash recovery must identify and clean temporary hard links. The small-value write_atomic API is explicitly documented as a replacement operation; it is not used for external imports. Snapshot payloads and sidecars use the same temporary-file discipline, and partial snapshot creation is cleaned up on ordinary errors. Directory enumeration skips symlinks and limits a snapshot to 2,000 entries. Empty directories can be removed, while non-empty directories are deliberately preserved.

## Recoverable local trash

Deleted items are moved into the vault's hidden `.cloud/trash` directory. A UUID-named sidecar stores the original vault-relative path; it is not mixed into the normal catalog scan. Restore validates the stored path, recreates a missing parent directory when needed, and refuses to overwrite an existing destination. Permanent deletion removes files or empty directories only. Trash stays on the same device and is not a backup.

## Local previews, snapshots and duplicate scans

Text preview uses a bounded prefix read and is rendered as inert UTF-8 text. It does not execute HTML, scripts or embedded content. Raster image thumbnails are generated on demand in a hidden `.cloud/thumbnails` cache, keyed by path, file size and modification time. Source size, dimensions, decoder allocation and cached entry count are bounded. A local version snapshot is a UUID-addressed copy in the hidden `.cloud/versions` directory with sidecar metadata; the catalog does not index its bytes. Restore first snapshots the currently materialized file, stages the chosen revision in a temporary sibling and then replaces the destination with rollback on failed rename. Snapshot retention is bounded per file. Exact duplicate detection prefilters by file size, processes candidates in batches of 96 and streams uncached content through one reusable 1 MiB buffer. Verified BLAKE3 digests persist locally and are reused only while file size and nanosecond modification time still match. Results are constrained to the current verification generation; hashing remains an explicit local action, not a background watcher.

## Future sync data path

### Upload

1. Reconcile local filesystem events into durable metadata and a change journal.
2. Open the source as a bounded asynchronous stream.
3. Divide the stream into chunks and compute BLAKE3 digests.
4. Request or resume an upload session and obtain missing chunk ranges.
5. Send chunks with a bounded in-flight window.
6. Verify the assembled object hash before committing a new immutable revision.

### Download

1. Resolve the remote item ID to immutable metadata.
2. Download missing chunks into temporary files.
3. Verify chunk and full-object digests.
4. Flush the completed temporary file.
5. Rename it into the vault only after verification.

These remote steps are future architecture, not implemented 0.4.1 behavior.

## Concurrency policy

- No unbounded task spawning for file transfers or scans.
- Directory snapshots have a fixed upper bound.
- Disk scanning and SQLite access run on a blocking worker.
- Queue capacity and in-flight chunk count are explicit configuration.
- Every future transfer must support cancellation and retry boundaries.
- CPU-heavy hashing must be measured before introducing extra worker pools.

## Current limitations

- The desktop is a usable local drive, not yet a hosted cloud service.
- Filesystem reconciliation is scan-based, not watcher-driven incremental indexing.
- Text preview is limited to a small UTF-8 prefix; PDF and video previews, video thumbnails and virtualized large-directory rendering are not implemented.
- The server is still a health/status shell; authentication, remote metadata, object storage and remote transfer routes are absent.
- SQLite metadata is local and is not encrypted by the application.

Architecture diagrams describe both implemented components and explicitly marked future boundaries.
