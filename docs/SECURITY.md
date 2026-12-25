# Security model

## Status

Cloud 0.1.4 is a local-drive and sync-security foundation, not a hosted multi-user service. File contents remain in a per-user vault and local metadata/journal state is stored in SQLite. The standalone HTTP service exposes health/status diagnostics only.

Do not bind the preview service to a public interface or expose it directly to the internet. No production account provider, remote object upload, sharing ACL or authorization API exists.

## Current safeguards and primitives

- Vault-relative paths reject absolute paths, traversal and control characters.
- Directory enumeration and catalog scans skip symbolic links.
- Filesystem watcher overflow and ambiguous renames request reconciliation rather than silently dropping changes.
- Watcher upsert/remove/rename metadata and journal records are committed transactionally.
- The journal uses stable operation IDs and can recover entries stranded in-flight after a crash.
- Queue capacity, retry attempts, event batches, image input bytes/pixels and thumbnail cache size are bounded.\n- Preview generation verifies the supplied BLAKE3 source digest before decoding and refuses non-regular cache entries. The image decoder's allocation limit is best-effort for some codecs, so it is not treated as the only memory boundary.
- SQL uses parameterized statements.
- XChaCha20-Poly1305 primitives authenticate file chunks against account, item, revision and chunk index.
- Per-file keys can be wrapped by a separate account/device wrapping key and are zeroized when dropped.
- PKCE state and nonce helpers are available; credential storage uses an OS credential-store adapter.
- Access tokens and refresh tokens are not stored in SQLite by the credential-store adapter.

## Important limitations

The OIDC module is not yet a full authentication client. Provider discovery, browser launch, token exchange, ID-token signature/issuer/audience/expiry/nonce validation, refresh rotation and server-side authorization are not integrated.

The encryption crate provides reusable AEAD and key-wrapping primitives. It is **not yet a complete end-to-end encryption product**:
- no account root-key or device-key hierarchy;
- no device-to-device key envelope exchange;
- no key recovery, rotation or lost-device recovery flow;
- no encrypted name/metadata format;
- no independently reviewed key lifecycle;
- no complete encrypted upload/download worker.

Do not advertise zero-knowledge storage or claim the service operator cannot read user files until the full key-management design has been implemented and independently reviewed.

The local vault and SQLite catalog are intended for a per-user application-data directory, not as a hardened sandbox against a hostile process running with the same OS account. Filesystem path checks can be subject to time-of-check/time-of-use races if another process replaces parent directories during an operation. SQLite metadata and thumbnails are not encrypted by the application.

Checksums detect changes and transfer corruption; they do not encrypt data or authenticate a sender.

## Required before remote sync

- OIDC token validation and device enrollment with revocable credentials.
- TLS on every network boundary and strict per-object authorization.
- Short-lived, narrowly scoped upload/download capabilities.
- Server-side size, path, chunk-index, digest, namespace and quota validation.
- Authenticated encryption at rest and reviewed client-side key recovery.
- Key rotation, device revocation and safe recovery flows.
- Replay protection, rate limits, quotas and abuse controls.
- Immutable revision IDs and conflict-safe mutations.
- Audit events for device, sharing and permission changes.
- Dependency scanning, fuzzing, penetration testing and independent review.

## Data handling

Never log file contents, access/refresh tokens, private keys or raw encryption material. Diagnostics should use opaque identifiers and redact user-controlled paths wherever possible.

## Reporting

Please use GitHub Security Advisories for private vulnerability reporting. Do not post exploit details in a public issue before a fix is available.
