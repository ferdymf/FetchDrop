use iced::widget::{
    button, column, container, image, pick_list, progress_bar, row, rule, space, stack, text,
    text_input,
};
use iced::{Alignment, Color, ContentFit, Element, Font, Length, font};

use crate::core::config::DownloadMode;
use crate::core::format::{AUDIO_QUALITY_OPTIONS, CONTAINER_OPTIONS};
use crate::ui::app::{FetchDropApp, Message, StatusTone};
use crate::ui::icons::{IconKind, app_logo_handle, icon};
use crate::ui::theme;

fn font_bold() -> Font {
    Font {
        weight: font::Weight::Bold,
        ..Font::with_name("Fira Sans")
    }
}

fn font_semibold() -> Font {
    Font {
        weight: font::Weight::Semibold,
        ..Font::with_name("Fira Sans")
    }
}

pub fn view_main<'a>(app: &'a FetchDropApp) -> Element<'a, Message> {
    let layout = row![
        view_sidebar(app),
        rule::vertical(1).style(theme::hairline_rule),
        view_workspace(app),
    ]
    .width(Length::Fill)
    .height(Length::Fill);

    container(layout)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn view_sidebar<'a>(app: &'a FetchDropApp) -> Element<'a, Message> {
    let brand_icon: Element<'a, Message> = if let Some(handle) = app_logo_handle() {
        container(
            image(handle)
                .width(Length::Fixed(30.0))
                .height(Length::Fixed(30.0))
                .content_fit(ContentFit::Cover),
        )
        .width(Length::Fixed(30.0))
        .height(Length::Fixed(30.0))
        .clip(true)
        .style(theme::brand_logo_frame(7.0))
        .into()
    } else {
        container(icon(IconKind::Bolt, 16.0, theme::ACCENT))
            .padding(7)
            .style(theme::brand_logo_frame(7.0))
            .into()
    };

    let brand_header = row![
        brand_icon,
        text("FetchDrop")
            .size(18)
            .font(font_bold())
            .color(theme::TEXT_MAIN),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let is_video = app.mode == DownloadMode::Video;
    let nav_locked = app.is_downloading || app.is_exiting;

    let mut btn_video = button(
        row![
            icon(
                IconKind::Video,
                15.0,
                if is_video {
                    theme::TEXT_MAIN
                } else {
                    theme::TEXT_SECONDARY
                }
            ),
            text("Video").size(13).font(if is_video {
                font_semibold()
            } else {
                Font::with_name("Fira Sans")
            }),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .padding([9, 12])
    .style(theme::nav_button_style(is_video));

    if !nav_locked {
        btn_video = btn_video.on_press(Message::SelectMode(DownloadMode::Video));
    }

    let mut btn_audio = button(
        row![
            icon(
                IconKind::Music,
                15.0,
                if !is_video {
                    theme::TEXT_MAIN
                } else {
                    theme::TEXT_SECONDARY
                }
            ),
            text("Audio MP3").size(13).font(if !is_video {
                font_semibold()
            } else {
                Font::with_name("Fira Sans")
            }),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .padding([9, 12])
    .style(theme::nav_button_style(!is_video));

    if !nav_locked {
        btn_audio = btn_audio.on_press(Message::SelectMode(DownloadMode::Audio));
    }

    let update_label = if app.is_updating_engine {
        "Memperbarui..."
    } else {
        "Perbarui Mesin"
    };
    let mut btn_update = button(
        row![
            icon(
                IconKind::Refresh,
                13.0,
                if app.is_updating_engine {
                    theme::TEXT_DIM
                } else {
                    theme::TEXT_SECONDARY
                }
            ),
            text(update_label).size(12),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .padding([8, 10])
    .style(theme::secondary_button_style);

    if !app.is_downloading && !app.is_fetching_info && !app.is_updating_engine && !app.is_exiting {
        btn_update = btn_update.on_press(Message::UpdateEngine);
    }

    let sidebar_col = column![
        brand_header,
        space::vertical().height(24),
        btn_video,
        space::vertical().height(4),
        btn_audio,
        space::vertical(),
        rule::horizontal(1).style(theme::hairline_rule),
        space::vertical().height(12),
        btn_update,
    ]
    .width(Length::Fill)
    .height(Length::Fill);

    container(sidebar_col)
        .width(Length::Fixed(192.0))
        .height(Length::Fill)
        .padding([20, 14])
        .style(theme::sidebar_style)
        .into()
}

fn view_workspace<'a>(app: &'a FetchDropApp) -> Element<'a, Message> {
    let header_title = match app.mode {
        DownloadMode::Video => "Video Downloader",
        DownloadMode::Audio => "Audio MP3 Extractor",
    };

    let header = text(header_title)
        .size(18)
        .font(font_bold())
        .color(theme::TEXT_MAIN);

    let main_col = column![
        header,
        view_url_input(app),
        view_media_card(app),
        view_config_bar(app),
        space::vertical().height(6),
        view_status_zone(app),
        rule::horizontal(1).style(theme::hairline_rule),
        view_action_footer(app),
    ]
    .spacing(12)
    .max_width(640.0)
    .width(Length::Fill);

    container(main_col)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .padding([22, 26])
        .into()
}

fn view_url_input<'a>(app: &'a FetchDropApp) -> Element<'a, Message> {
    let has_text = !app.url_input.trim().is_empty();
    let input_locked = app.is_downloading || app.is_exiting;
    let can_check = has_text
        && app.engine_ready
        && !input_locked
        && !app.is_fetching_info
        && !app.is_updating_engine;

    let mut input = text_input("Tempel tautan media...", &app.url_input)
        .size(13)
        .padding([9, 8])
        .style(theme::url_input_style);

    if !input_locked {
        input = input.on_input(Message::UrlChanged);
    }

    if can_check {
        input = input.on_submit(Message::CheckMedia);
    }

    let mut row_items = row![input].spacing(4).align_y(Alignment::Center);

    if !app.url_input.is_empty() && !input_locked {
        row_items = row_items.push(
            button(icon(IconKind::Clear, 14.0, theme::TEXT_SECONDARY))
                .padding([7, 8])
                .style(theme::icon_button_style(true))
                .on_press(Message::ClearUrl),
        );
    }

    let mut btn_paste = button(icon(IconKind::Paste, 14.0, theme::TEXT_SECONDARY))
        .padding([7, 8])
        .style(theme::icon_button_style(false));
    if !input_locked && !app.is_updating_engine {
        btn_paste = btn_paste.on_press(Message::PasteUrl);
    }
    row_items = row_items.push(btn_paste);

    let check_label = if app.is_fetching_info {
        "Mengecek..."
    } else {
        "Cek Media"
    };
    let mut btn_check = button(
        row![
            icon(
                IconKind::Search,
                13.0,
                if can_check {
                    theme::TEXT_MAIN
                } else {
                    theme::BTN_DISABLED_FG
                }
            ),
            text(check_label).size(12).font(font_semibold()),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    )
    .padding([8, 13])
    .style(theme::primary_button_style);

    if can_check {
        btn_check = btn_check.on_press(Message::CheckMedia);
    }

    row_items = row_items.push(space::horizontal().width(2)).push(btn_check);

    container(row_items)
        .width(Length::Fill)
        .padding([5, 7])
        .style(theme::input_bar_style(has_text))
        .into()
}

fn view_media_card<'a>(app: &'a FetchDropApp) -> Element<'a, Message> {
    if let Some(info) = &app.media_info {
        let thumb_w = 180.0;
        let thumb_h = 102.0;

        let base_thumb: Element<'a, Message> = if let Some(handle) = &app.thumbnail_handle {
            image(handle.clone())
                .width(Length::Fixed(thumb_w))
                .height(Length::Fixed(thumb_h))
                .content_fit(ContentFit::Cover)
                .into()
        } else {
            container(icon(
                if app.mode == DownloadMode::Video {
                    IconKind::Film
                } else {
                    IconKind::Music
                },
                24.0,
                theme::TEXT_DIM,
            ))
            .center_x(Length::Fixed(thumb_w))
            .center_y(Length::Fixed(thumb_h))
            .style(theme::thumbnail_frame_style)
            .into()
        };

        let duration_overlay = container(
            container(text(&info.duration).size(10).color(theme::TEXT_MAIN))
                .padding([2, 6])
                .style(theme::duration_pill_style),
        )
        .width(Length::Fixed(thumb_w))
        .height(Length::Fixed(thumb_h))
        .align_x(iced::alignment::Horizontal::Right)
        .align_y(iced::alignment::Vertical::Bottom)
        .padding(5);

        let thumb = container(stack![base_thumb, duration_overlay])
            .width(Length::Fixed(thumb_w))
            .height(Length::Fixed(thumb_h))
            .clip(true)
            .style(theme::thumbnail_frame_style);

        let mut badge_row = row![
            container(
                text(info.platform.label())
                    .size(10)
                    .font(font_semibold())
                    .color(theme::TEXT_MAIN)
            )
            .padding([2, 7])
            .style(theme::accent_badge_style(info.platform.badge_color())),
        ]
        .spacing(6)
        .align_y(Alignment::Center);

        if let Some(count) = info.playlist_count {
            badge_row = badge_row.push(
                container(
                    text(format!("Playlist • video 1 dari {count}"))
                        .size(10)
                        .color(theme::TEXT_SECONDARY),
                )
                .padding([2, 7])
                .style(theme::subtle_pill_style),
            );
        }

        let meta_line = match app.mode {
            DownloadMode::Video => {
                let variant =
                    info.video_variant(&app.selected_video_quality, &app.selected_container);
                let mut parts = Vec::with_capacity(4);
                if info.upload_date != "Tidak diketahui" {
                    parts.push(info.upload_date.clone());
                }
                if variant.size_display != "N/A" {
                    parts.push(variant.size_display.clone());
                }
                if variant.resolution != "Tidak diketahui" && !variant.resolution.is_empty() {
                    parts.push(variant.resolution.clone());
                }
                if variant.vcodec != "N/A" || variant.acodec != "N/A" {
                    parts.push(format!("{} / {}", variant.vcodec, variant.acodec));
                }
                parts.join("  •  ")
            }
            DownloadMode::Audio => {
                let audio_size = info.audio_size_display(&app.selected_audio_quality);
                let mut parts = Vec::with_capacity(4);
                if info.upload_date != "Tidak diketahui" {
                    parts.push(info.upload_date.clone());
                }
                if audio_size != "N/A" {
                    parts.push(audio_size);
                }
                if info.asr != "Tidak diketahui" {
                    parts.push(format!("{} Hz", info.asr));
                }
                if info.acodec != "N/A" {
                    parts.push(info.acodec.clone());
                }
                parts.join("  •  ")
            }
        };

        let details = column![
            badge_row,
            text(&info.title)
                .size(14)
                .font(font_semibold())
                .color(theme::TEXT_MAIN),
            text(&info.channel).size(12).color(theme::TEXT_SECONDARY),
            text(meta_line).size(11).color(theme::TEXT_MUTED),
        ]
        .spacing(4)
        .width(Length::Fill);

        return container(row![thumb, details].spacing(14).align_y(Alignment::Center))
            .width(Length::Fill)
            .padding(12)
            .style(theme::surface_card_style)
            .into();
    }

    if let Some(err) = &app.info_error {
        return container(
            row![
                icon(IconKind::Alert, 16.0, theme::ERROR),
                column![
                    text("Gagal menganalisis media")
                        .size(13)
                        .font(font_semibold())
                        .color(theme::ERROR),
                    text(err).size(12).color(theme::TEXT_SECONDARY),
                ]
                .spacing(3),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .padding([18, 16])
        .style(theme::surface_card_style)
        .into();
    }

    let empty_icon = match app.mode {
        DownloadMode::Video => IconKind::Film,
        DownloadMode::Audio => IconKind::Music,
    };

    container(
        column![
            icon(empty_icon, 24.0, theme::TEXT_DIM),
            text("YouTube  •  TikTok  •  Instagram  •  X")
                .size(12)
                .color(theme::TEXT_MUTED),
        ]
        .spacing(8)
        .align_x(Alignment::Center),
    )
    .center_x(Length::Fill)
    .center_y(Length::Fixed(126.0))
    .style(theme::empty_card_style)
    .into()
}

fn view_config_bar<'a>(app: &'a FetchDropApp) -> Element<'a, Message> {
    let content: Element<'a, Message> = match app.mode {
        DownloadMode::Video => {
            let quality_picker = pick_list(
                app.available_resolutions.as_slice(),
                Some(&app.selected_video_quality),
                Message::VideoQualityChanged,
            )
            .width(Length::Fixed(138.0))
            .padding([6, 10])
            .text_size(12)
            .style(theme::pick_list_style)
            .menu_style(theme::pick_list_menu_style);

            let container_picker = pick_list(
                CONTAINER_OPTIONS,
                Some(app.selected_container.as_str()),
                |selected: &str| Message::ContainerChanged(selected.to_string()),
            )
            .width(Length::Fixed(138.0))
            .padding([6, 10])
            .text_size(12)
            .style(theme::pick_list_style)
            .menu_style(theme::pick_list_menu_style);

            row![
                text("Kualitas").size(12).color(theme::TEXT_SECONDARY),
                quality_picker,
                space::horizontal(),
                text("Format").size(12).color(theme::TEXT_SECONDARY),
                container_picker,
            ]
            .spacing(10)
            .align_y(Alignment::Center)
            .into()
        }
        DownloadMode::Audio => {
            let audio_picker = pick_list(
                AUDIO_QUALITY_OPTIONS,
                Some(app.selected_audio_quality.as_str()),
                |selected: &str| Message::AudioQualityChanged(selected.to_string()),
            )
            .width(Length::Fixed(138.0))
            .padding([6, 10])
            .text_size(12)
            .style(theme::pick_list_style)
            .menu_style(theme::pick_list_menu_style);

            row![
                text("Bitrate").size(12).color(theme::TEXT_SECONDARY),
                audio_picker,
                space::horizontal(),
                text("CBR MP3 • Sampul & Metadata")
                    .size(11)
                    .color(theme::TEXT_MUTED),
            ]
            .spacing(10)
            .align_y(Alignment::Center)
            .into()
        }
    };

    container(content)
        .width(Length::Fill)
        .padding([10, 14])
        .style(theme::surface_card_style)
        .into()
}

fn view_status_zone<'a>(app: &'a FetchDropApp) -> Element<'a, Message> {
    let (status_color, bar_color) = match app.status_tone {
        StatusTone::Neutral => (theme::TEXT_MUTED, theme::ACCENT),
        StatusTone::Success => (theme::SUCCESS, theme::SUCCESS),
        StatusTone::Error => (theme::ERROR, theme::ERROR),
    };

    let mut status_row = row![].spacing(7).align_y(Alignment::Center);

    match app.status_tone {
        StatusTone::Success => {
            status_row = status_row.push(icon(IconKind::Check, 14.0, theme::SUCCESS));
        }
        StatusTone::Error => {
            status_row = status_row.push(icon(IconKind::Alert, 14.0, theme::ERROR));
        }
        StatusTone::Neutral
            if app.is_downloading || app.is_fetching_info || app.is_updating_engine =>
        {
            status_row = status_row.push(icon(IconKind::Bolt, 13.0, theme::ACCENT));
        }
        StatusTone::Neutral => {}
    }

    status_row = status_row
        .push(text(&app.status_text).size(12).color(status_color))
        .push(space::horizontal());

    let pct_int = (app.display_progress.clamp(0.0, 1.0) * 100.0).round() as u32;
    let show_bar =
        app.is_downloading || app.is_fetching_info || app.is_updating_engine || pct_int > 0;
    let show_open_file = !app.is_downloading
        && !app.is_fetching_info
        && !app.is_updating_engine
        && !app.is_exiting
        && app.status_tone == StatusTone::Success
        && app.last_output_path.is_some();

    if show_open_file {
        status_row = status_row.push(
            button(text("Buka File").size(11).font(font_semibold()))
                .padding([3, 10])
                .style(theme::secondary_button_style)
                .on_press(Message::OpenDownloadedFile),
        );
    } else if show_bar {
        status_row = status_row.push(
            text(format!("{pct_int}%"))
                .size(12)
                .font(font_bold())
                .color(bar_color),
        );
    }

    let mut zone = column![status_row].spacing(7).width(Length::Fill);
    if show_bar {
        zone = zone.push(
            progress_bar(0.0..=1.0, app.display_progress.clamp(0.0, 1.0))
                .girth(4.0)
                .style(theme::progress_bar_style(bar_color)),
        );
    } else {
        zone = zone.push(space::vertical().height(4.0));
    }

    zone.into()
}

fn view_action_footer<'a>(app: &'a FetchDropApp) -> Element<'a, Message> {
    let folder_open_btn = button(
        row![
            icon(IconKind::Folder, 14.0, theme::TEXT_MUTED),
            text(&app.folder_label)
                .size(12)
                .color(theme::TEXT_SECONDARY),
        ]
        .spacing(7)
        .align_y(Alignment::Center),
    )
    .padding([7, 8])
    .style(theme::ghost_button_style)
    .on_press(Message::OpenOutputFolder);

    let mut folder_change_btn = button(text("Ubah").size(12))
        .padding([7, 11])
        .style(theme::secondary_button_style);
    if !app.is_downloading && !app.is_exiting {
        folder_change_btn = folder_change_btn.on_press(Message::PickOutputFolder);
    }

    let primary_cta: Element<'a, Message> = if app.is_downloading {
        let mut cancel_btn = button(
            row![
                icon(IconKind::Stop, 14.0, Color::from_rgb(0.99, 0.65, 0.65)),
                text("Batalkan").size(12).font(font_semibold()),
            ]
            .spacing(7)
            .align_y(Alignment::Center),
        )
        .padding([9, 18])
        .style(theme::danger_outline_button_style);
        if !app.is_exiting {
            cancel_btn = cancel_btn.on_press(Message::CancelDownload);
        }
        cancel_btn.into()
    } else {
        let can_download = app.media_info.is_some()
            && app.engine_ready
            && !app.is_fetching_info
            && !app.is_updating_engine
            && !app.is_exiting;

        let (dl_icon, dl_text) = match app.mode {
            DownloadMode::Video => (IconKind::Download, "Unduh Video"),
            DownloadMode::Audio => (IconKind::Music, "Ekstrak MP3"),
        };

        let mut btn_download = button(
            row![
                icon(
                    dl_icon,
                    14.0,
                    if can_download {
                        theme::TEXT_MAIN
                    } else {
                        theme::BTN_DISABLED_FG
                    }
                ),
                text(dl_text).size(12).font(font_bold()),
            ]
            .spacing(7)
            .align_y(Alignment::Center),
        )
        .padding([9, 18])
        .style(theme::primary_button_style);

        if can_download {
            btn_download = btn_download.on_press(Message::StartDownload);
        }

        btn_download.into()
    };

    row![
        folder_open_btn,
        folder_change_btn,
        space::horizontal(),
        primary_cta,
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .width(Length::Fill)
    .into()
}

pub fn view_close_modal<'a>(is_exiting: bool) -> Element<'a, Message> {
    let mut btn_cancel = button(text("Batal").size(12))
        .padding([8, 14])
        .style(theme::secondary_button_style);
    let mut btn_confirm = button(
        text(if is_exiting {
            "Menghentikan..."
        } else {
            "Hentikan & Keluar"
        })
        .size(12)
        .font(font_semibold()),
    )
    .padding([8, 15])
    .style(theme::primary_button_style);

    if !is_exiting {
        btn_cancel = btn_cancel.on_press(Message::DismissModal);
        btn_confirm = btn_confirm.on_press(Message::ConfirmForceExit);
    }

    let card = container(
        column![
            row![
                icon(IconKind::Alert, 17.0, theme::WARNING),
                text("Unduhan Sedang Berjalan")
                    .size(15)
                    .font(font_bold())
                    .color(theme::TEXT_MAIN),
            ]
            .spacing(9)
            .align_y(Alignment::Center),
            text(if is_exiting {
                "Menghentikan proses unduhan dan membersihkan berkas sementara..."
            } else {
                "Keluar sekarang akan membatalkan unduhan aktif dan membersihkan berkas sementara."
            })
            .size(12)
            .color(theme::TEXT_SECONDARY),
            space::vertical().height(4),
            row![space::horizontal(), btn_cancel, btn_confirm]
                .spacing(8)
                .align_y(Alignment::Center),
        ]
        .spacing(12)
        .width(Length::Fixed(370.0)),
    )
    .padding(20)
    .style(theme::modal_card_style);

    container(card)
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .style(theme::modal_backdrop_style)
        .into()
}
