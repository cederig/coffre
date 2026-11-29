//! Thèmes et styles personnalisés.

use iced::theme::Palette;
use iced::widget::{button, container, pick_list, progress_bar, text_editor, text_input};
use iced::{Background, Border, Color, Shadow, Theme, Vector, color};

pub fn theme(dark: bool) -> Theme {
    if dark {
        Theme::custom(
            "Coffre sombre",
            Palette {
                background: color!(0x15171f),
                text: color!(0xe6e8ef),
                primary: color!(0x7c6cf2),
                success: color!(0x3dd68c),
                warning: color!(0xf5b544),
                danger: color!(0xf2545b),
            },
        )
    } else {
        Theme::custom(
            "Coffre clair",
            Palette {
                background: color!(0xf5f6fa),
                text: color!(0x1e2030),
                primary: color!(0x6352e8),
                success: color!(0x1f9d63),
                warning: color!(0xc98a12),
                danger: color!(0xd9363e),
            },
        )
    }
}

pub fn muted(theme: &Theme) -> Color {
    let text = theme.palette().text;
    Color { a: 0.6, ..text }
}

/// Couleurs des avatars générés à partir du titre.
const AVATAR_COLORS: [Color; 8] = [
    color!(0x7c6cf2),
    color!(0x3dd68c),
    color!(0xf5b544),
    color!(0xf2545b),
    color!(0x38bdf8),
    color!(0xe879f9),
    color!(0xfb923c),
    color!(0x2dd4bf),
];

pub fn avatar_color(seed: &str) -> Color {
    let hash = seed
        .bytes()
        .fold(5381u32, |h, b| h.wrapping_mul(33).wrapping_add(b as u32));
    AVATAR_COLORS[hash as usize % AVATAR_COLORS.len()]
}

/// Couleurs proposées pour les catégories.
pub const CATEGORY_COLORS: [Color; 10] = [
    color!(0x7c6cf2),
    color!(0x3dd68c),
    color!(0xf5b544),
    color!(0xf2545b),
    color!(0x38bdf8),
    color!(0xe879f9),
    color!(0xfb923c),
    color!(0x2dd4bf),
    color!(0x94a3b8),
    color!(0xa3e635),
];

pub fn category_color(index: u8) -> Color {
    CATEGORY_COLORS[index as usize % CATEGORY_COLORS.len()]
}

/// Pastille de couleur sélectionnable ; la couleur choisie est entourée.
pub fn swatch(color: Color, selected: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        let ring = if selected {
            theme.palette().text
        } else if status == button::Status::Hovered {
            theme.palette().text.scale_alpha(0.4)
        } else {
            Color::TRANSPARENT
        };
        button::Style {
            background: Some(color.into()),
            border: Border {
                color: ring,
                width: 3.0,
                radius: 999.0.into(),
            },
            ..button::Style::default()
        }
    }
}

pub fn avatar(color: Color) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(color.into()),
        text_color: Some(Color::WHITE),
        border: Border::default().rounded(10),
        ..container::Style::default()
    }
}

pub fn nav_panel(theme: &Theme) -> container::Style {
    let palette = theme.extended_palette();
    container::Style {
        background: Some(palette.background.weak.color.scale_alpha(0.5).into()),
        ..container::Style::default()
    }
}

pub fn list_panel(theme: &Theme) -> container::Style {
    let palette = theme.extended_palette();
    container::Style {
        background: Some(palette.background.weakest.color.into()),
        ..container::Style::default()
    }
}

pub fn card(theme: &Theme) -> container::Style {
    let palette = theme.extended_palette();
    container::Style {
        background: Some(palette.background.weakest.color.into()),
        border: Border {
            color: palette.background.weak.color,
            width: 1.0,
            radius: 14.0.into(),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.12),
            offset: Vector::new(0.0, 4.0),
            blur_radius: 16.0,
        },
        ..container::Style::default()
    }
}

pub fn modal_card(theme: &Theme) -> container::Style {
    let palette = theme.extended_palette();
    container::Style {
        background: Some(palette.background.base.color.into()),
        border: Border {
            color: palette.background.strong.color,
            width: 1.0,
            radius: 16.0.into(),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.35),
            offset: Vector::new(0.0, 12.0),
            blur_radius: 40.0,
        },
        ..container::Style::default()
    }
}

pub fn backdrop(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Color::from_rgba(0.0, 0.0, 0.0, 0.55).into()),
        ..container::Style::default()
    }
}

pub fn chip(color: Color) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(color.scale_alpha(0.16).into()),
        text_color: Some(color),
        border: Border::default().rounded(999),
        ..container::Style::default()
    }
}

pub fn toast(color: Color) -> impl Fn(&Theme) -> container::Style {
    move |theme| {
        let palette = theme.extended_palette();
        container::Style {
            background: Some(palette.background.strong.color.into()),
            text_color: Some(palette.background.strong.text),
            border: Border {
                color,
                width: 1.0,
                radius: 12.0.into(),
            },
            shadow: Shadow {
                color: Color::from_rgba(0.0, 0.0, 0.0, 0.3),
                offset: Vector::new(0.0, 6.0),
                blur_radius: 20.0,
            },
            ..container::Style::default()
        }
    }
}

pub fn error_box(theme: &Theme) -> container::Style {
    let danger = theme.palette().danger;
    container::Style {
        background: Some(danger.scale_alpha(0.12).into()),
        text_color: Some(danger),
        border: Border::default().rounded(8),
        ..container::Style::default()
    }
}

pub fn warning_box(theme: &Theme) -> container::Style {
    let warning = theme.palette().warning;
    container::Style {
        background: Some(warning.scale_alpha(0.12).into()),
        text_color: Some(warning),
        border: Border::default().rounded(8),
        ..container::Style::default()
    }
}

/// Bouton principal arrondi.
pub fn primary(theme: &Theme, status: button::Status) -> button::Style {
    let base = button::primary(theme, status);
    button::Style {
        text_color: Color::WHITE,
        border: base.border.rounded(10),
        ..base
    }
}

pub fn danger(theme: &Theme, status: button::Status) -> button::Style {
    let base = button::danger(theme, status);
    button::Style {
        text_color: Color::WHITE,
        border: base.border.rounded(10),
        ..base
    }
}

/// Action destructive discrète : texte et bordure rouges, sans fond plein.
pub fn danger_outline(theme: &Theme, status: button::Status) -> button::Style {
    let danger = theme.palette().danger;
    let background = match status {
        button::Status::Hovered | button::Status::Pressed => Some(danger.scale_alpha(0.12).into()),
        _ => None,
    };
    button::Style {
        background,
        text_color: danger,
        border: Border::default().rounded(10).width(1).color(danger.scale_alpha(0.6)),
        ..button::Style::default()
    }
}

pub fn secondary(theme: &Theme, status: button::Status) -> button::Style {
    let palette = theme.extended_palette();
    let background = match status {
        button::Status::Hovered | button::Status::Pressed => palette.background.strong.color,
        _ => palette.background.weak.color,
    };
    button::Style {
        background: Some(background.into()),
        text_color: palette.background.base.text,
        border: Border::default().rounded(10),
        ..button::Style::default()
    }
}

/// Bouton discret (icônes, liens de navigation).
pub fn ghost(theme: &Theme, status: button::Status) -> button::Style {
    let palette = theme.extended_palette();
    let background = match status {
        button::Status::Hovered | button::Status::Pressed => {
            Some(palette.background.strong.color.scale_alpha(0.6).into())
        }
        _ => None,
    };
    button::Style {
        background,
        text_color: palette.background.base.text,
        border: Border::default().rounded(8),
        ..button::Style::default()
    }
}

/// Petit bouton de modification affiché au survol d'une catégorie.
pub fn nav_edit(theme: &Theme, status: button::Status) -> button::Style {
    let palette = theme.extended_palette();
    let background = match status {
        button::Status::Hovered | button::Status::Pressed => palette.background.strong.color,
        _ => palette.background.weak.color,
    };
    button::Style {
        background: Some(background.into()),
        text_color: palette.background.base.text,
        border: Border::default().rounded(6),
        ..button::Style::default()
    }
}

/// Élément de liste ou de navigation, mis en évidence s'il est sélectionné.
pub fn list_item(selected: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        let palette = theme.extended_palette();
        let background: Option<Background> = if selected {
            Some(palette.primary.base.color.scale_alpha(0.18).into())
        } else {
            match status {
                button::Status::Hovered | button::Status::Pressed => {
                    Some(palette.background.strong.color.scale_alpha(0.5).into())
                }
                _ => None,
            }
        };
        button::Style {
            background,
            text_color: palette.background.base.text,
            border: Border {
                color: if selected {
                    palette.primary.base.color.scale_alpha(0.5)
                } else {
                    Color::TRANSPARENT
                },
                width: 1.0,
                radius: 10.0.into(),
            },
            ..button::Style::default()
        }
    }
}

/// Bordure commune aux champs de saisie selon leur état.
fn field_border(theme: &Theme, focused: bool, hovered: bool) -> Border {
    let palette = theme.extended_palette();
    Border {
        color: if focused {
            palette.primary.base.color
        } else if hovered {
            palette.background.strong.color
        } else {
            palette.background.weak.color
        },
        width: 1.5,
        radius: 10.0.into(),
    }
}

pub fn input(theme: &Theme, status: text_input::Status) -> text_input::Style {
    let base = text_input::default(theme, status);
    text_input::Style {
        background: theme.extended_palette().background.base.color.into(),
        border: field_border(
            theme,
            matches!(status, text_input::Status::Focused { .. }),
            status == text_input::Status::Hovered,
        ),
        ..base
    }
}

pub fn editor(theme: &Theme, status: text_editor::Status) -> text_editor::Style {
    let base = text_editor::default(theme, status);
    text_editor::Style {
        background: theme.extended_palette().background.base.color.into(),
        border: field_border(
            theme,
            matches!(status, text_editor::Status::Focused { .. }),
            status == text_editor::Status::Hovered,
        ),
        ..base
    }
}

pub fn select(theme: &Theme, status: pick_list::Status) -> pick_list::Style {
    let base = pick_list::default(theme, status);
    pick_list::Style {
        background: theme.extended_palette().background.base.color.into(),
        border: field_border(
            theme,
            matches!(status, pick_list::Status::Opened { .. }),
            status == pick_list::Status::Hovered,
        ),
        ..base
    }
}

pub fn strength_bar(color: Color) -> impl Fn(&Theme) -> progress_bar::Style {
    move |theme| progress_bar::Style {
        background: theme.extended_palette().background.weak.color.into(),
        bar: color.into(),
        border: Border::default().rounded(999),
    }
}
