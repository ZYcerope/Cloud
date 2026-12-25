<div align="center">
  <img src="assets/brand/cloud-mark.svg" width="104" height="104" alt="Cloud mark">
  <h1>Cloud</h1>
  <p><strong>A local-first, cross-platform cloud-drive foundation.</strong></p>
  <p>Rust desktop · Event-driven file index · Durable change journal · Chunked AEAD primitives · Clean white UI</p>
  <img src="https://img.shields.io/badge/version-0.1.4-111111?style=flat-square" alt="Version">
  <img src="https://img.shields.io/badge/Rust-1.101.0-dea584?style=flat-square&logo=rust&logoColor=white" alt="Rust">
  <img src="https://img.shields.io/badge/Iced-0.14-6b8afd?style=flat-square" alt="Iced">
  <img src="https://img.shields.io/badge/SQLite-WAL-003B57?style=flat-square&logo=sqlite&logoColor=white" alt="SQLite">
  <br><a href="#overview">Overview</a> · <a href="#architecture">Architecture</a> · <a href="#build">Build</a> · <a href="docs/ROADMAP.md">Roadmap</a>
</div>

---

## Overview

Cloud is a Rust-first drive for Linux, macOS and Windows. It is designed around fast local access, bounded resource usage, durable change tracking and a calm white file-management interface. The visual direction takes inspiration from iCloud Drive, while the backend is being built as an independently testable local-first system.

**0.1.4 is a local-drive hardening milestone.** It builds on the event-driven watcher and durable SQLite journal, and adds deterministic FastCDC 2020 content-defined chunking with per-chunk BLAKE3 digests, authenticated chunk-encryption primitives, safer preview-cache validation and a cleaner neutral desktop status treatment. The Rust workspace remains local-first; account, device, remote transfer and end-to-end key lifecycle modules are still integration foundations rather than a hosted service.

Cloud is **not yet a hosted cloud service**. There is no production account provider configuration, remote metadata API, object-store adapter, network transfer worker, device-to-device synchronization, sharing endpoint or version-history service. The UI never reports a file as remotely synced merely because it exists locally.

The current package label is **0.1.4**. This is an engineering milestone, not a production-ready cloud service or a claim of full iCloud replacement.

## Product principles

- **Local-first:** imported files remain accessible offline.
- **Filesystem events are hints:** watcher overflow or ambiguous rename events request a reconciliation scan.
- **Durable before dispatch:** local mutations are recorded in SQLite before a scheduler can queue them.
- **Bounded resources:** watcher channel capacity, event batch size, thumbnail dimensions, cache size and transfer retry budgets have explicit limits.
- **Safe retries:** journal entries keep stable operation IDs and return to retry state after worker failure or process crash.
- **Chunk integrity and encryption:** BLAKE3 integrity and XChaCha20-Poly1305 authenticated encryption are separate operations.
- **No silent conflict loss:** future remote revisions must use immutable revision IDs and preserve conflicting edits.
- **Measured performance:** no claim of beating iCloud, Syncthing, Seafile or another drive is made without reproducible benchmark evidence.

## 0.1.4 feature map

| Area | Status |
|---|---|
| Native Linux, macOS and Windows desktop shell | Implemented |\n| Content-defined chunk boundaries with bounded streaming callback | Implemented in cloud-core; transfer integration remains pending |
| White iCloud-inspired desktop library | Implemented |
| Lucide SVG icons with upstream license notices | Implemented |
| Inter system-font preference with platform fallback | Implemented |
| Local vault, streaming import and safe file operations | Implemented |
| Persistent SQLite catalog, Favorites and Recents | Implemented |
| Recursive filesystem watcher with bounded event channel | Implemented |
| Debounce/coalesce and explicit rescan on overflow/ambiguous rename | Implemented |
| Durable SQLite change journal and in-flight crash recovery | Implemented |
| Bounded journal-to-queue scheduler and deterministic retry backoff | Implemented |
| Per-file key, XChaCha20-Poly1305 chunk encryption and key wrapping primitives | Implemented as library primitives |
| OIDC PKCE state/nonce helper and native credential-store adapter | Implemented as integration primitives |
| FastCDC 2020 streaming content-defined chunking with per-chunk BLAKE3 | Implemented and unit-tested in cloud-core |\n| Bounded local WebP thumbnail generation/cache with verified source digest | Implemented and unit-tested as a library primitive |
| Account, device, revision, cursor and sharing wire models | Implemented as protocol types |
| OIDC discovery, token exchange and ID-token verification in the app | Planned |
| Device enrollment, revocation and account backend | Planned |
| Remote metadata service and object storage | Planned |
| Resumable remote upload/download worker | Planned |
| End-to-end key recovery, rotation and multi-device key envelopes | Planned |
| Real cross-device sync and conflict UI | Planned |
| File sharing, expiring links and version-history backend | Planned |
| macOS File Provider extension and Windows Cloud Files integration | Planned |
| Linux virtual filesystem/placeholder integration | Planned |
| Mobile clients | Planned |
| Signed installers, auto-update and production operations | Planned |

## Architecture

```mermaid
flowchart TD
    FS["Local filesystem / vault"] --> WATCH["Native watcher · bounded"]
    WATCH --> BATCH["Debounce + coalesce"]
    BATCH --> CATALOG["SQLite metadata catalog"]
    BATCH --> JOURNAL["Durable change journal"]
    CATALOG --> UI["Iced desktop UI"]
    JOURNAL --> SCHED["Bounded journal scheduler"]
    SCHED --> QUEUE["Bounded sync queue"]
    QUEUE -. "future remote worker" .-> API["Versioned sync API"]
    API -. "future" .-> SERVER["Authenticated service"]
    SERVER -. "future" .-> OBJECTS["Immutable object storage"]
    CRYPTO["Chunk AEAD + key envelopes"] -. "future encrypted transfer" .-> QUEUE
```

| Component | Responsibility |
|---|---|
| `apps/desktop` | Iced UI, local vault actions and filesystem watcher subscription |
| `crates/cloud-catalog` | SQLite metadata, Favorites/Recents, durable journal and reconciliation |
| `crates/cloud-watcher` | Native event watcher, debouncing, coalescing and overflow recovery signal |
| `crates/cloud-sync` | Bounded queue, journal dispatch and retry policy |
| `crates/cloud-crypto` | XChaCha20-Poly1305 file/chunk encryption and key wrapping primitives |
| `crates/cloud-auth` | OIDC PKCE state helper and OS credential-store adapter |
| `crates/cloud-preview` | Bounded image decoding and local WebP thumbnail cache |
| `crates/cloud-protocol` | Account, device, manifest, revision, cursor and share wire models |
| `crates/cloud-storage` | Safe vault paths, directory listing, atomic import and local file operations |
| `crates/cloud-core` | BLAKE3 checksums and chunk digests |
| `crates/cloud-server` | Axum diagnostics boundary only |
| `tools/publisher` | Release checksum utility |
| `tools/benchmark_report.py` | JSONL benchmark summarizer |

See [Architecture](docs/ARCHITECTURE.md), [Sync design](docs/SYNC_DESIGN.md), [Security model](docs/SECURITY.md) and [Performance engineering](docs/PERFORMANCE.md).

## Local data locations

The vault and metadata database live in the per-user application-data area:

- Windows: `%LOCALAPPDATA%/Cloud/Vault` and `%LOCALAPPDATA%/Cloud/catalog.sqlite3`
- macOS: `~/Library/Application Support/Cloud/Vault` and `~/Library/Application Support/Cloud/catalog.sqlite3`
- Linux: `$XDG_DATA_HOME/Cloud/Vault` and `$XDG_DATA_HOME/Cloud/catalog.sqlite3`; defaults to `~/.local/share/Cloud`

Override paths with `CLOUD_VAULT_DIR` and `CLOUD_INDEX_DB`. Override the SVG icon directory with `CLOUD_ASSET_DIR`. The catalog stores metadata only, not file bodies. Rebuilding it does not delete user files.

## Build

### Requirements

- Rust stable **1.101.0** (pinned in `rust-toolchain.toml`)
- Cargo and the native graphics/build tools required by Iced/wgpu
- A C compiler for bundled SQLite
- Linux: supported desktop session, a Secret Service-compatible keyring when using saved credentials, and the XDG file-dialog portal
- macOS: Xcode Command Line Tools and the system Keychain
- Windows: Visual Studio C++ Build Tools, Windows SDK and Credential Manager

### Workspace checks

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
cargo run -p cloud-desktop
cargo run -p cloud-server
```

The HTTP service binds to `127.0.0.1:8080` by default. It exposes health/status diagnostics only. It has no authentication or remote file API and must not be exposed to the public internet.

## Performance

The watcher event queue is bounded, file events are coalesced over a short debounce window, and a full scan is requested when event delivery overflows. The SQLite journal persists operations before dispatch. Thumbnail input, image dimensions and cache size are capped. Large-file encryption is exposed as independent bounded chunks instead of requiring a full file-sized buffer.

These are design limits, not benchmark results. Scan latency, event-to-index latency, query p95, encrypted throughput, peak RSS and UI frame pacing must be measured on named hardware before setting performance targets.

## Product media

Authentic screenshots and a 60 FPS screen recording will be added after capture from a running native 0.1.4 build on named hardware. Generated UI mockups are not presented as application screenshots, and frame-rate targets are not presented as measurements.

## Releases

- Current engineering milestone: **0.1.4**
- Release notes: [CHANGELOG.md](CHANGELOG.md)
- Packaging notes: [Linux](packages/linux/README.md) · [macOS](packages/macos/README.md) · [Windows](packages/windows/README.md)

No signed installer, production cloud endpoint or public multi-device service is advertised until integration, security and operational checks exist.

## License

Apache-2.0. Third-party assets retain their original licenses; see [assets/icons/README.md](assets/icons/README.md).
