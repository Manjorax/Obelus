//! Prüft, ob es eine neuere Version von Obelus gibt.
//!
//! Es wird nur die öffentliche Release-Angabe von GitHub abgefragt (`/releases/latest`). Dabei gehen
//! keine Dateien, Inhalte oder Nutzerdaten raus, und es wird nichts installiert: Der Hinweis
//! führt zur Download-Seite.
use crate::{Cancel, Error, Result};
use crate::lang::tr;
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const RELEASES_URL: &str = "https://api.github.com/repos/Manjorax/Obelus/releases?per_page=30";
pub const LATEST_URL: &str = "https://api.github.com/repos/Manjorax/Obelus/releases/latest";
/// Nur Adressen dieses Projekts dürfen aus der App heraus im Browser geöffnet werden.
pub const PAGE_PREFIX: &str = "https://github.com/Manjorax/Obelus/";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Update {
    pub current: String,
    pub latest: String,
    pub newer: bool,
    pub page: String,
    /// Direkter Download des Installers samt Prüfsumme, falls das Release beides enthält.
    pub installer: Option<(String, String)>,
    /// „Was ist neu“: Release-Notes aller Versionen nach der installierten, neueste zuerst. Leer, wenn nicht abrufbar.
    pub notes: Vec<(String, String)>,
}

/// Name des Installers im Release; daneben liegt `<Name>.sha256`.
pub const INSTALLER_NAME: &str = "Obelus-Setup.exe";
/// Obergrenze für den Download, damit eine falsche Antwort nicht die Platte füllt.
const MAX_INSTALLER: u64 = 400 * 1024 * 1024;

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
    let page = json["html_url"].as_str().filter(|u| u.starts_with(PAGE_PREFIX)).unwrap_or("https://github.com/Manjorax/Obelus/releases/latest");
    let asset = |name: &str| {
        json["assets"].as_array()?.iter().find(|a| a["name"].as_str() == Some(name)).and_then(|a| a["browser_download_url"].as_str()).filter(|u| u.starts_with(PAGE_PREFIX)).map(str::to_string)
    };
    let installer = asset(INSTALLER_NAME).zip(asset(&format!("{INSTALLER_NAME}.sha256")));
    Ok(Update { current: current.into(), latest: tag.trim_start_matches(['v', 'V']).into(), newer: is_newer(current, tag), page: page.into(), installer, notes: Vec::new() })
}

const HEADING_EN: &str = "## English";
const HEADING_DE: &str = "## Deutsch";

/// Neuere Release-Notes enthalten beide Sprachen unter den festen Überschriften „## English“ und „## Deutsch“.
/// Gibt den Teil der gewünschten Sprache zurück. Ohne diese Überschriften (ältere Releases) oder bei leerem
/// Teil bleibt der ganze Text.
pub fn pick_language(body: &str, english: bool) -> String {
    let lines: Vec<&str> = body.lines().collect();
    let find = |heading: &str| lines.iter().position(|l| l.trim_end() == heading);
    let (Some(en), Some(de)) = (find(HEADING_EN), find(HEADING_DE)) else { return body.to_string() };
    let part = match (english, en < de) {
        (true, true) => &lines[en + 1..de],
        (true, false) => &lines[en + 1..],
        (false, true) => &lines[de + 1..],
        (false, false) => &lines[de + 1..en],
    };
    let text = part.join("\n");
    if text.trim().is_empty() { body.to_string() } else { text }
}

/// Release-Notes der Versionen, die neuer sind als `current`, aus der Release-Liste von GitHub, in der
/// gewählten Sprache. Die Standardzeile zum Installer und leere Notes werden weggelassen.
pub fn collect_notes(current: &str, list_json: &str, english: bool) -> Vec<(String, String)> {
    let Ok(json) = serde_json::from_str::<serde_json::Value>(list_json) else { return Vec::new() };
    let mut out: Vec<([u64; 3], String, String)> = Vec::new();
    for release in json.as_array().into_iter().flatten() {
        if release["draft"].as_bool() == Some(true) || release["prerelease"].as_bool() == Some(true) {
            continue;
        }
        let Some(tag) = release["tag_name"].as_str() else { continue };
        if !tag.starts_with('v') || !is_newer(current, tag) {
            continue;
        }
        let Some(key) = parts(tag) else { continue };
        let text = pick_language(release["body"].as_str().unwrap_or(""), english);
        let body: Vec<&str> = text
            .lines()
            .filter(|l| !l.starts_with("Windows-Installer (x64)") && !l.starts_with("Windows installer (x64)") && !l.starts_with("Keine neuen Einträge") && !l.starts_with("No new entries") && !l.starts_with("**Full Changelog**") && !l.starts_with("## What's Changed"))
            .collect();
        let body = body.join("\n").trim().to_string();
        if !body.is_empty() {
            out.push((key, tag.trim_start_matches('v').to_string(), body));
        }
    }
    out.sort_by(|a, b| b.0.cmp(&a.0));
    out.into_iter().map(|(_, v, b)| (v, b)).collect()
}

pub fn check(current: &str, url: &str) -> Result<Update> {
    let response = ureq::get(url)
        .set("User-Agent", "Obelus")
        .set("Accept", "application/vnd.github+json")
        .timeout(Duration::from_secs(8))
        .call()
        .map_err(|_| Error::msg(tr("Die Update-Abfrage ist fehlgeschlagen. Bitte prüfen Sie die Internetverbindung.", "The update check failed. Please check your internet connection.")))?;
    let body = response.into_string().map_err(|_| Error::msg("Die Update-Abfrage ist fehlgeschlagen."))?;
    let mut update = parse(current, &body)?;
    // Die Notes sind eine Zugabe: Schlägt die Abfrage fehl, bleibt der Hinweis ohne „Was ist neu“.
    if update.newer && url == LATEST_URL {
        if let Some(list) = ureq::get(RELEASES_URL).set("User-Agent", "Obelus").set("Accept", "application/vnd.github+json").timeout(Duration::from_secs(8)).call().ok().and_then(|r| r.into_string().ok()) {
            update.notes = collect_notes(current, &list, crate::lang::is_english());
        }
    }
    Ok(update)
}

/// Liest die Prüfsumme aus einer `.sha256`-Datei („<hex>  Dateiname“).
pub fn parse_checksum(text: &str) -> Option<String> {
    let word = text.split_whitespace().next()?.to_ascii_lowercase();
    (word.len() == 64 && word.bytes().all(|b| b.is_ascii_hexdigit())).then_some(word)
}

fn fetch(url: &str) -> Result<Box<dyn Read + Send + Sync>> {
    let broken = || Error::msg(tr("Der Download der neuen Version ist fehlgeschlagen. Bitte versuchen Sie es später oder laden Sie sie von der Download-Seite.", "Downloading the new version failed. Please try again later or get it from the download page."));
    Ok(ureq::get(url).set("User-Agent", "Obelus").call().map_err(|_| broken())?.into_reader())
}

/// Lädt den Installer in `dir`, prüft die SHA-256-Summe aus `checksum_url` und gibt den Pfad zurück.
/// Bei abweichender Summe wird nichts behalten.
pub fn download_installer(dir: &Path, url: &str, checksum_url: &str, cancel: &Cancel, progress: &mut dyn FnMut(u8)) -> Result<PathBuf> {
    cancel.check()?;
    let mut text = String::new();
    fetch(checksum_url)?.take(4096).read_to_string(&mut text).map_err(|_| Error::msg(tr("Die Prüfsumme der neuen Version war nicht lesbar.", "The checksum of the new version could not be read.")))?;
    let expected = parse_checksum(&text).ok_or_else(|| Error::msg(tr("Die Prüfsumme der neuen Version war nicht lesbar.", "The checksum of the new version could not be read.")))?;
    std::fs::create_dir_all(dir)?;
    let response = ureq::get(url).set("User-Agent", "Obelus").call().map_err(|_| Error::msg("Der Download der neuen Version ist fehlgeschlagen."))?;
    let total: u64 = response.header("Content-Length").and_then(|v| v.parse().ok()).unwrap_or(0);
    let mut reader = response.into_reader();
    let mut part = tempfile::Builder::new().prefix("obelus-update").suffix(".part").tempfile_in(dir)?;
    let (mut hasher, mut received, mut last) = (Sha256::new(), 0u64, 255u8);
    let mut buf = vec![0u8; 256 * 1024];
    loop {
        cancel.check()?;
        let n = reader.read(&mut buf).map_err(|_| Error::msg("Der Download der neuen Version wurde unterbrochen."))?;
        if n == 0 {
            break;
        }
        received += n as u64;
        if received > MAX_INSTALLER {
            return Err(Error::msg(tr("Der Download der neuen Version ist größer als erwartet.", "The download of the new version is larger than expected.")));
        }
        hasher.update(&buf[..n]);
        part.write_all(&buf[..n])?;
        if total > 0 {
            let percent = (received * 100 / total).min(100) as u8;
            if percent != last {
                progress(percent);
                last = percent;
            }
        }
    }
    let digest: String = hasher.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if received == 0 || digest != expected {
        return Err(Error::msg(tr("Die Prüfsumme der neuen Version stimmt nicht. Der Download wurde verworfen.", "The checksum of the new version does not match. The download was discarded.")));
    }
    let target = dir.join(INSTALLER_NAME);
    part.persist(&target).map_err(|e| Error::msg(format!("Installer nicht speicherbar: {e}")))?;
    Ok(target)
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
        let body = r#"{"tag_name":"v0.2.0","html_url":"https://github.com/Manjorax/Obelus/releases/tag/v0.2.0"}"#;
        let u = parse("0.1.0", body).unwrap();
        assert!(u.newer && u.latest == "0.2.0" && u.page.ends_with("v0.2.0"));
        let foreign = r#"{"tag_name":"v0.2.0","html_url":"https://example.org/x"}"#;
        assert!(parse("0.1.0", foreign).unwrap().page.starts_with(PAGE_PREFIX));
        assert!(parse("0.1.0", "{}").is_err());
        assert!(parse("0.1.0", "kein json").is_err());
    }

    fn serve(routes: Vec<(&'static str, Vec<u8>)>) -> String {
        use std::net::{Ipv4Addr, TcpListener};
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for _ in 0..routes.len() {
                if let Ok((mut stream, _)) = listener.accept() {
                    let mut request = [0u8; 2048];
                    let n = stream.read(&mut request).unwrap_or(0);
                    let head = String::from_utf8_lossy(&request[..n]).to_string();
                    let body = routes.iter().find(|(p, _)| head.starts_with(&format!("GET {p} "))).map(|(_, b)| b.clone()).unwrap_or_default();
                    let _ = write!(stream, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                    let _ = stream.write_all(&body);
                }
            }
        });
        format!("http://127.0.0.1:{port}")
    }

    fn hex(data: &[u8]) -> String {
        Sha256::digest(data).iter().map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn download_is_verified() {
        let data: Vec<u8> = (0..300_000u32).map(|i| (i % 251) as u8).collect();
        let base = serve(vec![("/a.exe", data.clone()), ("/a.sha256", format!("{}  Obelus-Setup.exe\n", hex(&data)).into_bytes())]);
        let dir = tempfile::tempdir().unwrap();
        let mut last = 0;
        let path = download_installer(dir.path(), &format!("{base}/a.exe"), &format!("{base}/a.sha256"), &Cancel::default(), &mut |p| last = p).unwrap();
        assert_eq!(std::fs::read(path).unwrap(), data);
        assert_eq!(last, 100);
    }

    #[test]
    fn wrong_checksum_keeps_nothing() {
        let data = vec![7u8; 5000];
        let base = serve(vec![("/a.exe", data), ("/a.sha256", format!("{}\n", "0".repeat(64)).into_bytes())]);
        let dir = tempfile::tempdir().unwrap();
        assert!(download_installer(dir.path(), &format!("{base}/a.exe"), &format!("{base}/a.sha256"), &Cancel::default(), &mut |_| {}).is_err());
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    }

    #[test]
    fn checksum_file_and_assets() {
        assert_eq!(parse_checksum(&format!("{}  x.exe\n", "AB".repeat(32))), Some("ab".repeat(32)));
        assert_eq!(parse_checksum("zu kurz"), None);
        let body = r#"{"tag_name":"v0.3.0","assets":[
            {"name":"Obelus-Setup.exe","browser_download_url":"https://github.com/Manjorax/Obelus/releases/download/v0.3.0/Obelus-Setup.exe"},
            {"name":"Obelus-Setup.exe.sha256","browser_download_url":"https://github.com/Manjorax/Obelus/releases/download/v0.3.0/Obelus-Setup.exe.sha256"}]}"#;
        assert!(parse("0.1.0", body).unwrap().installer.is_some());
        let only_exe = r#"{"tag_name":"v0.3.0","assets":[{"name":"Obelus-Setup.exe","browser_download_url":"https://github.com/Manjorax/Obelus/releases/download/v0.3.0/Obelus-Setup.exe"}]}"#;
        assert!(parse("0.1.0", only_exe).unwrap().installer.is_none());
        let foreign = r#"{"tag_name":"v0.3.0","assets":[{"name":"Obelus-Setup.exe","browser_download_url":"https://evil.example/Obelus-Setup.exe"},{"name":"Obelus-Setup.exe.sha256","browser_download_url":"https://evil.example/x"}]}"#;
        assert!(parse("0.1.0", foreign).unwrap().installer.is_none());
    }

    #[test]
    fn notes_cover_skipped_versions() {
        let list = r####"[
          {"tag_name":"v0.1.4","body":"### Added\n- Neu 4\n\nWindows-Installer (x64). Alles.","prerelease":false},
          {"tag_name":"v0.1.3","body":"Keine neuen Einträge im Änderungsprotokoll.\n\nWindows-Installer (x64). Alles.","prerelease":false},
          {"tag_name":"v0.1.2","body":"### Changed\n- Neu 2","prerelease":false},
          {"tag_name":"v0.1.1","body":"### Fixed\n- Alt 1","prerelease":false},
          {"tag_name":"hand-model-1","body":"x","prerelease":true}]"####;
        let notes = collect_notes("0.1.1", list, false);
        assert_eq!(notes.len(), 2);
        assert_eq!(notes[0].0, "0.1.4");
        assert_eq!(notes[0].1, "### Added\n- Neu 4");
        assert_eq!(notes[1].0, "0.1.2");
        assert!(collect_notes("0.1.4", list, false).is_empty());
        assert!(collect_notes("0.1.1", "kein json", false).is_empty());
    }

    #[test]
    fn notes_follow_the_interface_language() {
        let both = "## English\n\n### Added\n- New\n\nWindows installer (x64). All.\n\n## Deutsch\n\n### Added\n- Neu\n\nWindows-Installer (x64). Alles.";
        assert_eq!(pick_language(both, true).trim(), "### Added\n- New\n\nWindows installer (x64). All.");
        assert_eq!(pick_language(both, false).trim(), "### Added\n- Neu\n\nWindows-Installer (x64). Alles.");
        // Ohne Sprachüberschriften, mit nur einer oder mit leerem Teil bleibt der ganze Text.
        assert_eq!(pick_language("### Added\n- Alt", true), "### Added\n- Alt");
        assert_eq!(pick_language("## English\n\nx", false), "## English\n\nx");
        assert_eq!(pick_language("## English\n\n## Deutsch\n\ny", true), "## English\n\n## Deutsch\n\ny");
        let json = serde_json::json!([
            {"tag_name":"v0.2.0","body":both,"prerelease":false},
            {"tag_name":"v0.1.9","body":"## English\n\nNo new entries in the changelog.\n\nWindows installer (x64). All.\n\n## Deutsch\n\nKeine neuen Einträge im Änderungsprotokoll.\n\nWindows-Installer (x64). Alles.","prerelease":false},
            {"tag_name":"v0.1.8","body":"### Changed\n- Alt ohne Sprachtrennung","prerelease":false}
        ]).to_string();
        let en = collect_notes("0.1.7", &json, true);
        assert_eq!(en.iter().map(|n| n.0.as_str()).collect::<Vec<_>>(), ["0.2.0", "0.1.8"]);
        assert_eq!(en[0].1, "### Added\n- New");
        assert_eq!(en[1].1, "### Changed\n- Alt ohne Sprachtrennung");
        let de = collect_notes("0.1.7", &json, false);
        assert_eq!(de[0].1, "### Added\n- Neu");
    }
}
