# Linux packages

Cloud 0.1.3 is an event-driven local-drive and sync-foundation preview. The release workflow is configured to archive the desktop and diagnostics service binaries; native .deb, .rpm, Flatpak and AppImage installers are not generated yet.

The desktop watches the local vault through the native filesystem event backend. The watcher does not expose remote placeholders or hydrate online-only content; Linux GVfs/FUSE integration remains future work.

## Native file dialog and credential storage

The desktop uses `rfd` with the XDG Desktop Portal backend. A supported GTK, GNOME or KDE portal backend must be available. The keyring adapter requires a Secret Service-compatible credential provider for persistent access/refresh token storage.

## Before shipping a package

Define desktop-entry metadata, installation of `assets/icons`, runtime dependencies, sandbox permissions, uninstall behavior and signing/provenance. Test on at least one Debian-family and one Fedora-family distribution, including a clean desktop session with no development packages installed.
