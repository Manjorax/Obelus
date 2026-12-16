//! Ende-zu-Ende-Tests mit echtem PDFium (und echter OCR, wenn Modelle vorhanden sind).
//! Laufen nur mit SCHWEST_PDFIUM_DIR (Ordner mit der PDFium-Bibliothek); OCR zusätzlich mit
//! SCHWEST_OCR_DIR (Modelle) und SCHWEST_ORT_LIB (ONNX-Runtime-Bibliothek).
use schwest_core::geom::{Rect, Segment};
use schwest_core::llm::{Detector, Finding};
use schwest_core::marks::{Kind, Pseudonyms};
use schwest_core::redact::{analyze, export, find_text, redact, Mode, Options, Stage};
use schwest_core::{ocr::Ocr, pages, Cancel, Result};
use std::path::{Path, PathBuf};

struct Fixed(Vec<Finding>);
impl Detector for Fixed {
    fn detect(&self, _: &str) -> Result<Vec<Finding>> {
        Ok(self.0.clone())
    }
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)
}

fn render(pdfium: &pdfium_render::prelude::Pdfium, path: &Path) -> pages::Image {
    let doc = pages::open(pdfium, path).unwrap();
    let page = doc.pages().get(0).unwrap();
    pages::render(&page, 1.0).unwrap()
}

fn dark_pixels_in_row(img: &pages::Image, y: usize) -> usize {
    (0..img.width as usize).filter(|&x| img.rgb[(y * img.width as usize + x) * 3] < 30).count()
}

fn no_progress(_: Stage, _: usize, _: usize) {}

// PDFium darf pro Prozess nur einmal gebunden werden, deshalb ein gemeinsamer Test.
#[test]
fn end_to_end() {
    let Some(dir) = std::env::var_os("SCHWEST_PDFIUM_DIR").map(PathBuf::from) else {
        return eprintln!("übersprungen: SCHWEST_PDFIUM_DIR nicht gesetzt");
    };
    let pdfium = pages::load_pdfium(Some(&dir)).unwrap();
    let off = Ocr::disabled();
    let cancel = Cancel::default();
    let none = Fixed(vec![]);

    // 1. Schwärzen: Kennungen weg, Satz bleibt, keine Textebene.
    let out = tempfile::tempdir().unwrap();
    let mut pseudo = Pseudonyms::default();
    let (analysis, outcome) = redact(&pdfium, &off, &none, &fixture("ids.pdf"), out.path(), &Options::default(), &mut pseudo, &cancel, &mut no_progress).unwrap();
    assert!(analysis.marks.len() >= 3, "{:?}", analysis.marks);
    assert!(outcome.output.file_name().unwrap().to_string_lossy().ends_with("_geschwaerzt.pdf"));
    let img = render(&pdfium, &outcome.output);
    let px = |x: usize, y: usize| img.rgb[(y * img.width as usize + x) * 3];
    for (x, y) in [(111, 51), (55, 121), (144, 168)] {
        assert!(px(x, y) < 30, "({x},{y}) nicht geschwärzt: {}", px(x, y));
    }
    assert!(dark_pixels_in_row(&img, 215) < 120, "Satz wurde mitgeschwärzt");
    let doc = pages::open(&pdfium, &outcome.output).unwrap();
    let text = doc.pages().get(0).unwrap().text().unwrap().all();
    assert!(!text.contains("55019") && !text.contains("beispiel"), "Textebene vorhanden: {text}");

    // 2. Prüfen: eine Stelle entfernen (E-Mail bleibt lesbar), eine von Hand ergänzen, Begriff suchen.
    let mut marks = analysis.marks.clone();
    let mail = marks.iter().position(|m| m.kind == Kind::Email).expect("E-Mail erkannt");
    let removed = marks.remove(mail);
    let found = find_text(&analysis, "Dieser Satz", 1000);
    assert_eq!(found.len(), 1, "Suche findet den Satz");
    marks.extend(found);
    let reviewed = export(&pdfium, &off, &fixture("ids.pdf"), out.path(), &marks, &Options::default(), &mut pseudo, &cancel, &mut no_progress).unwrap();
    let img2 = render(&pdfium, &reviewed.output);
    let mail_y = ((260.0 - (removed.top + removed.bottom) / 2.0 + 260.0 - 260.0) as f32).abs();
    let _ = mail_y;
    let row_y = ((removed.top + removed.bottom) / 2.0) as usize;
    assert!(dark_pixels_in_row(&img2, row_y) < 140, "entfernte Stelle ist trotzdem geschwärzt");
    assert!(dark_pixels_in_row(&img2, 215) > 60, "nachgetragene Stelle fehlt");

    // 3. Pseudonymisieren: Platzhalter statt Schwarz, gleiche Angabe = gleicher Platzhalter über Dateien.
    let options = Options { mode: Mode::Pseudonymize, ..Default::default() };
    let mut pseudo = Pseudonyms::default();
    let names = Fixed(vec![Finding { text: "Dieser".into(), kind: Kind::Person }]);
    let (a1, o1) = redact(&pdfium, &off, &names, &fixture("ids.pdf"), out.path(), &options, &mut pseudo, &cancel, &mut no_progress).unwrap();
    let (_, o2) = redact(&pdfium, &off, &names, &fixture("ids.pdf"), out.path(), &options, &mut pseudo, &cancel, &mut no_progress).unwrap();
    assert!(o1.output.to_string_lossy().contains("pseudonymisiert"));
    assert!(a1.marks.iter().any(|m| m.kind == Kind::Person));
    assert_eq!(std::fs::read(&o1.output).unwrap().len(), std::fs::read(&o2.output).unwrap().len(), "gleiche Platzhalter erwartet");
    let img3 = render(&pdfium, &o1.output);
    let white_in_box = (0..img3.width as usize).any(|x| img3.rgb[(51 * img3.width as usize + x) * 3] > 200 && x > 40 && x < 160);
    assert!(white_in_box, "Platzhalterfeld ist weiß hinterlegt");
    assert!(pseudo_label(&mut pseudo) == "Person 2", "Zähler läuft über Dateien weiter");

    // 4. Abbruch hinterlässt keine Reste.
    let out4 = tempfile::tempdir().unwrap();
    let stop = Cancel::default();
    stop.cancel();
    assert!(redact(&pdfium, &off, &none, &fixture("ids.pdf"), out4.path(), &Options::default(), &mut Pseudonyms::default(), &stop, &mut no_progress).is_err());
    assert_eq!(std::fs::read_dir(out4.path()).unwrap().count(), 0);
    let _ = analyze;

    // 5. Unsichtbare Textebene wird von PDFium gelesen.
    let mut pdf = schwest_core::pdfout::ImagePdf::new(Vec::new()).unwrap();
    let white = vec![255u8; 40 * 20 * 3];
    let seg = Segment { text: "Grüße Welt".into(), rect: Rect { left: 2.0, top: 2.0, right: 38.0, bottom: 12.0 } };
    pdf.add(&white, 40, 20, 40.0, 20.0, &[seg]).unwrap();
    let file = out.path().join("text.pdf");
    std::fs::write(&file, pdf.finish().unwrap()).unwrap();
    let doc = pages::open(&pdfium, &file).unwrap();
    assert!(doc.pages().get(0).unwrap().text().unwrap().all().contains("Grüße Welt"));

    // 6. Echte OCR, wenn Modelle vorhanden sind.
    let (Some(models), Some(lib)) = (std::env::var_os("SCHWEST_OCR_DIR"), std::env::var_os("SCHWEST_ORT_LIB")) else { return };
    let ocr = Ocr::load(Path::new(&models), Path::new(&lib)).unwrap();
    let doc = pages::open(&pdfium, &fixture("umlaute.pdf")).unwrap();
    let image = pages::render(&doc.pages().get(0).unwrap(), 3.0).unwrap();
    let rows = ocr.lines(&image, 3.0, &Vec::new()).unwrap();
    let all: Vec<String> = rows.iter().map(|r| r.iter().map(|s| s.text.as_str()).collect::<Vec<_>>().join(" ")).collect();
    eprintln!("OCR: {all:?}");
    let all = all.join("\n");
    // Scan-Seite ohne Textebene, daraus Schwärzung und Suchebene.
    let scan = out.path().join("scan.pdf");
    let mut pdf = schwest_core::pdfout::ImagePdf::new(Vec::new()).unwrap();
    pdf.add(&image.rgb, image.width, image.height, 400.0, 200.0, &[]).unwrap();
    std::fs::write(&scan, pdf.finish().unwrap()).unwrap();
    let options = Options { searchable: true, ..Default::default() };
    let (a, o) = redact(&pdfium, &ocr, &none, &scan, out.path(), &options, &mut Pseudonyms::default(), &cancel, &mut no_progress).unwrap();
    assert!(a.marks.len() >= 2, "{:?}", a.marks);
    // Wörter haben eigene Positionen: „1984“ liegt rechts von „Geboren“.
    let w = |t: &str| a.words.iter().find(|w| w.text.contains(t)).unwrap_or_else(|| panic!("Wort {t} fehlt: {all}"));
    assert!(w("1984").left > w("Geboren").right);
    let doc = pages::open(&pdfium, &o.output).unwrap();
    let text = doc.pages().get(0).unwrap().text().unwrap().all();
    assert!(!text.contains("1984") && !text.contains("beispiel"), "geschwärzter Text noch durchsuchbar: {text}");
    assert!(text.contains("wohnt"), "Suchebene fehlt: {text}");
    // Umlaute und ß (benötigt das Lateinmodell).
    for expected in ["Müller", "Köln", "Straße", "Düsseldorf"] {
        assert!(all.contains(expected), "OCR erkennt {expected:?} nicht: {all}");
    }
    assert!(text.contains("Köln") && text.contains("Düsseldorf"), "Suchebene ohne Umlaute: {text}");
    // Straße mit Hausnummer und Name nach „Herr“ erkennen die festen Regeln und schwärzen sie.
    assert!(!text.contains("Straße") && !text.contains("Müller"), "Anschrift oder Name noch durchsuchbar: {text}");
}

fn pseudo_label(p: &mut Pseudonyms) -> String {
    p.label(Kind::Person, "zweite-person")
}
