<div align="center">

<p>
  <img src="assets/icon.png" alt="FetchDrop" width="64" height="64" />
</p>

# FetchDrop

**Portable, fast cross-platform media downloader & MP3 extractor written in Rust.**

[![CI](https://github.com/ferdymf/FetchDrop/actions/workflows/ci.yml/badge.svg)](https://github.com/ferdymf/FetchDrop/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/ferdymf/FetchDrop?label=Release)](https://github.com/ferdymf/FetchDrop/releases/latest)
[![License: MIT](https://img.shields.io/badge/License-MIT-white.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-Edition%202024-orange.svg)](https://www.rust-lang.org/)

*Native GPU-accelerated desktop app built with [`iced`](https://iced.rs/) — zero WebView, stateless single-file portable binaries, and an auto-managed `yt-dlp` + `FFmpeg` engine.*

</div>

---

<p align="center">
  <img src="preview.png" alt="FetchDrop desktop GUI preview" width="75%" />
</p>

> Obsidian dark-mode interface rendered with `iced` (WGPU + Tiny-Skia fallback), crisp SVG icons, bundled Fira Sans typography, and smooth 60fps progress transitions.

## Features

- **Portable Single-File Binaries**: Runs directly on **Windows** (`.exe`, static CRT), **Linux** (`.AppImage`, `x86_64` & `aarch64`), and **macOS** (Universal `.dmg`) with no installer required.
- **Stateless Workflow**: Starts clean on every launch with zero saved URL history or config files, and auto-clears the input and preview after each completed download.
- **Auto-Managed Engine**: Downloads official `yt-dlp` and `FFmpeg` into `~/.fetchdrop_engine` on first launch (reusing system `FFmpeg` when present), with one-click **Perbarui Mesin** updates.
- **Multi-Platform Support**: Downloads videos, Shorts, Reels, posts, playlists, and audio from **YouTube**, **TikTok**, **Instagram**, and **X / Twitter**.
- **Rich Media Preview**: Shows 16:9 video thumbnails with duration badge, platform pill, uploader, codecs, and estimated file size.
- **Smart Resolution & Container Picker**: Filters out fake storyboard streams up to **4K (2160p)** with `Format Asli`, `MP4`, and `MKV` output options.
- **CBR MP3 Extractor**: Extracts clean `320`, `192`, or `128 kbps` MP3 files with embedded cover art and metadata.
- **Live Streaming Progress & Safe Cancel**: Real-time transferred size, speed, and ETA over async `tokio` pipes, native OS notifications, single-instance lock, and clean process-tree cancellation with partial-file cleanup.

---

## Download

Grab the latest portable build from [**GitHub Releases**](https://github.com/ferdymf/FetchDrop/releases/latest) and verify with `SHA256SUMS.txt`:

| Platform | Artifact | How to Run |
|---|---|---|
| **Windows (`x86_64`)** | `FetchDrop-windows-x86_64.exe` | Double-click directly *(static CRT — no VC++ Redistributable needed)* |
| **Linux (`x86_64` / `aarch64`)** | `FetchDrop-linux-*.AppImage` | `chmod +x FetchDrop-linux-*.AppImage && ./FetchDrop-linux-*.AppImage` |
| **macOS (Universal)** | `FetchDrop-macos-universal.dmg` | Open `.dmg` and drag `FetchDrop.app` anywhere *(Apple Silicon & Intel)* |

<details>
<summary>Build from source (Rust 1.92+)</summary>

Linux requires windowing and font development libraries:

```bash
# Arch Linux
sudo pacman -S pkgconf libxkbcommon wayland libx11 libxcursor libxi libxrandr fontconfig

# Debian / Ubuntu
sudo apt install pkg-config libxkbcommon-dev libwayland-dev libx11-dev libxcursor-dev libxi-dev libxrandr-dev libfontconfig1-dev
```

Windows and macOS require no extra system packages.

```bash
git clone https://github.com/ferdymf/FetchDrop.git
cd FetchDrop
cargo build --release --locked
```

</details>

---

## Usage

1. Launch FetchDrop — on first run, it automatically downloads `yt-dlp` (and `FFmpeg` if not already on `PATH`) to `~/.fetchdrop_engine`.
2. Pick **Video** or **Audio MP3** in the sidebar, paste a URL (`Ctrl+V` / `Cmd+V` or the Paste button), and click **Cek Media** (or press `Enter`).
3. Choose video resolution & container (or MP3 bitrate), pick the destination folder if needed, and start the download.

| Shortcut | Action |
|---|---|
| `Ctrl+V` / `Cmd+V` | Paste URL from clipboard anywhere in the window |
| `Enter` | Analyze URL (**Cek Media**) from the input field |
| `Esc` | Dismiss the close confirmation dialog |

---

## Troubleshooting

- **Downloads fail after a site change**: Click **Perbarui Mesin** in the bottom-left sidebar to update `yt-dlp`.
- **Linux AppImage won't start**: Ensure it is executable (`chmod +x`). If your distro lacks FUSE 2, run with `--appimage-extract-and-run`.
- **macOS Gatekeeper warning**: The universal `.app` is ad-hoc signed; right-click → **Open**, or run `xattr -cr /Applications/FetchDrop.app`.
- **Diagnostics**: Warnings and errors are logged to `~/.fetchdrop_engine/fetchdrop.log` (only created when an issue occurs).

---

## Development & License

```bash
cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test --all-targets --locked
```

See [CONTRIBUTING.md](CONTRIBUTING.md), [CHANGELOG.md](CHANGELOG.md), and [LICENSE](LICENSE) (MIT).
