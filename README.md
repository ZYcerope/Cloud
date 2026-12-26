<div align="center">
  <img src="assets/brand/cloud-mark.svg" width="96" height="96" alt="Cloud logo">
  <h1>Cloud</h1>
  <p><strong>A calm, local-first desktop drive.</strong></p>
  <p>Native Rust desktop · Clean system-native interface · Color-coded file library</p>
  <p>
    <img src="https://img.shields.io/badge/version-0.4.4-2563EB?style=for-the-badge" alt="Version 0.4.4">
    <img src="https://img.shields.io/badge/Rust-1.101.0-DE8A43?style=for-the-badge&logo=rust&logoColor=white" alt="Rust">
    <img src="https://img.shields.io/badge/Iced-0.14-7C3AED?style=for-the-badge" alt="Iced">
    <img src="https://img.shields.io/badge/SQLite-WAL-0F766E?style=for-the-badge&logo=sqlite&logoColor=white" alt="SQLite">
  </p>
  <p><a href="#showcase">Showcase</a> · <a href="#what-works-today">Features</a> · <a href="#architecture">Architecture</a> · <a href="#build">Build</a> · <a href="docs/ROADMAP.md">Roadmap</a></p>
</div>

---

## Showcase

Update 0.4.4 hardens local writes: streamed imports cannot replace an existing destination, snapshot payloads and sidecars are installed through temporary files, and desktop demo capture uses bounded frame sequences.

<!-- CLOUD_DEMO_OUTPUTS_START -->
<div align="center">
  <img src="assets/screenshots/cloud-desktop-0.4.4.png" width="100%" alt="Cloud 0.4.4 desktop screenshot captured at 3840 by 2160">
  <p><strong>Cloud 0.4.4 · Real desktop UI · 4K landscape</strong></p>
</div>

### Library walkthrough
<a href="https://github.com/ZYcerope/Cloud/actions/runs/51926894347"><img src="assets/demos/cloud-library-tour.gif" width="100%" alt="Animated preview of the Cloud library walkthrough"></a>

### Smart collections and duplicate detection
<a href="https://github.com/ZYcerope/Cloud/actions/runs/51926894347"><img src="assets/demos/cloud-collections-tour.gif" width="100%" alt="Animated preview of Cloud smart collections and duplicate detection"></a>

**Capture:** [Open the Actions artifact](https://github.com/ZYcerope/Cloud/actions/runs/51926894347) for both verified GIFs and the original 4K PNG.

The 4K PNG is lossless. GIFs use 800 px frames at 3 fps and a shared palette for bounded CPU time.
<!-- CLOUD_DEMO_OUTPUTS_END -->

## What works today

| Area | Status |
|---|---|
| Native Linux, macOS and Windows desktop shell | Implemented |
| White workspace with system-native typography | Implemented |
| Color-coded SVG navigation and file icons | Implemented |
| Real local vault and native multi-file import | Implemented |
| No-clobber streaming import installation | Implemented |
| Temporary-file snapshot payload and sidecar staging | Implemented |
| Create folders, rename items and navigate breadcrumbs | Implemented |
| Recoverable Recently Deleted with restore | Implemented |
| Smart Images, Documents and Media collections | Implemented |
| Exact-content duplicate detection with persistent, metadata-validated BLAKE3 hashing | Implemented |
| Keyset-paginated catalog browsing with explicit incremental loading | Implemented |
| Bounded text preview and raster image thumbnails | Implemented |
| Manual local version snapshots and restore | Implemented |
| SQLite metadata catalog with WAL journaling | Implemented |
| Constant-time file, folder and storage statistics | Implemented |
| Global file-name search, Favorites and Recents | Implemented |
| Background catalog scans and bounded thumbnail cache | Implemented |

## Design direction

- **Quiet structure:** white surfaces, subtle dividers, comfortable spacing and clear hierarchy.
- **Meaningful color:** folder blue, image green, document cyan, video violet, archive amber and destructive actions rose.
- **Consistent iconography:** a dedicated icons module loads the original Cloud Color SVG family with reusable handles.
- **Platform-aware typography:** SF Pro Text on macOS, Segoe UI on Windows and Inter on Linux, with system fallback.

The navigation and action icons now use original Cloud Color SVG artwork authored for this repository. These assets are not copied from Icons8. An exact Icons8 replacement remains conditional on receiving the original files and official permission for public-repository redistribution.

## Product boundaries

Cloud is currently a **local-first desktop drive**, not a hosted multi-device cloud service. Files, catalog metadata, snapshots, thumbnails and Recently Deleted data stay on the local device. The application does not claim that a file is remotely synced.

Not implemented in 0.4.4: hosted accounts, remote object storage, multi-device synchronization, device enrollment, sharing, end-to-end encryption, subscription entitlements or payment processing. These remain later roadmap work.

## Architecture

```mermaid
flowchart TD
    UI["Desktop UI · Iced / wgpu"] --> APP["Application state and commands"]
    APP --> CATALOG["Local metadata catalog"]
    CATALOG --> DB["SQLite · WAL"]
    APP --> VAULT["Local vault"]
    VAULT --> FS["Filesystem"]
    VAULT --> STREAM["Bounded streaming I/O"]
    STREAM --> HASH["BLAKE3 integrity"]
    APP --> QUEUE["Bounded sync queue"]
    QUEUE -. "future remote transport" .-> API["Versioned sync API"]
    API -. "future" .-> SERVER["Axum service"]
    SERVER -. "future" .-> OBJECTS["Object storage"]
```

| Component | Responsibility |
|---|---|
| `apps/desktop` | Iced desktop interface, Tokio-backed async tasks, native file picker and user actions |
| `crates/cloud-catalog` | SQLite schema, smart collections, exact-content duplicate scanning, Favorites and Recents |
| `crates/cloud-core` | Streaming checksums, chunk metadata and transfer primitives |
| `crates/cloud-protocol` | Serializable domain and wire types |
| `crates/cloud-storage` | Vault paths, bounded previews, imports, trash and local snapshots |
| `crates/cloud-sync` | Bounded synchronization command queue |
| `crates/cloud-server` | Axum health/status boundary |

See [Architecture](docs/ARCHITECTURE.md), [Sync design](docs/SYNC_DESIGN.md), [Performance engineering](docs/PERFORMANCE.md) and [Security model](docs/SECURITY.md).

## Local data locations

- Windows: `%LOCALAPPDATA%/Cloud/Vault` and `%LOCALAPPDATA%/Cloud/catalog.sqlite3`
- macOS: `~/Library/Application Support/Cloud/Vault` and `~/Library/Application Support/Cloud/catalog.sqlite3`
- Linux: `$XDG_DATA_HOME/Cloud/Vault` and `$XDG_DATA_HOME/Cloud/catalog.sqlite3`; defaults to `~/.local/share/Cloud`

Override paths with `CLOUD_VAULT_DIR` and `CLOUD_INDEX_DB`. The catalog stores metadata only, not file bodies. Startup shows the saved catalog first, then performs a delayed background index refresh; use Refresh to run another reconciliation. Iced runs with its Tokio executor because vault I/O, timers and bounded blocking catalog work require a Tokio runtime. Rebuilding the catalog from the vault does not delete user files.

## Build

Rust stable **1.101.0**, Cargo and native Iced/wgpu build dependencies are required. macOS needs Xcode Command Line Tools; Windows needs Visual Studio C++ Build Tools and the Windows SDK.

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
cargo run -p cloud-desktop
cargo run -p cloud-server
```

The server binds to `127.0.0.1:8080` by default and currently exposes health/status diagnostics only. It must not be exposed to the public internet.

## Performance and safety

Catalog scans and database work run on blocking workers. Image sources, dimensions and thumbnail-cache entries are bounded. File content is not read just to draw a row. The UI loads 250 rows per keyset page and requests the next page only after an explicit Load more action. Visible layout work therefore stays bounded as the vault grows. No performance claim is made without reproducible measurements on named hardware.

See [Performance engineering](docs/PERFORMANCE.md) and [Security model](docs/SECURITY.md).

## Updates

- Current update: **0.4.4**
- [Changelog](CHANGELOG.md)
- [Linux packaging](packages/linux/README.md) · [macOS packaging](packages/macos/README.md) · [Windows packaging](packages/windows/README.md)

No signed installer, production sync endpoint or subscription service is advertised until the corresponding security and integration checks exist.

## License

Apache-2.0. See [LICENSE](LICENSE).
