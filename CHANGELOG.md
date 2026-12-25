# Changelog

## [0.1.4] - Unreleased

### Added
- Added an original color icon family for the app mark, folders, documents, PDF, image, video, audio, archives, source code, spreadsheets and presentations.
- Added icon mapping tests for common file extensions and safe unknown-file fallback.
- Added a bounded streaming FastCDC 2020 chunking API with per chunk BLAKE3 descriptors.
- Added deterministic chunk boundary, contiguous offset, digest and invalid configuration tests.
- Added an explicit target architecture for accounts, devices, storage spaces, immutable revisions, encrypted object storage and sharing.
- Added a reproducible desktop demo capture workflow that records the actual application at 60 frames per second.
- Added measurable performance budgets and a documented reference workload.

### Improved
- Added a bounded Tokio background runtime for blocking catalog and file operations launched from the Iced UI executor; watcher retry delay now uses a runtime-independent future timer.
- Routed vault file operations through the bounded Tokio runtime to prevent missing-reactor crashes in the desktop application.
- Updated the white sidebar with a colorful cloud mark and subtle category colors for navigation.
- Aligned workspace package versions to 0.1.4.
- Corrected the desktop version label to use the package version.
- Verified thumbnail cache keys against source bytes before reusing a cached preview.
- Kept filesystem monitoring event driven and retained full reconciliation as the correctness fallback.
- Documented the distinction between working local features, library primitives and planned hosted features.

### Not yet included
- Production account registration, provider discovery, token exchange, identity token verification or device enrolment.
- Remote metadata endpoints, PostgreSQL persistence, S3 object storage or a remote transfer worker.
- Complete end to end key distribution, recovery and rotation.
- Cross device synchronization, conflict resolution UI, file shares, remote version history and restore.
- macOS File Provider, Windows Cloud Files, Linux virtual filesystem and mobile clients.
- Signed installers, production service operations and automatic updates.

## [0.1.3] - 2026-12-25

### Added
- Added a recursive cross platform filesystem watcher with a bounded event channel.
- Added event debounce/coalescing and explicit reconciliation requests on queue overflow or ambiguous rename events.
- Added SQLite durable change journal rows with stable operation IDs, retry state and in flight crash recovery.
- Added atomic catalog plus journal operations for watcher upsert, removal and rename.
- Added a bounded journal dispatch scheduler with exponential retry backoff and per operation jitter.
- Added XChaCha20 Poly1305 authenticated file/chunk encryption primitives and key wrapping.
- Added OIDC PKCE state helpers and an operating system credential store adapter.
- Added bounded local WebP thumbnail generation and cache storage.
- Added protocol models for accounts, devices, immutable manifests, revisions, cursors and share links.
- Added Lucide SVG icons and upstream license notices.

### Limitations
- The remote account service, token exchange, remote transfer worker, object storage, complete end to end key lifecycle, shares, version history and native cloud placeholders are not implemented.

## [0.3.0] - 2026-12-25

- Earlier internal local library milestone.

## [0.2.0] - 2026-12-25

- Added local vault browsing, streaming imports, folder creation, rename and safe deletion.

## [0.1.2] - 2026-12-25

- Pinned direct Rust dependencies and updated Go, Python and GitHub Actions toolchains.

## [0.1.1] - 2026-12-25

- Initial Rust workspace, desktop shell, streaming checksum, local vault primitives, bounded queue and diagnostics service.

## [0.1.0] - 2026-12-24

- Project baseline and product architecture established.
