# Architecture

## Goals

1. Keep UI, domain logic, persistence, local storage, cryptography and network protocols independently testable.
2. Keep file contents off the metadata database and UI rendering path.
3. Process large files as bounded streams and apply backpressure.
4. Persist local mutation intent before handing work to an in-memory queue.
5. Treat filesystem events as hints and recover from overflow or process sleep.
6. Keep identity, device, object revision and encryption-key lifecycles separate.
7. Avoid a mandatory JavaScript runtime in the desktop application.

## Runtime layers

```mermaid
flowchart TB
  subgraph Desktop
    VIEW["Iced view layer"]
    STATE["Application state"]
    WATCH["cloud-watcher"]
    BATCH["Debounce / coalesce"]
    CATALOG["cloud-catalog"]
    SQLITE["SQLite WAL + durable journal"]
    VIEW --> STATE
    WATCH --> BATCH --> CATALOG --> SQLITE
    STATE --> VAULT["cloud-storage"]
    VAULT --> FS["Local filesystem"]
    STATE --> PREVIEW["cloud-preview"]
    STATE --> CRYPTO["cloud-crypto"]
    SQLITE --> SCHED["cloud-sync scheduler"]
    SCHED --> QUEUE["Bounded in-memory queue"]
  end
  subgraph Shared contracts
    WIRE["cloud-protocol"]
    AUTH["cloud-auth · PKCE + keyring"]
  end
  subgraph Future remote service
    HTTP["Axum API"]
    AUTHZ["Authentication + authorization"]
    META["Metadata / immutable revisions"]
    BLOB["Encrypted object storage"]
    HTTP --> AUTHZ --> META --> BLOB
  end
  QUEUE -. "future transfer worker" .-> WIRE
  WIRE -. "future API" .-> HTTP
```

## Filesystem watcher and reconciliation

`cloud-watcher` uses the platform-selected backend from `notify` and watches the local vault recursively. It filters access-only signals and Cloud internal temporary files, normalizes paths to vault-relative names, and maps create/modify/remove/rename events to small domain records.

The watcher uses a bounded channel. A 250 ms debounce window coalesces bursts before producing a batch. If the channel fills, the native callback sets an overflow flag; the consumer emits a `rescan_required` batch instead of pretending no event was lost. An ambiguous rename also requests a rescan. The desktop runs this as an Iced subscription, with worker/database work in a blocking task.

Native watcher events are not authoritative. Files can change while the app sleeps, a native event queue can overflow, or a backend can report a partial rename. Explicit refresh, startup scan and overflow recovery perform a complete transactional scan. A native watcher should never be used as the only source of truth.

## Local catalog and journal

The `cloud-catalog` crate stores names, paths, timestamps, sizes, stable IDs, Favorites, Recents and sync metadata. SQLite uses WAL journaling and indexes for parent/name, recent activity and favorite lookups. File bytes are never stored in SQLite.

The journal stores:
- monotonic local sequence number;
- stable opaque operation ID;
- operation type (upsert, remove, rename or rescan);
- vault-relative source/target paths;
- state, attempt count, retry deadline and bounded error message;
- creation timestamp.

Watcher upserts/removals and catalog changes are committed in the same SQLite transaction as their journal record. A rename updates the path prefix and records the journal entry in one transaction. If the process exits while an entry is `in_flight`, startup recovery returns it to `pending`. This avoids losing a queued operation when an in-memory channel disappears.

The journal never stores file bytes, access tokens or encryption keys. Paths are validated as relative paths and never used as remote object-store keys.

## Scheduler and transfer boundary

`cloud-sync` reads due journal records in sequence order, claims them, and sends them through a bounded Tokio MPSC channel. A full channel applies backpressure. If the queue is closed, a claimed entry returns to retry with a deterministic exponential delay and per-operation jitter. A maximum-attempt policy prevents permanent errors from retrying forever.

The in-memory queue is not the durable source of truth; SQLite is. A future transfer worker must:
1. resolve the operation's immutable base revision;
2. check cancellation and account/device authorization;
3. prepare a manifest and chunk digest list;
4. stream encrypted chunks within a configured byte/concurrency budget;
5. verify each object and server revision;
6. mark the journal operation committed only after a remote commit response;
7. preserve both local and remote changes on a revision conflict.

The remote transfer worker and remote service are not implemented in 0.1.4.

## Encryption

`cloud-crypto` uses XChaCha20-Poly1305. Each object revision uses a random file data-encryption key (DEK); each chunk has its own random 24-byte nonce and authenticates the account ID, item ID, immutable revision ID and chunk index as associated data. The 8 MiB plaintext chunk cap is a memory-safety boundary, not a speed claim.

The DEK can be wrapped by a separate account/device wrapping key. Wrapping-key storage, device-to-device key envelopes, account recovery, key rotation and metadata encryption remain to be designed and reviewed. Authentication and encryption are separate: an OIDC access token does not decrypt a file, and a file hash is not proof of identity.

## Identity and device model

`cloud-auth` contains PKCE state/nonce/verifier and a native credential-store adapter. It does not yet perform provider discovery, open the browser, exchange authorization codes, validate provider signing keys or enroll a device with a remote service. The wire models in `cloud-protocol` define account/device records, but the service has no account API yet.

Access and refresh tokens belong in the OS credential store, never SQLite or ordinary configuration files. A future server must verify OIDC ID tokens (issuer, audience, signature, expiry and nonce) and authorize every object operation.

## Preview and thumbnail pipeline

`cloud-preview` decodes local image files with input, dimension and decoder-allocation limits, verifies the BLAKE3 source digest before decode, writes WebP thumbnails to a content-digest-keyed local cache, rejects unsafe cache entries and prunes to a configured byte budget. The cache is a derived local asset and can be rebuilt. It is not a remote thumbnail service and is not yet integrated into the desktop grid preview.

## Future OS integration

A native watcher alone does not provide the full iCloud experience:
- macOS needs a File Provider extension to expose remote placeholders and hydration to other apps.
- Windows needs Cloud Files API integration for placeholder files and hydration.
- Linux needs a deliberate GVfs/FUSE/desktop integration strategy.

Those platform-specific providers are adapters over the same catalog, journal and transfer engine; they are not part of the current 0.1.3 milestone.


## Target remote-service topology

The target service should borrow OpenCloud's clear separation of access gateway, application responsibilities and storage, but Cloud should not start with a fleet of microservices. A modular monolith is the better first deployment: one authenticated Axum API boundary, explicit internal modules, and a bounded background worker. This avoids distributed transactions and a permanent message-broker tax while the product has one service team and low traffic.

The initial production topology should be:

- **Identity:** OIDC Authorization Code with PKCE on clients; server verifies signatures, issuer, audience, expiry and nonce. Device credentials are short-lived and revocable.
- **Metadata:** PostgreSQL for accounts, devices, stable item IDs, immutable revisions, ACLs, per-account change cursors, quotas and transactional outbox records.
- **Objects:** S3-compatible storage for immutable ciphertext chunks. The API issues narrowly scoped, short-lived upload/download capabilities. The server never receives plaintext file keys.
- **Worker:** one separately supervised process or worker pool for resumable transfer coordination, garbage collection, retention, notifications and outbox delivery.
- **Events:** PostgreSQL transactional outbox first. Add NATS JetStream only when independent consumers, replay or multi-node fan-out justify its additional operational cost.
- **Observability:** structured redacted logs, OpenTelemetry traces/metrics, health/readiness probes, queue depth, storage errors and per-operation latency.

The API and object store must be independently replaceable behind interfaces. Do not couple stable file identity to bucket names, filesystem paths or storage provider URLs. Keep the desktop usable offline and never label a file synced until a verified remote revision commit is acknowledged.

## Content-defined chunking

`cloud-core` uses FastCDC 2020 as a streaming boundary finder. Its defaults are 256 KiB minimum, 1 MiB average and 4 MiB maximum; these are starting parameters, not proven optima. Each chunk receives a BLAKE3 digest. The callback consumes one chunk at a time, allowing the transfer worker to encrypt and upload bounded buffers. Changing chunk parameters changes the manifest format and must be versioned. Benchmark against fixed-size blocks on representative documents, media and virtual-machine images before changing defaults.

## Current limitations

- The desktop is a usable local drive with event-driven metadata maintenance, not a hosted cloud service.
- Remote accounts, device enrollment, metadata API, object storage and network transfers are absent.
- Share links, ACL enforcement, revision history retention and restore APIs are not implemented.
- The current encryption module provides primitives, not a finished E2EE key lifecycle.
- File previews and thumbnails are not yet surfaced inside the desktop UI.
- The diagnostics HTTP service has no authentication and must remain loopback-only.

Architecture diagrams describe implemented components and clearly marked future boundaries.
