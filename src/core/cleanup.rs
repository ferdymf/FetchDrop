use regex::Regex;
use std::collections::HashSet;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::{Duration, SystemTime};

static RE_FSTREAM: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\.f\d{2,5}\.(mp4|m4a|webm|opus|ogg|ts|aac|flac|wav|vtt)$")
        .expect("valid fstream regex")
});

const PARTIAL_SUFFIXES: [&str; 3] = [".part", ".ytdl", ".temp"];

#[derive(Debug, Clone)]
pub struct CleanupContext {
    pub folder: PathBuf,
    pub started_at: SystemTime,
    pub preexisting: HashSet<OsString>,
    pub tracked_stems: Vec<String>,
}

impl CleanupContext {
    pub fn new(folder: PathBuf, preexisting: HashSet<OsString>) -> Self {
        Self {
            folder,
            started_at: SystemTime::now(),
            preexisting,
            tracked_stems: Vec::new(),
        }
    }

    pub fn track_stem(&mut self, stem: String) {
        if !stem.is_empty() && !self.tracked_stems.contains(&stem) {
            self.tracked_stems.push(stem);
        }
    }
}

pub fn is_partial_artifact(name: &str) -> bool {
    PARTIAL_SUFFIXES.iter().any(|suf| name.ends_with(suf))
        || name.contains(".part-Frag")
        || RE_FSTREAM.is_match(name)
}

pub async fn snapshot_partial_files(folder: &Path) -> HashSet<OsString> {
    let mut existing = HashSet::new();
    let Ok(mut entries) = tokio::fs::read_dir(folder).await else {
        return existing;
    };

    while let Ok(Some(entry)) = entries.next_entry().await {
        let name = entry.file_name();
        if name.to_str().is_some_and(is_partial_artifact) {
            existing.insert(name);
        }
    }
    existing
}

pub async fn cleanup_partial_files(ctx: &CleanupContext) {
    let Ok(mut entries) = tokio::fs::read_dir(&ctx.folder).await else {
        return;
    };

    let cutoff = ctx
        .started_at
        .checked_sub(Duration::from_secs(2))
        .unwrap_or(SystemTime::UNIX_EPOCH);

    let mut targets = Vec::new();
    while let Ok(Some(entry)) = entries.next_entry().await {
        let file_name = entry.file_name();
        if ctx.preexisting.contains(&file_name) {
            continue;
        }
        let Some(name_str) = file_name.to_str() else {
            continue;
        };
        if !is_partial_artifact(name_str) {
            continue;
        }

        let path = entry.path();
        let Ok(meta) = tokio::fs::metadata(&path).await else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }

        let owned = if !ctx.tracked_stems.is_empty() {
            ctx.tracked_stems
                .iter()
                .any(|stem| name_str.starts_with(stem.as_str()))
        } else {
            meta.modified().map(|m| m >= cutoff).unwrap_or(false)
        };

        if owned {
            targets.push(path);
        }
    }

    for path in targets {
        remove_with_backoff(&path).await;
    }
}

async fn remove_with_backoff(path: &Path) {
    const MAX_RETRIES: u32 = 6;
    for attempt in 0..MAX_RETRIES {
        match tokio::fs::remove_file(path).await {
            Ok(()) => return,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return,
            Err(err) if err.kind() == std::io::ErrorKind::PermissionDenied => {
                if attempt + 1 < MAX_RETRIES {
                    let delay_ms = 300u64 * (1u64 << attempt);
                    tokio::time::sleep(Duration::from_millis(delay_ms)).await;
                } else {
                    log::warn!("Gagal menghapus file sementara {}: {err}", path.display());
                }
            }
            Err(err) => {
                log::warn!("Gagal menghapus {}: {err}", path.display());
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn identifies_ytdlp_partial_files() {
        assert!(is_partial_artifact("video.mp4.part"));
        assert!(is_partial_artifact("video.mp4.ytdl"));
        assert!(is_partial_artifact("video.temp"));
        assert!(is_partial_artifact("video.mp4.part-Frag42"));
        assert!(is_partial_artifact("clip.f137.mp4"));
        assert!(is_partial_artifact("audio.f251.webm"));
        assert!(!is_partial_artifact("completed_video.mp4"));
        assert!(!is_partial_artifact("song.mp3"));
    }

    #[tokio::test]
    async fn preserves_unrelated_and_preexisting_partial_files() {
        let dir = tempdir().unwrap();
        let firefox_pre = dir.path().join("ubuntu.iso.part");
        let keep = dir.path().join("finished.mp4");
        fs::write(&firefox_pre, b"firefox-old").unwrap();
        fs::write(&keep, b"ok").unwrap();

        let preexisting = snapshot_partial_files(dir.path()).await;
        let mut ctx = CleanupContext::new(dir.path().to_path_buf(), preexisting);
        ctx.track_stem("Channel - Demo [1080p]".to_string());

        let firefox_concurrent = dir.path().join("debian.iso.part");
        let own_part = dir.path().join("Channel - Demo [1080p].f137.mp4.part");
        let own_frag = dir.path().join("Channel - Demo [1080p].f251.webm");
        fs::write(&firefox_concurrent, b"firefox-new").unwrap();
        fs::write(&own_part, b"tmp").unwrap();
        fs::write(&own_frag, b"tmp").unwrap();

        cleanup_partial_files(&ctx).await;

        assert!(keep.exists());
        assert!(firefox_pre.exists());
        assert!(firefox_concurrent.exists());
        assert!(!own_part.exists());
        assert!(!own_frag.exists());
    }
}
