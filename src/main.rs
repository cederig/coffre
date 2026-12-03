// Sous Windows, pas de console ouverte à côté de la fenêtre.
#![cfg_attr(windows, windows_subsystem = "windows")]

// Les macros de GPUI (actions) génèrent des chemins `gpui::…`.
extern crate gpui_kit as gpui;

mod app;
mod crypto;
mod generator;
mod icons;
mod style;
mod vault;

use gpui_kit::{
    App, AppContext as _, Bounds, Size, TitlebarOptions, WindowBounds, WindowOptions, px, size,
};

/// Identifiant de l'application : sous Linux, il doit correspondre au nom du fichier `.desktop`
/// pour que GNOME associe la fenêtre à son icône.
const APP_ID: &str = "fr.cederig.Coffre";

const DEFAULT_SIZE: (f32, f32) = (1200.0, 900.0);
const MIN_SIZE: (f32, f32) = (980.0, 620.0);

fn main() {
    gpui_kit::application()
        .with_assets(icons::Assets)
        .run(|cx: &mut App| {
            gpui_kit::init(cx);
            let settings = vault::Settings::load();
            style::init(settings.dark, cx);
            app::init(cx);

            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    initial_size(&settings),
                    cx,
                ))),
                window_min_size: Some(size(px(MIN_SIZE.0), px(MIN_SIZE.1))),
                titlebar: Some(TitlebarOptions {
                    title: Some("Coffre".into()),
                    ..Default::default()
                }),
                app_id: Some(APP_ID.into()),
                ..Default::default()
            };
            gpui_kit::open_window(options, cx, |window, cx| {
                cx.new(|cx| app::CoffreApp::new(settings, window, cx))
            })
            .expect("ouverture de la fenêtre");

            // Fermer la fenêtre quitte l'application.
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();
            cx.activate(true);
        });
}

/// Taille mémorisée au dernier lancement, sinon taille par défaut.
fn initial_size(settings: &vault::Settings) -> Size<gpui_kit::Pixels> {
    let (width, height) = settings
        .window
        .map(|(width, height)| (width.max(MIN_SIZE.0), height.max(MIN_SIZE.1)))
        .unwrap_or(DEFAULT_SIZE);
    size(px(width), px(height))
}
