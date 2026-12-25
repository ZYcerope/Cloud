<div align="center">
  <img src="assets/brand/cloud-mark.svg" width="96" height="96" alt="Cloud logo">
  <h1>Cloud</h1>
  <p><strong>A calm, local-first desktop drive.</strong></p>
  <p>Native Rust desktop · Clean system-native interface · Color-coded file library</p>
  <p>
    <img src="https://img.shields.io/badge/version-0.4.2-2563EB?style=for-the-badge" alt="Version 0.4.2">
    <img src="https://img.shields.io/badge/Rust-1.101.0-DE8A43?style=for-the-badge&logo=rust&logoColor=white" alt="Rust">
    <img src="https://img.shields.io/badge/Iced-0.14-7C3AED?style=for-the-badge" alt="Iced">
    <img src="https://img.shields.io/badge/SQLite-WAL-0F766E?style=for-the-badge&logo=sqlite&logoColor=white" alt="SQLite">
  </p>
  <p><a href="#showcase">Showcase</a> · <a href="#what-works-today">Features</a> · <a href="#architecture">Architecture</a> · <a href="#build">Build</a> · <a href="docs/ROADMAP.md">Roadmap</a></p>
</div>

---

## Showcase

Update 0.4.2 focuses on faster startup, responsive search, lighter catalog operations and a cleaner desktop experience.

<!-- CLOUD_DEMO_OUTPUTS_START -->
<div align="center">
  <p><strong>Real desktop capture · 3840 × 2160</strong></p>
  <p><em>The screenshot and animated GIF walkthroughs are captured from the real desktop application.</em></p>
  <p>The downloadable Actions artifact contains the lossless 4K landscape screenshot, both GIFs and capture metadata.</p>
</div>
<!-- CLOUD_DEMO_OUTPUTS_END -->

## What works today

| Area | Status |
|---|---|
| Native Linux, macOS and Windows desktop shell | Implemented |
| White workspace with system-native typography | Implemented |
| Color-coded SVG navigation and file icons | Implemented |
| Real local vault and native multi-file import | Implemented |
| Create folders, rename items and navigate breadcrumbs | Implemented |
| Recoverable Recently Deleted with restore | Implemented |
| Smart Images, Documents and Media collections | Implemented |
| Exact-content duplicate detection using streamed BLAKE3 hashing | Implemented |
| Bounded text preview and raster image thumbnails | Implemented |
| Manual local version snapshots and restore | Implemented |
| SQLite metadata catalog with WAL journaling | Implemented |
| Constant-time file, folder and storage statistics | Implemented |
| Global file-name search, Favorites and Recents | Implemented |
| Background catalog scans and bounded thumbnail cache | Implemented |

## Design direction

- **Quiet structure:** white surfaces, subtle dividers, comfortable spacing and clear hierarchy.
- **Meaningful color:** folder blue, image green, document cyan, video violet, archive amber and destructive actions rose.
- **Consistent iconography:** reusable SVG handles and semantic file colors keep repeated list rows lighter.
- **Platform-aware typography:** SF Pro Text on macOS, Segoe UI on Windows and Inter on Linux, with system fallback.

The bundled SVG artwork is currently the existing MIT-licensed set. The requested Color-style SVG replacements are not included yet: the actual SVG files were not present in the project files, and public-repository redistribution needs a license that permits it.

## Product boundaries

Cloud is currently a **local-first desktop drive**, not a hosted multi-device cloud service. Files, catalog metadata, snapshots, thumbnails and Recently Deleted data stay on the local device. The application does not claim that a file is remotely synced.

Not implemented in 0.4.2: hosted accounts, remote object storage, multi-device synchronization, device enrollment, sharing, end-to-end encryption, subscription entitlements or payment processing. These remain later roadmap work.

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
| `apps/desktop` | Iced desktop interface, native file picker and user actions |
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

Override paths with `CLOUD_VAULT_DIR` and `CLOUD_INDEX_DB`. The catalog stores metadata only, not file bodies. Startup shows the saved catalog first, then performs a delayed background index refresh; use Refresh to run another reconciliation. Rebuilding the catalog from the vault does not delete user files.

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

Catalog scans and database work run on blocking workers. Image sources, dimensions and thumbnail-cache entries are bounded. File content is not read just to draw a row. The UI listing is capped at 500 entries per view to keep layout work bounded; larger folders need pagination and virtualized rendering. No performance claim is made without reproducible measurements on named hardware.

See [Performance engineering](docs/PERFORMANCE.md) and [Security model](docs/SECURITY.md).

## Updates

- Current update: **0.4.2**
- [Changelog](CHANGELOG.md)
- [Linux packaging](packages/linux/README.md) · [macOS packaging](packages/macos/README.md) · [Windows packaging](packages/windows/README.md)

No signed installer, production sync endpoint or subscription service is advertised until the corresponding security and integration checks exist.

## License

Apache-2.0. See [LICENSE](LICENSE).
