# Security model

## Status

Cloud 0.1.1 is an engineering preview. The HTTP service exposes health and status only. There is no production account system, authentication, authorization, sharing model, remote upload endpoint or managed key lifecycle.

Do not bind the preview service to a public interface or place it directly on the public internet.

## Current safeguards

- Local vault paths must be relative and cannot contain parent traversal components.
- Existing parent directories are canonicalized and checked against the configured vault root.
- Writes use a unique sibling temporary file and rename after a successful flush.
- Transfer queues are bounded to limit memory growth.
- Content checksums are used for integrity detection, not confidentiality.

## Planned safeguards before remote sync

- TLS for every network boundary.
- Strong authentication and per-object authorization.
- Short-lived, scoped upload/download capabilities.
- Server-side validation of object size, chunk index and digest.
- Encryption at rest and a documented client-side encryption design.
- Key rotation, recovery and device revocation.
- Replay protection, rate limits and abuse controls.
- Audit events for sharing and permission changes.
- Safe conflict resolution and immutable version identifiers.
- Dependency scanning, fuzzing and security review.

## Data handling

The product must never log file contents, access tokens, private keys or raw encryption material. Diagnostics should use stable opaque identifiers and redact user-controlled paths where possible.

## Reporting

Please use GitHub Security Advisories for private vulnerability reporting. Do not post exploit details in a public issue before a fix is available.
