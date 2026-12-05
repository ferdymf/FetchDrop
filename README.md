<div align="center">

# ⚡ FetchDrop

**Universal desktop media downloader & MP3 extractor for Windows.**

[![Python](https://img.shields.io/badge/Python-3.12%2B-blue.svg)](https://www.python.org/)
[![UI: CustomTkinter](https://img.shields.io/badge/UI-CustomTkinter-green.svg)](https://github.com/TomSchimansky/CustomTkinter)
[![Engine: yt-dlp + FFmpeg](https://img.shields.io/badge/Engine-yt--dlp%20%2B%20FFmpeg-red.svg)](https://github.com/yt-dlp/yt-dlp)
[![Platform](https://img.shields.io/badge/Platform-Windows%2010%2F11-lightgrey.svg)](https://www.microsoft.com/windows)
[![License: MIT](https://img.shields.io/badge/License-MIT-white.svg)](LICENSE)

*Built with Python, CustomTkinter, and a decoupled `yt-dlp` + `FFmpeg` engine — compiled to a single lightweight Windows executable with Nuitka.*

</div>

---

## Preview

<p align="center">
  <img src="preview.PNG" alt="FetchDrop dark mode desktop GUI preview" width="100%" />
</p>

> Clean dark-mode desktop interface with smooth eased animations, real-time progress tracking, and instant media analysis.

---

## Features

- **Decoupled Auto-Managed Engine**: Keeps the `.exe` lightweight by automatically downloading `yt-dlp.exe` and `FFmpeg` into `~/.fetchdrop_engine` on first run, with a one-click engine updater in the sidebar.
- **Multi-Platform Media Support**: Download videos, shorts, reels, playlists, and music from **YouTube**, **TikTok**, **Instagram**, and **X / Twitter**.
- **Smart Resolution Picker**: Anti-storyboard filter detects real available streams (up to 4K 2160p) and lets you choose output container (`Original`, `MP4`, or `MKV`).
- **MP3 Audio Extractor**: Converts media to clean CBR MP3 (`320 kbps`, `192 kbps`, or `128 kbps`) with embedded metadata and cover art.
- **Responsive Threaded UI & Smooth Animations**: Non-blocking multi-threaded downloads with eased sidebar color sweeps, animated progress bar, and fade-in media info cards.
- **Auto Clipboard Detection**: Automatically checks for supported URLs when the window gains focus and starts analyzing media without manual pasting.
- **Native Windows Toast Notifications**: Sends PowerShell WinRT desktop notifications when downloads finish (Base64-encoded for special-character safety).
- **Persistent Config & Download Counter**: Remembers output folder, last quality, container, sidebar mode, and lifetime download count across sessions via atomic config saves.
- **Single-Instance Lock & Clean Error Recovery**: Enforces single-instance execution via `msvcrt` file lock, gracefully terminates cancelled jobs (`taskkill`), cleans up `.part`/`.ytdl`/`.temp`/`.fNNN.*` leftovers with retry backoff, and writes rotating logs (`256 KB`, 2 backups).

---

## Supported Platforms

| Platform | Supported Media |
|---|---|
| **YouTube** | Videos, Shorts, Playlists, YouTube Music, Live |
| **TikTok** | Videos, Slideshows |
| **Instagram** | Reels, Posts, TV |
| **X / Twitter** | Videos, GIFs |

---

## Prerequisites (Building from Source)

- **Windows 10 / 11**
- **Python 3.12+** (uses PEP 695 `type` alias syntax)
- **C compiler** (MinGW-w64 or MSVC — Nuitka can download MinGW-w64 automatically on first build)
- **Internet connection** (for first-run `yt-dlp` + `FFmpeg` engine setup)

---

## Installation & Build

### 1. Clone the repository
```bash
git clone https://github.com/ferdymf/FetchDrop.git
cd FetchDrop
```

### 2. Create a virtual environment & install dependencies
```bash
python -m venv env
env\Scripts\activate
pip install -r requirements.txt
```

### 3. Run from source
```bash
python fetchdrop.py
```

### 4. Compile standalone `.exe` with Nuitka
```bash
python -m nuitka --clean-cache=all --standalone --onefile \
  --windows-console-mode=disable \
  --windows-icon-from-ico=icon.ico \
  --include-data-files=icon.ico=icon.ico \
  --enable-plugin=tk-inter \
  --include-package-data=customtkinter \
  --company-name="FetchDrop" \
  --product-name="FetchDrop" \
  --product-version="1.0.0.0" \
  --file-description="FetchDrop - Social Media Downloader" \
  --copyright="FetchDrop" \
  --output-filename=FetchDrop.exe \
  --assume-yes-for-downloads fetchdrop.py
```

The single-line build command is also saved in [`Build Command.txt`](Build%20Command.txt). Output is generated as `FetchDrop.exe` in the project directory.

<details>
<summary>Nuitka build flags & dependencies explained</summary>

- `Pillow` & `darkdetect` — runtime dependencies required by `customtkinter`.
- `zstandard` — enables Nuitka `--onefile` compression.
- `ordered-set` — speeds up Nuitka compilation significantly.
- `--windows-console-mode=disable` — hides the background console window.
- `--include-data-files=icon.ico=icon.ico` & `--include-package-data=customtkinter` — bundles the window icon and CustomTkinter theme assets inside the onefile binary.
- `--company-name` / `--product-name` / `--product-version` — populates Windows executable file properties metadata.

</details>

---

## Usage

1. Launch `FetchDrop.exe` (first run automatically sets up `yt-dlp` and `FFmpeg` in `~/.fetchdrop_engine`).
2. Select **Video Downloader** or **Audio MP3 Extractor** in the left sidebar.
3. Paste a supported media URL (or simply copy it in your browser and focus the FetchDrop window for automatic detection).
4. Pick your desired resolution + container (Video mode) or bitrate (Audio mode).
5. Click **Download** — completed files are saved to your configured folder (default: `~/Downloads`) and trigger a Windows toast notification.

---

## Project Structure

```text
FetchDrop/
├── fetchdrop.py        # Main application source code (UI, engine manager, downloader)
├── icon.ico            # Application & executable icon
├── requirements.txt    # Pinned Python & Nuitka dependencies
├── Build Command.txt   # Saved Nuitka onefile compilation command
├── preview.PNG         # Desktop GUI screenshot
├── LICENSE             # MIT License
└── README.md           # Documentation
```

---

## Troubleshooting & FAQ

- **Do I need to install `yt-dlp` or `FFmpeg` manually?** No — FetchDrop downloads both automatically to `~/.fetchdrop_engine` on first launch.
- **Downloads fail on newer videos?** Click **Update Engine** in the sidebar to pull the latest `yt-dlp` release.
- **Windows Defender flags the compiled `.exe`?** Nuitka compiles Python to native C and reduces false positives compared to PyInstaller, though unsigned binaries may still trigger Defender; add an exclusion or run directly via `python fetchdrop.py`.
- **Why Python 3.12+?** The codebase uses Python 3.12 `type` alias statements (`type JsonDict = dict[str, Any]`).

---

## License

Licensed under the [MIT License](LICENSE).
