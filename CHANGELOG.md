# Changelog

## [0.1.2] - 2026-12-25

### Updated
- Pinned direct Rust dependencies to their latest verified stable releases.
- Updated Go and Python toolchains to Go 1.27.5 and Python 3.15.3.
- Updated GitHub Actions to current major releases.
- Added weekly Dependabot updates for Cargo, Go modules and GitHub Actions.

### Fixed
- Migrated desktop boot and spacing widgets to the Iced 0.14 API.
- Removed unused workspace package metadata that produced Cargo warnings.

## [0.1.1] - 2026-12-25

### Added
- Initial Rust workspace and cross-platform desktop UI shell using Iced 0.14.
- Streaming BLAKE3 checksum and fixed-size chunk digest primitives.
- Local vault with relative-path validation and temporary-file writes.
- Bounded sync command channel with explicit backpressure.
- Axum health and service-status endpoints.
- CI, release-build and manual package-publishing workflows.
- Architecture, performance, API, security and release documentation.
- SVG brand mark and Go/Python engineering utilities.

### Status
- Preview milestone; remote sync, accounts, remote object storage and installers are not production-ready.

## [0.1.0] - 2026-12-24

- Project baseline and product architecture established.
