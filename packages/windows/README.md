# Windows packages

Cloud 0.2.0 is a local-first desktop preview. The release workflow is configured for a zip archive containing the desktop and preview service executables. An MSI/MSIX installer is not generated yet.

The native file picker uses the Windows system dialog through `rfd`.

A production package needs code signing, install/upgrade/uninstall tests, user-data preservation, SmartScreen reputation planning and a documented update channel.
