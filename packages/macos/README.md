# macOS packages

Cloud 0.2.0 is a local-first desktop preview. The release workflow is configured for an Apple Silicon binary archive. A signed and notarized .dmg/.pkg is not produced yet.

The native file picker uses the macOS system dialog through `rfd`.

A production package needs an application bundle, entitlements, hardened runtime, Developer ID signing and notarization. Intel support requires a separate x86_64 target and an explicit compatibility test.
