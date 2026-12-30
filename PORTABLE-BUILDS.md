# CX Downloader Portable Builds

Use [the current release notes](RELEASE-NOTES.md) for Windows, universal macOS,
Debian/Ubuntu (`.deb`), Fedora/RHEL (`.rpm`), and Linux AppImage installation
and media helper details.

`VERSION` contains the public app version. Cargo, UI, CLI, installer, and
browser extension versions stay aligned with `VERSION`.

## Packaging

- **Windows Setup + Portable ZIP:** `scripts/package.ps1`
- **Cross-platform packaging:** `scripts/package.py`
- **Linux packages (`.deb`, `.rpm`, AppImage):** `scripts/package_linux.py`
- **Browser extensions (Chrome/Edge ZIP & Firefox XPI):** `scripts/package_extensions.py`

Paused or interrupted downloads keep a `.dcmeta` resume journal until completed.
