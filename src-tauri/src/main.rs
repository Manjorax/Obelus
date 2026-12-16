// Kein Konsolenfenster unter Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use schwest_core::{ocr::Ocr, pages, redact, runtime, Cancel, Error};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_dialog::DialogExt;

#[derive(Default)]
struct Shared {
    cancel: Arc<Cancel>,
    busy: Mutex<bool>,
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
}

fn resources(app: &AppHandle) -> PathBuf {
    if let Some(dir) = std::env::var_os("SCHWEST_RESOURCES") {
        return dir.into();
    }
    app.path().resource_dir().unwrap_or_default().join("resources")
}

fn emit(app: &AppHandle, payload: serde_json::Value) {
    let _ = app.emit("job", payload);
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
    let pdfium = pages::load_pdfium(Some(&resources(app))).ok();
    collect_pdfs(&paths)
        .into_iter()
        .map(|p| {
            let pages = pdfium
                .as_ref()
                .and_then(|pd| pages::open(pd, &p).ok().map(|d| d.pages().len() as u32))
                .unwrap_or(0);
            FileInfo {
                name: p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
                size: p.metadata().map(|m| m.len()).unwrap_or(0),
                path: p.to_string_lossy().into_owned(),
                pages,
            }
        })
        .collect()
}

#[tauri::command]
fn default_output_dir() -> String {
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(PathBuf::from).unwrap_or_default();
    home.join("Schwest-Export").to_string_lossy().into_owned()
}

#[tauri::command]
async fn pick_pdfs(app: AppHandle) -> Vec<FileInfo> {
    let picked = app.dialog().file().add_filter("PDF-Dateien", &["pdf"]).blocking_pick_files().unwrap_or_default();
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
        return Err("Die Datei wurde nicht gefunden.".into());
    }
    let (program, args): (&str, Vec<&str>) = if cfg!(windows) { ("explorer", vec![]) } else if cfg!(target_os = "macos") { ("open", vec![]) } else { ("xdg-open", vec![]) };
    // Windows: explorer öffnet Dateien mit dem Standardprogramm.
    std::process::Command::new(program).args(args).arg(&p).spawn().map(|_| ()).map_err(|e| format!("Öffnen fehlgeschlagen: {e}"))
}

#[tauri::command]
fn cancel_job(state: State<Shared>) {
    state.cancel.cancel();
}

fn run_job(app: &AppHandle, job: Job, cancel: &Cancel) -> Result<(), Error> {
    let res = resources(app);
    let out_dir = PathBuf::from(&job.out_dir);
    std::fs::create_dir_all(&out_dir).map_err(|e| Error::msg(format!("Der Speicherort ist nicht nutzbar: {e}")))?;

    emit(app, json!({"kind": "status", "text": "Texterkennung wird geladen …"}));
    let ort_lib = res.join(if cfg!(windows) { "onnxruntime.dll" } else { "libonnxruntime.so" });
    let ocr = Ocr::load(&res.join("ocr"), &ort_lib)?;
    let pdfium = pages::load_pdfium(Some(&res))?;

    let status = |text: String| emit(app, json!({"kind": "status", "text": text}));
    let model = runtime::ensure_model(&runtime::model_directory(), runtime::MODEL_URL, runtime::MODEL_SIZE, runtime::MODEL_SHA256, cancel, &mut |p| {
        status(format!("Sprachmodell wird einmalig heruntergeladen · {p} %"))
    })?;
    status("Erkennung wird gestartet …".into());
    let server = res.join("llama_runtime").join(if cfg!(windows) { "llama-server.exe" } else { "llama-server" });
    let gemma = runtime::start(&server, &model, cancel)?;

    let options = redact::Options { extra_terms: job.terms, searchable: job.searchable };
    for file in &job.files {
        cancel.check()?;
        let path = Path::new(file);
        let result = redact::redact(&pdfium, &ocr, &gemma.endpoint, path, &out_dir, &options, cancel, &mut |stage, page, total| match stage {
            redact::Stage::Detect => emit(app, json!({"kind": "page", "path": file, "page": page, "total": total})),
            redact::Stage::Searchable => status(format!("Seite {page} von {total} wird durchsuchbar gemacht …")),
        });
        match result {
            Ok(o) => emit(app, json!({"kind": "ok", "path": file, "output": o.output, "areas": o.areas, "unmatched": o.unmatched, "blank_pages": o.blank_pages})),
            Err(Error::Cancelled) => return Err(Error::Cancelled),
            Err(e) => emit(app, json!({"kind": "error", "path": file, "message": e.to_string()})),
        }
    }
    Ok(())
}

#[tauri::command]
fn start_job(app: AppHandle, state: State<Shared>, job: Job) -> Result<(), String> {
    {
        let mut busy = state.busy.lock().map_err(|_| "Interner Fehler.")?;
        if *busy {
            return Err("Es läuft bereits ein Auftrag.".into());
        }
        *busy = true;
    }
    let cancel = state.cancel.clone();
    cancel.reset();
    std::thread::spawn(move || {
        let outcome = run_job(&app, job, &cancel);
        match outcome {
            Ok(()) => emit(&app, json!({"kind": "done"})),
            Err(Error::Cancelled) => emit(&app, json!({"kind": "cancelled"})),
            Err(e) => emit(&app, json!({"kind": "blocked", "message": e.to_string()})),
        }
        if let Ok(mut busy) = app.state::<Shared>().busy.lock() {
            *busy = false;
        }
    });
    Ok(())
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Shared::default())
        .invoke_handler(tauri::generate_handler![
            default_output_dir, pick_pdfs, pick_folder_pdfs, pick_output_dir, inspect_paths, open_path, cancel_job, start_job
        ])
        .run(tauri::generate_context!())
        .expect("Schwest konnte nicht gestartet werden");
}
