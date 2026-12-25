<div align="center">
  <img src="assets/brand/cloud-mark.svg" width="104" height="104" alt="Cloud mark">
  <h1>Cloud</h1>
  <p><strong>A lightweight, local-first cloud drive for Linux, macOS and Windows.</strong></p>
  <p>Native Rust desktop · Real local vault · Streaming file imports · Clean iCloud-inspired UI</p>
  <img src="https://img.shields.io/badge/version-0.2.0-111111?style=flat-square" alt="Version">
  <img src="https://img.shields.io/badge/Rust-1.101.0-dea584?style=flat-square&logo=rust&logoColor=white" alt="Rust">
  <img src="https://img.shields.io/badge/Iced-0.14-6b8afd?style=flat-square" alt="Iced">
  <img src="https://img.shields.io/badge/Tokio-1.55.0-111111?style=flat-square" alt="Tokio">
  <img src="https://img.shields.io/badge/Axum-0.8.9-6f42c1?style=flat-square" alt="Axum">
  <img src="https://img.shields.io/badge/BLAKE3-1.8.9-444444?style=flat-square" alt="BLAKE3">
  <br><a href="#overview">Overview</a> · <a href="#architecture">Architecture</a> · <a href="#build">Build</a> · <a href="docs/ROADMAP.md">Roadmap</a>
</div>

---

## Overview

Cloud is a Rust-first desktop drive built around local-first access, predictable resource use and a quiet, white file-management interface. Its visual direction takes inspiration from iCloud Drive: simple navigation, restrained separators, clear file hierarchy and details that stay out of the way.

**0.2.0 is the first usable local-drive milestone.** The desktop no longer displays hard-coded sample files. It opens a real local vault, enumerates folders, imports files through the native file picker, creates folders, selects and opens folders, renames files or folders, and safely removes files or empty folders. Large imports go through the streaming storage path rather than being loaded entirely into memory.

Cloud is **not yet a hosted multi-device cloud service**. Accounts, remote object storage, network transfers, background device sync, sharing and end-to-end encryption are not implemented. The UI clearly reports that remote sync is not connected.

## Principles

- **Local-first:** files remain accessible in the vault without a network connection.
- **Bounded work:** folder enumeration is capped at 2,000 entries per view; file contents are copied through streaming I/O.
- **Backpressure:** asynchronous work must not create unbounded transfer queues.
- **Atomic writes:** imports are written to a unique temporary sibling and moved into place only after successful completion.
- **Path safety:** relative paths are validated, symlinks are not followed during enumeration, and paths are checked against the vault root.
- **Honest sync state:** local availability is never presented as remote synchronization.
- **Measured performance:** no speed claim is made without reproducible benchmarks on named hardware.

## 0.2.0 feature map

| Area | Status |
|---|---|
| Native Linux, macOS and Windows desktop shell | Implemented |
| Clean white, iCloud-inspired file workspace | Implemented |
| Real local vault and directory enumeration | Implemented |
| Native multi-file picker | Implemented |
| Streaming import with atomic writes | Implemented |
| Create folders and rename files or folders | Implemented |
| Delete files and empty directories | Implemented |
| Confirmation before delete | Implemented |
| Current-folder search and file details | Implemented |
| Bounded directory listing | Implemented |
| Streaming BLAKE3 hashing and chunk digests | Implemented |
| Bounded sync command queue | Implemented |
| HTTP health/status service | Implemented |
| Global search index and persistent favorites | Planned |
| User accounts and device enrollment | Planned |
| Remote object storage and resumable transfers | Planned |
| Offline change journal and multi-device sync | Planned |
| Conflict resolution and version history | Planned |
| Shared folders and access links | Planned |
| Client-side encryption and key lifecycle | Planned |
| Signed installers and auto-updates | Planned |

## Architecture

```mermaid
flowchart TD
    UI["Desktop UI · Iced / wgpu"] --> APP["Application state and commands"]
    APP --> LOCAL["Local vault"]
    LOCAL --> FS["Filesystem"]
    LOCAL --> STREAM["Bounded streaming I/O"]
    STREAM --> HASH["BLAKE3 integrity"]
    APP --> QUEUE["Bounded sync queue"]
    QUEUE -. "future remote transport" .-> API["Versioned API"]
    API -. "future" .-> SERVER["Axum service"]
    SERVER -. "future" .-> OBJECTS["Object storage"]
```

| Component | Responsibility |
|---|---|
| `apps/desktop` | Iced desktop interface, native file picker and user actions |
| `crates/cloud-core` | Streaming checksums, chunk metadata and transfer primitives |
| `crates/cloud-protocol` | Serializable domain and wire types |
| `crates/cloud-storage` | Vault paths, directory listing, atomic imports and local file operations |
| `crates/cloud-sync` | Bounded synchronization command queue |
| `crates/cloud-server` | Axum health/status boundary |
| `tools/publisher` | Release checksum utility |
| `tools/benchmark_report.py` | JSONL benchmark summarizer |

See [Sync design](docs/SYNC_DESIGN.md) for the intended multi-device architecture and the invariants required before remote sync is enabled.

## Local vault location

Cloud creates its vault in the standard per-user application-data area:

- Windows: `%LOCALAPPDATA%/Cloud/Vault`
- macOS: `~/Library/Application Support/Cloud/Vault`
- Linux: `$XDG_DATA_HOME/Cloud/Vault`, or `~/.local/share/Cloud/Vault`

The application does not silently index arbitrary folders outside this vault. Imported files are copied into it.

## Build

### Requirements

- Rust stable **1.101.0** (pinned in `rust-toolchain.toml`)
- Cargo and the native graphics/build tools required by Iced/wgpu
- Linux: a supported desktop session and the development packages required by the selected native dialog backend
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

The service binds to `127.0.0.1:8080` by default. Set `CLOUD_BIND_ADDR` to change the listener. The current HTTP service is still health/status-only and must not be exposed to the public internet.

## Performance

The design avoids loading complete file contents into memory during imports. Directory rendering reads metadata only and has a hard 2,000-entry limit per view. Chunk size, concurrency and cache limits will be tuned using benchmark evidence rather than guesses.

See [Performance engineering](docs/PERFORMANCE.md) for the benchmark protocol and [Security model](docs/SECURITY.md) for current limitations.

## Releases

- Current engineering milestone: **0.2.0**
- Release notes: [CHANGELOG.md](CHANGELOG.md)
- Packaging notes: [Linux](packages/linux/README.md) · [macOS](packages/macos/README.md) · [Windows](packages/windows/README.md)

No signed installer or production cloud endpoint is advertised until the corresponding build, security and integration checks exist.

## Languages

| Language | Scope |
|---|---|
| Rust | Desktop, storage, protocol, sync primitives and service |
| Go | Release checksum utility |
| Python | Benchmark report utility |

## License

Apache-2.0. See [LICENSE](LICENSE).
