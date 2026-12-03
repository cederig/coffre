//! Thèmes (clair et sombre) et couleurs propres à Coffre.

use gpui_kit::component::{Theme, ThemeMode, ThemeSet};
use gpui_kit::{App, Hsla, rgb};
use std::rc::Rc;

/// Installe les thèmes de Coffre (`theme.json`) et applique celui demandé.
pub fn init(dark: bool, cx: &mut App) {
    let set: ThemeSet = serde_json::from_str(include_str!("theme.json")).expect("thèmes de Coffre");
    let mut light_theme = None;
    let mut dark_theme = None;
    for config in set.themes {
        if config.mode.is_dark() {
            dark_theme = Some(Rc::new(config));
        } else {
            light_theme = Some(Rc::new(config));
        }
    }
    Theme::update(cx, |theme| {
        if let Some(config) = light_theme {
            theme.light_theme = config;
        }
        if let Some(config) = dark_theme {
            theme.dark_theme = config;
        }
    });
    set_dark(dark, cx);
}

pub fn set_dark(dark: bool, cx: &mut App) {
    let mode = if dark { ThemeMode::Dark } else { ThemeMode::Light };
    Theme::change(mode, None, cx);
}

pub fn hex(color: u32) -> Hsla {
    rgb(color).into()
}

/// Étoile des favoris.
pub const FAVORITE: u32 = 0xf5b544;

/// Couleurs des avatars générés à partir du titre.
const AVATAR_COLORS: [u32; 8] = [
    0x7c6cf2, 0x3dd68c, 0xf5b544, 0xf2545b, 0x38bdf8, 0xe879f9, 0xfb923c, 0x2dd4bf,
];

pub fn avatar_color(seed: &str) -> Hsla {
    let hash = seed
        .bytes()
        .fold(5381u32, |h, b| h.wrapping_mul(33).wrapping_add(b as u32));
    hex(AVATAR_COLORS[hash as usize % AVATAR_COLORS.len()])
}

/// Couleurs proposées pour les catégories.
pub const CATEGORY_COLORS: [u32; 10] = [
    0x7c6cf2, 0x3dd68c, 0xf5b544, 0xf2545b, 0x38bdf8, 0xe879f9, 0xfb923c, 0x2dd4bf, 0x94a3b8, 0xa3e635,
];

pub fn category_color(index: u8) -> Hsla {
    hex(CATEGORY_COLORS[index as usize % CATEGORY_COLORS.len()])
}
