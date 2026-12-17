//! Ablauf je PDF in zwei Schritten: erst analysieren (Stellen finden, prüfen lassen), dann ausgeben.
use crate::geom::{Lines, Rect, Segment};
use crate::lang::tr;
use crate::llm::{Detector, Finding};
use crate::marks::{normalize, Kind, Mark, Pseudonyms};
use crate::ocr::{FlagKind, Ocr};
use crate::paint;
use crate::pdfout::ImagePdf;
use crate::rules::{exact_pattern, find_hits, indexed_text};
use crate::{pages, Cancel, Error, Result};
use pdfium_render::prelude::Pdfium;
use serde::{Deserialize, Serialize};
use std::fs::{self, File, OpenOptions};
use std::io::BufWriter;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// Schwarze Flächen.
    #[default]
    Redact,
    /// Platzhalter wie „Person 1“.
    Pseudonymize,
}

#[derive(Clone, Debug, Default)]
pub struct Options {
    pub extra_terms: Vec<String>,
    pub searchable: bool,
    pub mode: Mode,
    /// false (Standard): neutraler Ausgabename ohne den Originalnamen. true: Originalname plus Zusatz.
    pub keep_name: bool,
}

#[derive(Clone, Copy, Debug)]
pub enum Stage {
    Detect,
    Write,
    Searchable,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct PageInfo {
    pub width: f32,
    pub height: f32,
}

/// Erkanntes Wort oder Textstück: Kandidat zum Nachschwärzen per Klick.
#[derive(Clone, Debug, Serialize)]
pub struct Word {
    pub page: u32,
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    pub text: String,
}

/// Stelle, die nicht oder nur unsicher gelesen wurde (Handschrift, Unterschrift, Stempel, schlechter Scan).
/// `kind`: `unlesbar`, `unsicher` oder `tinte`.
#[derive(Clone, Debug, Serialize)]
pub struct Attention {
    pub page: u32,
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    pub kind: &'static str,
}

/// Ergebnis der Analyse einer PDF, bereit zur Prüfung.
#[derive(Clone, Debug)]
pub struct Analysis {
    pub source: PathBuf,
    pub pages: Vec<PageInfo>,
    pub marks: Vec<Mark>,
    pub words: Vec<Word>,
    /// Stellen, die man von Hand prüfen sollte, weil die Erkennung sie nicht sicher lesen konnte.
    pub attention: Vec<Attention>,
    pub unmatched: usize,
    /// Textblöcke, für die das Sprachmodell nichts lieferte (dort gelten nur die festen Regeln).
    pub model_failed: usize,
    /// Textblöcke, die dem Sprachmodell vorgelegt wurden.
    pub model_blocks: usize,
    pub blank_pages: usize,
}

/// Hinweis zu einer Datei, damit sich niemand blind auf „alles gefunden“ verlässt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "code", rename_all = "snake_case")]
pub enum Warning {
    /// Das Sprachmodell war bei `failed` von `total` Textabschnitten nicht beteiligt: dort gelten nur die festen Regeln.
    ModelNotInvolved { failed: usize, total: usize },
    /// Seiten ohne erkennbaren Text (leer, oder Texterkennung unsicher): dort kann etwas übersehen worden sein.
    PagesWithoutText { pages: usize },
    /// Unsicher gelesene Stellen (Handschrift) und Funde ohne Position.
    UncertainSpots { count: usize },
}

impl Analysis {
    pub fn warnings(&self) -> Vec<Warning> {
        let mut out = Vec::new();
        if self.model_failed > 0 {
            out.push(Warning::ModelNotInvolved { failed: self.model_failed, total: self.model_blocks });
        }
        if self.blank_pages > 0 {
            out.push(Warning::PagesWithoutText { pages: self.blank_pages });
        }
        let uncertain = self.attention.len() + self.unmatched;
        if uncertain > 0 {
            out.push(Warning::UncertainSpots { count: uncertain });
        }
        out
    }
}

#[derive(Debug)]
pub struct Outcome {
    pub output: PathBuf,
    pub areas: usize,
}

/// Minimum padding around a redaction box in pixels, and the padding relative to the box height (the font
/// height). Horizontal padding is larger because OCR boxes are least reliable at the ends of a line.
const PAD: f32 = 4.0;
const PAD_X_RATIO: f32 = 0.25;
const PAD_Y_RATIO: f32 = 0.15;

/// True if at least a quarter of the word's area lies under the mask. A neighbouring word that the padding only
/// grazes stays in the search layer; the layer is read from the redacted image anyway.
fn mostly_covered(word: &Rect, mask: &Rect) -> bool {
    let w = (word.right.min(mask.right) - word.left.max(mask.left)).max(0.0);
    let h = (word.bottom.min(mask.bottom) - word.top.max(mask.top)).max(0.0);
    let area = ((word.right - word.left) * (word.bottom - word.top)).max(f32::EPSILON);
    w * h >= 0.25 * area
}

/// Pixel box of a mark with padding that grows with the text height.
fn padded_box(mark: &Mark, scale: f32) -> (i64, i64, i64, i64) {
    let height = (mark.bottom - mark.top).max(0.0) * scale;
    let (px, py) = ((PAD).max(height * PAD_X_RATIO).ceil() as i64, (PAD).max(height * PAD_Y_RATIO).ceil() as i64);
    ((mark.left * scale).floor() as i64 - px, (mark.top * scale).floor() as i64 - py, (mark.right * scale).ceil() as i64 + px, (mark.bottom * scale).ceil() as i64 + py)
}

/// Ausgabename. Standard neutral: `Obelus_geschwaerzt_001.pdf`, `…_002.pdf` usw. (der Originalname kann selbst
/// vertrauliche Angaben enthalten). Mit `keep_name`: `name_geschwaerzt.pdf`, danach `name_geschwaerzt (2).pdf`.
/// Legt die Datei an, damit kein anderer Lauf denselben Namen bekommt.
fn candidate_name(source: &Path, suffix_word: &str, keep_name: bool, n: u32) -> String {
    if keep_name {
        let stem = source.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "datei".into());
        let suffix = if n == 1 { String::new() } else { format!(" ({n})") };
        format!("{stem}_{suffix_word}{suffix}.pdf")
    } else {
        format!("Obelus_{suffix_word}_{n:03}.pdf")
    }
}

fn reserve_target(dir: &Path, source: &Path, suffix_word: &str, keep_name: bool) -> Result<PathBuf> {
    for n in 1..=10_000 {
        let candidate = dir.join(candidate_name(source, suffix_word, keep_name, n));
        match OpenOptions::new().write(true).create_new(true).open(&candidate) {
            Ok(_) => return Ok(candidate),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.into()),
        }
    }
    Err(Error::msg(tr("Für die Ausgabe konnte kein freier Dateiname vergeben werden.", "No free file name could be assigned for the output.")))
}

/// Seiten erkennen, Stellen suchen. Schreibt nichts auf die Platte.
pub fn analyze(
    pdfium: &Pdfium,
    ocr: &Ocr,
    detector: &dyn Detector,
    source: &Path,
    extra: &[String],
    cancel: &Cancel,
    progress: &mut dyn FnMut(Stage, usize, usize),
) -> Result<Analysis> {
    let document = pages::open(pdfium, source)?;
    let total = document.pages().len() as usize;
    if total == 0 {
        return Err(Error::msg(tr("Die PDF enthält keine Seiten.", "The PDF contains no pages.")));
    }
    let mut detect = |text: &str| -> Result<Vec<Finding>> { detector.detect(text) };
    let mut analysis = Analysis { source: source.to_path_buf(), pages: vec![], marks: vec![], words: vec![], attention: vec![], unmatched: 0, model_failed: 0, model_blocks: 0, blank_pages: 0 };
    let (mut model_blocks, mut model_error) = (0usize, None::<String>);
    let mut next_id = 1u32;
    for (index, page) in document.pages().iter().enumerate() {
        cancel.check()?;
        progress(Stage::Detect, index + 1, total);
        let (width, height) = (page.width().value, page.height().value);
        if width.min(height) <= 0.0 {
            return Err(Error::msg(tr("Die PDF enthält eine Seite ohne gültige Größe.", "The PDF contains a page without a valid size.")));
        }
        analysis.pages.push(PageInfo { width, height });
        let scale = pages::scale_for(width, height);
        let image = pages::render(&page, scale)?;
        let native: Lines = pages::native_lines(&page)?;
        let scan = ocr.scan(&image, scale, &native)?;
        let scanned = scan.lines;
        // Unsichere Handschrift, Unleserliches und Tinte (Unterschrift, Stempel) werden zu eigenen Treffern, die
        // standardmäßig geschwärzt und in der Prüfansicht abwählbar sind. Sie kommen nach den Textfunden dazu,
        // damit eine Stelle, die schon als Name erkannt wurde, nicht doppelt erscheint.
        let flagged: Vec<(Rect, Kind)> = scan.flags.iter().map(|f| (f.rect, if f.kind == FlagKind::Ink { Kind::Unterschrift } else { Kind::Handschrift })).collect();
        if native.is_empty() && scanned.is_empty() {
            analysis.blank_pages += 1;
        }
        for lines in [&native, &scanned] {
            for seg in lines.iter().flatten() {
                analysis.words.push(Word { page: index as u32, left: seg.rect.left, top: seg.rect.top, right: seg.rect.right, bottom: seg.rect.bottom, text: seg.text.clone() });
            }
            let found = find_hits(lines, &mut detect, extra, cancel)?;
            analysis.unmatched += found.unmatched;
            analysis.model_failed += found.model_failed;
            model_blocks += found.model_blocks;
            if found.model_error.is_some() {
                model_error = found.model_error;
            }
            for hit in found.hits {
                if analysis.marks.iter().any(|m| m.page == index as u32 && m.rect().key() == hit.rect.key()) {
                    continue;
                }
                analysis.marks.push(Mark {
                    id: next_id, page: index as u32, left: hit.rect.left, top: hit.rect.top, right: hit.rect.right, bottom: hit.rect.bottom,
                    text: hit.text, kind: hit.kind, key: hit.key, manual: false,
                });
                next_id += 1;
            }
        }
        let added = flag_marks(index as u32, &flagged, &analysis.marks, next_id);
        next_id += added.len() as u32;
        analysis.marks.extend(added);
    }
    // Nur wenn das Modell überhaupt nichts geliefert hat, ist das ein Fehler. Sonst gelten für einzelne Blöcke die festen Regeln.
    analysis.model_blocks = model_blocks;
    if model_blocks > 0 && analysis.model_failed == model_blocks {
        let why = model_error.unwrap_or_default();
        return Err(Error::msg(format!("{} {why}", tr("Das Sprachmodell hat für kein Stück des Dokuments eine brauchbare Antwort geliefert.", "The language model returned no usable answer for any part of the document.")).trim().to_string()));
    }
    Ok(analysis)
}

/// Treffer für Stellen, die als Handschrift oder Tinte aufgefallen sind. Stellen, die schon von einem
/// Textfund oder einer anderen Markierung abgedeckt werden, entfallen.
fn flag_marks(page: u32, flags: &[(Rect, Kind)], marks: &[Mark], first_id: u32) -> Vec<Mark> {
    let mut out: Vec<Mark> = Vec::new();
    for (rect, kind) in flags {
        let covered = marks.iter().chain(out.iter()).any(|m| m.page == page && m.rect().intersects(rect));
        if covered {
            continue;
        }
        let id = first_id + out.len() as u32;
        let key = format!("{}-{id}", if *kind == Kind::Unterschrift { "unterschrift" } else { "handschrift" });
        out.push(Mark { id, page, left: rect.left, top: rect.top, right: rect.right, bottom: rect.bottom, text: String::new(), kind: *kind, key, manual: false });
    }
    out
}

/// Seitenvorschau für die Prüfansicht (ohne Schwärzung, damit man das Original beurteilen kann).
pub fn preview(pdfium: &Pdfium, source: &Path, page: usize, max_width_px: u32) -> Result<pages::Image> {
    let document = pages::open(pdfium, source)?;
    let p = document.pages().get(page as u16).map_err(|_| Error::msg("Die Seite existiert nicht."))?;
    let scale = (max_width_px as f32 / p.width().value).clamp(0.2, 3.0);
    pages::render(&p, scale)
}

/// Sucht einen Begriff in allen erkannten Wörtern und liefert Stellen (Kind::Begriff) ab `first_id`.
pub fn find_text(analysis: &Analysis, term: &str, first_id: u32) -> Vec<Mark> {
    let Some(pattern) = exact_pattern(term) else { return vec![] };
    let mut out = Vec::new();
    for page in 0..analysis.pages.len() as u32 {
        let lines: Lines = {
            // Wörter einer Seite zu einer Zeile pro Wort-Reihe gruppieren: gleiche Zeile = ähnliche Oberkante.
            let mut rows: Vec<Vec<Segment>> = Vec::new();
            for w in analysis.words.iter().filter(|w| w.page == page) {
                let rect = Rect { left: w.left, top: w.top, right: w.right, bottom: w.bottom };
                let tol = (w.bottom - w.top) / 2.0;
                match rows.iter_mut().find(|r| (r[0].rect.top - w.top).abs() < tol) {
                    Some(r) => r.push(Segment { text: w.text.clone(), rect }),
                    None => rows.push(vec![Segment { text: w.text.clone(), rect }]),
                }
            }
            rows
        };
        let index = indexed_text(&lines);
        for m in pattern.find_iter(&index.text).flatten() {
            let covered: Vec<_> = index.positions.iter().filter(|(s, e, _, _)| *s < m.end() && *e > m.start()).collect();
            let mut rows: Vec<usize> = covered.iter().map(|c| c.3).collect();
            rows.dedup();
            let matched = m.as_str().split_whitespace().collect::<Vec<_>>().join(" ");
            for row in rows {
                let mut rects = covered.iter().filter(|c| c.3 == row).map(|c| c.2);
                let Some(first) = rects.next() else { continue };
                let rect = rects.fold(first, |a, r| a.union(r));
                let exists = analysis.marks.iter().any(|x| x.page == page && x.rect().key() == rect.key());
                if !exists && !out.iter().any(|x: &Mark| x.page == page && x.rect().key() == rect.key()) {
                    out.push(Mark {
                        id: first_id + out.len() as u32, page, left: rect.left, top: rect.top, right: rect.right, bottom: rect.bottom,
                        text: matched.clone(), kind: Kind::Begriff, key: normalize(&matched), manual: true,
                    });
                }
            }
        }
    }
    out
}

/// Schreibt die Ausgabe-PDF mit den übergebenen Stellen. Neue Seitenbilder, keine Reste des Originals.
pub fn export(
    pdfium: &Pdfium,
    ocr: &Ocr,
    source: &Path,
    dir: &Path,
    marks: &[Mark],
    options: &Options,
    pseudonyms: &mut Pseudonyms,
    cancel: &Cancel,
    progress: &mut dyn FnMut(Stage, usize, usize),
) -> Result<Outcome> {
    let document = pages::open(pdfium, source)?;
    let total = document.pages().len() as usize;
    if total == 0 {
        return Err(Error::msg(tr("Die PDF enthält keine Seiten.", "The PDF contains no pages.")));
    }
    let temp = tempfile::Builder::new().suffix(".part").tempfile_in(dir)?;
    let mut pdf = ImagePdf::new(BufWriter::new(File::create(temp.path())?))?;
    for (index, page) in document.pages().iter().enumerate() {
        cancel.check()?;
        progress(Stage::Write, index + 1, total);
        let (width, height) = (page.width().value, page.height().value);
        let scale = pages::scale_for(width, height);
        let mut image = pages::render(&page, scale)?;
        let mut masks = Vec::new();
        for mark in marks.iter().filter(|m| m.page as usize == index) {
            let (l, t, r, b) = padded_box(mark, scale);
            match options.mode {
                Mode::Redact => paint::black_box(&mut image, l, t, r, b),
                Mode::Pseudonymize => {
                    let key = if mark.kind == Kind::Manuell { format!("manuell-{}", mark.id) } else { mark.key.clone() };
                    let label = pseudonyms.label(mark.kind, &key);
                    paint::label_box(&mut image, l, t, r, b, &label);
                }
            }
            masks.push(Rect { left: l as f32 / scale, top: t as f32 / scale, right: (r + 1) as f32 / scale, bottom: (b + 1) as f32 / scale });
        }
        let mut text: Vec<Segment> = Vec::new();
        if options.searchable {
            cancel.check()?;
            progress(Stage::Searchable, index + 1, total);
            let full = Rect { left: 0.0, top: 0.0, right: width, bottom: height };
            for row in ocr.lines(&image, scale, &Vec::new())? {
                // Wörter einer Zeile zu einem Stück verbinden, ohne Wörter unter Schwärzungen.
                let words: Vec<&Segment> = row.iter().filter(|s| !masks.iter().any(|m| mostly_covered(&s.rect, m))).collect();
                if words.is_empty() {
                    continue;
                }
                let rect = words.iter().skip(1).fold(words[0].rect, |a, s| a.union(s.rect)).within(full.right, full.bottom);
                let clean = words.iter().map(|s| s.text.as_str()).collect::<Vec<_>>().join(" ");
                if !rect.is_empty() && !clean.trim().is_empty() {
                    text.push(Segment { text: clean, rect });
                }
            }
        }
        pdf.add(&image.rgb, image.width, image.height, width, height, &text)?;
    }
    drop(document);
    pdf.finish()?;
    cancel.check()?;
    let word = if options.mode == Mode::Pseudonymize { "pseudonymisiert" } else { "geschwaerzt" };
    let target = reserve_target(dir, source, word, options.keep_name)?;
    if let Err(e) = temp.persist(&target) {
        let _ = fs::remove_file(&target);
        return Err(Error::msg(format!("Ausgabe nicht speicherbar: {e}")));
    }
    Ok(Outcome { output: target, areas: marks.len() })
}

/// Alles in einem Schritt, ohne Prüfung: analysieren und mit allen gefundenen Stellen ausgeben.
pub fn redact(
    pdfium: &Pdfium,
    ocr: &Ocr,
    detector: &dyn Detector,
    source: &Path,
    dir: &Path,
    options: &Options,
    pseudonyms: &mut Pseudonyms,
    cancel: &Cancel,
    progress: &mut dyn FnMut(Stage, usize, usize),
) -> Result<(Analysis, Outcome)> {
    let analysis = analyze(pdfium, ocr, detector, source, &options.extra_terms, cancel, progress)?;
    let outcome = export(pdfium, ocr, source, dir, &analysis.marks, options, pseudonyms, cancel, progress)?;
    Ok((analysis, outcome))
}

/// Seitenvorschau als JPEG-Datenadresse für die Oberfläche.
pub fn preview_data_url(pdfium: &Pdfium, source: &Path, page: usize, max_width_px: u32) -> Result<String> {
    use base64::Engine;
    let image = preview(pdfium, source, page, max_width_px)?;
    let mut jpeg = Vec::new();
    jpeg_encoder::Encoder::new(&mut jpeg, 82)
        .encode(&image.rgb, image.width as u16, image.height as u16, jpeg_encoder::ColorType::Rgb)
        .map_err(|e| Error::msg(format!("Vorschau nicht kodierbar: {e}")))?;
    Ok(format!("data:image/jpeg;base64,{}", base64::engine::general_purpose::STANDARD.encode(jpeg)))
}

#[cfg(test)]
mod pad_tests {
    use super::*;

    fn mark(l: f32, t: f32, r: f32, b: f32) -> Mark {
        Mark { id: 1, page: 0, left: l, top: t, right: r, bottom: b, text: String::new(), kind: Kind::Telefon, key: String::new(), manual: false }
    }

    #[test]
    fn padding_grows_with_text_height_and_has_a_floor() {
        // 10 pt text at scale 3: 30 px high, so horizontal padding is above the 4 px floor.
        let (l, t, r, b) = padded_box(&mark(100.0, 100.0, 200.0, 110.0), 3.0);
        assert!(300 - l >= 8 && r - 600 >= 8, "horizontal padding {} / {}", 300 - l, r - 600);
        assert!(300 - t >= 5 && b - 330 >= 5);
        // Tiny text keeps the floor.
        let (l, _, r, _) = padded_box(&mark(10.0, 10.0, 20.0, 12.0), 1.0);
        assert!(10 - l >= 4 && r - 20 >= 4);
    }

    #[test]
    fn grazed_neighbours_stay_in_the_search_layer() {
        let mask = Rect { left: 0.0, top: 0.0, right: 50.0, bottom: 10.0 };
        assert!(!mostly_covered(&Rect { left: 48.0, top: 0.0, right: 90.0, bottom: 10.0 }, &mask));
        assert!(mostly_covered(&Rect { left: 10.0, top: 1.0, right: 40.0, bottom: 9.0 }, &mask));
    }
}

#[cfg(test)]
mod flag_tests {
    use super::*;

    fn analysis() -> Analysis {
        Analysis { source: PathBuf::new(), pages: vec![], marks: vec![], words: vec![], attention: vec![], unmatched: 0, model_failed: 0, model_blocks: 4, blank_pages: 0 }
    }

    #[test]
    fn clean_analysis_has_no_warnings() {
        assert!(analysis().warnings().is_empty());
    }

    #[test]
    fn warnings_cover_model_gaps_textless_pages_and_uncertain_spots() {
        let mut a = analysis();
        a.model_failed = 1;
        a.blank_pages = 2;
        a.unmatched = 3;
        assert_eq!(
            a.warnings(),
            vec![Warning::ModelNotInvolved { failed: 1, total: 4 }, Warning::PagesWithoutText { pages: 2 }, Warning::UncertainSpots { count: 3 }]
        );
        let json = serde_json::to_string(&a.warnings()[0]).unwrap();
        assert_eq!(json, r#"{"code":"model_not_involved","failed":1,"total":4}"#);
    }

    #[test]
    fn output_name_is_neutral_by_default_and_never_reuses_a_name() {
        let src = Path::new("/x/Hans-Peter_Mueller_Diagnose.pdf");
        assert_eq!(candidate_name(src, "geschwaerzt", false, 1), "Obelus_geschwaerzt_001.pdf");
        assert_eq!(candidate_name(src, "pseudonymisiert", false, 12), "Obelus_pseudonymisiert_012.pdf");
        assert_eq!(candidate_name(src, "geschwaerzt", true, 2), "Hans-Peter_Mueller_Diagnose_geschwaerzt (2).pdf");
        let dir = tempfile::tempdir().unwrap();
        let a = reserve_target(dir.path(), src, "geschwaerzt", false).unwrap();
        let b = reserve_target(dir.path(), src, "geschwaerzt", false).unwrap();
        assert_ne!(a, b);
        for p in [&a, &b] {
            let name = p.file_name().unwrap().to_string_lossy().into_owned();
            assert!(!name.contains("Mueller") && !name.contains("Diagnose"), "{name}");
        }
        let kept = reserve_target(dir.path(), src, "geschwaerzt", true).unwrap();
        assert!(kept.file_name().unwrap().to_string_lossy().starts_with("Hans-Peter_Mueller"));
    }

    fn rect(l: f32, t: f32, r: f32, b: f32) -> Rect {
        Rect { left: l, top: t, right: r, bottom: b }
    }

    #[test]
    fn handwriting_and_ink_become_preselected_marks_without_duplicates() {
        let existing = [Mark { id: 1, page: 0, left: 10.0, top: 10.0, right: 80.0, bottom: 22.0, text: "Anna".into(), kind: Kind::Person, key: "person-anna".into(), manual: false }];
        let flags = [
            (rect(12.0, 11.0, 70.0, 21.0), Kind::Handschrift), // schon als Name erkannt
            (rect(10.0, 100.0, 90.0, 114.0), Kind::Handschrift),
            (rect(10.0, 300.0, 120.0, 340.0), Kind::Unterschrift),
            (rect(20.0, 305.0, 60.0, 330.0), Kind::Unterschrift), // überlappt die Unterschrift davor
        ];
        let marks = flag_marks(0, &flags, &existing, 2);
        assert_eq!(marks.len(), 2);
        assert_eq!((marks[0].kind, marks[0].id, marks[0].key.as_str()), (Kind::Handschrift, 2, "handschrift-2"));
        assert_eq!((marks[1].kind, marks[1].id), (Kind::Unterschrift, 3));
        assert!(flag_marks(1, &flags[..1], &existing, 2).len() == 1, "andere Seite: nicht abgedeckt");
    }
}
