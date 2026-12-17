// Kein Konsolenfenster unter Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use obelus_core::lang::tr;
use obelus_core::marks::{Mark, Pseudonyms};
use obelus_core::ocr::Ocr;
use obelus_core::redact::{self, Analysis, Attention, Mode, Options, PageInfo, Stage, Word};
use obelus_core::{pages, runtime, Cancel, Error};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::io::Write;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_dialog::DialogExt;

/// Geteilter Zustand der App.
#[derive(Default)]
struct Shared {
    cancel: Arc<Cancel>,
    busy: Mutex<bool>,
    analyses: Arc<Mutex<HashMap<String, Analysis>>>,
    pseudonyms: Arc<Mutex<Pseudonyms>>,
    ocr: Mutex<Option<Arc<Ocr>>>,
}

#[derive(Serialize)]
struct FileInfo {
    path: String,
    name: String,
    size: u64,
    pages: u32,
}

#[derive(Deserialize)]
struct Job {
    files: Vec<String>,
    out_dir: String,
    terms: Vec<String>,
    searchable: bool,
    mode: Mode,
    #[serde(default)]
    keep_name: bool,
    /// true: erst prüfen, dann speichern. false: direkt speichern.
    review: bool,
}

#[derive(Serialize)]
struct Review {
    pages: Vec<PageInfo>,
    marks: Vec<Mark>,
    words: Vec<Word>,
    attention: Vec<Attention>,
    unmatched: usize,
    blank_pages: usize,
    warnings: Vec<redact::Warning>,
}

/// Protokolldatei `%LOCALAPPDATA%\Obelus\Protokoll\obelus.log`. Enthält nur Programmschritte und
/// Fehlermeldungen, keine Dateinamen, Pfade der Nutzerdateien oder Inhalte.
fn log_dir() -> PathBuf {
    runtime::model_directory().parent().map(|p| p.join("Protokoll")).unwrap_or_else(|| std::env::temp_dir().join("Obelus"))
}

fn log(line: &str) {
    let dir = log_dir();
    let _ = std::fs::create_dir_all(&dir);
    let file = dir.join("obelus.log");
    // Bei über 512 KB wird die alte Datei ersetzt, damit das Protokoll klein bleibt.
    if file.metadata().map(|m| m.len() > 512 * 1024).unwrap_or(false) {
        let _ = std::fs::rename(&file, dir.join("obelus.alt.log"));
    }
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(file) {
        let _ = writeln!(f, "[{secs}] {line}");
    }
}

/// Textform eines abgefangenen Absturzes.
fn panic_text(payload: &(dyn std::any::Any + Send)) -> String {
    payload.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| payload.downcast_ref::<String>().cloned()).unwrap_or_else(|| "unbekannter Fehler".into())
}

/// Führt Arbeit aus, die abstürzen könnte (Texterkennung, PDF-Bibliothek), und macht aus einem Absturz eine Fehlermeldung.
fn guarded<T>(step: &str, work: impl FnOnce() -> Result<T, Error>) -> Result<T, Error> {
    log(&format!("Schritt: {step}"));
    match catch_unwind(AssertUnwindSafe(work)) {
        Ok(Ok(v)) => Ok(v),
        Ok(Err(e)) => {
            log(&format!("Fehler bei „{step}“: {e}"));
            Err(e)
        }
        Err(p) => {
            let text = panic_text(p.as_ref());
            log(&format!("Absturz bei „{step}“: {text}"));
            Err(Error::msg(if obelus_core::lang::is_english() {
                format!("Unexpected error in \"{step}\": {text}. Details are in the log (Obelus → \"Open log\").")
            } else {
                format!("Unerwarteter Fehler bei „{step}“: {text}. Details stehen im Protokoll (Obelus → „Protokoll öffnen“).")
            }))
        }
    }
}

/// Fragt die neueste veröffentlichte Version ab. Gibt nur Versionsangaben zurück.
#[tauri::command]
async fn check_update() -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(|| {
        log("Update-Abfrage");
        let u = guarded("Update prüfen", || obelus_core::update::check(env!("CARGO_PKG_VERSION"), obelus_core::update::LATEST_URL))?;
        Ok(json!({"current": u.current, "latest": u.latest, "newer": u.newer, "page": u.page, "installer": u.installer.as_ref().map(|i| i.0.clone()), "checksum": u.installer.as_ref().map(|i| i.1.clone()), "notes": u.notes.iter().map(|(v, b)| json!({"version": v, "body": b})).collect::<Vec<_>>()}))
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e: Error| e.to_string())
}

/// Lädt den neuen Installer (nur von diesem Projekt auf GitHub), prüft die SHA-256-Summe,
/// startet ihn und beendet Obelus, damit der Installer die Dateien ersetzen kann.
#[tauri::command]
async fn install_update(app: AppHandle, state: State<'_, Shared>, installer: String, checksum: String) -> Result<(), String> {
    let prefix = obelus_core::update::PAGE_PREFIX;
    if !installer.starts_with(prefix) || !checksum.starts_with(prefix) || !installer.ends_with(obelus_core::update::INSTALLER_NAME) {
        return Err(tr("Diese Adresse darf nicht geladen werden.", "This address may not be downloaded from.").into());
    }
    if *state.busy.lock().map_err(|_| tr("Interner Fehler.", "Internal error."))? {
        return Err(tr("Es läuft gerade ein Auftrag. Bitte warten Sie, bis er fertig ist.", "A job is running. Please wait until it has finished.").into());
    }
    let handle = app.clone();
    let path = tauri::async_runtime::spawn_blocking(move || {
        log("Update wird geladen");
        let dir = std::env::temp_dir().join("Obelus-Update");
        guarded("Update laden", || {
            obelus_core::update::download_installer(&dir, &installer, &checksum, &Cancel::default(), &mut |percent| emit(&handle, json!({"kind": "update_progress", "percent": percent})))
        })
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())?;
    log("Update geladen und geprüft, Installer wird gestartet");
    std::process::Command::new(&path).spawn().map_err(|e| format!("{} {e}", tr("Der Installer ließ sich nicht starten:", "The installer could not be started:")))?;
    app.exit(0);
    Ok(())
}

/// Öffnet eine Seite dieses Projekts im Browser (andere Adressen werden abgelehnt).
#[tauri::command]
fn open_release_page(url: String) -> Result<(), String> {
    if !url.starts_with(obelus_core::update::PAGE_PREFIX) {
        return Err(tr("Diese Adresse darf nicht geöffnet werden.", "This address may not be opened.").into());
    }
    let (program, args): (&str, Vec<&str>) = if cfg!(windows) { ("explorer", vec![&url]) } else if cfg!(target_os = "macos") { ("open", vec![&url]) } else { ("xdg-open", vec![&url]) };
    std::process::Command::new(program).args(args).spawn().map(|_| ()).map_err(|e| format!("{} {e}", tr("Öffnen fehlgeschlagen:", "Opening failed:")))
}

#[tauri::command]
fn open_log() -> Result<(), String> {
    let dir = log_dir();
    let _ = std::fs::create_dir_all(&dir);
    open_path(dir.to_string_lossy().into_owned())
}

fn resources(app: &AppHandle) -> PathBuf {
    if let Some(dir) = std::env::var_os("OBELUS_RESOURCES") {
        return dir.into();
    }
    app.path().resource_dir().unwrap_or_default().join("resources")
}

fn emit(app: &AppHandle, payload: serde_json::Value) {
    let _ = app.emit("job", payload);
}

fn pdfium(app: &AppHandle) -> Result<&'static obelus_core::Pdfium, Error> {
    pages::shared_pdfium(Some(&resources(app)))
}

fn ocr(app: &AppHandle, shared: &Shared) -> Result<Arc<Ocr>, Error> {
    let mut slot = shared.ocr.lock().map_err(|_| Error::msg(tr("Interner Fehler.", "Internal error.")))?;
    if let Some(o) = slot.as_ref() {
        return Ok(o.clone());
    }
    let res = resources(app);
    let lib = res.join(if cfg!(windows) { "onnxruntime.dll" } else { "libonnxruntime.so" });
    let loaded = Arc::new(Ocr::load(&res.join("ocr"), &lib)?);
    *slot = Some(loaded.clone());
    Ok(loaded)
}

/// Dateien aus Pfaden: PDFs direkt, Ordner mit ihren PDFs (ohne Unterordner).
fn collect_pdfs(paths: &[PathBuf]) -> Vec<PathBuf> {
    let is_pdf = |p: &Path| p.is_file() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf"));
    let mut out = Vec::new();
    for p in paths {
        if p.is_dir() {
            let mut inner: Vec<PathBuf> = std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.path()).filter(|q| is_pdf(q)).collect();
            inner.sort();
            out.extend(inner);
        } else if is_pdf(p) {
            out.push(p.clone());
        }
    }
    out
}

fn describe(app: &AppHandle, paths: Vec<PathBuf>) -> Vec<FileInfo> {
    let pdfium = pdfium(app).ok();
    collect_pdfs(&paths)
        .into_iter()
        .map(|p| {
            let pages = pdfium.and_then(|pd| pages::open(pd, &p).ok().map(|d| d.pages().len() as u32)).unwrap_or(0);
            FileInfo {
                name: p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
                size: p.metadata().map(|m| m.len()).unwrap_or(0),
                path: p.to_string_lossy().into_owned(),
                pages,
            }
        })
        .collect()
}

/// Stellt die Sprache der Meldungen und Platzhalter um ("de" oder "en").
#[tauri::command]
fn set_language(code: String) {
    obelus_core::lang::set(&code);
}

#[tauri::command]
fn default_output_dir() -> String {
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(PathBuf::from).unwrap_or_default();
    home.join("Obelus-Export").to_string_lossy().into_owned()
}

#[tauri::command]
async fn pick_pdfs(app: AppHandle) -> Vec<FileInfo> {
    let picked = app.dialog().file().add_filter(tr("PDF-Dateien", "PDF files"), &["pdf"]).blocking_pick_files().unwrap_or_default();
    describe(&app, picked.into_iter().filter_map(|p| p.into_path().ok()).collect())
}

#[tauri::command]
async fn pick_folder_pdfs(app: AppHandle) -> Vec<FileInfo> {
    let folder = app.dialog().file().blocking_pick_folder().and_then(|p| p.into_path().ok());
    describe(&app, folder.into_iter().collect())
}

#[tauri::command]
async fn pick_output_dir(app: AppHandle) -> Option<String> {
    app.dialog().file().blocking_pick_folder().and_then(|p| p.into_path().ok()).map(|p| p.to_string_lossy().into_owned())
}

#[tauri::command]
async fn inspect_paths(app: AppHandle, paths: Vec<String>) -> Vec<FileInfo> {
    describe(&app, paths.into_iter().map(PathBuf::from).collect())
}

#[tauri::command]
fn open_path(path: String) -> Result<(), String> {
    let p = PathBuf::from(&path);
    if !p.exists() {
        return Err(tr("Die Datei wurde nicht gefunden.", "The file was not found.").into());
    }
    let program = if cfg!(windows) { "explorer" } else if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
    std::process::Command::new(program).arg(&p).spawn().map(|_| ()).map_err(|e| format!("{} {e}", tr("Öffnen fehlgeschlagen:", "Opening failed:")))
}

/// Ob das Modell geladen werden muss und ob dafür noch die Zustimmung zu den Gemma-Bedingungen fehlt.
#[tauri::command]
fn model_status() -> serde_json::Value {
    let dir = runtime::model_directory();
    json!({"present": runtime::model_present(&dir), "needs_terms": runtime::require_terms(&dir).is_err(), "terms_url": runtime::TERMS_URL})
}

#[tauri::command]
fn accept_model_terms() -> Result<(), String> {
    runtime::accept_terms(&runtime::model_directory()).map_err(|e| e.to_string())
}

#[tauri::command]
fn cancel_job(state: State<Shared>) {
    state.cancel.cancel();
}

fn run_job(app: &AppHandle, shared: &Shared, job: Job) -> Result<(), Error> {
    let res = resources(app);
    let out_dir = PathBuf::from(&job.out_dir);
    let cancel = shared.cancel.clone();
    let status = |text: String| emit(app, json!({"kind": "status", "text": text}));

    status(tr("Texterkennung wird geladen …", "Loading text recognition …").into());
    let ocr = guarded("Texterkennung laden", || ocr(app, shared))?;
    let pdfium = guarded("PDF-Bibliothek laden", || pdfium(app))?;
    runtime::require_terms(&runtime::model_directory())?;
    let model = guarded("Sprachmodell prüfen oder laden", || {
        runtime::ensure_model(&runtime::model_directory(), runtime::MODEL_URL, runtime::MODEL_SIZE, runtime::MODEL_SHA256, &cancel, &mut |p| {
            status(format!("{} · {p} %", tr("Sprachmodell wird einmalig heruntergeladen", "Downloading the language model (one time only)")))
        })
    })?;
    status(tr("Erkennung wird gestartet …", "Starting recognition …").into());
    let server = res.join("llama_runtime").join(if cfg!(windows) { "llama-server.exe" } else { "llama-server" });
    let gemma = guarded("Sprachmodell starten", || runtime::start(&server, &model, &cancel))?;

    *shared.pseudonyms.lock().map_err(|_| Error::msg(tr("Interner Fehler.", "Internal error.")))? = Pseudonyms::default();
    let options = Options { extra_terms: job.terms.clone(), searchable: job.searchable, mode: job.mode, keep_name: job.keep_name };
    for file in &job.files {
        cancel.check()?;
        let progress = &mut |stage: Stage, page: usize, total: usize| match stage {
            Stage::Detect => emit(app, json!({"kind": "page", "path": file, "page": page, "total": total})),
            Stage::Write => emit(app, json!({"kind": "writing", "path": file, "page": page, "total": total})),
            Stage::Searchable => status(if obelus_core::lang::is_english() { format!("Making page {page} of {total} searchable …") } else { format!("Seite {page} von {total} wird durchsuchbar gemacht …") }),
        };
        let analysis = match guarded("Datei analysieren", || redact::analyze(pdfium, &ocr, &gemma.endpoint, Path::new(file), &job.terms, &cancel, progress)) {
            Ok(a) => a,
            Err(Error::Cancelled) => return Err(Error::Cancelled),
            Err(e) => {
                emit(app, json!({"kind": "error", "path": file, "message": e.to_string()}));
                continue;
            }
        };
        let summary = json!({"path": file, "areas": analysis.marks.len(), "unmatched": analysis.unmatched, "model_failed": analysis.model_failed, "blank_pages": analysis.blank_pages, "attention": analysis.attention.len(), "warnings": analysis.warnings()});
        if job.review {
            shared.analyses.lock().map_err(|_| Error::msg(tr("Interner Fehler.", "Internal error.")))?.insert(file.clone(), analysis);
            let mut event = summary;
            event["kind"] = json!("analyzed");
            emit(app, event);
            continue;
        }
        let exported = {
            let mut pseudonyms = shared.pseudonyms.lock().map_err(|_| Error::msg(tr("Interner Fehler.", "Internal error.")))?;
            guarded("Datei schreiben", || redact::export(pdfium, &ocr, Path::new(file), &out_dir, &analysis.marks, &options, &mut pseudonyms, &cancel, progress))
        };
        match exported {
            Ok(o) => {
                let mut event = summary;
                event["kind"] = json!("ok");
                event["output"] = json!(o.output);
                emit(app, event);
            }
            Err(Error::Cancelled) => return Err(Error::Cancelled),
            Err(e) => emit(app, json!({"kind": "error", "path": file, "message": e.to_string()})),
        }
    }
    Ok(())
}

#[tauri::command]
fn start_job(app: AppHandle, state: State<Shared>, job: Job) -> Result<(), String> {
    std::fs::create_dir_all(&job.out_dir).map_err(|e| format!("Der Speicherort ist nicht nutzbar: {e}"))?;
    {
        let mut busy = state.busy.lock().map_err(|_| tr("Interner Fehler.", "Internal error."))?;
        if *busy {
            return Err(tr("Es läuft bereits ein Auftrag.", "A job is already running.").into());
        }
        *busy = true;
    }
    state.cancel.reset();
    std::thread::spawn(move || {
        let shared = app.state::<Shared>();
        log("Auftrag gestartet");
        let result = catch_unwind(AssertUnwindSafe(|| run_job(&app, &shared, job))).unwrap_or_else(|p| {
            let text = panic_text(p.as_ref());
            log(&format!("Absturz im Auftrag: {text}"));
            Err(Error::msg(if obelus_core::lang::is_english() { format!("Unexpected error: {text}. Details are in the log.") } else { format!("Unerwarteter Fehler: {text}. Details stehen im Protokoll.") }))
        });
        if let Err(e) = &result {
            log(&format!("Auftrag beendet mit Fehler: {e}"));
        }
        match result {
            Ok(()) => emit(&app, json!({"kind": "done"})),
            Err(Error::Cancelled) => emit(&app, json!({"kind": "cancelled"})),
            Err(e) => emit(&app, json!({"kind": "blocked", "message": e.to_string()})),
        }
        let finished = shared.busy.lock().map(|mut busy| *busy = false);
        drop(finished);
    });
    Ok(())
}

/// Daten für die Prüfansicht einer analysierten Datei.
#[tauri::command]
fn get_review(state: State<Shared>, path: String) -> Result<Review, String> {
    let map = state.analyses.lock().map_err(|_| tr("Interner Fehler.", "Internal error."))?;
    let a = map.get(&path).ok_or(tr("Diese Datei wurde noch nicht geprüft. Bitte zuerst schwärzen starten.", "This file has not been analyzed yet. Please start redaction first."))?;
    Ok(Review { pages: a.pages.clone(), marks: a.marks.clone(), words: a.words.clone(), attention: a.attention.clone(), unmatched: a.unmatched, blank_pages: a.blank_pages, warnings: a.warnings() })
}

#[tauri::command]
async fn preview_page(app: AppHandle, path: String, page: usize, width: u32) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        guarded("Vorschau", || {
            let pdfium = pdfium(&app)?;
            redact::preview_data_url(pdfium, Path::new(&path), page, width.clamp(300, 1800))
        })
        .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Sucht einen Begriff im erkannten Text und liefert zusätzliche Stellen.
#[tauri::command]
fn search_marks(state: State<Shared>, path: String, term: String, first_id: u32) -> Result<Vec<Mark>, String> {
    let map = state.analyses.lock().map_err(|_| tr("Interner Fehler.", "Internal error."))?;
    let a = map.get(&path).ok_or(tr("Diese Datei wurde noch nicht geprüft.", "This file has not been analyzed yet."))?;
    Ok(redact::find_text(a, &term, first_id))
}

#[derive(Deserialize)]
struct ExportRequest {
    path: String,
    out_dir: String,
    marks: Vec<Mark>,
    searchable: bool,
    mode: Mode,
    #[serde(default)]
    keep_name: bool,
}

#[derive(Serialize)]
struct Exported {
    output: String,
    areas: usize,
}

/// Erzeugt die Ausgabe-PDF aus den (geprüften) Stellen.
#[tauri::command]
async fn export_file(app: AppHandle, request: ExportRequest) -> Result<Exported, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let shared = app.state::<Shared>();
        let out_dir = PathBuf::from(&request.out_dir);
        std::fs::create_dir_all(&out_dir).map_err(|e| format!("Der Speicherort ist nicht nutzbar: {e}"))?;
        let o = guarded("Datei speichern", || {
            let ocr = ocr(&app, &shared)?;
            let pdfium = pdfium(&app)?;
            let options = Options { extra_terms: vec![], searchable: request.searchable, mode: request.mode, keep_name: request.keep_name };
            let mut pseudonyms = shared.pseudonyms.lock().map_err(|_| Error::msg(tr("Interner Fehler.", "Internal error.")))?;
            redact::export(pdfium, &ocr, Path::new(&request.path), &out_dir, &request.marks, &options, &mut pseudonyms, &Cancel::default(), &mut |_, _, _| {})
        })
        .map_err(|e| e.to_string())?;
        Ok(Exported { output: o.output.to_string_lossy().into_owned(), areas: o.areas })
    })
    .await
    .map_err(|e| e.to_string())?
}

fn main() {
    // Jeder Absturz, auch in Hintergrundthreads, landet mit Ort und Aufrufliste im Protokoll.
    std::panic::set_hook(Box::new(|info| {
        log(&format!("PANIK: {info}\n{}", std::backtrace::Backtrace::force_capture()));
    }));
    match runtime::init_data_directory() {
        runtime::Migration::Nothing => {}
        runtime::Migration::Renamed => log("Datenordner des früheren Namens (Schwest) nach Obelus umbenannt"),
        runtime::Migration::Merged { old_removed } => log(&format!("Datenordner des früheren Namens (Schwest) übernommen, alter Ordner entfernt: {old_removed}")),
        runtime::Migration::Failed(text) => log(&format!("Datenordner des früheren Namens konnte nicht übernommen werden, der alte Ordner wird weiter verwendet. {text}")),
    }
    log(&format!("Start, Version {}, {}", env!("CARGO_PKG_VERSION"), std::env::consts::OS));
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Shared::default())
        .invoke_handler(tauri::generate_handler![
            set_language, default_output_dir, pick_pdfs, pick_folder_pdfs, pick_output_dir, inspect_paths, open_path, model_status, accept_model_terms, cancel_job, start_job, open_log, check_update, install_update, open_release_page,
            get_review, preview_page, search_marks, export_file
        ])
        .run(tauri::generate_context!())
        .unwrap_or_else(|e| {
            log(&format!("Start fehlgeschlagen: {e}"));
            std::process::exit(1);
        });
}
