# Cloud sync architecture

This document defines the intended multi-device model. It is a design contract for future work, not a claim that remote synchronization is already implemented.

## Product behavior

Cloud should behave like a local-first drive:

1. Files already materialized on the device remain readable while offline.
2. File metadata is available without downloading every file body.
3. Local changes are journaled durably before being scheduled for upload.
4. Remote changes are discovered incrementally using a server cursor.
5. Large files transfer as bounded streams and resumable chunks.
6. A file is marked synced only after the server confirms the committed manifest and the client verifies integrity.
7. Conflicting edits are preserved; the default behavior is never silent last-write-wins.

## Core layers

```mermaid
flowchart TB
    FS["Local filesystem / vault"] --> WATCH["Native watcher hints"]
    WATCH --> RECON["Reconciler"]
    RECON --> CATALOG["Local metadata catalog"]
    RECON --> JOURNAL["Durable change journal"]
    CATALOG --> UI["Desktop UI"]
    JOURNAL --> SCHED["Bounded transfer scheduler"]
    SCHED --> TRANSFER["Resumable transfer engine"]
    TRANSFER --> API["Versioned sync API"]
    API --> META["Server metadata + revision log"]
    API --> BLOB["Immutable object storage"]
    META --> CURSOR["Per-device change cursor"]
```

### Local metadata catalog

The catalog stores file identity, parent identity, display name, relative path, size, modification time, content digest, materialization state, sync state and last committed remote revision. It should not store file contents.

Recommended invariants:

- A stable opaque item ID is independent of the current file name or path.
- A rename changes metadata and the journal, not the object's content hash.
- The catalog is reconstructible from the vault plus the remote manifest.
- Metadata migrations are explicit, transactional and versioned.
- The UI reads paginated snapshots; it does not recursively scan the entire vault on every render.

### Watchers and reconciliation

Native filesystem events are hints that something may have changed. They may be coalesced, dropped during sleep, or overflow their platform queue. The watcher therefore does not define truth.

The reconciler should:

- Debounce noisy bursts and coalesce repeated events for the same item.
- Re-stat changed paths and reject paths outside the vault.
- Ignore temporary partial files and Cloud's own internal metadata directory.
- Detect rename/move where the platform provides enough identity information; otherwise treat it as a delete/create pair and reconcile by file identity or digest.
- Run a bounded periodic scan to recover missed events.
- Avoid hashing unchanged files; use metadata as a cheap first filter and re-hash when content may have changed.

## Change journal and state machine

Each mutation is appended to a durable local journal before the UI reports it as queued. Suggested states:

```text
discovered -> queued -> preparing -> transferring -> verifying -> committed
                                         /
                    -> retry_wait --------
                   -> conflict
                   -> cancelled
                   -> failed_permanent
```

- Every operation has a stable idempotency key.
- A retry reuses the same logical operation ID.
- Upload cancellation removes the local in-flight task, not the local file.
- Backoff is bounded and jittered; permanent authorization or validation errors do not retry forever.
- A bounded worker count and bounded in-flight bytes provide backpressure.
- The journal is compacted only after the committed server revision is safely recorded.

## Content and transfer model

Use immutable content-addressed objects, with a file manifest that maps an item revision to ordered chunk digests. BLAKE3 is used for integrity and deduplication identifiers; it is not encryption. Local 0.4.1 duplicate detection currently does an on-demand same-size prefilter followed by streamed BLAKE3 hashing. A future shared hash index should be persistent, incremental and invalidated from file identity/size/mtime changes rather than re-reading the entire vault after every view change.

For each upload:

1. Create or resume an upload session using the item ID, proposed revision and manifest metadata.
2. Stream chunks with a fixed buffer and bounded concurrency.
3. Let the server verify each chunk's length and digest.
4. Commit the manifest only after every required chunk is present.
5. Receive the committed revision and change cursor.
6. Mark the local journal operation committed in one local transaction.

Downloads use the same integrity checks and write to temporary files. A destination becomes visible only after the complete object has been verified and atomically installed.

Do not make chunk size or worker count a marketing constant. Tune them using the benchmark protocol in [PERFORMANCE.md](PERFORMANCE.md).

## Incremental change feed

Every successful server mutation advances a monotonically increasing change cursor within the relevant account or namespace. Each device stores its last acknowledged cursor.

A client asks for changes after that cursor and applies pages transactionally. If the cursor expires or the server cannot supply a consistent continuation, the client performs a manifest reconciliation instead of guessing.

Metadata and object content are separate. A metadata page must not implicitly download file bodies.

## Conflict handling

A conflict occurs when the base revision used by a client is no longer the current server revision.

- Preserve both byte sequences.
- Do not silently overwrite the remote or local version.
- Keep the server revision as the canonical shared item until the user chooses a resolution.
- Store the local edit as a conflict copy with clear provenance.
- Offer compare, keep both, or replace actions only after displaying which revision each action affects.

Concurrent renames, moves and deletes need explicit server-side precondition checks. A stale delete must not erase a newer revision.

## Deletion and history

Deletion is represented remotely as a tombstone, not immediate physical erasure. Tombstones participate in the change feed so another device cannot resurrect a deleted item by replaying an old upload.

Local 0.4.1 supports manual snapshots in the device vault with a capped per-file retention count. That local copy is not a backup. A remote retention policy must govern recently deleted items and immutable revisions. Permanent erasure is a separate, explicit operation with appropriate authorization and audit history.

## Security boundaries

Before exposing remote sync:

- Authenticate users and enroll devices with revocable credentials.
- Authorize every item, revision and object operation server-side.
- Use TLS and short-lived scoped transfer capabilities.
- Validate object size, chunk index, digest, namespace and quota.
- Encrypt data at rest and complete a reviewed end-to-end encryption/key-recovery design before claiming the service operator cannot read customer files.
- Protect change cursors and mutation requests against replay.
- Never treat a content hash as proof of sender identity or authorization.

Do not implement custom cryptography. Use established, reviewed cryptographic libraries and obtain security review for the key lifecycle.

## Subscription and account boundary\n\nSubscription is a server-side entitlement layered on top of a working sync service, not a desktop-only flag. The payment provider sends signed webhooks to the service; the service verifies those events, updates a durable entitlement record, and returns scoped storage limits to authenticated clients. Clients must handle pending, active, grace-period, past-due, cancelled and refunded states. Quotas are checked by the API on every upload/retention operation. Payment credentials and card data are never stored in the desktop app. Free/local mode remains usable if billing services are offline.\n\n## Rollout sequence

1. Durable local metadata catalog and schema migrations.
2. Local change journal with crash-recovery tests.
3. Reconciliation and platform watcher adapters.
4. Authentication, device enrollment and server metadata API.
5. Immutable object adapter and resumable transfer protocol.
6. Two-device integration tests with offline/online transitions.
7. Conflict, tombstone, version-history and restore tests.
8. Security review, load tests, observability and production operations.

The UI must continue to work as a local drive when any later remote service is unreachable.
