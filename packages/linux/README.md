# Linux packages

Cloud 0.2.0 is a local-first desktop preview. CI is configured to archive the desktop and preview service binaries; native .deb, .rpm, Flatpak and AppImage installers are not generated yet.

## Native file dialog

The desktop uses `rfd` with its default XDG Desktop Portal backend. At runtime, a supported GTK, GNOME or KDE portal backend must be available. The backend uses D-Bus; if the D-Bus library is unavailable, the file dialog can fall back to `zenity`. Ensure a supported portal backend and `zenity` are installed in environments where the fallback is needed.

The wlroots portal backend does not implement the D-Bus API used by this dialog backend. Do not assume that installing any arbitrary portal implementation is sufficient.

## Before shipping a package

Define desktop-entry metadata, icon installation, runtime dependencies, sandbox permissions, uninstall behavior and signing/provenance. Test on at least one Debian-family and one Fedora-family distribution, including a clean desktop session with no development packages installed.
