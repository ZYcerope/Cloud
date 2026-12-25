# Changelog

## [0.2.0] - 2026-12-25

### Added
- Replaced the hard-coded preview file list with a real local-vault browser.
- Added bounded directory enumeration with folders sorted before files.
- Added native multi-file import using streamed, atomic writes.
- Added folder creation, folder navigation/selection, file and folder rename, plus safe file/empty-folder deletion.
- Added current-folder search, breadcrumbs and a file details panel.
- Added cross-platform per-user vault directory defaults.
- Added storage tests for listing, folder operations and overwrite protection.

### Changed
- Upgraded the desktop from a visual prototype to a usable local-drive milestone.
- Made the sync status explicit: remote synchronization is not connected.
- Updated project documentation and the milestone roadmap.

### Security
- Directory enumeration skips symlinks.
- Imports reject overwrites and use the atomic streaming write path.
- Non-empty folders are not recursively deleted.

### Limitations
- No hosted account system, remote object storage, multi-device synchronization, sharing, version history or end-to-end encryption.
- No production installer or signed auto-updater.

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
