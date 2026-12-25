<div align="center">
  <img src="assets/brand/cloudmark.svg" width="88" height="88" alt="Cloud">
  <h1>Cloud</h1>
  <p><strong>A calm, fast home for your files.</strong></p>
  <p>Rust desktop · Local first · Fast file library · Clean white interface</p>
  <img src="https://img.shields.io/badge/version-0.1.4-111111?style=flat-square" alt="Version 0.1.4">
  <img src="https://img.shields.io/badge/Rust-1.101.0-111111?style=flat-square&logo=rust&logoColor=white" alt="Rust">
  <img src="https://img.shields.io/badge/License-Apache--2.0-111111?style=flat-square" alt="Apache 2.0">
</div>

---

## What Cloud is

Cloud is a Rust desktop drive with a clean, white file library and a local first storage engine. The interface takes visual direction from iCloud Drive, while the implementation is designed to work across Windows, macOS and Linux.

**0.1.4 is an engineering foundation release, not an iCloud replacement yet.** Local file operations, indexing, filesystem monitoring, durable change tracking, content defined chunking and cryptographic building blocks are being developed and tested. Production sign in, remote storage, multi device sync, sharing, native cloud placeholders and mobile clients are not complete.

The distinction matters: a local file appearing in the library is not evidence that it has reached another device. Cloud will only show a remote state after a server has acknowledged and verified the corresponding revision.

## Product principles

- **Quiet interface:** white surfaces, restrained gray text, one clear blue action color, no green status decoration, no decorative surface gradients or noisy cards. File icons use restrained blue, violet, amber and coral gradients to make file types recognizable.
- **Local first:** files remain available on the device when offline.
- **Correctness before speed claims:** watcher events are hints; reconciliation and content hashes detect missed changes.
- **Bounded work:** file reads, chunk buffers, queues, previews and retry loops have explicit limits.
- **Encrypted objects:** content encryption is separate from account authentication.
- **Preserve user data:** conflicts and previous revisions must never be silently discarded.
- **Evidence over slogans:** performance numbers are published only with a repeatable workload and named hardware.

## Current implementation

| Area | 0.1.4 status |
|---|---|
| Native Rust desktop application | Implemented |
| White file library with All Files, Recents and Favorites | Implemented |
| Local vault, import, folder creation, rename and delete | Implemented |
| Persistent SQLite catalog and search | Implemented |
| Recursive filesystem watcher with bounded event queue | Implemented |
| Durable change journal and crash recovery | Implemented |
| Retry scheduler and back pressure | Implemented |
| FastCDC 2020 streaming chunk boundaries | Library implementation, validation pending |
| BLAKE3 chunk and file digests | Implemented |
| XChaCha20 Poly1305 encryption primitives | Library primitives |
| OIDC PKCE and operating system credential store | Integration primitives |
| Bounded WebP thumbnail generation | Library primitive |
| Account, device, revision and share contracts | Protocol models only |
| Production account service and device enrolment | Not implemented |
| Remote upload, download and cross device sync | Not implemented |
| Full end to end key management and recovery | Not implemented |
| Share links, version history and restore service | Not implemented |
| macOS File Provider and Windows Cloud Files integration | Not implemented |
| Linux virtual drive and mobile clients | Not implemented |

## Visual direction

The icon system uses original, color-coded vector artwork for folders, documents, PDF, images, video, audio, archives, code, spreadsheets and presentations. The app mark uses a layered blue and violet cloud with a file card. Icons remain crisp SVG assets and require no network requests at runtime.

The target is a familiar file browser: a steady sidebar, clear breadcrumb path, compact toolbar, readable file rows, subtle dividers and restrained typography. Blue is reserved for primary actions and selection. Status is conveyed with neutral text and icons rather than decorative green badges.

Screenshots and the screen recording are captured from the running desktop application by the demo workflow. They are not generated mockups.

![Cloud desktop library](docs/media/cloud-library.png)

![Cloud recent files](docs/media/cloud-recents.png)

![Cloud favorites](docs/media/cloud-favorites.png)

<video controls width="100%" src="docs/media/cloud-demo.mp4"></video>

[Open the 60 fps screen recording](docs/media/cloud-demo.mp4)

## Target architecture

The architecture borrows the useful parts of OpenCloud's storage space model without copying a large distributed service topology into an early product. Personal, team and shared libraries become explicit spaces with independent permissions and quotas. The first server is a modular Rust service with well separated domains, not a fleet of microservices that would add deployment and debugging cost before there is meaningful load.

```mermaid
flowchart TB
    subgraph Devices
      UI[Native desktop UI]
      FS[Native filesystem integration]
      CAT[SQLite catalog]
      JOURNAL[Durable change journal]
      CDC[FastCDC streaming]
      HASH[BLAKE3 verification]
      AEAD[XChaCha20 Poly1305]
      FS --> CAT
      CAT --> JOURNAL
      JOURNAL --> CDC --> HASH --> AEAD
      UI --> CAT
    end
    AEAD -->|Encrypted chunks and manifests| API
    subgraph Service
      API[Rust API]
      ID[Identity and device service]
      META[PostgreSQL metadata]
      OUTBOX[Transactional outbox]
      STORE[Object storage]
      API --> ID
      API --> META
      META --> OUTBOX
      API --> STORE
    end
```

### Client

- Rust native application with a UI layer separated from storage, sync and cryptography.
- SQLite WAL catalog for local metadata, search, favorites, recents and the durable journal.
- Native watcher for quick change detection, plus a periodic full reconciliation to recover from missed events.
- FastCDC streaming chunk boundaries so edits can reuse unchanged content. Each chunk gets a BLAKE3 digest and authenticated encryption before transfer.
- Bounded concurrency and back pressure. A large file must not become a full file sized RAM allocation.

### Service

- One Rust service with modular domains for identity, devices, spaces, metadata, revisions, shares and object access.
- PostgreSQL for transactional account and file metadata.
- S3 compatible object storage for immutable encrypted chunks. A storage abstraction can support local development and multiple object providers.
- Transactional outbox for reliable change events. Add a broker only when measurements show that direct workers and database backed delivery are insufficient.
- Public HTTPS API; internal modules communicate through typed interfaces. Avoid distributed transactions and duplicated sources of truth.

### Accounts and devices

An account owns spaces. Each enrolled device has its own identity and revocation state. Signing in proves account access; it does not decrypt file content. Device enrolment must bind a new device to the account through an authenticated approval flow. Revocation blocks future requests and key envelopes for that device.

The end to end encryption design must include per revision data keys, authenticated chunk metadata, device key envelopes, key rotation and a recovery method that does not give the server plaintext keys. The current crate provides encryption primitives only; the complete lifecycle still requires implementation and independent review.

### Sync, versions and sharing

A file revision is immutable. Its manifest lists ordered chunks, lengths and digests. Uploads are resumable and idempotent. A new revision becomes visible only after every referenced chunk is stored and verified. Conflicts preserve both edits.

Share links use narrow permissions, revocation, optional expiration and download limits. The service stores a hash of each link token, not the raw token. Version history is append only and supports restore by creating a new revision.

### Native operating system integration

A genuine cloud drive requires more than a watcher. macOS needs File Provider integration, Windows needs the Cloud Files API, and Linux needs a supported virtual filesystem integration. These are separate platform projects and must be validated on each operating system before Cloud can claim on demand files or Files On Demand behavior.

## Build and test

Requirements: Rust 1.101.0, Cargo, a C compiler for bundled SQLite and the native desktop build dependencies for your operating system.

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
cargo run -p cloud-desktop
```

Run the local diagnostics service with `cargo run -p cloud-server`. It binds to loopback and exposes health/status only. It is not a production sync service and must not be exposed to the public internet.

## Performance

Resource limits in code are safety bounds, not benchmark results. The performance plan defines idle CPU, memory, search latency, chunk throughput, sync reuse and UI frame pacing tests. No claim that Cloud beats iCloud, Syncthing, Seafile or OpenCloud is made until measurements are published.

See [Performance](docs/PERFORMANCE.md), [Architecture](docs/ARCHITECTURE.md), [Security](docs/SECURITY.md), [Sync design](docs/SYNC_DESIGN.md) and [Roadmap](docs/ROADMAP.md).

## License

Apache 2.0. Third party icon assets retain their original licenses; see [icon notices](assets/icons/README.md).
