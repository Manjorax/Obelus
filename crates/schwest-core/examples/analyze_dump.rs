//! Zeigt Funde und Markierungen einer PDF (nur Regeln): analyze_dump DATEI.pdf --ocr ORDNER --ort LIB --pdfium ORDNER
use schwest_core::llm::{Detector, Finding, OpenAiEndpoint};
use schwest_core::ocr::Ocr;
use schwest_core::{pages, redact, Cancel, Result};
use std::path::PathBuf;
struct Nothing;
impl Detector for Nothing {
    fn detect(&self, _: &str) -> Result<Vec<Finding>> {
        Ok(vec![])
    }
}
fn main() {
    let mut args = std::env::args().skip(1);
    let file = PathBuf::from(args.next().expect("PDF fehlt"));
    let (mut o, mut l, mut p, mut url) = (None, None, None, None::<String>);
    while let Some(a) = args.next() {
        let v = PathBuf::from(args.next().unwrap());
        match a.as_str() { "--ocr" => o = Some(v), "--ort" => l = Some(v), "--pdfium" => p = Some(v), "--model-url" => url = Some(v.to_string_lossy().to_string()), _ => panic!() }
    }
    let pdfium = pages::load_pdfium(p.as_deref()).unwrap();
    let ocr = Ocr::load(&o.unwrap(), &l.unwrap()).unwrap();
    let det: Box<dyn Detector> = match url { Some(u) => Box::new(OpenAiEndpoint::new(&u, "gemma", "", true).unwrap()), None => Box::new(Nothing) };
    let a = redact::analyze(&pdfium, &ocr, det.as_ref(), &file, &[], &Cancel::default(), &mut |_, _, _| {}).unwrap();
    for m in &a.marks { println!("MARK {:?} {:?} [{:.0} {:.0} {:.0} {:.0}]", m.kind, m.text, m.left, m.top, m.right, m.bottom); }
    for t in &a.attention { println!("ATT {} [{:.0} {:.0} {:.0} {:.0}]", t.kind, t.left, t.top, t.right, t.bottom); }
}
