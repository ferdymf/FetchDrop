use futures::channel::mpsc;
use futures::{SinkExt, Stream};
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;

use crate::core::cleanup::{CleanupContext, cleanup_partial_files, snapshot_partial_files};
use crate::core::config::DownloadMode;
use crate::core::format::{
    VIDEO_FORMAT_SELECTOR, audio_quality_arg, container_merge_arg, is_pure_playlist_url,
    video_format_sort,
};
use crate::core::progress::{
    ParsedLine, extract_destination_stem, extract_output_path, format_download_status,
    map_stream_progress, parse_ytdlp_line,
};
use crate::engine::paths::{ffmpeg_location, ytdlp_bin};
use crate::platform::process::{
    configure_hidden_tokio, configure_killable_group, terminate_process_tree,
};

#[derive(Debug, Clone)]
pub struct DownloadRequest {
    pub url: String,
    pub folder: PathBuf,
    pub mode: DownloadMode,
    pub quality: String,
    pub container: String,
}

#[derive(Debug, Clone)]
pub enum DownloadEvent {
    Started { pid: Option<u32> },
    Progress { ratio: f32, status: String },
    Stage { ratio: f32, status: String },
    Completed { output_path: Option<PathBuf> },
    Cancelled,
    Failed(String),
}

pub fn download_stream(
    req: DownloadRequest,
    cancel_flag: Arc<AtomicBool>,
    cleanup_slot: Arc<Mutex<Option<CleanupContext>>>,
) -> impl Stream<Item = DownloadEvent> + Send {
    iced::stream::channel(
        64,
        move |mut output: mpsc::Sender<DownloadEvent>| async move {
            let bin = ytdlp_bin();
            if !bin.exists() {
                let _ = output
                    .send(DownloadEvent::Failed(
                        "File mesin yt-dlp tidak ditemukan.".to_string(),
                    ))
                    .await;
                return;
            }

            let preexisting = snapshot_partial_files(&req.folder).await;
            if let Ok(mut guard) = cleanup_slot.lock() {
                *guard = Some(CleanupContext::new(req.folder.clone(), preexisting));
            }

            let mut cmd = Command::new(&bin);
            configure_killable_group(&mut cmd);
            cmd.kill_on_drop(true)
                .env("PYTHONUTF8", "1")
                .env("PYTHONIOENCODING", "utf-8")
                .args(["--newline", "--no-warnings", "--no-colors"]);

            if is_pure_playlist_url(&req.url) {
                cmd.args(["--playlist-items", "1"]);
            } else {
                cmd.arg("--no-playlist");
            }

            if let Some(ff_loc) = ffmpeg_location() {
                cmd.arg("--ffmpeg-location").arg(ff_loc);
            }

            match req.mode {
                DownloadMode::Video => {
                    let template = req
                        .folder
                        .join("%(uploader).20s - %(title).40s [%(height)sp].%(ext)s");
                    cmd.args(["-f", VIDEO_FORMAT_SELECTOR]);
                    if let Some(sort) = video_format_sort(&req.quality, &req.container) {
                        cmd.args(["-S", sort]);
                    }
                    cmd.arg("--windows-filenames").arg("-o").arg(template);

                    if let Some(container) = container_merge_arg(&req.container) {
                        cmd.args(["--merge-output-format", container]);
                    }
                }
                DownloadMode::Audio => {
                    let template = req.folder.join("%(uploader).20s - %(title).40s.%(ext)s");
                    cmd.args(["-f", "ba/b", "--windows-filenames", "-o"])
                        .arg(template)
                        .args([
                            "--convert-thumbnails",
                            "jpg",
                            "--embed-thumbnail",
                            "--embed-metadata",
                            "--extract-audio",
                            "--audio-format",
                            "mp3",
                            "--audio-quality",
                            audio_quality_arg(&req.quality),
                        ]);
                }
            }

            cmd.arg("--")
                .arg(&req.url)
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());

            let mut child = match cmd.spawn() {
                Ok(c) => c,
                Err(err) => {
                    log::error!("Gagal memulai proses yt-dlp: {err}");
                    let _ = output
                        .send(DownloadEvent::Failed(format!(
                            "Gagal memulai unduhan: {err}"
                        )))
                        .await;
                    return;
                }
            };

            let pid = child.id();
            let _ = output.send(DownloadEvent::Started { pid }).await;

            if cancel_flag.load(Ordering::Relaxed) {
                if let Some(p) = pid {
                    let _ = tokio::task::spawn_blocking(move || terminate_process_tree(p)).await;
                }
                let _ = child.kill().await;
            }

            let stdout = child.stdout.take();
            let stderr = child.stderr.take();

            // Read raw bytes + lossy UTF-8 so Windows local codepages never break the pipe loop.
            let stderr_handle = tokio::spawn(async move {
                let mut collected = String::new();
                if let Some(err_stream) = stderr {
                    let mut reader = BufReader::new(err_stream);
                    let mut buf = Vec::with_capacity(256);
                    loop {
                        buf.clear();
                        match reader.read_until(b'\n', &mut buf).await {
                            Ok(0) | Err(_) => break,
                            Ok(_) => {
                                if collected.len() < 4096 {
                                    let line = String::from_utf8_lossy(&buf);
                                    collected.push_str(line.trim_end_matches(['\r', '\n']));
                                    collected.push('\n');
                                }
                            }
                        }
                    }
                }
                collected
            });

            let mut last_ratio: f32 = 0.0;
            let mut total_streams: u8 = 1;
            let mut current_stream: u8 = 0;
            let mut last_output_path: Option<PathBuf> = None;
            if let Some(out_stream) = stdout {
                let mut reader = BufReader::new(out_stream);
                let mut buf = Vec::with_capacity(256);
                loop {
                    buf.clear();
                    match reader.read_until(b'\n', &mut buf).await {
                        Ok(0) => break,
                        Ok(_) => {
                            if cancel_flag.load(Ordering::Relaxed) {
                                if let Some(p) = pid {
                                    let _ = tokio::task::spawn_blocking(move || {
                                        terminate_process_tree(p)
                                    })
                                    .await;
                                }
                                let _ = child.kill().await;
                                break;
                            }

                            let line = String::from_utf8_lossy(&buf);
                            if let Some(stem) = extract_destination_stem(&line)
                                && let Ok(mut guard) = cleanup_slot.lock()
                                && let Some(ctx) = guard.as_mut()
                            {
                                ctx.track_stem(stem);
                            }

                            if let Some(path) = extract_output_path(&line) {
                                last_output_path = Some(path);
                            }

                            if let Some(parsed) = parse_ytdlp_line(&line) {
                                match parsed {
                                    ParsedLine::FormatPlan { streams } => {
                                        total_streams = total_streams.max(streams);
                                    }
                                    ParsedLine::Destination | ParsedLine::AlreadyDownloaded => {
                                        current_stream = current_stream.saturating_add(1);
                                        if current_stream >= 2 {
                                            total_streams = total_streams.max(2);
                                        }
                                    }
                                    ParsedLine::PreparingThumbnail => {
                                        last_ratio = last_ratio.max(0.05);
                                        let _ = output
                                            .send(DownloadEvent::Stage {
                                                ratio: last_ratio,
                                                status: "Menyiapkan sampul...".to_string(),
                                            })
                                            .await;
                                    }
                                    ParsedLine::Progress {
                                        ratio,
                                        downloaded_bytes,
                                        total_bytes,
                                        speed,
                                        eta,
                                    } => {
                                        let (mapped, label) = map_stream_progress(
                                            req.mode,
                                            current_stream,
                                            total_streams,
                                            ratio,
                                        );
                                        last_ratio = mapped.max(last_ratio);
                                        let status = format_download_status(
                                            label,
                                            downloaded_bytes,
                                            total_bytes,
                                            speed.as_deref(),
                                            eta.as_deref(),
                                        );
                                        let _ = output
                                            .send(DownloadEvent::Progress {
                                                ratio: last_ratio,
                                                status,
                                            })
                                            .await;
                                    }
                                    ParsedLine::Merging => {
                                        last_ratio = last_ratio.max(0.96);
                                        let _ = output
                                            .send(DownloadEvent::Stage {
                                                ratio: last_ratio,
                                                status: "Menggabungkan video & audio..."
                                                    .to_string(),
                                            })
                                            .await;
                                    }
                                    ParsedLine::ExtractingAudio => {
                                        last_ratio = last_ratio.max(0.92);
                                        let _ = output
                                            .send(DownloadEvent::Stage {
                                                ratio: last_ratio,
                                                status: "Mengonversi audio ke MP3...".to_string(),
                                            })
                                            .await;
                                    }
                                    ParsedLine::EmbeddingMetadata => {
                                        last_ratio = last_ratio.max(0.97);
                                        let _ = output
                                            .send(DownloadEvent::Stage {
                                                ratio: last_ratio,
                                                status: "Menyematkan metadata & sampul..."
                                                    .to_string(),
                                            })
                                            .await;
                                    }
                                }
                            }
                        }
                        Err(err) => {
                            log::warn!("Gagal membaca stdout yt-dlp: {err}");
                            break;
                        }
                    }
                }
            }

            let wait_result = tokio::time::timeout(Duration::from_secs(10), child.wait()).await;
            let exit_status = match wait_result {
                Ok(Ok(status)) => Some(status),
                _ => {
                    if let Some(p) = pid {
                        let _ =
                            tokio::task::spawn_blocking(move || terminate_process_tree(p)).await;
                    }
                    let _ = child.kill().await;
                    child.wait().await.ok()
                }
            };

            let stderr_text = stderr_handle.await.unwrap_or_default();

            if cancel_flag.load(Ordering::Relaxed) {
                tokio::time::sleep(Duration::from_millis(800)).await;
                let ctx = cleanup_slot.lock().ok().and_then(|mut g| g.take());
                if let Some(ctx) = ctx {
                    cleanup_partial_files(&ctx).await;
                }
                let _ = output.send(DownloadEvent::Cancelled).await;
                return;
            }

            if let Ok(mut guard) = cleanup_slot.lock() {
                *guard = None;
            }

            if let Some(status) = exit_status
                && status.success()
            {
                let output_path = last_output_path.filter(|p| p.is_file());
                let _ = output.send(DownloadEvent::Completed { output_path }).await;
                return;
            }

            let code = exit_status.and_then(|s| s.code()).unwrap_or(-1);
            let err_msg = classify_download_error(code, &stderr_text);

            log::warn!("Unduhan gagal (kode {code}): {}", stderr_text.trim());
            let _ = output.send(DownloadEvent::Failed(err_msg)).await;
        },
    )
}

pub(crate) fn classify_download_error(code: i32, stderr_text: &str) -> String {
    let lower = stderr_text.to_lowercase();
    if lower.contains("private")
        || lower.contains("members only")
        || lower.contains("age-restricted")
    {
        "Gagal: Video privat atau memerlukan akses khusus.".to_string()
    } else if lower.contains("not a bot")
        || lower.contains("http error 429")
        || lower.contains("too many requests")
        || lower.contains("sign in to confirm")
    {
        "Gagal: Platform membatasi akses sementara (rate limit / verifikasi).".to_string()
    } else if lower.contains("requested format") {
        "Gagal: Format atau kualitas yang dipilih tidak tersedia untuk video ini.".to_string()
    } else if lower.contains("not available")
        || lower.contains("video unavailable")
        || lower.contains("removed")
        || lower.contains("deleted")
    {
        "Gagal: Video tidak ditemukan atau telah dihapus.".to_string()
    } else if lower.contains("no space left") || lower.contains("disk full") {
        "Gagal: Ruang penyimpanan tidak mencukupi.".to_string()
    } else if lower.contains("permission denied")
        || lower.contains("access is denied")
        || lower.contains("read-only file system")
    {
        "Gagal: Tidak ada izin menulis ke folder tujuan.".to_string()
    } else if lower.contains("urlopen error")
        || lower.contains("getaddrinfo")
        || lower.contains("timed out")
        || lower.contains("connection reset")
        || lower.contains("network is unreachable")
        || lower.contains("unable to download webpage")
    {
        "Gagal: Koneksi internet bermasalah atau terputus.".to_string()
    } else if lower.contains("ffmpeg") || lower.contains("ffprobe") {
        "Gagal memproses FFmpeg. Coba klik Perbarui Mesin.".to_string()
    } else if code == 2 {
        "Gagal: Tautan atau parameter tidak valid.".to_string()
    } else {
        format!("Gagal mengunduh (Kode {code}). Periksa koneksi atau klik Perbarui Mesin.")
    }
}

pub async fn update_ytdlp_engine() -> Result<String, String> {
    let bin = ytdlp_bin();
    if !bin.exists() {
        return Err("Mesin yt-dlp belum terpasang.".to_string());
    }

    let mut cmd = Command::new(&bin);
    configure_hidden_tokio(&mut cmd);
    cmd.kill_on_drop(true)
        .env("PYTHONUTF8", "1")
        .env("PYTHONIOENCODING", "utf-8")
        .arg("-U")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let output = tokio::time::timeout(Duration::from_secs(60), cmd.output())
        .await
        .map_err(|_| "Pembaruan mesin kehabisan waktu (timeout).".to_string())?
        .map_err(|e| format!("Gagal menjalankan pembaruan: {e}"))?;

    let stdout = String::from_utf8_lossy(&output.stdout).to_lowercase();
    if stdout.contains("up to date") || stdout.contains("up-to-date") {
        Ok("Mesin sudah versi terbaru.".to_string())
    } else if output.status.success() {
        Ok("Mesin pengunduh berhasil diperbarui!".to_string())
    } else {
        let code = output.status.code().unwrap_or(-1);
        Err(format!("Peringatan pembaruan mesin (Kode {code})."))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_common_ytdlp_errors_accurately() {
        assert!(
            classify_download_error(1, "ERROR: [Errno 28] No space left on device")
                .contains("Ruang penyimpanan")
        );
        assert!(
            classify_download_error(1, "ERROR: Unable to download webpage: <urlopen error>")
                .contains("Koneksi internet")
        );
        assert!(
            classify_download_error(1, "ERROR: Requested format is not available.")
                .contains("Format atau kualitas")
        );
        assert!(
            classify_download_error(1, "ERROR: HTTP Error 429: Too Many Requests")
                .contains("rate limit")
        );
    }
}
