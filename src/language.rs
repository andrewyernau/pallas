//! The language of the interface and of the listings.

use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    Spanish,
    English,
}

/// There is one language for the whole program, so that every text does not need to receive it.
static IS_ENGLISH: AtomicBool = AtomicBool::new(false);

pub fn current() -> Language {
    if IS_ENGLISH.load(Ordering::Relaxed) {
        Language::English
    } else {
        Language::Spanish
    }
}

pub fn use_language(language: Language) {
    IS_ENGLISH.store(language == Language::English, Ordering::Relaxed);
}

/// The text for the current language.
pub fn tr<T>(spanish: T, english: T) -> T {
    match current() {
        Language::Spanish => spanish,
        Language::English => english,
    }
}

impl Language {
    /// The code of the language, the same as in the settings of the system
    pub fn code(self) -> &'static str {
        match self {
            Language::Spanish => "es",
            Language::English => "en",
        }
    }

    /// Accepts also the codes with a country, like es-ES. Whoever does not use Spanish is more
    /// likely to understand English.
    pub fn from_code(code: &str) -> Self {
        if code == "es" || code.starts_with("es-") || code.starts_with("es_") {
            Language::Spanish
        } else {
            Language::English
        }
    }
}
