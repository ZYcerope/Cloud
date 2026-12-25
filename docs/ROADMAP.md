# Roadmap

Roadmap items are targets, not promises. A milestone is complete only when implementation, tests and documentation exist.

## 0.1.x — engineering foundation

- [x] Rust workspace and cross-platform UI shell
- [x] Local vault write/read primitives
- [x] Streaming BLAKE3 checksum
- [x] Bounded chunk digesting
- [x] Bounded sync command queue
- [x] Health/status service
- [ ] Real filesystem indexing in the desktop client
- [ ] File open/import/export actions
- [ ] Stable configuration and logging policy
- [ ] CI verification on Linux, macOS and Windows

## 0.2 — usable local drive

- [ ] Native file picker integration
- [ ] Real local catalog and folder navigation
- [ ] Rename, move, copy and delete with confirmation
- [ ] File previews and metadata panel
- [ ] Thumbnail cache with strict size limits
- [ ] Search index with incremental updates
- [ ] Keyboard navigation and accessibility pass

## 0.3 — private sync foundation

- [ ] Versioned authentication protocol
- [ ] SQLite metadata store and migrations
- [ ] S3-compatible object storage adapter
- [ ] Resumable multipart upload/download sessions
- [ ] Content-addressed deduplication
- [ ] Transfer retries, cancellation and pause/resume
- [ ] End-to-end integrity verification

## 0.4 — multi-device workflow

- [ ] Device enrollment and revocation
- [ ] Change journal and incremental sync
- [ ] Conflict detection and explicit resolution
- [ ] File version history
- [ ] Background sync and platform lifecycle integration
- [ ] Bandwidth and battery-aware scheduling

## 0.5 — collaboration

- [ ] Shared folders and scoped permissions
- [ ] Link sharing with expiry and revocation
- [ ] Activity history
- [ ] Admin and storage quota controls

## 1.0 — production readiness

- [ ] Security review and threat model sign-off
- [ ] Restore and disaster-recovery exercises
- [ ] Multi-region/object-store failure testing
- [ ] Load testing and documented SLOs
- [ ] Installer signing and update channel
- [ ] Accessibility and localization review
- [ ] Public API and data-format compatibility policy
