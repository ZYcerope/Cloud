# Windows packages

Cloud 0.1.3 is an event-driven local-drive and sync-foundation preview. The release workflow is configured for a zip archive containing the desktop and diagnostics service executables. An MSI/MSIX installer is not generated yet.

The local watcher does not create Files On-Demand placeholders or hydration callbacks. Windows Cloud Files API integration, sync-root registration and correct placeholder lifecycle handling are future work.

The native file picker uses the Windows system dialog through `rfd`. Credential storage uses Windows Credential Manager through the OS credential-store adapter.

A production package needs code signing, install/upgrade/uninstall tests, user-data preservation, SmartScreen reputation planning and a documented update channel.
