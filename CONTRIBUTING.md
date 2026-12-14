# Contributing to FetchDrop

Contributions, bug reports, and feature ideas are welcome!

## Development Setup

1. Install the latest stable Rust toolchain (`1.92+`, Edition 2024) along with `rustfmt` and `clippy`.
2. On Linux, install the windowing and font development libraries listed in [`README.md`](README.md#download).
3. Clone and test locally:
   ```bash
   git clone https://github.com/ferdymf/FetchDrop.git
   cd FetchDrop
   cargo test --all-targets
   ```

## Before Opening a Pull Request

Please make sure all checks pass cleanly:

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets --locked
```

## Guidelines

- Keep the UI minimalist (Obsidian + Crimson aesthetic) and preserve the stateless portable workflow (no saved URL history or local config bloat).
- Avoid blocking the `iced` UI thread — offload network I/O, image decoding, and `yt-dlp`/`FFmpeg` subprocesses to async `tokio` tasks.
- Keep Windows, Linux, and macOS compatibility intact when touching platform code, and add unit tests for bug fixes or parser changes whenever practical.
