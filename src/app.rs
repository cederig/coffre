//! Interface graphique : état, messages, logique de mise à jour et vues.

use crate::crypto::{self, MasterKey};
use crate::generator::{self, Strength};
use crate::icons::{self, Icon};
use crate::style;
use crate::vault::{self, Category, Entry, Settings, Vault};

use chrono::{Local, Utc};
use iced::widget::{
    Space, Text, bottom_center, button, center, checkbox, column, container, hover, mouse_area, opaque,
    operation, pick_list, progress_bar, row, rule, scrollable, slider, space, stack, text,
    text_editor, text_input, toggler, tooltip,
};
use iced::{
    Center, Color, Element, Fill, Font, Padding, Subscription, Task, Theme, clipboard, color,
    event, font, keyboard, mouse, time, window,
};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use uuid::Uuid;
use zeroize::{Zeroize, Zeroizing};

const PASSWORD_ID: &str = "master-password";
const SEARCH_ID: &str = "search";
const TITLE_ID: &str = "entry-title";
const MODAL_INPUT_ID: &str = "modal-input";

const CLIPBOARD_TIMEOUT: Duration = Duration::from_secs(30);
const TOAST_DURATION: Duration = Duration::from_secs(3);
const MIN_MASTER_LENGTH: usize = 8;
/// Délai avant d'enregistrer la taille de la fenêtre (évite d'écrire pendant un redimensionnement).
const SETTINGS_SAVE_DELAY: Duration = Duration::from_secs(1);

/// Champ description : nombre de lignes visibles (au-delà, le champ défile).
const DESCRIPTION_LINES: f32 = 5.0;
const DESCRIPTION_SIZE: f32 = 14.0;
const DESCRIPTION_PADDING: f32 = 10.0;

const SUCCESS: Color = color!(0x3dd68c);
const ERROR: Color = color!(0xf2545b);
const INFO: Color = color!(0x7c6cf2);
const FAVORITE: Color = color!(0xf5b544);

pub struct App {
    settings: Settings,
    path: PathBuf,
    screen: Screen,
    toast: Option<Toast>,
    clipboard: Option<ClipboardSecret>,
    save_settings_at: Option<Instant>,
}

enum Screen {
    Setup(Unlock),
    Locked(Unlock),
    Open(Box<Session>),
}

#[derive(Default)]
struct Unlock {
    password: String,
    confirm: String,
    show: bool,
    busy: bool,
    error: Option<String>,
}

impl Drop for Unlock {
    fn drop(&mut self) {
        self.password.zeroize();
        self.confirm.zeroize();
    }
}

struct Session {
    vault: Vault,
    key: MasterKey,
    search: String,
    filter: Filter,
    selected: Option<Uuid>,
    editor: Option<Form>,
    reveal: bool,
    modal: Option<Modal>,
    last_activity: Instant,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Filter {
    All,
    Favorites,
    Uncategorized,
    Category(Uuid),
}

/// Option de la liste déroulante des catégories du formulaire.
#[derive(Debug, Clone, PartialEq)]
pub struct CategoryChoice {
    id: Option<Uuid>,
    name: String,
}

impl std::fmt::Display for CategoryChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.name)
    }
}

struct Form {
    id: Option<Uuid>,
    title: String,
    username: String,
    password: String,
    url: String,
    tags: String,
    category: Option<Uuid>,
    favorite: bool,
    description: text_editor::Content,
    show_password: bool,
    generator: generator::Options,
    show_generator: bool,
    error: Option<String>,
}

impl Drop for Form {
    fn drop(&mut self) {
        self.password.zeroize();
    }
}

enum Modal {
    ConfirmDelete(Uuid),
    Import {
        file_name: String,
        data: Vec<u8>,
        password: String,
        busy: bool,
        error: Option<String>,
    },
    ChangeMaster {
        current: String,
        new: String,
        confirm: String,
        busy: bool,
        error: Option<String>,
    },
    Export {
        /// Protéger l'export avec un mot de passe différent du mot de passe maître.
        separate: bool,
        password: String,
        confirm: String,
        busy: bool,
        error: Option<String>,
    },
    Category {
        /// `None` pour une nouvelle catégorie.
        id: Option<Uuid>,
        name: String,
        color: u8,
        confirm_delete: bool,
        error: Option<String>,
    },
}

impl Drop for Modal {
    fn drop(&mut self) {
        match self {
            Modal::Import { password, .. } => password.zeroize(),
            Modal::ChangeMaster {
                current,
                new,
                confirm,
                ..
            } => {
                current.zeroize();
                new.zeroize();
                confirm.zeroize();
            }
            Modal::Export { password, confirm, .. } => {
                password.zeroize();
                confirm.zeroize();
            }
            Modal::ConfirmDelete(_) | Modal::Category { .. } => {}
        }
    }
}

struct Toast {
    message: String,
    color: Color,
    icon: Icon,
    until: Instant,
}

struct ClipboardSecret {
    value: Zeroizing<String>,
    clear_at: Instant,
    checking: bool,
}

#[derive(Debug, Clone)]
pub enum Message {
    // Écran de création / déverrouillage
    PasswordChanged(String),
    ConfirmChanged(String),
    ToggleShowPassword,
    Submit,
    VaultCreated(Result<MasterKey, String>),
    VaultOpened(Result<(Vault, MasterKey), String>),
    Restore,
    RestorePicked(Option<Vec<u8>>),

    // Navigation
    Search(String),
    FocusSearch,
    SetFilter(Filter),
    Select(Uuid),
    ToggleReveal,
    ToggleFavorite(Uuid),
    Copy(&'static str, String),
    OpenUrl(String),

    // Édition
    NewEntry,
    EditEntry(Uuid),
    Form(FormMessage),
    SaveEntry,
    CancelEdit,
    AskDelete(Uuid),
    ConfirmDelete,
    CloseModal,

    // Catégories
    NewCategory,
    EditCategory(Uuid),
    CategoryName(String),
    CategoryColor(u8),
    SaveCategory,
    DeleteCategory,

    // Import / export
    Export,
    ExportSeparate(bool),
    ExportPassword(String),
    ExportConfirm(String),
    ExportSubmit,
    ExportTo(Option<PathBuf>),
    ExportKey(PathBuf, Result<MasterKey, String>),
    Import,
    ImportPicked(Option<(String, Vec<u8>)>),
    ImportPassword(String),
    ImportSubmit,
    Imported(Result<Vault, String>),

    // Mot de passe maître
    OpenChangeMaster,
    ChangeMasterField(MasterField, String),
    ChangeMasterSubmit,
    MasterChanged(Result<MasterKey, String>),

    // Divers
    ToggleTheme,
    Lock,
    Tick(Instant),
    Activity,
    ClipboardContent(Option<String>),
    WindowResized(iced::Size),
    Escape,
}

#[derive(Debug, Clone)]
pub enum FormMessage {
    Title(String),
    Username(String),
    Password(String),
    Url(String),
    Tags(String),
    Category(CategoryChoice),
    Favorite(bool),
    Description(text_editor::Action),
    ToggleShow,
    ToggleGenerator,
    Generate,
    Length(u8),
    Uppercase(bool),
    Digits(bool),
    Symbols(bool),
    Ambiguous(bool),
}

#[derive(Debug, Clone, Copy)]
pub enum MasterField {
    Current,
    New,
    Confirm,
}

impl App {
    pub fn new() -> (Self, Task<Message>) {
        // Un fichier `.coffre` passé en argument (double-clic dans le gestionnaire de fichiers)
        // remplace le coffre par défaut.
        let path = std::env::args_os()
            .nth(1)
            .map(PathBuf::from)
            .unwrap_or_else(vault::default_path);
        let screen = if path.exists() {
            Screen::Locked(Unlock::default())
        } else {
            Screen::Setup(Unlock::default())
        };

        (
            Self {
                settings: Settings::load(),
                path,
                screen,
                toast: None,
                clipboard: None,
                save_settings_at: None,
            },
            operation::focus(PASSWORD_ID),
        )
    }

    /// Nom du fichier ouvert, s'il ne s'agit pas du coffre par défaut.
    fn custom_file(&self) -> Option<String> {
        (self.path != vault::default_path())
            .then(|| self.path.file_name().unwrap_or_default().to_string_lossy().into_owned())
    }

    pub fn title(&self) -> String {
        match &self.screen {
            Screen::Open(session) => format!("Coffre — {} éléments", session.vault.entries.len()),
            _ => "Coffre".to_string(),
        }
    }

    pub fn theme(&self) -> Theme {
        style::theme(self.settings.dark)
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let mut subscriptions = vec![
            time::every(Duration::from_secs(1)).map(Message::Tick),
            window::resize_events().map(|(_, size)| Message::WindowResized(size)),
            keyboard::listen().filter_map(shortcut),
        ];
        if matches!(self.screen, Screen::Open(_)) {
            subscriptions.push(event::listen_with(activity));
        }
        Subscription::batch(subscriptions)
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Tick(now) => return self.tick(now),
            Message::Activity => {
                if let Screen::Open(session) = &mut self.screen {
                    session.last_activity = Instant::now();
                }
                return Task::none();
            }
            Message::WindowResized(size) => {
                self.settings.window = Some((size.width, size.height));
                self.save_settings_at = Some(Instant::now() + SETTINGS_SAVE_DELAY);
                return Task::none();
            }
            Message::ToggleTheme => {
                self.settings.dark = !self.settings.dark;
                self.settings.save();
                return Task::none();
            }
            Message::ClipboardContent(content) => {
                let Some(secret) = self.clipboard.take() else {
                    return Task::none();
                };
                if content.as_deref() == Some(secret.value.as_str()) {
                    notify(&mut self.toast, "Presse-papiers effacé", INFO, Icon::Shield);
                    return clipboard::write(String::new());
                }
                return Task::none();
            }
            Message::Lock => {
                if matches!(self.screen, Screen::Open(_)) {
                    self.screen = Screen::Locked(Unlock::default());
                    return operation::focus(PASSWORD_ID);
                }
                return Task::none();
            }
            _ => {}
        }

        match self.screen {
            Screen::Setup(_) | Screen::Locked(_) => self.update_unlock(message),
            Screen::Open(_) => self.update_session(message),
        }
    }

    fn tick(&mut self, now: Instant) -> Task<Message> {
        if self.toast.as_ref().is_some_and(|t| now >= t.until) {
            self.toast = None;
        }

        if self.save_settings_at.is_some_and(|at| now >= at) {
            self.save_settings_at = None;
            self.settings.save();
        }

        if let Screen::Open(session) = &self.screen {
            let minutes = self.settings.auto_lock_minutes;
            if minutes > 0
                && now.duration_since(session.last_activity) >= Duration::from_secs(minutes as u64 * 60)
            {
                self.screen = Screen::Locked(Unlock::default());
                notify(&mut self.toast, "Coffre verrouillé automatiquement", INFO, Icon::Lock);
                return operation::focus(PASSWORD_ID);
            }
        }

        if let Some(secret) = &mut self.clipboard
            && !secret.checking
            && now >= secret.clear_at
        {
            secret.checking = true;
            return clipboard::read().map(Message::ClipboardContent);
        }

        Task::none()
    }

    fn update_unlock(&mut self, message: Message) -> Task<Message> {
        let creating = matches!(self.screen, Screen::Setup(_));
        let (Screen::Setup(unlock) | Screen::Locked(unlock)) = &mut self.screen else {
            return Task::none();
        };

        match message {
            Message::PasswordChanged(password) => {
                unlock.password = password;
                unlock.error = None;
            }
            Message::ConfirmChanged(confirm) => {
                unlock.confirm = confirm;
                unlock.error = None;
            }
            Message::ToggleShowPassword => unlock.show = !unlock.show,
            Message::Submit if !unlock.busy => {
                if creating {
                    if unlock.password.chars().count() < MIN_MASTER_LENGTH {
                        unlock.error = Some(format!(
                            "Le mot de passe maître doit contenir au moins {MIN_MASTER_LENGTH} caractères"
                        ));
                        return Task::none();
                    }
                    if unlock.password != unlock.confirm {
                        unlock.error = Some("Les deux mots de passe ne correspondent pas".into());
                        return Task::none();
                    }
                    unlock.busy = true;
                    let password = Zeroizing::new(unlock.password.clone());
                    return Task::perform(
                        async move { MasterKey::create(&password).map_err(|e| e.to_string()) },
                        Message::VaultCreated,
                    );
                }

                if unlock.password.is_empty() {
                    return Task::none();
                }
                let data = match std::fs::read(&self.path) {
                    Ok(data) => data,
                    Err(e) => {
                        unlock.error = Some(format!("Impossible de lire le coffre : {e}"));
                        return Task::none();
                    }
                };
                unlock.busy = true;
                let password = Zeroizing::new(unlock.password.clone());
                return Task::perform(
                    async move { Vault::decrypt(&password, &data).map_err(|e| e.to_string()) },
                    Message::VaultOpened,
                );
            }
            Message::VaultCreated(Ok(key)) => {
                let vault = Vault::new();
                if let Err(e) = vault::write_file(&self.path, &vault.encrypt(&key)) {
                    unlock.busy = false;
                    unlock.error = Some(format!("Impossible d'enregistrer le coffre : {e}"));
                    return Task::none();
                }
                self.screen = Screen::Open(Box::new(Session::new(vault, key)));
                notify(&mut self.toast, "Votre coffre est prêt !", SUCCESS, Icon::Check);
                return operation::focus(SEARCH_ID);
            }
            Message::VaultOpened(Ok((vault, key))) => {
                let count = vault.entries.len();
                self.screen = Screen::Open(Box::new(Session::new(vault, key)));
                notify(
                    &mut self.toast,
                    format!("Coffre déverrouillé · {count} éléments"),
                    SUCCESS,
                    Icon::Unlock,
                );
                return operation::focus(SEARCH_ID);
            }
            Message::VaultCreated(Err(error)) | Message::VaultOpened(Err(error)) => {
                unlock.busy = false;
                unlock.error = Some(error);
                unlock.password.zeroize();
                return operation::focus(PASSWORD_ID);
            }
            Message::Restore => {
                return Task::perform(
                    async {
                        let handle = rfd::AsyncFileDialog::new()
                            .set_title("Restaurer une sauvegarde")
                            .add_filter("Coffre chiffré", &["coffre"])
                            .pick_file()
                            .await?;
                        Some(handle.read().await)
                    },
                    Message::RestorePicked,
                );
            }
            Message::RestorePicked(Some(data)) => {
                if !crypto::looks_like_vault(&data) {
                    unlock.error = Some("Ce fichier n'est pas un coffre valide".into());
                    return Task::none();
                }
                if let Err(e) = vault::write_file(&self.path, &data) {
                    unlock.error = Some(format!("Impossible de restaurer : {e}"));
                    return Task::none();
                }
                self.screen = Screen::Locked(Unlock::default());
                notify(
                    &mut self.toast,
                    "Sauvegarde restaurée : saisissez son mot de passe",
                    INFO,
                    Icon::Download,
                );
                return operation::focus(PASSWORD_ID);
            }
            _ => {}
        }

        Task::none()
    }

    fn update_session(&mut self, message: Message) -> Task<Message> {
        let App {
            screen,
            toast,
            path,
            clipboard: clipboard_secret,
            ..
        } = self;
        let Screen::Open(session) = screen else {
            return Task::none();
        };

        match message {
            Message::Search(query) => session.search = query,
            Message::FocusSearch => return operation::focus(SEARCH_ID),
            Message::SetFilter(filter) => session.filter = filter,
            Message::Select(id) => {
                session.selected = Some(id);
                session.editor = None;
                session.reveal = false;
            }
            Message::ToggleReveal => session.reveal = !session.reveal,
            Message::ToggleFavorite(id) => {
                if let Some(entry) = session.vault.entries.iter_mut().find(|e| e.id == id) {
                    entry.favorite = !entry.favorite;
                }
                save(path, session, toast);
            }
            Message::Copy(label, value) => {
                if value.is_empty() {
                    return Task::none();
                }
                *clipboard_secret = Some(ClipboardSecret {
                    value: Zeroizing::new(value.clone()),
                    clear_at: Instant::now() + CLIPBOARD_TIMEOUT,
                    checking: false,
                });
                notify(
                    toast,
                    format!("{label} copié · effacé dans {} s", CLIPBOARD_TIMEOUT.as_secs()),
                    SUCCESS,
                    Icon::Copy,
                );
                return clipboard::write(value);
            }
            Message::OpenUrl(url) => {
                let url = normalize_url(&url);
                if !(url.starts_with("https://") || url.starts_with("http://")) {
                    notify(toast, "Seuls les liens http(s) peuvent être ouverts", ERROR, Icon::Alert);
                } else if open_browser(&url).is_err() {
                    notify(toast, "Impossible d'ouvrir le navigateur", ERROR, Icon::Alert);
                }
            }

            Message::NewEntry if session.modal.is_none() => {
                let category = match session.filter {
                    Filter::Category(id) => Some(id),
                    _ => None,
                };
                let mut form = Form::new(category);
                form.favorite = session.filter == Filter::Favorites;
                session.editor = Some(form);
                return operation::focus(TITLE_ID);
            }
            Message::EditEntry(id) => {
                if let Some(entry) = session.vault.get(id) {
                    session.editor = Some(Form::from_entry(entry));
                    return operation::focus(TITLE_ID);
                }
            }
            Message::Form(message) => {
                if let Some(form) = &mut session.editor {
                    form.update(message);
                }
            }
            Message::SaveEntry => {
                let Some(form) = &mut session.editor else {
                    return Task::none();
                };
                if form.title.trim().is_empty() {
                    form.error = Some("Donnez un titre à cette entrée".into());
                    return operation::focus(TITLE_ID);
                }
                let entry = form.to_entry(form.id.and_then(|id| session.vault.get(id)));
                let id = entry.id;
                let is_new = form.id.is_none();
                session.vault.upsert(entry);
                session.editor = None;
                session.selected = Some(id);
                session.reveal = false;
                if save(path, session, toast) {
                    notify(
                        toast,
                        if is_new { "Entrée créée" } else { "Modifications enregistrées" },
                        SUCCESS,
                        Icon::Check,
                    );
                }
            }
            Message::CancelEdit => session.editor = None,
            Message::AskDelete(id) => session.modal = Some(Modal::ConfirmDelete(id)),
            Message::ConfirmDelete => {
                if let Some(Modal::ConfirmDelete(id)) = &session.modal {
                    let id = *id;
                    session.vault.remove(id);
                    session.modal = None;
                    if session.selected == Some(id) {
                        session.selected = None;
                    }
                    if save(path, session, toast) {
                        notify(toast, "Entrée supprimée", INFO, Icon::Trash);
                    }
                }
            }
            Message::CloseModal => {
                let busy = matches!(
                    session.modal,
                    Some(
                        Modal::Import { busy: true, .. }
                            | Modal::ChangeMaster { busy: true, .. }
                            | Modal::Export { busy: true, .. }
                    )
                );
                if !busy {
                    session.modal = None;
                }
            }

            Message::NewCategory => {
                session.modal = Some(Modal::Category {
                    id: None,
                    name: String::new(),
                    color: (session.vault.categories.len() % style::CATEGORY_COLORS.len()) as u8,
                    confirm_delete: false,
                    error: None,
                });
                return operation::focus(MODAL_INPUT_ID);
            }
            Message::EditCategory(id) => {
                if let Some(category) = session.vault.category(id) {
                    session.modal = Some(Modal::Category {
                        id: Some(id),
                        name: category.name.clone(),
                        color: category.color,
                        confirm_delete: false,
                        error: None,
                    });
                    return operation::focus(MODAL_INPUT_ID);
                }
            }
            Message::CategoryName(value) => {
                if let Some(Modal::Category { name, error, confirm_delete, .. }) = &mut session.modal {
                    *name = value;
                    *error = None;
                    *confirm_delete = false;
                }
            }
            Message::CategoryColor(value) => {
                if let Some(Modal::Category { color, confirm_delete, .. }) = &mut session.modal {
                    *color = value;
                    *confirm_delete = false;
                }
            }
            Message::SaveCategory => {
                let Some(Modal::Category { id, name, color, error, .. }) = &mut session.modal else {
                    return Task::none();
                };
                let trimmed = name.trim().to_string();
                if let Err(e) = session.vault.validate_category_name(&trimmed, *id) {
                    *error = Some(e);
                    return operation::focus(MODAL_INPUT_ID);
                }
                let is_new = id.is_none();
                let category = Category {
                    id: id.unwrap_or_else(Uuid::new_v4),
                    name: trimmed,
                    color: *color,
                };
                let category_id = category.id;
                session.vault.upsert_category(category);
                session.modal = None;
                if is_new {
                    // Depuis le formulaire, la nouvelle catégorie est choisie directement.
                    match &mut session.editor {
                        Some(form) => form.category = Some(category_id),
                        None => session.filter = Filter::Category(category_id),
                    }
                }
                if save(path, session, toast) {
                    notify(
                        toast,
                        if is_new { "Catégorie créée" } else { "Catégorie modifiée" },
                        SUCCESS,
                        Icon::Tag,
                    );
                }
            }
            Message::DeleteCategory => {
                let Some(Modal::Category { id: Some(id), confirm_delete, .. }) = &mut session.modal else {
                    return Task::none();
                };
                // Premier clic : demande de confirmation ; second clic : suppression.
                if !*confirm_delete {
                    *confirm_delete = true;
                    return Task::none();
                }
                let id = *id;
                session.vault.remove_category(id);
                session.modal = None;
                if session.filter == Filter::Category(id) {
                    session.filter = Filter::All;
                }
                if let Some(form) = &mut session.editor
                    && form.category == Some(id)
                {
                    form.category = None;
                }
                if save(path, session, toast) {
                    notify(toast, "Catégorie supprimée", INFO, Icon::Trash);
                }
            }

            Message::Export => {
                session.modal = Some(Modal::Export {
                    separate: false,
                    password: String::new(),
                    confirm: String::new(),
                    busy: false,
                    error: None,
                });
            }
            Message::ExportSeparate(value) => {
                if let Some(Modal::Export { separate, error, .. }) = &mut session.modal {
                    *separate = value;
                    *error = None;
                    if value {
                        return operation::focus(MODAL_INPUT_ID);
                    }
                }
            }
            Message::ExportPassword(value) => {
                if let Some(Modal::Export { password, error, .. }) = &mut session.modal {
                    *password = value;
                    *error = None;
                }
            }
            Message::ExportConfirm(value) => {
                if let Some(Modal::Export { confirm, error, .. }) = &mut session.modal {
                    *confirm = value;
                    *error = None;
                }
            }
            Message::ExportSubmit => {
                if let Some(Modal::Export {
                    separate,
                    password,
                    confirm,
                    busy: busy @ false,
                    error,
                }) = &mut session.modal
                {
                    if *separate {
                        if password.chars().count() < MIN_MASTER_LENGTH {
                            *error = Some(format!(
                                "Le mot de passe doit contenir au moins {MIN_MASTER_LENGTH} caractères"
                            ));
                            return Task::none();
                        }
                        if password != confirm {
                            *error = Some("Les deux mots de passe ne correspondent pas".into());
                            return Task::none();
                        }
                    }
                    *busy = true;
                    let file_name = format!("coffre-{}.coffre", Local::now().format("%Y-%m-%d"));
                    return Task::perform(
                        async move {
                            rfd::AsyncFileDialog::new()
                                .set_title("Exporter le coffre")
                                .set_file_name(file_name)
                                .add_filter("Coffre chiffré", &["coffre"])
                                .save_file()
                                .await
                                .map(|handle| handle.path().to_path_buf())
                        },
                        Message::ExportTo,
                    );
                }
            }
            Message::ExportTo(target) => {
                let Some(Modal::Export {
                    separate,
                    password,
                    busy,
                    ..
                }) = &mut session.modal
                else {
                    return Task::none();
                };
                let Some(target) = target else {
                    *busy = false;
                    return Task::none();
                };
                if *separate {
                    // Clé distincte : nouveau sel, dérivation Argon2 hors du fil de l'interface.
                    let password = Zeroizing::new(password.clone());
                    return Task::perform(
                        async move { MasterKey::create(&password).map_err(|e| e.to_string()) },
                        move |key| Message::ExportKey(target.clone(), key),
                    );
                }
                let data = session.vault.encrypt(&session.key);
                export_file(session, toast, &target, &data);
            }
            Message::ExportKey(target, result) => match result {
                Ok(key) => {
                    let data = session.vault.encrypt(&key);
                    export_file(session, toast, &target, &data);
                }
                Err(e) => {
                    if let Some(Modal::Export { busy, error, .. }) = &mut session.modal {
                        *busy = false;
                        *error = Some(e);
                    }
                }
            },
            Message::Import => {
                return Task::perform(
                    async {
                        let handle = rfd::AsyncFileDialog::new()
                            .set_title("Importer un coffre")
                            .add_filter("Coffre chiffré", &["coffre"])
                            .pick_file()
                            .await?;
                        Some((handle.file_name(), handle.read().await))
                    },
                    Message::ImportPicked,
                );
            }
            Message::ImportPicked(Some((file_name, data))) => {
                if !crypto::looks_like_vault(&data) {
                    notify(toast, "Ce fichier n'est pas un coffre valide", ERROR, Icon::Alert);
                    return Task::none();
                }
                session.modal = Some(Modal::Import {
                    file_name,
                    data,
                    password: String::new(),
                    busy: false,
                    error: None,
                });
                return operation::focus(MODAL_INPUT_ID);
            }
            Message::ImportPassword(value) => {
                if let Some(Modal::Import { password, error, .. }) = &mut session.modal {
                    *password = value;
                    *error = None;
                }
            }
            Message::ImportSubmit => {
                if let Some(Modal::Import {
                    data,
                    password,
                    busy: busy @ false,
                    ..
                }) = &mut session.modal
                {
                    *busy = true;
                    let data = data.clone();
                    let password = Zeroizing::new(password.clone());
                    return Task::perform(
                        async move {
                            Vault::decrypt(&password, &data)
                                .map(|(vault, _)| vault)
                                .map_err(|e| e.to_string())
                        },
                        Message::Imported,
                    );
                }
            }
            Message::Imported(result) => match result {
                Ok(imported) => {
                    let (added, updated) = session.vault.merge(imported);
                    session.modal = None;
                    if save(path, session, toast) {
                        notify(
                            toast,
                            format!("Import terminé · {added} ajoutée(s), {updated} mise(s) à jour"),
                            SUCCESS,
                            Icon::Download,
                        );
                    }
                }
                Err(e) => {
                    if let Some(Modal::Import { busy, error, password, .. }) = &mut session.modal {
                        *busy = false;
                        *error = Some(e);
                        password.zeroize();
                    }
                    return operation::focus(MODAL_INPUT_ID);
                }
            },

            Message::OpenChangeMaster => {
                session.modal = Some(Modal::ChangeMaster {
                    current: String::new(),
                    new: String::new(),
                    confirm: String::new(),
                    busy: false,
                    error: None,
                });
                return operation::focus(MODAL_INPUT_ID);
            }
            Message::ChangeMasterField(field, value) => {
                if let Some(Modal::ChangeMaster {
                    current,
                    new,
                    confirm,
                    error,
                    ..
                }) = &mut session.modal
                {
                    *error = None;
                    match field {
                        MasterField::Current => *current = value,
                        MasterField::New => *new = value,
                        MasterField::Confirm => *confirm = value,
                    }
                }
            }
            Message::ChangeMasterSubmit => {
                if let Some(Modal::ChangeMaster {
                    current,
                    new,
                    confirm,
                    busy: busy @ false,
                    error,
                }) = &mut session.modal
                {
                    if new.chars().count() < MIN_MASTER_LENGTH {
                        *error = Some(format!(
                            "Le nouveau mot de passe doit contenir au moins {MIN_MASTER_LENGTH} caractères"
                        ));
                        return Task::none();
                    }
                    if new != confirm {
                        *error = Some("Les deux mots de passe ne correspondent pas".into());
                        return Task::none();
                    }
                    let data = match std::fs::read(&*path) {
                        Ok(data) => data,
                        Err(e) => {
                            *error = Some(format!("Impossible de lire le coffre : {e}"));
                            return Task::none();
                        }
                    };
                    *busy = true;
                    let current = Zeroizing::new(current.clone());
                    let new = Zeroizing::new(new.clone());
                    return Task::perform(
                        async move {
                            crypto::open(&current, &data)
                                .map_err(|_| "Le mot de passe actuel est incorrect".to_string())?;
                            MasterKey::create(&new).map_err(|e| e.to_string())
                        },
                        Message::MasterChanged,
                    );
                }
            }
            Message::MasterChanged(result) => match result {
                Ok(key) => {
                    session.key = key;
                    session.modal = None;
                    if save(path, session, toast) {
                        notify(toast, "Mot de passe maître modifié", SUCCESS, Icon::Key);
                    }
                }
                Err(e) => {
                    if let Some(Modal::ChangeMaster { busy, error, .. }) = &mut session.modal {
                        *busy = false;
                        *error = Some(e);
                    }
                }
            },

            Message::Escape => {
                if session.modal.is_some() {
                    return self.update(Message::CloseModal);
                } else if session.editor.is_some() {
                    session.editor = None;
                } else if !session.search.is_empty() {
                    session.search.clear();
                }
            }
            _ => {}
        }

        Task::none()
    }

    pub fn view(&self) -> Element<'_, Message> {
        let content = match &self.screen {
            Screen::Setup(unlock) => view_unlock(unlock, true, self.custom_file()),
            Screen::Locked(unlock) => view_unlock(unlock, false, self.custom_file()),
            Screen::Open(session) => session.view(self.settings.dark),
        };

        match &self.toast {
            Some(toast) => stack![content, bottom_center(view_toast(toast)).padding(24)].into(),
            None => content,
        }
    }
}

/// Enregistre le coffre ; affiche une erreur et renvoie `false` en cas d'échec.
/// Écrit l'export, ferme la fenêtre en cas de succès et affiche le résultat.
fn export_file(session: &mut Session, toast: &mut Option<Toast>, target: &std::path::Path, data: &[u8]) {
    match vault::write_file(target, data) {
        Ok(()) => {
            session.modal = None;
            notify(
                toast,
                format!(
                    "Coffre exporté vers {}",
                    target.file_name().unwrap_or_default().to_string_lossy()
                ),
                SUCCESS,
                Icon::Upload,
            );
        }
        Err(e) => {
            if let Some(Modal::Export { busy, error, .. }) = &mut session.modal {
                *busy = false;
                *error = Some(format!("Échec de l'export : {e}"));
            }
        }
    }
}

fn save(path: &std::path::Path, session: &Session, toast: &mut Option<Toast>) -> bool {
    match vault::write_file(path, &session.vault.encrypt(&session.key)) {
        Ok(()) => true,
        Err(e) => {
            notify(toast, format!("Échec de l'enregistrement : {e}"), ERROR, Icon::Alert);
            false
        }
    }
}

fn notify(toast: &mut Option<Toast>, message: impl Into<String>, color: Color, icon: Icon) {
    *toast = Some(Toast {
        message: message.into(),
        color,
        icon,
        until: Instant::now() + TOAST_DURATION,
    });
}

fn shortcut(event: keyboard::Event) -> Option<Message> {
    let keyboard::Event::KeyPressed { key, modifiers, .. } = event else {
        return None;
    };
    match key.as_ref() {
        keyboard::Key::Named(keyboard::key::Named::Escape) => Some(Message::Escape),
        keyboard::Key::Character("n") if modifiers.command() => Some(Message::NewEntry),
        keyboard::Key::Character("f") if modifiers.command() => Some(Message::FocusSearch),
        keyboard::Key::Character("l") if modifiers.command() => Some(Message::Lock),
        keyboard::Key::Character("s") if modifiers.command() => Some(Message::SaveEntry),
        _ => None,
    }
}

fn activity(event: iced::Event, _status: event::Status, _window: window::Id) -> Option<Message> {
    match event {
        iced::Event::Keyboard(_)
        | iced::Event::Mouse(mouse::Event::ButtonPressed(_))
        | iced::Event::Mouse(mouse::Event::WheelScrolled { .. }) => Some(Message::Activity),
        _ => None,
    }
}

fn normalize_url(url: &str) -> String {
    let url = url.trim();
    if url.contains("://") {
        url.to_string()
    } else {
        format!("https://{url}")
    }
}

fn url_host(url: &str) -> &str {
    let url = url.trim();
    let without_scheme = url.split_once("://").map_or(url, |(_, rest)| rest);
    without_scheme.split(['/', '?', '#']).next().unwrap_or(without_scheme)
}

impl Session {
    fn new(vault: Vault, key: MasterKey) -> Self {
        Self {
            vault,
            key,
            search: String::new(),
            filter: Filter::All,
            selected: None,
            editor: None,
            reveal: false,
            modal: None,
            last_activity: Instant::now(),
        }
    }

    fn visible(&self) -> Vec<&Entry> {
        let mut entries: Vec<&Entry> = self
            .vault
            .entries
            .iter()
            .filter(|e| match self.filter {
                Filter::All => true,
                Filter::Favorites => e.favorite,
                Filter::Uncategorized => e.category.is_none(),
                Filter::Category(id) => e.category == Some(id),
            })
            .filter(|e| e.matches(self.search.trim()))
            .collect();
        entries.sort_by_key(|e| (!e.favorite, e.title.to_lowercase()));
        entries
    }

    fn view(&self, dark: bool) -> Element<'_, Message> {
        let main = row![
            self.view_nav(dark),
            rule::vertical(1),
            self.view_list(),
            rule::vertical(1),
            self.view_detail(),
        ]
        .height(Fill);

        match &self.modal {
            Some(modal) => with_modal(main, self.view_modal(modal)),
            None => main.into(),
        }
    }

    fn view_nav(&self, dark: bool) -> Element<'_, Message> {
        let entries = &self.vault.entries;
        let nav_item = |icon: Element<'static, Message>, label: String, count: usize, filter: Filter| {
            button(
                row![
                    icon,
                    text(label).size(14),
                    space::horizontal(),
                    dim(count.to_string()).size(12)
                ]
                .spacing(10)
                .align_y(Center),
            )
            .width(Fill)
            .padding([8, 10])
            .style(style::list_item(self.filter == filter))
            .on_press(Message::SetFilter(filter))
        };

        let mut categories = column![].spacing(2);
        for category in self.vault.sorted_categories() {
            let count = entries.iter().filter(|e| e.category == Some(category.id)).count();
            let item = nav_item(
                dot(style::category_color(category.color)),
                category.name.clone(),
                count,
                Filter::Category(category.id),
            );
            // Le bouton de modification apparaît au survol, par-dessus le compteur.
            let edit = container(
                tooltip(
                    button(icons::themed(Icon::Edit, 13.0))
                        .padding(6)
                        .style(style::nav_edit)
                        .on_press(Message::EditCategory(category.id)),
                    tip("Modifier la catégorie"),
                    tooltip::Position::Right,
                )
                .style(style::modal_card),
            )
            .align_right(Fill)
            .center_y(Fill)
            .padding(Padding::ZERO.right(4));
            categories = categories.push(hover(item, edit));
        }
        let uncategorized = entries.iter().filter(|e| e.category.is_none()).count();
        if uncategorized > 0 {
            categories = categories.push(nav_item(
                dot(style::muted(&style::theme(dark))),
                "Sans catégorie".into(),
                uncategorized,
                Filter::Uncategorized,
            ));
        }

        let categories_header = row![
            section_label("Catégories"),
            space::horizontal(),
            tooltip(
                button(icons::themed(Icon::Plus, 14.0))
                    .padding(4)
                    .style(style::ghost)
                    .on_press(Message::NewCategory),
                tip("Nouvelle catégorie"),
                tooltip::Position::Right,
            )
            .style(style::modal_card),
        ]
        .align_y(Center)
        .padding(Padding::ZERO.right(6));

        let action = |icon: Icon, label: &'static str, message: Message| {
            button(
                row![icons::themed(icon, 16.0), text(label).size(14)]
                    .spacing(10)
                    .align_y(Center),
            )
            .width(Fill)
            .padding([8, 10])
            .style(style::ghost)
            .on_press(message)
        };

        let content = column![
            row![
                icons::colored(Icon::Shield, 26.0, INFO),
                text("Coffre").size(22).font(bold())
            ]
            .spacing(10)
            .align_y(Center),
            Space::new().height(20),
            section_label("Coffre"),
            nav_item(icons::themed(Icon::Grid, 16.0), "Tous les éléments".into(), entries.len(), Filter::All),
            nav_item(
                icons::themed(Icon::Star, 16.0),
                "Favoris".into(),
                entries.iter().filter(|e| e.favorite).count(),
                Filter::Favorites
            ),
            Space::new().height(14),
            categories_header,
            scrollable(categories).height(Fill),
            action(Icon::Download, "Importer…", Message::Import),
            action(Icon::Upload, "Exporter…", Message::Export),
            action(Icon::Key, "Mot de passe maître", Message::OpenChangeMaster),
            action(
                if dark { Icon::Sun } else { Icon::Moon },
                if dark { "Thème clair" } else { "Thème sombre" },
                Message::ToggleTheme
            ),
            action(Icon::Lock, "Verrouiller", Message::Lock),
        ]
        .spacing(4)
        .padding(16);

        container(content)
            .width(230)
            .height(Fill)
            .style(style::nav_panel)
            .into()
    }

    fn view_list(&self) -> Element<'_, Message> {
        let title = match self.filter {
            Filter::All => "Tous les éléments".to_string(),
            Filter::Favorites => "Favoris".to_string(),
            Filter::Uncategorized => "Sans catégorie".to_string(),
            Filter::Category(id) => self
                .vault
                .category(id)
                .map(|c| c.name.clone())
                .unwrap_or_default(),
        };

        let mut heading = row![text(title).size(18).font(bold()).wrapping(text::Wrapping::None)]
            .spacing(4)
            .align_y(Center)
            .width(Fill);
        if let Filter::Category(id) = self.filter {
            heading = heading.push(icon_button(Icon::Edit, "Modifier la catégorie", Message::EditCategory(id)));
        }

        let header = row![
            heading,
            tooltip(
                button(
                    row![
                        icons::colored(Icon::Plus, 14.0, Color::WHITE),
                        text("Nouveau").size(14)
                    ]
                    .spacing(6)
                    .align_y(Center)
                )
                .padding([7, 12])
                .style(style::primary)
                .on_press(Message::NewEntry),
                tip("Nouvelle entrée (Ctrl+N)"),
                tooltip::Position::Bottom,
            )
            .style(style::modal_card),
        ]
        .align_y(Center);

        let search = stack![
            text_input("Rechercher…", &self.search)
                .id(SEARCH_ID)
                .on_input(Message::Search)
                .padding(Padding::new(10.0).left(36))
                .size(14)
                .style(style::input),
            container(icons::themed(Icon::Search, 16.0)).padding(Padding::ZERO.left(12).top(11)),
        ];

        let entries = self.visible();
        let list: Element<'_, Message> = if entries.is_empty() {
            let (message, hint) = if self.vault.entries.is_empty() {
                ("Votre coffre est vide", "Créez votre première entrée avec « Nouveau »")
            } else if self.search.trim().is_empty() && matches!(self.filter, Filter::Category(_)) {
                ("Cette catégorie est vide", "Ajoutez-y une entrée avec « Nouveau »")
            } else {
                ("Aucun résultat", "Essayez une autre recherche ou un autre filtre")
            };
            center(
                column![
                    icons::themed(Icon::Search, 28.0),
                    text(message).size(15).font(semibold()),
                    dim(hint).size(12).center(),
                ]
                .spacing(8)
                .align_x(Center),
            )
            .into()
        } else {
            scrollable(
                column(entries.iter().map(|entry| self.view_list_item(entry)))
                    .spacing(4)
                    .padding(Padding::ZERO.right(12)),
            )
            .height(Fill)
            .into()
        };

        container(
            column![
                header,
                search,
                dim(format!("{} élément(s)", entries.len())).size(12),
                list
            ]
            .spacing(12)
            .padding(16),
        )
        .width(330)
        .height(Fill)
        .style(style::list_panel)
        .into()
    }

    fn view_list_item<'a>(&'a self, entry: &'a Entry) -> Element<'a, Message> {
        let subtitle = if !entry.username.is_empty() {
            entry.username.as_str()
        } else {
            url_host(&entry.url)
        };

        let mut content = row![
            avatar(entry, 38.0),
            column![
                text(&entry.title)
                    .size(14)
                    .font(semibold())
                    .wrapping(text::Wrapping::None),
                dim(subtitle).size(12).wrapping(text::Wrapping::None),
            ]
            .spacing(2)
            .width(Fill),
        ]
        .spacing(12)
        .align_y(Center);

        if entry.favorite {
            content = content.push(icons::colored(Icon::StarFilled, 14.0, FAVORITE));
        }

        button(content)
            .width(Fill)
            .padding(10)
            .style(style::list_item(self.selected == Some(entry.id)))
            .on_press(Message::Select(entry.id))
            .into()
    }

    fn view_detail(&self) -> Element<'_, Message> {
        if let Some(form) = &self.editor {
            return form.view(&self.vault);
        }

        match self.selected.and_then(|id| self.vault.get(id)) {
            Some(entry) => self.view_entry(entry),
            None => center(
                column![
                    container(icons::colored(Icon::Shield, 48.0, INFO)).padding(24).style(|theme: &Theme| {
                        container::Style {
                            background: Some(theme.palette().primary.scale_alpha(0.12).into()),
                            border: iced::Border::default().rounded(999),
                            ..container::Style::default()
                        }
                    }),
                    text("Vos mots de passe, en sécurité").size(22).font(bold()),
                    dim("Sélectionnez une entrée dans la liste ou créez-en une nouvelle.").size(14),
                    button(text("Créer une entrée").size(14))
                        .padding([10, 18])
                        .style(style::primary)
                        .on_press(Message::NewEntry),
                    dim("Ctrl+N nouvelle entrée · Ctrl+F rechercher · Ctrl+L verrouiller").size(12),
                ]
                .spacing(14)
                .align_x(Center),
            )
            .into(),
        }
    }

    fn view_entry<'a>(&'a self, entry: &'a Entry) -> Element<'a, Message> {
        let mut meta = row![].spacing(10).align_y(Center);
        if let Some(category) = entry.category.and_then(|id| self.vault.category(id)) {
            meta = meta.push(chip(category.name.clone(), style::category_color(category.color)));
        }
        if !entry.url.is_empty() {
            meta = meta.push(dim(url_host(&entry.url)).size(13));
        }

        let header = row![
            avatar(entry, 64.0),
            column![text(&entry.title).size(26).font(bold()), meta].spacing(6).width(Fill),
            tooltip(
                button(if entry.favorite {
                    icons::colored(Icon::StarFilled, 18.0, FAVORITE)
                } else {
                    icons::themed(Icon::Star, 18.0)
                })
                .padding(8)
                .style(style::ghost)
                .on_press(Message::ToggleFavorite(entry.id)),
                tip(if entry.favorite { "Retirer des favoris" } else { "Ajouter aux favoris" }),
                tooltip::Position::Bottom,
            )
            .style(style::modal_card),
            button(
                row![icons::themed(Icon::Edit, 15.0), text("Modifier").size(14)]
                    .spacing(8)
                    .align_y(Center)
            )
            .padding([8, 14])
            .style(style::secondary)
            .on_press(Message::EditEntry(entry.id)),
            // Séparateur : éloigne l'action destructive de « Modifier ».
            container(rule::vertical(1)).height(24).padding([0, 6]),
            button(
                row![icons::danger(Icon::Trash, 15.0), text("Supprimer").size(14)]
                    .spacing(8)
                    .align_y(Center)
            )
            .padding([8, 14])
            .style(style::danger_outline)
            .on_press(Message::AskDelete(entry.id)),
        ]
        .spacing(12)
        .align_y(Center);

        let mut fields: Vec<Element<'a, Message>> = Vec::new();
        if !entry.username.is_empty() {
            fields.push(field(
                "Identifiant",
                text(&entry.username).size(15).into(),
                vec![icon_button(
                    Icon::Copy,
                    "Copier l'identifiant",
                    Message::Copy("Identifiant", entry.username.clone()),
                )],
            ));
        }
        if !entry.password.is_empty() {
            let value: Element<'a, Message> = if self.reveal {
                text(&entry.password).size(15).font(Font::MONOSPACE).into()
            } else {
                text("•".repeat(entry.password.chars().count().clamp(8, 16)))
                    .size(15)
                    .font(Font::MONOSPACE)
                    .into()
            };
            fields.push(field(
                "Mot de passe",
                column![value, strength_meter(&entry.password, &[&entry.title, &entry.username])].spacing(8).into(),
                vec![
                    icon_button(
                        if self.reveal { Icon::EyeOff } else { Icon::Eye },
                        if self.reveal { "Masquer" } else { "Afficher" },
                        Message::ToggleReveal,
                    ),
                    icon_button(
                        Icon::Copy,
                        "Copier le mot de passe",
                        Message::Copy("Mot de passe", entry.password.clone()),
                    ),
                ],
            ));
        }
        if !entry.url.is_empty() {
            fields.push(field(
                "Site web",
                text(&entry.url).size(15).color(INFO).into(),
                vec![
                    icon_button(Icon::External, "Ouvrir dans le navigateur", Message::OpenUrl(entry.url.clone())),
                    icon_button(Icon::Copy, "Copier l'adresse", Message::Copy("Adresse", entry.url.clone())),
                ],
            ));
        }

        let mut body = column![header].spacing(20);

        if !fields.is_empty() {
            let mut card = column![];
            for (i, field) in fields.into_iter().enumerate() {
                if i > 0 {
                    card = card.push(rule::horizontal(1));
                }
                card = card.push(field);
            }
            body = body.push(container(card).style(style::card));
        }

        if !entry.description.trim().is_empty() {
            body = body.push(
                container(
                    column![section_label("Description"), text(&entry.description).size(14)].spacing(8),
                )
                .padding([16, 18])
                .width(Fill)
                .style(style::card),
            );
        }

        if !entry.tags.is_empty() {
            body = body.push(
                row(entry.tags.iter().map(|tag| chip(format!("#{tag}"), INFO)))
                    .spacing(8)
                    .wrap(),
            );
        }

        let mut dates = format!(
            "Créé le {} · Modifié le {}",
            entry.created_at.with_timezone(&Local).format("%d/%m/%Y à %H:%M"),
            entry.updated_at.with_timezone(&Local).format("%d/%m/%Y à %H:%M"),
        );
        if let Some(changed) = entry.password_changed_at {
            let days = (Utc::now() - changed).num_days();
            dates.push_str(&match days {
                0 => " · Mot de passe changé aujourd'hui".to_string(),
                1 => " · Mot de passe changé hier".to_string(),
                d => format!(" · Mot de passe changé il y a {d} jours"),
            });
        }
        body = body.push(dim(dates).size(12));

        scrollable(container(body.padding(32).max_width(820)).center_x(Fill))
            .height(Fill)
            .into()
    }

    fn view_modal<'a>(&'a self, modal: &'a Modal) -> Element<'a, Message> {
        match modal {
            Modal::ConfirmDelete(id) => {
                let title = self.vault.get(*id).map(|e| e.title.as_str()).unwrap_or("");
                column![
                    container(icons::colored(Icon::Alert, 28.0, ERROR))
                        .padding(14)
                        .style(style::error_box),
                    text(format!("Supprimer « {title} » ?")).size(20).font(bold()),
                    dim("Cette action est définitive. L'entrée sera supprimée de votre coffre.").size(14),
                    row![
                        space::horizontal(),
                        button(text("Annuler").size(14))
                            .padding([9, 16])
                            .style(style::secondary)
                            .on_press(Message::CloseModal),
                        button(text("Supprimer").size(14))
                            .padding([9, 16])
                            .style(style::danger)
                            .on_press(Message::ConfirmDelete),
                    ]
                    .spacing(10),
                ]
                .spacing(14)
                .into()
            }
            Modal::Import {
                file_name,
                password,
                busy,
                error,
                ..
            } => column![
                row![icons::colored(Icon::Download, 24.0, INFO), text("Importer un coffre").size(20).font(bold())]
                    .spacing(10)
                    .align_y(Center),
                dim(format!("Fichier : {file_name}")).size(13),
                dim("Les entrées seront fusionnées avec votre coffre. En cas de doublon, la version la plus récente est conservée.")
                    .size(13),
                labeled(
                    "Mot de passe de ce fichier",
                    text_input("Mot de passe", password)
                        .id(MODAL_INPUT_ID)
                        .secure(true)
                        .on_input(Message::ImportPassword)
                        .on_submit(Message::ImportSubmit)
                        .padding(11)
                        .style(style::input)
                        .into()
                ),
                error_message(error.as_deref()),
                modal_buttons(
                    if *busy { "Déchiffrement…" } else { "Importer" },
                    (!*busy && !password.is_empty()).then_some(Message::ImportSubmit),
                ),
            ]
            .spacing(14)
            .into(),
            Modal::ChangeMaster {
                current,
                new,
                confirm,
                busy,
                error,
            } => {
                let input = |placeholder: &'static str, value: &'a String, field: MasterField| {
                    text_input(placeholder, value)
                        .secure(true)
                        .on_input(move |v| Message::ChangeMasterField(field, v))
                        .on_submit(Message::ChangeMasterSubmit)
                        .padding(11)
                        .style(style::input)
                };
                column![
                    row![icons::colored(Icon::Key, 24.0, INFO), text("Mot de passe maître").size(20).font(bold())]
                        .spacing(10)
                        .align_y(Center),
                    labeled(
                        "Mot de passe actuel",
                        input("Mot de passe actuel", current, MasterField::Current)
                            .id(MODAL_INPUT_ID)
                            .into()
                    ),
                    labeled(
                        "Nouveau mot de passe",
                        column![
                            input("Nouveau mot de passe", new, MasterField::New),
                            strength_meter(new, &[])
                        ]
                        .spacing(8)
                        .into()
                    ),
                    labeled(
                        "Confirmation",
                        input("Confirmez le nouveau mot de passe", confirm, MasterField::Confirm).into()
                    ),
                    error_message(error.as_deref()),
                    modal_buttons(
                        if *busy { "Chiffrement…" } else { "Changer le mot de passe" },
                        (!*busy).then_some(Message::ChangeMasterSubmit),
                    ),
                ]
                .spacing(14)
                .into()
            }
            Modal::Export {
                separate,
                password,
                confirm,
                busy,
                error,
            } => {
                let mut body = column![
                    row![icons::colored(Icon::Upload, 24.0, INFO), text("Exporter le coffre").size(20).font(bold())]
                        .spacing(10)
                        .align_y(Center),
                    dim("Le fichier exporté est chiffré. Il peut être importé dans Coffre ou ouvert par double-clic.")
                        .size(13),
                    toggler(*separate)
                        .label("Protéger l'export avec un autre mot de passe")
                        .on_toggle_maybe((!*busy).then_some(Message::ExportSeparate))
                        .size(20)
                        .text_size(14),
                ]
                .spacing(14);

                if *separate {
                    let input = |placeholder: &'static str, value: &'a String, on_input: fn(String) -> Message| {
                        text_input(placeholder, value)
                            .secure(true)
                            .on_input(on_input)
                            .on_submit(Message::ExportSubmit)
                            .padding(11)
                            .style(style::input)
                    };
                    body = body
                        .push(labeled(
                            "Mot de passe de l'export",
                            column![
                                input("Mot de passe", password, Message::ExportPassword).id(MODAL_INPUT_ID),
                                strength_meter(password, &[]),
                            ]
                            .spacing(8)
                            .into(),
                        ))
                        .push(labeled(
                            "Confirmation",
                            input("Confirmez le mot de passe", confirm, Message::ExportConfirm).into(),
                        ))
                        .push(
                            container(
                                row![
                                    icons::colored(Icon::Alert, 16.0, FAVORITE),
                                    text("Notez-le : il sera demandé pour importer ou ouvrir ce fichier.").size(13)
                                ]
                                .spacing(10)
                                .align_y(Center),
                            )
                            .padding(10)
                            .width(Fill)
                            .style(style::warning_box),
                        );
                } else {
                    body = body.push(dim("L'export utilisera votre mot de passe maître actuel.").size(13));
                }

                body.push(error_message(error.as_deref()))
                    .push(modal_buttons(
                        match (*busy, *separate) {
                            (false, _) => "Choisir l'emplacement…",
                            (true, true) => "Chiffrement…",
                            (true, false) => "Export…",
                        },
                        (!*busy).then_some(Message::ExportSubmit),
                    ))
                    .into()
            }
            Modal::Category {
                id,
                name,
                color,
                confirm_delete,
                error,
            } => {
                let swatches = row(style::CATEGORY_COLORS.iter().enumerate().map(|(i, c)| {
                    button(Space::new().width(26).height(26))
                        .padding(0)
                        .style(style::swatch(*c, i as u8 == *color))
                        .on_press(Message::CategoryColor(i as u8))
                        .into()
                }))
                .spacing(8)
                .wrap();

                let preview_name = if name.trim().is_empty() {
                    "Aperçu".to_string()
                } else {
                    name.trim().to_string()
                };

                let mut content = column![
                    row![
                        icons::colored(Icon::Tag, 24.0, INFO),
                        text(if id.is_some() { "Modifier la catégorie" } else { "Nouvelle catégorie" })
                            .size(20)
                            .font(bold())
                    ]
                    .spacing(10)
                    .align_y(Center),
                    labeled(
                        "Nom",
                        text_input("ex. Administratif, Santé, Maison…", name)
                            .id(MODAL_INPUT_ID)
                            .on_input(Message::CategoryName)
                            .on_submit(Message::SaveCategory)
                            .padding(11)
                            .style(style::input)
                            .into()
                    ),
                    labeled("Couleur", swatches.into()),
                    row![dim("Aperçu :").size(12), chip(preview_name, style::category_color(*color))]
                        .spacing(10)
                        .align_y(Center),
                    error_message(error.as_deref()),
                ]
                .spacing(14);

                if let (Some(id), true) = (id, *confirm_delete) {
                    let count = self.vault.entries.iter().filter(|e| e.category == Some(*id)).count();
                    let warning = match count {
                        0 => "Cette catégorie est vide. Confirmez la suppression.".to_string(),
                        1 => "1 entrée n'aura plus de catégorie (elle n'est pas supprimée). Confirmez la suppression.".to_string(),
                        n => format!("{n} entrées n'auront plus de catégorie (elles ne sont pas supprimées). Confirmez la suppression."),
                    };
                    content = content.push(
                        container(
                            row![icons::colored(Icon::Alert, 16.0, FAVORITE), text(warning).size(13)]
                                .spacing(10)
                                .align_y(Center),
                        )
                        .padding(10)
                        .width(Fill)
                        .style(style::warning_box),
                    );
                }

                let mut buttons = row![].spacing(10).align_y(Center);
                if id.is_some() {
                    buttons = buttons.push(
                        button(
                            row![
                                icons::colored(Icon::Trash, 14.0, Color::WHITE),
                                text(if *confirm_delete { "Confirmer" } else { "Supprimer" }).size(14)
                            ]
                            .spacing(6)
                            .align_y(Center),
                        )
                        .padding([9, 14])
                        .style(style::danger)
                        .on_press(Message::DeleteCategory),
                    );
                }
                buttons = buttons.push(space::horizontal()).push(
                    button(text("Annuler").size(14))
                        .padding([9, 16])
                        .style(style::secondary)
                        .on_press(Message::CloseModal),
                ).push(
                    button(text(if id.is_some() { "Enregistrer" } else { "Créer" }).size(14))
                        .padding([9, 16])
                        .style(style::primary)
                        .on_press(Message::SaveCategory),
                );

                content.push(buttons).into()
            }
        }
    }
}

impl Form {
    fn new(category: Option<Uuid>) -> Self {
        Self {
            id: None,
            title: String::new(),
            username: String::new(),
            password: String::new(),
            url: String::new(),
            tags: String::new(),
            category,
            favorite: false,
            description: text_editor::Content::new(),
            show_password: false,
            generator: generator::Options::default(),
            show_generator: false,
            error: None,
        }
    }

    fn from_entry(entry: &Entry) -> Self {
        Self {
            id: Some(entry.id),
            title: entry.title.clone(),
            username: entry.username.clone(),
            password: entry.password.clone(),
            url: entry.url.clone(),
            tags: entry.tags.join(", "),
            category: entry.category,
            favorite: entry.favorite,
            description: text_editor::Content::with_text(&entry.description),
            show_password: false,
            generator: generator::Options::default(),
            show_generator: false,
            error: None,
        }
    }

    fn to_entry(&self, previous: Option<&Entry>) -> Entry {
        let now = Utc::now();
        let mut tags: Vec<String> = Vec::new();
        for tag in self.tags.split(',').map(str::trim).filter(|t| !t.is_empty()) {
            if !tags.iter().any(|t| t.eq_ignore_ascii_case(tag)) {
                tags.push(tag.to_string());
            }
        }
        let password_changed = previous.is_none_or(|p| p.password != self.password);
        let mut description = self.description.text();
        description.truncate(description.trim_end().len());

        Entry {
            id: self.id.unwrap_or_else(Uuid::new_v4),
            title: self.title.trim().to_string(),
            username: self.username.trim().to_string(),
            password: self.password.clone(),
            url: self.url.trim().to_string(),
            description,
            tags,
            category: self.category,
            legacy_category: None,
            favorite: self.favorite,
            created_at: previous.map_or(now, |p| p.created_at),
            updated_at: now,
            password_changed_at: if password_changed && !self.password.is_empty() {
                Some(now)
            } else {
                previous.and_then(|p| p.password_changed_at)
            },
        }
    }

    fn update(&mut self, message: FormMessage) {
        self.error = None;
        match message {
            FormMessage::Title(v) => self.title = v,
            FormMessage::Username(v) => self.username = v,
            FormMessage::Password(v) => {
                self.password.zeroize();
                self.password = v;
            }
            FormMessage::Url(v) => self.url = v,
            FormMessage::Tags(v) => self.tags = v,
            FormMessage::Category(choice) => self.category = choice.id,
            FormMessage::Favorite(f) => self.favorite = f,
            FormMessage::Description(action) => self.description.perform(action),
            FormMessage::ToggleShow => self.show_password = !self.show_password,
            FormMessage::ToggleGenerator => self.show_generator = !self.show_generator,
            FormMessage::Generate => {
                self.password.zeroize();
                self.password = generator::generate(&self.generator);
                self.show_password = true;
            }
            FormMessage::Length(length) => {
                self.generator.length = length;
                self.regenerate();
            }
            FormMessage::Uppercase(v) => {
                self.generator.uppercase = v;
                self.regenerate();
            }
            FormMessage::Digits(v) => {
                self.generator.digits = v;
                self.regenerate();
            }
            FormMessage::Symbols(v) => {
                self.generator.symbols = v;
                self.regenerate();
            }
            FormMessage::Ambiguous(v) => {
                self.generator.avoid_ambiguous = v;
                self.regenerate();
            }
        }
    }

    /// Quand le panneau du générateur est ouvert, chaque réglage produit un nouveau mot de passe.
    fn regenerate(&mut self) {
        if self.show_generator {
            self.password.zeroize();
            self.password = generator::generate(&self.generator);
        }
    }

    fn view<'a>(&'a self, vault: &'a Vault) -> Element<'a, Message> {
        let input = |placeholder: &'static str, value: &String, on_input: fn(String) -> FormMessage| {
            text_input(placeholder, value)
                .on_input(move |v| Message::Form(on_input(v)))
                .on_submit(Message::SaveEntry)
                .padding(11)
                .size(14)
                .style(style::input)
        };

        let password_row = row![
            input("Mot de passe", &self.password, FormMessage::Password)
                .secure(!self.show_password)
                .font(Font::MONOSPACE),
            icon_button(
                if self.show_password { Icon::EyeOff } else { Icon::Eye },
                if self.show_password { "Masquer" } else { "Afficher" },
                Message::Form(FormMessage::ToggleShow),
            ),
            tooltip(
                button(
                    row![icons::colored(Icon::Zap, 14.0, Color::WHITE), text("Générer").size(14)]
                        .spacing(6)
                        .align_y(Center)
                )
                .padding([10, 14])
                .style(style::primary)
                .on_press(Message::Form(FormMessage::Generate)),
                tip("Générer un mot de passe robuste"),
                tooltip::Position::Top,
            )
            .style(style::modal_card),
        ]
        .spacing(8)
        .align_y(Center);

        let mut password_block = column![
            password_row,
            row![
                container(strength_meter(&self.password, &[&self.title, &self.username, &self.url])).width(Fill),
                button(
                    dim(if self.show_generator { "Masquer les options ▴" } else { "Options du générateur ▾" })
                        .size(12)
                )
                .padding([2, 6])
                .style(style::ghost)
                .on_press(Message::Form(FormMessage::ToggleGenerator)),
            ]
            .spacing(10)
            .align_y(Center),
        ]
        .spacing(8);

        if self.show_generator {
            let options = &self.generator;
            let option = |label: &'static str, value: bool, on_toggle: fn(bool) -> FormMessage| {
                toggler(value)
                    .label(label)
                    .text_size(13)
                    .on_toggle(move |v| Message::Form(on_toggle(v)))
            };
            password_block = password_block.push(
                container(
                    column![
                        row![
                            text("Longueur").size(13).width(80),
                            slider(8..=64, options.length, |v| Message::Form(FormMessage::Length(v))),
                            text(options.length.to_string()).size(13).font(Font::MONOSPACE).width(28),
                        ]
                        .spacing(12)
                        .align_y(Center),
                        row![
                            option("Majuscules", options.uppercase, FormMessage::Uppercase),
                            option("Chiffres", options.digits, FormMessage::Digits),
                            option("Symboles", options.symbols, FormMessage::Symbols),
                        ]
                        .spacing(20),
                        option(
                            "Éviter les caractères ambigus (l, I, O, 0, 1)",
                            options.avoid_ambiguous,
                            FormMessage::Ambiguous
                        ),
                    ]
                    .spacing(12),
                )
                .padding(14)
                .style(style::list_panel),
            );
        }

        let none = CategoryChoice {
            id: None,
            name: "Aucune".into(),
        };
        let choices: Vec<CategoryChoice> = std::iter::once(none.clone())
            .chain(vault.sorted_categories().into_iter().map(|c| CategoryChoice {
                id: Some(c.id),
                name: c.name.clone(),
            }))
            .collect();
        let selected = choices
            .iter()
            .find(|c| c.id == self.category)
            .cloned()
            .unwrap_or(none);

        let card = column![
            labeled("Titre *", input("ex. GitHub, Banque, Netflix…", &self.title, FormMessage::Title).id(TITLE_ID).into()),
            row![
                labeled(
                    "Catégorie",
                    row![
                        pick_list(choices, Some(selected), |c| Message::Form(FormMessage::Category(c)))
                            .padding(10)
                            .width(Fill)
                            .style(style::select),
                        icon_button(Icon::Plus, "Nouvelle catégorie", Message::NewCategory),
                    ]
                    .spacing(6)
                    .align_y(Center)
                    .into()
                ),
                container(
                    checkbox(self.favorite)
                        .label("Favori")
                        .on_toggle(|v| Message::Form(FormMessage::Favorite(v)))
                )
                .padding(Padding::ZERO.top(24))
                .width(120),
            ]
            .spacing(16),
            labeled("Identifiant ou e-mail", input("nom@exemple.fr", &self.username, FormMessage::Username).into()),
            labeled("Mot de passe", password_block.into()),
            labeled("Site web", input("https://exemple.fr", &self.url, FormMessage::Url).into()),
            labeled("Tags", input("perso, important… (séparés par des virgules)", &self.tags, FormMessage::Tags).into()),
            labeled(
                "Description",
                text_editor(&self.description)
                    .placeholder("Notes, questions secrètes, codes de récupération…")
                    .on_action(|action| Message::Form(FormMessage::Description(action)))
                    .height(DESCRIPTION_LINES * DESCRIPTION_SIZE * 1.3 + 2.0 * DESCRIPTION_PADDING)
                    .padding(DESCRIPTION_PADDING)
                    .size(DESCRIPTION_SIZE)
                    .style(style::editor)
                    .into()
            ),
        ]
        .spacing(16);

        let body = column![
            text(if self.id.is_some() { "Modifier l'entrée" } else { "Nouvelle entrée" })
                .size(26)
                .font(bold()),
            container(card).padding(22).style(style::card),
            error_message(self.error.as_deref()),
        ]
        .spacing(18)
        .padding(32)
        .max_width(820);

        // Barre d'actions fixe : toujours visible, quelle que soit la hauteur de la fenêtre.
        let actions = container(
            row![
                dim("Ctrl+S pour enregistrer · Échap pour annuler").size(12),
                space::horizontal(),
                button(text("Annuler").size(14))
                    .padding([9, 16])
                    .style(style::secondary)
                    .on_press(Message::CancelEdit),
                button(
                    row![icons::colored(Icon::Check, 15.0, Color::WHITE), text("Enregistrer").size(14)]
                        .spacing(6)
                        .align_y(Center)
                )
                .padding([9, 16])
                .style(style::primary)
                .on_press(Message::SaveEntry),
            ]
            .spacing(10)
            .align_y(Center),
        )
        .padding([14, 32])
        .max_width(820);
        let actions = container(actions).center_x(Fill);

        column![
            scrollable(container(body).center_x(Fill)).height(Fill),
            rule::horizontal(1),
            actions,
        ]
        .into()
    }
}

// --- Écran de verrouillage ---------------------------------------------------

fn view_unlock(unlock: &Unlock, creating: bool, file: Option<String>) -> Element<'_, Message> {
    let logo = container(icons::colored(
        if creating { Icon::Shield } else { Icon::Lock },
        34.0,
        Color::WHITE,
    ))
    .padding(18)
    .style(|theme: &Theme| container::Style {
        background: Some(theme.palette().primary.into()),
        border: iced::Border::default().rounded(999),
        ..container::Style::default()
    });

    let password = row![
        text_input("Mot de passe maître", &unlock.password)
            .id(PASSWORD_ID)
            .secure(!unlock.show)
            .on_input(Message::PasswordChanged)
            .on_submit(Message::Submit)
            .padding(12)
            .size(16)
            .style(style::input),
        icon_button(
            if unlock.show { Icon::EyeOff } else { Icon::Eye },
            if unlock.show { "Masquer" } else { "Afficher" },
            Message::ToggleShowPassword,
        ),
    ]
    .spacing(8)
    .align_y(Center);

    let mut form = column![password].spacing(12);
    if creating {
        form = form.push(
            text_input("Confirmez le mot de passe", &unlock.confirm)
                .secure(!unlock.show)
                .on_input(Message::ConfirmChanged)
                .on_submit(Message::Submit)
                .padding(12)
                .size(16)
                .style(style::input),
        );
        form = form.push(strength_meter(&unlock.password, &[]));
        form = form.push(
            container(
                row![
                    icons::colored(Icon::Alert, 16.0, color!(0xf5b544)),
                    text("Ce mot de passe ne peut pas être récupéré : ne l'oubliez pas !").size(13)
                ]
                .spacing(10)
                .align_y(Center),
            )
            .padding(10)
            .width(Fill)
            .style(style::warning_box),
        );
    }
    form = form.push(error_message(unlock.error.as_deref()));

    let label = match (creating, unlock.busy) {
        (true, false) => "Créer mon coffre",
        (true, true) => "Création…",
        (false, false) => "Déverrouiller",
        (false, true) => "Déverrouillage…",
    };
    form = form.push(
        button(text(label).size(15).font(semibold()).center().width(Fill))
            .width(Fill)
            .padding(12)
            .style(style::primary)
            .on_press_maybe((!unlock.busy).then_some(Message::Submit)),
    );
    if creating {
        form = form.push(
            container(
                button(dim("Restaurer une sauvegarde existante…").size(13))
                    .style(style::ghost)
                    .on_press(Message::Restore),
            )
            .center_x(Fill),
        );
    }

    let card = container(
        column![
            logo,
            text(if creating { "Bienvenue dans Coffre" } else { "Coffre verrouillé" })
                .size(26)
                .font(bold()),
            dim(if creating {
                "Choisissez un mot de passe maître pour protéger vos identifiants."
            } else {
                "Saisissez votre mot de passe maître pour continuer."
            })
            .size(14)
            .center(),
        ]
        .push(file.map(|name| {
            container(
                row![icons::colored(Icon::Key, 14.0, INFO), text(name).size(13).font(semibold())]
                    .spacing(8)
                    .align_y(Center),
            )
            .padding([4, 12])
            .style(style::chip(INFO))
        }))
        .push(form)
        .spacing(16)
        .align_x(Center),
    )
    .padding(36)
    .width(440)
    .style(style::card);

    center(card).into()
}

// --- Composants --------------------------------------------------------------

fn bold() -> Font {
    Font {
        weight: font::Weight::Bold,
        ..Font::DEFAULT
    }
}

fn semibold() -> Font {
    Font {
        weight: font::Weight::Semibold,
        ..Font::DEFAULT
    }
}

fn dim<'a>(content: impl text::IntoFragment<'a>) -> Text<'a> {
    text(content).style(|theme: &Theme| text::Style {
        color: Some(style::muted(theme)),
    })
}

fn section_label<'a>(label: &'a str) -> Element<'a, Message> {
    container(dim(label.to_uppercase()).size(11).font(semibold()))
        .padding(Padding::ZERO.left(10).bottom(4))
        .into()
}

fn tip<'a>(label: &'a str) -> Element<'a, Message> {
    container(text(label).size(12)).padding([4, 8]).into()
}

fn icon_button<'a>(icon: Icon, label: &'a str, message: Message) -> Element<'a, Message> {
    tooltip(
        button(icons::themed(icon, 16.0))
            .padding(9)
            .style(style::ghost)
            .on_press(message),
        tip(label),
        tooltip::Position::Top,
    )
    .style(style::modal_card)
    .into()
}

fn labeled<'a>(label: &'a str, content: Element<'a, Message>) -> Element<'a, Message> {
    column![dim(label).size(12).font(semibold()), content]
        .spacing(6)
        .width(Fill)
        .into()
}

fn field<'a>(
    label: &'a str,
    value: Element<'a, Message>,
    actions: Vec<Element<'a, Message>>,
) -> Element<'a, Message> {
    row![
        column![dim(label).size(12), value].spacing(6).width(Fill),
        row(actions).spacing(2)
    ]
    .spacing(12)
    .align_y(Center)
    .padding([14, 18])
    .into()
}

fn avatar<'a>(entry: &Entry, size: f32) -> Element<'a, Message> {
    let initial = entry
        .title
        .chars()
        .find(|c| c.is_alphanumeric())
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "?".into());
    container(text(initial).size(size * 0.42).font(bold()))
        .center(size)
        .style(style::avatar(style::avatar_color(&entry.title)))
        .into()
}

fn chip<'a>(label: String, color: Color) -> Element<'a, Message> {
    container(text(label).size(12).font(semibold()))
        .padding([3, 10])
        .style(style::chip(color))
        .into()
}

fn dot<'a>(color: Color) -> Element<'a, Message> {
    container(Space::new())
        .width(10)
        .height(10)
        .style(move |_: &Theme| container::Style {
            background: Some(color.into()),
            border: iced::Border::default().rounded(999),
            ..container::Style::default()
        })
        .center(16)
        .into()
}

fn strength_color(strength: Strength) -> Color {
    match strength {
        Strength::VeryWeak => color!(0xf2545b),
        Strength::Weak => color!(0xfb923c),
        Strength::Medium => color!(0xf5b544),
        Strength::Strong => color!(0x3dd68c),
        Strength::Excellent => color!(0x2dd4bf),
    }
}

fn strength_meter<'a>(password: &str, user_inputs: &[&str]) -> Element<'a, Message> {
    if password.is_empty() {
        return Space::new().height(6).into();
    }
    let estimate = generator::strength(password, user_inputs);
    let color = strength_color(estimate.level);
    let mut meter = column![
        row![
            progress_bar(0.0..=1.0, estimate.level.ratio())
                .girth(6)
                .style(style::strength_bar(color)),
            text(estimate.level.label()).size(12).color(color).width(80),
        ]
        .spacing(10)
        .align_y(Center),
        dim(format!("Temps estimé pour le casser : {}", estimate.crack_time)).size(12),
    ]
    .spacing(4);
    if let Some(warning) = estimate.warning {
        meter = meter.push(
            row![icons::colored(Icon::Alert, 12.0, color), text(warning).size(12).color(color)]
                .spacing(6)
                .align_y(Center),
        );
    }
    meter.into()
}

/// Ouvre un lien dans le navigateur par défaut, sans passer par un shell.
fn open_browser(url: &str) -> std::io::Result<()> {
    #[cfg(windows)]
    let mut command = {
        let mut command = std::process::Command::new("rundll32");
        command.arg("url.dll,FileProtocolHandler");
        command
    };
    #[cfg(target_os = "macos")]
    let mut command = std::process::Command::new("open");
    #[cfg(not(any(windows, target_os = "macos")))]
    let mut command = std::process::Command::new("xdg-open");
    command.arg(url).spawn().map(|_| ())
}

fn error_message<'a>(error: Option<&str>) -> Element<'a, Message> {
    match error {
        Some(error) => container(
            row![icons::colored(Icon::Alert, 16.0, ERROR), text(error.to_string()).size(13)]
                .spacing(10)
                .align_y(Center),
        )
        .padding(10)
        .width(Fill)
        .style(style::error_box)
        .into(),
        None => Space::new().into(),
    }
}

fn modal_buttons<'a>(label: &'a str, on_submit: Option<Message>) -> Element<'a, Message> {
    row![
        space::horizontal(),
        button(text("Annuler").size(14))
            .padding([9, 16])
            .style(style::secondary)
            .on_press(Message::CloseModal),
        button(text(label).size(14))
            .padding([9, 16])
            .style(style::primary)
            .on_press_maybe(on_submit),
    ]
    .spacing(10)
    .into()
}

fn with_modal<'a>(
    base: impl Into<Element<'a, Message>>,
    content: Element<'a, Message>,
) -> Element<'a, Message> {
    stack![
        base.into(),
        opaque(
            mouse_area(
                center(opaque(
                    container(content).width(460).padding(28).style(style::modal_card)
                ))
                .style(style::backdrop)
            )
            .on_press(Message::CloseModal)
        )
    ]
    .into()
}

fn view_toast(toast: &Toast) -> Element<'_, Message> {
    container(
        row![icons::colored(toast.icon, 18.0, toast.color), text(&toast.message).size(14)]
            .spacing(10)
            .align_y(Center),
    )
    .padding([12, 18])
    .style(style::toast(toast.color))
    .into()
}
