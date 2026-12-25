# Security model

## Status

Cloud 0.2.0 is a local-drive engineering milestone, not a hosted multi-user service. The desktop app stores files inside a per-user local vault. The HTTP service still exposes health and status only.

Do not bind the preview service to a public interface or expose it directly to the internet. No account authentication, remote object upload, sharing permissions or production authorization layer exists.

## Current safeguards

- Vault-relative paths reject absolute paths and parent traversal.
- The vault root is canonicalized at startup.
- Directory enumeration skips symbolic links rather than following them.
- Parent directories are canonicalized and checked against the vault root before writes and file operations.
- Imports reject an existing destination to avoid accidental overwrite.
- File imports use a unique temporary sibling, bounded streaming copy, flush and rename.
- Deletion of directories is non-recursive; non-empty folders are preserved.
- The sync command queue is bounded.

## Important limitations

The current desktop vault is intended for the application's per-user data directory, not as a hardened sandbox against a hostile process running with the same operating-system account. Filesystem path checks can be subject to time-of-check/time-of-use races if another process actively replaces directories during an operation. This must be addressed before Cloud accepts untrusted concurrent writers or shared vault roots.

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

Never log file contents, access tokens, private keys or raw encryption material. Diagnostics should use stable opaque identifiers and redact user-controlled paths wherever possible.

## Reporting

Please use GitHub Security Advisories for private vulnerability reporting. Do not post exploit details in a public issue before a fix is available.
