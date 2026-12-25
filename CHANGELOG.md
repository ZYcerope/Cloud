# Changelog

## [0.1.4] - Unreleased

### Added
- Added streaming FastCDC 2020 content-defined chunking with configurable chunk boundaries and BLAKE3 digests for each chunk.
- Added deterministic chunk-boundary tests, offset validation, digest checks and invalid-configuration tests.

### Changed
- Aligned the Rust workspace package version to 0.1.4.
- Refined local-drive status copy and replaced the green readiness tint with a neutral blue-gray.
- Made the application version label derive from the package version instead of a hard-coded old value.

### Security
- Preview generation now verifies the supplied BLAKE3 digest against the source bytes before decoding.
- Thumbnail cache hits reject non-regular filesystem entries.

### Limitations
- This remains a local-drive engineering build. Remote accounts, token verification, device enrollment, remote object storage, live multi-device transfer, sharing and file history are not complete.
- Native file-provider integration and a complete E2EE key lifecycle remain required before claiming full iCloud parity.

## [0.1.3] - 2026-12-25

### Added
- Added a recursive cross-platform filesystem watcher with a bounded event channel.
- Added event debounce/coalescing, ignored internal partial files and emitted explicit reconciliation requests on queue overflow or ambiguous rename events.
- Added SQLite durable change journal rows with stable operation IDs, pending/in-flight/retry/committed/conflict/failed states and in-flight crash recovery.
- Added atomic catalog-plus-journal operations for watcher upsert, removal and rename.
- Added a bounded journal dispatch scheduler with deterministic exponential retry backoff and per-operation jitter.
- Added XChaCha20-Poly1305 authenticated file/chunk encryption primitives, per-file key wrapping and key zeroization.
- Added an 8 MiB maximum plaintext encryption chunk size so large-file clients can process bounded buffers.
- Added OIDC PKCE state/nonce/verifier helpers and an OS credential-store adapter for access/refresh credentials.
- Added a bounded local WebP thumbnail cache with source-size, decoder-dimension and cache-size limits.
- Added protocol models for accounts, devices, immutable manifests, chunk descriptors, revisions, cursors and scoped share links.
- Added Lucide SVG icons and preserved the upstream ISC/MIT license notices.

### Changed
- Connected the desktop UI to the filesystem watcher as an Iced subscription.
- Replaced several text glyphs with local SVG icons and set Inter as the preferred system font with platform fallback.
- Updated architecture, security, performance, release and roadmap documentation.

### Limitations
- No remote account service, OIDC provider configuration, token exchange, ID-token verification or device enrollment API is implemented.
- The journal scheduler dispatches to a bounded local queue; no remote transfer worker or object-store adapter is implemented.
- Encryption primitives are not yet a complete end-to-end encryption product. Key recovery, device key distribution, rotation and a reviewed recovery design remain unfinished.
- Thumbnail generation exists as a crate primitive; the desktop preview/thumbnail UI integration is not complete.
- Sharing/version models exist as protocol types only; no server routes, authorization, retention or restore implementation exists.
- macOS File Provider, Windows Cloud Files and Linux placeholder filesystem integrations remain future work.
- No signed installer, auto-updater or production service is available.

## [0.3.0] - 2026-12-25

- Earlier internal local-library milestone: SQLite catalog, persistent Favorites/Recents, global search and white desktop workspace.

## [0.2.0] - 2026-12-25

- Added local vault browsing, streaming imports, folder creation, rename and safe deletion.

## [0.1.2] - 2026-12-25

- Pinned direct Rust dependencies and updated Go, Python and GitHub Actions toolchains.

## [0.1.1] - 2026-12-25

- Initial Rust workspace, desktop shell, streaming checksum, local vault primitives, bounded queue and diagnostics service.

## [0.1.0] - 2026-12-24

- Project baseline and product architecture established.
