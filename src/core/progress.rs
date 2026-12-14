use regex::Regex;
use std::sync::LazyLock;

use crate::core::format::{format_size, parse_ytdlp_size};

#[derive(Debug, Clone, PartialEq)]
pub enum ParsedLine {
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

static RE_FSTREAM_SUFFIX: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\.f\d{2,5}\.[^.]+$").expect("valid fstream suffix regex")
});

static RE_SIZE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\bof\s+~?\s*([\d.]+(?:TiB|GiB|MiB|KiB|TB|GB|MB|KB|B))")
        .expect("valid size regex")
});

static RE_SPEED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\bat\s+([^\s]+/s)").expect("valid speed regex")
});

static RE_ETA: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\bETA\s+([0-9:]+)").expect("valid eta regex")
});

pub fn parse_ytdlp_line(raw: &str) -> Option<ParsedLine> {
    let line = raw.trim();
    if line.is_empty() {
        return None;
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

    if line.starts_with("[Merger]") {
        return Some(ParsedLine::Merging);
    }

    if line.starts_with("[ExtractAudio]") {
        return Some(ParsedLine::ExtractingAudio);
    }

    if line.starts_with("[EmbedThumbnail]")
        || line.starts_with("[Metadata]")
        || line.starts_with("[ThumbnailsConvertor]")
    {
        return Some(ParsedLine::EmbeddingMetadata);
    }

    None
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
    downloaded_bytes: Option<f64>,
    total_bytes: Option<f64>,
    speed: Option<&str>,
    eta: Option<&str>,
) -> String {
    let mut parts = Vec::with_capacity(4);
    parts.push("Mengunduh".to_string());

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
        "Mengunduh...".to_string()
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
        assert_eq!(parse_ytdlp_line(dest), None);
        assert_eq!(
            extract_destination_stem(dest).as_deref(),
            Some("Channel - 100% Real Challenge [1080p]")
        );
        let already = "[download] Channel - 50% Faster Rust.mp4 has already been downloaded";
        assert_eq!(parse_ytdlp_line(already), None);
    }

    #[test]
    fn parses_postprocessing_stages() {
        assert_eq!(
            parse_ytdlp_line("[Merger] Merging formats into \"video.mp4\""),
            Some(ParsedLine::Merging)
        );
        assert_eq!(
            parse_ytdlp_line("[ExtractAudio] Destination: track.mp3"),
            Some(ParsedLine::ExtractingAudio)
        );
        assert_eq!(
            parse_ytdlp_line("[EmbedThumbnail] ffmpeg: Adding thumbnail"),
            Some(ParsedLine::EmbeddingMetadata)
        );
    }
}
