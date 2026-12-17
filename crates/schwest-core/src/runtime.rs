//! Integrierte Erkennung: Gemma 3 4B per mitgeliefertem llama.cpp (llama-server).
use crate::llm::OpenAiEndpoint;
use crate::lang::tr;
use crate::{Cancel, Error, Result};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpListener};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

pub const MODEL_FILE: &str = "google_gemma-3-4b-it-Q4_K_M.gguf";
pub const MODEL_URL: &str = "https://huggingface.co/bartowski/google_gemma-3-4b-it-GGUF/resolve/71506238f970075ca85125cd749c28b1b0eee84e/google_gemma-3-4b-it-Q4_K_M.gguf";
pub const MODEL_SIZE: u64 = 2_489_758_112;
pub const MODEL_SHA256: &str = "4996030242583a40aa151ff93f49ed787ac8c25e4120c3ae4588b2e2a7d1ae94";
pub const MODEL_ALIAS: &str = "gemma-3-4b-it";

/// `%LOCALAPPDATA%\Schwest\Modelle`, sonst `~/.cache/Schwest/Modelle`.
pub fn model_directory() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))
        .unwrap_or_else(std::env::temp_dir);
    base.join("Schwest").join("Modelle")
}

const TERMS_MARKER: &str = "gemma-bedingungen-akzeptiert.txt";
pub const TERMS_URL: &str = "https://ai.google.dev/gemma/terms";

/// Liegt das Modell schon vollständig vor?
pub fn model_present(dir: &Path) -> bool {
    dir.join(MODEL_FILE).metadata().map(|m| m.len() == MODEL_SIZE).unwrap_or(false)
}

/// Hat die Person den Gemma-Nutzungsbedingungen zugestimmt?
pub fn terms_accepted(dir: &Path) -> bool {
    dir.join(TERMS_MARKER).is_file()
}

/// Merkt die Zustimmung zu den Gemma-Nutzungsbedingungen (einmalig, lokal).
pub fn accept_terms(dir: &Path) -> Result<()> {
    std::fs::create_dir_all(dir)?;
    std::fs::write(dir.join(TERMS_MARKER), format!("Zustimmung zu {TERMS_URL} und zur Richtlinie zur unzulässigen Nutzung.\n"))?;
    Ok(())
}

/// Stellt sicher, dass vor dem Download des Modells zugestimmt wurde. Ein vorhandenes Modell braucht keine neue Zustimmung.
pub fn require_terms(dir: &Path) -> Result<()> {
    if model_present(dir) || terms_accepted(dir) {
        Ok(())
    } else {
        Err(Error::msg(tr("Vor dem Herunterladen des Sprachmodells müssen die Gemma-Nutzungsbedingungen akzeptiert werden.", "The Gemma terms of use must be accepted before the language model can be downloaded.")))
    }
}

/// Lädt das Modell einmalig herunter und prüft Größe und SHA-256.
pub fn ensure_model(dir: &Path, url: &str, size: u64, sha256: &str, cancel: &Cancel, progress: &mut dyn FnMut(u8)) -> Result<PathBuf> {
    cancel.check()?;
    std::fs::create_dir_all(dir)?;
    let target = dir.join(MODEL_FILE);
    if target.metadata().map(|m| m.len() == size).unwrap_or(false) {
        return Ok(target);
    }
    let broken = || Error::msg(tr("Der Gemma-Download wurde unterbrochen. Prüfe Internetverbindung und Speicherplatz.", "The Gemma download was interrupted. Please check your internet connection and free disk space."));
    let response = ureq::get(url).call().map_err(|_| broken())?;
    let mut reader = response.into_reader();
    let mut part = tempfile::Builder::new().suffix(".part").tempfile_in(dir)?;
    let (mut hasher, mut received, mut last) = (Sha256::new(), 0u64, 255u8);
    let mut buf = vec![0u8; 1 << 20];
    loop {
        cancel.check()?;
        let n = reader.read(&mut buf).map_err(|_| broken())?;
        if n == 0 {
            break;
        }
        received += n as u64;
        if received > size {
            return Err(Error::msg(tr("Der Gemma-Download ist größer als erwartet.", "The Gemma download is larger than expected.")));
        }
        hasher.update(&buf[..n]);
        part.write_all(&buf[..n])?;
        let percent = (received * 100 / size) as u8;
        if percent != last {
            progress(percent);
            last = percent;
        }
    }
    let digest: String = hasher.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if received != size || digest != sha256 {
        return Err(Error::msg(tr("Der Gemma-Download ist unvollständig oder seine Prüfsumme stimmt nicht.", "The Gemma download is incomplete or its checksum does not match.")));
    }
    part.persist(&target).map_err(|e| Error::msg(format!("Modell nicht speicherbar: {e}")))?;
    Ok(target)
}

/// Laufender llama-server. Beendet sich mit dem Wert.
pub struct LocalGemma {
    child: Child,
    pub endpoint: OpenAiEndpoint,
}

impl Drop for LocalGemma {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn healthy(port: u16) -> bool {
    ureq::get(&format!("http://127.0.0.1:{port}/health")).timeout(Duration::from_secs(1)).call().is_ok()
}

fn random_key() -> Result<String> {
    let mut bytes = [0u8; 24];
    std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut bytes))
        .or_else(|_| {
            // Windows: Zufall aus mehreren Zeit- und Adressquellen mischen, ohne zusätzliche Abhängigkeit.
            let mut h = Sha256::new();
            h.update(format!("{:?}{:?}", Instant::now(), std::time::SystemTime::now()).as_bytes());
            h.update(std::process::id().to_le_bytes());
            h.update((&bytes as *const _ as usize).to_le_bytes());
            bytes.copy_from_slice(&h.finalize()[..24]);
            Ok::<(), std::io::Error>(())
        })?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

pub fn start(server: &Path, model: &Path, cancel: &Cancel) -> Result<LocalGemma> {
    if !server.is_file() {
        return Err(Error::msg("Die integrierte llama.cpp-Laufzeit fehlt. Bitte Schwest neu installieren."));
    }
    let port = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?.local_addr()?.port();
    let key = random_key()?;
    let threads = std::thread::available_parallelism().map(|n| n.get().min(8)).unwrap_or(4);
    let mut command = Command::new(server);
    command
        .current_dir(server.parent().unwrap_or(Path::new(".")))
        .args(["--model"]).arg(model)
        .args(["--alias", MODEL_ALIAS, "--host", "127.0.0.1", "--port", &port.to_string()])
        .args(["--ctx-size", "4096", "--parallel", "1", "--threads", &threads.to_string(), "--n-gpu-layers", "0", "--no-webui", "--jinja"])
        .env("LLAMA_API_KEY", &key)
        .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    for (name, _) in std::env::vars() {
        if name.starts_with("LLAMA_ARG_") {
            command.env_remove(name);
        }
    }
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000); // CREATE_NO_WINDOW
    let child = command.spawn().map_err(|_| Error::msg("Die mitgelieferte llama.cpp-Laufzeit konnte nicht gestartet werden."))?;
    let mut gemma = LocalGemma { child, endpoint: OpenAiEndpoint::new(&format!("http://127.0.0.1:{port}/v1"), MODEL_ALIAS, &key, true)? };
    let deadline = Instant::now() + Duration::from_secs(180);
    while Instant::now() < deadline {
        cancel.check()?;
        if let Some(code) = gemma.child.try_wait()? {
            return Err(Error::msg(format!("Die lokale Gemma-Laufzeit konnte nicht starten ({code}).")));
        }
        if healthy(port) {
            return Ok(gemma);
        }
        std::thread::sleep(Duration::from_millis(350));
    }
    Err(Error::msg("Gemma 3 konnte nicht rechtzeitig geladen werden."))
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};
    use std::io::Write;

    fn serve(body: Vec<u8>) -> String {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut request = [0u8; 2048];
                let _ = stream.read(&mut request);
                let _ = write!(stream, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                let _ = stream.write_all(&body);
            }
        });
        format!("http://127.0.0.1:{port}/modell.gguf")
    }

    fn hex(data: &[u8]) -> String {
        Sha256::digest(data).iter().map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn download_needs_consent_unless_model_exists() {
        let dir = tempfile::tempdir().unwrap();
        assert!(!terms_accepted(dir.path()));
        assert!(require_terms(dir.path()).is_err());
        accept_terms(dir.path()).unwrap();
        assert!(terms_accepted(dir.path()) && require_terms(dir.path()).is_ok());
        let other = tempfile::tempdir().unwrap();
        let f = std::fs::File::create(other.path().join(MODEL_FILE)).unwrap();
        f.set_len(MODEL_SIZE).unwrap();
        assert!(model_present(other.path()) && require_terms(other.path()).is_ok());
    }

    #[test]
    fn download_is_verified_cached_and_checked() {
        let data = b"GGUF-Testmodell".to_vec();
        let dir = tempfile::tempdir().unwrap();
        let url = serve(data.clone());
        let mut percents = Vec::new();
        let path = ensure_model(dir.path(), &url, data.len() as u64, &hex(&data), &Cancel::default(), &mut |p| percents.push(p)).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), data);
        assert_eq!(percents.last(), Some(&100));
        // Zweiter Aufruf nutzt die Datei und fragt das Netz nicht mehr.
        ensure_model(dir.path(), "http://127.0.0.1:1/x", data.len() as u64, &hex(&data), &Cancel::default(), &mut |_| {}).unwrap();
        // Falsche Prüfsumme wird abgelehnt, es bleibt keine Datei zurück.
        let other = tempfile::tempdir().unwrap();
        let bad = ensure_model(other.path(), &serve(data.clone()), data.len() as u64, &hex(b"anders"), &Cancel::default(), &mut |_| {});
        assert!(bad.is_err());
        assert_eq!(std::fs::read_dir(other.path()).unwrap().count(), 0);
    }
}
