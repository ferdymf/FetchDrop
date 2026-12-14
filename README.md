<div align="center">

<img src="assets/icon.png" alt="FetchDrop Logo" width="64" height="64" />

# FetchDrop

**Universal cross-platform desktop media downloader & MP3 extractor — built in 100% Pure Rust.**

[![Rust](https://img.shields.io/badge/Rust-2024%20Edition-orange.svg)](https://www.rust-lang.org/)
[![UI: iced](https://img.shields.io/badge/UI-iced%200.14%20(GPU)-red.svg)](https://iced.rs/)
[![Engine: yt-dlp + FFmpeg](https://img.shields.io/badge/Engine-yt--dlp%20%2B%20FFmpeg-crimson.svg)](https://github.com/yt-dlp/yt-dlp)
[![Platforms](https://img.shields.io/badge/Platforms-Windows%20%7C%20Linux%20%7C%20macOS-blue.svg)](#portable-releases-no-installer-needed)
[![License: MIT](https://img.shields.io/badge/License-MIT-white.svg)](LICENSE)

*Native GPU-accelerated desktop app with zero WebView, zero Python runtime, and an auto-managed cross-platform `yt-dlp` + `FFmpeg` engine.*

</div>

---

## Preview

<p align="center">
  <img src="preview.PNG" alt="FetchDrop v2.0 Rust desktop GUI preview" width="75%" />
</p>

> Obsidian dark-mode interface rendered with `iced` (WGPU + Tiny-Skia fallback), crisp SVG vector icons, Fira Sans typography, live thumbnail preview, and smooth 60fps progress transitions.

---

## Features

- **100% Pure Rust & Multi-OS Native**: Runs natively on **Windows** (`x86_64` / `aarch64`), **Linux** (`x86_64` / `aarch64`, X11 & Wayland), and **macOS** (Apple Silicon & Intel Universal `.app`).
- **Auto-Managed Multi-OS Engine**: Automatically detects your OS and CPU architecture on first launch, downloads the official `yt-dlp` binary into `~/.fetchdrop_engine`, reuses system `FFmpeg`/`FFprobe` if installed on `PATH` (or downloads static builds automatically), and provides a one-click **Perbarui Mesin** updater.
- **Multi-Platform Media Support**: Download videos, shorts, reels, playlists, and audio from **YouTube**, **TikTok**, **Instagram**, and **X / Twitter**.
- **Rich Media Preview Card**: Displays fetched 16:9 video thumbnails with duration badge, platform pill, uploader info, estimated size, resolution, and video/audio codecs (or audio sample rate in MP3 mode).
- **Smart Resolution & Container Picker**: Anti-storyboard stream filter detects real available streams up to **4K (2160p)** with container choices (`Format Asli`, `MP4`, `MKV`).
- **MP3 Audio Extractor**: Extracts clean CBR MP3 (`320 kbps`, `192 kbps`, `128 kbps`) with embedded cover art and metadata.
- **Live Streaming Progress (Speed & ETA)**: Powered by async `tokio` subprocess streaming with smooth frame-eased progress bars, transferred/total size, transfer speed, and ETA.
- **Stateless Portable Workflow**: Starts clean every launch with zero saved URL history or config files; clears the input & preview automatically after each completed download, with explicit Paste button & `Ctrl+V` / `Cmd+V` shortcut.
- **Native OS Integrations**:
  - Cross-platform desktop notifications (`notify-rust` — WinRT Toast on Windows, freedesktop D-Bus on Linux, Notification Center on macOS).
  - Native folder picker (`rfd`) & native file manager reveal (`open`).
  - Cross-platform single-instance OS file lock (`std::fs::File::try_lock`).
  - Graceful process-tree cancellation (`taskkill /F /T` on Windows, process-group `SIGTERM`/`SIGKILL` on Unix) with retry-backoff partial file cleanup (`.part`, `.ytdl`, `.temp`, `.fNNN.*`).
  - Rotating error log (`256 KB`, 2 backups) written only when warnings/errors occur.

---

## Supported Platforms

| Platform | Supported Media |
|---|---|
| **YouTube** | Videos, Shorts, Playlists, YouTube Music, Live |
| **TikTok** | Videos, Slideshows |
| **Instagram** | Reels, Posts, TV |
| **X / Twitter** | Videos, GIFs |

---

## Building from Source

### Prerequisites

- **Rust toolchain** (`1.92+` / 2024 edition) via [rustup](https://rustup.rs/)
- **Linux only** — system dev headers for windowing/fonts:
  - **Arch Linux**: `sudo pacman -S pkgconf libxkbcommon wayland libx11 libxcursor libxi libxrandr fontconfig`
  - **Ubuntu / Debian**: `sudo apt install pkg-config libxkbcommon-dev libwayland-dev libx11-dev libxcursor-dev libxi-dev libxrandr-dev libfontconfig1-dev`
- **Windows & macOS**: No extra system packages required (TLS uses pure-Rust `rustls`; ZIP & XZ extraction are pure Rust).

### Run & Build

```bash
# Run in development mode
cargo run

# Run tests & strict lints
cargo clippy --all-targets -- -D warnings
cargo test --all-targets

# Build optimized release binary (LTO + stripped symbols)
cargo build --release
```

The compiled executable is generated at:
- **Linux / macOS**: `target/release/fetchdrop`
- **Windows**: `target/release/fetchdrop.exe` (with embedded icon, version metadata, and console window hidden automatically)

---

## Portable Releases (No Installer Needed)

Download the latest portable build from the [GitHub Releases](https://github.com/ferdymf/FetchDrop/releases/latest) page:

| Platform | File | How to Run |
|---|---|---|
| **Windows (x86_64)** | `FetchDrop-windows-x86_64.exe` | Double-click directly (statically linked CRT — no VC++ Redistributable or extraction required). |
| **Linux (x86_64 / aarch64)** | `FetchDrop-linux-x86_64.AppImage` / `FetchDrop-linux-aarch64.AppImage` | Mark executable (`chmod +x FetchDrop-linux-*.AppImage`) and run directly (built on Ubuntu 22.04 for broad distro compatibility). |
| **macOS (Universal)** | `FetchDrop-macos-universal.dmg` | Open the `.dmg` and drag `FetchDrop.app` anywhere (or into `/Applications`). Works natively on both Apple Silicon and Intel. |

This repository includes GitHub Actions workflows:
- [`.github/workflows/ci.yml`](.github/workflows/ci.yml) — runs `cargo clippy` and `cargo test` on **Ubuntu**, **Windows**, and **macOS** on every push/PR.
- [`.github/workflows/release.yml`](.github/workflows/release.yml) — builds and publishes portable single-file release artifacts when pushing a `v*` tag (or via manual `workflow_dispatch`).

---

## Project Structure

```text
FetchDrop/
├── Cargo.toml                  # Rust package manifest & release profile
├── build.rs                    # Windows icon & executable metadata embedding
├── assets/
│   ├── icon.ico                # Windows application icon
│   ├── icon.png                # Cross-platform window & notification icon
│   └── icons/                  # Embedded SVG vector icons
├── src/
│   ├── main.rs                 # Entry point, single-instance lock, iced bootstrap
│   ├── core/
│   │   ├── config.rs           # DownloadMode enum, default download folder & label formatting
│   │   ├── format.rs           # Platform URL regexes, quality/codec/size helpers
│   │   ├── progress.rs         # yt-dlp stdout progress, speed & ETA parser
│   │   └── cleanup.rs          # Partial download cleanup with retry backoff
│   ├── engine/
│   │   ├── paths.rs            # Multi-OS engine paths & verified download URLs
│   │   ├── installer.rs        # Async streaming yt-dlp + FFmpeg installer (zip/tar.xz)
│   │   ├── metadata.rs         # Async yt-dlp -J metadata + thumbnail decoder
│   │   └── downloader.rs       # Async streaming download runner & engine updater
│   ├── platform/
│   │   ├── lock.rs             # Cross-platform OS file lock & warning dialog
│   │   ├── notify.rs           # Native desktop notifications (Win/Linux/macOS)
│   │   ├── clipboard.rs        # Cross-platform clipboard reader
│   │   ├── process.rs          # Hidden console & process-tree termination
│   │   └── logging.rs          # Rotating file logger (~/.fetchdrop_engine/fetchdrop.log)
│   └── ui/
│       ├── app.rs              # Application state, Message, update(), subscription()
│       ├── theme.rs            # Obsidian + Crimson palette & custom widget styles
│       ├── icons.rs            # Embedded SVG icon renderer
│       ├── splash.rs           # First-run engine installer splash overlay
│       └── views.rs            # Sidebar, URL bar, thumbnail card, footer & modals
├── .github/workflows/          # Multi-OS CI & Release pipelines
├── preview.PNG                 # Desktop GUI preview screenshot
└── LICENSE                     # MIT License
```

---

## License

Licensed under the [MIT License](LICENSE).
