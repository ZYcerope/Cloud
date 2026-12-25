# ADR 0001: Native Rust desktop UI

- Status: Accepted
- Date: 2026-12-25

## Context

Cloud targets Linux, macOS and Windows. The product prioritizes a small runtime surface, shared domain logic and predictable native desktop behavior. A browser shell would introduce a separate frontend language/runtime and a larger integration boundary.

## Decision

Use Iced 0.14 for the desktop UI and wgpu-backed rendering. Keep application and domain logic in Rust crates. Use a white, restrained interface with strong typography and minimal decoration.

## Consequences

- The desktop app remains Rust-first.
- UI testing and rendering behavior stay in one toolchain.
- Native file dialogs, platform notifications and OS integration still require explicit platform work.
- Renderer performance must be profiled on real hardware; framework choice alone is not proof of high FPS.
