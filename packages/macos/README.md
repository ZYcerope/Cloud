# macOS packages

0.1.1 CI cross-builds an Apple Silicon binary archive. A signed and notarized .dmg/.pkg is not produced yet.

The release process must add an application bundle, entitlements, hardened runtime, Developer ID signing and notarization. Intel support requires a separate x86_64 target and an explicit compatibility test.
