mod app;
mod crypto;
mod generator;
mod icons;
mod style;
mod vault;

use iced::{Size, window};

/// Identifiant de l'application : il doit correspondre au nom du fichier `.desktop`
/// pour que GNOME associe la fenêtre à son icône.
const APP_ID: &str = "fr.cederig.Coffre";

const DEFAULT_SIZE: Size = Size::new(1200.0, 900.0);
const MIN_SIZE: Size = Size::new(980.0, 620.0);

const ICON_SVG: &[u8] = include_bytes!("../assets/fr.cederig.Coffre.svg");

fn main() -> iced::Result {
    iced::application(app::App::new, app::App::update, app::App::view)
        .title(app::App::title)
        .theme(app::App::theme)
        .subscription(app::App::subscription)
        .window(window::Settings {
            size: initial_size(),
            min_size: Some(MIN_SIZE),
            icon: window_icon(),
            platform_specific: window::settings::PlatformSpecific {
                application_id: APP_ID.into(),
                ..Default::default()
            },
            ..Default::default()
        })
        .centered()
        .run()
}

/// Taille mémorisée au dernier lancement, sinon taille par défaut.
fn initial_size() -> Size {
    vault::Settings::load()
        .window
        .map(|(width, height)| Size::new(width.max(MIN_SIZE.width), height.max(MIN_SIZE.height)))
        .unwrap_or(DEFAULT_SIZE)
}

/// Icône de fenêtre (utilisée sous X11 ; sous Wayland, GNOME lit celle du `.desktop`).
fn window_icon() -> Option<window::Icon> {
    const SIZE: u32 = 128;
    let tree = resvg::usvg::Tree::from_data(ICON_SVG, &Default::default()).ok()?;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(SIZE, SIZE)?;
    let scale = SIZE as f32 / tree.size().width();
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    let rgba = pixmap
        .pixels()
        .iter()
        .flat_map(|pixel| {
            let color = pixel.demultiply();
            [color.red(), color.green(), color.blue(), color.alpha()]
        })
        .collect();
    window::icon::from_rgba(rgba, SIZE, SIZE).ok()
}
