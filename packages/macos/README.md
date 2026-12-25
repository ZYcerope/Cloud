# macOS packages

Cloud 0.1.3 is an event-driven local-drive and sync-foundation preview. The release workflow is configured for an Apple Silicon binary archive. A signed and notarized .dmg/.pkg is not produced yet.

The local watcher does not provide Finder placeholders or on-demand hydration. A native File Provider extension, entitlements, application-group storage and coordinated file access are required for a full iCloud-like Finder experience. That extension is not implemented in this milestone.

The native file picker uses the macOS system dialog through `rfd`. Credential storage uses the system Keychain adapter.

A production package needs an application bundle, File Provider-specific entitlements, hardened runtime, Developer ID signing and notarization. Intel support requires a separate x86_64 target and explicit compatibility testing.
