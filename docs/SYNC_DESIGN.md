# Cloud synchronization design

This document defines the multi-device behavior and safety invariants for Cloud. The current 0.1.4 implementation provides the local watcher, transactional change journal, bounded dispatch queue, FastCDC 2020 chunk-boundary discovery, per-chunk BLAKE3 digests and authenticated-encryption primitives. It does not provide the remote service or transfer worker.

## Product behavior

Cloud should behave like a local-first drive:

1. Files already materialized on a device remain readable while offline.
2. File metadata can be enumerated without downloading every file body.
3. Local mutations are journaled durably before a scheduler hands them to a worker.
4. Remote changes are discovered incrementally using a server-issued cursor.
5. Large files move as encrypted, bounded, resumable chunks.
6. A file is marked synced only after a remote commit and local integrity verification.
7. Conflicting edits are preserved; no silent last-write-wins.
8. Shared access is enforced by the service on every operation, not by an unguessable URL alone.
9. Deletion is represented as a tombstone with a retention window, allowing other devices to converge safely.

## Implemented local event path

```mermaid
flowchart TD
    FS["Vault filesystem"] --> WATCH["notify recursive watcher"]
    WATCH --> BATCH["250 ms debounce / coalesce"]
    BATCH --> OVERFLOW{"Overflow or ambiguous rename?"}
    OVERFLOW -->|Yes| RESCAN["Append rescan intent + transactional scan"]
    OVERFLOW -->|No| APPLY["Apply event to catalog"]
    APPLY --> J["Commit metadata + journal row"]
    RESCAN --> J
    J --> SCHED["Read due entries"]
    SCHED --> CLAIM["Claim in SQLite"]
    CLAIM --> QUEUE["Bounded Tokio queue"]
    QUEUE -. "future remote worker" .-> TRANSFER["Resumable encrypted transfer"]
```

- Native events are hints only. Missed/ambiguous signals request reconciliation.
- The watcher channel is bounded at the application boundary; overflow raises a rescan flag.
- Events are coalesced to avoid a storm of duplicate writes.
- Internal `.cloud`, `.partial` and temporary files are excluded.
- Paths are converted to relative paths and validated before journal insertion.
- SQLite is updated away from the UI event loop.
- Journal changes and catalog upsert/remove/rename updates commit in one transaction.

The local journal states are `pending`, `in_flight`, `retry`, `committed`, `conflict` and `failed`. After an application crash, any stranded `in_flight` row is returned to `pending`. Retry delays use capped exponential backoff with deterministic per-operation jitter.

## Local metadata catalog

The catalog stores stable item IDs, parent paths, display names, relative paths, size, modification time, content digest when known, materialization state, sync state and committed remote revision. It never stores file content.

Invariants:
- Stable item IDs are independent of names and paths.
- A rename changes path metadata and the journal, not the content digest.
- Rebuilding the catalog is non-destructive to local files.
- Migrations are explicit, transactional and versioned.
- UI queries are bounded and never recursively scan the vault during render.

## Remote metadata model

The service should keep immutable file revisions and a monotonic change log:
- `account_id`: tenant boundary;
- `item_id`: stable logical file/folder identity;
- `revision_id`: immutable version identity;
- `parent_revision_id`: base revision used for optimistic concurrency;
- `object_id`: opaque encrypted object identifier;
- `cursor`: opaque per-account change-feed position;
- `device_id`: enrolled client identity.

Do not derive object-store keys from file names or user-provided paths. The server validates every identifier, revision precondition, quota and permission.

## Upload and download

### Upload
1. Resolve the base remote revision and ensure it still matches the last observed revision.
2. Read the local source through a bounded buffer.
3. Generate a per-revision DEK, split content into deterministic content-defined chunks using the versioned FastCDC parameters and encrypt each chunk independently with XChaCha20-Poly1305.
4. Bind account, item, revision and chunk index as AEAD associated data.
5. Compute a BLAKE3 digest over each ciphertext chunk for transport integrity; keep plaintext content digest client-side if the privacy design requires it.
6. Ask the service for a resumable upload session and missing chunk ranges.
7. Send only missing chunks through a bounded in-flight window.
8. Verify every chunk and commit an immutable revision manifest.
9. Mark the journal row committed only after the service returns the durable revision and cursor.

### Download
1. Fetch an authorized immutable manifest and key envelope.
2. Download missing chunks to temporary files.
3. Verify ciphertext digests before decrypting.
4. Authenticate/decrypt each chunk using its nonce and associated data.
5. Verify final size and object digest.
6. Flush and atomically install the local file only after full verification.

Retries reuse the same operation ID and upload session. A partial file is never exposed as complete.

## Conflict handling

A conflict occurs when a client submits a mutation based on a revision that is no longer current.

- Preserve both byte sequences and their revision ancestry.
- Do not silently replace the local or remote object.
- Keep the current shared revision canonical until the user resolves the conflict.
- Save the losing edit as a separate conflict copy with provenance.
- Offer compare, keep both or replace only after showing the affected revision IDs.
- A stale delete or rename must fail its revision precondition rather than destroy newer data.

## Version history and deletion

Every committed content change creates an immutable revision. History needs:
- author/device identity and timestamp;
- parent revision and content/object manifest;
- version retention policy and quota accounting;
- restore as a new revision (never rewriting history);
- conflict copies retained until a user makes a clear decision.

Deletion produces a tombstone in the change feed. A retention policy governs recently deleted items and historical versions. Permanent erasure is a separate authorized operation with audit history.

## Sharing

A share is a server-side ACL object with:
- opaque share ID;
- viewer/editor permission;
- optional expiry and password-protected access flow;
- optional download limit;
- revocation timestamp;
- audit events and item/revision scope.

Share links must not expose raw storage keys, encryption keys or long-lived bearer tokens. The service enforces permissions for every metadata and transfer request. An E2EE design must also define how recipients receive only the appropriate item key.

## Account and device authentication

Use OIDC Authorization Code with PKCE (S256) for identity. Validate provider metadata and ID tokens, including signature, issuer, audience, expiry and nonce. Use short-lived access tokens and refresh-token rotation. Store tokens only in OS credential stores.

Each device receives an opaque device ID and a revocable device credential. A lost/revoked device must lose API access and any future key envelope access. Device enrollment, key distribution and recovery need an explicit security design.

## End-to-end encryption

The current library provides FastCDC 2020 streaming chunk boundaries, per-chunk BLAKE3 digests, XChaCha20-Poly1305 chunk AEAD and DEK wrapping primitives. Before an E2EE claim:
- define account root key and device key hierarchy;
- define authenticated device-to-device key envelope exchange;
- define recovery/recovery-key rotation and lost-device revocation;
- encrypt sensitive names and file metadata, not only file bodies;
- specify what metadata remains visible to the service;
- test replay, reordering, truncation, corruption and cross-item ciphertext substitution;
- commission an independent cryptographic review.

Do not write custom cryptography. BLAKE3 is an integrity/hash primitive, not encryption or identity proof.

## Platform integration

The same engine can support provider adapters:
- Apple File Provider for macOS and future iOS/iPadOS;
- Windows Cloud Files API for Files On-Demand placeholders/hydration;
- Linux GVfs/FUSE integration where desktop behavior and permissions are understood.

Platform placeholders must never be marked available offline until the client actually has a verified local copy.

## Rollout sequence

1. Local watcher, reconciliation, durable journal and recovery tests (current foundation).
2. Local scheduler, cancellation and crash-recovery integration.
3. OIDC provider configuration and token verification.
4. Device enrollment/revocation and remote metadata service.
5. Encrypted immutable object storage and resumable transfer worker.
6. Two-device tests across online/offline and simultaneous edits.
7. Conflict UI, version history, tombstones and sharing ACLs.
8. OS File Provider/Cloud Files adapters and mobile clients.
9. Threat model, independent security review, load testing and production operations.

A failed or unreachable remote service must never prevent users from opening files already materialized locally.
