use iced::widget::{image, stack};
use iced::{Element, Event, Subscription, Task, event, keyboard, window};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::core::cleanup::{CleanupContext, cleanup_partial_files};
use crate::core::config::{
    AppConfig, DownloadMode, format_folder_label, load_config, save_config,
};
use crate::core::format::{
    AUDIO_QUALITY_OPTIONS, VIDEO_QUALITY_OPTIONS, detect_platform, is_valid_url,
};
use crate::engine::downloader::{
    DownloadEvent, DownloadRequest, download_stream, update_ytdlp_engine,
};
use crate::engine::installer::{InstallEvent, install_dependencies_stream};
use crate::engine::metadata::{MediaInfo, fetch_media_info};
use crate::engine::paths::{engine_is_ready, ensure_cached_icon_png, has_valid_ytdlp};
use crate::platform::{clipboard, notify, process};
use crate::ui::icons::ICON_PNG_BYTES;
use crate::ui::{splash, views};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusTone {
    Neutral,
    Success,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipboardPurpose {
    FocusAutoDetect,
    ManualPaste,
}

#[derive(Debug, Clone)]
pub enum Message {
    // Lifecycle & Global Events
    Tick(Instant),
    WindowFocused,
    CloseRequested,
    GlobalPasteShortcut,
    EscapePressed,
    ClipboardRead {
        purpose: ClipboardPurpose,
        text: Option<String>,
    },

    // Engine Installer / Splash
    EngineInstallEvent(InstallEvent),
    RetryEngineInstall,
    DismissSplash,

    // Mode & Configuration
    SelectMode(DownloadMode),
    VideoQualityChanged(String),
    AudioQualityChanged(String),
    ContainerChanged(String),

    // URL & Metadata
    UrlChanged(String),
    PasteUrl,
    ClearUrl,
    CheckMedia,
    MediaInfoLoaded {
        token: u64,
        result: Result<Box<MediaInfo>, String>,
    },

    // Download Controls
    StartDownload,
    CancelDownload,
    DownloadEvent(DownloadEvent),

    // Folder & Updater
    OpenOutputFolder,
    PickOutputFolder,
    OutputFolderPicked(Option<PathBuf>),
    UpdateEngine,
    EngineUpdateFinished(Result<String, String>),

    // Close Modal
    ConfirmForceExit,
    ForceExitReady,
    DismissModal,
}

pub struct FetchDropApp {
    pub config: AppConfig,
    pub folder_label: String,
    pub mode: DownloadMode,

    // Engine state
    pub engine_ready: bool,
    pub show_splash: bool,
    pub splash_status: String,
    pub splash_target: f32,
    pub splash_display: f32,
    pub splash_error: Option<String>,
    pub is_updating_engine: bool,

    // Input & media metadata
    pub url_input: String,
    pub is_fetching_info: bool,
    pub fetch_token: u64,
    pub media_info: Option<MediaInfo>,
    pub thumbnail_handle: Option<image::Handle>,
    pub info_error: Option<String>,

    // Format selections
    pub available_resolutions: Vec<String>,
    pub selected_video_quality: String,
    pub selected_audio_quality: String,
    pub selected_container: String,

    // Download state
    pub is_downloading: bool,
    pub cancel_flag: Arc<AtomicBool>,
    pub shutdown_flag: Arc<AtomicBool>,
    pub active_pid: Option<u32>,
    pub cleanup_slot: Arc<Mutex<Option<CleanupContext>>>,

    // Progress & visual feedback
    pub status_text: String,
    pub status_tone: StatusTone,
    pub target_progress: f32,
    pub display_progress: f32,
    pub last_tick: Option<Instant>,

    // Clipboard dedup & close confirmation modal
    pub last_clipboard: String,
    pub confirm_close_modal: bool,
    pub is_exiting: bool,
}

impl FetchDropApp {
    pub fn boot() -> (Self, Task<Message>) {
        ensure_cached_icon_png(ICON_PNG_BYTES);

        let config = load_config();
        let folder_label = format_folder_label(&config.download_folder);
        let mode = config.last_mode;
        let ready = engine_is_ready();

        let default_resolutions = default_video_resolutions();

        let selected_video_quality = if default_resolutions.contains(&config.last_quality) {
            config.last_quality.clone()
        } else {
            "Best".to_string()
        };

        let selected_audio_quality = if AUDIO_QUALITY_OPTIONS
            .iter()
            .any(|opt| *opt == config.last_quality)
        {
            config.last_quality.clone()
        } else {
            "320 kbps".to_string()
        };

        let selected_container = match config.last_container.as_str() {
            "MP4" | "MKV" | "Format Asli" => config.last_container.clone(),
            _ => "Format Asli".to_string(),
        };

        let shutdown_flag = Arc::new(AtomicBool::new(false));
        let (status_text, status_tone) = if ready {
            ("Siap mengunduh".to_string(), StatusTone::Neutral)
        } else {
            (
                "Menyiapkan komponen mesin pengunduh...".to_string(),
                StatusTone::Neutral,
            )
        };

        let app = Self {
            config,
            folder_label,
            mode,
            engine_ready: ready,
            show_splash: !ready,
            splash_status: "Memeriksa komponen sistem...".to_string(),
            splash_target: 0.05,
            splash_display: 0.0,
            splash_error: None,
            is_updating_engine: false,
            url_input: String::new(),
            is_fetching_info: false,
            fetch_token: 0,
            media_info: None,
            thumbnail_handle: None,
            info_error: None,
            available_resolutions: default_resolutions,
            selected_video_quality,
            selected_audio_quality,
            selected_container,
            is_downloading: false,
            cancel_flag: Arc::new(AtomicBool::new(false)),
            shutdown_flag: shutdown_flag.clone(),
            active_pid: None,
            cleanup_slot: Arc::new(Mutex::new(None)),
            status_text,
            status_tone,
            target_progress: 0.0,
            display_progress: 0.0,
            last_tick: None,
            last_clipboard: String::new(),
            confirm_close_modal: false,
            is_exiting: false,
        };

        let init_task = if ready {
            Task::none()
        } else {
            Task::run(
                install_dependencies_stream(shutdown_flag),
                Message::EngineInstallEvent,
            )
        };

        (app, init_task)
    }

    pub fn title(&self) -> String {
        "FetchDrop — Universal Media Downloader".to_string()
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Tick(now) => {
                let dt = self
                    .last_tick
                    .map(|prev| now.duration_since(prev).as_secs_f32().clamp(0.001, 0.05))
                    .unwrap_or(0.016);
                self.last_tick = Some(now);

                let smooth = 1.0 - (-12.0 * dt).exp();
                let diff = self.target_progress - self.display_progress;
                if diff.abs() > 0.001 {
                    self.display_progress = (self.display_progress + diff * smooth).clamp(0.0, 1.0);
                } else {
                    self.display_progress = self.target_progress;
                }

                if self.show_splash {
                    let sdiff = self.splash_target - self.splash_display;
                    if sdiff.abs() > 0.001 {
                        self.splash_display = (self.splash_display + sdiff * smooth).clamp(0.0, 1.0);
                    } else {
                        self.splash_display = self.splash_target;
                    }
                }

                if !self.needs_animation() {
                    self.last_tick = None;
                }

                Task::none()
            }

            Message::WindowFocused => {
                if self.clipboard_blocked() {
                    return Task::none();
                }
                read_clipboard_async(ClipboardPurpose::FocusAutoDetect)
            }

            Message::GlobalPasteShortcut | Message::PasteUrl => {
                if self.clipboard_blocked() {
                    return Task::none();
                }
                read_clipboard_async(ClipboardPurpose::ManualPaste)
            }

            Message::ClipboardRead { purpose, text } => {
                if self.clipboard_blocked() {
                    return Task::none();
                }
                let Some(clip) = text else {
                    return Task::none();
                };

                match purpose {
                    ClipboardPurpose::FocusAutoDetect => {
                        if clip != self.last_clipboard
                            && is_valid_url(&clip)
                            && clip != self.url_input.trim()
                        {
                            self.last_clipboard = clip.clone();
                            self.url_input = clip;
                            self.fetch_token += 1;
                            self.is_fetching_info = false;
                            self.reset_media_state();
                            if self.engine_ready {
                                return self.start_media_check();
                            }
                        }
                    }
                    ClipboardPurpose::ManualPaste => {
                        let changed = clip != self.url_input.trim();
                        self.url_input = clip.clone();
                        self.last_clipboard = clip;
                        if changed {
                            self.fetch_token += 1;
                            self.is_fetching_info = false;
                            self.reset_media_state();
                        }
                        if is_valid_url(&self.url_input)
                            && self.engine_ready
                            && !self.is_fetching_info
                        {
                            return self.start_media_check();
                        }
                    }
                }
                Task::none()
            }

            Message::EscapePressed => {
                if !self.is_exiting {
                    self.confirm_close_modal = false;
                }
                Task::none()
            }

            Message::CloseRequested => {
                if self.is_exiting {
                    Task::none()
                } else if self.is_downloading {
                    self.confirm_close_modal = true;
                    Task::none()
                } else {
                    self.shutdown_flag.store(true, Ordering::Relaxed);
                    self.persist_config();
                    iced::exit()
                }
            }

            Message::ConfirmForceExit => {
                if self.is_exiting {
                    return Task::none();
                }
                self.is_exiting = true;
                self.shutdown_flag.store(true, Ordering::Relaxed);
                self.cancel_flag.store(true, Ordering::Relaxed);
                self.persist_config();

                let pid = self.active_pid.take();
                let cleanup_slot = self.cleanup_slot.clone();

                Task::perform(
                    async move {
                        if let Some(p) = pid {
                            let _ =
                                tokio::task::spawn_blocking(move || process::terminate_process_tree(p))
                                    .await;
                        }
                        tokio::time::sleep(Duration::from_millis(600)).await;
                        let ctx = cleanup_slot.lock().ok().and_then(|mut g| g.take());
                        if let Some(ctx) = ctx {
                            cleanup_partial_files(&ctx).await;
                        }
                    },
                    |()| Message::ForceExitReady,
                )
            }

            Message::ForceExitReady => iced::exit(),

            Message::EngineInstallEvent(evt) => match evt {
                InstallEvent::Progress { status, progress } => {
                    self.splash_status = status;
                    self.splash_target = progress.clamp(0.0, 1.0);
                    self.splash_error = None;
                    Task::none()
                }
                InstallEvent::Ready => {
                    self.engine_ready = true;
                    self.splash_target = 1.0;
                    self.splash_display = 1.0;
                    self.splash_status = "Semua komponen mesin siap!".to_string();
                    self.splash_error = None;
                    self.set_status(
                        "Sistem siap. Masukkan URL untuk memulai.",
                        StatusTone::Success,
                        Some(0.0),
                    );
                    Task::perform(
                        async {
                            tokio::time::sleep(Duration::from_millis(650)).await;
                        },
                        |_| Message::DismissSplash,
                    )
                }
                InstallEvent::Failed(err) => {
                    self.splash_error = Some(err.clone());
                    self.splash_target = 0.0;
                    self.set_status(err, StatusTone::Error, Some(0.0));
                    Task::none()
                }
            },

            Message::RetryEngineInstall => {
                self.show_splash = true;
                self.splash_error = None;
                self.splash_status = "Menghubungkan ulang untuk mengunduh mesin...".to_string();
                self.splash_target = 0.05;
                self.splash_display = 0.0;
                Task::run(
                    install_dependencies_stream(self.shutdown_flag.clone()),
                    Message::EngineInstallEvent,
                )
            }

            Message::DismissSplash => {
                self.show_splash = false;
                Task::none()
            }

            Message::SelectMode(mode) => {
                if self.is_downloading || self.is_exiting || self.mode == mode {
                    return Task::none();
                }
                self.mode = mode;
                self.fetch_token += 1;
                self.is_fetching_info = false;
                self.reset_media_state();
                self.persist_config();
                Task::none()
            }

            Message::VideoQualityChanged(q) => {
                if self.is_downloading || self.is_exiting {
                    return Task::none();
                }
                self.selected_video_quality = q;
                self.persist_config();
                Task::none()
            }

            Message::AudioQualityChanged(q) => {
                if self.is_downloading || self.is_exiting {
                    return Task::none();
                }
                self.selected_audio_quality = q;
                self.persist_config();
                Task::none()
            }

            Message::ContainerChanged(c) => {
                if self.is_downloading || self.is_exiting {
                    return Task::none();
                }
                self.selected_container = c;
                self.persist_config();
                Task::none()
            }

            Message::UrlChanged(val) => {
                if self.is_downloading || self.is_exiting {
                    return Task::none();
                }
                self.url_input = val;
                let stale_media = self
                    .media_info
                    .as_ref()
                    .is_some_and(|info| info.url != self.url_input.trim());
                if stale_media || self.info_error.is_some() || self.is_fetching_info {
                    self.fetch_token += 1;
                    self.is_fetching_info = false;
                    self.reset_media_state();
                }
                Task::none()
            }

            Message::ClearUrl => {
                if self.is_downloading || self.is_exiting {
                    return Task::none();
                }
                self.url_input.clear();
                self.fetch_token += 1;
                self.is_fetching_info = false;
                self.reset_media_state();
                Task::none()
            }

            Message::CheckMedia => self.start_media_check(),

            Message::MediaInfoLoaded { token, result } => {
                if token != self.fetch_token {
                    return Task::none();
                }
                self.is_fetching_info = false;

                match result {
                    Ok(info) => {
                        let mut info = *info;
                        if self.mode == DownloadMode::Video && !info.available_resolutions.is_empty()
                        {
                            self.available_resolutions = info.available_resolutions.clone();
                            if !self
                                .available_resolutions
                                .contains(&self.selected_video_quality)
                            {
                                self.selected_video_quality =
                                    self.available_resolutions[0].clone();
                            }
                        }

                        self.thumbnail_handle = info.thumbnail.take().map(|px| {
                            image::Handle::from_rgba(px.width, px.height, px.rgba)
                        });
                        self.media_info = Some(info);
                        self.info_error = None;
                        self.set_status(
                            "Info media siap. Klik tombol unduh untuk memulai.",
                            StatusTone::Success,
                            Some(1.0),
                        );
                    }
                    Err(err) => {
                        self.reset_media_state();
                        self.info_error = Some(err.clone());
                        self.set_status(err, StatusTone::Error, Some(0.0));
                    }
                }
                Task::none()
            }

            Message::StartDownload => {
                let Some(url) = self.media_info.as_ref().map(|info| info.url.clone()) else {
                    return Task::none();
                };
                if self.is_downloading
                    || !self.engine_ready
                    || self.is_updating_engine
                    || self.is_exiting
                {
                    return Task::none();
                }

                self.is_downloading = true;
                self.cancel_flag = Arc::new(AtomicBool::new(false));
                self.active_pid = None;
                self.display_progress = 0.0;
                self.target_progress = 0.0;
                self.set_status(
                    "Menyiapkan instruksi unduhan...",
                    StatusTone::Neutral,
                    Some(0.0),
                );

                let quality = match self.mode {
                    DownloadMode::Video => self.selected_video_quality.clone(),
                    DownloadMode::Audio => self.selected_audio_quality.clone(),
                };

                let req = DownloadRequest {
                    url,
                    folder: PathBuf::from(&self.config.download_folder),
                    mode: self.mode,
                    quality,
                    container: self.selected_container.clone(),
                };

                Task::run(
                    download_stream(req, self.cancel_flag.clone(), self.cleanup_slot.clone()),
                    Message::DownloadEvent,
                )
            }

            Message::CancelDownload => {
                if !self.is_downloading || self.is_exiting {
                    return Task::none();
                }
                self.cancel_flag.store(true, Ordering::Relaxed);
                self.set_status("Membatalkan unduhan...", StatusTone::Error, Some(0.0));
                if let Some(pid) = self.active_pid.take() {
                    std::thread::spawn(move || process::terminate_process_tree(pid));
                }
                Task::none()
            }

            Message::DownloadEvent(evt) => match evt {
                DownloadEvent::Started { pid } => {
                    if self.cancel_flag.load(Ordering::Relaxed) {
                        if let Some(p) = pid {
                            std::thread::spawn(move || process::terminate_process_tree(p));
                        }
                        self.active_pid = None;
                    } else {
                        self.active_pid = pid;
                    }
                    Task::none()
                }
                DownloadEvent::Progress { ratio, status } => {
                    if !self.cancel_flag.load(Ordering::Relaxed) {
                        self.set_status(status, StatusTone::Neutral, Some(ratio));
                    }
                    Task::none()
                }
                DownloadEvent::Stage { ratio, status } => {
                    if !self.cancel_flag.load(Ordering::Relaxed) {
                        self.set_status(status, StatusTone::Neutral, Some(ratio));
                    }
                    Task::none()
                }
                DownloadEvent::Completed => {
                    self.is_downloading = false;
                    self.active_pid = None;

                    let title_short: String = self
                        .media_info
                        .as_ref()
                        .map(|m| m.title.chars().take(54).collect())
                        .unwrap_or_else(|| "Media".to_string());
                    notify::send_notification(
                        "FetchDrop — Unduhan Selesai",
                        format!("Tersimpan: {title_short}"),
                    );

                    self.set_status(
                        "Berkas berhasil disimpan ke folder tujuan.",
                        StatusTone::Success,
                        Some(1.0),
                    );
                    Task::none()
                }
                DownloadEvent::Cancelled => {
                    self.is_downloading = false;
                    self.active_pid = None;
                    self.set_status(
                        "Unduhan dibatalkan dan file sementara dibersihkan.",
                        StatusTone::Error,
                        Some(0.0),
                    );
                    Task::none()
                }
                DownloadEvent::Failed(err) => {
                    self.is_downloading = false;
                    self.active_pid = None;
                    self.set_status(err, StatusTone::Error, Some(0.0));
                    Task::none()
                }
            },

            Message::OpenOutputFolder => {
                let folder = PathBuf::from(&self.config.download_folder);
                if folder.is_dir() {
                    if let Err(err) = open::that(&folder) {
                        log::warn!("Gagal membuka folder {}: {err}", folder.display());
                        self.set_status(
                            "Gagal membuka folder tujuan di file manager.",
                            StatusTone::Error,
                            None,
                        );
                    }
                } else {
                    self.set_status(
                        "Folder tujuan tidak ditemukan.",
                        StatusTone::Error,
                        None,
                    );
                }
                Task::none()
            }

            Message::PickOutputFolder => {
                if self.is_downloading || self.is_exiting {
                    return Task::none();
                }
                let initial = PathBuf::from(&self.config.download_folder);
                Task::perform(
                    async move {
                        let mut dialog = rfd::AsyncFileDialog::new()
                            .set_title("Pilih Folder Penyimpanan FetchDrop");
                        if initial.is_dir() {
                            dialog = dialog.set_directory(&initial);
                        }
                        dialog.pick_folder().await.map(|h| h.path().to_path_buf())
                    },
                    Message::OutputFolderPicked,
                )
            }

            Message::OutputFolderPicked(picked) => {
                if let Some(path) = picked
                    && path.is_dir()
                {
                    self.config.download_folder = path.to_string_lossy().into_owned();
                    self.folder_label = format_folder_label(&self.config.download_folder);
                    self.persist_config();
                }
                Task::none()
            }

            Message::UpdateEngine => {
                if self.is_downloading
                    || self.is_fetching_info
                    || self.is_updating_engine
                    || self.is_exiting
                {
                    return Task::none();
                }
                if !has_valid_ytdlp() || !engine_is_ready() {
                    return self.update(Message::RetryEngineInstall);
                }

                self.is_updating_engine = true;
                self.set_status(
                    "Memeriksa pembaruan mesin yt-dlp...",
                    StatusTone::Neutral,
                    Some(0.5),
                );
                Task::perform(update_ytdlp_engine(), Message::EngineUpdateFinished)
            }

            Message::EngineUpdateFinished(result) => {
                self.is_updating_engine = false;
                match result {
                    Ok(msg) => self.set_status(msg, StatusTone::Success, Some(0.0)),
                    Err(err) => self.set_status(err, StatusTone::Error, Some(0.0)),
                }
                Task::none()
            }

            Message::DismissModal => {
                if !self.is_exiting {
                    self.confirm_close_modal = false;
                }
                Task::none()
            }
        }
    }

    pub fn view(&self) -> Element<'_, Message> {
        let base = views::view_main(self);

        if self.show_splash {
            let overlay = splash::view_splash(
                &self.splash_status,
                self.splash_display,
                self.splash_error.as_deref(),
            );
            return stack![base, overlay].into();
        }

        if self.confirm_close_modal {
            return stack![base, views::view_close_modal(self.is_exiting)].into();
        }

        base
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let events = event::listen_with(|evt, status, _id| match evt {
            Event::Window(window::Event::Focused) => Some(Message::WindowFocused),
            Event::Window(window::Event::CloseRequested) => Some(Message::CloseRequested),
            Event::Keyboard(keyboard::Event::KeyPressed {
                key, modifiers, ..
            }) => {
                if key == keyboard::Key::Named(keyboard::key::Named::Escape) {
                    return Some(Message::EscapePressed);
                }
                if status == event::Status::Ignored
                    && modifiers.command()
                    && matches!(key.as_ref(), keyboard::Key::Character("v" | "V"))
                {
                    return Some(Message::GlobalPasteShortcut);
                }
                None
            }
            _ => None,
        });

        if self.needs_animation() {
            Subscription::batch([events, window::frames().map(Message::Tick)])
        } else {
            events
        }
    }

    fn clipboard_blocked(&self) -> bool {
        self.is_downloading
            || self.show_splash
            || self.confirm_close_modal
            || self.is_updating_engine
            || self.is_exiting
    }

    fn needs_animation(&self) -> bool {
        (self.target_progress - self.display_progress).abs() > 0.001
            || (self.show_splash && (self.splash_target - self.splash_display).abs() > 0.001)
    }

    fn start_media_check(&mut self) -> Task<Message> {
        let url = self.url_input.trim().to_string();
        if url.is_empty()
            || !self.engine_ready
            || self.is_downloading
            || self.is_fetching_info
            || self.is_updating_engine
            || self.is_exiting
        {
            return Task::none();
        }

        let Some(platform) = detect_platform(&url) else {
            self.set_status(
                "Platform tidak didukung. Gunakan tautan YouTube, TikTok, Instagram, atau X.",
                StatusTone::Error,
                Some(0.0),
            );
            return Task::none();
        };

        self.fetch_token += 1;
        let token = self.fetch_token;
        self.is_fetching_info = true;
        self.info_error = None;
        self.set_status(
            format!("Menganalisis stream dari {}...", platform.label()),
            StatusTone::Neutral,
            Some(0.22),
        );

        Task::perform(fetch_media_info(url, platform), move |result| {
            Message::MediaInfoLoaded {
                token,
                result: result.map(Box::new),
            }
        })
    }

    fn reset_media_state(&mut self) {
        self.media_info = None;
        self.thumbnail_handle = None;
        self.info_error = None;
        self.available_resolutions = default_video_resolutions();
        if !self
            .available_resolutions
            .contains(&self.selected_video_quality)
        {
            self.selected_video_quality = "Best".to_string();
        }
        self.set_status("Siap mengunduh", StatusTone::Neutral, Some(0.0));
    }

    fn set_status(
        &mut self,
        text: impl Into<String>,
        tone: StatusTone,
        progress: Option<f32>,
    ) {
        self.status_text = text.into();
        self.status_tone = tone;
        if let Some(p) = progress {
            self.target_progress = p.clamp(0.0, 1.0);
        }
    }

    fn persist_config(&mut self) {
        self.config.last_mode = self.mode;
        self.config.last_quality = match self.mode {
            DownloadMode::Video => self.selected_video_quality.clone(),
            DownloadMode::Audio => self.selected_audio_quality.clone(),
        };
        self.config.last_container = self.selected_container.clone();
        save_config(&self.config);
    }
}

fn default_video_resolutions() -> Vec<String> {
    VIDEO_QUALITY_OPTIONS
        .iter()
        .map(|s| (*s).to_string())
        .collect()
}

fn read_clipboard_async(purpose: ClipboardPurpose) -> Task<Message> {
    Task::perform(
        async {
            tokio::task::spawn_blocking(clipboard::read_text)
                .await
                .ok()
                .flatten()
        },
        move |text| Message::ClipboardRead { purpose, text },
    )
}
