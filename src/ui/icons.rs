use iced::widget::{image, svg};
use iced::{Color, Length};
use std::sync::LazyLock;

pub const ICON_PNG_BYTES: &[u8] = include_bytes!("../../assets/icon.png");

static APP_LOGO_HANDLE: LazyLock<Option<image::Handle>> = LazyLock::new(|| {
    let img =
        ::image::load_from_memory_with_format(ICON_PNG_BYTES, ::image::ImageFormat::Png).ok()?;
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    Some(image::Handle::from_rgba(w, h, rgba.into_raw()))
});

pub fn app_logo_handle() -> Option<image::Handle> {
    APP_LOGO_HANDLE.clone()
}

const SVG_BOLT: &[u8] = include_bytes!("../../assets/icons/bolt.svg");
const SVG_VIDEO: &[u8] = include_bytes!("../../assets/icons/video.svg");
const SVG_MUSIC: &[u8] = include_bytes!("../../assets/icons/music.svg");
const SVG_PASTE: &[u8] = include_bytes!("../../assets/icons/paste.svg");
const SVG_CLEAR: &[u8] = include_bytes!("../../assets/icons/clear.svg");
const SVG_SEARCH: &[u8] = include_bytes!("../../assets/icons/search.svg");
const SVG_FOLDER: &[u8] = include_bytes!("../../assets/icons/folder.svg");
const SVG_DOWNLOAD: &[u8] = include_bytes!("../../assets/icons/download.svg");
const SVG_STOP: &[u8] = include_bytes!("../../assets/icons/stop.svg");
const SVG_REFRESH: &[u8] = include_bytes!("../../assets/icons/refresh.svg");
const SVG_CHECK: &[u8] = include_bytes!("../../assets/icons/check.svg");
const SVG_ALERT: &[u8] = include_bytes!("../../assets/icons/alert.svg");
const SVG_FILM: &[u8] = include_bytes!("../../assets/icons/film.svg");

#[derive(Debug, Clone, Copy)]
pub enum IconKind {
    Bolt,
    Video,
    Music,
    Paste,
    Clear,
    Search,
    Folder,
    Download,
    Stop,
    Refresh,
    Check,
    Alert,
    Film,
}

impl IconKind {
    fn bytes(self) -> &'static [u8] {
        match self {
            Self::Bolt => SVG_BOLT,
            Self::Video => SVG_VIDEO,
            Self::Music => SVG_MUSIC,
            Self::Paste => SVG_PASTE,
            Self::Clear => SVG_CLEAR,
            Self::Search => SVG_SEARCH,
            Self::Folder => SVG_FOLDER,
            Self::Download => SVG_DOWNLOAD,
            Self::Stop => SVG_STOP,
            Self::Refresh => SVG_REFRESH,
            Self::Check => SVG_CHECK,
            Self::Alert => SVG_ALERT,
            Self::Film => SVG_FILM,
        }
    }
}

pub fn icon<'a>(kind: IconKind, size: f32, color: Color) -> svg::Svg<'a> {
    svg(svg::Handle::from_memory(kind.bytes()))
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .style(move |_theme, _status| svg::Style { color: Some(color) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_app_logo_decodes() {
        assert!(app_logo_handle().is_some());
    }
}
