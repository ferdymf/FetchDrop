use serde_json::Value;
use std::collections::{BTreeSet, HashSet};
use std::process::Stdio;
use std::sync::LazyLock;
use std::time::Duration;
use tokio::process::Command;

use crate::core::format::{
    Platform, RES_MAP_LABELS, format_size, format_thousands, format_upload_date,
    is_pure_playlist_url, shorten_codec,
};
use crate::engine::paths::{ffmpeg_location, ytdlp_bin};
use crate::platform::process::configure_hidden_tokio;

static THUMB_CLIENT: LazyLock<Option<reqwest::Client>> = LazyLock::new(|| {
    reqwest::Client::builder()
        .user_agent("FetchDrop/2.0")
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(6))
        .build()
        .ok()
});

#[derive(Debug, Clone)]
pub struct ThumbnailPixels {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct MediaInfo {
    pub url: String,
    pub platform: Platform,
    pub title: String,
    pub channel: String,
    pub duration: String,
    pub upload_date: String,
    pub size_display: String,
    pub resolution: String,
    pub vcodec: String,
    pub acodec: String,
    pub asr: String,
    pub playlist_count: Option<u64>,
    pub available_resolutions: Vec<String>,
    pub thumbnail: Option<ThumbnailPixels>,
}

pub async fn fetch_media_info(url: String, platform: Platform) -> Result<MediaInfo, String> {
    let bin = ytdlp_bin();
    if !bin.exists() {
        return Err("File mesin yt-dlp tidak ditemukan.".to_string());
    }

    let mut cmd = Command::new(&bin);
    configure_hidden_tokio(&mut cmd);
    cmd.kill_on_drop(true)
        .env("PYTHONUTF8", "1")
        .env("PYTHONIOENCODING", "utf-8")
        .args([
            "-J",
            "--no-warnings",
            "--no-colors",
            "--socket-timeout",
            "15",
        ]);

    if is_pure_playlist_url(&url) {
        cmd.args(["--playlist-items", "1"]);
    } else {
        cmd.arg("--no-playlist");
    }

    if let Some(ff_loc) = ffmpeg_location() {
        cmd.arg("--ffmpeg-location").arg(ff_loc);
    }

    cmd.arg("--")
        .arg(&url)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let output = tokio::time::timeout(Duration::from_secs(30), cmd.output())
        .await
        .map_err(|_| "Waktu habis (timeout 30 detik). Periksa koneksi internet.".to_string())?
        .map_err(|e| {
            log::warn!("Gagal menjalankan yt-dlp -J: {e}");
            format!("Gagal menjalankan mesin pengunduh: {e}")
        })?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).to_lowercase();
        if stderr.contains("private") || stderr.contains("members only") {
            return Err("Video bersifat privat atau memerlukan akses khusus.".to_string());
        }
        if stderr.contains("not available") || stderr.contains("removed") {
            return Err("Video tidak ditemukan atau telah dihapus.".to_string());
        }
        if stderr.contains("geo") || stderr.contains("blocked") {
            return Err("Video diblokir di wilayah Anda.".to_string());
        }
        return Err("Gagal mengambil info: video tidak ditemukan atau diblokir.".to_string());
    }

    let root: Value = serde_json::from_slice(&output.stdout).map_err(|err| {
        log::warn!("yt-dlp -J JSON tidak valid: {err}");
        "Respons dari mesin tidak valid. Coba perbarui mesin.".to_string()
    })?;

    let mut info_ref = &root;
    let mut playlist_count: Option<u64> = None;

    if let Some(entries) = root.get("entries").and_then(Value::as_array) {
        playlist_count = root
            .get("playlist_count")
            .and_then(Value::as_u64)
            .or_else(|| root.get("entry_count").and_then(Value::as_u64));

        let valid_entries: Vec<&Value> = entries.iter().filter(|e| !e.is_null()).collect();
        if playlist_count.is_none() && !valid_entries.is_empty() {
            playlist_count = Some(valid_entries.len() as u64);
        }

        let Some(first) = valid_entries.first() else {
            return Err("Playlist kosong atau tidak dapat diakses.".to_string());
        };
        info_ref = first;
    }

    let size_bytes = info_ref
        .get("filesize")
        .and_then(Value::as_f64)
        .or_else(|| info_ref.get("filesize_approx").and_then(Value::as_f64))
        .unwrap_or(0.0);

    let available_resolutions = extract_available_resolutions(info_ref);
    let title = info_ref
        .get("title")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("Tidak diketahui")
        .to_string();

    let channel = info_ref
        .get("channel")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .or_else(|| {
            info_ref
                .get("uploader")
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
        })
        .unwrap_or("Tidak diketahui")
        .to_string();

    let duration = info_ref
        .get("duration_string")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(ToString::to_string)
        .or_else(|| {
            info_ref
                .get("duration")
                .and_then(Value::as_f64)
                .map(format_seconds_duration)
        })
        .unwrap_or_else(|| "Tidak diketahui".to_string());

    let upload_date = format_upload_date(info_ref.get("upload_date").and_then(Value::as_str));
    let acodec = shorten_codec(info_ref.get("acodec").and_then(Value::as_str), 10);
    let vcodec = shorten_codec(info_ref.get("vcodec").and_then(Value::as_str), 10);
    let resolution = info_ref
        .get("resolution")
        .and_then(Value::as_str)
        .unwrap_or("Tidak diketahui")
        .to_string();

    let asr = info_ref
        .get("asr")
        .and_then(|v| v.as_u64().or_else(|| v.as_f64().map(|f| f.round() as u64)))
        .map(format_thousands)
        .unwrap_or_else(|| "Tidak diketahui".to_string());

    let thumbnail_url = pick_thumbnail_url(info_ref);
    let thumbnail = match thumbnail_url {
        Some(thumb_url) => fetch_thumbnail_pixels(&thumb_url).await,
        None => None,
    };

    Ok(MediaInfo {
        url,
        platform,
        title,
        channel,
        duration,
        upload_date,
        size_display: format_size(size_bytes),
        resolution,
        vcodec,
        acodec,
        asr,
        playlist_count,
        available_resolutions,
        thumbnail,
    })
}

fn extract_available_resolutions(info: &Value) -> Vec<String> {
    let mut available = vec!["Best".to_string()];
    let mut heights = BTreeSet::new();

    if let Some(formats) = info.get("formats").and_then(Value::as_array) {
        for fmt in formats {
            let Some(height) = fmt.get("height").and_then(Value::as_u64) else {
                continue;
            };
            let vcodec = fmt.get("vcodec").and_then(Value::as_str).unwrap_or("none");
            if vcodec.is_empty() || vcodec.eq_ignore_ascii_case("none") {
                continue;
            }
            let note = fmt
                .get("format_note")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_lowercase();
            if note.contains("storyboard") {
                continue;
            }
            // Match yt-dlp `res` semantics: use the shorter edge for vertical videos.
            let width = fmt.get("width").and_then(Value::as_u64).unwrap_or(0);
            let effective = if width > 0 { height.min(width) } else { height };
            heights.insert(effective as u32);
        }
    }

    let mut added = HashSet::new();
    for height in heights.into_iter().rev() {
        for &(threshold, label) in RES_MAP_LABELS {
            if height >= threshold && added.insert(label) {
                available.push(label.to_string());
                break;
            }
        }
    }

    available
}

fn pick_thumbnail_url(info: &Value) -> Option<String> {
    if let Some(thumbs) = info.get("thumbnails").and_then(Value::as_array) {
        // Prefer a crisp medium-width thumbnail (~320-640px) for fast download
        let mut best: Option<(&str, i64)> = None;
        for t in thumbs {
            let Some(url) = t.get("url").and_then(Value::as_str) else {
                continue;
            };
            if !url.starts_with("http") {
                continue;
            }
            let width = t.get("width").and_then(Value::as_i64).unwrap_or(0);
            let score = if (300..=720).contains(&width) {
                1000 - (width - 480).abs()
            } else if width > 720 {
                500 - (width - 720).min(450)
            } else {
                width
            };
            if best.is_none_or(|(_, s)| score > s) {
                best = Some((url, score));
            }
        }
        if let Some((url, _)) = best {
            return Some(url.to_string());
        }
    }

    info.get("thumbnail")
        .and_then(Value::as_str)
        .filter(|s| s.starts_with("http"))
        .map(ToString::to_string)
}

async fn fetch_thumbnail_pixels(url: &str) -> Option<ThumbnailPixels> {
    let client = THUMB_CLIENT.as_ref()?;

    let resp = client.get(url).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }

    let bytes = resp.bytes().await.ok()?;
    if bytes.is_empty() || bytes.len() > 8 * 1024 * 1024 {
        return None;
    }

    tokio::task::spawn_blocking(move || {
        let img = image::load_from_memory(&bytes).ok()?;
        let resized = img.thumbnail(360, 220);
        let rgba = resized.to_rgba8();
        let (width, height) = rgba.dimensions();
        Some(ThumbnailPixels {
            width,
            height,
            rgba: rgba.into_raw(),
        })
    })
    .await
    .ok()
    .flatten()
}

fn format_seconds_duration(seconds: f64) -> String {
    let total = seconds.round().max(0.0) as u64;
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_storyboards_and_maps_resolutions() {
        let sample = serde_json::json!({
            "formats": [
                { "height": 2160, "vcodec": "vp9", "format_note": "2160p60" },
                { "height": 1080, "vcodec": "avc1", "format_note": "1080p" },
                { "height": 720, "vcodec": "avc1", "format_note": "storyboard" },
                { "height": 480, "vcodec": "none", "format_note": "audio only" },
                { "height": 360, "vcodec": "avc1", "format_note": "360p" }
            ]
        });

        let res = extract_available_resolutions(&sample);
        assert_eq!(res, vec!["Best", "4K (2160p)", "1080p", "360p"]);
    }

    #[test]
    fn maps_vertical_video_resolutions_by_shorter_edge() {
        let sample = serde_json::json!({
            "formats": [
                { "width": 1080, "height": 1920, "vcodec": "avc1", "format_note": "1080p" },
                { "width": 720, "height": 1280, "vcodec": "avc1", "format_note": "720p" }
            ]
        });

        let res = extract_available_resolutions(&sample);
        assert_eq!(res, vec!["Best", "1080p", "720p"]);
    }
}
