//! Gibt für jede PDF eines Ordners die OCR-Wörter und die unsicheren Stellen als JSON-Zeilen aus.
//! Grundlage für `scripts/eval/handwriting_eval.py`.
//!
//! cargo run --release -p schwest-core --example scan_dump -- PDF_ORDNER --ocr MODELLORDNER --ort LIBONNXRUNTIME [--pdfium ORDNER]
use schwest_core::geom::Lines;
use schwest_core::ocr::{FlagKind, Ocr};
use schwest_core::pages;
use serde_json::json;
use std::path::PathBuf;

fn main() {
    let mut args = std::env::args().skip(1);
    let dir = PathBuf::from(args.next().expect("PDF-Ordner fehlt"));
    let (mut ocr_dir, mut ort, mut pdfium_dir) = (None, None, None);
    while let Some(a) = args.next() {
        let v = PathBuf::from(args.next().expect("Wert fehlt"));
        match a.as_str() {
            "--ocr" => ocr_dir = Some(v),
            "--ort" => ort = Some(v),
            "--pdfium" => pdfium_dir = Some(v),
            other => panic!("unbekannte Option {other}"),
        }
    }
    let pdfium = pages::load_pdfium(pdfium_dir.as_deref()).expect("PDFium");
    let ocr = Ocr::load(&ocr_dir.expect("--ocr fehlt"), &ort.expect("--ort fehlt")).expect("OCR-Modelle");
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "pdf")).collect();
    files.sort();
    for file in files {
        let doc = pages::open(&pdfium, &file).unwrap();
        let page = doc.pages().get(0).unwrap();
        let scale = pages::scale_for(page.width().value, page.height().value);
        let image = pages::render(&page, scale).unwrap();
        let scan = ocr.scan(&image, scale, &Lines::new()).unwrap();
        let words: Vec<_> = scan.lines.iter().flatten().map(|s| json!({"t": s.text, "r": [s.rect.left, s.rect.top, s.rect.right, s.rect.bottom]})).collect();
        let flags: Vec<_> = scan.flags.iter().map(|f| json!({"k": match f.kind { FlagKind::Unreadable => "unlesbar", FlagKind::Uncertain => "unsicher", FlagKind::Ink => "tinte" }, "s": f.score, "r": [f.rect.left, f.rect.top, f.rect.right, f.rect.bottom]})).collect();
        let lines: Vec<_> = scan.lines.iter().zip(&scan.scores).map(|(l, s)| json!({"t": l.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" "), "s": s, "r": [l.iter().map(|w| w.rect.left).fold(f32::MAX, f32::min), l.iter().map(|w| w.rect.top).fold(f32::MAX, f32::min), l.iter().map(|w| w.rect.right).fold(f32::MIN, f32::max), l.iter().map(|w| w.rect.bottom).fold(f32::MIN, f32::max)]})).collect();
        println!("{}", json!({"file": file.file_stem().unwrap().to_string_lossy(), "words": words, "flags": flags, "lines": lines}));
    }
}
