# Releasing Cloud

## Version policy

Use Semantic Versioning. Pre-1.0 releases may change public interfaces. Keep workspace package versions aligned unless a crate is intentionally versioned independently.

## Release checklist

1. Update every changed crate version and `CHANGELOG.md`.
2. Run format, clippy, tests and dependency/license checks.
3. Build the desktop and server on Linux, macOS and Windows.
4. Capture benchmark results for storage or transfer changes.
5. Inspect generated artifacts and checksums.
6. Create an annotated tag such as `v0.1.2`.
7. Publish release notes describing implemented features and limitations.
8. Publish crates only after package names are available and `CARGO_REGISTRY_TOKEN` is configured.

## GitHub workflows

- `ci.yml` runs format, lint and tests.
- `release.yml` builds desktop/server binaries for supported runners.
- `publish-crates.yml` is a manual workflow and requires a registry token.

## Package publishing

The crates.io workflow is deliberately manual. Before first publication, confirm crate names, owner permissions, package metadata, dependency order and licensing. Never put a token in the repository or workflow file; use GitHub Actions secrets.
