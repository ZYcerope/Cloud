# Roadmap

Milestones are targets, not promises. A feature is complete only when implementation, tests and documentation exist.

## 0.1.x — engineering foundation

- [x] Rust workspace and cross-platform UI shell
- [x] Local vault write/read primitives
- [x] Streaming BLAKE3 checksum
- [x] Bounded chunk digesting
- [x] Bounded sync command queue
- [x] Health/status service
- [x] Stable toolchain and dependency policy

## 0.2 — usable local drive

- [x] Native multi-file picker
- [x] Real local vault directory browsing
- [x] Bounded directory listing (2,000 entries per view)
- [x] Folder navigation and breadcrumbs
- [x] Create folders and rename files
- [x] Delete files and empty folders safely
- [x] Streamed imports with atomic writes
- [x] Current-folder search and metadata panel
- [x] Cross-platform per-user vault path
- [ ] Persistent favorites and recently opened view
- [ ] Global incremental search index
- [ ] Thumbnail cache with strict memory/disk budgets
- [ ] Keyboard navigation, accessibility and localization pass
- [ ] Virtualized large-directory rendering

## 0.3 — private sync foundation

- [ ] Versioned account and authentication protocol
- [ ] SQLite metadata store and explicit schema migrations
- [ ] S3-compatible object storage adapter
- [ ] Resumable, idempotent multipart upload/download sessions
- [ ] Content-addressed object deduplication
- [ ] Transfer retries, cancellation, pause and resume
- [ ] End-to-end integrity verification
- [ ] TLS, scoped authorization and abuse controls

## 0.4 — multi-device workflow

- [ ] Device enrollment, naming and revocation
- [ ] Durable change journal and incremental sync cursor
- [ ] Offline-first upload/download scheduler
- [ ] Conflict detection and explicit resolution
- [ ] Immutable file version history
- [ ] Background sync and platform lifecycle integration
- [ ] Bandwidth-aware and battery-aware scheduling

## 0.5 — collaboration

- [ ] Shared folders and scoped permissions
- [ ] Link sharing with expiry and revocation
- [ ] Activity history and audit events
- [ ] Quotas and storage management

## 1.0 — production readiness

- [ ] Threat model and independent security review
- [ ] End-to-end encryption with key recovery and rotation design
- [ ] Restore and disaster-recovery exercises
- [ ] Object-store and regional failure testing
- [ ] Load testing and documented SLOs
- [ ] Signed installers and verified auto-update channel
- [ ] Accessibility, localization and compatibility review
- [ ] Public API and on-disk format compatibility policy
