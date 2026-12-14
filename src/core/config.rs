use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

use crate::engine::paths::{config_file, dependency_dir};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum DownloadMode {
    #[default]
    Video,
    Audio,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct AppConfig {
    pub download_folder: String,
    pub last_quality: String,
    pub last_container: String,
    pub last_mode: DownloadMode,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            download_folder: default_download_folder().to_string_lossy().into_owned(),
            last_quality: "Best".to_string(),
            last_container: "Format Asli".to_string(),
            last_mode: DownloadMode::Video,
        }
    }
}

pub fn default_download_folder() -> PathBuf {
    if let Some(dl) = dirs::download_dir()
        && dl.is_dir()
    {
        return dl;
    }
    if let Some(home) = dirs::home_dir() {
        return home.join("Downloads");
    }
    PathBuf::from(".")
}

pub fn load_config() -> AppConfig {
    load_config_from(&config_file())
}

pub fn load_config_from(path: &Path) -> AppConfig {
    let mut cfg = AppConfig::default();

    if path.exists() {
        match fs::read_to_string(path) {
            Ok(raw) => match serde_json::from_str::<AppConfig>(&raw) {
                Ok(parsed) => cfg = parsed,
                Err(err) => log::warn!("Gagal mengurai konfigurasi: {err}"),
            },
            Err(err) => log::warn!("Gagal membaca konfigurasi: {err}"),
        }
    }

    if !Path::new(&cfg.download_folder).is_dir() {
        cfg.download_folder = default_download_folder().to_string_lossy().into_owned();
    }

    cfg
}

pub fn save_config(cfg: &AppConfig) -> bool {
    save_config_to(&dependency_dir(), &config_file(), cfg)
}

pub fn save_config_to(dir: &Path, path: &Path, cfg: &AppConfig) -> bool {
    if let Err(err) = fs::create_dir_all(dir) {
        log::error!("Gagal membuat folder konfigurasi: {err}");
        return false;
    }

    let tmp_path = path.with_extension("tmp");
    let json = match serde_json::to_string_pretty(cfg) {
        Ok(s) => s,
        Err(err) => {
            log::error!("Gagal serialisasi konfigurasi: {err}");
            return false;
        }
    };

    if let Err(err) = fs::write(&tmp_path, json) {
        log::error!("Gagal menulis konfigurasi sementara: {err}");
        return false;
    }

    if let Err(err) = fs::rename(&tmp_path, path) {
        // Fallback for Windows if rename over existing target fails in rare cases
        let _ = fs::remove_file(path);
        if let Err(err2) = fs::rename(&tmp_path, path) {
            log::error!("Gagal mengganti berkas konfigurasi: {err} / {err2}");
            let _ = fs::remove_file(&tmp_path);
            return false;
        }
    }

    true
}

fn strip_windows_verbatim_prefix(raw: &str) -> String {
    let normalized = raw.replace('\\', "/");
    if let Some(unc) = normalized.strip_prefix("//?/UNC/") {
        format!("//{unc}")
    } else if let Some(rest) = normalized.strip_prefix("//?/") {
        rest.to_string()
    } else {
        normalized
    }
}

pub fn format_folder_label(path: &str) -> String {
    let display = if let Some(home) = dirs::home_dir() {
        let p = Path::new(path);
        let canonical_p = fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
        let canonical_h = fs::canonicalize(&home).unwrap_or(home);
        if let Ok(rel) = canonical_p.strip_prefix(&canonical_h) {
            let rel_s = rel.to_string_lossy().replace('\\', "/");
            if rel_s.is_empty() {
                "~".to_string()
            } else {
                format!("~/{rel_s}")
            }
        } else {
            strip_windows_verbatim_prefix(&canonical_p.to_string_lossy())
        }
    } else {
        strip_windows_verbatim_prefix(path)
    };

    let char_count = display.chars().count();
    if char_count <= 44 {
        return display;
    }

    let parts: Vec<&str> = display.split('/').filter(|s| !s.is_empty()).collect();
    if parts.len() >= 3 {
        format!("…/{}/{}", parts[parts.len() - 2], parts[parts.len() - 1])
    } else if parts.len() == 2 {
        format!("…/{}", parts[1])
    } else {
        let tail: String = display
            .chars()
            .rev()
            .take(41)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        format!("…{tail}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn roundtrip_v1_compatible_config() {
        let dir = tempdir().unwrap();
        let cfg_path = dir.path().join(".fetchdrop_config.json");
        let existing_folder = dir.path().to_string_lossy().into_owned();

        // Simulate a v1 Python-generated config file
        let v1_json = serde_json::json!({
            "download_folder": existing_folder,
            "last_quality": "1080p",
            "last_container": "MP4",
            "last_mode": "audio",
            "download_count": 42
        });
        fs::write(&cfg_path, serde_json::to_string_pretty(&v1_json).unwrap()).unwrap();

        let loaded = load_config_from(&cfg_path);
        assert_eq!(loaded.download_folder, existing_folder);
        assert_eq!(loaded.last_quality, "1080p");
        assert_eq!(loaded.last_container, "MP4");
        assert_eq!(loaded.last_mode, DownloadMode::Audio);

        let mut updated = loaded;
        updated.last_quality = "4K (2160p)".to_string();
        updated.last_mode = DownloadMode::Video;
        assert!(save_config_to(dir.path(), &cfg_path, &updated));

        let reloaded = load_config_from(&cfg_path);
        assert_eq!(reloaded.last_quality, "4K (2160p)");
        assert_eq!(reloaded.last_mode, DownloadMode::Video);
    }

    #[test]
    fn truncates_long_folder_labels() {
        let long = "/very/deep/nested/directory/structure/for/fetchdrop/downloads/archive";
        let formatted = format_folder_label(long);
        assert!(formatted.starts_with("…/"));
        assert!(formatted.ends_with("downloads/archive"));
    }

    #[test]
    fn strips_windows_verbatim_prefix() {
        assert_eq!(strip_windows_verbatim_prefix(r"\\?\D:\Videos"), "D:/Videos");
        assert_eq!(
            strip_windows_verbatim_prefix(r"\\?\UNC\nas\media"),
            "//nas/media"
        );
    }
}
