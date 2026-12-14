use serde_json::Value;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::process::Stdio;
use std::sync::LazyLock;
use std::time::Duration;
use tokio::process::Command;

use crate::core::format::{
    Platform, RES_MAP_LABELS, audio_bitrate_kbps, format_size, format_thousands,
    format_upload_date, is_pure_playlist_url, shorten_codec, video_target_height,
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoVariantInfo {
    pub size_display: String,
    pub resolution: String,
    pub vcodec: String,
    pub acodec: String,
}

#[derive(Debug, Clone)]
pub struct VideoVariantSet {
    pub best: VideoVariantInfo,
    pub by_quality: HashMap<String, VideoVariantInfo>,
}

#[derive(Debug, Clone)]
pub struct MediaInfo {
    pub url: String,
    pub platform: Platform,
    pub title: String,
    pub channel: String,
    pub duration: String,
    pub duration_secs: Option<f64>,
    pub upload_date: String,
    pub size_display: String,
    pub acodec: String,
    pub asr: String,
    pub playlist_count: Option<u64>,
    pub available_resolutions: Vec<String>,
    pub video_default: VideoVariantSet,
    pub video_mp4: VideoVariantSet,
    pub thumbnail: Option<ThumbnailPixels>,
}

impl MediaInfo {
    pub fn video_variant(&self, quality: &str, container: &str) -> &VideoVariantInfo {
        let set = if container == "MP4" {
            &self.video_mp4
        } else {
            &self.video_default
        };
        set.by_quality.get(quality).unwrap_or(&set.best)
    }

    pub fn audio_size_display(&self, bitrate: &str) -> String {
        if let Some(dur) = self.duration_secs {
            let bytes = audio_bitrate_kbps(bitrate) * 125.0 * dur;
            let formatted = format_size(bytes);
            if formatted != "N/A" {
                return format!("~{formatted}");
            }
        }
        self.size_display.clone()
    }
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

    let extracted = extract_video_variants(info_ref);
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
        duration_secs: extracted.duration_secs,
        upload_date,
        size_display: extracted.audio_size_display,
        acodec,
        asr,
        playlist_count,
        available_resolutions: extracted.available_resolutions,
        video_default: extracted.video_default,
        video_mp4: extracted.video_mp4,
        thumbnail,
    })
}

#[derive(Debug, Clone, Copy)]
struct FormatSize {
    bytes: f64,
    approx: bool,
}

#[derive(Debug, Clone)]
struct ParsedFormat {
    index: usize,
    width: Option<u64>,
    height: Option<u64>,
    resolution: Option<String>,
    vcodec: String,
    acodec: String,
    has_video: bool,
    is_video_only: bool,
    is_audio_only: bool,
    has_explicit_acodec: bool,
    size: Option<FormatSize>,
}

impl ParsedFormat {
    fn effective_res(&self) -> Option<u32> {
        // Match yt-dlp `res` semantics: use the shorter edge for vertical videos.
        match (self.width, self.height) {
            (Some(w), Some(h)) => Some(w.min(h) as u32),
            (None, Some(h)) => Some(h as u32),
            _ => None,
        }
    }

    fn resolution_label(&self) -> Option<String> {
        if let (Some(w), Some(h)) = (self.width, self.height) {
            Some(format!("{w}x{h}"))
        } else if let Some(res) = &self.resolution {
            Some(res.clone())
        } else {
            self.height.map(|h| format!("{h}p"))
        }
    }

    fn vcodec_h264_rank(&self) -> u8 {
        let lower = self.vcodec.to_ascii_lowercase();
        if lower.starts_with("avc") || lower.contains("h264") || lower.contains("x264") {
            3
        } else if lower.starts_with("vp9")
            || lower.starts_with("vp09")
            || lower.starts_with("hev")
            || lower.starts_with("hvc")
            || lower.contains("h265")
            || lower.starts_with("vp8")
        {
            2
        } else if self.vcodec != "N/A" {
            1
        } else {
            0
        }
    }

    fn acodec_m4a_rank(&self) -> u8 {
        let lower = self.acodec.to_ascii_lowercase();
        if lower.starts_with("mp4a") || lower.starts_with("aac") || lower.starts_with("m4a") {
            2
        } else if self.acodec != "N/A" {
            1
        } else {
            0
        }
    }
}

fn positive_f64(value: Option<&Value>) -> Option<f64> {
    value
        .and_then(Value::as_f64)
        .filter(|v| v.is_finite() && *v > 0.0)
}

fn estimate_format_size(
    fmt: &Value,
    duration_secs: Option<f64>,
    is_audio_only: bool,
    is_video_only: bool,
) -> Option<FormatSize> {
    if let Some(bytes) = positive_f64(fmt.get("filesize")) {
        return Some(FormatSize {
            bytes,
            approx: false,
        });
    }
    if let Some(bytes) = positive_f64(fmt.get("filesize_approx")) {
        return Some(FormatSize {
            bytes,
            approx: true,
        });
    }

    let dur = duration_secs?;
    // Match yt-dlp `calc_filesize`: kbps * 1000 / 8 * seconds.
    let bitrate_kbps = if is_video_only {
        positive_f64(fmt.get("vbr")).or_else(|| positive_f64(fmt.get("tbr")))
    } else if is_audio_only {
        positive_f64(fmt.get("abr")).or_else(|| positive_f64(fmt.get("tbr")))
    } else {
        positive_f64(fmt.get("tbr")).or_else(|| {
            let vbr = positive_f64(fmt.get("vbr")).unwrap_or(0.0);
            let abr = positive_f64(fmt.get("abr")).unwrap_or(0.0);
            let sum = vbr + abr;
            (sum > 0.0).then_some(sum)
        })
    }?;

    let bytes = bitrate_kbps * 125.0 * dur;
    (bytes.is_finite() && bytes > 0.0).then_some(FormatSize {
        bytes,
        approx: true,
    })
}

fn parse_format(index: usize, fmt: &Value, duration_secs: Option<f64>) -> Option<ParsedFormat> {
    if fmt.get("has_drm").and_then(Value::as_bool) == Some(true) {
        return None;
    }
    let note = fmt.get("format_note").and_then(Value::as_str).unwrap_or("");
    if note.to_ascii_lowercase().contains("storyboard") {
        return None;
    }
    if fmt
        .get("ext")
        .and_then(Value::as_str)
        .is_some_and(|ext| ext.eq_ignore_ascii_case("mhtml"))
    {
        return None;
    }

    let width = fmt.get("width").and_then(Value::as_u64).filter(|&w| w > 0);
    let height = fmt.get("height").and_then(Value::as_u64).filter(|&h| h > 0);

    let vcodec_raw = fmt.get("vcodec").and_then(Value::as_str).map(str::trim);
    let acodec_raw = fmt.get("acodec").and_then(Value::as_str).map(str::trim);
    let is_vcodec_none = vcodec_raw.is_some_and(|s| s.eq_ignore_ascii_case("none"));
    let is_acodec_none = acodec_raw.is_some_and(|s| s.eq_ignore_ascii_case("none"));
    let has_explicit_vcodec =
        vcodec_raw.is_some_and(|s| !s.is_empty() && !s.eq_ignore_ascii_case("none"));
    let has_explicit_acodec =
        acodec_raw.is_some_and(|s| !s.is_empty() && !s.eq_ignore_ascii_case("none"));

    let has_video =
        has_explicit_vcodec || (!is_vcodec_none && (height.is_some() || width.is_some()));
    let is_video_only = has_video && is_acodec_none;
    let is_audio_only = is_vcodec_none && !is_acodec_none;

    if !has_video && !is_audio_only {
        return None;
    }

    let resolution = fmt
        .get("resolution")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("audio only"))
        .map(ToString::to_string);

    let size = estimate_format_size(fmt, duration_secs, is_audio_only, is_video_only);

    Some(ParsedFormat {
        index,
        width,
        height,
        resolution,
        vcodec: shorten_codec(vcodec_raw, 10),
        acodec: shorten_codec(acodec_raw, 10),
        has_video,
        is_video_only,
        is_audio_only,
        has_explicit_acodec,
        size,
    })
}

fn format_estimated_size(size: Option<FormatSize>) -> String {
    let Some(sz) = size else {
        return "N/A".to_string();
    };
    let formatted = format_size(sz.bytes);
    if sz.approx && formatted != "N/A" {
        format!("~{formatted}")
    } else {
        formatted
    }
}

fn combine_video_and_audio(
    video: &ParsedFormat,
    audio: Option<&ParsedFormat>,
    fallback_size: Option<FormatSize>,
) -> VideoVariantInfo {
    let combined_size = match (video.size, audio.and_then(|a| a.size)) {
        (Some(v), Some(a)) => Some(FormatSize {
            bytes: v.bytes + a.bytes,
            approx: v.approx || a.approx,
        }),
        (Some(v), None) if audio.is_some() => Some(FormatSize {
            bytes: v.bytes,
            approx: true,
        }),
        (Some(v), None) => Some(v),
        (None, _) => fallback_size,
    };

    let acodec = match audio {
        Some(a) if a.acodec != "N/A" => a.acodec.clone(),
        _ => video.acodec.clone(),
    };

    VideoVariantInfo {
        size_display: format_estimated_size(combined_size),
        resolution: video
            .resolution_label()
            .unwrap_or_else(|| "Tidak diketahui".to_string()),
        vcodec: video.vcodec.clone(),
        acodec,
    }
}

fn select_best_audio<'a>(
    requested_formats: &'a [ParsedFormat],
    all_formats: &'a [ParsedFormat],
) -> Option<&'a ParsedFormat> {
    if let Some(req_audio) = requested_formats.iter().rev().find(|f| f.is_audio_only) {
        return Some(req_audio);
    }

    // `formats` is sorted ascending by yt-dlp; prefer explicit codec + known size, then latest entry.
    all_formats
        .iter()
        .filter(|f| f.is_audio_only)
        .max_by_key(|f| (f.has_explicit_acodec, f.size.is_some(), f.index))
}

fn select_best_audio_mp4(all_formats: &[ParsedFormat]) -> Option<&ParsedFormat> {
    all_formats
        .iter()
        .filter(|f| f.is_audio_only)
        .max_by_key(|f| {
            (
                f.acodec_m4a_rank(),
                f.has_explicit_acodec,
                f.size.is_some(),
                f.index,
            )
        })
}

fn select_video_for_height(
    video_formats: &[ParsedFormat],
    target_height: u32,
) -> Option<&ParsedFormat> {
    // Match yt-dlp `-S res:H`: prefer res <= H (closest below), then res > H (closest above),
    // tie-breaking by the latest entry in yt-dlp's already-sorted `formats` list.
    video_formats
        .iter()
        .max_by_key(|fmt| match fmt.effective_res() {
            Some(r) if r <= target_height => (2u8, r as i64, fmt.index),
            Some(r) => (1u8, -(r as i64), fmt.index),
            None => (0u8, 0, fmt.index),
        })
}

fn select_video_best_mp4(video_formats: &[ParsedFormat]) -> Option<&ParsedFormat> {
    // Match yt-dlp `-S vcodec:h264,res,acodec:m4a`.
    video_formats.iter().max_by_key(|fmt| {
        let combined_audio_rank = if fmt.is_video_only {
            0
        } else {
            fmt.acodec_m4a_rank()
        };
        (
            fmt.vcodec_h264_rank(),
            fmt.effective_res().unwrap_or(0),
            combined_audio_rank,
            fmt.index,
        )
    })
}

fn select_video_for_height_mp4(
    video_formats: &[ParsedFormat],
    target_height: u32,
) -> Option<&ParsedFormat> {
    // Match yt-dlp `-S res:H,vcodec:h264,acodec:m4a`.
    video_formats.iter().max_by_key(|fmt| {
        let (res_group, res_score) = match fmt.effective_res() {
            Some(r) if r <= target_height => (2u8, r as i64),
            Some(r) => (1u8, -(r as i64)),
            None => (0u8, 0),
        };
        let combined_audio_rank = if fmt.is_video_only {
            0
        } else {
            fmt.acodec_m4a_rank()
        };
        (
            res_group,
            res_score,
            fmt.vcodec_h264_rank(),
            combined_audio_rank,
            fmt.index,
        )
    })
}

struct ExtractedVariants {
    duration_secs: Option<f64>,
    available_resolutions: Vec<String>,
    video_default: VideoVariantSet,
    video_mp4: VideoVariantSet,
    audio_size_display: String,
}

fn extract_video_variants(info: &Value) -> ExtractedVariants {
    let duration_secs = positive_f64(info.get("duration"));

    let parse_list = |key: &str| -> Vec<ParsedFormat> {
        info.get(key)
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .enumerate()
                    .filter_map(|(idx, fmt)| parse_format(idx, fmt, duration_secs))
                    .collect()
            })
            .unwrap_or_default()
    };
    let all_formats = parse_list("formats");
    let requested_formats = parse_list("requested_formats");

    let video_formats: Vec<ParsedFormat> = all_formats
        .iter()
        .filter(|f| f.has_video)
        .cloned()
        .collect();

    let mut available_resolutions = vec!["Best".to_string()];
    let mut heights = BTreeSet::new();
    for fmt in &video_formats {
        if let Some(effective) = fmt.effective_res() {
            heights.insert(effective);
        }
    }
    let mut added = HashSet::new();
    for height in heights.into_iter().rev() {
        for &(threshold, label) in RES_MAP_LABELS {
            if height >= threshold && added.insert(label) {
                available_resolutions.push(label.to_string());
                break;
            }
        }
    }

    let best_audio = select_best_audio(&requested_formats, &all_formats);
    let best_audio_mp4 = select_best_audio_mp4(&all_formats).or(best_audio);
    let root_size = estimate_format_size(info, duration_secs, false, false);
    let root_resolution = info
        .get("resolution")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .unwrap_or_else(|| "Tidak diketahui".to_string());
    let root_vcodec = shorten_codec(info.get("vcodec").and_then(Value::as_str), 10);
    let root_acodec = shorten_codec(info.get("acodec").and_then(Value::as_str), 10);

    let best_video = if let Some(req_video) = requested_formats.iter().find(|f| f.has_video) {
        let req_audio = requested_formats.iter().rev().find(|f| f.is_audio_only);
        let pair_audio = if req_video.is_video_only || req_audio.is_some() {
            req_audio.or(best_audio)
        } else {
            None
        };
        combine_video_and_audio(req_video, pair_audio, root_size)
    } else if root_size.is_some() {
        let fallback_video = video_formats.last();
        VideoVariantInfo {
            size_display: format_estimated_size(root_size),
            resolution: if root_resolution != "Tidak diketahui" {
                root_resolution
            } else {
                fallback_video
                    .and_then(ParsedFormat::resolution_label)
                    .unwrap_or(root_resolution)
            },
            vcodec: if root_vcodec != "N/A" {
                root_vcodec
            } else {
                fallback_video
                    .map(|f| f.vcodec.clone())
                    .unwrap_or(root_vcodec)
            },
            acodec: if root_acodec != "N/A" {
                root_acodec
            } else {
                fallback_video
                    .map(|f| f.acodec.clone())
                    .unwrap_or(root_acodec)
            },
        }
    } else if let Some(top_video) = video_formats.last() {
        let pair_audio = top_video.is_video_only.then_some(best_audio).flatten();
        combine_video_and_audio(top_video, pair_audio, None)
    } else {
        VideoVariantInfo {
            size_display: "N/A".to_string(),
            resolution: root_resolution,
            vcodec: root_vcodec,
            acodec: root_acodec,
        }
    };

    let mut default_by_quality = HashMap::new();
    for label in &available_resolutions {
        let Some(target) = video_target_height(label) else {
            continue;
        };
        if let Some(selected) = select_video_for_height(&video_formats, target) {
            let pair_audio = selected.is_video_only.then_some(best_audio).flatten();
            default_by_quality.insert(
                label.clone(),
                combine_video_and_audio(selected, pair_audio, None),
            );
        }
    }

    let video_default = VideoVariantSet {
        best: best_video,
        by_quality: default_by_quality,
    };

    let video_mp4 = if video_formats.is_empty() {
        video_default.clone()
    } else {
        let best_mp4 = select_video_best_mp4(&video_formats)
            .map(|selected| {
                let pair_audio = selected.is_video_only.then_some(best_audio_mp4).flatten();
                combine_video_and_audio(selected, pair_audio, None)
            })
            .unwrap_or_else(|| video_default.best.clone());

        let mut mp4_by_quality = HashMap::new();
        for label in &available_resolutions {
            let Some(target) = video_target_height(label) else {
                continue;
            };
            if let Some(selected) = select_video_for_height_mp4(&video_formats, target) {
                let pair_audio = selected.is_video_only.then_some(best_audio_mp4).flatten();
                mp4_by_quality.insert(
                    label.clone(),
                    combine_video_and_audio(selected, pair_audio, None),
                );
            }
        }

        VideoVariantSet {
            best: best_mp4,
            by_quality: mp4_by_quality,
        }
    };

    let audio_size_display = best_audio
        .and_then(|a| a.size)
        .map(|s| format_estimated_size(Some(s)))
        .unwrap_or_else(|| video_default.best.size_display.clone());

    ExtractedVariants {
        duration_secs,
        available_resolutions,
        video_default,
        video_mp4,
        audio_size_display,
    }
}

#[cfg(test)]
fn extract_available_resolutions(info: &Value) -> Vec<String> {
    extract_video_variants(info).available_resolutions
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

    #[test]
    fn estimates_dash_video_plus_audio_sizes_per_resolution() {
        let sample = serde_json::json!({
            "duration": 635,
            "requested_formats": [
                {
                    "format_id": "401",
                    "width": 3840,
                    "height": 2160,
                    "vcodec": "av01.0.13M.08",
                    "acodec": "none",
                    "filesize": 701_544_095
                },
                {
                    "format_id": "258",
                    "vcodec": "none",
                    "acodec": "mp4a.40.2",
                    "filesize": 30_767_611
                }
            ],
            "formats": [
                { "format_id": "234", "vcodec": "none", "acodec": null },
                { "format_id": "251", "vcodec": "none", "acodec": "opus", "filesize": 10_206_682 },
                { "format_id": "258", "vcodec": "none", "acodec": "mp4a.40.2", "filesize": 30_767_611 },
                { "format_id": "773", "ext": "m4a", "vcodec": null, "acodec": null, "filesize": 26_687_260 },
                {
                    "format_id": "18",
                    "width": 640,
                    "height": 360,
                    "vcodec": "avc1.42001E",
                    "acodec": "mp4a.40.2",
                    "filesize_approx": 30_076_497
                },
                {
                    "format_id": "396",
                    "width": 640,
                    "height": 360,
                    "vcodec": "av01.0.01M.08",
                    "acodec": "none",
                    "filesize": 15_379_821
                },
                {
                    "format_id": "298",
                    "width": 1280,
                    "height": 720,
                    "vcodec": "avc1.4D4020",
                    "acodec": "none",
                    "filesize": 159_981_757
                },
                {
                    "format_id": "398",
                    "width": 1280,
                    "height": 720,
                    "vcodec": "av01.0.08M.08",
                    "acodec": "none",
                    "filesize": 69_635_267
                },
                {
                    "format_id": "299",
                    "width": 1920,
                    "height": 1080,
                    "vcodec": "avc1.64002A",
                    "acodec": "none",
                    "filesize": 282_209_171
                },
                {
                    "format_id": "399",
                    "width": 1920,
                    "height": 1080,
                    "vcodec": "av01.0.09M.08",
                    "acodec": "none",
                    "filesize": 135_906_768
                },
                {
                    "format_id": "315",
                    "width": 3840,
                    "height": 2160,
                    "vcodec": "vp9",
                    "acodec": "none",
                    "filesize": 1_468_852_876
                },
                {
                    "format_id": "401",
                    "width": 3840,
                    "height": 2160,
                    "vcodec": "av01.0.13M.08",
                    "acodec": "none",
                    "filesize": 701_544_095
                }
            ]
        });

        let extracted = extract_video_variants(&sample);
        assert_eq!(
            extracted.available_resolutions,
            vec!["Best", "4K (2160p)", "1080p", "720p", "360p"]
        );

        // Default ("Format Asli" / "MKV")
        assert_eq!(extracted.video_default.best.size_display, "698.4 MB");
        assert_eq!(extracted.video_default.best.resolution, "3840x2160");
        assert_eq!(extracted.video_default.best.vcodec, "av01");
        assert_eq!(extracted.video_default.best.acodec, "mp4a");

        let v1080 = extracted.video_default.by_quality.get("1080p").unwrap();
        assert_eq!(v1080.size_display, "159.0 MB");
        assert_eq!(v1080.resolution, "1920x1080");
        assert_eq!(v1080.vcodec, "av01");

        let v720 = extracted.video_default.by_quality.get("720p").unwrap();
        assert_eq!(v720.size_display, "95.8 MB");
        assert_eq!(v720.vcodec, "av01");

        // MP4 compatible ("MP4" -> H.264 / AAC preference)
        assert_eq!(extracted.video_mp4.best.size_display, "298.5 MB");
        assert_eq!(extracted.video_mp4.best.resolution, "1920x1080");
        assert_eq!(extracted.video_mp4.best.vcodec, "avc1");
        assert_eq!(extracted.video_mp4.best.acodec, "mp4a");

        let mp4_720 = extracted.video_mp4.by_quality.get("720p").unwrap();
        assert_eq!(mp4_720.size_display, "181.9 MB");
        assert_eq!(mp4_720.vcodec, "avc1");

        let mp4_360 = extracted.video_mp4.by_quality.get("360p").unwrap();
        assert_eq!(mp4_360.size_display, "~28.7 MB");
        assert_eq!(mp4_360.vcodec, "avc1");
        assert_eq!(mp4_360.acodec, "mp4a");

        let mp4_4k = extracted.video_mp4.by_quality.get("4K (2160p)").unwrap();
        assert_eq!(mp4_4k.size_display, "1.4 GB");
        assert_eq!(mp4_4k.vcodec, "vp9");

        assert_eq!(extracted.audio_size_display, "29.3 MB");

        // Dynamic MP3 size estimate based on selected bitrate
        let info = MediaInfo {
            url: "https://youtu.be/aqz-KE-bpKQ".to_string(),
            platform: Platform::YouTube,
            title: "Big Buck Bunny".to_string(),
            channel: "Blender".to_string(),
            duration: "10:35".to_string(),
            duration_secs: extracted.duration_secs,
            upload_date: "2014-11-10".to_string(),
            size_display: extracted.audio_size_display,
            acodec: "mp4a".to_string(),
            asr: "48,000".to_string(),
            playlist_count: None,
            available_resolutions: extracted.available_resolutions,
            video_default: extracted.video_default,
            video_mp4: extracted.video_mp4,
            thumbnail: None,
        };
        assert_eq!(info.audio_size_display("320 kbps"), "~24.2 MB");
        assert_eq!(info.audio_size_display("192 kbps"), "~14.5 MB");
        assert_eq!(info.audio_size_display("128 kbps"), "~9.7 MB");
        assert_eq!(info.video_variant("Best", "MP4").vcodec, "avc1");
        assert_eq!(info.video_variant("Best", "Format Asli").vcodec, "av01");
    }

    #[test]
    fn falls_back_to_bitrate_duration_and_avoids_double_counting_combined_streams() {
        let hls_sample = serde_json::json!({
            "duration": 120.0,
            "formats": [
                { "vcodec": "none", "acodec": "mp4a.40.2", "abr": 128.0 },
                { "width": 1280, "height": 720, "vcodec": "avc1", "acodec": "none", "vbr": 2000.0 },
                { "width": 1920, "height": 1080, "vcodec": "avc1", "acodec": "none", "tbr": 4000.0 }
            ]
        });
        let hls = extract_video_variants(&hls_sample);
        // 4000 + 128 = 4128 kbps * 125 * 120 = 61,920,000 B => ~59.1 MB
        assert_eq!(hls.video_default.best.size_display, "~59.1 MB");
        // 2000 + 128 = 2128 kbps * 125 * 120 = 31,920,000 B => ~30.4 MB
        assert_eq!(
            hls.video_default
                .by_quality
                .get("720p")
                .unwrap()
                .size_display,
            "~30.4 MB"
        );

        let combined_vertical = serde_json::json!({
            "formats": [
                { "width": 720, "height": 1280, "vcodec": "h264", "acodec": "aac", "filesize": 10_485_760 },
                { "width": 1080, "height": 1920, "vcodec": "h264", "acodec": "aac", "filesize": 20_971_520 }
            ]
        });
        let vert = extract_video_variants(&combined_vertical);
        assert_eq!(vert.video_default.best.size_display, "20.0 MB");
        assert_eq!(vert.video_default.best.resolution, "1080x1920");
        assert_eq!(
            vert.video_default
                .by_quality
                .get("720p")
                .unwrap()
                .size_display,
            "10.0 MB"
        );
        assert_eq!(
            vert.video_default
                .by_quality
                .get("720p")
                .unwrap()
                .resolution,
            "720x1280"
        );
    }
}
