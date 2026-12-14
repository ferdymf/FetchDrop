# Changelog

All notable changes to `FetchDrop` are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [2.0.3] - 2026-12-14

### Added
- **Official App Logo in UI & README**: Rendered the embedded FetchDrop icon (`assets/icon.png`) in the top-left sidebar header (`30×30`) and first-run splash screen (`48×48`), and added the logo to `README.md`.

## [2.0.2] - 2026-12-14

### Changed
- **Stateless Portable Mode**: Removed `.fetchdrop_config.json` persistence, saved URL history, and focus-based auto-clipboard detection so every launch starts clean.
- **Auto-Reset After Download**: Automatically clears the URL input, media preview, and resolution picker after each completed download while keeping explicit Paste button and `Ctrl+V` / `Cmd+V` support.
- **Leaner Footprint**: Dropped the unused `serde` derive dependency and restricted cached notification PNG extraction to Linux.

## [2.0.1] - 2026-12-14

### Changed
- **Portable Single-File Releases**: Switched release artifacts to standalone binaries — `FetchDrop-windows-x86_64.exe` (static MSVC CRT, no `VCRUNTIME140.dll`), `FetchDrop-linux-x86_64.AppImage` & `FetchDrop-linux-aarch64.AppImage` (built on Ubuntu 22.04), and `FetchDrop-macos-universal.dmg` (ad-hoc signed Apple Silicon + Intel `.app`).
- Set the Linux window `application_id` to `fetchdrop` for native Wayland/X11 desktop integration.

## [2.0.0] - 2026-12-14

### Added
- **Pure Rust Cross-Platform Rewrite**: Migrated FetchDrop from Python/CustomTkinter to 100% pure Rust using `iced 0.14` (WGPU + Tiny-Skia fallback) and `tokio` for native Windows, Linux, and macOS support.
- **Auto-Managed Multi-OS Engine**: Automatic OS/architecture detection and streaming download of `yt-dlp` and `FFmpeg` (reusing system `FFmpeg` when present) into `~/.fetchdrop_engine`, with one-click **Perbarui Mesin** updates.
- **Obsidian + Crimson Desktop UI**: Minimalist sidebar (**Video** & **Audio MP3**), rich 16:9 media preview card, anti-storyboard resolution & container picker up to 4K, CBR MP3 extractor (`320` / `192` / `128 kbps`), and smooth 60fps progress transitions with speed & ETA.
- **Native OS Integrations**: Cross-platform desktop notifications (`notify-rust`), native folder picker (`rfd`), single-instance OS file lock, graceful process-tree cancellation with partial-file cleanup, and rotating error logs.
- **Multi-OS CI & Release Pipelines**: Automated `clippy` + unit test checks and release builds across Windows, Linux, and macOS.

## [1.0] - 2026-05-29

### Added
- Initial Windows release built with Python and CustomTkinter (`FetchDrop.exe`), featuring decoupled `yt-dlp` + `FFmpeg` setup, video/MP3 downloading, download history, and Windows Toast notifications.
