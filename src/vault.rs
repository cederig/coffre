//! Modèle de données du coffre et persistance sur disque.

use crate::crypto::{self, CryptoError, MasterKey};
use chrono::{DateTime, Utc};
use rust_i18n::t;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use uuid::Uuid;
use zeroize::Zeroize;

/// Version actuelle du format du coffre (2 : catégories personnalisables).
const VAULT_VERSION: u32 = 2;

pub const MAX_CATEGORY_NAME: usize = 32;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Category {
    pub id: Uuid,
    pub name: String,
    /// Index dans la palette de couleurs des catégories.
    #[serde(default)]
    pub color: u8,
}

/// Catégories proposées à la création d'un coffre (clé de traduction, couleur). L'ordre correspond à `LegacyCategory`.
const DEFAULT_CATEGORIES: [(&str, u8); 8] = [
    ("default_category.web", 4),
    ("default_category.email", 6),
    ("default_category.bank", 1),
    ("default_category.social", 5),
    ("default_category.work", 0),
    ("default_category.games", 3),
    ("default_category.wifi", 7),
    ("default_category.other", 8),
];

fn default_categories(language: &str) -> Vec<Category> {
    DEFAULT_CATEGORIES
        .iter()
        .map(|(key, color)| Category {
            id: Uuid::new_v4(),
            name: t!(*key, locale = language).into_owned(),
            color: *color,
        })
        .collect()
}

/// Catégories fixes du format v1, converties au chargement.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub enum LegacyCategory {
    Web,
    Email,
    Banque,
    Social,
    Travail,
    Jeux,
    Wifi,
    Autre,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entry {
    pub id: Uuid,
    pub title: String,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub password: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default, rename = "category_id")]
    pub category: Option<Uuid>,
    /// Champ `category` du format v1, lu uniquement pour la migration.
    #[serde(default, rename = "category", skip_serializing)]
    pub legacy_category: Option<LegacyCategory>,
    #[serde(default)]
    pub favorite: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    #[serde(default)]
    pub password_changed_at: Option<DateTime<Utc>>,
}

impl Entry {
    pub fn matches(&self, query: &str) -> bool {
        if query.is_empty() {
            return true;
        }
        let q = query.to_lowercase();
        [&self.title, &self.username, &self.url, &self.description]
            .iter()
            .any(|field| field.to_lowercase().contains(&q))
            || self.tags.iter().any(|t| t.to_lowercase().contains(&q))
    }
}

impl Drop for Entry {
    fn drop(&mut self) {
        self.password.zeroize();
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Vault {
    pub version: u32,
    #[serde(default)]
    pub categories: Vec<Category>,
    pub entries: Vec<Entry>,
}

impl Vault {
    pub fn new() -> Self {
        Self {
            version: VAULT_VERSION,
            categories: default_categories(&rust_i18n::locale()),
            entries: Vec::new(),
        }
    }

    /// Convertit un coffre v1 (catégories fixes) vers le format actuel.
    fn migrate(&mut self) {
        if self.version >= VAULT_VERSION {
            return;
        }
        if self.categories.is_empty() {
            // Les catégories du format v1 n'existaient qu'en français : leurs noms sont conservés.
            self.categories = default_categories("fr");
        }
        for entry in &mut self.entries {
            if let Some(legacy) = entry.legacy_category.take() {
                entry.category = self.categories.get(legacy as usize).map(|c| c.id);
            }
        }
        self.version = VAULT_VERSION;
    }

    pub fn category(&self, id: Uuid) -> Option<&Category> {
        self.categories.iter().find(|c| c.id == id)
    }

    /// Catégories triées par nom.
    pub fn sorted_categories(&self) -> Vec<&Category> {
        let mut categories: Vec<&Category> = self.categories.iter().collect();
        categories.sort_by_key(|c| c.name.to_lowercase());
        categories
    }

    /// Vérifie qu'un nom de catégorie est valide et libre (en ignorant `except`).
    pub fn validate_category_name(&self, name: &str, except: Option<Uuid>) -> Result<(), String> {
        if name.is_empty() {
            return Err(tr!("error.category_name").to_string());
        }
        if name.chars().count() > MAX_CATEGORY_NAME {
            return Err(tr!("error.category_length", max = MAX_CATEGORY_NAME).to_string());
        }
        let taken = self
            .categories
            .iter()
            .any(|c| Some(c.id) != except && c.name.to_lowercase() == name.to_lowercase());
        if taken {
            return Err(tr!("error.category_taken").to_string());
        }
        Ok(())
    }

    pub fn upsert_category(&mut self, category: Category) {
        match self.categories.iter_mut().find(|c| c.id == category.id) {
            Some(existing) => *existing = category,
            None => self.categories.push(category),
        }
    }

    /// Supprime une catégorie ; ses entrées se retrouvent sans catégorie.
    pub fn remove_category(&mut self, id: Uuid) {
        self.categories.retain(|c| c.id != id);
        for entry in &mut self.entries {
            if entry.category == Some(id) {
                entry.category = None;
            }
        }
    }

    pub fn get(&self, id: Uuid) -> Option<&Entry> {
        self.entries.iter().find(|e| e.id == id)
    }

    pub fn upsert(&mut self, entry: Entry) {
        match self.entries.iter_mut().find(|e| e.id == entry.id) {
            Some(existing) => *existing = entry,
            None => self.entries.push(entry),
        }
    }

    pub fn remove(&mut self, id: Uuid) {
        self.entries.retain(|e| e.id != id);
    }

    /// Fusionne les entrées d'un autre coffre. Une entrée existante n'est remplacée
    /// que si la version importée est plus récente. Renvoie (ajoutées, mises à jour).
    pub fn merge(&mut self, other: Vault) -> (usize, usize) {
        // Les catégories importées sont rapprochées par identifiant, puis par nom.
        let mut remap = std::collections::HashMap::new();
        for category in &other.categories {
            if self.category(category.id).is_some() {
                continue;
            }
            let same_name = self
                .categories
                .iter()
                .find(|c| c.name.to_lowercase() == category.name.to_lowercase());
            match same_name {
                Some(existing) => {
                    remap.insert(category.id, existing.id);
                }
                None => self.categories.push(category.clone()),
            }
        }

        let (mut added, mut updated) = (0, 0);
        for entry in other.entries.iter() {
            let mut entry = entry.clone();
            entry.category = entry
                .category
                .map(|id| remap.get(&id).copied().unwrap_or(id))
                .filter(|id| self.category(*id).is_some());

            match self.entries.iter_mut().find(|e| e.id == entry.id) {
                Some(existing) if entry.updated_at > existing.updated_at => {
                    *existing = entry;
                    updated += 1;
                }
                Some(_) => {}
                None => {
                    self.entries.push(entry);
                    added += 1;
                }
            }
        }
        (added, updated)
    }

    pub fn encrypt(&self, key: &MasterKey) -> Vec<u8> {
        let mut json = serde_json::to_vec(self).expect("sérialisation du coffre");
        let sealed = key.seal(&json);
        json.zeroize();
        sealed
    }

    pub fn decrypt(password: &str, data: &[u8]) -> Result<(Vault, MasterKey), CryptoError> {
        let (key, mut plain) = crypto::open(password, data)?;
        let vault = serde_json::from_slice::<Vault>(&plain).map_err(|_| CryptoError::InvalidFormat);
        plain.zeroize();
        let mut vault = vault?;
        vault.migrate();
        Ok((vault, key))
    }
}

/// Dossier de l'application. Dans un snap, `$SNAP_USER_COMMON/<sub>` : ce dossier est partagé
/// par toutes les révisions, alors que les données versionnées seraient restaurées par un
/// `snap revert` (le coffre reviendrait à une ancienne version).
fn app_dir(sub: &str, pick: fn(&directories::ProjectDirs) -> &Path) -> Option<PathBuf> {
    if let Some(common) = std::env::var_os("SNAP_USER_COMMON") {
        return Some(PathBuf::from(common).join(sub));
    }
    migrate_legacy_dir();
    project_dirs().map(|dirs| pick(&dirs).to_path_buf())
}

/// `~/.local/share/coffre` sous Linux, `%APPDATA%\Coffre` sous Windows.
fn project_dirs() -> Option<directories::ProjectDirs> {
    directories::ProjectDirs::from("app", "", "Coffre")
}

/// Jusqu'à la version 0.2.0, les données étaient sous Windows dans `%APPDATA%\cederig\coffre` :
/// elles sont déplacées une fois dans `%APPDATA%\Coffre`. Sous Linux, le dossier ne change pas.
fn migrate_legacy_dir() {
    #[cfg(windows)]
    {
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| {
            let root = |dirs: directories::ProjectDirs| dirs.config_dir().parent().map(Path::to_path_buf);
            let old = directories::ProjectDirs::from("fr", "cederig", "coffre").and_then(root);
            let new = project_dirs().and_then(root);
            if let (Some(old), Some(new)) = (old, new)
                && old.is_dir()
                && !new.exists()
                && std::fs::rename(&old, &new).is_ok()
                && let Some(parent) = old.parent()
            {
                // Le dossier « cederig », désormais vide.
                let _ = std::fs::remove_dir(parent);
            }
        });
    }
}

/// Emplacement par défaut : `~/.local/share/coffre/main.coffre`
/// (`~/snap/coffre/common/data/main.coffre` dans un snap).
pub fn default_path() -> PathBuf {
    app_dir("data", directories::ProjectDirs::data_dir)
        .map(|dir| dir.join("main.coffre"))
        .unwrap_or_else(|| PathBuf::from("main.coffre"))
}

/// Écriture atomique (fichier temporaire + renommage), lisible uniquement par l'utilisateur.
pub fn write_file(path: &Path, data: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("tmp");
    {
        use std::io::Write;
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&tmp)?;
        file.write_all(data)?;
        file.sync_all()?;
    }
    std::fs::rename(&tmp, path)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub dark: bool,
    pub auto_lock_minutes: u32,
    /// Langue choisie (`fr`, `en`…) ; `None` suit celle du système.
    pub language: Option<String>,
    /// Taille de la fenêtre au dernier lancement (largeur, hauteur).
    pub window: Option<(f32, f32)>,
    /// Dernier coffre ouvert, rouvert au lancement suivant.
    pub last_file: Option<PathBuf>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            dark: true,
            auto_lock_minutes: 5,
            language: None,
            window: None,
            last_file: None,
        }
    }
}

impl Settings {
    fn path() -> Option<PathBuf> {
        app_dir("config", directories::ProjectDirs::config_dir).map(|dir| dir.join("settings.json"))
    }

    pub fn load() -> Self {
        Self::path()
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|data| serde_json::from_slice(&data).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        if let Some(path) = Self::path() {
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let _ = std::fs::write(path, serde_json::to_vec_pretty(self).unwrap_or_default());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(title: &str, category: Option<Uuid>) -> Entry {
        let now = Utc::now();
        Entry {
            id: Uuid::new_v4(),
            title: title.into(),
            username: String::new(),
            password: String::new(),
            url: String::new(),
            description: String::new(),
            tags: Vec::new(),
            category,
            legacy_category: None,
            favorite: false,
            created_at: now,
            updated_at: now,
            password_changed_at: None,
        }
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn linux_data_dir_is_unchanged() {
        if std::env::var_os("SNAP_USER_COMMON").is_none() && std::env::var_os("XDG_DATA_HOME").is_none() {
            assert!(default_path().ends_with(".local/share/coffre/main.coffre"));
        }
    }

    #[test]
    fn migrates_v1_fixed_categories() {
        let json = r#"{"version":1,"entries":[{"id":"6f1c1b4e-8f0a-4c56-9f55-2d1f0d7a1b11","title":"Banque","category":"Banque","created_at":"2026-01-01T00:00:00Z","updated_at":"2026-01-01T00:00:00Z"}]}"#;
        let mut vault: Vault = serde_json::from_str(json).unwrap();
        vault.migrate();

        assert_eq!(vault.version, VAULT_VERSION);
        assert_eq!(vault.categories.len(), DEFAULT_CATEGORIES.len());
        let category = vault.category(vault.entries[0].category.unwrap()).unwrap();
        assert_eq!(category.name, "Banque");

        let saved = serde_json::to_string(&vault).unwrap();
        assert!(saved.contains("category_id"));
        assert!(!saved.contains(r#""category":"#));
    }

    #[test]
    fn removing_a_category_keeps_its_entries() {
        let mut vault = Vault::new();
        let id = vault.categories[0].id;
        vault.entries.push(entry("GitHub", Some(id)));

        vault.remove_category(id);

        assert!(vault.category(id).is_none());
        assert_eq!(vault.entries.len(), 1);
        assert_eq!(vault.entries[0].category, None);
    }

    #[test]
    fn category_names_are_unique_ignoring_case() {
        let vault = Vault::new();
        let banque = &vault.categories[2];
        assert!(vault.validate_category_name(&banque.name.to_uppercase(), None).is_err());
        assert!(vault.validate_category_name(&banque.name, Some(banque.id)).is_ok());
        assert!(vault.validate_category_name("", None).is_err());
        assert!(vault.validate_category_name("Santé", None).is_ok());
    }

    #[test]
    fn merge_matches_categories_by_name() {
        let mut local = Vault::new();
        let mut imported = Vault::new();
        let imported_banque = imported.categories[2].id;
        let custom = Category {
            id: Uuid::new_v4(),
            name: "Santé".into(),
            color: 2,
        };
        imported.categories.push(custom.clone());
        imported.entries.push(entry("Compte", Some(imported_banque)));
        imported.entries.push(entry("Mutuelle", Some(custom.id)));

        let (added, _) = local.merge(imported);

        assert_eq!(added, 2);
        let local_banque = local.categories[2].id;
        assert_eq!(local.entries[0].category, Some(local_banque));
        assert_eq!(local.entries[1].category, Some(custom.id));
        assert_eq!(local.categories.len(), DEFAULT_CATEGORIES.len() + 1);
    }

    #[test]
    fn export_with_separate_password() {
        let mut vault = Vault::new();
        vault.upsert(entry("Banque", None));
        let master = MasterKey::create("mot de passe maître").unwrap();
        let export = vault.encrypt(&MasterKey::create("mot de passe export").unwrap());

        assert!(Vault::decrypt("mot de passe maître", &export).is_err());
        let (imported, _) = Vault::decrypt("mot de passe export", &export).unwrap();
        assert_eq!(imported.entries.len(), 1);
        assert!(Vault::decrypt("mot de passe maître", &vault.encrypt(&master)).is_ok());
    }
}
