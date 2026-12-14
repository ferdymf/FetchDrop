#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod core;
mod engine;
mod platform;
mod ui;

use iced::{Font, Size, window};

use crate::platform::lock::{SingleInstanceLock, show_lock_warning};
use crate::platform::logging::init_logging;
use crate::ui::app::FetchDropApp;
use crate::ui::icons::ICON_PNG_BYTES;
use crate::ui::theme::app_theme;

fn main() -> iced::Result {
    init_logging();

    let _instance_lock = match SingleInstanceLock::acquire() {
        Ok(lock) => lock,
        Err(err) => {
            show_lock_warning(&err);
            return Ok(());
        }
    };

    let icon = image::load_from_memory_with_format(ICON_PNG_BYTES, image::ImageFormat::Png)
        .ok()
        .and_then(|img| {
            let rgba = img.to_rgba8();
            let (w, h) = rgba.dimensions();
            window::icon::from_rgba(rgba.into_raw(), w, h).ok()
        });

    iced::application(FetchDropApp::boot, FetchDropApp::update, FetchDropApp::view)
        .title(FetchDropApp::title)
        .subscription(FetchDropApp::subscription)
        .theme(|_state: &FetchDropApp| app_theme())
        .default_font(Font::with_name("Fira Sans"))
        .antialiasing(true)
        .window(window::Settings {
            size: Size::new(780.0, 470.0),
            min_size: Some(Size::new(700.0, 440.0)),
            position: window::Position::Centered,
            resizable: true,
            exit_on_close_request: false,
            icon,
            #[cfg(target_os = "linux")]
            platform_specific: window::settings::PlatformSpecific {
                application_id: "fetchdrop".to_string(),
                ..window::settings::PlatformSpecific::default()
            },
            ..window::Settings::default()
        })
        .run()
}
