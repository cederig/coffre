//! Langue de l'interface. Les textes sont dans `locales/<langue>.json`.
//!
//! Pour ajouter une langue : traduire un de ces fichiers et compléter `LANGUAGES`.

use gpui_kit::SharedString;
use rust_i18n::t;

/// Langues disponibles : code et nom, toujours affiché dans la langue elle-même.
pub const LANGUAGES: [(&str, &str); 4] = [
    ("de", "Deutsch"),
    ("en", "English"),
    ("es", "Español"),
    ("fr", "Français"),
];

const FALLBACK: &str = "en";

/// Texte traduit dans la langue actuelle : `tr!("clé")` ou `tr!("clé", nom = valeur)`.
macro_rules! tr {
    ($($arg:tt)*) => {
        ::gpui_kit::SharedString::from(::rust_i18n::t!($($arg)*))
    };
}

/// Langue prise en charge correspondant à un code du système (`fr_CH.UTF-8`, `de-AT`…).
fn supported(locale: &str) -> Option<&'static str> {
    let language = locale.split(['-', '_', '.', '@']).next()?.to_lowercase();
    LANGUAGES.iter().map(|(code, _)| *code).find(|code| *code == language)
}

/// Applique la langue choisie, sinon la première langue du système prise en charge, sinon l'anglais.
/// Les composants de GPUI Kit suivent le même réglage.
pub fn apply(choice: Option<&str>) {
    let language = choice
        .and_then(supported)
        .or_else(|| sys_locale::get_locales().find_map(|locale| supported(&locale)))
        .unwrap_or(FALLBACK);
    rust_i18n::set_locale(language);
}

/// Nom de la langue actuelle.
pub fn current_name() -> &'static str {
    let current = rust_i18n::locale();
    LANGUAGES
        .iter()
        .find(|(code, _)| *code == &*current)
        .map_or("English", |(_, name)| *name)
}

/// Texte accordé en nombre : variante `<clé>.one` ou `<clé>.other`, avec `%{count}`.
pub fn plural(key: &str, count: usize) -> SharedString {
    plural_in(&rust_i18n::locale(), key, count)
}

fn plural_in(language: &str, key: &str, count: usize) -> SharedString {
    // En français, zéro est au singulier.
    let one = count == 1 || (count == 0 && language == "fr");
    let key = format!("{key}.{}", if one { "one" } else { "other" });
    t!(&key, locale = language, count = count).into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};

    const FILES: [(&str, &str); 4] = [
        ("de", include_str!("../locales/de.json")),
        ("en", include_str!("../locales/en.json")),
        ("es", include_str!("../locales/es.json")),
        ("fr", include_str!("../locales/fr.json")),
    ];

    const SOURCES: [&str; 5] = [
        include_str!("app.rs"),
        include_str!("crypto.rs"),
        include_str!("generator.rs"),
        include_str!("main.rs"),
        include_str!("vault.rs"),
    ];

    fn texts(json: &str) -> BTreeMap<String, String> {
        let values: BTreeMap<String, serde_json::Value> = serde_json::from_str(json).unwrap();
        values
            .into_iter()
            .filter(|(key, _)| key != "_version")
            .map(|(key, value)| (key, value.as_str().unwrap().to_string()))
            .collect()
    }

    fn variables(text: &str) -> BTreeSet<&str> {
        text.split("%{").skip(1).map(|rest| rest.split('}').next().unwrap()).collect()
    }

    #[test]
    fn every_language_has_every_text() {
        assert_eq!(FILES.map(|(code, _)| code), LANGUAGES.map(|(code, _)| code));
        let reference = texts(FILES[1].1);
        for (language, json) in FILES {
            let texts = texts(json);
            assert!(texts.keys().eq(reference.keys()), "clés différentes : {language}");
            for (key, text) in &texts {
                assert!(!text.trim().is_empty(), "{language} : {key} est vide");
                assert_eq!(variables(text), variables(&reference[key]), "{language} : {key}");
                assert_eq!(t!(key.as_str(), locale = language), text.as_str());
            }
        }
    }

    #[test]
    fn every_key_is_known_and_used() {
        let reference = texts(FILES[1].1);
        let compact: String = SOURCES.concat().split_whitespace().collect();
        for (call, suffix) in [("tr!(\"", ""), ("plural(\"", ".other")] {
            for rest in compact.split(call).skip(1) {
                let key = format!("{}{suffix}", rest.split('"').next().unwrap());
                assert!(reference.contains_key(&key), "clé inconnue : {key}");
            }
        }
        for key in reference.keys() {
            let base = key.trim_end_matches(".one").trim_end_matches(".other");
            assert!(
                compact.contains(&format!("\"{base}\"")) || compact.contains(&format!("\"{key}\"")),
                "clé inutilisée : {key}"
            );
        }
    }

    #[test]
    fn system_locales_are_recognized() {
        assert_eq!(supported("fr_CH.UTF-8"), Some("fr"));
        assert_eq!(supported("de-AT"), Some("de"));
        assert_eq!(supported("ES"), Some("es"));
        assert_eq!(supported("ar-SA"), None);
        assert_eq!(supported("C"), None);
    }

    #[test]
    fn plurals_follow_the_language() {
        assert_eq!(plural_in("fr", "list.items", 0), "0 élément");
        assert_eq!(plural_in("en", "list.items", 0), "0 items");
        assert_eq!(plural_in("de", "list.items", 1), "1 Eintrag");
        assert_eq!(plural_in("es", "list.items", 2), "2 elementos");
    }
}
