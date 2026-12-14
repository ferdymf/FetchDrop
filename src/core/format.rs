use regex::Regex;
use std::sync::LazyLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    YouTube,
    TikTok,
    Instagram,
    X,
}

impl Platform {
    pub fn label(self) -> &'static str {
        match self {
            Self::YouTube => "YouTube",
            Self::TikTok => "TikTok",
            Self::Instagram => "Instagram",
            Self::X => "X / Twitter",
        }
    }

    pub fn badge_color(self) -> [f32; 3] {
        match self {
            Self::YouTube => [0.90, 0.04, 0.08],
            Self::TikTok => [0.00, 0.78, 0.75],
            Self::Instagram => [0.88, 0.19, 0.42],
            Self::X => [0.22, 0.62, 0.96],
        }
    }
}

static RE_YOUTUBE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)^(?:https?://)?(?:(?:www\.|m\.)?youtube\.com/(?:watch\b|shorts/|playlist\b|embed/|live/)|youtu\.be/[\w-]+|music\.youtube\.com/(?:watch\b|playlist\b))\S*$",
    )
    .expect("valid youtube regex")
});

static RE_YOUTUBE_PLAYLIST_ONLY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(?:https?://)?(?:www\.|m\.|music\.)?youtube\.com/playlist\b\S*$")
        .expect("valid youtube playlist regex")
});

static RE_TIKTOK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)^(?:https?://)?(?:www\.|vm\.|vt\.|m\.)?tiktok\.com/(?:@[\w.-]+/(?:video|photo)/\d{10,}|v/\d{10,}|t/\w{8,}|[\w-]{6,}/?)(?:[/?#]\S*)?$",
    )
    .expect("valid tiktok regex")
});

static RE_INSTAGRAM: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)^(?:https?://)?(?:www\.|m\.)?instagram\.com/(?:[\w.]+/)?(?:p|reel|reels|tv)/[\w-]+(?:[/?#]\S*)?$",
    )
    .expect("valid instagram regex")
});

static RE_X: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)^(?:https?://)?(?:www\.|mobile\.)?(?:twitter\.com|x\.com)/\w+/status/\d+(?:[/?#]\S*)?$",
    )
    .expect("valid x regex")
});

pub const VIDEO_QUALITY_OPTIONS: &[&str] = &[
    "Best",
    "4K (2160p)",
    "2K (1440p)",
    "1080p",
    "720p",
    "480p",
    "360p",
];

pub const AUDIO_QUALITY_OPTIONS: &[&str] = &["320 kbps", "192 kbps", "128 kbps"];

pub const CONTAINER_OPTIONS: &[&str] = &["Format Asli", "MP4", "MKV"];

pub const RES_MAP_LABELS: &[(u32, &str)] = &[
    (2160, "4K (2160p)"),
    (1440, "2K (1440p)"),
    (1080, "1080p"),
    (720, "720p"),
    (480, "480p"),
    (360, "360p"),
];

pub fn detect_platform(url: &str) -> Option<Platform> {
    let trimmed = url.trim();
    if trimmed.is_empty() || trimmed.starts_with('-') || trimmed.chars().any(char::is_whitespace) {
        return None;
    }
    if RE_YOUTUBE.is_match(trimmed) {
        Some(Platform::YouTube)
    } else if RE_TIKTOK.is_match(trimmed) {
        Some(Platform::TikTok)
    } else if RE_INSTAGRAM.is_match(trimmed) {
        Some(Platform::Instagram)
    } else if RE_X.is_match(trimmed) {
        Some(Platform::X)
    } else {
        None
    }
}

pub fn is_valid_url(url: &str) -> bool {
    detect_platform(url).is_some()
}

pub fn is_pure_playlist_url(url: &str) -> bool {
    RE_YOUTUBE_PLAYLIST_ONLY.is_match(url.trim())
}

pub const VIDEO_FORMAT_SELECTOR: &str = "bv*+ba/b/bv*";

pub fn video_target_height(quality: &str) -> Option<u32> {
    RES_MAP_LABELS
        .iter()
        .find_map(|&(height, label)| (label == quality).then_some(height))
}

pub fn video_format_sort(quality: &str, container: &str) -> Option<&'static str> {
    if container == "MP4" {
        return Some(match quality {
            "360p" => "res:360,vcodec:h264,acodec:m4a",
            "480p" => "res:480,vcodec:h264,acodec:m4a",
            "720p" => "res:720,vcodec:h264,acodec:m4a",
            "1080p" => "res:1080,vcodec:h264,acodec:m4a",
            "2K (1440p)" => "res:1440,vcodec:h264,acodec:m4a",
            "4K (2160p)" => "res:2160,vcodec:h264,acodec:m4a",
            _ => "vcodec:h264,res,acodec:m4a",
        });
    }

    match quality {
        "360p" => Some("res:360"),
        "480p" => Some("res:480"),
        "720p" => Some("res:720"),
        "1080p" => Some("res:1080"),
        "2K (1440p)" => Some("res:1440"),
        "4K (2160p)" => Some("res:2160"),
        _ => None,
    }
}

pub fn audio_quality_arg(bitrate: &str) -> &'static str {
    match bitrate {
        "320 kbps" => "320k",
        "128 kbps" => "128k",
        _ => "192k",
    }
}

pub fn audio_bitrate_kbps(bitrate: &str) -> f64 {
    match bitrate {
        "320 kbps" => 320.0,
        "128 kbps" => 128.0,
        _ => 192.0,
    }
}

pub fn container_merge_arg(container: &str) -> Option<&'static str> {
    match container {
        "MP4" => Some("mp4"),
        "MKV" => Some("mkv"),
        _ => None,
    }
}

pub fn format_size(bytes: f64) -> String {
    if !bytes.is_finite() || bytes <= 0.0 {
        return "N/A".to_string();
    }
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut val = bytes;
    for unit in &UNITS[..UNITS.len() - 1] {
        if val < 1024.0 {
            return format!("{val:.1} {unit}");
        }
        val /= 1024.0;
    }
    format!("{val:.1} {}", UNITS[UNITS.len() - 1])
}

pub fn parse_ytdlp_size(size_str: &str) -> Option<f64> {
    let upper = size_str.trim().to_uppercase();
    const UNIT_MAP: [(&str, f64); 9] = [
        ("TIB", 1024.0 * 1024.0 * 1024.0 * 1024.0),
        ("GIB", 1024.0 * 1024.0 * 1024.0),
        ("MIB", 1024.0 * 1024.0),
        ("KIB", 1024.0),
        ("TB", 1_000_000_000_000.0),
        ("GB", 1_000_000_000.0),
        ("MB", 1_000_000.0),
        ("KB", 1_000.0),
        ("B", 1.0),
    ];

    for (unit, mult) in UNIT_MAP {
        if let Some(num_part) = upper.strip_suffix(unit) {
            return num_part.trim().parse::<f64>().ok().map(|n| n * mult);
        }
    }

    upper.parse::<f64>().ok()
}

pub fn shorten_codec(codec: Option<&str>, max_len: usize) -> String {
    let Some(c) = codec else {
        return "N/A".to_string();
    };
    let trimmed = c.trim();
    if trimmed.is_empty()
        || trimmed.eq_ignore_ascii_case("none")
        || trimmed.eq_ignore_ascii_case("null")
    {
        return "N/A".to_string();
    }
    let base = trimmed.split('.').next().unwrap_or(trimmed);
    base.chars().take(max_len).collect()
}

pub fn format_upload_date(raw: Option<&str>) -> String {
    let Some(s) = raw else {
        return "Tidak diketahui".to_string();
    };
    if s.len() == 8 && s.bytes().all(|b| b.is_ascii_digit()) {
        format!("{}-{}-{}", &s[0..4], &s[4..6], &s[6..8])
    } else if s.trim().is_empty() {
        "Tidak diketahui".to_string()
    } else {
        s.to_string()
    }
}

pub fn format_thousands(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (idx, ch) in s.chars().rev().enumerate() {
        if idx > 0 && idx % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out.chars().rev().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_all_supported_platforms() {
        assert_eq!(
            detect_platform("https://www.youtube.com/watch?v=dQw4w9WgXcQ"),
            Some(Platform::YouTube)
        );
        assert_eq!(
            detect_platform("https://youtu.be/dQw4w9WgXcQ"),
            Some(Platform::YouTube)
        );
        assert_eq!(
            detect_platform("https://music.youtube.com/watch?v=abc123"),
            Some(Platform::YouTube)
        );
        assert_eq!(
            detect_platform("https://vt.tiktok.com/ZS8abcd12/"),
            Some(Platform::TikTok)
        );
        assert_eq!(
            detect_platform("https://www.instagram.com/reel/CxYz12345/"),
            Some(Platform::Instagram)
        );
        assert_eq!(
            detect_platform("https://www.instagram.com/rustlang/reel/CxYz12345/?igsh=abc"),
            Some(Platform::Instagram)
        );
        assert_eq!(
            detect_platform("https://x.com/rustlang/status/1234567890123456"),
            Some(Platform::X)
        );
        assert_eq!(detect_platform("https://example.com/file.mp4"), None);
    }

    #[test]
    fn rejects_cli_flag_injection_spoofed_hosts_and_prose() {
        assert_eq!(
            detect_platform("--update-to=attacker/repo@youtu.be/abc"),
            None
        );
        assert_eq!(
            detect_platform("--exec=id#https://www.youtube.com/watch?v=abc"),
            None
        );
        assert_eq!(
            detect_platform("https://evil.com/youtube.com/watch?v=dQw4w9WgXcQ"),
            None
        );
        assert_eq!(
            detect_platform("https://evil.com/?r=https://youtu.be/dQw4w9WgXcQ"),
            None
        );
        assert_eq!(
            detect_platform("Cek video ini: https://youtu.be/dQw4w9WgXcQ"),
            None
        );
        assert_eq!(detect_platform("https://youtu.be/"), None);
    }

    #[test]
    fn distinguishes_watch_with_list_from_pure_playlist() {
        assert!(is_pure_playlist_url(
            "https://www.youtube.com/playlist?list=PL12345"
        ));
        assert!(is_pure_playlist_url(
            "https://music.youtube.com/playlist?list=OLAK5uy_abc"
        ));
        assert!(!is_pure_playlist_url(
            "https://www.youtube.com/watch?v=VIDEO_7&list=PL12345"
        ));
        assert_eq!(video_format_sort("1080p", "Format Asli"), Some("res:1080"));
        assert_eq!(video_format_sort("Best", "Format Asli"), None);
        assert_eq!(
            video_format_sort("Best", "MP4"),
            Some("vcodec:h264,res,acodec:m4a")
        );
        assert_eq!(
            video_format_sort("1080p", "MP4"),
            Some("res:1080,vcodec:h264,acodec:m4a")
        );
        assert_eq!(video_format_sort("720p", "MKV"), Some("res:720"));
        assert_eq!(video_target_height("4K (2160p)"), Some(2160));
        assert_eq!(video_target_height("720p"), Some(720));
        assert_eq!(video_target_height("Best"), None);
        assert_eq!(audio_bitrate_kbps("320 kbps"), 320.0);
        assert_eq!(audio_bitrate_kbps("192 kbps"), 192.0);
        assert_eq!(audio_bitrate_kbps("128 kbps"), 128.0);
    }

    #[test]
    fn parses_and_formats_sizes() {
        let parsed = parse_ytdlp_size("12.5MiB").unwrap();
        assert!((parsed - 12.5 * 1024.0 * 1024.0).abs() < 1.0);
        assert_eq!(format_size(parsed), "12.5 MB");
        assert_eq!(format_size(0.0), "N/A");
    }

    #[test]
    fn formats_codecs_dates_and_thousands() {
        assert_eq!(shorten_codec(Some("avc1.64002a"), 10), "avc1");
        assert_eq!(shorten_codec(Some("none"), 10), "N/A");
        assert_eq!(format_upload_date(Some("20261214")), "2026-12-14");
        assert_eq!(format_thousands(48000), "48,000");
    }
}
