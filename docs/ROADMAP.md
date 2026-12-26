# Cloud development roadmap

> **Target release range: 0.4.4 through 0.15.5.** This roadmap contains 72 sequential release milestones. The highest planned release is **0.15.5**. There is no later major-version target in this roadmap.

Cloud is a local-first desktop drive today. Remote accounts, remote object storage, multi-device sync, sharing and hosted operations remain future work until the code, tests and service infrastructure exist. A roadmap checkbox is not evidence of an implemented feature.

## Product engineering principles

1. **Protect user data first.** No performance optimization may weaken no-overwrite behavior, integrity verification or recovery.
2. **Bound every resource.** File counts, bytes, queues, tasks, cache size, parser work and network concurrency must have explicit limits.
3. **Keep local mode useful offline.** The desktop library must remain available when remote services are absent or unreachable.
4. **Measure before claiming.** Every performance claim must include workload, hardware, OS, method and raw result.
5. **Make operations recoverable.** Imports, snapshots, transfers, migrations and updates need clear commit and rollback boundaries.
6. **Secure by default.** Validate at every trust boundary; never trust a client-side permission check or filename extension.
7. **Ship sequentially.** Releases move in listed order. A milestone is not skipped because a later feature looks more exciting.

## Current baseline: 0.4.3

Implemented foundations include the Rust workspace, Iced desktop shell, local vault, bounded streaming reads/writes, BLAKE3 hashing, SQLite WAL catalog, transactional scan reconciliation, keyset catalog pages, duplicate detection, local trash, snapshots, thumbnails and a bounded in-memory sync command queue.

Important limitations at this baseline:
- The filesystem catalog is still primarily scan/reconciliation driven; a durable watcher pipeline is not complete.
- Trash and snapshot listing still scan local metadata directories and need stronger bounded pagination.
- The desktop entry point still owns too many responsibilities.
- The sync queue is an in-memory coordinator, not a durable remote sync engine.
- The server exposes health/status only; it is not an account or file-transfer service.
- Local snapshots and trash are not a backup against device loss or disk failure.
- The demo capture workflow has a known GIF-encoding timeout and is being hardened in 0.4.4.

## Common release gates

Every release must satisfy the gates applicable to its scope:

- **Correctness:** unit, integration, property and regression tests; no ignored failure hidden by weakening an assertion.
- **Data safety:** interrupted-operation tests, no-clobber tests, checksum verification and migration/restore checks.
- **Performance:** fixed datasets, warm/cold runs, p50/p95, peak RSS, CPU, I/O and hardware/OS disclosure.
- **Resource limits:** queue capacity, file/byte limits, cancellation behavior, cache quotas and bounded concurrency.
- **Security:** dependency audit, secret scan, path validation, permissions, parser limits and review of new trust boundaries.
- **Platform:** relevant Linux, Windows and macOS CI; platform-specific behavior is not inferred from one runner.
- **Release:** version consistency, changelog, reproducible artifacts, checksums, release notes and rollback procedure.
- **Documentation:** user-visible behavior and known limits are documented before a feature is marked complete.

## Historical milestones

### 0.1.x — engineering foundation
- [x] Rust workspace and cross-platform desktop shell.
- [x] Local vault read/write primitives.
- [x] Streaming BLAKE3 checksum and chunk digesting.
- [x] Bounded synchronization command queue.
- [x] Health/status service boundary.
- [x] Stable toolchain and dependency policy.

### 0.2.x — usable local drive
- [x] Native multi-file picker.
- [x] Local vault browsing and navigation.
- [x] Bounded directory listing.
- [x] Folder creation, rename and guarded deletion.
- [x] Streamed imports and cross-platform vault paths.

### 0.3.x — personal library
- [x] SQLite metadata catalog with WAL journaling.
- [x] Transactional filesystem reconciliation.
- [x] Global filename search, Favorites and Recents.
- [x] Stable metadata IDs across unchanged scans.
- [x] Background catalog work and storage counters.

### 0.4.0 — recoverable local trash
- [x] Desktop navigation and file-type icon system.
- [x] Recently Deleted with path-preserving restore.
- [x] Collision-safe restore and non-recursive permanent deletion.

### 0.4.1 — library intelligence
- [x] Smart Images, Documents and Media collections.
- [x] Exact duplicate detection using streamed BLAKE3.
- [x] Bounded text preview and raster thumbnails.
- [x] Manual local version snapshots.

### 0.4.2 — responsive local experience
- [x] Open the last committed catalog before background reconciliation.
- [x] Per-path catalog mutation after local operations.
- [x] Debounced search and stale-result rejection.
- [x] SQLite-triggered storage counters and SVG handle caching.

### 0.4.3 — scalable local library
- [x] Catalog schema v3 and persistent verified digest cache.
- [x] Fixed-size duplicate candidate batches.
- [x] Keyset pagination with 250-entry pages.
- [x] Dedicated icon rendering module and Tokio desktop executor.
- [ ] Publish verified 4K screenshot and walkthrough GIFs.
- [ ] Publish named-hardware performance baselines.
- [ ] Complete keyboard, focus and screen-reader review.

## Sequential release train

The next 72 releases are listed in strict order. Each release has an independent scope and exit gate; later work depends on the earlier data-safety and reliability foundations.


## 0.4.x release stream

### 0.4.4 — Atomic file installation and release stability

- [ ] Install streamed imports and snapshot contents through same-directory temporary files with no-clobber semantics; keep intentional replacement as a separate explicit API.
- [ ] Write snapshot sidecars atomically, clean temporary files on ordinary failures, and test concurrent destination races.
- [ ] Replace llvmpipe-heavy GIF palette filters with bounded PNG-frame capture and fast shared-palette encoding.
- [ ] Publish accurate 0.4.4 metadata and preserve the local-first product boundary.

**Exit gate:** Streaming writes never replace an existing destination; two concurrent writers produce exactly one winner; snapshot metadata is complete or absent; CI and demo capture finish within documented timeouts.

### 0.4.5 — Snapshot quota, retention and recovery

- [ ] Add per-file and whole-vault snapshot byte quotas, configurable retention, and a clear policy for insufficient space.
- [ ] Add an index for snapshot metadata so opening version history does not walk every snapshot in the vault.
- [ ] Add orphan detection for snapshot payloads and sidecars, with dry-run reporting before cleanup.
- [ ] Show storage usage attributable to snapshots and explain what is not a backup.

**Exit gate:** Quota checks are race-safe for one vault process; pruning never removes the newest valid snapshot; interrupted creation cannot expose an incomplete snapshot; recovery tests cover missing and corrupt sidecars.

### 0.4.6 — Trash pagination and bounded maintenance

- [ ] Add stable cursor pagination for Recently Deleted; keep memory proportional to the requested page, not total Trash size.
- [ ] Add a durable trash metadata index or bounded metadata cursor without reading every sidecar into a vector.
- [ ] Detect orphan payloads and sidecars and provide conservative cleanup with dry-run mode.
- [ ] Preserve collision-safe restore, original paths and non-recursive permanent deletion.

**Exit gate:** A simulated 100k-item Trash listing returns bounded pages with stable order; restore never overwrites; cleanup never deletes a live trash item.

### 0.4.7 — Vault path and filesystem boundary hardening

- [ ] Audit every path operation for symlink, junction/reparse-point and parent-directory races.
- [ ] Use handle-relative or platform-specific no-follow operations where available; document unavoidable platform differences.
- [ ] Reject special files and unsupported filesystem objects from import, preview, snapshot and delete flows.
- [ ] Add Unicode, reserved-name, case-folding and long-path test matrices.

**Exit gate:** Path traversal and symlink escape tests pass on Linux, macOS and Windows; unsupported file types fail closed; no test touches paths outside its temporary vault.

### 0.4.8 — Bounded background work and cancellation

- [ ] Introduce a shared work coordinator with explicit limits for scans, hashing, thumbnails, previews and catalog jobs.
- [ ] Add cooperative cancellation checkpoints to long-running loops and stale-request shutdown.
- [ ] Separate CPU-bound and I/O-bound work budgets; prevent unbounded spawn_blocking submissions.
- [ ] Expose progress, cancellation reason and queue saturation in desktop status.

**Exit gate:** Stress tests prove task count and memory remain bounded; cancellation stops at documented checkpoints; the UI remains interactive during concurrent jobs.

### 0.4.9 — Local-drive reliability baseline

- [ ] Add fault-injection tests for interrupted imports, restores, snapshot writes, catalog scans and migrations.
- [ ] Publish reproducible baseline measurements for startup, page load, search, full scan, duplicate scan, preview and peak RSS.
- [ ] Add a local-vault consistency checker and a non-destructive repair report.
- [ ] Close stale release branches and complete the 0.4 release checklist.

**Exit gate:** All supported failure points leave either the old or the fully committed new file; performance baselines include hardware, OS, dataset and command; recovery instructions are verified.


## 0.5.x release stream

### 0.5.0 — Filesystem watcher adapters

- [ ] Introduce a watcher abstraction with Linux, macOS and Windows adapters using a maintained Rust watcher library.
- [ ] Treat watcher events as hints, never as the source of truth; normalize create, modify, rename and remove events.
- [ ] Ignore the internal .cloud directory and avoid following symlinks.
- [ ] Keep manual full reconciliation available as a recovery path.

**Exit gate:** Platform contract tests cover event normalization; watcher loss cannot corrupt the catalog; manual reconciliation still reconstructs the library.

### 0.5.1 — Debounce and reconciliation engine

- [ ] Coalesce bursts of events by path and operation type with a bounded queue.
- [ ] Handle rename pairs, duplicate notifications, event overflow and watcher restart.
- [ ] Schedule periodic missed-event reconciliation and a full reconciliation after sleep/resume.
- [ ] Record scan generation and last successful reconciliation timestamp.

**Exit gate:** Synthetic event storms do not grow memory without bound; missed/overflowed events are repaired; duplicate notifications do not duplicate catalog rows.

### 0.5.2 — Durable local mutation journal

- [ ] Record import, rename, move-to-trash, restore and snapshot mutations in a local journal.
- [ ] Use operation IDs, monotonically increasing sequence numbers and explicit pending/committed/failed states.
- [ ] Make catalog updates replayable and idempotent after process restart.
- [ ] Add journal compaction with a recoverable checkpoint.

**Exit gate:** Crash/restart tests replay every committed mutation exactly once; incomplete operations remain visible for recovery; journal compaction preserves state.

### 0.5.3 — Incremental catalog generations

- [ ] Apply watcher events and journal entries as small catalog transactions instead of rescanning the complete vault.
- [ ] Batch catalog writes with a bounded row count and preserve WAL reader availability.
- [ ] Detect stale metadata by file identity, size and high-resolution modification time, then verify content hashes when needed.
- [ ] Expose full reconciliation progress and scan diagnostics.

**Exit gate:** Incremental updates converge to a full-scan reference result; no event sequence leaves stale or duplicate records; transactions remain bounded.

### 0.5.4 — Virtualized library and search

- [ ] Replace large in-memory row snapshots with virtualized visible-row rendering and stable selection IDs.
- [ ] Push filtering, sorting and pagination to indexed SQL queries.
- [ ] Add type/date/size filters and cancellation-aware search debounce.
- [ ] Measure query plans and add indexes only when benchmark evidence justifies them.

**Exit gate:** 100k-entry navigation keeps page allocations bounded; page transitions preserve selection; search p95 is measured on a published reference dataset.

### 0.5.5 — Preview pipeline and accessibility

- [ ] Introduce bounded preview adapters for PDF and video metadata/thumbnails without executing embedded content.
- [ ] Use a disk cache with byte quota, LRU eviction and source-fingerprint invalidation.
- [ ] Complete keyboard navigation, focus-visible behavior, screen-reader labels and localization scaffolding.
- [ ] Add preview parser limits for dimensions, archive entries, decompressed bytes and time.

**Exit gate:** Preview tests include malformed/oversized files; cache remains within quota; keyboard-only navigation covers all primary actions; accessibility review findings are tracked.


## 0.6.x release stream

### 0.6.0 — Persistent sync state machine

- [ ] Replace the in-memory-only sync queue as the source of truth with persisted operations in SQLite.
- [ ] Define explicit pending, preparing, transferring, verifying, committed, retry-wait, conflict and terminal-failure states.
- [ ] Use idempotency keys, operation IDs and durable per-device sequence numbers.
- [ ] Keep sync disabled by default until a compatible remote endpoint is configured.

**Exit gate:** Queue survives restart; replay is idempotent; cancellation and retry have deterministic transitions; local-only mode works without network.

### 0.6.1 — Retry, backpressure and worker scheduling

- [ ] Build bounded sync workers with per-account and per-device concurrency limits.
- [ ] Add exponential backoff with jitter, retry classification and maximum-attempt policy.
- [ ] Add pause/resume, user cancellation and shutdown draining.
- [ ] Persist byte progress and last successful checkpoint without claiming remote commit too early.

**Exit gate:** Network fault simulation produces no duplicate committed operation; queues remain bounded; shutdown preserves resumable state.

### 0.6.2 — Versioned protocol envelope

- [ ] Add protocol version, request ID, trace ID and structured error envelope.
- [ ] Define pagination cursors, timestamps, revision IDs and compatibility rules.
- [ ] Validate every field length, enum value, path and numeric bound at the protocol boundary.
- [ ] Generate golden serialization fixtures and compatibility tests.

**Exit gate:** Golden fixtures pass across supported versions; malformed and oversized messages are rejected; API errors are stable and documented.

### 0.6.3 — Account and device identity

- [ ] Add account registration/session abstraction without embedding credentials in the desktop database.
- [ ] Add device enrollment, device label, session renewal, logout and revocation.
- [ ] Store local refresh credentials in the operating-system credential store.
- [ ] Bind every server operation to an authenticated account and enrolled device.

**Exit gate:** Tests prove a revoked device cannot access or mutate account data; credentials never appear in logs or plaintext config.

### 0.6.4 — Remote metadata and change log

- [ ] Implement server-side metadata persistence and immutable revision records.
- [ ] Add per-device change cursors, tombstones and conflict-aware compare-and-swap updates.
- [ ] Add schema migrations, transaction boundaries and bounded API pagination.
- [ ] Keep object bytes outside the metadata database.

**Exit gate:** Two clients can exchange metadata changes without losing revisions; migrations are reversible or forward-recoverable; API pagination is stable.

### 0.6.5 — Multi-client integration harness

- [ ] Build deterministic local test services and two independent desktop/client processes.
- [ ] Simulate offline, delayed, duplicated, reordered and rejected requests.
- [ ] Record server/client event traces and deterministic replay seeds.
- [ ] Gate later transfer work on the multi-client harness.

**Exit gate:** The harness reproduces failures from a seed; offline/online state converges; no remote sync capability is advertised before the harness passes.


## 0.7.x release stream

### 0.7.0 — Object storage abstraction

- [ ] Define provider-neutral object, multipart-session and immutable-revision interfaces.
- [ ] Implement a deterministic local fake provider for tests before connecting a hosted provider.
- [ ] Define object naming, content hash, retention, lifecycle and encryption metadata.
- [ ] Separate credentials and provider-specific configuration from desktop settings.

**Exit gate:** Fake provider contract tests pass; provider replacement does not change domain logic; object IDs are not derived from user-controlled paths.

### 0.7.1 — Resumable multipart upload

- [ ] Create upload sessions with bounded part sizes and a durable server-side manifest.
- [ ] Upload parts with checksums and idempotent part IDs.
- [ ] Resume from the server's acknowledged part list after restart or network loss.
- [ ] Abort expired sessions and clean orphan parts.

**Exit gate:** Large-file tests resume after forced disconnect; checksum mismatch cannot commit; abandoned multipart storage is eventually reclaimed.

### 0.7.2 — Resumable download and atomic install

- [ ] Download missing parts to temporary sibling files with bounded in-flight requests.
- [ ] Verify each chunk and the final object digest before installation.
- [ ] Use no-clobber or explicit replacement policy at the destination.
- [ ] Preserve existing user files when verification or installation fails.

**Exit gate:** Interrupted downloads resume correctly; invalid chunks never reach the vault; old destination content survives failed restore.

### 0.7.3 — Content-addressed chunks and deduplication

- [ ] Define chunk manifests with stable algorithm/version identifiers.
- [ ] Reuse verified chunks across revisions without trusting unverified cache metadata.
- [ ] Bound manifest memory and persist large manifests incrementally.
- [ ] Keep hash semantics separate from encryption and authentication.

**Exit gate:** Repeated content avoids re-upload only after digest verification; manifest migrations are tested; memory remains bounded on large files.

### 0.7.4 — Adaptive transfer scheduler

- [ ] Add per-device concurrency, bandwidth caps and foreground/background priorities.
- [ ] Use latency and throughput measurements to tune chunk windows within hard limits.
- [ ] Expose queued, transferring, verifying and stalled states.
- [ ] Respect metered networks, battery saver and pause policy.

**Exit gate:** Scheduler fairness tests pass; bandwidth limits are observed within tolerance; foreground local work is not starved by sync.

### 0.7.5 — Two-device synchronization alpha

- [ ] Connect local journal, account/device identity, metadata API and resumable object transfer.
- [ ] Add opt-in folder selection and an explicit sync status screen.
- [ ] Test same-file edits, rename, delete, offline operation and process restart.
- [ ] Keep destructive conflict choices user-confirmed.

**Exit gate:** Two independent devices reach the same revision set under tested network faults; no silent overwrite; alpha status and limitations are documented.


## 0.8.x release stream

### 0.8.0 — Revision conflicts and tombstones

- [ ] Represent file revisions as immutable parent-linked records.
- [ ] Use tombstones for remote deletion and retain deletion origin/time.
- [ ] Detect divergent updates using base revision, never wall-clock last-write-wins alone.
- [ ] Preserve both conflicting contents before resolution.

**Exit gate:** Concurrent edits remain recoverable; delete/update races are deterministic; tombstones prevent deleted files reappearing.

### 0.8.1 — Conflict resolution experience

- [ ] Build a conflict inbox showing both revisions, device, time and size.
- [ ] Offer keep-local, keep-remote and keep-both with explicit consequences.
- [ ] Create a safety snapshot before every resolution.
- [ ] Record resolution as a new revision with audit metadata.

**Exit gate:** UI tests verify all paths; resolution is reversible through version history; no conflict is silently discarded.

### 0.8.2 — Selective sync and placeholders

- [ ] Add per-folder sync rules and exclude patterns with preview-before-apply.
- [ ] Introduce metadata-only placeholders only after on-demand hydration is reliable.
- [ ] Track pinned offline files and free-space requirements.
- [ ] Prevent deleting local content when an exclusion rule changes.

**Exit gate:** Selection rules are deterministic; offline-pinned files remain available; hydration verifies content before opening.

### 0.8.3 — Offline-first reconciliation

- [ ] Reconcile local journal, remote cursor and device cursor after reconnect.
- [ ] Handle cursor expiration by bounded rebase/full metadata reconciliation.
- [ ] Persist retry state across shutdown and OS sleep.
- [ ] Make duplicate events and out-of-order revisions idempotent.

**Exit gate:** Repeated disconnect/reconnect tests converge without data loss; cursor reset is recoverable; operation queue does not grow indefinitely.

### 0.8.4 — Sharing and scoped permissions

- [ ] Add shared folders with owner, editor and viewer roles.
- [ ] Enforce access checks on every server request and object download.
- [ ] Add expiring/revocable share links with rate limits and explicit permissions.
- [ ] Keep public link sharing off until abuse protection is complete.

**Exit gate:** Cross-account access tests deny unauthorized operations; revoked links fail; permissions are enforced by server, not UI.

### 0.8.5 — Audit, export and account deletion

- [ ] Record security-relevant account, device, sharing and deletion events.
- [ ] Provide portable export of files, metadata and version history.
- [ ] Add account deletion workflow with retention and object cleanup accounting.
- [ ] Document recovery windows and irreversible actions.

**Exit gate:** Export can reconstruct the local library; deletion is auditable and idempotent; retained data is accounted for.


## 0.9.x release stream

### 0.9.0 — Security threat model and boundaries

- [ ] Document assets, trust boundaries, attacker capabilities and data classification.
- [ ] Model lost device, malicious local process, compromised account, malicious shared file and hostile network.
- [ ] Define encryption requirements and key ownership before implementing cryptography.
- [ ] Create security test cases from every accepted threat.

**Exit gate:** Threat model reviewed; every high-risk threat has mitigation or explicit accepted residual risk.

### 0.9.1 — Transport and service security

- [ ] Require TLS for remote sessions and validate certificate behavior.
- [ ] Add scoped tokens, session expiry, refresh rotation and device revocation.
- [ ] Add per-account/IP rate limits, request size limits and abuse controls.
- [ ] Remove sensitive values from logs, errors and crash diagnostics.

**Exit gate:** Security tests cover auth bypass, expired/revoked sessions, rate limits and log redaction.

### 0.9.2 — Local and remote encryption at rest

- [ ] Define vault encryption format, key derivation parameters, nonce policy and metadata exposure.
- [ ] Use reviewed cryptographic libraries and OS key stores; never invent primitives.
- [ ] Add migration and recovery path for existing plaintext vaults with user confirmation.
- [ ] Benchmark encryption overhead on representative files.

**Exit gate:** Format is versioned; tamper detection works; keys are not stored beside ciphertext; migration is reversible until user confirms completion.

### 0.9.3 — Untrusted file and API input hardening

- [ ] Enforce streaming size limits, path rules, MIME/content sniffing and archive expansion limits.
- [ ] Rate-limit preview parsers and isolate decoders where practical.
- [ ] Fuzz protocol decoding, metadata parsing and file format boundaries.
- [ ] Add safe error responses without echoing secrets or full local paths.

**Exit gate:** Fuzz corpus has no unresolved crash; oversized and malformed uploads fail closed; parsers cannot exceed configured budgets.

### 0.9.4 — Privacy and data lifecycle controls

- [ ] Define retention, telemetry opt-in, diagnostics redaction and data residency configuration.
- [ ] Expose export, deletion and device revocation status.
- [ ] Ensure local-only mode sends no network requests unless explicitly configured.
- [ ] Write privacy policy from implemented behavior, not aspiration.

**Exit gate:** Network-observation tests prove local-only silence; export/deletion flows match documented retention.

### 0.9.5 — Security beta and remediation

- [ ] Run dependency audits, secret scans, static analysis and targeted dynamic tests.
- [ ] Complete external review of authentication, upload paths, storage boundaries and key handling.
- [ ] Prioritize and close high/critical findings before beta distribution.
- [ ] Publish a security contact and vulnerability response policy.

**Exit gate:** No unresolved critical/high finding; remaining risks have owner, mitigation and public note.


## 0.10.x release stream

### 0.10.0 — Desktop information architecture

- [ ] Split application state, commands, views, services and platform adapters into independently testable modules.
- [ ] Introduce shared design tokens and accessible component primitives.
- [ ] Add multi-selection, batch actions, context menus and stable focus state.
- [ ] Keep file operations outside rendering/update hot paths.

**Exit gate:** Large entry-point modules are decomposed; UI tests cover primary navigation and actions; no behavior regression.

### 0.10.1 — Global search and filters

- [ ] Add indexed full-text search where content extraction is safe and opted in.
- [ ] Support file type, size, date, location and tag filters.
- [ ] Add query cancellation and stable cursor pagination.
- [ ] Keep search metadata bounded and avoid indexing secret/internal vault paths.

**Exit gate:** Search p95 targets are measured at 100k and 1M entries; query plans use appropriate indexes; cancellation works.

### 0.10.2 — Document and media previews

- [ ] Add PDF page previews and video/audio metadata through bounded adapters.
- [ ] Generate previews in isolated/background workers with time and memory limits.
- [ ] Never execute embedded scripts, macros or active content.
- [ ] Show preview-unavailable reasons without blocking library browsing.

**Exit gate:** Malformed media corpus is tested; resource limits are enforced; preview failure cannot crash the main desktop process.

### 0.10.3 — Metadata, tags and smart collections

- [ ] Add user labels, color tags and saved search collections.
- [ ] Version metadata schema and make migrations transactional.
- [ ] Allow bulk tag operations with undo where feasible.
- [ ] Separate user metadata from filesystem-derived metadata.

**Exit gate:** Migration preserves IDs/favorites/recents; bulk operations are atomic; tag queries are indexed and paginated.

### 0.10.4 — Accessibility and localization

- [ ] Complete keyboard-only journeys and screen-reader labels on supported platforms.
- [ ] Add scalable text, high contrast and reduced-motion behavior.
- [ ] Externalize user-visible strings and plural rules.
- [ ] Test layout at narrow, standard and high-DPI window sizes.

**Exit gate:** Accessibility checklist is signed off; translated strings fit layouts; no primary action requires a pointer.

### 0.10.5 — Interaction performance pass

- [ ] Profile redraws, image decode, list virtualization, search and view switching.
- [ ] Cache expensive derived UI data with explicit invalidation.
- [ ] Add frame-time and interaction-latency instrumentation in development builds.
- [ ] Remove unnecessary allocations and repeated lowercase/path normalization in hot loops.

**Exit gate:** Reference UI workloads meet published frame-time and memory budgets; profiler captures are stored with release evidence.


## 0.11.x release stream

### 0.11.0 — Transfer throughput tuning

- [ ] Build repeatable upload/download benchmarks across local, high-latency and constrained networks.
- [ ] Measure throughput, tail latency, CPU, memory and disk utilization.
- [ ] Choose chunk sizes and in-flight windows by measured workload, not intuition.
- [ ] Retain safe defaults and user-configurable caps.

**Exit gate:** Benchmarks include hardware/network profiles; no improvement is accepted if integrity or fairness regresses.

### 0.11.1 — Bandwidth and concurrency controls

- [ ] Add global and per-device bandwidth limits.
- [ ] Prioritize user-initiated downloads over background sync.
- [ ] Respect metered connections, battery saver, thermal constraints and active hours.
- [ ] Prevent starvation among large and small files.

**Exit gate:** Scheduler fairness and limit tests pass; UI reports effective policy and pause reasons.

### 0.11.2 — Cache and metadata efficiency

- [ ] Introduce bounded LRU caches for thumbnails, manifests and verified chunks.
- [ ] Make cache keys include algorithm, file identity and source revision.
- [ ] Add cache integrity checks and safe eviction under disk pressure.
- [ ] Expose hit rate and disk consumption in diagnostics.

**Exit gate:** Cache stays within byte/item quotas; stale entries never override source truth; hit-rate benchmark is reproducible.

### 0.11.3 — Network fault tolerance

- [ ] Test packet loss, timeouts, clock skew, server restart and partial response failures.
- [ ] Use capped retries and circuit breakers for unavailable endpoints.
- [ ] Resume from verified checkpoints and avoid retry storms.
- [ ] Keep error classification stable across protocol versions.

**Exit gate:** Fault simulation converges without corrupting files or starving requests; circuit breaker recovery is tested.

### 0.11.4 — Database and storage maintenance

- [ ] Measure SQLite WAL growth, checkpoint duration and write contention.
- [ ] Add idle maintenance for catalog vacuum/checkpoint where justified.
- [ ] Track orphan objects, stale uploads and local cache space.
- [ ] Expose maintenance as resumable and cancellable operations.

**Exit gate:** Maintenance never blocks routine navigation beyond defined budget; interrupted maintenance resumes safely.

### 0.11.5 — Large-vault endurance qualification

- [ ] Run long-duration tests with high file counts, many revisions and repeated sync churn.
- [ ] Measure memory, handle count, thread count, database size and recovery time.
- [ ] Inject disk-full, permission changes, OS sleep and abrupt termination.
- [ ] Publish a workload specification and raw benchmark artifacts.

**Exit gate:** Endurance tests run for the agreed duration without unbounded resource growth or integrity errors.


## 0.12.x release stream

### 0.12.0 — End-to-end encryption architecture

- [ ] Write a protocol design for client-held keys, encrypted object payloads and metadata exposure.
- [ ] Define device trust, recovery, revocation and key lifecycle before coding.
- [ ] Obtain independent cryptographic design review.
- [ ] Keep E2EE out of the UI claims until interop and recovery tests pass.

**Exit gate:** Threat model and design review accepted; no proprietary cryptographic construction is introduced.

### 0.12.1 — Device identity and key lifecycle

- [ ] Add per-device key registration, secure key storage and device trust transitions.
- [ ] Define adding, removing and replacing devices.
- [ ] Use signed key changes and explicit user confirmation for trust decisions.
- [ ] Add recovery-key creation and secure offline handling guidance.

**Exit gate:** Device enrollment/revocation tests pass; keys never enter logs or plaintext backups.

### 0.12.2 — Encrypted object and metadata format

- [ ] Implement authenticated encryption for object chunks with versioned headers.
- [ ] Define nonce uniqueness, associated data and authenticated manifest structure.
- [ ] Minimize plaintext metadata exposure and document unavoidable server-visible fields.
- [ ] Test tampering, truncation, reordering and wrong-key behavior.

**Exit gate:** Ciphertext tampering is detected; format test vectors are published; server cannot decrypt protected object content.

### 0.12.3 — Rotation and revocation

- [ ] Rotate account and device keys with versioned key epochs.
- [ ] Re-encrypt or rewrap key material according to the reviewed design.
- [ ] Prevent revoked devices from receiving future key material.
- [ ] Document access to historical revisions after revocation.

**Exit gate:** Rotation and revocation work during offline windows; old credentials cannot fetch new keys.

### 0.12.4 — Recovery and portability

- [ ] Test loss of one device, all devices, recovery key and account credentials.
- [ ] Provide encrypted export and restore without exposing plaintext to service operators.
- [ ] Warn users when recovery material is missing or invalid.
- [ ] Document the consequences of losing all recovery factors.

**Exit gate:** Recovery drills restore sample vaults from a clean device; no hidden master key exists.

### 0.12.5 — E2EE interoperability and security review

- [ ] Add multi-platform known-answer tests and cross-version interoperability fixtures.
- [ ] Fuzz encrypted envelope parsing and key rotation transitions.
- [ ] Review cryptographic dependency updates and protocol downgrade resistance.
- [ ] Close high-risk independent review findings.

**Exit gate:** Independent review findings are closed or explicitly deferred; old/new clients interoperate under supported upgrade paths.


## 0.13.x release stream

### 0.13.0 — Hosted service deployment foundation

- [ ] Define infrastructure modules, environment separation and least-privilege service identities.
- [ ] Separate API, metadata database and object storage deployments.
- [ ] Use managed secrets and encrypted configuration.
- [ ] Keep local desktop usable during remote service outage.

**Exit gate:** Clean-environment deployment is repeatable; no production secret exists in source or build logs.

### 0.13.1 — Metadata database reliability

- [ ] Add migration locking, backup before schema changes and tested forward recovery.
- [ ] Define indexes, retention, partitioning strategy and connection pool budgets.
- [ ] Test concurrent writes, deadlocks and replica/read consistency where applicable.
- [ ] Add migration compatibility across supported client versions.

**Exit gate:** Restore-from-backup and schema upgrade tests pass; concurrent service workload meets measured latency targets.

### 0.13.2 — Object storage lifecycle and quotas

- [ ] Define account quotas, object retention, unfinished upload cleanup and deletion propagation.
- [ ] Add integrity audits and periodic orphan-object reconciliation.
- [ ] Separate billing counters from client-reported usage.
- [ ] Test provider outage and quota exhaustion.

**Exit gate:** No unbounded orphan multipart sessions; reported usage reconciles with provider accounting; deletion is idempotent.

### 0.13.3 — Observability and service SLOs

- [ ] Add structured logs, metrics, trace correlation and redaction.
- [ ] Track request latency, sync lag, transfer failures, queue depth and storage operations.
- [ ] Define service-level objectives from observed workloads.
- [ ] Create alerts and an incident runbook.

**Exit gate:** Dashboards and alerts have tested signals; SLOs use real measurements and exclude unsupported promises.

### 0.13.4 — Backups and disaster recovery

- [ ] Back up metadata, object manifests and critical configuration.
- [ ] Define recovery point and recovery time objectives.
- [ ] Run full restore drills, partial-region failure simulations and corruption recovery.
- [ ] Verify E2EE keys/recovery data are handled according to the threat model.

**Exit gate:** Restore drills meet approved objectives; backup completeness is independently verified.

### 0.13.5 — Hosted scale and failure qualification

- [ ] Load test authentication, metadata, object session creation and change feeds.
- [ ] Exercise database failover, object provider degradation and queue backlogs.
- [ ] Test regional/network partitions and rate-limit behavior.
- [ ] Document capacity limits and scaling triggers.

**Exit gate:** Capacity model is evidence-backed; no silent data loss or unbounded retry under failure.


## 0.14.x release stream

### 0.14.0 — Cross-platform installer packaging

- [ ] Produce native Windows, macOS and Linux packages with consistent application identity.
- [ ] Include required resources, migrations, licenses and uninstall behavior.
- [ ] Test clean install, upgrade and uninstall on supported OS versions.
- [ ] Keep developer builds distinguishable from public release builds.

**Exit gate:** Installers pass smoke tests on clean VMs and preserve user data during upgrades.

### 0.14.1 — Code signing and release provenance

- [ ] Sign platform installers and binaries with managed signing identities.
- [ ] Notarize macOS artifacts and verify signatures before publication.
- [ ] Generate checksums, SBOM and build provenance.
- [ ] Protect signing secrets with restricted release permissions.

**Exit gate:** Published artifacts verify on target OS; provenance matches source tag and CI run.

### 0.14.2 — Secure updater and rollback

- [ ] Add signed update manifests, staged download, hash validation and atomic install.
- [ ] Support rollback when startup health checks fail.
- [ ] Prevent downgrade to known-vulnerable versions unless explicitly approved.
- [ ] Keep update downloads resumable and bandwidth-bounded.

**Exit gate:** Tampered update is rejected; interrupted update leaves previous version usable; rollback is tested.

### 0.14.3 — Account and device administration

- [ ] Add device inventory, revoke sessions, review active shares and inspect security events.
- [ ] Provide storage usage breakdown and data export status.
- [ ] Add safe account recovery and deletion states.
- [ ] Restrict administrative functions by server-side roles.

**Exit gate:** Admin actions are auditable; revoked device cannot reconnect; account deletion is verifiable.

### 0.14.4 — Support diagnostics and incident workflow

- [ ] Generate opt-in diagnostic bundles with path/user-data redaction.
- [ ] Provide support bundle preview before export.
- [ ] Add incident severity, escalation and communication templates.
- [ ] Never collect file contents or keys in diagnostics.

**Exit gate:** Automated tests prove sensitive paths, tokens and filenames are redacted per policy.

### 0.14.5 — Compatibility and release automation

- [ ] Publish a public compatibility matrix for desktop, service, protocol and schema versions.
- [ ] Automate staged rollout, release notes, checksum publication and rollback decision.
- [ ] Add release approval and artifact retention controls.
- [ ] Test upgrades from every supported prior schema/client line.

**Exit gate:** Release is reproducible, reversible and supported by compatibility evidence.


## 0.15.x release stream

### 0.15.0 — Release-candidate qualification

- [ ] Freeze feature scope and establish a release-candidate acceptance matrix.
- [ ] Run all platform, storage, sync, encryption, upgrade and recovery suites.
- [ ] Publish performance, memory and reliability baselines for named hardware.
- [ ] Only allow fixes that improve safety, stability or correctness.

**Exit gate:** All mandatory acceptance rows pass; known issues have severity and documented workarounds.

### 0.15.1 — Endurance and chaos qualification

- [ ] Run long-lived multi-device synchronization and large-vault workloads.
- [ ] Inject disk faults, process termination, network partitions and service restart.
- [ ] Verify backups, restore, trash and historical revisions under pressure.
- [ ] Analyze resource trends and eliminate unbounded growth.

**Exit gate:** No unrecovered integrity incident; memory, handles, queues and temporary data remain bounded.

### 0.15.2 — Independent security closeout

- [ ] Complete independent application, service, protocol and cryptographic reviews.
- [ ] Resolve critical/high findings and document residual medium/low risks.
- [ ] Verify dependency provenance, SBOM, signing and secret rotation.
- [ ] Publish a coordinated vulnerability disclosure process.

**Exit gate:** No unresolved critical/high findings; residual risks are visible and accepted by owners.

### 0.15.3 — User experience and data portability closeout

- [ ] Complete accessibility, localization, keyboard and assistive-technology reviews.
- [ ] Test export/import on clean platforms and document all preserved metadata.
- [ ] Verify user deletion, retention, restore and privacy controls.
- [ ] Review support diagnostics and error recovery wording.

**Exit gate:** Core user journeys are accessible; export is independently restorable; privacy behavior matches policy.

### 0.15.4 — Operations and compatibility closeout

- [ ] Complete SLO review, backup drills, incident simulations and capacity planning.
- [ ] Freeze protocol/schema compatibility policy and deprecation windows.
- [ ] Verify update/rollback and support procedures from a clean release environment.
- [ ] Publish a complete operator and user handbook.

**Exit gate:** Operations team can restore service and data from documented procedures; compatibility tests cover supported clients.

### 0.15.5 — Final roadmap target: stable Cloud platform

- [ ] Complete every mandatory local integrity, performance, sync, security, packaging and operations gate.
- [ ] Publish verified desktop installers, checksums, SBOM, release notes and supported-platform matrix.
- [ ] Publish benchmark evidence, limitations, privacy/security policies and recovery procedures.
- [ ] Mark only demonstrated functionality as supported; retain deferred features explicitly.

**Exit gate:** The 0.15.5 release gate is satisfied only with all required checks green, successful recovery drills, no unresolved critical/high security findings, reproducible artifacts and documented operational ownership.


## Version sequence and release discipline

The required order is:
1. `0.4.4`
2. `0.4.5`
3. `0.4.6`
4. `0.4.7`
5. `0.4.8`
6. `0.4.9`
7. `0.5.0`
8. `0.5.1`
9. `0.5.2`
10. `0.5.3`
11. `0.5.4`
12. `0.5.5`
13. `0.6.0`
14. `0.6.1`
15. `0.6.2`
16. `0.6.3`
17. `0.6.4`
18. `0.6.5`
19. `0.7.0`
20. `0.7.1`
21. `0.7.2`
22. `0.7.3`
23. `0.7.4`
24. `0.7.5`
25. `0.8.0`
26. `0.8.1`
27. `0.8.2`
28. `0.8.3`
29. `0.8.4`
30. `0.8.5`
31. `0.9.0`
32. `0.9.1`
33. `0.9.2`
34. `0.9.3`
35. `0.9.4`
36. `0.9.5`
37. `0.10.0`
38. `0.10.1`
39. `0.10.2`
40. `0.10.3`
41. `0.10.4`
42. `0.10.5`
43. `0.11.0`
44. `0.11.1`
45. `0.11.2`
46. `0.11.3`
47. `0.11.4`
48. `0.11.5`
49. `0.12.0`
50. `0.12.1`
51. `0.12.2`
52. `0.12.3`
53. `0.12.4`
54. `0.12.5`
55. `0.13.0`
56. `0.13.1`
57. `0.13.2`
58. `0.13.3`
59. `0.13.4`
60. `0.13.5`
61. `0.14.0`
62. `0.14.1`
63. `0.14.2`
64. `0.14.3`
65. `0.14.4`
66. `0.14.5`
67. `0.15.0`
68. `0.15.1`
69. `0.15.2`
70. `0.15.3`
71. `0.15.4`
72. `0.15.5`

A release is complete only when its exit gate is demonstrated by code and CI. If a gate fails, the same version remains in progress; do not skip ahead or mark it complete by editing documentation alone. The roadmap ends at **0.15.5**.
