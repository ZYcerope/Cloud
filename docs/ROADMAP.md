# Roadmap

Milestones are targets, not promises. A feature is complete only when implementation, tests, documentation and the relevant integration checks exist.

## 0.1.x — engineering foundation

- [x] Rust workspace and cross-platform desktop shell
- [x] Local vault read/write primitives
- [x] Streaming BLAKE3 checksums and chunk digesting
- [x] Bounded synchronization queue
- [x] Health/status service
- [x] Stable toolchain and dependency policy

## 0.2.x — usable local drive

- [x] Native multi-file picker
- [x] Local vault browsing and navigation
- [x] Bounded directory listing
- [x] Create folders, rename items and safe deletion
- [x] Streamed imports with atomic writes
- [x] Current-folder search and item details
- [x] Cross-platform per-user vault paths

## 0.3.x — persistent personal library

- [x] SQLite metadata catalog with WAL journaling
- [x] Transactional full-scan reconciliation
- [x] Global file-name search
- [x] Persistent Favorites and Recents
- [x] Stable local metadata IDs
- [x] Preserve metadata identity on rename
- [x] Run scans/database work away from UI updates
- [x] Storage usage and bounded result snapshots

## 0.1.3 — event-driven sync/security foundation (requested package label)

- [x] Recursive cross-platform watcher adapter
- [x] Bounded event channel and debounce/coalescing
- [x] Explicit reconciliation on overflow/ambiguous rename
- [x] Atomic watcher metadata + durable journal updates
- [x] Pending/in-flight/retry/committed/conflict/failed journal state
- [x] In-flight crash recovery
- [x] Bounded journal scheduler and retry backoff
- [x] Chunk-level XChaCha20-Poly1305 and DEK wrapping primitives
- [x] OIDC PKCE state/nonce helper and OS credential-store adapter
- [x] Bounded local WebP thumbnail cache primitive
- [x] Account/device/revision/cursor/share protocol models
- [x] Lucide SVG icon subset with preserved licensing notices
- [x] Inter preferred system font with native fallback

## 0.1.4 — local sync and preview hardening

- [x] FastCDC 2020 streaming content-defined chunking
- [x] Configurable minimum, average and maximum chunk sizes
- [x] Per-chunk BLAKE3 digests and deterministic chunk-offset tests
- [x] Thumbnail cache source-digest verification
- [x] Reject unsafe non-regular thumbnail cache entries
- [x] Neutral white and blue-gray readiness styling with package-driven version label
- [ ] Native screenshots and screen recording captured from the running desktop build
- [ ] Measured idle memory, watcher latency, large-vault scan time and frame pacing

## 0.2 — remote private-sync service

- [ ] OIDC discovery, browser authorization, token exchange and ID-token validation
- [ ] Account sessions, device enrollment and device revocation
- [ ] Authenticated metadata API and change-feed cursor
- [ ] Immutable object manifest store
- [ ] S3-compatible encrypted object storage adapter
- [ ] Idempotent resumable upload/download sessions
- [ ] Bounded transfer worker with cancellation and pause/resume
- [ ] Two-device online/offline convergence tests

## 0.3 — complete E2EE and file lifecycle

- [ ] Account root-key and device-key hierarchy
- [ ] Device-to-device key envelopes and safe key rotation
- [ ] Recovery-key creation, verification and recovery flow
- [ ] Encrypt sensitive metadata as well as file contents
- [ ] Independent cryptographic review and attack-surface tests
- [ ] Native file previews and desktop thumbnail presentation
- [ ] Large-directory virtualization and keyboard/accessibility pass

## 0.4 — collaboration and history

- [ ] Server-side viewer/editor ACLs
- [ ] Share links with expiry, passwords, limits and revocation
- [ ] Immutable version history and restore-as-new-revision
- [ ] Conflict-copy UI and comparison
- [ ] Recently deleted/tombstone retention and audit log
- [ ] Quotas and storage management

## 0.5 — native ecosystem integration

- [ ] macOS File Provider extension and file placeholders
- [ ] Windows Cloud Files API and hydration/dehydration
- [ ] Linux GVfs/FUSE integration strategy and packaging
- [ ] Mobile clients and device lifecycle UX
- [ ] Background sync scheduling aware of bandwidth, battery and metered links

## 1.0 — production readiness

- [ ] Threat model and independent security review
- [ ] Disaster recovery and restore exercises
- [ ] Object-store/regional failure testing
- [ ] Load testing and documented p50/p95/SLOs
- [ ] Signed installers, update signing and verified auto-update channel
- [ ] Accessibility, localization and compatibility review
- [ ] On-disk format and public API compatibility policy
