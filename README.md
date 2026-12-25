<div align="center">
  <img src="assets/brand/cloud-mark.svg" width="104" height="104" alt="Cloud mark">
  <h1>Cloud</h1>
  <p><strong>A lightweight, local-first drive for Linux, macOS and Windows.</strong></p>
  <p>Native Rust desktop · Persistent metadata catalog · Fast local search · White iCloud-inspired UI</p>
  <img src="https://img.shields.io/badge/version-0.3.0-111111?style=flat-square" alt="Version">
  <img src="https://img.shields.io/badge/Rust-1.101.0-dea584?style=flat-square&logo=rust&logoColor=white" alt="Rust">
  <img src="https://img.shields.io/badge/Iced-0.14-6b8afd?style=flat-square" alt="Iced">
  <img src="https://img.shields.io/badge/SQLite-WAL-003B57?style=flat-square&logo=sqlite&logoColor=white" alt="SQLite">
  <br><a href="#overview">Overview</a> · <a href="#architecture">Architecture</a> · <a href="#build">Build</a> · <a href="docs/ROADMAP.md">Roadmap</a>
</div>

---

## Overview

Cloud is a Rust-first desktop drive built around fast local access, predictable resource use and a calm white file-management interface. Its visual direction takes inspiration from iCloud Drive: simple navigation, restrained separators, clear file hierarchy, recent items and favorites.

**0.3.0 adds a persistent metadata layer.** Cloud indexes the vault into a local SQLite catalog, supports global name search, remembers favorites and recently selected files, and keeps those features after an application restart. Metadata is kept separate from file contents. The desktop performs scanning and database work away from the UI update loop.

Cloud remains a **local-first drive, not yet a hosted multi-device cloud service**. Account authentication, remote object storage, network transfers, device sync, sharing and end-to-end encryption are not implemented. The interface does not label local files as remotely synced.

## Product principles

- **Local-first:** imported files are available on the device without a network connection.
- **Persistent metadata:** file index, favorites and recent-activity history are stored in SQLite.
- **Bounded work:** directory snapshots have a 2,000-entry limit; scans and database operations run on a blocking worker.
- **Streaming I/O:** imports do not load entire file contents into memory.
- **Backpressure:** synchronization primitives use bounded queues.
- **Path safety:** relative paths are validated, symlinks are skipped during indexing, and destructive operations avoid recursive folder deletion.
- **Honest sync state:** remote availability is not implied by local availability.
- **Measured performance:** no speed claim is made without reproducible benchmarks on named hardware.

## 0.3.0 feature map

| Area | Status |
|---|---|
| Native Linux, macOS and Windows desktop shell | Implemented |
| Clean white, iCloud-inspired workspace | Implemented |
| Real local vault and native multi-file import | Implemented |
| Create folders, rename items and safe deletion | Implemented |
| Persistent SQLite metadata catalog (WAL) | Implemented |
| Global file-name search | Implemented |
| Persistent Favorites | Implemented |
| Recently selected files | Implemented |
| Local storage usage and file details | Implemented |
| Background scan/database work | Implemented |
| Streaming BLAKE3 checksums and chunk digests | Implemented |
| Bounded sync command queue | Implemented |
| Health/status HTTP service | Implemented |
| Native filesystem watcher and incremental reconciliation | Planned |
| File content previews and thumbnail cache | Planned |
| Durable local change journal | Planned |
| Account authentication and device enrollment | Planned |
| Remote object storage and resumable transfers | Planned |
| Offline-first multi-device synchronization | Planned |
| Conflict resolution and version history | Planned |
| Shared folders and access links | Planned |
| End-to-end encryption and key lifecycle | Planned |
| Signed installers and auto-updates | Planned |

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
| `crates/cloud-catalog` | SQLite schema, full-scan reconciliation, search, Favorites and Recents |
| `crates/cloud-core` | Streaming checksums, chunk metadata and transfer primitives |
| `crates/cloud-protocol` | Serializable domain and wire types |
| `crates/cloud-storage` | Vault paths, directory listing, atomic imports and local file operations |
| `crates/cloud-sync` | Bounded synchronization command queue |
| `crates/cloud-server` | Axum health/status boundary |
| `tools/publisher` | Release checksum utility |
| `tools/benchmark_report.py` | JSONL benchmark summarizer |

See [Architecture](docs/ARCHITECTURE.md), [Sync design](docs/SYNC_DESIGN.md) and [Performance engineering](docs/PERFORMANCE.md).

## Local data locations

The vault and metadata database live in the per-user application-data area:

- Windows: `%LOCALAPPDATA%/Cloud/Vault` and `%LOCALAPPDATA%/Cloud/catalog.sqlite3`
- macOS: `~/Library/Application Support/Cloud/Vault` and `~/Library/Application Support/Cloud/catalog.sqlite3`
- Linux: `$XDG_DATA_HOME/Cloud/Vault` and `$XDG_DATA_HOME/Cloud/catalog.sqlite3`; defaults to `~/.local/share/Cloud`

Override paths with `CLOUD_VAULT_DIR` and `CLOUD_INDEX_DB`. The catalog stores metadata only, not file bodies. Rebuilding the catalog from the vault does not delete user files.

## Build

### Requirements

- Rust stable **1.101.0** (pinned in `rust-toolchain.toml`)
- Cargo and the native graphics/build tools required by Iced/wgpu
- A C compiler for the bundled SQLite build
- Linux: supported desktop session and native file-dialog portal requirements
- macOS: Xcode Command Line Tools
- Windows: Visual Studio C++ Build Tools and the Windows SDK

### Workspace checks

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
cargo run -p cloud-desktop
cargo run -p cloud-server
```

The server binds to `127.0.0.1:8080` by default. The current HTTP service exposes health/status diagnostics only and must not be exposed to the public internet.

## Performance

The catalog stores metadata in SQLite with WAL journaling and indexed paths, names, favorites and recent timestamps. File contents are never read just to draw a row. Scans execute on a blocking worker, and the visible listing is capped at 2,000 entries to bound UI allocations. Large folder virtualization and filesystem watcher-based incremental updates remain future work.

See [Performance engineering](docs/PERFORMANCE.md) for the benchmark protocol and [Security model](docs/SECURITY.md) for current limitations.

## Releases

- Current engineering milestone: **0.3.0**
- Release notes: [CHANGELOG.md](CHANGELOG.md)
- Packaging notes: [Linux](packages/linux/README.md) · [macOS](packages/macos/README.md) · [Windows](packages/windows/README.md)

No signed installer or production cloud endpoint is advertised until the corresponding build, security and integration checks exist.

## License

Apache-2.0. See [LICENSE](LICENSE).
