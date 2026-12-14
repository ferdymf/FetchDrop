use iced::widget::{button, container, overlay, pick_list, progress_bar, rule, text_input};
use iced::{Background, Border, Color, Shadow, Theme, Vector, color};

// ── FetchDrop Minimal Obsidian + Crimson Palette ─────────────────────────────
pub const BG_BASE: Color = color!(0x0A0A0D);
pub const BG_SIDEBAR: Color = color!(0x0F0F13);
pub const BG_SURFACE: Color = color!(0x141419);
pub const BG_SURFACE_HOVER: Color = color!(0x1B1B22);
pub const BG_INPUT: Color = color!(0x101015);
pub const BG_PROGRESS_TRACK: Color = color!(0x1C1C23);

pub const BORDER_HAIRLINE: Color = color!(0x1F1F27);
pub const BORDER_SUBTLE: Color = color!(0x272731);
pub const BORDER_STRONG: Color = color!(0x353542);

pub const ACCENT: Color = color!(0xE50914);
pub const ACCENT_HOVER: Color = color!(0xF3222C);
pub const ACCENT_PRESSED: Color = color!(0xBE0811);
pub const ACCENT_SOFT: Color = Color::from_rgba(0.898, 0.035, 0.078, 0.14);

pub const TEXT_MAIN: Color = color!(0xF3F4F6);
pub const TEXT_SECONDARY: Color = color!(0x9CA0AE);
pub const TEXT_MUTED: Color = color!(0x676B78);
pub const TEXT_DIM: Color = color!(0x434652);

pub const SUCCESS: Color = color!(0x22C55E);
pub const ERROR: Color = color!(0xEF4444);
pub const WARNING: Color = color!(0xF59E0B);

pub const BTN_DISABLED_BG: Color = color!(0x191920);
pub const BTN_DISABLED_FG: Color = color!(0x4E515E);

pub fn app_theme() -> Theme {
    Theme::custom(
        "FetchDrop Obsidian".to_string(),
        iced::theme::Palette {
            background: BG_BASE,
            text: TEXT_MAIN,
            primary: ACCENT,
            success: SUCCESS,
            warning: WARNING,
            danger: ERROR,
        },
    )
}

pub fn sidebar_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_SIDEBAR)),
        ..Default::default()
    }
}

pub fn surface_card_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_SURFACE)),
        border: Border {
            color: BORDER_HAIRLINE,
            width: 1.0,
            radius: 11.0.into(),
        },
        ..Default::default()
    }
}

pub fn empty_card_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(color!(0x111116))),
        border: Border {
            color: BORDER_HAIRLINE,
            width: 1.0,
            radius: 11.0.into(),
        },
        ..Default::default()
    }
}

pub fn input_bar_style(has_text: bool) -> impl Fn(&Theme) -> container::Style {
    move |_theme| container::Style {
        background: Some(Background::Color(BG_SURFACE)),
        border: Border {
            color: if has_text {
                BORDER_STRONG
            } else {
                BORDER_SUBTLE
            },
            width: 1.0,
            radius: 11.0.into(),
        },
        ..Default::default()
    }
}

pub fn brand_logo_frame(radius: f32) -> impl Fn(&Theme) -> container::Style {
    move |_theme| container::Style {
        background: Some(Background::Color(BG_BASE)),
        border: Border {
            color: Color::from_rgba(1.0, 1.0, 1.0, 0.10),
            width: 1.0,
            radius: radius.into(),
        },
        ..Default::default()
    }
}

pub fn accent_badge_style(rgb: [f32; 3]) -> impl Fn(&Theme) -> container::Style {
    move |_theme| container::Style {
        background: Some(Background::Color(Color::from_rgba(
            rgb[0], rgb[1], rgb[2], 0.16,
        ))),
        border: Border {
            color: Color::from_rgba(rgb[0], rgb[1], rgb[2], 0.36),
            width: 1.0,
            radius: 5.0.into(),
        },
        ..Default::default()
    }
}

pub fn subtle_pill_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_SURFACE_HOVER)),
        border: Border {
            color: BORDER_HAIRLINE,
            width: 1.0,
            radius: 5.0.into(),
        },
        ..Default::default()
    }
}

pub fn thumbnail_frame_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_INPUT)),
        border: Border {
            color: BORDER_HAIRLINE,
            width: 1.0,
            radius: 8.0.into(),
        },
        ..Default::default()
    }
}

pub fn duration_pill_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::from_rgba(0.03, 0.03, 0.05, 0.86))),
        border: Border {
            color: Color::from_rgba(1.0, 1.0, 1.0, 0.10),
            width: 1.0,
            radius: 4.0.into(),
        },
        ..Default::default()
    }
}

pub fn modal_backdrop_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::from_rgba(0.02, 0.02, 0.03, 0.78))),
        ..Default::default()
    }
}

pub fn modal_card_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_SURFACE)),
        border: Border {
            color: BORDER_SUBTLE,
            width: 1.0,
            radius: 13.0.into(),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.55),
            offset: Vector::new(0.0, 12.0),
            blur_radius: 28.0,
        },
        ..Default::default()
    }
}

pub fn splash_backdrop_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_BASE)),
        ..Default::default()
    }
}

pub fn hairline_rule(_theme: &Theme) -> rule::Style {
    rule::Style {
        color: BORDER_HAIRLINE,
        radius: 0.0.into(),
        fill_mode: rule::FillMode::Full,
        snap: true,
    }
}

pub fn nav_button_style(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        if active {
            let bg = match status {
                button::Status::Hovered => ACCENT_HOVER,
                button::Status::Pressed => ACCENT_PRESSED,
                _ => ACCENT,
            };
            button::Style {
                background: Some(Background::Color(bg)),
                text_color: TEXT_MAIN,
                border: Border {
                    color: Color::TRANSPARENT,
                    width: 0.0,
                    radius: 8.0.into(),
                },
                snap: true,
                ..Default::default()
            }
        } else {
            let (bg, fg) = match status {
                button::Status::Hovered => (Some(Background::Color(BG_SURFACE_HOVER)), TEXT_MAIN),
                button::Status::Pressed => (Some(Background::Color(BG_SURFACE)), TEXT_MAIN),
                button::Status::Disabled => (None, TEXT_DIM),
                button::Status::Active => (None, TEXT_SECONDARY),
            };
            button::Style {
                background: bg,
                text_color: fg,
                border: Border {
                    color: Color::TRANSPARENT,
                    width: 0.0,
                    radius: 8.0.into(),
                },
                snap: true,
                ..Default::default()
            }
        }
    }
}

pub fn primary_button_style(_theme: &Theme, status: button::Status) -> button::Style {
    match status {
        button::Status::Disabled => button::Style {
            background: Some(Background::Color(BTN_DISABLED_BG)),
            text_color: BTN_DISABLED_FG,
            border: Border {
                color: BORDER_HAIRLINE,
                width: 1.0,
                radius: 8.0.into(),
            },
            snap: true,
            ..Default::default()
        },
        button::Status::Hovered => button::Style {
            background: Some(Background::Color(ACCENT_HOVER)),
            text_color: TEXT_MAIN,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 8.0.into(),
            },
            snap: true,
            ..Default::default()
        },
        button::Status::Pressed => button::Style {
            background: Some(Background::Color(ACCENT_PRESSED)),
            text_color: TEXT_MAIN,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 8.0.into(),
            },
            snap: true,
            ..Default::default()
        },
        button::Status::Active => button::Style {
            background: Some(Background::Color(ACCENT)),
            text_color: TEXT_MAIN,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 8.0.into(),
            },
            snap: true,
            ..Default::default()
        },
    }
}

pub fn secondary_button_style(_theme: &Theme, status: button::Status) -> button::Style {
    let (bg, border, fg) = match status {
        button::Status::Hovered => (BG_SURFACE_HOVER, BORDER_STRONG, TEXT_MAIN),
        button::Status::Pressed => (BG_SURFACE, BORDER_STRONG, TEXT_MAIN),
        button::Status::Disabled => (BG_INPUT, BORDER_HAIRLINE, TEXT_DIM),
        button::Status::Active => (BG_SURFACE, BORDER_SUBTLE, TEXT_SECONDARY),
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: fg,
        border: Border {
            color: border,
            width: 1.0,
            radius: 8.0.into(),
        },
        snap: true,
        ..Default::default()
    }
}

pub fn danger_outline_button_style(_theme: &Theme, status: button::Status) -> button::Style {
    let (bg, border, fg) = match status {
        button::Status::Hovered => (
            Color::from_rgba(0.937, 0.267, 0.267, 0.20),
            ERROR,
            color!(0xFECACA),
        ),
        button::Status::Pressed => (
            Color::from_rgba(0.937, 0.267, 0.267, 0.30),
            ERROR,
            TEXT_MAIN,
        ),
        button::Status::Disabled => (Color::TRANSPARENT, color!(0x261B1D), TEXT_DIM),
        button::Status::Active => (
            Color::from_rgba(0.937, 0.267, 0.267, 0.10),
            color!(0x5A2328),
            color!(0xFCA5A5),
        ),
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: fg,
        border: Border {
            color: border,
            width: 1.0,
            radius: 8.0.into(),
        },
        snap: true,
        ..Default::default()
    }
}

pub fn icon_button_style(is_clear: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let (bg, fg) = match status {
            button::Status::Hovered => {
                if is_clear {
                    (
                        Color::from_rgba(0.937, 0.267, 0.267, 0.16),
                        color!(0xFCA5A5),
                    )
                } else {
                    (BG_SURFACE_HOVER, TEXT_MAIN)
                }
            }
            button::Status::Pressed => (BORDER_SUBTLE, TEXT_MAIN),
            button::Status::Disabled => (Color::TRANSPARENT, TEXT_DIM),
            button::Status::Active => (
                Color::TRANSPARENT,
                if is_clear { TEXT_MUTED } else { TEXT_SECONDARY },
            ),
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: fg,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 7.0.into(),
            },
            snap: true,
            ..Default::default()
        }
    }
}

pub fn ghost_button_style(_theme: &Theme, status: button::Status) -> button::Style {
    let (bg, fg) = match status {
        button::Status::Hovered => (Some(Background::Color(BG_SURFACE_HOVER)), TEXT_MAIN),
        button::Status::Pressed => (Some(Background::Color(BG_SURFACE)), TEXT_MAIN),
        button::Status::Disabled => (None, TEXT_DIM),
        button::Status::Active => (None, TEXT_SECONDARY),
    };
    button::Style {
        background: bg,
        text_color: fg,
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 7.0.into(),
        },
        snap: true,
        ..Default::default()
    }
}

pub fn url_input_style(_theme: &Theme, _status: text_input::Status) -> text_input::Style {
    text_input::Style {
        background: Background::Color(Color::TRANSPARENT),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 8.0.into(),
        },
        icon: TEXT_MUTED,
        placeholder: TEXT_MUTED,
        value: TEXT_MAIN,
        selection: ACCENT_SOFT,
    }
}

pub fn pick_list_style(_theme: &Theme, status: pick_list::Status) -> pick_list::Style {
    let border_color = match status {
        pick_list::Status::Hovered | pick_list::Status::Opened { .. } => BORDER_STRONG,
        pick_list::Status::Active => BORDER_SUBTLE,
    };
    pick_list::Style {
        text_color: TEXT_MAIN,
        placeholder_color: TEXT_MUTED,
        handle_color: TEXT_SECONDARY,
        background: Background::Color(BG_INPUT),
        border: Border {
            color: border_color,
            width: 1.0,
            radius: 7.0.into(),
        },
    }
}

pub fn pick_list_menu_style(_theme: &Theme) -> overlay::menu::Style {
    overlay::menu::Style {
        background: Background::Color(BG_SURFACE_HOVER),
        border: Border {
            color: BORDER_STRONG,
            width: 1.0,
            radius: 8.0.into(),
        },
        text_color: TEXT_SECONDARY,
        selected_text_color: TEXT_MAIN,
        selected_background: Background::Color(ACCENT),
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.50),
            offset: Vector::new(0.0, 6.0),
            blur_radius: 16.0,
        },
    }
}

pub fn progress_bar_style(bar_color: Color) -> impl Fn(&Theme) -> progress_bar::Style {
    move |_theme| progress_bar::Style {
        background: Background::Color(BG_PROGRESS_TRACK),
        bar: Background::Color(bar_color),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 999.0.into(),
        },
    }
}
