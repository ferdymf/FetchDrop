use futures::channel::mpsc;
use futures::{SinkExt, Stream, StreamExt};
use std::fs::{self, File};
use std::io::{self, BufReader};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use tokio::io::AsyncWriteExt;

use crate::core::format::format_size;
use crate::engine::paths::{
    FfmpegArchive, MIN_YTDLP_SIZE_BYTES, dependency_dir, engine_download_spec, has_valid_ytdlp,
    local_ffmpeg_bin, local_ffprobe_bin, local_has_ffmpeg, system_has_ffmpeg, ytdlp_bin,
};
use crate::platform::process::prepare_executable;

#[derive(Debug, Clone)]
pub enum InstallEvent {
    Progress { status: String, progress: f32 },
    Ready,
    Failed(String),
}

pub fn install_dependencies_stream(
    shutdown: Arc<AtomicBool>,
) -> impl Stream<Item = InstallEvent> + Send {
    iced::stream::channel(32, move |mut output| async move {
        if let Err(err) = run_install(&mut output, shutdown).await {
            log::error!("Installasi mesin gagal: {err}");
            let _ = output.send(InstallEvent::Failed(err)).await;
        }
    })
}

async fn run_install(
    output: &mut mpsc::Sender<InstallEvent>,
    shutdown: Arc<AtomicBool>,
) -> Result<(), String> {
    let dir = dependency_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("Gagal membuat folder mesin: {e}"))?;

    let spec = engine_download_spec()?;
    let client = reqwest::Client::builder()
        .user_agent("FetchDrop/2.0 (Rust)")
        .connect_timeout(Duration::from_secs(20))
        .read_timeout(Duration::from_secs(30))
        .build()
        .map_err(|e| format!("Gagal membuat klien HTTP: {e}"))?;

    // Step 1: yt-dlp (0% -> 35%)
    if !has_valid_ytdlp() {
        let target = ytdlp_bin();
        download_file(
            &client,
            spec.ytdlp_url,
            &target,
            "Mesin Inti (yt-dlp)",
            0.0,
            0.35,
            output,
            &shutdown,
        )
        .await?;

        let size = fs::metadata(&target).map(|m| m.len()).unwrap_or(0);
        if size < MIN_YTDLP_SIZE_BYTES {
            let _ = fs::remove_file(&target);
            return Err("File mesin yt-dlp tidak lengkap.".to_string());
        }
        prepare_executable(&target)
            .map_err(|e| format!("Gagal mengatur izin eksekusi yt-dlp: {e}"))?;
    } else {
        let _ = output
            .send(InstallEvent::Progress {
                status: "Mesin inti yt-dlp sudah tersedia.".to_string(),
                progress: 0.35,
            })
            .await;
    }

    if shutdown.load(Ordering::Relaxed) {
        return Ok(());
    }

    // Step 2: FFmpeg + FFprobe (35% -> 95%)
    if !system_has_ffmpeg() && !local_has_ffmpeg() {
        match spec.ffmpeg {
            FfmpegArchive::WinZip(url) => {
                let archive = dir.join("ffmpeg_temp.zip");
                download_file(
                    &client,
                    url,
                    &archive,
                    "FFmpeg & FFprobe",
                    0.35,
                    0.82,
                    output,
                    &shutdown,
                )
                .await?;

                let _ = output
                    .send(InstallEvent::Progress {
                        status: "Mengekstrak komponen FFmpeg...".to_string(),
                        progress: 0.88,
                    })
                    .await;

                let dest_dir = dir.clone();
                let archive_clone = archive.clone();
                let res = tokio::task::spawn_blocking(move || {
                    extract_btbn_zip(&archive_clone, &dest_dir)
                })
                .await
                .map_err(|e| format!("Gagal menjalankan ekstraksi: {e}"))?;
                let _ = fs::remove_file(&archive);
                res?;
            }
            FfmpegArchive::LinuxTarXz(url) => {
                let archive = dir.join("ffmpeg_temp.tar.xz");
                download_file(
                    &client,
                    url,
                    &archive,
                    "FFmpeg & FFprobe",
                    0.35,
                    0.82,
                    output,
                    &shutdown,
                )
                .await?;

                let _ = output
                    .send(InstallEvent::Progress {
                        status: "Mengekstrak komponen FFmpeg (tar.xz)...".to_string(),
                        progress: 0.88,
                    })
                    .await;

                let dest_dir = dir.clone();
                let archive_clone = archive.clone();
                let res = tokio::task::spawn_blocking(move || {
                    extract_btbn_tar_xz(&archive_clone, &dest_dir)
                })
                .await
                .map_err(|e| format!("Gagal menjalankan ekstraksi: {e}"))?;
                let _ = fs::remove_file(&archive);
                res?;
            }
            FfmpegArchive::MacDualZip { ffmpeg, ffprobe } => {
                let ffmpeg_zip = dir.join("ffmpeg_mac.zip");
                let ffprobe_zip = dir.join("ffprobe_mac.zip");

                download_file(
                    &client,
                    ffmpeg,
                    &ffmpeg_zip,
                    "FFmpeg (macOS)",
                    0.35,
                    0.62,
                    output,
                    &shutdown,
                )
                .await?;

                download_file(
                    &client,
                    ffprobe,
                    &ffprobe_zip,
                    "FFprobe (macOS)",
                    0.62,
                    0.84,
                    output,
                    &shutdown,
                )
                .await?;

                let _ = output
                    .send(InstallEvent::Progress {
                        status: "Mengekstrak FFmpeg & FFprobe...".to_string(),
                        progress: 0.90,
                    })
                    .await;

                let ffmpeg_dest = local_ffmpeg_bin();
                let ffprobe_dest = local_ffprobe_bin();
                let fz = ffmpeg_zip.clone();
                let pz = ffprobe_zip.clone();

                let res = tokio::task::spawn_blocking(move || {
                    extract_single_binary_zip(&fz, "ffmpeg", &ffmpeg_dest)?;
                    extract_single_binary_zip(&pz, "ffprobe", &ffprobe_dest)?;
                    Ok::<(), String>(())
                })
                .await
                .map_err(|e| format!("Gagal mengekstrak arsip macOS: {e}"))?;

                let _ = fs::remove_file(&ffmpeg_zip);
                let _ = fs::remove_file(&ffprobe_zip);
                res?;
            }
        }

        if !local_has_ffmpeg() {
            return Err("Komponen FFmpeg hasil ekstraksi tidak lengkap.".to_string());
        }
    } else {
        let _ = output
            .send(InstallEvent::Progress {
                status: "FFmpeg sistem terdeteksi & siap digunakan.".to_string(),
                progress: 0.92,
            })
            .await;
    }

    if shutdown.load(Ordering::Relaxed) {
        return Ok(());
    }

    let _ = output
        .send(InstallEvent::Progress {
            status: "Semua komponen mesin siap!".to_string(),
            progress: 1.0,
        })
        .await;

    let _ = output.send(InstallEvent::Ready).await;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
async fn download_file(
    client: &reqwest::Client,
    url: &str,
    dest: &Path,
    label: &str,
    start_pct: f32,
    end_pct: f32,
    output: &mut mpsc::Sender<InstallEvent>,
    shutdown: &Arc<AtomicBool>,
) -> Result<(), String> {
    let resp =
        client.get(url).send().await.map_err(|_| {
            "Koneksi gagal! Periksa internet lalu klik 'Perbarui Mesin'.".to_string()
        })?;

    if !resp.status().is_success() {
        return Err(format!(
            "Server mengembalikan status {} saat mengunduh {label}.",
            resp.status()
        ));
    }

    let total_bytes = resp.content_length().unwrap_or(0);
    let tmp_path = dest.with_extension("download.tmp");

    let mut file = tokio::fs::File::create(&tmp_path)
        .await
        .map_err(|e| format!("Gagal membuat berkas sementara: {e}"))?;

    let mut stream = resp.bytes_stream();
    let mut downloaded: u64 = 0;
    let mut last_emit: Option<Instant> = None;

    while let Some(chunk_res) = stream.next().await {
        if shutdown.load(Ordering::Relaxed) {
            drop(file);
            let _ = tokio::fs::remove_file(&tmp_path).await;
            return Err("Dibatalkan saat keluar.".to_string());
        }

        let chunk = match chunk_res {
            Ok(c) => c,
            Err(_) => {
                drop(file);
                let _ = tokio::fs::remove_file(&tmp_path).await;
                return Err("Koneksi terputus saat mengunduh komponen mesin.".to_string());
            }
        };
        if let Err(e) = file.write_all(&chunk).await {
            drop(file);
            let _ = tokio::fs::remove_file(&tmp_path).await;
            return Err(format!("Gagal menulis berkas ke disk: {e}"));
        }
        downloaded += chunk.len() as u64;

        if last_emit.is_none_or(|t| t.elapsed() >= Duration::from_millis(75)) {
            last_emit = Some(Instant::now());
            let ratio = if total_bytes > 0 {
                (downloaded as f32 / total_bytes as f32).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let overall = start_pct + (end_pct - start_pct) * ratio;
            let status = if total_bytes > 0 {
                format!(
                    "Mengunduh {label}... ({} / {})",
                    format_size(downloaded as f64),
                    format_size(total_bytes as f64)
                )
            } else {
                format!("Mengunduh {label}... ({})", format_size(downloaded as f64))
            };
            let _ = output
                .send(InstallEvent::Progress {
                    status,
                    progress: overall,
                })
                .await;
        }
    }

    if let Err(e) = file.flush().await {
        drop(file);
        let _ = tokio::fs::remove_file(&tmp_path).await;
        return Err(format!("Gagal menyimpan berkas: {e}"));
    }
    drop(file);

    replace_file_atomic(&tmp_path, dest)?;

    Ok(())
}

fn replace_file_atomic(tmp_path: &Path, dest: &Path) -> Result<(), String> {
    if let Err(err) = fs::rename(tmp_path, dest) {
        let _ = fs::remove_file(dest);
        if let Err(err2) = fs::rename(tmp_path, dest) {
            let _ = fs::remove_file(tmp_path);
            return Err(format!("Gagal memindahkan berkas: {err} / {err2}"));
        }
    }
    Ok(())
}

fn write_extracted_atomic<R: io::Read>(
    reader: &mut R,
    dest_path: &Path,
    make_executable: bool,
) -> Result<(), String> {
    let mut tmp_name = dest_path
        .file_name()
        .map(|n| n.to_os_string())
        .unwrap_or_else(|| "bin".into());
    tmp_name.push(".extract.tmp");
    let tmp_path = dest_path
        .parent()
        .map(|p| p.join(&tmp_name))
        .unwrap_or_else(|| PathBuf::from(&tmp_name));

    let write_res = (|| -> Result<(), String> {
        let mut out = File::create(&tmp_path)
            .map_err(|e| format!("Gagal menulis {}: {e}", dest_path.display()))?;
        io::copy(reader, &mut out)
            .map_err(|e| format!("Gagal mengekstrak {}: {e}", dest_path.display()))?;
        drop(out);
        if make_executable {
            prepare_executable(&tmp_path)
                .map_err(|e| format!("Gagal mengatur izin {}: {e}", dest_path.display()))?;
        }
        replace_file_atomic(&tmp_path, dest_path)
    })();

    if write_res.is_err() {
        let _ = fs::remove_file(&tmp_path);
    }
    write_res
}

fn extract_btbn_zip(archive_path: &Path, dest_dir: &Path) -> Result<(), String> {
    let file = File::open(archive_path).map_err(|e| format!("Gagal membuka zip FFmpeg: {e}"))?;
    let mut zip = zip::ZipArchive::new(file)
        .map_err(|_| "Arsip FFmpeg rusak atau tidak valid.".to_string())?;

    let mut found_ffmpeg = false;
    let mut found_ffprobe = false;
    for i in 0..zip.len() {
        let mut entry = zip
            .by_index(i)
            .map_err(|e| format!("Gagal membaca isi zip: {e}"))?;
        if !entry.is_file() {
            continue;
        }
        let name = entry
            .name()
            .map_err(|e| format!("Nama entri zip tidak valid: {e}"))?
            .replace('\\', "/");
        if name.contains("/bin/") && (name.ends_with(".exe") || name.ends_with(".dll")) {
            let Some(file_name) = Path::new(&name).file_name() else {
                continue;
            };
            let out_path = dest_dir.join(file_name);
            write_extracted_atomic(&mut entry, &out_path, false)?;
            if file_name.eq_ignore_ascii_case("ffmpeg.exe") {
                found_ffmpeg = true;
            } else if file_name.eq_ignore_ascii_case("ffprobe.exe") {
                found_ffprobe = true;
            }
        }
    }

    if !found_ffmpeg || !found_ffprobe {
        return Err("Binary ffmpeg.exe/ffprobe.exe tidak lengkap di dalam arsip.".to_string());
    }
    Ok(())
}

fn extract_btbn_tar_xz(archive_path: &Path, dest_dir: &Path) -> Result<(), String> {
    let file = File::open(archive_path).map_err(|e| format!("Gagal membuka arsip tar.xz: {e}"))?;
    let xz = lzma_rust2::XzReader::new(BufReader::new(file), true);
    let mut archive = tar::Archive::new(xz);

    let mut found_ffmpeg = false;
    let mut found_ffprobe = false;

    let entries = archive
        .entries()
        .map_err(|e| format!("Arsip FFmpeg tar.xz tidak valid: {e}"))?;

    for entry_res in entries {
        let mut entry = entry_res.map_err(|e| format!("Gagal membaca entri tar: {e}"))?;
        if !entry.header().entry_type().is_file() {
            continue;
        }
        let path: PathBuf = entry
            .path()
            .map_err(|e| format!("Path entri tar tidak valid: {e}"))?
            .into_owned();
        let path_str = path.to_string_lossy().replace('\\', "/");

        if path_str.ends_with("/bin/ffmpeg") || path_str.ends_with("/bin/ffprobe") {
            let Some(fname) = path.file_name() else {
                continue;
            };
            let out_path = dest_dir.join(fname);
            write_extracted_atomic(&mut entry, &out_path, true)?;

            if fname == "ffmpeg" {
                found_ffmpeg = true;
            } else if fname == "ffprobe" {
                found_ffprobe = true;
            }
        }
    }

    if !found_ffmpeg || !found_ffprobe {
        return Err("Binary ffmpeg/ffprobe tidak ditemukan dalam arsip Linux.".to_string());
    }
    Ok(())
}

fn extract_single_binary_zip(
    archive_path: &Path,
    binary_name: &str,
    dest_path: &Path,
) -> Result<(), String> {
    let file =
        File::open(archive_path).map_err(|e| format!("Gagal membuka zip {binary_name}: {e}"))?;
    let mut zip = zip::ZipArchive::new(file)
        .map_err(|_| format!("Arsip {binary_name} rusak atau tidak valid."))?;

    for i in 0..zip.len() {
        let mut entry = zip
            .by_index(i)
            .map_err(|e| format!("Gagal membaca zip {binary_name}: {e}"))?;
        let name = entry
            .name()
            .map_err(|e| format!("Nama entri zip tidak valid: {e}"))?
            .replace('\\', "/");
        if entry.is_file()
            && Path::new(&name)
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n == binary_name)
        {
            write_extracted_atomic(&mut entry, dest_path, true)?;
            return Ok(());
        }
    }

    Err(format!("Binary {binary_name} tidak ditemukan dalam zip."))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::tempdir;
    use zip::write::SimpleFileOptions;

    #[test]
    fn extracts_windows_and_macos_ffmpeg_zips() {
        let dir = tempdir().unwrap();

        // Test BtbN Windows-style zip
        let win_zip = dir.path().join("win.zip");
        {
            let file = File::create(&win_zip).unwrap();
            let mut writer = zip::ZipWriter::new(file);
            writer
                .start_file("ffmpeg-master/bin/ffmpeg.exe", SimpleFileOptions::default())
                .unwrap();
            writer.write_all(b"fake-ffmpeg").unwrap();
            writer
                .start_file(
                    "ffmpeg-master/bin/ffprobe.exe",
                    SimpleFileOptions::default(),
                )
                .unwrap();
            writer.write_all(b"fake-ffprobe").unwrap();
            writer
                .start_file("ffmpeg-master/README.txt", SimpleFileOptions::default())
                .unwrap();
            writer.write_all(b"ignore-me").unwrap();
            writer.finish().unwrap();
        }
        let win_out = dir.path().join("win_out");
        fs::create_dir_all(&win_out).unwrap();
        extract_btbn_zip(&win_zip, &win_out).unwrap();
        assert_eq!(
            fs::read(win_out.join("ffmpeg.exe")).unwrap(),
            b"fake-ffmpeg"
        );
        assert_eq!(
            fs::read(win_out.join("ffprobe.exe")).unwrap(),
            b"fake-ffprobe"
        );
        assert!(!win_out.join("README.txt").exists());

        // Test macOS single-binary zip
        let mac_zip = dir.path().join("mac.zip");
        {
            let file = File::create(&mac_zip).unwrap();
            let mut writer = zip::ZipWriter::new(file);
            writer
                .start_file("ffmpeg", SimpleFileOptions::default())
                .unwrap();
            writer.write_all(b"mac-ffmpeg-bin").unwrap();
            writer.finish().unwrap();
        }
        let mac_dest = dir.path().join("ffmpeg_extracted");
        extract_single_binary_zip(&mac_zip, "ffmpeg", &mac_dest).unwrap();
        assert_eq!(fs::read(&mac_dest).unwrap(), b"mac-ffmpeg-bin");
    }

    #[test]
    fn extracts_linux_ffmpeg_tar_xz() {
        let dir = tempdir().unwrap();
        let archive_path = dir.path().join("ffmpeg-linux.tar.xz");

        {
            let file = File::create(&archive_path).unwrap();
            let xz = lzma_rust2::XzWriter::new(file, lzma_rust2::XzOptions::default()).unwrap();
            let mut builder = tar::Builder::new(xz);

            let append_bytes = |b: &mut tar::Builder<_>, path: &str, data: &[u8]| {
                let mut header = tar::Header::new_gnu();
                header.set_size(data.len() as u64);
                header.set_mode(0o755);
                header.set_cksum();
                b.append_data(&mut header, path, data).unwrap();
            };

            append_bytes(
                &mut builder,
                "ffmpeg-master/bin/ffmpeg",
                b"linux-ffmpeg-bin",
            );
            append_bytes(
                &mut builder,
                "ffmpeg-master/bin/ffprobe",
                b"linux-ffprobe-bin",
            );
            append_bytes(&mut builder, "ffmpeg-master/README.txt", b"ignore");

            let xz = builder.into_inner().unwrap();
            xz.finish().unwrap();
        }

        let out_dir = dir.path().join("linux_out");
        fs::create_dir_all(&out_dir).unwrap();
        extract_btbn_tar_xz(&archive_path, &out_dir).unwrap();

        assert_eq!(
            fs::read(out_dir.join("ffmpeg")).unwrap(),
            b"linux-ffmpeg-bin"
        );
        assert_eq!(
            fs::read(out_dir.join("ffprobe")).unwrap(),
            b"linux-ffprobe-bin"
        );
        assert!(!out_dir.join("README.txt").exists());
        assert!(!out_dir.join("ffmpeg.extract.tmp").exists());
    }
}
