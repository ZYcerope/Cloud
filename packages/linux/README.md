# Linux packages

0.1.1 CI currently produces a tar.gz containing the desktop and preview service binaries. Native .deb, .rpm, Flatpak and AppImage packaging are not generated yet.

Before shipping native packages, define desktop-entry metadata, icon installation, runtime dependencies, sandbox permissions, uninstall behavior and signing/provenance. Test on at least one Debian-family and one Fedora-family distribution.
