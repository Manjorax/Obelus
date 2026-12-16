//! Misst Erkennung und Falschtreffer an einem Korpus aus PDFs mit Lösungsdateien.
//!
//! cargo run --release -p schwest-core --example eval -- KORPUS_ORDNER [--pdfium ORDNER]
//!     [--ocr MODELLORDNER --ort LIBONNXRUNTIME] [--model-url URL --model NAME [--key SCHLÜSSEL]] [--only TEIL] [--log-model]
//!
//! Ohne --model-url laufen nur die festen Muster, mit --model-url zusätzlich das Sprachmodell
//! (zum Beispiel ein lokaler llama-server). Mit --ocr werden Seiten zusätzlich per OCR gelesen.
//! Lösungsdatei je PDF: `NAME.json` mit {"pii":[{"kind","text"}],"decoys":["..."]}.
use schwest_core::geom::{Lines, Rect};
use schwest_core::llm::{Detector, Finding, OpenAiEndpoint};
use schwest_core::ocr::Ocr;
use schwest_core::rules::{exact_pattern, find_hits, indexed_text};
use schwest_core::{pages, Cancel, Result};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Deserialize)]
struct Item {
    kind: String,
    text: String,
}
#[derive(Deserialize)]
struct Truth {
    pii: Vec<Item>,
    decoys: Vec<String>,
}

/// Gibt jede Fundstelle des Sprachmodells auf stderr aus (mit --log-model).
struct Logged(Box<dyn Detector>);
impl Detector for Logged {
    fn detect(&self, text: &str) -> Result<Vec<Finding>> {
        let found = self.0.detect(text)?;
        for f in &found {
            eprintln!("MODELL [{:?}] {}", f.kind, f.text);
        }
        Ok(found)
    }
}

struct Nothing;
impl Detector for Nothing {
    fn detect(&self, _: &str) -> Result<Vec<Finding>> {
        Ok(vec![])
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let corpus = PathBuf::from(args.next().expect("Korpusordner fehlt"));
    let (mut pdfium_dir, mut ocr_dir, mut ort_lib, mut url, mut model, mut key, mut only) = (None, None, None, None, None, String::new(), String::new());
    let mut log_model = false;
    while let Some(a) = args.next() {
        if a == "--log-model" {
            log_model = true;
            continue;
        }
        let v = args.next().expect("Wert fehlt");
        match a.as_str() {
            "--pdfium" => pdfium_dir = Some(PathBuf::from(v)),
            "--ocr" => ocr_dir = Some(PathBuf::from(v)),
            "--ort" => ort_lib = Some(PathBuf::from(v)),
            "--model-url" => url = Some(v),
            "--model" => model = Some(v),
            "--key" => key = v,
            "--only" => only = v,
            other => panic!("unbekannte Option {other}"),
        }
    }
    let pdfium = pages::load_pdfium(pdfium_dir.as_deref().or(std::env::var_os("SCHWEST_PDFIUM_DIR").map(PathBuf::from).as_deref())).expect("PDFium");
    let use_ocr = ocr_dir.is_some();
    let ocr = ocr_dir.map(|d| Ocr::load(&d, &ort_lib.clone().expect("--ort fehlt")).expect("OCR-Modelle")).unwrap_or_else(Ocr::disabled);
    let detector: Box<dyn Detector> = match (url, model) {
        (Some(u), Some(m)) => {
            let endpoint: Box<dyn Detector> = Box::new(OpenAiEndpoint::new(&u, &m, &key, true).expect("Endpunkt"));
            if log_model { Box::new(Logged(endpoint)) } else { endpoint }
        }
        _ => Box::new(Nothing),
    };

    let mut files: Vec<PathBuf> = std::fs::read_dir(&corpus).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "pdf")).collect();
    files.sort();
    files.retain(|p| p.to_string_lossy().contains(&only));
    let mut per_kind: BTreeMap<String, (usize, usize, usize)> = BTreeMap::new(); // gefunden, übersehen, nicht auffindbar
    let (mut decoys_total, mut decoys_hit) = (0usize, 0usize);
    let mut problems: Vec<String> = Vec::new();
    for file in &files {
        let Ok(raw) = std::fs::read_to_string(file.with_extension("json")) else { continue };
        let truth: Truth = serde_json::from_str(&raw).unwrap();
        let doc = pages::open(&pdfium, file).unwrap();
        let name = file.file_name().unwrap().to_string_lossy().to_string();
        let mut status = vec![0u8; truth.pii.len()]; // 0 nie gelesen, 1 gefunden, 2 übersehen
        for page in doc.pages().iter() {
            let (w, h) = (page.width().value, page.height().value);
            let scale = pages::scale_for(w, h);
            let native: Lines = pages::native_lines(&page).unwrap();
            let image = if native.is_empty() || use_ocr { Some(pages::render(&page, scale).unwrap()) } else { None };
            let scanned = match &image {
                Some(img) => ocr.lines(img, scale, &native).unwrap(),
                None => vec![],
            };
            if std::env::var_os("SCHWEST_EVAL_DUMP").is_some() {
                for row in &scanned {
                    eprintln!("OCR {name}: {}", row.iter().map(|s| s.text.as_str()).collect::<Vec<_>>().join(" "));
                }
            }
            let all: Lines = native.iter().chain(scanned.iter()).cloned().collect();
            let mut detect = |t: &str| detector.detect(t);
            let mut rects: Vec<Rect> = Vec::new();
            for lines in [&native, &scanned] {
                rects.extend(find_hits(lines, &mut detect, &[], &Cancel::default()).unwrap().hits.into_iter().map(|h| h.rect));
            }
            let index = indexed_text(&all);
            let covered = |lo: usize, hi: usize| -> (bool, bool) {
                let segs: Vec<_> = index.positions.iter().filter(|(s, e, _, _)| *s < hi && *e > lo).collect();
                let hit = segs.iter().filter(|(_, _, r, _)| rects.iter().any(|x| x.left <= r.left + 0.01 && x.right >= r.right - 0.01 && x.top <= r.top + 0.01 && x.bottom >= r.bottom - 0.01)).count();
                (!segs.is_empty() && hit == segs.len(), hit > 0)
            };
            for (i, it) in truth.pii.iter().enumerate() {
                let found: Vec<_> = exact_pattern(&it.text).map(|p| p.find_iter(&index.text).flatten().map(|m| (m.start(), m.end())).collect()).unwrap_or_default();
                if found.is_empty() {
                    continue;
                }
                // Seitenübergreifend: einmal übersehen zählt als übersehen, sonst gefunden.
                let ok = found.iter().all(|(a, b)| covered(*a, *b).0);
                status[i] = if !ok { 2 } else if status[i] == 2 { 2 } else { 1 };
            }
            for d in &truth.decoys {
                let Some(p) = exact_pattern(d) else { continue };
                for m in p.find_iter(&index.text).flatten() {
                    decoys_total += 1;
                    if covered(m.start(), m.end()).1 {
                        decoys_hit += 1;
                        problems.push(format!("{name}: FALSCHTREFFER {d}"));
                    }
                }
            }
        }
        for (it, st) in truth.pii.iter().zip(&status) {
            let entry = per_kind.entry(it.kind.clone()).or_default();
            match st {
                1 => entry.0 += 1,
                2 => {
                    entry.1 += 1;
                    problems.push(format!("{name}: ÜBERSEHEN [{}] {}", it.kind, it.text));
                }
                _ => {
                    entry.2 += 1;
                    problems.push(format!("{name}: NICHT GELESEN [{}] {}", it.kind, it.text));
                }
            }
        }
    }
    println!("Dokumente: {}", files.len());
    println!("{:<10} {:>8} {:>10} {:>12} {:>8}", "Art", "gefunden", "übersehen", "nicht lesbar", "Quote");
    let (mut tf, mut tm) = (0, 0);
    for (k, (f, m, n)) in &per_kind {
        println!("{k:<10} {f:>8} {m:>10} {n:>12} {:>7.1}%", 100.0 * *f as f32 / (f + m + n).max(1) as f32);
        tf += f;
        tm += m + n;
    }
    println!("{:<10} {tf:>8} {tm:>10}", "gesamt");
    println!("Falschtreffer bei Ablenkern: {decoys_hit} von {decoys_total}");
    problems.sort();
    problems.dedup();
    for p in problems.iter().take(80) {
        println!("  {p}");
    }
}
