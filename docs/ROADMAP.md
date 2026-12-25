# Roadmap

Milestones are targets, not promises. A feature is complete only when implementation, tests and documentation exist.

## 0.1.x — engineering foundation

- [x] Rust workspace and cross-platform desktop shell
- [x] Local vault read/write primitives
- [x] Streaming BLAKE3 checksum and chunk digesting
- [x] Bounded sync command queue
- [x] Health/status service
- [x] Stable toolchain and dependency policy

## 0.2.x — usable local drive

- [x] Native multi-file picker
- [x] Local vault directory browsing and navigation
- [x] Bounded directory listing
- [x] Create folders, rename items and safe deletion
- [x] Streamed imports with atomic writes
- [x] Current-folder search and item details
- [x] Cross-platform per-user vault path

## 0.3.0 — personal library

- [x] SQLite metadata catalog with WAL journaling
- [x] Transactional full-scan reconciliation
- [x] Global file-name search
- [x] Persistent Favorites and Recents
- [x] Stable local metadata IDs across unchanged scans
- [x] Preserve metadata identity when renaming a folder or item
- [x] Run scans and database operations away from UI updates
- [x] Storage usage summary and bounded catalog snapshots

## 0.4.0 — desktop experience and recoverable local trash\n\n- [x] White iCloud-inspired desktop layout and refined typography\n- [x] Colorful SVG brand identity and file-type icon system\n- [x] Recently Deleted with path-preserving restore\n- [x] Collision-safe restore and guarded permanent deletion\n\n## 0.5 — incremental local sync foundation

- [ ] Native filesystem watcher adapters
- [ ] Debounced reconciliation and missed-event recovery scans
- [ ] Durable local mutation journal
- [ ] Thumbnail cache with explicit memory/disk budgets
- [ ] File previews and virtualized large-directory rendering
- [ ] Keyboard navigation, accessibility and localization pass

## 0.6 — private multi-device sync

- [ ] Versioned account and authentication protocol
- [ ] Device enrollment, naming and revocation
- [ ] Remote metadata store and change cursor
- [ ] S3-compatible immutable object storage adapter
- [ ] Resumable, idempotent multipart upload/download sessions
- [ ] Content-addressed object deduplication
- [ ] Transfer retry, cancellation, pause and resume
- [ ] Conflict detection, version history and tombstones
- [ ] TLS, scoped authorization, quotas and abuse controls

## 0.7 — collaboration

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
