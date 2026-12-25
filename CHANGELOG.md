# Changelog

## [0.4.0] - 2026-12-25

### Added
- Added a recoverable local Recently Deleted area with original-path metadata, restore support and collision-safe restoration.
- Added guarded permanent deletion from the trash; non-empty directories remain protected.
- Added a colorful vector brand mark and generated, color-coded SVG file-type artwork for folders, documents, images, media, archives, code and spreadsheets.
- Added a dedicated Recently Deleted navigation view with search, restore and permanent-delete actions.

### Changed
- Reworked the desktop workspace around a pure-white canvas, more generous spacing, refined sidebar navigation and clearer hierarchy.
- Updated the default UI font family to Inter, with normal platform font fallback.
- Updated file details and rows to use the same visual icon language.
- Changed the standard Delete action to move an item into Recently Deleted instead of removing it immediately.
- Bumped the workspace to version 0.4.0 and refreshed the product documentation.

### Limitations
- Cloud remains a local-first drive; account authentication, remote object storage, multi-device synchronization, sharing, version history and end-to-end encryption are not implemented.
- The local trash is on the same device and is not a backup against disk failure or device loss.
- Permanent deletion of non-empty directories remains blocked.
- Native filesystem watchers, previews and thumbnail caching are still planned.

## [0.3.0] - 2026-12-25

### Added
- Added a persistent SQLite metadata catalog using WAL journaling and explicit schema versioning.
- Added transactional filesystem reconciliation that skips symlinks and retains the last complete metadata snapshot if a scan fails.
- Added indexed global file-name search, persistent Favorites and recently selected files.
- Added a 2,000-entry catalog result cap and storage usage statistics.
- Moved catalog scans and database work to a blocking worker so large scans do not block the desktop update loop.
- Preserved metadata IDs, Favorites and Recents when an item or folder path is renamed.
- Added catalog tests for search, persistence, reconciliation, path rename and result limits.

### Changed
- Reworked the desktop library navigation to include All Files, Recents and Favorites.
- Updated the sidebar storage summary and application status to describe local availability accurately.
- Updated the project architecture, performance contract, security notes and roadmap.

### Limitations
- Filesystem watcher-driven incremental indexing is not implemented; reconciliation is scan-based.
- The standalone server remains diagnostics-only.
- Remote accounts, multi-device synchronization, object storage, sharing and end-to-end encryption are not implemented.
- No signed installer or production auto-updater is available.

## [0.2.0] - 2026-12-25

### Added
- Replaced the hard-coded preview file list with a real local-vault browser.
- Added bounded directory enumeration and native multi-file import using streaming writes.
- Added folder creation, rename, safe deletion, current-folder search and file details.
- Added cross-platform per-user vault directory defaults.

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
- Architecture, performance, API, security and release notes.

## [0.1.0] - 2026-12-24

- Project baseline and product architecture established.
