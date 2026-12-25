<div align="center">
  <img src="assets/brand/cloud-mark.svg" width="104" height="104" alt="Cloud mark">
  <h1>Cloud</h1>
  <p><strong>A fast, local-first cloud drive for Linux, macOS and Windows.</strong></p>
  <p>Native Rust application · Streaming storage engine · Content-addressed transfers</p>
  <img src="https://img.shields.io/badge/version-0.1.2-111111?style=flat-square" alt="Version">
  <img src="https://img.shields.io/badge/Rust-1.101.0-dea584?style=flat-square&logo=rust&logoColor=white" alt="Rust">
  <img src="https://img.shields.io/badge/Iced-0.14-6b8afd?style=flat-square" alt="Iced">
  <img src="https://img.shields.io/badge/Tokio-1.55.0-111111?style=flat-square" alt="Tokio">
  <img src="https://img.shields.io/badge/Axum-0.8.9-6f42c1?style=flat-square" alt="Axum">
  <img src="https://img.shields.io/badge/BLAKE3-1.8.9-444444?style=flat-square" alt="BLAKE3">
  <img src="https://img.shields.io/badge/Go-1.27.5-00ADD8?style=flat-square&logo=go&logoColor=white" alt="Go">
  <img src="https://img.shields.io/badge/Python-3.15.3-3776AB?style=flat-square&logo=python&logoColor=white" alt="Python">
  <br><a href="#overview">Overview</a> · <a href="#architecture">Architecture</a> · <a href="#project-layout">Project layout</a> · <a href="#build">Build</a> · <a href="docs/ROADMAP.md">Roadmap</a>
</div>

---

## Overview

Cloud is a Rust-first desktop drive designed around predictable resource use, streaming I/O and a calm file-management experience. The interface takes cues from the clarity of iCloud Drive: a white canvas, restrained separators, legible hierarchy, compact navigation and file-focused workspaces.

The project is deliberately **local-first**. The desktop client, storage boundary, transfer primitives and HTTP service are separate components, so remote storage can be introduced without coupling the UI to a provider or loading large files into memory.

> **Project status:** early engineering preview. The repository contains a desktop UI shell, local storage primitives with unit tests, streaming checksum/chunk utilities and a health-only HTTP service. It is not yet a complete hosted cloud service: account auth, remote object storage, end-to-end sync, sharing, conflict resolution and production deployment remain on the roadmap.

## Design principles

- **Rust is the product language.** Desktop, protocol, storage, sync primitives and service are Rust crates.
- **Bounded memory.** Large files are processed as streams and fixed-size chunks; the design avoids reading an entire object into RAM.
- **Explicit backpressure.** Queues are bounded. Slow disks or networks must slow producers instead of growing memory without limit.
- **Content integrity.** BLAKE3 digests identify and verify file content and transfer chunks.
- **Atomic local writes.** Data is written to a sibling temporary file and renamed only after the write has completed.
- **Native rendering.** Iced renders the desktop UI through wgpu.
- **Measured performance.** Performance claims require reproducible benchmarks on named hardware.

## Feature map

| Area | 0.1.2 status |
|---|---|
| Cross-platform desktop UI shell | Implemented with Iced |
| White, iCloud-influenced layout | Implemented as a UI foundation |
| Search and sidebar navigation | Implemented in the preview UI |
| BLAKE3 streaming checksum | Implemented |
| Fixed-size chunk digesting | Implemented |
| Local vault streaming read/write | Implemented |
| Atomic temporary-file writes | Implemented |
| Bounded sync command queue | Implemented |
| HTTP health/status endpoints | Implemented |
| User accounts and authentication | Planned |
| Remote object storage adapters | Planned |
| End-to-end device sync | Planned |
| Sharing links and permissions | Planned |
| Version history and conflict resolution | Planned |
| Desktop installers and auto-updates | Planned |

## Architecture

```mermaid
flowchart LR
    UI["Desktop UI<br/>Iced + wgpu"] --> APP["Application layer"]
    APP --> CORE["Core<br/>metadata · checksums · chunks"]
    APP --> SYNC["Sync coordinator<br/>bounded queues"]
    APP --> STORE["Local vault<br/>atomic writes"]
    APP --> API["HTTP client boundary"]
    API --> SERVER["Cloud service<br/>Axum"]
    SERVER --> PROTOCOL["Versioned protocol"]
    SERVER --> OBJECTS["Object storage adapter<br/>(planned)"]
```

### Runtime boundaries

| Component | Responsibility | Runtime |
|---|---|---|
| `apps/desktop` | Native desktop shell and interaction | Iced / wgpu |
| `crates/cloud-core` | Checksums, chunk metadata and transfer primitives | Tokio-compatible |
| `crates/cloud-protocol` | Serializable API and domain types | Runtime-independent |
| `crates/cloud-storage` | Sandboxed local vault and atomic writes | Tokio filesystem |
| `crates/cloud-sync` | Bounded command queue and sync coordination | Tokio |
| `crates/cloud-server` | Health/status HTTP service and API boundary | Axum / Tokio |
| `tools/publisher` | Release checksum manifest helper | Go standard library |
| `tools/benchmark_report.py` | JSONL benchmark summarizer | Python standard library |

## Project layout

```text
Cloud/
├── apps/desktop/src/main.rs
├── crates/
│   ├── cloud-core/src/{checksum,chunk,lib}.rs
│   ├── cloud-protocol/src/lib.rs
│   ├── cloud-storage/src/lib.rs
│   ├── cloud-sync/src/lib.rs
│   └── cloud-server/src/main.rs
├── assets/brand/cloud-mark.svg
├── docs/                 # architecture, API, security, performance, roadmap
├── packages/             # Linux, macOS and Windows packaging notes
├── tools/                # Go publisher and Python benchmark utility
└── .github/workflows/    # CI, release builds and crate publishing
```

The directory boundaries are intentional. UI code does not own storage policy; protocol types do not depend on the renderer; transfer queues remain bounded; provider-specific code belongs behind adapters.

## Build

### Requirements

- Rust stable **1.101.0** (pinned in `rust-toolchain.toml`)
- Cargo and the platform toolchain required by Iced/wgpu
- Linux: supported desktop session and graphics stack; install distribution development packages for the selected backend
- macOS: Xcode Command Line Tools
- Windows: Visual Studio C++ Build Tools and the Windows SDK

### Workspace commands

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
cargo run -p cloud-desktop
cargo run -p cloud-server
```

The server binds to `127.0.0.1:8080` by default. Set `CLOUD_BIND_ADDR` to change the listener.

## Performance model

Cloud uses streaming operations and fixed-size buffers instead of whole-file allocations. The initial default transfer chunk is 8 MiB; it is a tunable baseline, not a universal optimum. Chunk size, concurrency and cache policy must be selected from benchmark evidence for the target disk, network and memory budget.

See [Performance engineering](docs/PERFORMANCE.md) for the benchmark protocol, metrics and profiling checklist.

## Releases and packages

- Current repository milestone: **0.1.2**
- Initial baseline: **0.1.0**
- Release notes: [CHANGELOG.md](CHANGELOG.md)
- Cross-platform packaging notes: [Linux](packages/linux/README.md) · [macOS](packages/macos/README.md) · [Windows](packages/windows/README.md)
- Release automation: `.github/workflows/release.yml`
- Rust package publishing workflow: `.github/workflows/publish-crates.yml` (manual, requires a configured registry token and reserved package names)

No signed binary installer is advertised until the release workflow has built and verified it on its target runner.

## Security

Cloud is not ready for untrusted multi-user deployment. The 0.1.2 service exposes health/status endpoints only; it does not implement production authentication, authorization, remote upload, sharing or encryption key management. Do not expose it to the public internet. See [Security model](docs/SECURITY.md).

Report security issues privately using [SECURITY.md](SECURITY.md).

## Languages

| Language | Scope |
|---|---|
| Rust | Application, GUI, core engine, storage, sync and server |
| Go | Small release checksum utility |
| Python | Benchmark report utility |

There is no JavaScript/TypeScript runtime in the desktop product.

## Versioning

Cloud follows Semantic Versioning while the public API is still unstable. The 0.x series may change interfaces between minor releases. File format and sync protocol compatibility rules will be documented before remote sync becomes generally available.

## License

Apache-2.0. See [LICENSE](LICENSE).
