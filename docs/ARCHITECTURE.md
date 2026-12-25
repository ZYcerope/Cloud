# Architecture

## Architecture goals

Cloud is designed as a local first file system client with a secure remote service boundary. The design prioritizes correctness, bounded resource use, portability and a small operational footprint.

1. Keep UI, domain logic, persistence, local storage, cryptography and network protocols independently testable.
2. Never place file bodies or secret keys in the metadata database.
3. Process files as bounded streams. Do not allocate a complete large file just to hash, encrypt or upload it.
4. Persist local mutations before dispatching them to workers.
5. Treat filesystem events as hints. Reconcile after sleep, overflow, watcher restart and on a periodic schedule.
6. Use immutable revisions and idempotent operations so retrying cannot silently corrupt or overwrite another version.
7. Separate authentication, device identity, authorization and content decryption.
8. Start with a modular monolith. Split services only when reliability, security isolation or measured load justify the operational cost.

## Competitor lessons

### OpenCloud

OpenCloud models storage as spaces and registries. Personal files, team drives and incoming shares can all be expressed as spaces with their own owners, permissions, quotas and types. Cloud adopts the space model because it makes user and team libraries explicit. It does not copy OpenCloud's complete distributed service topology at this stage.

Reference: [OpenCloud architecture and concepts](https://doc.owncloud.com/ocis/latest/architecture/architecture.html).

### Syncthing

Syncthing compares block hashes, verifies downloaded blocks before accepting them and combines filesystem notifications with periodic full scans. Cloud follows the same correctness rule: a watcher improves latency, but it is not the authoritative record of filesystem state.

Reference: [Syncthing synchronization model](https://docs.syncthing.net/users/syncing.html).

### Seafile

Seafile's block level synchronization demonstrates why a small edit should not require uploading the entire file. Cloud uses FastCDC 2020 as its planned content defined chunking strategy. Chunk size parameters remain benchmark controlled rather than permanent product constants.

Reference: [Seafile block level synchronization](https://manual.seafile.com/).

## Client architecture

```mermaid
flowchart TB
    VIEW[Native desktop UI]
    FS[Filesystem adapter]
    WATCH[Event watcher]
    SCAN[Full reconciliation]
    CATALOG[SQLite catalog]
    JOURNAL[Durable operation journal]
    CDC[Streaming FastCDC]
    HASH[BLAKE3 chunk digest]
    CRYPTO[Authenticated encryption]
    QUEUE[Bounded transfer queue]
    VIEW --> CATALOG
    FS --> WATCH --> CATALOG
    SCAN --> CATALOG
    CATALOG --> JOURNAL --> CDC --> HASH --> CRYPTO --> QUEUE
```

### Filesystem changes

A native watcher reports possible changes. The event stream is bounded and coalesced. On overflow, ambiguous renames or watcher failure, the client records a reconciliation request and scans the vault. A low activity schedule should run a jittered reconciliation even while the watcher is healthy; the interval can be tuned per folder.

### Local catalog and journal

SQLite WAL stores names, relative paths, timestamps, sizes, content digests, favorites, recents and synchronization metadata. The journal stores operation IDs, monotonically increasing sequence values, operation types, revision references and retry state. File bodies, bearer tokens and encryption keys are never stored in the catalog.

A local filesystem mutation and its journal entry must be committed atomically wherever possible. On restart, in flight operations are returned to a retryable state. The in memory queue is only a scheduling layer; SQLite remains the durable source of truth.

### Chunk pipeline

FastCDC 2020 finds stable content defined chunk boundaries from a streaming reader. Each yielded chunk is hashed with BLAKE3 and passed to the caller one at a time. The callback can encrypt and transfer the chunk without collecting every chunk body in memory. Current default parameters are 256 KiB minimum, 1 MiB average and 4 MiB maximum. These values must be adjusted only after testing real file distributions and CPU/memory cost.

The chunker's rolling fingerprint is not a cryptographic digest. BLAKE3 is calculated independently for integrity and content identity. Authenticated encryption is another independent layer.

## Remote service target

```mermaid
flowchart TB
    CLIENT[Desktop clients]
    EDGE[HTTPS API]
    AUTH[Account and device identity]
    SPACE[Space membership and access]
    META[PostgreSQL metadata]
    OUTBOX[Transactional outbox]
    OBJECTS[S3 compatible ciphertext storage]
    CLIENT --> EDGE
    EDGE --> AUTH
    EDGE --> SPACE
    EDGE --> META
    META --> OUTBOX
    EDGE --> OBJECTS
```

The first hosted service should be one Rust process with modular domains and independent worker pools. PostgreSQL provides transactions and durable metadata. An S3 compatible store contains immutable encrypted objects. A Rust object storage abstraction can support local development and alternate object providers.

Do not add a distributed message broker, Redis cache or multiple network services by default. Use a transactional outbox and a bounded worker first. Add a broker only after metrics demonstrate that multiple independent consumers or cross region fan out require it.

## Accounts, devices and spaces

- An account is the root identity and billing boundary.
- A device is a separately enrolled and revocable client instance.
- A space is a personal, team or shared collection with its own quota and permissions.
- Membership grants scoped read, write, share and administration capabilities.
- Sign in proves account access. It does not prove possession of decryption keys.

Device enrollment should use an authenticated one time approval flow. A new device creates its own signing and key agreement identities. Existing trusted devices or an explicitly designed recovery key authorize the new device's key envelope. Revocation blocks future API access and prevents new envelopes from being issued to the revoked device.

## Encryption and privacy target

Each immutable file revision has a random data encryption key. The key encrypts chunks with XChaCha20 Poly1305 and authenticates the account, space, item, revision and chunk index as associated data. The data key is wrapped for each authorized device. Rotation creates new envelopes and does not rewrite every ciphertext chunk unless policy requires it.

A complete implementation needs:
- authenticated device identity and signed enrollment;
- device key backup and recovery with a user controlled recovery method;
- rotation and revocation semantics;
- encrypted manifests and privacy conscious paths/metadata;
- replay protection, nonce uniqueness and key erasure rules;
- an independent cryptographic review and recovery drills.

The current crypto crate supplies building blocks only. It is not yet a complete end to end encryption product. OIDC tokens and content keys remain separate.

## Revisions and conflict handling

A revision is immutable and points to a verified manifest. An upload is idempotent and resumable. A revision becomes current only after every chunk has been stored and hash verified and the metadata transaction succeeds. A concurrent edit creates a conflict branch or preserved copy, never a silent overwrite.

## Sharing

Share links must have explicit scopes, optional expiry, revocation and bounded downloads. Store a hash of the link token. If the shared content remains end to end encrypted, the decryption capability must not be sent to the service as ordinary API metadata. Shared device membership and link access must be represented in the key envelope model.

## Native cloud files

A real cloud drive requires operating system integration:
- macOS: File Provider extension.
- Windows: Cloud Files API.
- Linux: a supported GVfs or FUSE integration.

A filesystem watcher alone cannot create Finder or Explorer placeholders, fetch-on-open behavior or offline pinning. Those features are release gates for an iCloud replacement claim.

## Current implementation boundary

The 0.1.4 branch currently provides a native local desktop application, SQLite catalog and journal, filesystem watcher, retry scheduler, crypto primitives, auth helpers, preview generation and protocol models. FastCDC streaming is being added to the shared core crate.

The hosted identity service, PostgreSQL metadata API, remote storage adapter, transfer worker, complete E2EE lifecycle, shares, versions and native placeholders are target architecture, not completed features.
