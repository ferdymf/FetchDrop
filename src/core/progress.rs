use regex::Regex;
use std::path::PathBuf;
use std::sync::LazyLock;

use crate::core::config::DownloadMode;
use crate::core::format::{format_size, parse_ytdlp_size};

#[derive(Debug, Clone, PartialEq)]
pub enum ParsedLine {
    FormatPlan {
        streams: u8,
    },
    Destination,
    AlreadyDownloaded,
    PreparingThumbnail,
    Progress {
        ratio: f32,
        downloaded_bytes: Option<f64>,
        total_bytes: Option<f64>,
        speed: Option<String>,
        eta: Option<String>,
    },
    Merging,
    ExtractingAudio,
    EmbeddingMetadata,
}

static RE_DOWNLOAD_PCT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\[download\]\s+(\d+(?:\.\d+)?)%").expect("valid pct regex"));

static RE_FSTREAM_SUFFIX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\.f\d{2,5}\.[^.]+$").expect("valid fstream suffix regex"));

static RE_SIZE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\bof\s+~?\s*([\d.]+(?:TiB|GiB|MiB|KiB|TB|GB|MB|KB|B))")
        .expect("valid size regex")
});

static RE_SPEED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\bat\s+([^\s]+/s)").expect("valid speed regex"));

static RE_ETA: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\bETA\s+([0-9:]+)").expect("valid eta regex"));

pub fn parse_ytdlp_line(raw: &str) -> Option<ParsedLine> {
    let line = raw.trim();
    if line.is_empty() {
        return None;
    }

    if line.starts_with("[info]")
        && let Some((_, formats_part)) = line.split_once("Downloading 1 format(s):")
    {
        let count = formats_part
            .trim()
            .split('+')
            .filter(|s| !s.trim().is_empty())
            .count();
        if count >= 1 {
            return Some(ParsedLine::FormatPlan {
                streams: count.min(u8::MAX as usize) as u8,
            });
        }
    }

    if line.starts_with("[download] Destination:") {
        return Some(ParsedLine::Destination);
    }

    if line.starts_with("[download]") && line.ends_with("has already been downloaded") {
        return Some(ParsedLine::AlreadyDownloaded);
    }

    if let Some(caps) = RE_DOWNLOAD_PCT.captures(line) {
        let pct: f64 = caps.get(1)?.as_str().parse().ok()?;
        let clamped = pct.clamp(0.0, 100.0);
        let ratio = (clamped / 100.0) as f32;

        let total_bytes = RE_SIZE
            .captures(line)
            .and_then(|c| c.get(1))
            .and_then(|m| parse_ytdlp_size(m.as_str()));

        let downloaded_bytes = total_bytes.map(|total| (ratio as f64) * total);

        let speed = RE_SPEED
            .captures(line)
            .and_then(|c| c.get(1))
            .map(|m| m.as_str().to_string())
            .filter(|s| !s.to_ascii_lowercase().starts_with("unknown"));

        let eta = RE_ETA
            .captures(line)
            .and_then(|c| c.get(1))
            .map(|m| m.as_str().to_string());

        return Some(ParsedLine::Progress {
            ratio,
            downloaded_bytes,
            total_bytes,
            speed,
            eta,
        });
    }

    if line.starts_with("[ThumbnailsConvertor]") {
        return Some(ParsedLine::PreparingThumbnail);
    }

    if line.starts_with("[Merger]") {
        return Some(ParsedLine::Merging);
    }

    if line.starts_with("[ExtractAudio]") {
        return Some(ParsedLine::ExtractingAudio);
    }

    if line.starts_with("[EmbedThumbnail]") || line.starts_with("[Metadata]") {
        return Some(ParsedLine::EmbeddingMetadata);
    }

    None
}

pub fn map_stream_progress(
    mode: DownloadMode,
    stream_index: u8,
    total_streams: u8,
    raw_ratio: f32,
) -> (f32, &'static str) {
    let r = raw_ratio.clamp(0.0, 1.0);
    if total_streams >= 2 {
        if stream_index <= 1 {
            (r * 0.80, "Mengunduh video")
        } else {
            (0.80 + r * 0.15, "Mengunduh audio")
        }
    } else {
        match mode {
            DownloadMode::Video => (r * 0.96, "Mengunduh video"),
            DownloadMode::Audio => (0.05 + r * 0.83, "Mengunduh audio"),
        }
    }
}

pub fn extract_output_path(raw: &str) -> Option<PathBuf> {
    let line = raw.trim();
    let candidate = line
        .strip_prefix("[Merger] Merging formats into ")
        .map(|s| s.trim().trim_matches('"'))
        .or_else(|| {
            line.strip_prefix("[ExtractAudio] Destination:")
                .map(str::trim)
        })
        .or_else(|| {
            line.strip_prefix("[Metadata] Adding metadata to ")
                .map(|s| s.trim().trim_matches('"'))
        })
        .or_else(|| {
            line.strip_prefix("[EmbedThumbnail] ffmpeg: Adding thumbnail to ")
                .map(|s| s.trim().trim_matches('"'))
        })
        .or_else(|| {
            if line.starts_with("[VideoRemuxer]") {
                line.split_once("Destination:")
                    .map(|(_, path)| path.trim().trim_matches('"'))
            } else {
                None
            }
        })
        .or_else(|| line.strip_prefix("[download] Destination:").map(str::trim))
        .or_else(|| {
            line.strip_prefix("[download]")
                .and_then(|rest| rest.strip_suffix("has already been downloaded"))
                .map(str::trim)
        })?;

    if candidate.is_empty() {
        None
    } else {
        Some(PathBuf::from(candidate))
    }
}

pub fn extract_destination_stem(raw: &str) -> Option<String> {
    let line = raw.trim();
    let path_part = line
        .strip_prefix("[download] Destination:")
        .map(str::trim)
        .or_else(|| {
            line.strip_prefix("[Merger] Merging formats into ")
                .map(|s| s.trim().trim_matches('"'))
        })?;

    let file_name = path_part.rsplit(['/', '\\']).next()?.trim();
    if file_name.is_empty() {
        return None;
    }

    let stripped = if RE_FSTREAM_SUFFIX.is_match(file_name) {
        RE_FSTREAM_SUFFIX.replace(file_name, "").into_owned()
    } else if let Some((stem, _ext)) = file_name.rsplit_once('.') {
        stem.to_string()
    } else {
        file_name.to_string()
    };

    let stem = stripped.trim();
    if stem.is_empty() {
        None
    } else {
        Some(stem.to_string())
    }
}

pub fn format_download_status(
    label: &str,
    downloaded_bytes: Option<f64>,
    total_bytes: Option<f64>,
    speed: Option<&str>,
    eta: Option<&str>,
) -> String {
    let mut parts = Vec::with_capacity(4);
    parts.push(label.to_string());

    if let (Some(dl), Some(total)) = (downloaded_bytes, total_bytes) {
        let dl_str = if dl <= 0.0 {
            "0 B".to_string()
        } else {
            format_size(dl)
        };
        parts.push(format!("{dl_str} / {}", format_size(total)));
    }

    if let Some(spd) = speed
        && !spd.is_empty()
    {
        parts.push(spd.to_string());
    }

    if let Some(e) = eta
        && !e.is_empty()
    {
        parts.push(format!("ETA {e}"));
    }

    if parts.len() > 1 {
        parts.join("  •  ")
    } else {
        format!("{label}...")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_standard_download_progress_line() {
        let line = "[download]  42.6% of ~ 125.40MiB at  8.45MiB/s ETA 00:08 (frag 12/30)";
        let parsed = parse_ytdlp_line(line).unwrap();
        match parsed {
            ParsedLine::Progress {
                ratio,
                total_bytes,
                speed,
                eta,
                ..
            } => {
                assert!((ratio - 0.426).abs() < 0.001);
                assert!(total_bytes.is_some());
                assert_eq!(speed.as_deref(), Some("8.45MiB/s"));
                assert_eq!(eta.as_deref(), Some("00:08"));
            }
            other => panic!("unexpected variant: {other:?}"),
        }
    }

    #[test]
    fn ignores_percent_signs_in_destination_titles() {
        let dest = "[download] Destination: /tmp/Channel - 100% Real Challenge [1080p].f137.mp4";
        assert_eq!(parse_ytdlp_line(dest), Some(ParsedLine::Destination));
        assert_eq!(
            extract_destination_stem(dest).as_deref(),
            Some("Channel - 100% Real Challenge [1080p]")
        );
        assert_eq!(
            extract_output_path(dest),
            Some(PathBuf::from(
                "/tmp/Channel - 100% Real Challenge [1080p].f137.mp4"
            ))
        );
        let already = "[download] /tmp/Channel - 50% Faster Rust.mp4 has already been downloaded";
        assert_eq!(
            parse_ytdlp_line(already),
            Some(ParsedLine::AlreadyDownloaded)
        );
        assert_eq!(
            extract_output_path(already),
            Some(PathBuf::from("/tmp/Channel - 50% Faster Rust.mp4"))
        );
    }

    #[test]
    fn parses_postprocessing_stages_and_output_paths() {
        assert_eq!(
            parse_ytdlp_line("[info] abc123: Downloading 1 format(s): 399+258"),
            Some(ParsedLine::FormatPlan { streams: 2 })
        );
        assert_eq!(
            parse_ytdlp_line("[info] abc123: Downloading 1 format(s): 251"),
            Some(ParsedLine::FormatPlan { streams: 1 })
        );
        assert_eq!(
            parse_ytdlp_line("[ThumbnailsConvertor] Converting thumbnail \"a.webp\" to jpg"),
            Some(ParsedLine::PreparingThumbnail)
        );
        assert_eq!(
            parse_ytdlp_line("[Merger] Merging formats into \"/tmp/video.mp4\""),
            Some(ParsedLine::Merging)
        );
        assert_eq!(
            extract_output_path("[Merger] Merging formats into \"/tmp/video.mp4\""),
            Some(PathBuf::from("/tmp/video.mp4"))
        );
        assert_eq!(
            parse_ytdlp_line("[ExtractAudio] Destination: /tmp/track.mp3"),
            Some(ParsedLine::ExtractingAudio)
        );
        assert_eq!(
            extract_output_path("[ExtractAudio] Destination: /tmp/track.mp3"),
            Some(PathBuf::from("/tmp/track.mp3"))
        );
        assert_eq!(
            parse_ytdlp_line("[EmbedThumbnail] ffmpeg: Adding thumbnail to \"/tmp/track.mp3\""),
            Some(ParsedLine::EmbeddingMetadata)
        );
        assert_eq!(
            extract_output_path("[EmbedThumbnail] ffmpeg: Adding thumbnail to \"/tmp/track.mp3\""),
            Some(PathBuf::from("/tmp/track.mp3"))
        );
    }

    #[test]
    fn maps_two_stream_progress_monotonically_without_reset() {
        let (v_start, v_lbl) = map_stream_progress(DownloadMode::Video, 1, 2, 0.0);
        let (v_end, _) = map_stream_progress(DownloadMode::Video, 1, 2, 1.0);
        let (a_start, a_lbl) = map_stream_progress(DownloadMode::Video, 2, 2, 0.0);
        let (a_end, _) = map_stream_progress(DownloadMode::Video, 2, 2, 1.0);

        assert_eq!(v_lbl, "Mengunduh video");
        assert_eq!(a_lbl, "Mengunduh audio");
        assert!(v_start <= v_end);
        assert!((v_end - a_start).abs() < 0.001);
        assert!(a_start < a_end && a_end <= 0.96);

        let (aud_start, aud_lbl) = map_stream_progress(DownloadMode::Audio, 1, 1, 0.0);
        let (aud_end, _) = map_stream_progress(DownloadMode::Audio, 1, 1, 1.0);
        assert_eq!(aud_lbl, "Mengunduh audio");
        assert!(aud_start >= 0.05 && aud_end < 0.92);
    }
}
