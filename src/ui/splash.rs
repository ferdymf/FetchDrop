use iced::widget::{button, column, container, image, progress_bar, row, space, text};
use iced::{Alignment, ContentFit, Element, Font, Length, font};

use crate::ui::app::Message;
use crate::ui::icons::{IconKind, app_logo_handle, icon};
use crate::ui::theme;

pub fn view_splash<'a>(
    status: &'a str,
    progress: f32,
    error: Option<&'a str>,
) -> Element<'a, Message> {
    let pct_text = format!("{}%", (progress.clamp(0.0, 1.0) * 100.0).round() as u32);
    let is_error = error.is_some();

    let brand_badge: Element<'a, Message> = if let Some(handle) = app_logo_handle() {
        container(
            image(handle)
                .width(Length::Fixed(48.0))
                .height(Length::Fixed(48.0))
                .content_fit(ContentFit::Cover),
        )
        .width(Length::Fixed(48.0))
        .height(Length::Fixed(48.0))
        .clip(true)
        .style(theme::brand_logo_frame(11.0))
        .into()
    } else {
        container(icon(IconKind::Bolt, 22.0, theme::ACCENT))
            .padding(11)
            .style(theme::brand_logo_frame(11.0))
            .into()
    };

    let title_block = column![
        brand_badge,
        space::vertical().height(10),
        text("FetchDrop")
            .size(24)
            .font(Font {
                weight: font::Weight::Bold,
                ..Font::with_name("Fira Sans")
            })
            .color(theme::TEXT_MAIN),
        text("Menyiapkan mesin pengunduh — hanya sekali.")
            .size(12)
            .color(theme::TEXT_MUTED),
    ]
    .align_x(Alignment::Center)
    .spacing(4);

    let bar_color = if is_error {
        theme::ERROR
    } else if progress >= 0.999 {
        theme::SUCCESS
    } else {
        theme::ACCENT
    };

    let progress_row = column![
        progress_bar(0.0..=1.0, progress.clamp(0.0, 1.0))
            .girth(5.0)
            .style(theme::progress_bar_style(bar_color)),
        row![
            text(error.unwrap_or(status))
                .size(12)
                .color(if is_error {
                    theme::ERROR
                } else {
                    theme::TEXT_SECONDARY
                }),
            space::horizontal(),
            text(pct_text)
                .size(12)
                .font(Font {
                    weight: font::Weight::Bold,
                    ..Font::with_name("Fira Sans")
                })
                .color(bar_color),
        ]
        .align_y(Alignment::Center)
        .spacing(8),
    ]
    .spacing(9)
    .width(Length::Fixed(380.0));

    let mut content = column![title_block, space::vertical().height(22), progress_row]
        .align_x(Alignment::Center)
        .spacing(4);

    if is_error {
        let retry_btn = button(
            row![
                icon(IconKind::Refresh, 13.0, theme::TEXT_MAIN),
                text("Coba Lagi").size(12),
            ]
            .spacing(7)
            .align_y(Alignment::Center),
        )
        .padding([8, 16])
        .style(theme::primary_button_style)
        .on_press(Message::RetryEngineInstall);

        let continue_btn = button(text("Lewati").size(12))
            .padding([8, 14])
            .style(theme::secondary_button_style)
            .on_press(Message::DismissSplash);

        content = content.push(space::vertical().height(14)).push(
            row![retry_btn, continue_btn]
                .spacing(8)
                .align_y(Alignment::Center),
        );
    }

    let card = container(content)
        .padding([30, 36])
        .style(theme::modal_card_style);

    container(card)
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .style(theme::splash_backdrop_style)
        .into()
}
