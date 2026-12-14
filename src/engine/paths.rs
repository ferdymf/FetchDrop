use std::fs;
use std::path::PathBuf;

pub const ENGINE_DIR_NAME: &str = ".fetchdrop_engine";
pub const MIN_YTDLP_SIZE_BYTES: u64 = 1_000_000;
pub const MIN_FFMPEG_SIZE_BYTES: u64 = 1_000_000;

#[derive(Debug, Clone, Copy)]
pub enum FfmpegArchive {
    WinZip(&'static str),
    LinuxTarXz(&'static str),
    MacDualZip {
        ffmpeg: &'static str,
        ffprobe: &'static str,
    },
}

#[derive(Debug, Clone, Copy)]
pub struct EngineDownloadSpec {
    pub ytdlp_url: &'static str,
    pub ffmpeg: FfmpegArchive,
}

pub fn dependency_dir() -> PathBuf {
    dirs::home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(ENGINE_DIR_NAME)
}

pub fn log_file() -> PathBuf {
    dependency_dir().join("fetchdrop.log")
}

pub fn lock_file() -> PathBuf {
    dependency_dir().join("fetchdrop.lock")
}

#[cfg(target_os = "linux")]
pub fn icon_png_file() -> PathBuf {
    dependency_dir().join("icon.png")
}

pub fn ytdlp_binary_name() -> &'static str {
    if cfg!(windows) {
        "yt-dlp.exe"
    } else {
        "yt-dlp"
    }
}

pub fn ffmpeg_binary_name() -> &'static str {
    if cfg!(windows) {
        "ffmpeg.exe"
    } else {
        "ffmpeg"
    }
}

pub fn ffprobe_binary_name() -> &'static str {
    if cfg!(windows) {
        "ffprobe.exe"
    } else {
        "ffprobe"
    }
}

pub fn ytdlp_bin() -> PathBuf {
    dependency_dir().join(ytdlp_binary_name())
}

pub fn local_ffmpeg_bin() -> PathBuf {
    dependency_dir().join(ffmpeg_binary_name())
}

pub fn local_ffprobe_bin() -> PathBuf {
    dependency_dir().join(ffprobe_binary_name())
}

pub fn has_valid_ytdlp() -> bool {
    fs::metadata(ytdlp_bin())
        .map(|m| m.is_file() && m.len() >= MIN_YTDLP_SIZE_BYTES)
        .unwrap_or(false)
}

pub fn system_has_ffmpeg() -> bool {
    which::which("ffmpeg").is_ok() && which::which("ffprobe").is_ok()
}

pub fn local_has_ffmpeg() -> bool {
    let has_ffmpeg = fs::metadata(local_ffmpeg_bin())
        .map(|m| m.is_file() && m.len() >= MIN_FFMPEG_SIZE_BYTES)
        .unwrap_or(false);
    let has_ffprobe = fs::metadata(local_ffprobe_bin())
        .map(|m| m.is_file() && m.len() >= MIN_FFMPEG_SIZE_BYTES)
        .unwrap_or(false);
    has_ffmpeg && has_ffprobe
}

pub fn engine_is_ready() -> bool {
    has_valid_ytdlp() && (system_has_ffmpeg() || local_has_ffmpeg())
}

pub fn ffmpeg_location() -> Option<PathBuf> {
    if system_has_ffmpeg() {
        None
    } else {
        Some(dependency_dir())
    }
}

#[cfg(target_os = "linux")]
pub fn ensure_cached_icon_png(png_bytes: &[u8]) {
    let dir = dependency_dir();
    if fs::create_dir_all(&dir).is_ok() {
        let target = icon_png_file();
        if !target.exists() {
            let _ = fs::write(target, png_bytes);
        }
    }
}

#[cfg(not(target_os = "linux"))]
pub fn ensure_cached_icon_png(_png_bytes: &[u8]) {}

pub fn engine_download_spec() -> Result<EngineDownloadSpec, String> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("windows", "aarch64") => Ok(EngineDownloadSpec {
            ytdlp_url: "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe",
            ffmpeg: FfmpegArchive::WinZip(
                "https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-winarm64-gpl.zip",
            ),
        }),
        ("windows", _) => Ok(EngineDownloadSpec {
            ytdlp_url: "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe",
            ffmpeg: FfmpegArchive::WinZip(
                "https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-win64-gpl.zip",
            ),
        }),
        ("linux", "aarch64") => Ok(EngineDownloadSpec {
            ytdlp_url: "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp_linux_aarch64",
            ffmpeg: FfmpegArchive::LinuxTarXz(
                "https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-linuxarm64-gpl.tar.xz",
            ),
        }),
        ("linux", "x86_64") => Ok(EngineDownloadSpec {
            ytdlp_url: "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp_linux",
            ffmpeg: FfmpegArchive::LinuxTarXz(
                "https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-linux64-gpl.tar.xz",
            ),
        }),
        ("macos", "aarch64") => Ok(EngineDownloadSpec {
            ytdlp_url: "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp_macos",
            ffmpeg: FfmpegArchive::MacDualZip {
                ffmpeg: "https://ffmpeg.martin-riedl.de/redirect/latest/macos/arm64/snapshot/ffmpeg.zip",
                ffprobe: "https://ffmpeg.martin-riedl.de/redirect/latest/macos/arm64/snapshot/ffprobe.zip",
            },
        }),
        ("macos", "x86_64") => Ok(EngineDownloadSpec {
            ytdlp_url: "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp_macos",
            ffmpeg: FfmpegArchive::MacDualZip {
                ffmpeg: "https://ffmpeg.martin-riedl.de/redirect/latest/macos/amd64/release/ffmpeg.zip",
                ffprobe: "https://ffmpeg.martin-riedl.de/redirect/latest/macos/amd64/release/ffprobe.zip",
            },
        }),
        (os, arch) => Err(format!(
            "Platform tidak didukung untuk unduh otomatis: {os}/{arch}"
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn current_platform_has_valid_download_spec() {
        let spec = engine_download_spec().expect("current OS/arch should be supported");
        assert!(spec.ytdlp_url.starts_with("https://"));
        match spec.ffmpeg {
            FfmpegArchive::WinZip(u) | FfmpegArchive::LinuxTarXz(u) => {
                assert!(u.starts_with("https://"));
            }
            FfmpegArchive::MacDualZip { ffmpeg, ffprobe } => {
                assert!(ffmpeg.starts_with("https://"));
                assert!(ffprobe.starts_with("https://"));
            }
        }
    }
}
