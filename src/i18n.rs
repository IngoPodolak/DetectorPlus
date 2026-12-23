// Language of the app: Deutsch or English ("Sprache": Deutsch, English, System).
// Every text in the code is written as a German/English pair right where it is
// shown:
//     ui.label(tr("Melder suchen", "Search detectors"));
//     ui.label(trf!("Zeile {} von {}", "Row {} of {}", k, n));
// so both languages always stay next to each other and nothing has to be
// looked up in a separate table. Switching happens at once, no restart.

use std::sync::atomic::{AtomicU8, Ordering::Relaxed};

/// The person's choice ("Sprache").
#[derive(PartialEq, Clone, Copy, Debug)]
pub enum Sprache {
    Deutsch,
    English,
    System,
}

impl Sprache {
    pub const ALL: [Sprache; 3] = [Sprache::Deutsch, Sprache::English, Sprache::System];

    /// Shown in the menu; the language names stay in their own language.
    pub fn label(self) -> &'static str {
        match self {
            Sprache::Deutsch => "Deutsch",
            Sprache::English => "English",
            Sprache::System => "System",
        }
    }

    /// Word stored in the settings file.
    pub fn key(self) -> &'static str {
        match self {
            Sprache::Deutsch => "de",
            Sprache::English => "en",
            Sprache::System => "system",
        }
    }

    pub fn from_key(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "de" | "deutsch" | "german" => Some(Sprache::Deutsch),
            "en" | "english" | "englisch" => Some(Sprache::English),
            "system" | "auto" => Some(Sprache::System),
            _ => None,
        }
    }
}

/// 0 = System, 1 = Deutsch, 2 = English
static CHOICE: AtomicU8 = AtomicU8::new(1);
/// What the phone/computer is set to: 0 = not known yet, 1 = German, 2 = other.
static SYSTEM: AtomicU8 = AtomicU8::new(0);

pub fn choice() -> Sprache {
    match CHOICE.load(Relaxed) {
        0 => Sprache::System,
        2 => Sprache::English,
        _ => Sprache::Deutsch,
    }
}

/// Sets the language for this run (takes effect on the next frame).
pub fn set_choice(s: Sprache) {
    CHOICE.store(
        match s {
            Sprache::System => 0,
            Sprache::Deutsch => 1,
            Sprache::English => 2,
        },
        Relaxed,
    );
}

/// The system language (e.g. "de-DE", "en_US"); Android tells it from Java.
pub fn set_system_language(tag: &str) {
    let german = tag.trim().to_ascii_lowercase().starts_with("de");
    SYSTEM.store(if german { 1 } else { 2 }, Relaxed);
}

fn system_is_german() -> bool {
    if SYSTEM.load(Relaxed) == 0 {
        let tag = sys_locale::get_locale().unwrap_or_else(|| "de".into());
        set_system_language(&tag);
    }
    SYSTEM.load(Relaxed) == 1
}

/// English texts are shown right now.
pub fn en() -> bool {
    match choice() {
        Sprache::Deutsch => false,
        Sprache::English => true,
        Sprache::System => !system_is_german(),
    }
}

/// The text in the language shown right now.
pub fn tr<'a>(de: &'a str, en: &'a str) -> &'a str {
    if self::en() { en } else { de }
}

/// Like `format!`, with a German and an English pattern:
/// `trf!("Zeile {} von {}", "Row {} of {}", k, n)` or with names
/// `trf!("Zeile {k} von {n}", "Row {k} of {n}")`.
#[macro_export]
macro_rules! trf {
    ($de:literal, $en:literal $(, $arg:expr)* $(,)?) => {
        if $crate::i18n::en() { format!($en $(, $arg)*) } else { format!($de $(, $arg)*) }
    };
}

fn choice_file() -> std::path::PathBuf {
    crate::fwupdate::data_dir().join("sprache.txt")
}

/// The choice saved by an earlier start, if any.
pub fn load_saved() -> Option<Sprache> {
    std::fs::read_to_string(choice_file()).ok().and_then(|s| Sprache::from_key(&s))
}

/// Remembers the choice for the next start.
pub fn save(s: Sprache) {
    let f = choice_file();
    if let Some(d) = f.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let _ = std::fs::write(f, s.key());
}

/// Language asked for at start: `--lang de|en|system` or DETECTOR_LANG.
pub fn from_args() -> Option<Sprache> {
    let args: Vec<String> = std::env::args().collect();
    let arg = args.iter().position(|a| a == "--lang").and_then(|i| args.get(i + 1)).and_then(|s| Sprache::from_key(s));
    arg.or_else(|| std::env::var("DETECTOR_LANG").ok().and_then(|s| Sprache::from_key(&s)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_round_trip() {
        for s in Sprache::ALL {
            assert_eq!(Sprache::from_key(s.key()), Some(s));
        }
        assert_eq!(Sprache::from_key("English"), Some(Sprache::English));
        assert_eq!(Sprache::from_key("fr"), None);
    }

    #[test]
    fn german_by_default() {
        // tests never switch the language, so the German text is shown
        assert_eq!(tr("Melder", "Detector"), "Melder");
        let n = 3;
        assert_eq!(trf!("{n} Melder", "{n} detectors"), "3 Melder");
    }
}
