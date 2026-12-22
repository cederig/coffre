//! Interface graphique (GPUI + GPUI Kit) : état, logique et vues.

use crate::crypto::{self, MasterKey};
use crate::generator::{self, Strength};
use crate::i18n;
use crate::icons::Icon;
use crate::style::{self, hex};
use crate::vault::{self, Category, Entry, Settings, Vault};

use chrono::{Local, Utc};
use gpui_kit::base::TextSelection;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon as UiIcon, IndexPath, Sizable as _, TitleBar, WindowExt as _,
    alert::Alert,
    button::{Button, ButtonVariant, ButtonVariants as _},
    checkbox::Checkbox,
    dialog::Dialog,
    h_flex,
    input::{self, Input, InputEvent, InputState, Textarea, TextareaState},
    label::Label,
    menu::{DropdownMenu as _, PopupMenuItem},
    notification::Notification,
    scroll::ScrollableElement as _,
    searchable_list::SearchableListItem,
    select::{Select, SelectEvent, SelectState},
    slider::{Slider, SliderEvent, SliderState},
    switch::Switch,
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use uuid::Uuid;
use zeroize::Zeroizing;

const CLIPBOARD_TIMEOUT: Duration = Duration::from_secs(30);
const MIN_MASTER_LENGTH: usize = 8;
/// Délai avant d'enregistrer la taille de la fenêtre (évite d'écrire pendant un redimensionnement).
const SETTINGS_SAVE_DELAY: Duration = Duration::from_secs(1);
const KEY_CONTEXT: &str = "Coffre";

gpui_kit::actions!(coffre, [NewEntry, FocusSearch, LockVault, SaveEntry, Cancel]);

/// Raccourcis clavier de l'application.
pub fn init(cx: &mut App) {
    #[cfg(target_os = "macos")]
    let keys = ["cmd-n", "cmd-f", "cmd-l", "cmd-s"];
    #[cfg(not(target_os = "macos"))]
    let keys = ["ctrl-n", "ctrl-f", "ctrl-l", "ctrl-s"];
    cx.bind_keys([
        KeyBinding::new(keys[0], NewEntry, Some(KEY_CONTEXT)),
        KeyBinding::new(keys[1], FocusSearch, Some(KEY_CONTEXT)),
        KeyBinding::new(keys[2], LockVault, Some(KEY_CONTEXT)),
        KeyBinding::new(keys[3], SaveEntry, Some(KEY_CONTEXT)),
        KeyBinding::new("escape", Cancel, Some(KEY_CONTEXT)),
    ]);
}

// --- État ----------------------------------------------------------------------

pub struct CoffreApp {
    settings: Settings,
    path: PathBuf,
    screen: Screen,
    clipboard: Option<ClipboardSecret>,
    save_settings_at: Option<Instant>,
    focus: FocusHandle,
    title: SharedString,
    _tick: Task<()>,
    _subscriptions: Vec<Subscription>,
}

enum Screen {
    Setup(Unlock),
    Locked(Unlock),
    Open(Box<Session>),
}

struct Unlock {
    password: Entity<InputState>,
    confirm: Entity<InputState>,
    busy: bool,
    error: Option<SharedString>,
    _subscriptions: Vec<Subscription>,
}

struct Session {
    vault: Vault,
    key: MasterKey,
    search: Entity<InputState>,
    filter: Filter,
    selected: Option<Uuid>,
    editor: Option<Form>,
    reveal: bool,
    modal: Option<ModalState>,
    next_modal_id: u64,
    last_activity: Instant,
    _subscriptions: Vec<Subscription>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Filter {
    All,
    Favorites,
    Uncategorized,
    Category(Uuid),
}

/// Option de la liste déroulante des catégories du formulaire.
#[derive(Clone)]
struct CategoryChoice {
    id: Option<Uuid>,
    name: SharedString,
}

impl SearchableListItem for CategoryChoice {
    type Value = Option<Uuid>;

    fn title(&self) -> SharedString {
        self.name.clone()
    }

    fn value(&self) -> &Self::Value {
        &self.id
    }
}

type CategorySelect = SelectState<Vec<CategoryChoice>>;

struct Form {
    id: Option<Uuid>,
    title: Entity<InputState>,
    username: Entity<InputState>,
    password: Entity<InputState>,
    url: Entity<InputState>,
    tags: Entity<InputState>,
    description: Entity<TextareaState>,
    category: Option<Uuid>,
    category_select: Entity<CategorySelect>,
    favorite: bool,
    generator: generator::Options,
    show_generator: bool,
    length: Entity<SliderState>,
    error: Option<SharedString>,
    _subscriptions: Vec<Subscription>,
}

struct ModalState {
    id: u64,
    modal: Modal,
    _subscriptions: Vec<Subscription>,
}

enum Modal {
    Import {
        file_name: String,
        data: Vec<u8>,
        password: Entity<InputState>,
        busy: bool,
        error: Option<SharedString>,
    },
    ChangeMaster {
        current: Entity<InputState>,
        new: Entity<InputState>,
        confirm: Entity<InputState>,
        busy: bool,
        error: Option<SharedString>,
    },
    Export {
        /// Protéger l'export avec un mot de passe différent du mot de passe maître.
        separate: bool,
        password: Entity<InputState>,
        confirm: Entity<InputState>,
        busy: bool,
        error: Option<SharedString>,
    },
    Category {
        /// `None` pour une nouvelle catégorie.
        id: Option<Uuid>,
        name: Entity<InputState>,
        color: u8,
        confirm_delete: bool,
        error: Option<SharedString>,
    },
}

impl Modal {
    fn busy(&self) -> bool {
        match self {
            Modal::Import { busy, .. } | Modal::ChangeMaster { busy, .. } | Modal::Export { busy, .. } => *busy,
            Modal::Category { .. } => false,
        }
    }

    fn set_error(&mut self, value: Option<SharedString>) {
        match self {
            Modal::Import { error, .. }
            | Modal::ChangeMaster { error, .. }
            | Modal::Export { error, .. }
            | Modal::Category { error, .. } => *error = value,
        }
    }
}

struct ClipboardSecret {
    value: Zeroizing<String>,
    clear_at: Instant,
}

#[derive(Clone, Copy)]
enum Level {
    Success,
    Info,
    Error,
}

fn toast(window: &mut Window, cx: &mut App, level: Level, message: impl Into<SharedString>) {
    let message: SharedString = message.into();
    let note = match level {
        Level::Success => Notification::success(message),
        Level::Info => Notification::info(message),
        Level::Error => Notification::error(message),
    };
    window.push_notification(note, cx);
}

fn input_value(input: &Entity<InputState>, cx: &App) -> Zeroizing<String> {
    Zeroizing::new(input.read(cx).value().to_string())
}

fn clear_input(input: &Entity<InputState>, window: &mut Window, cx: &mut App) {
    input.update(cx, |state, cx| state.set_value("", window, cx));
}

fn set_placeholder(input: &Entity<InputState>, text: SharedString, window: &mut Window, cx: &mut App) {
    input.update(cx, |state, cx| state.set_placeholder(text, window, cx));
}

fn focus_input(input: &Entity<InputState>, window: &mut Window, cx: &mut App) {
    input.update(cx, |state, cx| state.focus(window, cx));
}

// --- Construction --------------------------------------------------------------

impl CoffreApp {
    pub fn new(settings: Settings, window: &mut Window, cx: &mut Context<Self>) -> Self {
        // Un fichier `.coffre` passé en argument (double-clic dans le gestionnaire de fichiers),
        // sinon le dernier coffre ouvert, sinon le coffre par défaut.
        let path = std::env::args_os()
            .nth(1)
            .map(PathBuf::from)
            .or_else(|| settings.last_file.clone().filter(|path| path.exists()))
            .unwrap_or_else(vault::default_path);
        let screen = Self::screen_for(&path, window, cx);

        let bounds = cx.observe_window_bounds(window, |this, window, _| this.window_resized(window));
        let tick = cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                if this.update_in(cx, |this, window, cx| this.tick(window, cx)).is_err() {
                    break;
                }
            }
        });

        Self {
            settings,
            path,
            screen,
            clipboard: None,
            save_settings_at: None,
            focus: cx.focus_handle(),
            title: "Coffre".into(),
            _tick: tick,
            _subscriptions: vec![bounds],
        }
    }

    /// Écran d'accueil d'un fichier : déverrouillage s'il existe, création sinon.
    fn screen_for(path: &Path, window: &mut Window, cx: &mut Context<Self>) -> Screen {
        if path.exists() {
            Screen::Locked(Unlock::new(window, cx))
        } else {
            Screen::Setup(Unlock::new(window, cx))
        }
    }

    /// Nom du fichier ouvert.
    fn file_name(&self) -> SharedString {
        self.path.file_name().unwrap_or_default().to_string_lossy().into_owned().into()
    }

    /// Chemin du fichier ouvert, le dossier personnel abrégé en `~`.
    fn display_path(&self) -> String {
        let home = directories::BaseDirs::new().map(|dirs| dirs.home_dir().to_path_buf());
        match home.as_deref().and_then(|home| self.path.strip_prefix(home).ok()) {
            Some(relative) => format!("~{}{}", std::path::MAIN_SEPARATOR, relative.display()),
            None => self.path.display().to_string(),
        }
    }

    /// Ferme le coffre en cours et passe au fichier `path` (déverrouillage ou création).
    fn switch_file(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.screen = Self::screen_for(&path, window, cx);
        self.path = path;
        self.settings.last_file = Some(self.path.clone());
        self.settings.save();
        clear_strength_cache();
        window.defer(cx, |window, cx| window.close_all_dialogs(cx));
        cx.notify();
    }

    /// Ouvre un coffre existant choisi par l'utilisateur.
    fn open_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |this, cx| {
            let picked = cx
                .background_executor()
                .spawn(async {
                    let handle = rfd::AsyncFileDialog::new()
                        .set_title(tr!("file.open_title"))
                        .add_filter(tr!("file.filter"), &["coffre"])
                        .pick_file()
                        .await?;
                    let data = handle.read().await;
                    Some((handle.path().to_path_buf(), data))
                })
                .await;
            if let Some((path, data)) = picked {
                this.update_in(cx, |this, window, cx| {
                    if crypto::looks_like_vault(&data) {
                        this.switch_file(path, window, cx);
                    } else {
                        toast(window, cx, Level::Error, tr!("error.invalid_file"));
                    }
                })
                .ok();
            }
        })
        .detach();
    }

    /// Crée un nouveau coffre à l'emplacement choisi par l'utilisateur.
    fn new_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |this, cx| {
            let picked = cx
                .background_executor()
                .spawn(async {
                    rfd::AsyncFileDialog::new()
                        .set_title(tr!("file.new_title"))
                        .add_filter(tr!("file.filter"), &["coffre"])
                        .set_file_name("coffre.coffre")
                        .save_file()
                        .await
                        .map(|handle| handle.path().with_extension("coffre"))
                })
                .await;
            if let Some(path) = picked {
                this.update_in(cx, |this, window, cx| {
                    // Un fichier existant n'est jamais écrasé : il est simplement ouvert.
                    let existed = path.exists();
                    this.switch_file(path, window, cx);
                    if existed {
                        toast(window, cx, Level::Info, tr!("file.exists"));
                    }
                })
                .ok();
            }
        })
        .detach();
    }

    fn session(&self) -> Option<&Session> {
        match &self.screen {
            Screen::Open(session) => Some(session),
            _ => None,
        }
    }

    fn session_mut(&mut self) -> Option<&mut Session> {
        match &mut self.screen {
            Screen::Open(session) => Some(session),
            _ => None,
        }
    }

    fn unlock_mut(&mut self) -> Option<&mut Unlock> {
        match &mut self.screen {
            Screen::Setup(unlock) | Screen::Locked(unlock) => Some(unlock),
            Screen::Open(_) => None,
        }
    }

    fn touch(&mut self) {
        if let Some(session) = self.session_mut() {
            session.last_activity = Instant::now();
        }
    }

    fn window_resized(&mut self, window: &mut Window) {
        // Taille « restaurée » : celle d'une fenêtre maximisée n'est pas mémorisée.
        let size = window.window_bounds().get_bounds().size;
        self.settings.window = Some((f32::from(size.width), f32::from(size.height)));
        self.save_settings_at = Some(Instant::now() + SETTINGS_SAVE_DELAY);
    }

    fn tick(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let now = Instant::now();

        if self.save_settings_at.is_some_and(|at| now >= at) {
            self.save_settings_at = None;
            self.settings.save();
        }

        if let Some(session) = self.session() {
            let minutes = self.settings.auto_lock_minutes;
            if minutes > 0
                && now.duration_since(session.last_activity) >= Duration::from_secs(minutes as u64 * 60)
            {
                self.lock(window, cx);
                toast(window, cx, Level::Info, tr!("toast.auto_locked"));
            }
        }

        if self.clipboard.as_ref().is_some_and(|secret| now >= secret.clear_at) {
            let secret = self.clipboard.take().expect("presse-papiers");
            let current = cx.read_from_clipboard().and_then(|item| item.text()).map(Zeroizing::new);
            // Le presse-papiers n'est effacé que s'il contient encore la valeur copiée.
            if current.as_deref().map(String::as_str) == Some(secret.value.as_str()) {
                cx.write_to_clipboard(ClipboardItem::new_string(String::new()));
                toast(window, cx, Level::Info, tr!("toast.clipboard_cleared"));
            }
        }
    }

    fn lock(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.session().is_none() {
            return;
        }
        self.screen = Screen::Locked(Unlock::new(window, cx));
        clear_strength_cache();
        window.defer(cx, |window, cx| window.close_all_dialogs(cx));
        cx.notify();
    }

    fn toggle_theme(&mut self, cx: &mut Context<Self>) {
        self.settings.dark = !self.settings.dark;
        self.settings.save();
        style::set_dark(self.settings.dark, cx);
        cx.notify();
    }

    /// Change la langue de l'interface (`None` : celle du système).
    fn set_language(&mut self, language: Option<&'static str>, window: &mut Window, cx: &mut Context<Self>) {
        self.settings.language = language.map(str::to_string);
        self.settings.save();
        i18n::apply(language);
        // Textes gardés d'un rendu à l'autre : jauges, erreurs et indications des champs.
        clear_strength_cache();
        match &mut self.screen {
            Screen::Setup(unlock) | Screen::Locked(unlock) => {
                unlock.error = None;
                set_placeholder(&unlock.password, tr!("master.password"), window, cx);
                set_placeholder(&unlock.confirm, tr!("password.confirm"), window, cx);
            }
            Screen::Open(session) => {
                set_placeholder(&session.search, tr!("list.search"), window, cx);
                if let Some(form) = &mut session.editor {
                    form.retranslate(&session.vault, window, cx);
                }
            }
        }
        cx.notify();
    }

    /// Bouton affichant la langue actuelle, avec un menu pour en changer.
    fn language_button(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let this = cx.entity().downgrade();
        let choice = self.settings.language.clone();
        Button::new("language")
            .ghost()
            .xsmall()
            .label(i18n::current_name())
            .dropdown_menu_with_anchor(Anchor::BottomLeft, move |menu, _, _| {
                let system = (None, tr!("language.system"));
                let languages = i18n::LANGUAGES.map(|(code, name)| (Some(code), name.into()));
                std::iter::once(system).chain(languages).fold(menu, |menu, (code, name)| {
                    let this = this.clone();
                    menu.item(
                        PopupMenuItem::new(name)
                            .checked(choice.as_deref() == code)
                            .on_click(move |_, window, cx| {
                                this.update(cx, |app, cx| app.set_language(code, window, cx)).ok();
                            }),
                    )
                })
            })
    }
}

// --- Écran de création / déverrouillage --------------------------------------

impl Unlock {
    fn new(window: &mut Window, cx: &mut Context<CoffreApp>) -> Self {
        let password = cx.new(|cx| {
            InputState::new(window, cx)
                .masked(true)
                .placeholder(tr!("master.password"))
        });
        let confirm = cx.new(|cx| {
            InputState::new(window, cx)
                .masked(true)
                .placeholder(tr!("password.confirm"))
        });
        let subscriptions = [&password, &confirm]
            .into_iter()
            .map(|input| {
                cx.subscribe_in(input, window, |this, _, event: &InputEvent, window, cx| match event {
                    InputEvent::Change => {
                        if let Some(unlock) = this.unlock_mut() {
                            unlock.error = None;
                        }
                        cx.notify();
                    }
                    InputEvent::PressEnter { .. } => this.submit_unlock(window, cx),
                    _ => {}
                })
            })
            .collect();
        focus_input(&password, window, cx);
        Self {
            password,
            confirm,
            busy: false,
            error: None,
            _subscriptions: subscriptions,
        }
    }
}

impl CoffreApp {
    fn submit_unlock(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let creating = matches!(self.screen, Screen::Setup(_));
        let path = self.path.clone();
        let Some(unlock) = self.unlock_mut() else {
            return;
        };
        if unlock.busy {
            return;
        }
        let password = input_value(&unlock.password, cx);

        if creating {
            if password.chars().count() < MIN_MASTER_LENGTH {
                unlock.error = Some(
                    tr!("error.master_length", min = MIN_MASTER_LENGTH),
                );
                cx.notify();
                return;
            }
            if *password != *input_value(&unlock.confirm, cx) {
                unlock.error = Some(tr!("error.mismatch"));
                cx.notify();
                return;
            }
            unlock.busy = true;
            cx.notify();
            cx.spawn_in(window, async move |this, cx| {
                let result = cx
                    .background_executor()
                    .spawn(async move { MasterKey::create(&password).map_err(|e| e.to_string()) })
                    .await;
                this.update_in(cx, |this, window, cx| this.vault_created(result, window, cx)).ok();
            })
            .detach();
            return;
        }

        if password.is_empty() {
            return;
        }
        let data = match std::fs::read(&path) {
            Ok(data) => data,
            Err(e) => {
                unlock.error = Some(tr!("error.read", error = e));
                cx.notify();
                return;
            }
        };
        unlock.busy = true;
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { Vault::decrypt(&password, &data).map_err(|e| e.to_string()) })
                .await;
            this.update_in(cx, |this, window, cx| this.vault_opened(result, window, cx)).ok();
        })
        .detach();
    }

    fn unlock_failed(&mut self, error: String, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(unlock) = self.unlock_mut() {
            unlock.busy = false;
            unlock.error = Some(error.into());
            let password = unlock.password.clone();
            clear_input(&password, window, cx);
            focus_input(&password, window, cx);
        }
        cx.notify();
    }

    fn vault_created(&mut self, result: Result<MasterKey, String>, window: &mut Window, cx: &mut Context<Self>) {
        let key = match result {
            Ok(key) => key,
            Err(error) => return self.unlock_failed(error, window, cx),
        };
        let vault = Vault::new();
        if let Err(e) = vault::write_file(&self.path, &vault.encrypt(&key)) {
            if let Some(unlock) = self.unlock_mut() {
                unlock.busy = false;
                unlock.error = Some(tr!("error.write", error = e));
            }
            cx.notify();
            return;
        }
        self.open_session(vault, key, window, cx);
        toast(window, cx, Level::Success, tr!("toast.vault_ready"));
    }

    fn vault_opened(
        &mut self,
        result: Result<(Vault, MasterKey), String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match result {
            Ok((vault, key)) => {
                let count = vault.entries.len();
                self.open_session(vault, key, window, cx);
                toast(window, cx, Level::Success, tr!("toast.unlocked", items = i18n::plural("list.items", count)));
            }
            Err(error) => self.unlock_failed(error, window, cx),
        }
    }

    fn open_session(&mut self, vault: Vault, key: MasterKey, window: &mut Window, cx: &mut Context<Self>) {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(tr!("list.search")));
        let subscription = cx.subscribe_in(&search, window, |_, _, event: &InputEvent, _, cx| {
            if let InputEvent::Change = event {
                cx.notify();
            }
        });
        focus_input(&search, window, cx);
        self.screen = Screen::Open(Box::new(Session {
            vault,
            key,
            search,
            filter: Filter::All,
            selected: None,
            editor: None,
            reveal: false,
            modal: None,
            next_modal_id: 0,
            last_activity: Instant::now(),
            _subscriptions: vec![subscription],
        }));
        cx.notify();
    }
}

// --- Session : navigation et entrées -------------------------------------------

/// Enregistre le coffre ; affiche une erreur et renvoie `false` en cas d'échec.
fn save(path: &Path, session: &Session, window: &mut Window, cx: &mut App) -> bool {
    match vault::write_file(path, &session.vault.encrypt(&session.key)) {
        Ok(()) => true,
        Err(e) => {
            toast(window, cx, Level::Error, tr!("error.save", error = e));
            false
        }
    }
}

impl CoffreApp {
    fn set_filter(&mut self, filter: Filter, cx: &mut Context<Self>) {
        if let Some(session) = self.session_mut() {
            session.filter = filter;
            cx.notify();
        }
    }

    fn select(&mut self, id: Uuid, cx: &mut Context<Self>) {
        if let Some(session) = self.session_mut() {
            session.selected = Some(id);
            session.editor = None;
            session.reveal = false;
            cx.notify();
        }
    }

    fn toggle_reveal(&mut self, cx: &mut Context<Self>) {
        if let Some(session) = self.session_mut() {
            session.reveal = !session.reveal;
            cx.notify();
        }
    }

    fn toggle_favorite(&mut self, id: Uuid, window: &mut Window, cx: &mut Context<Self>) {
        let path = self.path.clone();
        let Some(session) = self.session_mut() else {
            return;
        };
        if let Some(entry) = session.vault.entries.iter_mut().find(|e| e.id == id) {
            entry.favorite = !entry.favorite;
        }
        save(&path, session, window, cx);
        cx.notify();
    }

    fn copy(&mut self, message: SharedString, value: String, window: &mut Window, cx: &mut Context<Self>) {
        if value.is_empty() {
            return;
        }
        cx.write_to_clipboard(ClipboardItem::new_string(value.clone()));
        self.clipboard = Some(ClipboardSecret {
            value: Zeroizing::new(value),
            clear_at: Instant::now() + CLIPBOARD_TIMEOUT,
        });
        toast(
            window,
            cx,
            Level::Success,
            tr!("toast.copied", message = message, seconds = CLIPBOARD_TIMEOUT.as_secs()),
        );
    }

    /// Ctrl+C sur du texte sélectionné à la souris : même effacement automatique que les boutons.
    fn copy_selection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = TextSelection::selected_text(window, cx).trim().to_string();
        if text.is_empty() {
            cx.propagate();
        } else {
            self.copy(tr!("toast.selection_copied"), text, window, cx);
        }
    }

    fn open_url(&mut self, url: &str, window: &mut Window, cx: &mut Context<Self>) {
        let url = normalize_url(url);
        if url.starts_with("https://") || url.starts_with("http://") {
            cx.open_url(&url);
        } else {
            toast(window, cx, Level::Error, tr!("error.link"));
        }
    }

    fn focus_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(session) = self.session() {
            let search = session.search.clone();
            focus_input(&search, window, cx);
        }
    }

    fn cancel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(session) = self.session_mut() else {
            return;
        };
        if session.editor.is_some() {
            session.editor = None;
            let search = session.search.clone();
            focus_input(&search, window, cx);
        } else if !session.search.read(cx).value().is_empty() {
            let search = session.search.clone();
            clear_input(&search, window, cx);
        }
        cx.notify();
    }

    fn new_entry(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(session) = self.session() else {
            return;
        };
        if session.modal.is_some() {
            return;
        }
        let category = match session.filter {
            Filter::Category(id) => Some(id),
            _ => None,
        };
        let favorite = session.filter == Filter::Favorites;
        let form = Form::new(None, category, favorite, &session.vault, window, cx);
        if let Some(session) = self.session_mut() {
            session.editor = Some(form);
        }
        cx.notify();
    }

    fn edit_entry(&mut self, id: Uuid, window: &mut Window, cx: &mut Context<Self>) {
        let Some(session) = self.session() else {
            return;
        };
        let Some(entry) = session.vault.get(id) else {
            return;
        };
        let form = Form::new(Some(entry), entry.category, entry.favorite, &session.vault, window, cx);
        if let Some(session) = self.session_mut() {
            session.editor = Some(form);
        }
        cx.notify();
    }

    fn save_entry(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let path = self.path.clone();
        let Some(session) = self.session_mut() else {
            return;
        };
        let Some(form) = &mut session.editor else {
            return;
        };
        if form.title.read(cx).value().trim().is_empty() {
            form.error = Some(tr!("error.title_required"));
            let title = form.title.clone();
            focus_input(&title, window, cx);
            cx.notify();
            return;
        }
        let entry = form.to_entry(form.id.and_then(|id| session.vault.get(id)), cx);
        let id = entry.id;
        let is_new = form.id.is_none();
        session.vault.upsert(entry);
        session.editor = None;
        session.selected = Some(id);
        session.reveal = false;
        if save(&path, session, window, cx) {
            toast(
                window,
                cx,
                Level::Success,
                if is_new { tr!("toast.entry_created") } else { tr!("toast.entry_saved") },
            );
        }
        let search = session.search.clone();
        focus_input(&search, window, cx);
        cx.notify();
    }

    fn cancel_edit(&mut self, cx: &mut Context<Self>) {
        if let Some(session) = self.session_mut() {
            session.editor = None;
            cx.notify();
        }
    }

    fn ask_delete(&mut self, id: Uuid, window: &mut Window, cx: &mut Context<Self>) {
        let Some(entry) = self.session().and_then(|s| s.vault.get(id)) else {
            return;
        };
        let title: SharedString = tr!("entry.delete_title", title = entry.title);
        let this = cx.entity().downgrade();
        window.open_alert_dialog(cx, move |alert, _, _| {
            let this = this.clone();
            alert
                .title(title.clone())
                .description(tr!("entry.delete_warning"))
                .confirm()
                .ok_text(tr!("action.delete"))
                .ok_variant(ButtonVariant::Danger)
                .cancel_text(tr!("action.cancel"))
                .on_ok(move |_, window, cx| {
                    this.update(cx, |app, cx| app.delete_entry(id, window, cx)).ok();
                    true
                })
        });
    }

    fn delete_entry(&mut self, id: Uuid, window: &mut Window, cx: &mut Context<Self>) {
        let path = self.path.clone();
        let Some(session) = self.session_mut() else {
            return;
        };
        session.vault.remove(id);
        if session.selected == Some(id) {
            session.selected = None;
        }
        if save(&path, session, window, cx) {
            toast(window, cx, Level::Info, tr!("toast.entry_deleted"));
        }
        cx.notify();
    }
}

// --- Formulaire d'entrée ---------------------------------------------------------

fn category_choices(vault: &Vault) -> Vec<CategoryChoice> {
    std::iter::once(CategoryChoice {
        id: None,
        name: tr!("category.none"),
    })
    .chain(vault.sorted_categories().into_iter().map(|c| CategoryChoice {
        id: Some(c.id),
        name: c.name.clone().into(),
    }))
    .collect()
}

impl Form {
    /// Met à jour les textes du formulaire ouvert après un changement de langue.
    fn retranslate(&mut self, vault: &Vault, window: &mut Window, cx: &mut Context<CoffreApp>) {
        self.error = None;
        set_placeholder(&self.title, tr!("placeholder.title"), window, cx);
        set_placeholder(&self.username, tr!("placeholder.username"), window, cx);
        set_placeholder(&self.password, tr!("field.password"), window, cx);
        set_placeholder(&self.url, tr!("placeholder.url"), window, cx);
        set_placeholder(&self.tags, tr!("placeholder.tags"), window, cx);
        self.description.update(cx, |state, cx| {
            state.set_placeholder(tr!("placeholder.description"), window, cx)
        });
        let choices = category_choices(vault);
        let selected = self.category;
        self.category_select.update(cx, |state, cx| {
            state.set_items(choices, window, cx);
            state.set_selected_value(&selected, window, cx);
        });
    }

    fn new(
        entry: Option<&Entry>,
        category: Option<Uuid>,
        favorite: bool,
        vault: &Vault,
        window: &mut Window,
        cx: &mut Context<CoffreApp>,
    ) -> Self {
        let text_input = |placeholder: SharedString, value: &str, window: &mut Window, cx: &mut Context<CoffreApp>| {
            let value = value.to_string();
            cx.new(|cx| InputState::new(window, cx).placeholder(placeholder).default_value(value))
        };
        let title = text_input(tr!("placeholder.title"), entry.map_or("", |e| &e.title), window, cx);
        let username = text_input(tr!("placeholder.username"), entry.map_or("", |e| &e.username), window, cx);
        let password = text_input(tr!("field.password"), entry.map_or("", |e| &e.password), window, cx);
        password.update(cx, |state, cx| state.set_masked(true, window, cx));
        let url = text_input(tr!("placeholder.url"), entry.map_or("", |e| &e.url), window, cx);
        let tags = text_input(
            tr!("placeholder.tags"),
            &entry.map(|e| e.tags.join(", ")).unwrap_or_default(),
            window,
            cx,
        );
        let description_text = entry.map(|e| e.description.clone()).unwrap_or_default();
        let description = cx.new(|cx| {
            TextareaState::new(window, cx)
                .rows(5)
                .placeholder(tr!("placeholder.description"))
                .default_value(description_text)
        });

        let choices = category_choices(vault);
        let selected = choices.iter().position(|c| c.id == category).map(IndexPath::new);
        let category_select = cx.new(|cx| SelectState::new(choices, selected, window, cx));

        let options = generator::Options::default();
        let length = cx.new(|_| {
            SliderState::new()
                .min(8.0)
                .max(64.0)
                .step(1.0)
                .default_value(options.length as f32)
        });

        let mut subscriptions: Vec<Subscription> = [&title, &username, &password, &url, &tags]
            .into_iter()
            .map(|input| {
                cx.subscribe_in(input, window, |this, _, event: &InputEvent, window, cx| match event {
                    InputEvent::Change => {
                        if let Some(form) = this.session_mut().and_then(|s| s.editor.as_mut()) {
                            form.error = None;
                        }
                        cx.notify();
                    }
                    InputEvent::PressEnter { .. } => this.save_entry(window, cx),
                    _ => {}
                })
            })
            .collect();
        subscriptions.push(cx.subscribe_in(
            &category_select,
            window,
            |this, _, event: &SelectEvent<Vec<CategoryChoice>>, _, cx| {
                let SelectEvent::Confirm(value) = event;
                if let Some(form) = this.session_mut().and_then(|s| s.editor.as_mut()) {
                    form.category = value.flatten();
                }
                cx.notify();
            },
        ));
        subscriptions.push(cx.subscribe_in(
            &length,
            window,
            |this, _, event: &SliderEvent, window, cx| {
                if let SliderEvent::Change(value) = event
                    && let Some(form) = this.session_mut().and_then(|s| s.editor.as_mut())
                {
                    form.generator.length = value.start().round() as u8;
                    form.regenerate(window, cx);
                    cx.notify();
                }
            },
        ));
        focus_input(&title, window, cx);

        Self {
            id: entry.map(|e| e.id),
            title,
            username,
            password,
            url,
            tags,
            description,
            category,
            category_select,
            favorite,
            generator: options,
            show_generator: false,
            length,
            error: None,
            _subscriptions: subscriptions,
        }
    }

    fn to_entry(&self, previous: Option<&Entry>, cx: &App) -> Entry {
        let now = Utc::now();
        let mut tags: Vec<String> = Vec::new();
        for tag in self.tags.read(cx).value().split(',').map(str::trim).filter(|t| !t.is_empty()) {
            if !tags.iter().any(|t| t.eq_ignore_ascii_case(tag)) {
                tags.push(tag.to_string());
            }
        }
        let password = self.password.read(cx).value().to_string();
        let password_changed = previous.is_none_or(|p| p.password != password);
        let mut description = self.description.read(cx).value().to_string();
        description.truncate(description.trim_end().len());

        Entry {
            id: self.id.unwrap_or_else(Uuid::new_v4),
            title: self.title.read(cx).value().trim().to_string(),
            username: self.username.read(cx).value().trim().to_string(),
            url: self.url.read(cx).value().trim().to_string(),
            description,
            tags,
            category: self.category,
            legacy_category: None,
            favorite: self.favorite,
            created_at: previous.map_or(now, |p| p.created_at),
            updated_at: now,
            password_changed_at: if password_changed && !password.is_empty() {
                Some(now)
            } else {
                previous.and_then(|p| p.password_changed_at)
            },
            password,
        }
    }

    fn set_password(&self, value: String, window: &mut Window, cx: &mut App) {
        self.password.update(cx, |state, cx| {
            state.set_value(value, window, cx);
            state.set_masked(false, window, cx);
        });
    }

    fn generate(&self, window: &mut Window, cx: &mut App) {
        self.set_password(generator::generate(&self.generator), window, cx);
    }

    /// Quand le panneau du générateur est ouvert, chaque réglage produit un nouveau mot de passe.
    fn regenerate(&self, window: &mut Window, cx: &mut App) {
        if self.show_generator {
            self.generate(window, cx);
        }
    }
}

impl CoffreApp {
    fn with_form(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut Form, &mut Context<Self>)) {
        if let Some(form) = self.session_mut().and_then(|s| s.editor.as_mut()) {
            f(form, cx);
            cx.notify();
        }
    }
}

// --- Fenêtres modales ----------------------------------------------------------

impl CoffreApp {
    fn open_modal(&mut self, modal: Modal, window: &mut Window, cx: &mut Context<Self>) {
        let inputs: Vec<Entity<InputState>> = match &modal {
            Modal::Import { password, .. } => vec![password.clone()],
            Modal::ChangeMaster { current, new, confirm, .. } => {
                vec![current.clone(), new.clone(), confirm.clone()]
            }
            Modal::Export { password, confirm, .. } => vec![password.clone(), confirm.clone()],
            Modal::Category { name, .. } => vec![name.clone()],
        };
        let subscriptions = inputs
            .iter()
            .map(|input| {
                cx.subscribe_in(input, window, |this, _, event: &InputEvent, window, cx| match event {
                    InputEvent::Change => {
                        this.touch();
                        if let Some(state) = this.session_mut().and_then(|s| s.modal.as_mut()) {
                            state.modal.set_error(None);
                            if let Modal::Category { confirm_delete, .. } = &mut state.modal {
                                *confirm_delete = false;
                            }
                        }
                        cx.notify();
                    }
                    InputEvent::PressEnter { .. } => this.submit_modal(window, cx),
                    _ => {}
                })
            })
            .collect();

        let Some(session) = self.session_mut() else {
            return;
        };
        let id = session.next_modal_id;
        session.next_modal_id += 1;
        session.modal = Some(ModalState {
            id,
            modal,
            _subscriptions: subscriptions,
        });

        let this = cx.entity();
        window.open_dialog(cx, move |dialog, window, cx| {
            this.update(cx, |app, cx| app.render_modal(id, dialog, window, cx))
        });
        cx.notify();
    }

    /// Ferme la fenêtre modale depuis l'application (après une action réussie).
    fn close_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(session) = self.session_mut()
            && session.modal.take().is_some()
        {
            window.defer(cx, |window, cx| window.close_dialog(cx));
        }
        cx.notify();
    }

    /// La fenêtre a été fermée par l'utilisateur (Échap, clic à côté, Annuler).
    fn modal_dismissed(&mut self, id: u64, cx: &mut Context<Self>) {
        if let Some(session) = self.session_mut()
            && session.modal.as_ref().is_some_and(|m| m.id == id)
        {
            session.modal = None;
            cx.notify();
        }
    }

    fn modal_mut(&mut self) -> Option<&mut Modal> {
        self.session_mut()
            .and_then(|s| s.modal.as_mut())
            .map(|state| &mut state.modal)
    }

    fn set_modal_error(&mut self, error: impl Into<SharedString>, cx: &mut Context<Self>) {
        if let Some(modal) = self.modal_mut() {
            modal.set_error(Some(error.into()));
        }
        cx.notify();
    }

    fn submit_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.modal_mut() {
            Some(Modal::Import { .. }) => self.import_submit(window, cx),
            Some(Modal::ChangeMaster { .. }) => self.change_master_submit(window, cx),
            Some(Modal::Export { .. }) => self.export_submit(window, cx),
            Some(Modal::Category { .. }) => self.save_category(window, cx),
            None => {}
        }
    }

    fn new_input(placeholder: SharedString, masked: bool, window: &mut Window, cx: &mut Context<Self>) -> Entity<InputState> {
        cx.new(|cx| InputState::new(window, cx).placeholder(placeholder).masked(masked))
    }

    // Catégories

    fn open_category(&mut self, id: Option<Uuid>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(session) = self.session() else {
            return;
        };
        let (value, color) = match id.and_then(|id| session.vault.category(id)) {
            Some(category) => (category.name.clone(), category.color),
            None if id.is_some() => return,
            None => (
                String::new(),
                (session.vault.categories.len() % style::CATEGORY_COLORS.len()) as u8,
            ),
        };
        let name = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(tr!("placeholder.category"))
                .default_value(value)
        });
        self.open_modal(
            Modal::Category {
                id,
                name,
                color,
                confirm_delete: false,
                error: None,
            },
            window,
            cx,
        );
    }

    fn set_category_color(&mut self, value: u8, cx: &mut Context<Self>) {
        if let Some(Modal::Category { color, confirm_delete, .. }) = self.modal_mut() {
            *color = value;
            *confirm_delete = false;
        }
        cx.notify();
    }

    fn save_category(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let path = self.path.clone();
        let Some(session) = self.session_mut() else {
            return;
        };
        let Some(ModalState {
            modal: Modal::Category { id, name, color, error, .. },
            ..
        }) = &mut session.modal
        else {
            return;
        };
        let trimmed = name.read(cx).value().trim().to_string();
        if let Err(e) = session.vault.validate_category_name(&trimmed, *id) {
            *error = Some(e.into());
            cx.notify();
            return;
        }
        let is_new = id.is_none();
        let category = Category {
            id: id.unwrap_or_else(Uuid::new_v4),
            name: trimmed,
            color: *color,
        };
        let category_id = category.id;
        session.vault.upsert_category(category);
        if is_new && session.editor.is_none() {
            session.filter = Filter::Category(category_id);
        }
        // La liste déroulante du formulaire suit les catégories ; une nouvelle catégorie
        // créée depuis le formulaire y est choisie directement.
        if let Some(form) = &mut session.editor {
            if is_new {
                form.category = Some(category_id);
            }
            let choices = category_choices(&session.vault);
            let selected = form.category;
            form.category_select.update(cx, |state, cx| {
                state.set_items(choices, window, cx);
                state.set_selected_value(&selected, window, cx);
            });
        }
        let saved = save(&path, session, window, cx);
        self.close_modal(window, cx);
        if saved {
            toast(
                window,
                cx,
                Level::Success,
                if is_new { tr!("toast.category_created") } else { tr!("toast.category_updated") },
            );
        }
    }

    fn delete_category(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let path = self.path.clone();
        let Some(session) = self.session_mut() else {
            return;
        };
        let Some(ModalState {
            modal: Modal::Category { id: Some(id), confirm_delete, .. },
            ..
        }) = &mut session.modal
        else {
            return;
        };
        // Premier clic : demande de confirmation ; second clic : suppression.
        if !*confirm_delete {
            *confirm_delete = true;
            cx.notify();
            return;
        }
        let id = *id;
        session.vault.remove_category(id);
        if session.filter == Filter::Category(id) {
            session.filter = Filter::All;
        }
        if let Some(form) = &mut session.editor {
            if form.category == Some(id) {
                form.category = None;
            }
            let choices = category_choices(&session.vault);
            let selected = form.category;
            form.category_select.update(cx, |state, cx| {
                state.set_items(choices, window, cx);
                state.set_selected_value(&selected, window, cx);
            });
        }
        let saved = save(&path, session, window, cx);
        self.close_modal(window, cx);
        if saved {
            toast(window, cx, Level::Info, tr!("toast.category_deleted"));
        }
    }

    // Export

    fn open_export(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let password = Self::new_input(tr!("field.password"), true, window, cx);
        let confirm = Self::new_input(tr!("password.confirm"), true, window, cx);
        self.open_modal(
            Modal::Export {
                separate: false,
                password,
                confirm,
                busy: false,
                error: None,
            },
            window,
            cx,
        );
    }

    fn export_separate(&mut self, value: bool, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(Modal::Export { separate, error, password, .. }) = self.modal_mut() {
            *separate = value;
            *error = None;
            if value {
                let password = password.clone();
                focus_input(&password, window, cx);
            }
        }
        cx.notify();
    }

    fn export_submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Modal::Export {
            separate,
            password,
            confirm,
            busy: busy @ false,
            error,
        }) = self.modal_mut()
        else {
            return;
        };
        let separate = *separate;
        if separate {
            let value = input_value(password, cx);
            if value.chars().count() < MIN_MASTER_LENGTH {
                *error = Some(tr!("error.password_length", min = MIN_MASTER_LENGTH));
                cx.notify();
                return;
            }
            if *value != *input_value(confirm, cx) {
                *error = Some(tr!("error.mismatch"));
                cx.notify();
                return;
            }
        }
        *busy = true;
        let password = separate.then(|| input_value(password, cx));
        cx.notify();

        let file_name = format!("coffre-{}.coffre", Local::now().format("%Y-%m-%d"));
        cx.spawn_in(window, async move |this, cx| {
            let target = cx
                .background_executor()
                .spawn(async move {
                    rfd::AsyncFileDialog::new()
                        .set_title(tr!("export.title"))
                        .set_file_name(file_name)
                        .add_filter(tr!("file.filter"), &["coffre"])
                        .save_file()
                        .await
                        .map(|handle| handle.path().to_path_buf())
                })
                .await;
            let Some(target) = target else {
                this.update(cx, |this, cx| {
                    if let Some(Modal::Export { busy, .. }) = this.modal_mut() {
                        *busy = false;
                    }
                    cx.notify();
                })
                .ok();
                return;
            };
            // Clé distincte : nouveau sel, dérivation Argon2 hors du fil de l'interface.
            let key = match password {
                Some(password) => Some(
                    cx.background_executor()
                        .spawn(async move { MasterKey::create(&password).map_err(|e| e.to_string()) })
                        .await,
                ),
                None => None,
            };
            this.update_in(cx, |this, window, cx| this.export_to(&target, key, window, cx)).ok();
        })
        .detach();
    }

    fn export_to(
        &mut self,
        target: &Path,
        key: Option<Result<MasterKey, String>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(session) = self.session_mut() else {
            return;
        };
        let data = match &key {
            None => session.vault.encrypt(&session.key),
            Some(Ok(key)) => session.vault.encrypt(key),
            Some(Err(e)) => {
                let e = e.clone();
                if let Some(Modal::Export { busy, .. }) = self.modal_mut() {
                    *busy = false;
                }
                return self.set_modal_error(e, cx);
            }
        };
        match vault::write_file(target, &data) {
            Ok(()) => {
                self.close_modal(window, cx);
                toast(
                    window,
                    cx,
                    Level::Success,
                    tr!("toast.exported", file = target.file_name().unwrap_or_default().to_string_lossy()),
                );
            }
            Err(e) => {
                if let Some(Modal::Export { busy, .. }) = self.modal_mut() {
                    *busy = false;
                }
                self.set_modal_error(tr!("error.export", error = e), cx);
            }
        }
    }

    // Import

    fn import(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |this, cx| {
            let picked = cx
                .background_executor()
                .spawn(async {
                    let handle = rfd::AsyncFileDialog::new()
                        .set_title(tr!("import.title"))
                        .add_filter(tr!("file.filter"), &["coffre"])
                        .pick_file()
                        .await?;
                    Some((handle.file_name(), handle.read().await))
                })
                .await;
            if let Some((file_name, data)) = picked {
                this.update_in(cx, |this, window, cx| this.import_picked(file_name, data, window, cx))
                    .ok();
            }
        })
        .detach();
    }

    fn import_picked(&mut self, file_name: String, data: Vec<u8>, window: &mut Window, cx: &mut Context<Self>) {
        if self.session().is_none() {
            return;
        }
        if !crypto::looks_like_vault(&data) {
            toast(window, cx, Level::Error, tr!("error.invalid_file"));
            return;
        }
        let password = Self::new_input(tr!("field.password"), true, window, cx);
        self.open_modal(
            Modal::Import {
                file_name,
                data,
                password,
                busy: false,
                error: None,
            },
            window,
            cx,
        );
    }

    fn import_submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Modal::Import {
            data,
            password,
            busy: busy @ false,
            ..
        }) = self.modal_mut()
        else {
            return;
        };
        let password = input_value(password, cx);
        if password.is_empty() {
            return;
        }
        *busy = true;
        let data = data.clone();
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    Vault::decrypt(&password, &data)
                        .map(|(vault, _)| vault)
                        .map_err(|e| e.to_string())
                })
                .await;
            this.update_in(cx, |this, window, cx| this.imported(result, window, cx)).ok();
        })
        .detach();
    }

    fn imported(&mut self, result: Result<Vault, String>, window: &mut Window, cx: &mut Context<Self>) {
        let path = self.path.clone();
        let Some(session) = self.session_mut() else {
            return;
        };
        match result {
            Ok(imported) => {
                let (added, updated) = session.vault.merge(imported);
                let saved = save(&path, session, window, cx);
                self.close_modal(window, cx);
                if saved {
                    toast(
                        window,
                        cx,
                        Level::Success,
                        tr!(
                            "toast.imported",
                            added = i18n::plural("import.added", added),
                            updated = i18n::plural("import.updated", updated)
                        ),
                    );
                }
            }
            Err(e) => {
                if let Some(Modal::Import { busy, error, password, .. }) = self.modal_mut() {
                    *busy = false;
                    *error = Some(e.into());
                    let password = password.clone();
                    clear_input(&password, window, cx);
                    focus_input(&password, window, cx);
                }
                cx.notify();
            }
        }
    }

    // Mot de passe maître

    fn open_change_master(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let current = Self::new_input(tr!("master.current"), true, window, cx);
        let new = Self::new_input(tr!("master.new"), true, window, cx);
        let confirm = Self::new_input(tr!("master.confirm_new"), true, window, cx);
        self.open_modal(
            Modal::ChangeMaster {
                current,
                new,
                confirm,
                busy: false,
                error: None,
            },
            window,
            cx,
        );
    }

    fn change_master_submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let path = self.path.clone();
        let Some(Modal::ChangeMaster {
            current,
            new,
            confirm,
            busy: busy @ false,
            error,
        }) = self.modal_mut()
        else {
            return;
        };
        let new_value = input_value(new, cx);
        if new_value.chars().count() < MIN_MASTER_LENGTH {
            *error = Some(
                tr!("error.new_password_length", min = MIN_MASTER_LENGTH),
            );
            cx.notify();
            return;
        }
        if *new_value != *input_value(confirm, cx) {
            *error = Some(tr!("error.mismatch"));
            cx.notify();
            return;
        }
        let data = match std::fs::read(&path) {
            Ok(data) => data,
            Err(e) => {
                *error = Some(tr!("error.read", error = e));
                cx.notify();
                return;
            }
        };
        *busy = true;
        let current = input_value(current, cx);
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    crypto::open(&current, &data).map_err(|_| tr!("error.current_password").to_string())?;
                    MasterKey::create(&new_value).map_err(|e| e.to_string())
                })
                .await;
            this.update_in(cx, |this, window, cx| this.master_changed(result, window, cx)).ok();
        })
        .detach();
    }

    fn master_changed(&mut self, result: Result<MasterKey, String>, window: &mut Window, cx: &mut Context<Self>) {
        let path = self.path.clone();
        match result {
            Ok(key) => {
                let Some(session) = self.session_mut() else {
                    return;
                };
                session.key = key;
                let saved = save(&path, session, window, cx);
                self.close_modal(window, cx);
                if saved {
                    toast(window, cx, Level::Success, tr!("toast.master_changed"));
                }
            }
            Err(e) => {
                if let Some(Modal::ChangeMaster { busy, .. }) = self.modal_mut() {
                    *busy = false;
                }
                self.set_modal_error(e, cx);
            }
        }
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
    fn visible(&self, query: &str) -> Vec<&Entry> {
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
            .filter(|e| e.matches(query.trim()))
            .collect();
        entries.sort_by_key(|e| (!e.favorite, e.title.to_lowercase()));
        entries
    }
}

// --- Vues ------------------------------------------------------------------------

impl Render for CoffreApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let title: SharedString = match self.session() {
            Some(session) => {
                let items = i18n::plural("list.items", session.vault.entries.len());
                format!("Coffre — {items} — {}", self.display_path()).into()
            }
            None => format!("Coffre — {}", self.display_path()).into(),
        };
        if title != self.title {
            window.set_window_title(&title);
            self.title = title;
        }

        // Sans élément actif, la fenêtre reprend le focus pour que les raccourcis restent actifs.
        if window.focused(cx).is_none() {
            self.focus.focus(window, cx);
        }

        let content = match &self.screen {
            Screen::Setup(unlock) => self.view_unlock(unlock, true, cx).into_any_element(),
            Screen::Locked(unlock) => self.view_unlock(unlock, false, cx).into_any_element(),
            Screen::Open(session) => self.view_session(session, cx).into_any_element(),
        };

        let theme = cx.theme();
        div()
            .id("coffre")
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus)
            .size_full()
            .bg(theme.background)
            .text_color(theme.foreground)
            .on_action(cx.listener(|this, _: &NewEntry, window, cx| this.new_entry(window, cx)))
            .on_action(cx.listener(|this, _: &FocusSearch, window, cx| this.focus_search(window, cx)))
            .on_action(cx.listener(|this, _: &LockVault, window, cx| this.lock(window, cx)))
            .on_action(cx.listener(|this, _: &SaveEntry, window, cx| this.save_entry(window, cx)))
            .on_action(cx.listener(|this, _: &Cancel, window, cx| this.cancel(window, cx)))
            .on_action(cx.listener(|this, _: &input::Copy, window, cx| this.copy_selection(window, cx)))
            .capture_any_mouse_down(cx.listener(|this, _: &MouseDownEvent, _, _| this.touch()))
            .capture_key_down(cx.listener(|this, _: &KeyDownEvent, _, _| this.touch()))
            .on_scroll(cx.listener(|this, _: &ScrollEvent, _, _| this.touch()))
            .flex()
            .flex_col()
            .child(
                TitleBar::new().child(
                    h_flex()
                        .gap_2()
                        .text_sm()
                        .child(sized_icon(Icon::Shield, 14.).text_color(theme.primary))
                        .child(self.title.clone()),
                ),
            )
            .child(div().flex_1().min_h_0().child(content))
    }
}

impl CoffreApp {
    fn view_unlock(&self, unlock: &Unlock, creating: bool, cx: &Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let logo = div()
            .size(px(70.))
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(theme.primary)
            .child(sized_icon(if creating { Icon::Shield } else { Icon::Lock }, 34.).text_color(hex(0xffffff)));

        let mut form = v_flex()
            .w_full()
            .gap_3()
            .child(Input::new(&unlock.password).large().mask_toggle());
        if creating {
            let password = unlock.password.read(cx).value();
            form = form
                .child(Input::new(&unlock.confirm).large().mask_toggle())
                .child(strength_meter("unlock-strength", &password, &[], cx))
                .child(Alert::warning(
                    "unlock-warning",
                    tr!("unlock.warning"),
                ));
        }
        if let Some(error) = &unlock.error {
            form = form.child(Alert::error("unlock-error", error.clone()));
        }
        let label = match (creating, unlock.busy) {
            (true, false) => tr!("unlock.create"),
            (true, true) => tr!("unlock.creating"),
            (false, false) => tr!("unlock.unlock"),
            (false, true) => tr!("unlock.unlocking"),
        };
        form = form.child(
            Button::new("unlock-submit")
                .primary()
                .large()
                .w_full()
                .label(label)
                .loading(unlock.busy)
                .disabled(unlock.busy)
                .on_click(cx.listener(|this, _, window, cx| this.submit_unlock(window, cx))),
        );
        form = form.child(
            h_flex()
                .justify_center()
                .gap_2()
                .child(
                    Button::new("open-file")
                        .ghost()
                        .small()
                        .icon(UiIcon::new(Icon::Folder))
                        .label(tr!("nav.open"))
                        .disabled(unlock.busy)
                        .on_click(cx.listener(|this, _, window, cx| this.open_file(window, cx))),
                )
                .child(
                    Button::new("new-file")
                        .ghost()
                        .small()
                        .icon(UiIcon::new(Icon::FilePlus))
                        .label(tr!("nav.new"))
                        .disabled(unlock.busy)
                        .on_click(cx.listener(|this, _, window, cx| this.new_file(window, cx))),
                ),
        );

        let card = v_flex()
            .w(px(440.))
            .p(px(36.))
            .gap_4()
            .items_center()
            .bg(theme.colors.list)
            .border_1()
            .border_color(theme.border)
            .rounded(px(16.))
            .shadow_lg()
            .child(logo)
            .child(
                div()
                    .text_size(px(26.))
                    .font_weight(FontWeight::BOLD)
                    .child(if creating { tr!("unlock.welcome") } else { tr!("unlock.locked") }),
            )
            .child(
                div()
                    .text_sm()
                    .text_center()
                    .text_color(theme.muted_foreground)
                    .child(if creating {
                        tr!("unlock.create_hint")
                    } else {
                        tr!("unlock.hint")
                    }),
            )
            .child(
                h_flex()
                    .gap_2()
                    .px_3()
                    .py_1()
                    .rounded_full()
                    .bg(theme.primary.opacity(0.16))
                    .text_color(theme.primary)
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(sized_icon(Icon::Key, 14.).text_color(theme.primary))
                    .child(self.file_name()),
            )
            .child(form)
            .child(
                h_flex()
                    .gap_1()
                    .text_color(theme.muted_foreground)
                    .child(sized_icon(Icon::Globe, 14.))
                    .child(self.language_button(cx)),
            );

        div().size_full().flex().items_center().justify_center().child(card)
    }

    fn view_session(&self, session: &Session, cx: &Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        h_flex()
            .size_full()
            .items_start()
            .child(self.view_nav(session, cx))
            .child(div().w_px().h_full().bg(theme.border))
            .child(self.view_list(session, cx))
            .child(div().w_px().h_full().bg(theme.border))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .child(self.view_detail(session, cx)),
            )
    }

    fn view_nav(&self, session: &Session, cx: &Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let entries = &session.vault.entries;
        let dark = self.settings.dark;

        let nav_item = |id: SharedString, icon: AnyElement, label: SharedString, count: usize, filter: Filter| {
            let selected = session.filter == filter;
            h_flex()
                .id(id)
                .w_full()
                .gap_2p5()
                .px_2p5()
                .py_2()
                .rounded(px(10.))
                .cursor_pointer()
                .when(selected, |item| item.bg(theme.primary.opacity(0.18)))
                .when(!selected, |item| item.hover(|style| style.bg(theme.accent)))
                .on_click(cx.listener(move |this, _, _, cx| this.set_filter(filter, cx)))
                .child(icon)
                .child(div().flex_1().min_w_0().truncate().text_sm().child(label))
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child(count.to_string()),
                )
        };

        let mut categories = v_flex().gap_0p5();
        for category in session.vault.sorted_categories() {
            let count = entries.iter().filter(|e| e.category == Some(category.id)).count();
            let group: SharedString = format!("category-{}", category.id).into();
            let id = category.id;
            // Le bouton de modification apparaît au survol, par-dessus le compteur.
            categories = categories.child(
                div()
                    .relative()
                    .group(group.clone())
                    .child(nav_item(
                        format!("nav-{}", category.id).into(),
                        dot(style::category_color(category.color)).into_any_element(),
                        category.name.clone().into(),
                        count,
                        Filter::Category(category.id),
                    ))
                    .child(
                        div()
                            .absolute()
                            .top_0()
                            .bottom_0()
                            .right_1()
                            .flex()
                            .items_center()
                            .invisible()
                            .group_hover(group, |style| style.visible())
                            .child(
                                Button::new(SharedString::from(format!("edit-{}", category.id)))
                                    .secondary()
                                    .xsmall()
                                    .icon(UiIcon::new(Icon::Edit))
                                    .tooltip(tr!("category.edit"))
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.open_category(Some(id), window, cx)
                                    })),
                            ),
                    ),
            );
        }
        let uncategorized = entries.iter().filter(|e| e.category.is_none()).count();
        if uncategorized > 0 {
            categories = categories.child(nav_item(
                "nav-uncategorized".into(),
                dot(theme.muted_foreground).into_any_element(),
                tr!("nav.uncategorized"),
                uncategorized,
                Filter::Uncategorized,
            ));
        }

        let action = |id: &'static str, icon: Icon, label: SharedString| {
            h_flex()
                .id(id)
                .w_full()
                .gap_2p5()
                .px_2p5()
                .py_2()
                .rounded(px(8.))
                .cursor_pointer()
                .text_sm()
                .hover(|style| style.bg(theme.accent))
                .child(sized_icon(icon, 16.))
                .child(label)
        };

        v_flex()
            .w(px(230.))
            .flex_none()
            .h_full()
            .p_4()
            .gap_1()
            .bg(theme.sidebar)
            .child(
                h_flex()
                    .gap_2p5()
                    .pb_5()
                    .child(sized_icon(Icon::Shield, 26.).text_color(theme.primary))
                    .child(div().text_size(px(22.)).font_weight(FontWeight::BOLD).child("Coffre")),
            )
            .child(section_label("Coffre", cx))
            .child(nav_item(
                "nav-all".into(),
                sized_icon(Icon::Grid, 16.).into_any_element(),
                tr!("nav.all"),
                entries.len(),
                Filter::All,
            ))
            .child(nav_item(
                "nav-favorites".into(),
                sized_icon(Icon::Star, 16.).into_any_element(),
                tr!("nav.favorites"),
                entries.iter().filter(|e| e.favorite).count(),
                Filter::Favorites,
            ))
            .child(
                h_flex()
                    .pt_3()
                    .pr_1()
                    .justify_between()
                    .child(section_label(&tr!("nav.categories"), cx))
                    .child(
                        Button::new("new-category")
                            .ghost()
                            .xsmall()
                            .icon(UiIcon::new(Icon::Plus))
                            .tooltip(tr!("category.new"))
                            .on_click(cx.listener(|this, _, window, cx| this.open_category(None, window, cx))),
                    ),
            )
            .child(
                div()
                    .id("categories")
                    .flex_1()
                    .min_h_0()
                    .child(categories)
                    .overflow_y_scrollbar(),
            )
            .child(
                action("open-file", Icon::Folder, tr!("nav.open"))
                    .on_click(cx.listener(|this, _, window, cx| this.open_file(window, cx))),
            )
            .child(
                action("new-file", Icon::FilePlus, tr!("nav.new"))
                    .on_click(cx.listener(|this, _, window, cx| this.new_file(window, cx))),
            )
            .child(
                action("import", Icon::Download, tr!("nav.import"))
                    .on_click(cx.listener(|this, _, window, cx| this.import(window, cx))),
            )
            .child(
                action("export", Icon::Upload, tr!("nav.export"))
                    .on_click(cx.listener(|this, _, window, cx| this.open_export(window, cx))),
            )
            .child(
                action("master", Icon::Key, tr!("master.password"))
                    .on_click(cx.listener(|this, _, window, cx| this.open_change_master(window, cx))),
            )
            .child(
                action(
                    "theme",
                    if dark { Icon::Sun } else { Icon::Moon },
                    if dark { tr!("nav.light") } else { tr!("nav.dark") },
                )
                .on_click(cx.listener(|this, _, _, cx| this.toggle_theme(cx))),
            )
            .child(
                h_flex()
                    .w_full()
                    .gap_2p5()
                    .px_2p5()
                    .py_1()
                    .text_sm()
                    .child(sized_icon(Icon::Globe, 16.))
                    .child(div().flex_1().child(tr!("language.label")))
                    .child(self.language_button(cx)),
            )
            .child(
                action("lock", Icon::Lock, tr!("nav.lock"))
                    .on_click(cx.listener(|this, _, window, cx| this.lock(window, cx))),
            )
    }

    fn view_list(&self, session: &Session, cx: &Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let title: SharedString = match session.filter {
            Filter::All => tr!("nav.all"),
            Filter::Favorites => tr!("nav.favorites"),
            Filter::Uncategorized => tr!("nav.uncategorized"),
            Filter::Category(id) => session
                .vault
                .category(id)
                .map(|c| c.name.clone())
                .unwrap_or_default()
                .into(),
        };

        let header = h_flex()
            .gap_1()
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_lg()
                    .font_weight(FontWeight::BOLD)
                    .child(title),
            )
            .when_some(
                match session.filter {
                    Filter::Category(id) => Some(id),
                    _ => None,
                },
                |header, id| {
                    header.child(
                        Button::new("edit-current-category")
                            .ghost()
                            .small()
                            .icon(UiIcon::new(Icon::Edit))
                            .tooltip(tr!("category.edit"))
                            .on_click(cx.listener(move |this, _, window, cx| this.open_category(Some(id), window, cx))),
                    )
                },
            )
            .child(div().flex_1())
            .child(
                Button::new("new-entry")
                    .primary()
                    .icon(UiIcon::new(Icon::Plus))
                    .label(tr!("list.new"))
                    .tooltip(tr!("list.new_tooltip"))
                    .on_click(cx.listener(|this, _, window, cx| this.new_entry(window, cx))),
            );

        let query = session.search.read(cx).value();
        let entries = session.visible(&query);
        let count = entries.len();
        let list = if entries.is_empty() {
            let (message, hint) = if session.vault.entries.is_empty() {
                (tr!("list.vault_empty"), tr!("list.vault_empty_hint"))
            } else if query.trim().is_empty() && matches!(session.filter, Filter::Category(_)) {
                (tr!("list.category_empty"), tr!("list.category_empty_hint"))
            } else {
                (tr!("list.no_result"), tr!("list.no_result_hint"))
            };
            v_flex()
                .flex_1()
                .items_center()
                .justify_center()
                .gap_2()
                .child(sized_icon(Icon::Search, 28.).text_color(theme.muted_foreground))
                .child(div().font_weight(FontWeight::SEMIBOLD).child(message))
                .child(
                    div()
                        .text_xs()
                        .text_center()
                        .text_color(theme.muted_foreground)
                        .child(hint),
                )
                .into_any_element()
        } else {
            div()
                .id("entries")
                .flex_1()
                .min_h_0()
                .child(
                    v_flex()
                        .gap_1()
                        .pr_3()
                        .children(entries.into_iter().map(|entry| self.view_list_item(session, entry, cx))),
                )
                .overflow_y_scrollbar()
                .into_any_element()
        };

        v_flex()
            .w(px(330.))
            .flex_none()
            .h_full()
            .p_4()
            .gap_3()
            .bg(theme.colors.list)
            .child(header)
            .child(
                Input::new(&session.search)
                    .cleanable(true)
                    .prefix(sized_icon(Icon::Search, 16.).text_color(theme.muted_foreground)),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(i18n::plural("list.items", count)),
            )
            .child(list)
    }

    fn view_list_item(&self, session: &Session, entry: &Entry, cx: &Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let subtitle = if !entry.username.is_empty() {
            entry.username.clone()
        } else {
            url_host(&entry.url).to_string()
        };
        let selected = session.selected == Some(entry.id);
        let id = entry.id;

        h_flex()
            .id(SharedString::from(format!("entry-{}", entry.id)))
            .w_full()
            .p_2p5()
            .gap_3()
            .rounded(px(10.))
            .border_1()
            .cursor_pointer()
            .when(selected, |item| {
                item.bg(theme.primary.opacity(0.18))
                    .border_color(theme.primary.opacity(0.5))
            })
            .when(!selected, |item| {
                item.border_color(transparent_black())
                    .hover(|style| style.bg(theme.accent))
            })
            .on_click(cx.listener(move |this, _, _, cx| this.select(id, cx)))
            .child(avatar(entry, 38.))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_0p5()
                    .child(
                        div()
                            .truncate()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(entry.title.clone()),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child(subtitle),
                    ),
            )
            .when(entry.favorite, |item| {
                item.child(sized_icon(Icon::StarFilled, 14.).text_color(hex(style::FAVORITE)))
            })
    }

    fn view_detail(&self, session: &Session, cx: &Context<Self>) -> AnyElement {
        if let Some(form) = &session.editor {
            return self.view_form(form, cx).into_any_element();
        }
        match session.selected.and_then(|id| session.vault.get(id)) {
            Some(entry) => self.view_entry(session, entry, cx).into_any_element(),
            None => {
                let theme = cx.theme();
                v_flex()
                    .size_full()
                    .items_center()
                    .justify_center()
                    .gap_3p5()
                    .child(
                        div()
                            .p_6()
                            .rounded_full()
                            .bg(theme.primary.opacity(0.12))
                            .child(sized_icon(Icon::Shield, 48.).text_color(theme.primary)),
                    )
                    .child(
                        div()
                            .text_size(px(22.))
                            .font_weight(FontWeight::BOLD)
                            .child(tr!("detail.safe")),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(theme.muted_foreground)
                            .child(tr!("detail.select_hint")),
                    )
                    .child(
                        Button::new("empty-new")
                            .primary()
                            .label(tr!("detail.create"))
                            .on_click(cx.listener(|this, _, window, cx| this.new_entry(window, cx))),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child(tr!("detail.shortcuts")),
                    )
                    .into_any_element()
            }
        }
    }

    fn view_entry(&self, session: &Session, entry: &Entry, cx: &Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let id = entry.id;

        let meta = h_flex()
            .gap_2p5()
            .when_some(entry.category.and_then(|id| session.vault.category(id)), |meta, category| {
                meta.child(chip(category.name.clone(), style::category_color(category.color)))
            })
            .when(!entry.url.is_empty(), |meta| {
                meta.child(
                    div()
                        .text_sm()
                        .text_color(theme.muted_foreground)
                        .child(url_host(&entry.url).to_string()),
                )
            });

        let header = h_flex()
            .gap_3()
            .child(avatar(entry, 64.))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_1p5()
                    .child(
                        div()
                            .text_size(px(26.))
                            .font_weight(FontWeight::BOLD)
                            .child(entry.title.clone()),
                    )
                    .child(meta),
            )
            .child(
                Button::new("favorite")
                    .ghost()
                    .icon(if entry.favorite {
                        UiIcon::new(Icon::StarFilled).text_color(hex(style::FAVORITE))
                    } else {
                        UiIcon::new(Icon::Star)
                    })
                    .tooltip(if entry.favorite { tr!("detail.unfavorite") } else { tr!("detail.favorite") })
                    .on_click(cx.listener(move |this, _, window, cx| this.toggle_favorite(id, window, cx))),
            )
            .child(
                Button::new("edit")
                    .secondary()
                    .icon(UiIcon::new(Icon::Edit))
                    .label(tr!("action.edit"))
                    .on_click(cx.listener(move |this, _, window, cx| this.edit_entry(id, window, cx))),
            )
            // Séparateur : éloigne l'action destructive de « Modifier ».
            .child(div().mx_1p5().w_px().h_6().bg(theme.border))
            .child(
                Button::new("delete")
                    .danger()
                    .outline()
                    .icon(UiIcon::new(Icon::Trash))
                    .label(tr!("action.delete"))
                    .on_click(cx.listener(move |this, _, window, cx| this.ask_delete(id, window, cx))),
            );

        let mut fields: Vec<AnyElement> = Vec::new();
        if !entry.username.is_empty() {
            let username = entry.username.clone();
            fields.push(
                field(
                    tr!("field.username"),
                    div().child(entry.username.clone()),
                    vec![
                        copy_button("copy-username", tr!("copy.username"))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.copy(tr!("toast.username_copied"), username.clone(), window, cx)
                            }))
                            .into_any_element(),
                    ],
                    cx,
                )
                .into_any_element(),
            );
        }
        if !entry.password.is_empty() {
            let shown = if session.reveal {
                entry.password.clone()
            } else {
                "•".repeat(entry.password.chars().count().clamp(8, 16))
            };
            let password = entry.password.clone();
            fields.push(
                field(
                    tr!("field.password"),
                    v_flex()
                        .gap_2()
                        .child(div().font_family(theme.mono_font_family.clone()).child(shown))
                        .child(strength_meter(
                            "entry-strength",
                            &entry.password,
                            &[&entry.title, &entry.username],
                            cx,
                        )),
                    vec![
                        Button::new("reveal")
                            .ghost()
                            .small()
                            .icon(UiIcon::new(if session.reveal { Icon::EyeOff } else { Icon::Eye }))
                            .tooltip(if session.reveal { tr!("detail.hide") } else { tr!("detail.show") })
                            .on_click(cx.listener(|this, _, _, cx| this.toggle_reveal(cx)))
                            .into_any_element(),
                        copy_button("copy-password", tr!("copy.password"))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.copy(tr!("toast.password_copied"), password.clone(), window, cx)
                            }))
                            .into_any_element(),
                    ],
                    cx,
                )
                .into_any_element(),
            );
        }
        if !entry.url.is_empty() {
            let open = entry.url.clone();
            let copy = entry.url.clone();
            fields.push(
                field(
                    tr!("field.url"),
                    div().text_color(theme.link).child(entry.url.clone()),
                    vec![
                        Button::new("open-url")
                            .ghost()
                            .small()
                            .icon(UiIcon::new(Icon::External))
                            .tooltip(tr!("detail.open_url"))
                            .on_click(cx.listener(move |this, _, window, cx| this.open_url(&open, window, cx)))
                            .into_any_element(),
                        copy_button("copy-url", tr!("copy.url"))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.copy(tr!("toast.url_copied"), copy.clone(), window, cx)
                            }))
                            .into_any_element(),
                    ],
                    cx,
                )
                .into_any_element(),
            );
        }

        let mut body = v_flex().gap_5().child(header);
        if !fields.is_empty() {
            let mut card = card(cx);
            for (i, field) in fields.into_iter().enumerate() {
                card = card.child(
                    div()
                        .when(i > 0, |row| row.border_t_1().border_color(theme.border))
                        .child(field),
                );
            }
            body = body.child(card);
        }

        if !entry.description.trim().is_empty() {
            let description = entry.description.clone();
            body = body.child(
                card(cx)
                    .px(px(18.))
                    .py_4()
                    .gap_2()
                    .child(
                        h_flex()
                            .justify_between()
                            .child(section_label(&tr!("field.description"), cx))
                            .child(copy_button("copy-description", tr!("copy.description")).on_click(cx.listener(
                                move |this, _, window, cx| {
                                    this.copy(tr!("toast.description_copied"), description.clone(), window, cx)
                                },
                            ))),
                    )
                    // Sélectionnable à la souris, pour n'en copier qu'une partie (Ctrl+C).
                    .child(
                        Label::new(entry.description.clone())
                            .id(SharedString::from(format!("description-{id}")))
                            .selectable(true)
                            .text_sm()
                            .line_height(relative(1.6)),
                    ),
            );
        }

        if !entry.tags.is_empty() {
            body = body.child(
                h_flex()
                    .flex_wrap()
                    .gap_2()
                    .children(entry.tags.iter().map(|tag| chip(format!("#{tag}"), theme.primary))),
            );
        }

        let date_format = tr!("detail.date_format");
        let date = |at: chrono::DateTime<Utc>| at.with_timezone(&Local).format(&date_format).to_string();
        let mut dates = tr!(
            "detail.dates",
            created = date(entry.created_at),
            updated = date(entry.updated_at)
        )
        .to_string();
        if let Some(changed) = entry.password_changed_at {
            let days = (Utc::now() - changed).num_days();
            let changed = match days {
                0 => tr!("detail.password_today"),
                1 => tr!("detail.password_yesterday"),
                _ => tr!("detail.password_days", days = days),
            };
            dates.push_str(&format!(" · {changed}"));
        }
        body = body.child(div().text_xs().text_color(theme.muted_foreground).child(dates));

        div()
            .id("entry-detail")
            .size_full()
            .child(div().w_full().max_w(px(820.)).mx_auto().p_8().child(body))
            .overflow_y_scrollbar()
    }

    fn view_form(&self, form: &Form, cx: &Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let password = form.password.read(cx).value();
        let title = form.title.read(cx).value();
        let username = form.username.read(cx).value();
        let url = form.url.read(cx).value();

        let mut password_block = v_flex()
            .gap_2()
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        div().flex_1().child(
                            Input::new(&form.password)
                                .mask_toggle()
                                .font_family(theme.mono_font_family.clone()),
                        ),
                    )
                    .child(
                        Button::new("generate")
                            .primary()
                            .icon(UiIcon::new(Icon::Zap))
                            .label(tr!("generator.generate"))
                            .tooltip(tr!("generator.tooltip"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.with_form(cx, |form, cx| form.generate(window, cx))
                            })),
                    ),
            )
            .child(
                h_flex()
                    .gap_2p5()
                    .items_start()
                    .child(div().flex_1().child(strength_meter(
                        "form-strength",
                        &password,
                        &[&title, &username, &url],
                        cx,
                    )))
                    .child(
                        Button::new("toggle-generator")
                            .ghost()
                            .xsmall()
                            .label(if form.show_generator {
                                tr!("generator.hide")
                            } else {
                                tr!("generator.show")
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.with_form(cx, |form, _| form.show_generator = !form.show_generator)
                            })),
                    ),
            );

        if form.show_generator {
            let options = &form.generator;
            let option = |id: &'static str, label: SharedString, value: bool, set: fn(&mut generator::Options, bool)| {
                Switch::new(id)
                    .label(label)
                    .checked(value)
                    .on_change(cx.listener(move |this, value: &bool, window, cx| {
                        let value = *value;
                        this.with_form(cx, |form, cx| {
                            set(&mut form.generator, value);
                            form.regenerate(window, cx);
                        })
                    }))
            };
            password_block = password_block.child(
                v_flex()
                    .gap_3()
                    .p_3p5()
                    .rounded(px(10.))
                    .bg(theme.colors.list)
                    .border_1()
                    .border_color(theme.border)
                    .child(
                        h_flex()
                            .gap_3()
                            .child(div().w(px(80.)).text_sm().child(tr!("generator.length")))
                            .child(div().flex_1().child(Slider::new(&form.length)))
                            .child(
                                div()
                                    .w(px(28.))
                                    .text_sm()
                                    .font_family(theme.mono_font_family.clone())
                                    .child(options.length.to_string()),
                            ),
                    )
                    .child(
                        h_flex()
                            .gap_5()
                            .child(option("gen-upper", tr!("generator.uppercase"), options.uppercase, |o, v| o.uppercase = v))
                            .child(option("gen-digits", tr!("generator.digits"), options.digits, |o, v| o.digits = v))
                            .child(option("gen-symbols", tr!("generator.symbols"), options.symbols, |o, v| o.symbols = v)),
                    )
                    .child(option(
                        "gen-ambiguous",
                        tr!("generator.ambiguous"),
                        options.avoid_ambiguous,
                        |o, v| o.avoid_ambiguous = v,
                    )),
            );
        }

        let card = card(cx)
            .p(px(22.))
            .gap_4()
            .child(labeled(tr!("form.title"), Input::new(&form.title), cx))
            .child(
                h_flex()
                    .gap_4()
                    .items_end()
                    .child(
                        div().flex_1().child(labeled(
                            tr!("form.category"),
                            h_flex()
                                .gap_1p5()
                                .child(div().flex_1().child(Select::new(&form.category_select)))
                                .child(
                                    Button::new("form-new-category")
                                        .ghost()
                                        .icon(UiIcon::new(Icon::Plus))
                                        .tooltip(tr!("category.new"))
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.open_category(None, window, cx)
                                        })),
                                ),
                            cx,
                        )),
                    )
                    .child(
                        div().w(px(120.)).pb_2().child(
                            Checkbox::new("form-favorite")
                                .label(tr!("form.favorite"))
                                .checked(form.favorite)
                                .on_change(cx.listener(|this, value: &bool, _, cx| {
                                    let value = *value;
                                    this.with_form(cx, |form, _| form.favorite = value)
                                })),
                        ),
                    ),
            )
            .child(labeled(tr!("form.username"), Input::new(&form.username), cx))
            .child(labeled(tr!("field.password"), password_block, cx))
            .child(labeled(tr!("field.url"), Input::new(&form.url), cx))
            .child(labeled(tr!("form.tags"), Input::new(&form.tags), cx))
            .child(labeled(tr!("field.description"), Textarea::new(&form.description), cx));

        let body = v_flex()
            .gap(px(18.))
            .child(
                div()
                    .text_size(px(26.))
                    .font_weight(FontWeight::BOLD)
                    .child(if form.id.is_some() { tr!("form.edit") } else { tr!("form.new") }),
            )
            .child(card)
            .when_some(form.error.clone(), |body, error| {
                body.child(Alert::error("form-error", error))
            });

        // Barre d'actions fixe : toujours visible, quelle que soit la hauteur de la fenêtre.
        let actions = h_flex()
            .w_full()
            .max_w(px(820.))
            .mx_auto()
            .px_8()
            .py(px(14.))
            .gap_2p5()
            .child(
                div()
                    .flex_1()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(tr!("form.shortcuts")),
            )
            .child(
                Button::new("form-cancel")
                    .secondary()
                    .label(tr!("action.cancel"))
                    .on_click(cx.listener(|this, _, _, cx| this.cancel_edit(cx))),
            )
            .child(
                Button::new("form-save")
                    .primary()
                    .icon(UiIcon::new(Icon::Check))
                    .label(tr!("action.save"))
                    .on_click(cx.listener(|this, _, window, cx| this.save_entry(window, cx))),
            );

        v_flex()
            .size_full()
            .child(
                div()
                    .id("form-scroll")
                    .flex_1()
                    .min_h_0()
                    .child(div().w_full().max_w(px(820.)).mx_auto().p_8().child(body))
                    .overflow_y_scrollbar(),
            )
            .child(actions)
    }

    fn render_modal(&mut self, id: u64, dialog: Dialog, _window: &mut Window, cx: &mut Context<Self>) -> Dialog {
        let Some(state) = self.session().and_then(|s| s.modal.as_ref()).filter(|m| m.id == id) else {
            return dialog;
        };
        let busy = state.modal.busy();
        let dialog = dialog
            .w(px(460.))
            .close_button(false)
            .overlay_closable(!busy)
            .keyboard(!busy)
            .on_close(cx.listener(move |this, _: &ClickEvent, _, cx| this.modal_dismissed(id, cx)));

        let theme = cx.theme();
        let heading = |icon: Icon, label: SharedString| {
            h_flex()
                .gap_2p5()
                .child(sized_icon(icon, 22.).text_color(theme.primary))
                .child(label)
        };
        let cancel = Button::new("modal-cancel")
            .secondary()
            .label(tr!("action.cancel"))
            .disabled(busy)
            .on_click(cx.listener(|this, _, window, cx| this.close_modal(window, cx)));
        let submit = |label: SharedString, enabled: bool| {
            Button::new("modal-submit")
                .primary()
                .label(label)
                .loading(busy)
                .disabled(!enabled)
                .on_click(cx.listener(|this, _, window, cx| this.submit_modal(window, cx)))
        };
        let footer = |buttons: Vec<AnyElement>| h_flex().w_full().gap_2p5().justify_end().children(buttons);
        let error_alert = |error: &Option<SharedString>| {
            error.clone().map(|error| Alert::error("modal-error", error))
        };

        match &state.modal {
            Modal::Import {
                file_name,
                password,
                error,
                ..
            } => {
                let ready = !busy && !password.read(cx).value().is_empty();
                dialog
                    .title(heading(Icon::Download, tr!("import.title")))
                    .child(
                        v_flex()
                            .gap_3p5()
                            .child(muted_text(tr!("import.file", file = file_name), cx))
                            .child(muted_text(
                                tr!("import.hint"),
                                cx,
                            ))
                            .child(labeled(tr!("import.password"), Input::new(password).mask_toggle(), cx))
                            .children(error_alert(error)),
                    )
                    .footer(footer(vec![
                        cancel.into_any_element(),
                        submit(if busy { tr!("import.decrypting") } else { tr!("import.submit") }, ready).into_any_element(),
                    ]))
            }
            Modal::ChangeMaster {
                current,
                new,
                confirm,
                error,
                ..
            } => {
                let new_value = new.read(cx).value();
                dialog
                    .title(heading(Icon::Key, tr!("master.password")))
                    .child(
                        v_flex()
                            .gap_3p5()
                            .child(labeled(tr!("master.current"), Input::new(current).mask_toggle(), cx))
                            .child(labeled(
                                tr!("master.new"),
                                v_flex()
                                    .gap_2()
                                    .child(Input::new(new).mask_toggle())
                                    .child(strength_meter("master-strength", &new_value, &[], cx)),
                                cx,
                            ))
                            .child(labeled(tr!("password.confirmation"), Input::new(confirm).mask_toggle(), cx))
                            .children(error_alert(error)),
                    )
                    .footer(footer(vec![
                        cancel.into_any_element(),
                        submit(if busy { tr!("action.encrypting") } else { tr!("master.submit") }, !busy)
                            .into_any_element(),
                    ]))
            }
            Modal::Export {
                separate,
                password,
                confirm,
                error,
                ..
            } => {
                let separate = *separate;
                let mut body = v_flex()
                    .gap_3p5()
                    .child(muted_text(
                        tr!("export.hint"),
                        cx,
                    ))
                    .child(
                        Switch::new("export-separate")
                            .label(tr!("export.separate"))
                            .checked(separate)
                            .disabled(busy)
                            .on_change(cx.listener(|this, value: &bool, window, cx| {
                                this.export_separate(*value, window, cx)
                            })),
                    );
                if separate {
                    let value = password.read(cx).value();
                    body = body
                        .child(labeled(
                            tr!("export.password"),
                            v_flex()
                                .gap_2()
                                .child(Input::new(password).mask_toggle())
                                .child(strength_meter("export-strength", &value, &[], cx)),
                            cx,
                        ))
                        .child(labeled(tr!("password.confirmation"), Input::new(confirm).mask_toggle(), cx))
                        .child(Alert::warning(
                            "export-warning",
                            tr!("export.warning"),
                        ));
                } else {
                    body = body.child(muted_text(tr!("export.master_hint"), cx));
                }
                dialog
                    .title(heading(Icon::Upload, tr!("export.title")))
                    .child(body.children(error_alert(error)))
                    .footer(footer(vec![
                        cancel.into_any_element(),
                        submit(
                            match (busy, separate) {
                                (false, _) => tr!("export.choose"),
                                (true, true) => tr!("action.encrypting"),
                                (true, false) => tr!("export.exporting"),
                            },
                            !busy,
                        )
                        .into_any_element(),
                    ]))
            }
            Modal::Category {
                id,
                name,
                color,
                confirm_delete,
                error,
            } => {
                let swatches = h_flex().flex_wrap().gap_2().children(
                    style::CATEGORY_COLORS.iter().enumerate().map(|(i, value)| {
                        let selected = i as u8 == *color;
                        div()
                            .id(("swatch", i))
                            .size(px(26.))
                            .rounded_full()
                            .bg(hex(*value))
                            .cursor_pointer()
                            .border_2()
                            .border_color(if selected { theme.foreground } else { transparent_black() })
                            .on_click(cx.listener(move |this, _, _, cx| this.set_category_color(i as u8, cx)))
                    }),
                );
                let preview = name.read(cx).value().trim().to_string();
                let preview = if preview.is_empty() { tr!("category.preview") } else { preview.into() };

                let mut body = v_flex()
                    .gap_3p5()
                    .child(labeled(tr!("category.name"), Input::new(name), cx))
                    .child(labeled(tr!("category.color"), swatches, cx))
                    .child(
                        h_flex()
                            .gap_2p5()
                            .child(muted_text(tr!("category.preview_label"), cx))
                            .child(chip(preview, style::category_color(*color))),
                    )
                    .children(error_alert(error));

                if let (Some(id), true) = (id, *confirm_delete) {
                    let count = self
                        .session()
                        .map_or(0, |s| s.vault.entries.iter().filter(|e| e.category == Some(*id)).count());
                    let warning = match count {
                        0 => tr!("category.delete_empty"),
                        n => i18n::plural("category.delete_used", n),
                    };
                    body = body.child(Alert::warning("category-warning", warning));
                }

                let mut buttons: Vec<AnyElement> = Vec::new();
                if id.is_some() {
                    buttons.push(
                        Button::new("category-delete")
                            .danger()
                            .icon(UiIcon::new(Icon::Trash))
                            .label(if *confirm_delete { tr!("action.confirm") } else { tr!("action.delete") })
                            .on_click(cx.listener(|this, _, window, cx| this.delete_category(window, cx)))
                            .into_any_element(),
                    );
                }
                buttons.push(div().flex_1().into_any_element());
                buttons.push(cancel.into_any_element());
                buttons.push(submit(if id.is_some() { tr!("action.save") } else { tr!("action.create") }, true).into_any_element());

                dialog
                    .title(heading(
                        Icon::Tag,
                        if id.is_some() { tr!("category.edit") } else { tr!("category.new") },
                    ))
                    .child(body)
                    .footer(footer(buttons))
            }
        }
    }
}

// --- Composants ------------------------------------------------------------------

fn sized_icon(icon: Icon, size: f32) -> UiIcon {
    UiIcon::new(icon).size(px(size))
}

fn muted_text(text: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .text_sm()
        .text_color(cx.theme().muted_foreground)
        .child(text.into())
}

fn section_label(label: &str, cx: &App) -> Div {
    div()
        .px_2p5()
        .pb_1()
        .text_size(px(11.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(cx.theme().muted_foreground)
        .child(label.to_uppercase())
}

fn labeled(label: impl Into<SharedString>, content: impl IntoElement, cx: &App) -> Div {
    v_flex()
        .w_full()
        .gap_1p5()
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(cx.theme().muted_foreground)
                .child(label.into()),
        )
        .child(content)
}

fn card(cx: &App) -> Div {
    let theme = cx.theme();
    v_flex()
        .w_full()
        .bg(theme.colors.list)
        .border_1()
        .border_color(theme.border)
        .rounded(px(14.))
        .shadow_md()
}

fn copy_button(id: &'static str, tooltip: SharedString) -> Button {
    Button::new(id)
        .ghost()
        .small()
        .icon(UiIcon::new(Icon::Copy))
        .tooltip(tooltip)
}

fn field(label: SharedString, value: impl IntoElement, actions: Vec<AnyElement>, cx: &App) -> Div {
    h_flex()
        .gap_3()
        .px(px(18.))
        .py(px(14.))
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap_1p5()
                .child(div().text_xs().text_color(cx.theme().muted_foreground).child(label))
                .child(value),
        )
        .child(h_flex().gap_0p5().children(actions))
}

fn avatar(entry: &Entry, size: f32) -> Div {
    let initial = entry
        .title
        .chars()
        .find(|c| c.is_alphanumeric())
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "?".into());
    div()
        .flex_none()
        .size(px(size))
        .rounded(px(size * 0.26))
        .flex()
        .items_center()
        .justify_center()
        .bg(style::avatar_color(&entry.title))
        .text_color(hex(0xffffff))
        .text_size(px(size * 0.42))
        .font_weight(FontWeight::BOLD)
        .child(initial)
}

fn chip(label: impl Into<SharedString>, color: Hsla) -> Div {
    div()
        .px_2p5()
        .py_0p5()
        .rounded_full()
        .bg(color.opacity(0.16))
        .text_color(color)
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .child(label.into())
}

fn dot(color: Hsla) -> Div {
    div()
        .size(px(16.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .child(div().size(px(10.)).rounded_full().bg(color))
}

fn strength_color(strength: Strength) -> Hsla {
    hex(match strength {
        Strength::VeryWeak => 0xf2545b,
        Strength::Weak => 0xfb923c,
        Strength::Medium => 0xf5b544,
        Strength::Strong => 0x3dd68c,
        Strength::Excellent => 0x2dd4bf,
    })
}

thread_local! {
    /// Dernière estimation de chaque jauge : zxcvbn est trop coûteux pour chaque rendu.
    static STRENGTH_CACHE: std::cell::RefCell<std::collections::HashMap<&'static str, (Zeroizing<String>, generator::Estimate)>> =
        Default::default();
}

fn cached_strength(id: &'static str, password: &str, user_inputs: &[&str]) -> generator::Estimate {
    let key = Zeroizing::new(std::iter::once(password).chain(user_inputs.iter().copied()).collect::<Vec<_>>().join("\0"));
    STRENGTH_CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some((cached, estimate)) = cache.get(id)
            && *cached == key
        {
            return estimate.clone();
        }
        let estimate = generator::strength(password, user_inputs);
        cache.insert(id, (key, estimate.clone()));
        estimate
    })
}

/// Oublie les mots de passe gardés pour les jauges (au verrouillage).
fn clear_strength_cache() {
    STRENGTH_CACHE.with(|cache| cache.borrow_mut().clear());
}

fn strength_meter(id: &'static str, password: &str, user_inputs: &[&str], cx: &App) -> AnyElement {
    if password.is_empty() {
        return div().h(px(6.)).into_any_element();
    }
    let theme = cx.theme();
    let estimate = cached_strength(id, password, user_inputs);
    let color = strength_color(estimate.level);
    v_flex()
        .id(id)
        .gap_1()
        .child(
            h_flex()
                .gap_2p5()
                .child(
                    div()
                        .flex_1()
                        .h(px(6.))
                        .rounded_full()
                        .bg(theme.muted)
                        .child(
                            div()
                                .h_full()
                                .w(relative(estimate.level.ratio()))
                                .rounded_full()
                                .bg(color),
                        ),
                )
                .child(div().w(px(80.)).text_xs().text_color(color).child(estimate.level.label())),
        )
        .child(
            div()
                .text_xs()
                .text_color(theme.muted_foreground)
                .child(tr!("strength.crack_time", time = estimate.crack_time)),
        )
        .when_some(estimate.warning, |meter, warning| {
            meter.child(
                h_flex()
                    .gap_1p5()
                    .text_xs()
                    .text_color(color)
                    .child(sized_icon(Icon::Alert, 12.).text_color(color))
                    .child(warning),
            )
        })
        .into_any_element()
}
