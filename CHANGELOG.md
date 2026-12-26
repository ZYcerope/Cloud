# Changelog

## [0.4.4] - 2026-12-26

### Data integrity and storage
- Install streamed imports through a same-directory temporary file using no-clobber persistence; concurrent writers cannot silently replace a file that appeared after an earlier path check.
- Keep intentional replacement in the explicitly named write_atomic convenience API; imports and generic streams reject an existing destination.
- Stage snapshot bytes and metadata sidecars through same-directory temporary files, sync file contents before each persist, and clean up related files when metadata creation or listing fails. The payload and sidecars are separate commits, not a multi-file transaction.
- Add regression tests for no-clobber behavior, concurrent writer races and explicit atomic replacement.

### Demo capture reliability
- Capture short walkthroughs as bounded 800×450 PNG frame sequences and encode GIFs with a shared 128-color palette using Pillow.
- Keep the 4K still capture independent of GIF encoding; verify frame count, dimensions and non-empty media before publishing.

### Roadmap
- Replace the previous broad roadmap with 72 sequential release milestones from 0.4.4 through 0.15.5. The roadmap prioritizes data integrity, bounded resource use, performance measurement, filesystem reconciliation, sync durability, security and cross-platform reliability.
- No release after 0.15.5 is part of this plan.

### Validation
- CI must pass formatting, Clippy, workspace tests and the demo-capture workflow before the 0.4.4 branch is considered complete.

## [0.4.3] - 2026-12-26

### Performance and scalability
- Add a persistent BLAKE3 digest cache keyed by vault-relative path, byte size and nanosecond modification time.
- Invalidate cached digests when a catalog path, byte size or modification timestamp changes, and remove cache rows when entries are deleted.
- Scan same-size duplicate candidates in fixed batches of 96 using one reusable 1 MiB read buffer; emit matches only from the current verified scan generation.
- Add keyset pagination for catalog views. The next page starts from the last visible record instead of rescanning an ever-growing SQL offset.
- Keep each page at 250 entries and append results only after the UI confirms that the current cursor is still valid.
- Add a faster demo Cargo profile without thin LTO for short-lived capture builds.

### Architecture and interface
- Advance the SQLite catalog to schema v3 with an automatic v2-to-v3 migration for the persistent hash cache.
- Move icon rendering, SVG handle caching and the original Cloud Color icon family into the desktop icons module.
- Add twelve original color SVG assets for navigation and common actions. They are project-authored artwork, not redistributed Icons8 files.

### Reliability
- Enable Iced's Tokio executor explicitly so asynchronous vault I/O, timers and catalog blocking workers run inside the runtime they require.
- Add a regression test for the Iced Tokio context and blocking worker.
- Replace the MP4-intermediate capture path with direct GIF capture, retain the lossless 4K PNG and enforce a 20-minute job timeout.

### Validation
- Add tests for persistent hash reuse, metadata-driven invalidation and keyset page boundaries.
- Keep remote synchronization, hosted accounts, sharing, end-to-end encryption and billing out of this local-drive milestone.


## [0.4.2] - 2026-12-25

### Performance
- Open the last committed catalog snapshot first, then schedule a delayed background reconciliation after the initial view appears.
- Run explicit full scans on a separate SQLite connection to keep catalog reads available during reconciliation.
- Update catalog entries only for imported, created, renamed, deleted or restored paths instead of rescanning the entire drive after every operation.
- Debounce search input and discard out-of-order asynchronous listing results.
- Cap each rendered catalog listing at 500 entries and cache SVG handles to avoid rebuilding identical artwork during redraws.
- Keep file count, folder count and stored bytes in trigger-maintained SQLite counters for constant-time statistics.
- Restore folder trees into the catalog without forcing an unrelated full-vault scan.

### Improved
- Refined the desktop icon language with SVG icon system and a restrained semantic palette: blue for the drive, green for images, cyan for documents, violet for media, amber for favorites/archives and rose for destructive actions.
- Kept navigation glyphs consistent while making file-type artwork easier to distinguish.
- Polished search and toolbar controls with matching iconography and clearer labels.
- Updated the README showcase to use animated GIF walkthroughs and a lossless 4K landscape screenshot.

### Fixed
- Fixed desktop compilation issues found by the 0.4.1 CI run: the missing direct BLAKE3 dependency, a moved vault-root path and explicit Iced title/theme closure types.
- Kept the existing 0.4.1 product feature set unchanged; this version is a refinement and bug-fix release, not a feature expansion.

### Notes
- The GIF workflow records the real desktop UI in landscape format. GIF previews are optimized for README display.
- Cloud remains local-first. Remote sync, hosted accounts, billing and subscriptions are not included.

## [0.4.1] - 2026-12-25

### Added
- Replaced the Cloud brand mark with an original blue-only cloud gradient on a white background.
- Added Tabler Outline SVG icons for navigation and common file actions; source files and the MIT license are included in `assets/`.
- Added smart Images, Documents and Media collections backed by the local catalog.
- Added exact-content duplicate detection using a file-size prefilter and streamed BLAKE3 hashing with a fixed 1 MiB buffer.
- Added a bounded UTF-8 text preview with an 8 KiB UI preview and a 32 KiB storage-level cap.
- Added manual local file snapshots, a per-file snapshot list, restore actions and a 25-snapshot retention cap.
- Added on-demand JPEG, PNG, WebP, GIF and BMP thumbnails with source limits and a 256-entry local cache cap.
- Added a manual CI demo-capture workflow that launches the real desktop app and uploads a landscape screenshot plus two video walkthroughs as artifacts.

### Changed
- Refined the desktop to a blue-and-white visual system and switched navigation icons to a consistent, licensed outline set.
- Uses native system typography by platform: SF Pro Text on macOS, Segoe UI on Windows and Inter on Linux.
- Updated README, security, architecture, performance and roadmap documentation.
- Bumped workspace version to 0.4.1.

### Limitations
- Cloud remains a local-first application. Hosted accounts, device enrollment, remote object storage, multi-device sync, shared links, end-to-end encryption and subscription billing are not implemented.
- Text preview is not a full document renderer. PDF/video preview, video thumbnails and media playback remain planned.
- Duplicate detection is an on-demand scan; it is not a background watcher or persistent hash index.
- Snapshots are local copies on the same device and are not a backup against device loss or disk failure. Snapshot creation is manual; automatic save-on-change history is planned.
- Demo videos are generated by a workflow when manually dispatched. A 60 fps encoder target does not prove every frame was rendered without drops, and CI capture is not evidence of playback on a physical OLED panel.

## [0.4.0] - 2026-12-25

### Added
- Added a recoverable local Recently Deleted area with original-path metadata, restore support and collision-safe restoration.
- Added guarded permanent deletion from the trash; non-empty directories remain protected.
- Added a custom vector brand mark and generated SVG file-type artwork.
- Added a dedicated Recently Deleted view with search, restore and permanent-delete actions.

### Changed
- Reworked the desktop workspace around a pure-white canvas, more generous spacing, a clearer sidebar and stronger visual hierarchy.
- Updated the default font preference to Inter with platform fallback.
- Changed the standard Delete action to move an item into Recently Deleted instead of removing it immediately.

### Limitations
- Cloud remained local-first; accounts, remote storage, multi-device synchronization, sharing, version history and end-to-end encryption were not implemented.
- The local trash stays on the same device and is not a backup.
- Permanent deletion of non-empty directories remains blocked.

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
- Filesystem watcher-driven incremental reconciliation was not implemented; scans were used instead.
- The standalone server remained diagnostics-only.
- Remote accounts, multi-device synchronization, object storage, sharing and end-to-end encryption were not implemented.
- No signed installer or production auto-updater was available.

## [0.2.0] - 2026-12-25

### Added
- Replaced the hard-coded preview file list with a real local-vault browser.
- Added bounded directory enumeration and native multi-file import using streaming writes.
- Added folder creation, rename, safe deletion, current-folder search and file details.
- Added cross-platform per-user vault directory defaults.

## [0.1.2] - 2026-12-25

### Updated
- Pinned direct Rust dependencies to verified stable releases.
- Updated GitHub Actions and added weekly Dependabot updates for Cargo, Go modules and GitHub Actions.

### Fixed
- Migrated desktop boot and spacing widgets to the Iced 0.14 API.
- Removed unused workspace package metadata that produced Cargo warnings.

## [0.1.1] - 2026-12-25

### Added
- Initial Rust workspace and cross-platform desktop UI shell using Iced.
- Streaming BLAKE3 checksum and fixed-size chunk digest primitives.
- Local vault with relative-path validation and temporary-file writes.
- Bounded sync command channel with explicit backpressure.
- Axum health and service-status endpoints.
- CI, release-build and manual package-publishing workflows.

## [0.1.0] - 2026-12-24

- Project baseline and product architecture established.
