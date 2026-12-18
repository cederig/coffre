//! Générateur de mots de passe et estimation de leur robustesse.

use rand::RngExt;
use rand::rand_core::UnwrapErr;
use rand::rngs::SysRng;
use rand::seq::SliceRandom;

const LOWER: &str = "abcdefghijkmnopqrstuvwxyz";
const UPPER: &str = "ABCDEFGHJKLMNPQRSTUVWXYZ";
const DIGITS: &str = "23456789";
const SYMBOLS: &str = "!@#$%&*?-_=+.:;";
const AMBIGUOUS_LOWER: &str = "l";
const AMBIGUOUS_UPPER: &str = "IO";
const AMBIGUOUS_DIGITS: &str = "01";

#[derive(Debug, Clone, Copy)]
pub struct Options {
    pub length: u8,
    pub uppercase: bool,
    pub digits: bool,
    pub symbols: bool,
    pub avoid_ambiguous: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            length: 20,
            uppercase: true,
            digits: true,
            symbols: true,
            avoid_ambiguous: true,
        }
    }
}

/// Génère un mot de passe contenant au moins un caractère de chaque classe choisie.
pub fn generate(options: &Options) -> String {
    let with_ambiguous = |base: &str, extra: &str| {
        if options.avoid_ambiguous {
            base.to_string()
        } else {
            format!("{base}{extra}")
        }
    };

    let mut classes = vec![with_ambiguous(LOWER, AMBIGUOUS_LOWER)];
    if options.uppercase {
        classes.push(with_ambiguous(UPPER, AMBIGUOUS_UPPER));
    }
    if options.digits {
        classes.push(with_ambiguous(DIGITS, AMBIGUOUS_DIGITS));
    }
    if options.symbols {
        classes.push(SYMBOLS.to_string());
    }

    let classes: Vec<Vec<char>> = classes.iter().map(|c| c.chars().collect()).collect();
    let all: Vec<char> = classes.iter().flatten().copied().collect();
    let length = (options.length as usize).max(classes.len());
    // Aléa du système (sûr pour un usage cryptographique) ; s'arrête si le système n'en fournit pas.
    let mut rng = UnwrapErr(SysRng);

    let mut chars: Vec<char> = classes
        .iter()
        .map(|class| class[rng.random_range(0..class.len())])
        .collect();
    while chars.len() < length {
        chars.push(all[rng.random_range(0..all.len())]);
    }
    chars.shuffle(&mut rng);
    chars.into_iter().collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Strength {
    VeryWeak,
    Weak,
    Medium,
    Strong,
    Excellent,
}

impl Strength {
    pub fn label(self) -> &'static str {
        match self {
            Strength::VeryWeak => "Très faible",
            Strength::Weak => "Faible",
            Strength::Medium => "Moyen",
            Strength::Strong => "Fort",
            Strength::Excellent => "Excellent",
        }
    }

    /// Valeur entre 0 et 1 pour la jauge.
    pub fn ratio(self) -> f32 {
        match self {
            Strength::VeryWeak => 0.1,
            Strength::Weak => 0.3,
            Strength::Medium => 0.55,
            Strength::Strong => 0.8,
            Strength::Excellent => 1.0,
        }
    }
}

/// Résultat de l'estimation de robustesse.
#[derive(Debug, Clone)]
pub struct Estimate {
    pub level: Strength,
    /// Temps estimé pour casser le mot de passe hors ligne (10 000 essais/s).
    pub crack_time: String,
    /// Faiblesse détectée (mot courant, suite, date…).
    pub warning: Option<&'static str>,
}

/// Estimation réaliste avec zxcvbn : dictionnaires, motifs clavier, répétitions,
/// suites, dates et substitutions prévisibles. `user_inputs` contient les mots
/// liés à l'entrée (titre, identifiant…) qu'un attaquant essaierait en premier.
pub fn strength(password: &str, user_inputs: &[&str]) -> Estimate {
    if password.is_empty() {
        return Estimate {
            level: Strength::VeryWeak,
            crack_time: crack_time(0.0),
            warning: None,
        };
    }

    let entropy = zxcvbn::zxcvbn(password, user_inputs);
    let log10 = entropy.guesses_log10();
    let level = match log10 {
        g if g < 6.0 => Strength::VeryWeak,
        g if g < 8.0 => Strength::Weak,
        g if g < 11.0 => Strength::Medium,
        g if g < 14.0 => Strength::Strong,
        _ => Strength::Excellent,
    };
    Estimate {
        level,
        crack_time: crack_time(log10 - 4.0),
        warning: entropy.feedback().and_then(|f| f.warning()).map(warning_fr),
    }
}

/// Durée lisible à partir de log10(secondes).
fn crack_time(log10_seconds: f64) -> String {
    const UNITS: [(f64, &str, &str); 6] = [
        (60.0, "seconde", "secondes"),
        (3600.0, "minute", "minutes"),
        (86_400.0, "heure", "heures"),
        (2_678_400.0, "jour", "jours"),
        (32_140_800.0, "mois", "mois"),
        (3_214_080_000.0, "an", "ans"),
    ];
    let seconds = 10f64.powf(log10_seconds);
    if seconds < 1.0 {
        return "moins d'une seconde".into();
    }
    let mut divisor = 1.0;
    for (limit, singular, plural) in UNITS {
        if seconds < limit {
            let n = (seconds / divisor).floor() as u64;
            return format!("{n} {}", if n > 1 { plural } else { singular });
        }
        divisor = limit;
    }
    "des siècles".into()
}

fn warning_fr(warning: zxcvbn::feedback::Warning) -> &'static str {
    use zxcvbn::feedback::Warning::*;
    match warning {
        StraightRowsOfKeysAreEasyToGuess => "Les rangées de touches sont faciles à deviner",
        ShortKeyboardPatternsAreEasyToGuess => "Les motifs de clavier courts sont faciles à deviner",
        RepeatsLikeAaaAreEasyToGuess => "Les répétitions comme « aaa » sont faciles à deviner",
        RepeatsLikeAbcAbcAreOnlySlightlyHarderToGuess => {
            "Les répétitions comme « abcabc » sont à peine plus sûres que « abc »"
        }
        ThisIsATop10Password => "C'est l'un des 10 mots de passe les plus utilisés",
        ThisIsATop100Password => "C'est l'un des 100 mots de passe les plus utilisés",
        ThisIsACommonPassword => "C'est un mot de passe très courant",
        ThisIsSimilarToACommonlyUsedPassword => "Ressemble à un mot de passe très courant",
        SequencesLikeAbcAreEasyToGuess => "Les suites comme « abc » ou « 6543 » sont faciles à deviner",
        RecentYearsAreEasyToGuess => "Les années récentes sont faciles à deviner",
        AWordByItselfIsEasyToGuess => "Un mot seul est facile à deviner",
        DatesAreOftenEasyToGuess => "Les dates sont souvent faciles à deviner",
        NamesAndSurnamesByThemselvesAreEasyToGuess => "Un nom ou un prénom seul est facile à deviner",
        CommonNamesAndSurnamesAreEasyToGuess => "Les noms et prénoms courants sont faciles à deviner",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_password_respects_options() {
        let options = Options {
            length: 32,
            ..Options::default()
        };
        let pw = generate(&options);
        assert_eq!(pw.chars().count(), 32);
        assert!(pw.chars().any(|c| c.is_ascii_uppercase()));
        assert!(pw.chars().any(|c| c.is_ascii_digit()));
        assert!(pw.chars().any(|c| SYMBOLS.contains(c)));
    }

    #[test]
    fn strength_ordering() {
        assert!(strength("abc", &[]).level < strength("Tr0ub4dor&3xYz!9qL", &[]).level);
    }

    #[test]
    fn common_patterns_are_penalized() {
        assert!(strength("password123", &[]).level <= Strength::Weak);
        assert!(strength("azertyuiop", &[]).level <= Strength::Weak);
        assert!(strength("Coffre2024", &["Coffre"]).level < strength("Coffre2024", &[]).level);
        assert_eq!(strength(&generate(&Options::default()), &[]).level, Strength::Excellent);
    }

    #[test]
    fn crack_time_is_readable() {
        assert_eq!(crack_time(-1.0), "moins d'une seconde");
        assert_eq!(crack_time(0.0), "1 seconde");
        assert_eq!(crack_time(2.0), "1 minute");
        assert_eq!(crack_time(4.0), "2 heures");
        assert_eq!(crack_time(30.0), "des siècles");
    }
}
