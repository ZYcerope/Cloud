# Security model

## Status

Cloud 0.4.0 is a local-drive engineering milestone, not a hosted multi-user service. The desktop stores file contents in a per-user local vault and file metadata in a per-user SQLite database. The standalone HTTP service exposes health/status diagnostics only.

Do not bind the preview service to a public interface or expose it directly to the internet. No account authentication, remote object upload, sharing permissions or production authorization layer exists.

## Current safeguards

- Vault-relative paths reject absolute paths and parent traversal.
- The vault root is canonicalized before local file operations.
- Directory enumeration and catalog scans skip symbolic links rather than following them.
- Parent directories are canonicalized and checked against the vault root before writes and file operations.
- Imports reject existing destinations to avoid accidental overwrite.
- File imports use temporary siblings, bounded streaming copy, flush and final rename.
- The standard Delete action moves items into a hidden local trash directory and records the original relative path for restoration.\n- Restore rejects an existing destination instead of overwriting it.\n- Permanent deletion from the trash is non-recursive; non-empty folders are preserved.\n- The local trash is on the same device and must not be treated as a backup.
- Catalog reconciliation commits complete generations transactionally. A failed scan does not delete the last known-good metadata snapshot.
- Database statements are parameterized; the application does not concatenate user search strings into SQL syntax.
- The sync command queue is bounded.

## Important limitations

The local vault and metadata catalog are intended for the application's per-user data directory, not as a hardened sandbox against a hostile process running with the same operating-system account. Filesystem path checks can be subject to time-of-check/time-of-use races if another process actively replaces directories during an operation. This must be addressed before Cloud accepts untrusted concurrent writers or shared vault roots.

The SQLite catalog is not encrypted by the application. Filesystem permissions provided by the operating system protect the per-user directory. Do not store data in a shared or untrusted account profile.

Checksums detect content changes and transfer corruption; they do not encrypt data or authenticate a sender.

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

## Data handling

Never log file contents, access tokens, private keys or raw encryption material. Diagnostics should use opaque identifiers and redact user-controlled paths wherever possible.

## Reporting

Please use GitHub Security Advisories for private vulnerability reporting. Do not post exploit details in a public issue before a fix is available.
