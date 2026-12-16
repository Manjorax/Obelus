//! Ende-zu-Ende-Test mit echtem PDFium. Läuft nur, wenn SCHWEST_PDFIUM_DIR auf den Ordner mit der PDFium-Bibliothek zeigt.
use schwest_core::llm::Detector;
use schwest_core::redact::{redact, Options};
use schwest_core::{ocr::Ocr, pages, Cancel, Result};
use std::path::{Path, PathBuf};

struct Fixed(Vec<String>);
impl Detector for Fixed {
    fn detect(&self, _: &str) -> Result<Vec<String>> {
        Ok(self.0.clone())
    }
}

fn pdfium_dir() -> Option<PathBuf> {
    std::env::var_os("SCHWEST_PDFIUM_DIR").map(PathBuf::from)
}

fn render_output(pdfium: &pdfium_render::prelude::Pdfium, path: &Path) -> pages::Image {
    let doc = pages::open(pdfium, path).unwrap();
    let page = doc.pages().get(0).unwrap();
    pages::render(&page, 1.0).unwrap()
}

// PDFium darf pro Prozess nur einmal gebunden werden, deshalb ein gemeinsamer Test.
#[test]
fn end_to_end() {
    let Some(dir) = pdfium_dir() else { return eprintln!("übersprungen: SCHWEST_PDFIUM_DIR nicht gesetzt") };
    let pdfium = pages::load_pdfium(Some(&dir)).unwrap();
    let out = tempfile::tempdir().unwrap();
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/ids.pdf");
    let outcome = redact(&pdfium, &Ocr::disabled(), &Fixed(vec![]), &source, out.path(), &Options::default(), &Cancel::default(), &mut |_, _, _| {}).unwrap();
    assert!(outcome.areas >= 4, "{outcome:?}");
    assert!(outcome.output.file_name().unwrap().to_string_lossy().ends_with("_geschwaerzt.pdf"));
    let img = render_output(&pdfium, &outcome.output);
    let px = |x: usize, y: usize| img.rgb[(y * img.width as usize + x) * 3];
    for (x, y) in [(111, 51), (55, 121), (144, 168)] {
        assert!(px(x, y) < 30, "({x},{y}) nicht geschwärzt: {}", px(x, y));
    }
    // Der unveränderte Satz darf keine geschwärzte Fläche enthalten (Schriftzeile ohne reines Schwarz auf ganzer Breite).
    let row = (0..img.width as usize).filter(|&x| px(x, 215) < 30).count();
    assert!(row < 120, "Satz wurde mitgeschwärzt");
    // Ausgabe enthält keinen Originaltext mehr.
    let doc = pages::open(&pdfium, &outcome.output).unwrap();
    let text = doc.pages().get(0).unwrap().text().unwrap().all();
    assert!(!text.contains("55019") && !text.contains("beispiel"), "Textebene vorhanden: {text}");

    let out = tempfile::tempdir().unwrap();
    let options = Options { extra_terms: vec!["Satz".into()], searchable: false };
    let o = redact(&pdfium, &Ocr::disabled(), &Fixed(vec!["Dieser".into()]), &source, out.path(), &options, &Cancel::default(), &mut |_, _, _| {}).unwrap();
    let img = render_output(&pdfium, &o.output);
    let dark = (0..img.width as usize).filter(|&x| img.rgb[(215 * img.width as usize + x) * 3] < 30).count();
    assert!(dark > 60, "Zeile 5 sollte teilweise geschwärzt sein: {dark}");
    let cancel = Cancel::default();
    cancel.cancel();
    let err = redact(&pdfium, &Ocr::disabled(), &Fixed(vec![]), &source, out.path(), &Options::default(), &cancel, &mut |_, _, _| {});
    assert!(err.is_err());
    assert_eq!(std::fs::read_dir(out.path()).unwrap().count(), 1, "Abbruch darf keine Reste hinterlassen");

    // Unsichtbare Textebene wird von PDFium gelesen.
    use schwest_core::geom::{Rect, Segment};
    let mut pdf = schwest_core::pdfout::ImagePdf::new(Vec::new()).unwrap();
    let white = vec![255u8; 40 * 20 * 3];
    let seg = Segment { text: "Grüße Welt".into(), rect: Rect { left: 2.0, top: 2.0, right: 38.0, bottom: 12.0 } };
    pdf.add(&white, 40, 20, 40.0, 20.0, &[seg]).unwrap();
    let bytes = pdf.finish().unwrap();
    let file = out.path().join("text.pdf");
    std::fs::write(&file, bytes).unwrap();
    let doc = pages::open(&pdfium, &file).unwrap();
    assert!(doc.pages().get(0).unwrap().text().unwrap().all().contains("Grüße Welt"));

    // Echte OCR, wenn die Modelle vorhanden sind (SCHWEST_OCR_DIR).
    if let Some(models) = std::env::var_os("SCHWEST_OCR_DIR") {
        let lib = std::env::var_os("SCHWEST_ORT_LIB").expect("SCHWEST_ORT_LIB fehlt");
        let ocr = Ocr::load(Path::new(&models), Path::new(&lib)).unwrap();
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/umlaute.pdf");
        let doc = pages::open(&pdfium, &source).unwrap();
        let page = doc.pages().get(0).unwrap();
        let image = pages::render(&page, 3.0).unwrap();
        let rows = ocr.lines(&image, 3.0, &Vec::new()).unwrap();
        let text: Vec<String> = rows.iter().map(|r| r[0].text.clone()).collect();
        eprintln!("OCR: {text:?}");
        let all = text.join("\n");
        for expected in ["Müller", "Köln", "Große Straße", "Düsseldorf", "1984", "beispiel"] {
            assert!(all.contains(expected), "OCR erkennt {expected:?} nicht: {all}");
        }
        // Scan-Pfad: Bild-PDF ohne Textebene wird über OCR geschwärzt.
        let scan = out.path().join("scan.pdf");
        let mut pdf = schwest_core::pdfout::ImagePdf::new(Vec::new()).unwrap();
        pdf.add(&image.rgb, image.width, image.height, 400.0, 200.0, &[]).unwrap();
        std::fs::write(&scan, pdf.finish().unwrap()).unwrap();
        let o = redact(&pdfium, &ocr, &Fixed(vec![]), &scan, out.path(), &Options { extra_terms: vec![], searchable: true }, &Cancel::default(), &mut |_, _, _| {}).unwrap();
        assert!(o.areas >= 2, "{o:?}");
        let doc = pages::open(&pdfium, &o.output).unwrap();
        let text = doc.pages().get(0).unwrap().text().unwrap().all();
        assert!(!text.contains("1984") && !text.contains("beispiel"), "geschwärzter Text noch durchsuchbar: {text}");
        assert!(text.contains("Köln") && text.contains("Straße"), "Suchebene ohne Umlaute: {text}");
    }
}
