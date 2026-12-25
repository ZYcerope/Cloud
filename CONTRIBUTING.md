# Contributing

## Development rules

- Keep product logic in Rust crates, not the UI view.
- Prefer bounded buffers and bounded queues for data paths.
- Make cancellation and error cases explicit.
- Add tests for path handling, checksum correctness and transfer state transitions.
- Do not add a dependency without a clear feature-level reason.
- Never claim a performance improvement without benchmark evidence.
- Document platform-specific behavior and minimum supported operating systems.

## Before opening a pull request

Run:

- `cargo fmt --all -- --check`
- `cargo clippy --workspace --all-targets --all-features -- -D warnings`
- `cargo test --workspace --all-features`
- `go test ./...` in `tools/publisher`
- `python -m py_compile tools/benchmark_report.py`

Keep changes focused. Include tests and update the roadmap when a milestone changes.
