# Security model

## Status

Cloud 0.4.4 is a local-drive engineering milestone, not a hosted multi-user service. The desktop stores file contents, trash and version snapshots in a per-user local vault and file metadata in a per-user SQLite database. The standalone HTTP service exposes health/status diagnostics only.

Do not bind the diagnostics service to a public interface or expose it directly to the internet. No account authentication, remote object upload, sharing permissions or production authorization layer exists.

## Current safeguards

- Vault-relative paths reject absolute paths and parent traversal.
- The vault root is canonicalized before local file operations.
- Directory enumeration and catalog scans skip symbolic links rather than following them.
- Parent directories are canonicalized and checked against the vault root before writes and file operations.
- Imports reject existing destinations using no-clobber installation, including the race where a destination appears during the write.
- Streamed imports use same-directory tempfile staging, bounded copy and file sync before installation.
- The no-clobber API never replaces an existing destination, but tempfile does not guarantee an atomic operation on every platform; interruption can leave an orphan temporary hard link for later cleanup.
- The small-value write_atomic API is an intentional replacement operation and remains separate from import APIs.
- Snapshot payloads and metadata sidecars are staged before installation; ordinary write failures clean up the associated temporary files.
- The standard Delete action moves items into a hidden local trash directory and records the original relative path for restoration.
- Restore rejects an existing destination instead of overwriting it.
- Permanent deletion from the trash is non-recursive; non-empty folders are preserved.
- The local trash and local version snapshots are on the same device and are not backups.
- Text preview reads a bounded prefix only; HTML and scripts are shown as text and are never executed.
- Duplicate detection uses file size as a prefilter, validates file metadata before and after reads, and streams candidate content through BLAKE3 using a fixed 1 MiB buffer.
- Cached content digests stay in the local SQLite database and are reused only when relative path, byte size and nanosecond modification time match. The digest cache is metadata, not encryption or authentication.
- Catalog reconciliation commits complete generations transactionally. A failed scan does not delete the last known-good metadata snapshot.
- Database statements are parameterized; user search strings are not concatenated into SQL syntax.
- The sync command queue is bounded.

## Important limitations

The local vault and metadata catalog are intended for the application's per-user data directory, not as a hardened sandbox against a hostile process running with the same operating-system account. Filesystem path checks can be subject to time-of-check/time-of-use races if another process actively replaces directories during an operation. This must be addressed before Cloud accepts untrusted concurrent writers or shared vault roots.

The SQLite catalog is not encrypted by the application. Filesystem permissions provided by the operating system protect the per-user directory. Do not store data in a shared or untrusted account profile.

Checksums detect content changes and transfer corruption; they do not encrypt data or authenticate a sender. Local snapshots do not protect against disk failure, device theft or destructive malware running as the same user.

## Required before remote sync

- TLS on every network boundary.
- Strong account authentication and per-object authorization.
- Short-lived, narrowly scoped upload/download capabilities.
- Server-side size, path, chunk-index and digest validation.
- Authenticated encryption at rest and a reviewed client-side encryption design.
- Key rotation, device revocation and safe recovery flows.
- Replay protection, rate limits, quotas and abuse controls.
- Immutable version identifiers and conflict-safe mutations.
- Audit events for device, sharing and permission changes.
- Dependency scanning, fuzzing, penetration testing and independent review.

Subscriptions must be verified on the server with signed payment-provider webhooks. A client must never self-assert a paid entitlement or gain storage rights from a local preference.

## Data handling

Never log file contents, access tokens, private keys or raw encryption material. Diagnostics should use opaque identifiers and redact user-controlled paths wherever possible.

## Reporting

Please use GitHub Security Advisories for private vulnerability reporting. Do not post exploit details in a public issue before a fix is available.
