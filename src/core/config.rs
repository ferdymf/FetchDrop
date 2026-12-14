use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DownloadMode {
    #[default]
    Video,
    Audio,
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

pub fn format_folder_label(path: &Path) -> String {
    let display = if let Some(home) = dirs::home_dir() {
        let canonical_p = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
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
        strip_windows_verbatim_prefix(&path.to_string_lossy())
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

    #[test]
    fn truncates_long_folder_labels() {
        let long =
            Path::new("/very/deep/nested/directory/structure/for/fetchdrop/downloads/archive");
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
