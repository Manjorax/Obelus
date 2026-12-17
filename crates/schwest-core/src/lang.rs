//! Sprache der Meldungen und Platzhalter (Deutsch oder Englisch).
use std::sync::atomic::{AtomicBool, Ordering};

static ENGLISH: AtomicBool = AtomicBool::new(false);

/// Stellt die Sprache um. Alles außer `"en"` bedeutet Deutsch.
pub fn set(code: &str) {
    ENGLISH.store(code.trim().to_ascii_lowercase().starts_with("en"), Ordering::Relaxed);
}

pub fn is_english() -> bool {
    ENGLISH.load(Ordering::Relaxed)
}

/// Wählt den deutschen oder englischen Text.
pub fn tr<'a>(de: &'a str, en: &'a str) -> &'a str {
    if is_english() { en } else { de }
}

/// Wie `tr`, aber mit ausdrücklich gewählter Sprache.
pub fn pick<'a>(english: bool, de: &'a str, en: &'a str) -> &'a str {
    if english { en } else { de }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_by_language() {
        assert_eq!(pick(true, "Ja", "Yes"), "Yes");
        assert_eq!(pick(false, "Ja", "Yes"), "Ja");
    }
}
