//! Prüft, ob es eine neuere Version von Schwest gibt.
//!
//! Es wird nur die öffentliche Release-Angabe von GitHub abgefragt (`/releases/latest`). Dabei gehen
//! keine Dateien, Inhalte oder Nutzerdaten raus, und es wird nichts installiert: Der Hinweis
//! führt zur Download-Seite.
use crate::{Error, Result};
use std::time::Duration;

pub const LATEST_URL: &str = "https://api.github.com/repos/Manjorax/Schwest/releases/latest";
/// Nur Adressen dieses Projekts dürfen aus der App heraus im Browser geöffnet werden.
pub const PAGE_PREFIX: &str = "https://github.com/Manjorax/Schwest/";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Update {
    pub current: String,
    pub latest: String,
    pub newer: bool,
    pub page: String,
}

/// Zerlegt „v1.2.3“ oder „1.2.3-beta“ in Zahlen. Fehlende Teile zählen als 0.
fn parts(version: &str) -> Option<[u64; 3]> {
    let core = version.trim().trim_start_matches(['v', 'V']).split(['-', '+']).next()?;
    let mut out = [0u64; 3];
    let mut any = false;
    for (i, piece) in core.split('.').enumerate() {
        if i >= 3 {
            break;
        }
        out[i] = piece.parse().ok()?;
        any = true;
    }
    any.then_some(out)
}

pub fn is_newer(current: &str, latest: &str) -> bool {
    match (parts(current), parts(latest)) {
        (Some(c), Some(l)) => l > c,
        _ => false,
    }
}

/// Wertet die Antwort von GitHub aus.
pub fn parse(current: &str, body: &str) -> Result<Update> {
    let json: serde_json::Value = serde_json::from_str(body).map_err(|_| Error::msg("Die Antwort der Update-Abfrage war unlesbar."))?;
    let tag = json["tag_name"].as_str().ok_or_else(|| Error::msg("Die Antwort der Update-Abfrage enthielt keine Version."))?;
    let page = json["html_url"].as_str().filter(|u| u.starts_with(PAGE_PREFIX)).unwrap_or("https://github.com/Manjorax/Schwest/releases/latest");
    Ok(Update { current: current.into(), latest: tag.trim_start_matches(['v', 'V']).into(), newer: is_newer(current, tag), page: page.into() })
}

pub fn check(current: &str, url: &str) -> Result<Update> {
    let response = ureq::get(url)
        .set("User-Agent", "Schwest")
        .set("Accept", "application/vnd.github+json")
        .timeout(Duration::from_secs(8))
        .call()
        .map_err(|_| Error::msg("Die Update-Abfrage ist fehlgeschlagen. Bitte prüfen Sie die Internetverbindung."))?;
    let body = response.into_string().map_err(|_| Error::msg("Die Update-Abfrage ist fehlgeschlagen."))?;
    parse(current, &body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_versions() {
        assert!(is_newer("0.1.0", "v0.2.0"));
        assert!(is_newer("0.1.9", "0.1.10"));
        assert!(is_newer("0.9.0", "v1.0"));
        assert!(!is_newer("0.2.0", "v0.2.0"));
        assert!(!is_newer("0.3.0", "v0.2.9"));
        assert!(!is_newer("0.1.0", "hand-model-1"));
        assert!(is_newer("0.1.0", "v0.1.1-beta"));
    }

    #[test]
    fn parses_release_and_ignores_foreign_links() {
        let body = r#"{"tag_name":"v0.2.0","html_url":"https://github.com/Manjorax/Schwest/releases/tag/v0.2.0"}"#;
        let u = parse("0.1.0", body).unwrap();
        assert!(u.newer && u.latest == "0.2.0" && u.page.ends_with("v0.2.0"));
        let foreign = r#"{"tag_name":"v0.2.0","html_url":"https://example.org/x"}"#;
        assert!(parse("0.1.0", foreign).unwrap().page.starts_with(PAGE_PREFIX));
        assert!(parse("0.1.0", "{}").is_err());
        assert!(parse("0.1.0", "kein json").is_err());
    }
}
