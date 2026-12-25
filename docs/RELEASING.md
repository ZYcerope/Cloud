# Releasing Cloud

## Version policy

Use Semantic Versioning for published artifacts. Keep workspace package versions aligned unless a crate is intentionally versioned independently.

The 0.1.3 label is retained for this requested development branch. Before publishing to crates.io or creating a stable public release, normalize the version sequence to valid SemVer progression and review package compatibility.

## Release checklist

1. Update workspace/crate versions and `CHANGELOG.md`.
2. Run format, Clippy, unit tests, dependency/license checks and security scans.
3. Build desktop/server targets on Linux, macOS and Windows.
4. Capture benchmark results for watcher, storage, crypto and preview changes.
5. Test watcher recovery, SQLite crash recovery, retry replay and key-context substitution.
6. Inspect generated artifacts and checksums.
7. Create an annotated tag only after the branch is validated and merged.
8. Publish release notes describing implemented features and limitations.
9. Publish crates only after package names are available and registry credentials are configured.

## GitHub workflows

- `ci.yml` runs format, lint and tests.
- `release.yml` builds desktop/server binaries for supported runners.
- `publish-crates.yml` is a manual workflow and requires a registry token.

## Package publishing

The crates.io workflow is deliberately manual. Before first publication, confirm crate names, owner permissions, package metadata, dependency order and licensing. Never put a token in the repository or workflow file; use GitHub Actions secrets.
