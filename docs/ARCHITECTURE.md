# Architecture

## Goals

1. Keep UI, domain logic, persistence and network protocols independently testable.
2. Process large files as streams and apply bounded concurrency.
3. Make data integrity and cancellation explicit.
4. Keep provider-specific behavior behind adapters.
5. Avoid a mandatory JavaScript runtime in the desktop application.

## Layers

```mermaid
flowchart TB
  subgraph Client
    VIEW["Iced view layer"]
    STATE["Application state"]
    FILES["File catalog"]
    TRANSFER["Transfer coordinator"]
    VIEW --> STATE --> FILES
    STATE --> TRANSFER
  end
  subgraph Shared Rust crates
    DOMAIN["cloud-core"]
    WIRE["cloud-protocol"]
    VAULT["cloud-storage"]
    QUEUE["cloud-sync"]
  end
  subgraph Service
    HTTP["Axum HTTP boundary"]
    AUTH["Authentication (planned)"]
    META["Metadata service (planned)"]
    BLOB["Object storage adapter (planned)"]
    HTTP --> AUTH --> META --> BLOB
  end
  FILES --> DOMAIN
  TRANSFER --> QUEUE
  TRANSFER --> VAULT
  HTTP --> WIRE
```

## Data path

### Upload

1. Enumerate the source through the local catalog.
2. Open the file as an asynchronous stream.
3. Divide the stream into bounded chunks.
4. Compute a BLAKE3 digest for each chunk and the complete object.
5. Ask the service for an upload session and missing chunk ranges (planned).
6. Send chunks with a bounded in-flight window (planned).
7. Verify the assembled object hash before marking it available (planned).

### Download

1. Resolve an object ID to immutable metadata (planned).
2. Download missing chunks into temporary files (planned).
3. Verify chunk and full-object digests.
4. Flush the completed temporary file.
5. Rename it into the vault only after verification.

## Concurrency policy

- No unbounded task spawning for file transfers.
- Queue capacity and in-flight chunk count are explicit configuration.
- Every transfer must support cancellation and retry boundaries.
- Disk I/O must not block the UI event loop.
- CPU-heavy hashing must be measured before introducing extra worker pools.

## Persistence boundaries

The local vault owns local filesystem paths. The protocol crate owns serialized types. The UI does not construct SQL or provider-specific object keys. A future metadata database should be accessed through a repository boundary and migrations must be versioned.

## Current limitations

The 0.1.1 server is a health/status shell, and the desktop UI uses preview rows. The architecture documents intended component boundaries; it does not imply that the remote upload/download pipeline is implemented.
