# Roadmap

Milestones are targets, not promises. A feature is complete only when its implementation, tests and documentation exist. Cloud is local-first today; future remote infrastructure is not represented as working sync.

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

## 0.4.0 — desktop experience and recoverable local trash

- [x] White desktop canvas and refined navigation hierarchy
- [x] Recoverable Recently Deleted with path-preserving restore
- [x] Collision-safe restore and guarded permanent deletion
- [x] File-type icon artwork and sidebar navigation

## 0.4.1 — personal library intelligence

- [x] Original blue-only Cloud mark and blue-white design system
- [x] Tabler Outline icons with MIT license notice included
- [x] Smart Images, Documents and Media collections
- [x] On-demand exact-content duplicate detection using streamed BLAKE3 hashes
- [x] Bounded UTF-8 text preview
- [x] Manual local version snapshots with restore and capped per-file retention
- [x] On-demand raster thumbnails for JPEG, PNG, WebP, GIF and BMP with a bounded cache
- [x] CI workflow for capturing the real app in landscape and uploading demo artifacts
- [ ] Cross-platform visual regression baselines and accessibility review

## 0.4.2 — performance and interface refinement

- [x] Show the last committed catalog immediately, then reconcile in a delayed background worker
- [x] Run full filesystem reconciliation through a separate WAL connection
- [x] Update catalog metadata per path after imports, folder creation, rename, trash and restore
- [x] Debounce search and ignore stale asynchronous results
- [x] Cache reusable SVG handles and cap visible catalog snapshots at 500 entries
- [x] Maintain file/folder/byte counters through SQLite triggers
- [x] Re-index restored folders without scanning unrelated vault paths
- [ ] Publish real desktop showcase GIFs and a 4K landscape screenshot
- [ ] Replace temporary bundled icon artwork with approved Color-style SVG assets after a valid SVG license/source is supplied
- [ ] Record benchmark baselines for startup time, scan time, search p95, import throughput and peak RSS

## 0.4.3 — scalable local library and color-icon architecture

- [x] Migrate the local catalog to schema v3 without discarding existing metadata
- [x] Cache verified BLAKE3 digests by relative path, byte size and nanosecond modification time
- [x] Invalidate hash cache rows when file paths or indexed file metadata change
- [x] Process duplicate candidates in fixed-size batches with a reusable bounded buffer
- [x] Add keyset-based 250-entry pagination and explicit Load more actions
- [x] Split icon rendering and SVG handle caching into a dedicated UI module
- [x] Add twelve original multicolor SVG navigation/action assets
- [x] Run Iced tasks on the Tokio executor required by async vault I/O and blocking catalog work
- [x] Encode showcase GIFs directly from desktop capture and enforce hard job/capture timeouts
- [ ] Publish a verified 4K landscape screenshot and short GIF walkthroughs
- [ ] Publish named-hardware benchmark results for scan duration, duplicate cold/warm passes, search p95 and peak RSS
- [ ] Complete keyboard navigation, focus-visible and screen-reader review
- [ ] Replace original icons with the exact Icons8 Color pack only after asset-level redistribution permission and the source files are supplied

## 0.5 — fast media library and resilient local changes

- [ ] Video thumbnail generation with a bounded disk cache
- [ ] Native filesystem watcher adapters (notify hints, not source of truth)
- [ ] Debounced reconciliation with periodic missed-event recovery
- [ ] Durable local mutation journal and crash-recovery tests
- [ ] Automatic snapshot-on-change policy with retention and disk quota controls
- [ ] Virtualized large-directory row rendering and stable selection during incremental loads
- [ ] PDF/image/video preview adapters that never execute untrusted content
- [ ] Keyboard navigation, screen-reader labels and localization pass


## 0.6 — private multi-device sync foundation

- [ ] Versioned account and authentication protocol
- [ ] Device enrollment, naming, session renewal and revocation
- [ ] Server metadata store, revision log and per-device change cursor
- [ ] S3-compatible immutable object-storage adapter
- [ ] Resumable, idempotent multipart upload/download sessions
- [ ] Content-addressed object storage and cross-device transfer deduplication
- [ ] Bounded transfer scheduler with retry, cancellation, pause and resume
- [ ] Conflict preservation, user-directed resolution, version history and tombstones
- [ ] TLS, scoped authorization, quotas, rate limits and abuse controls
- [ ] Offline/online integration tests using two or more independent clients

## 0.7 — account ecosystem and collaboration

- [ ] Shared folders with roles and scoped permissions
- [ ] Link sharing with expiry, password policy and revocation
- [ ] Activity history and security audit events
- [ ] Storage quotas and transparent usage reporting
- [ ] Admin/device management and account export
- [ ] Cross-platform setup, restore and migration experience

## 0.8 — subscriptions and hosted operations

- [ ] Define free and paid storage tiers only after realistic infrastructure cost modelling
- [ ] Integrate a payment provider and signed, server-verified subscription webhooks
- [ ] Entitlement service and grace-period handling; never trust client-side plan flags
- [ ] Usage metering, invoice/receipt support, cancellation and account deletion flows
- [ ] Abuse prevention, support tooling, retention and regional data policies
- [ ] Backups, restore drills, monitoring, incident response and SLOs

Subscriptions depend on a functioning hosted sync service, storage accounting, security review and operational support. Billing is not a substitute for implementing sync.

## 1.0 — production readiness

- [ ] Threat model and independent security review
- [ ] End-to-end encryption with key recovery, rotation and device lifecycle design
- [ ] Restore and disaster-recovery exercises
- [ ] Object-store and regional failure testing
- [ ] Load testing and documented SLOs
- [ ] Signed installers and verified auto-update channel
- [ ] Accessibility, localization and compatibility review
- [ ] Public API and on-disk format compatibility policy
- [ ] Documented service terms, privacy policy and data export/deletion process
