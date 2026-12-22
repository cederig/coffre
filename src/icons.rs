//! Icônes vectorielles (tracés inspirés de Feather Icons, licence MIT).
//!
//! Elles sont servies à GPUI comme des fichiers `coffre/<nom>.svg` ; les autres chemins
//! (icônes internes des composants) viennent des ressources de GPUI Kit.

use gpui_kit::{AssetSource, Result, SharedString};
use gpui_kit::component::IconNamed;
use std::borrow::Cow;

const PREFIX: &str = "coffre/";

#[derive(Debug, Clone, Copy)]
pub enum Icon {
    Lock,
    Unlock,
    Shield,
    Copy,
    Eye,
    EyeOff,
    Plus,
    Trash,
    Edit,
    Search,
    Star,
    StarFilled,
    External,
    Download,
    Upload,
    Sun,
    Moon,
    Key,
    Check,
    Zap,
    Grid,
    Tag,
    Alert,
    Folder,
    FilePlus,
    Globe,
}

impl Icon {
    const ALL: [Icon; 26] = [
        Icon::Lock,
        Icon::Unlock,
        Icon::Shield,
        Icon::Copy,
        Icon::Eye,
        Icon::EyeOff,
        Icon::Plus,
        Icon::Trash,
        Icon::Edit,
        Icon::Search,
        Icon::Star,
        Icon::StarFilled,
        Icon::External,
        Icon::Download,
        Icon::Upload,
        Icon::Sun,
        Icon::Moon,
        Icon::Key,
        Icon::Check,
        Icon::Zap,
        Icon::Grid,
        Icon::Tag,
        Icon::Alert,
        Icon::Folder,
        Icon::FilePlus,
        Icon::Globe,
    ];

    fn name(self) -> &'static str {
        match self {
            Icon::Lock => "lock",
            Icon::Unlock => "unlock",
            Icon::Shield => "shield",
            Icon::Copy => "copy",
            Icon::Eye => "eye",
            Icon::EyeOff => "eye-off",
            Icon::Plus => "plus",
            Icon::Trash => "trash",
            Icon::Edit => "edit",
            Icon::Search => "search",
            Icon::Star => "star",
            Icon::StarFilled => "star-filled",
            Icon::External => "external",
            Icon::Download => "download",
            Icon::Upload => "upload",
            Icon::Sun => "sun",
            Icon::Moon => "moon",
            Icon::Key => "key",
            Icon::Check => "check",
            Icon::Zap => "zap",
            Icon::Grid => "grid",
            Icon::Tag => "tag",
            Icon::Alert => "alert",
            Icon::Folder => "folder",
            Icon::FilePlus => "file-plus",
            Icon::Globe => "globe",
        }
    }

    fn body(self) -> &'static str {
        match self {
            Icon::Lock => r#"<rect x="3" y="11" width="18" height="11" rx="2"/><path d="M7 11V7a5 5 0 0 1 10 0v4"/>"#,
            Icon::Unlock => r#"<rect x="3" y="11" width="18" height="11" rx="2"/><path d="M7 11V7a5 5 0 0 1 9.9-1"/>"#,
            Icon::Shield => r#"<path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z"/><polyline points="9 12 11 14 15 10"/>"#,
            Icon::Copy => r#"<rect x="9" y="9" width="13" height="13" rx="2"/><path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1"/>"#,
            Icon::Eye => r#"<path d="M1 12s4-8 11-8 11 8 11 8-4 8-11 8-11-8-11-8z"/><circle cx="12" cy="12" r="3"/>"#,
            Icon::EyeOff => r#"<path d="M17.94 17.94A10.07 10.07 0 0 1 12 20c-7 0-11-8-11-8a18.45 18.45 0 0 1 5.06-5.94M9.9 4.24A9.12 9.12 0 0 1 12 4c7 0 11 8 11 8a18.5 18.5 0 0 1-2.16 3.19m-6.72-1.07a3 3 0 1 1-4.24-4.24"/><line x1="1" y1="1" x2="23" y2="23"/>"#,
            Icon::Plus => r#"<line x1="12" y1="5" x2="12" y2="19"/><line x1="5" y1="12" x2="19" y2="12"/>"#,
            Icon::Trash => r#"<polyline points="3 6 5 6 21 6"/><path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6m3 0V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/>"#,
            Icon::Edit => r#"<path d="M17 3a2.83 2.83 0 1 1 4 4L7.5 20.5 2 22l1.5-5.5L17 3z"/>"#,
            Icon::Search => r#"<circle cx="11" cy="11" r="8"/><line x1="21" y1="21" x2="16.65" y2="16.65"/>"#,
            Icon::Star => r#"<polygon points="12 2 15.09 8.26 22 9.27 17 14.14 18.18 21.02 12 17.77 5.82 21.02 7 14.14 2 9.27 8.91 8.26 12 2"/>"#,
            Icon::StarFilled => r#"<polygon fill="black" points="12 2 15.09 8.26 22 9.27 17 14.14 18.18 21.02 12 17.77 5.82 21.02 7 14.14 2 9.27 8.91 8.26 12 2"/>"#,
            Icon::External => r#"<path d="M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6"/><polyline points="15 3 21 3 21 9"/><line x1="10" y1="14" x2="21" y2="3"/>"#,
            Icon::Download => r#"<path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="7 10 12 15 17 10"/><line x1="12" y1="15" x2="12" y2="3"/>"#,
            Icon::Upload => r#"<path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="17 8 12 3 7 8"/><line x1="12" y1="3" x2="12" y2="15"/>"#,
            Icon::Globe => r#"<circle cx="12" cy="12" r="10"/><line x1="2" y1="12" x2="22" y2="12"/><path d="M12 2a15.3 15.3 0 0 1 4 10 15.3 15.3 0 0 1-4 10 15.3 15.3 0 0 1-4-10 15.3 15.3 0 0 1 4-10z"/>"#,
            Icon::Sun => r#"<circle cx="12" cy="12" r="5"/><line x1="12" y1="1" x2="12" y2="3"/><line x1="12" y1="21" x2="12" y2="23"/><line x1="4.22" y1="4.22" x2="5.64" y2="5.64"/><line x1="18.36" y1="18.36" x2="19.78" y2="19.78"/><line x1="1" y1="12" x2="3" y2="12"/><line x1="21" y1="12" x2="23" y2="12"/><line x1="4.22" y1="19.78" x2="5.64" y2="18.36"/><line x1="18.36" y1="5.64" x2="19.78" y2="4.22"/>"#,
            Icon::Moon => r#"<path d="M21 12.79A9 9 0 1 1 11.21 3 7 7 0 0 0 21 12.79z"/>"#,
            Icon::Key => r#"<path d="M21 2l-2 2m-7.61 7.61a5.5 5.5 0 1 1-7.78 7.78 5.5 5.5 0 0 1 7.78-7.78zm0 0L15.5 7.5m0 0l3 3L22 7l-3-3m-3.5 3.5L19 4"/>"#,
            Icon::Check => r#"<polyline points="20 6 9 17 4 12"/>"#,
            Icon::Zap => r#"<polygon points="13 2 3 14 12 14 11 22 21 10 12 10 13 2"/>"#,
            Icon::Grid => r#"<rect x="3" y="3" width="7" height="7" rx="1"/><rect x="14" y="3" width="7" height="7" rx="1"/><rect x="14" y="14" width="7" height="7" rx="1"/><rect x="3" y="14" width="7" height="7" rx="1"/>"#,
            Icon::Tag => r#"<path d="M20.59 13.41l-7.17 7.17a2 2 0 0 1-2.83 0L2 12V2h10l8.59 8.59a2 2 0 0 1 0 2.82z"/><line x1="7" y1="7" x2="7.01" y2="7"/>"#,
            Icon::Alert => r#"<path d="M10.29 3.86L1.82 18a2 2 0 0 0 1.71 3h16.94a2 2 0 0 0 1.71-3L13.71 3.86a2 2 0 0 0-3.42 0z"/><line x1="12" y1="9" x2="12" y2="13"/><line x1="12" y1="17" x2="12.01" y2="17"/>"#,
            Icon::Folder => r#"<path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"/>"#,
            Icon::FilePlus => r#"<path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"/><polyline points="14 2 14 8 20 8"/><line x1="12" y1="18" x2="12" y2="12"/><line x1="9" y1="15" x2="15" y2="15"/>"#,
        }
    }

    fn svg(self) -> String {
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">{}</svg>"#,
            self.body()
        )
    }
}

impl IconNamed for Icon {
    fn path(self) -> SharedString {
        format!("{PREFIX}{}.svg", self.name()).into()
    }
}

/// Ressources de l'application : icônes de Coffre, puis celles de GPUI Kit.
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if let Some(name) = path.strip_prefix(PREFIX).and_then(|p| p.strip_suffix(".svg")) {
            return Ok(Icon::ALL
                .iter()
                .find(|icon| icon.name() == name)
                .map(|icon| Cow::Owned(icon.svg().into_bytes())));
        }
        gpui_kit::assets::Assets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        gpui_kit::assets::Assets.list(path)
    }
}
