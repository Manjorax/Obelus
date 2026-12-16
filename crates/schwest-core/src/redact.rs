//! Ablauf je PDF: rendern, Text erkennen, Fundstellen schwärzen, neue PDF aus Seitenbildern schreiben.
use crate::geom::{Lines, Rect, Segment};
use crate::llm::Detector;
use crate::ocr::Ocr;
use crate::pdfout::ImagePdf;
use crate::rules::masks_for;
use crate::{pages, Cancel, Error, Result};
use pdfium_render::prelude::Pdfium;
use std::fs::{self, File, OpenOptions};
use std::io::BufWriter;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default)]
pub struct Options {
    pub extra_terms: Vec<String>,
    pub searchable: bool,
}

#[derive(Clone, Copy, Debug)]
pub enum Stage {
    Detect,
    Searchable,
}

#[derive(Debug)]
pub struct Outcome {
    pub output: PathBuf,
    pub areas: usize,
    pub unmatched: usize,
    pub blank_pages: usize,
}

const PAD: f32 = 4.0;

/// Freier Ausgabename: `name_geschwaerzt.pdf`, danach `name_geschwaerzt (2).pdf` usw. Legt die Datei an.
fn reserve_target(dir: &Path, source: &Path) -> Result<PathBuf> {
    let stem = source.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "datei".into());
    for n in 1..=10_000 {
        let suffix = if n == 1 { String::new() } else { format!(" ({n})") };
        let candidate = dir.join(format!("{stem}_geschwaerzt{suffix}.pdf"));
        match OpenOptions::new().write(true).create_new(true).open(&candidate) {
            Ok(_) => return Ok(candidate),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.into()),
        }
    }
    Err(Error::msg("Für die Ausgabe konnte kein freier Dateiname vergeben werden."))
}

pub fn redact(
    pdfium: &Pdfium,
    ocr: &Ocr,
    detector: &dyn Detector,
    source: &Path,
    dir: &Path,
    options: &Options,
    cancel: &Cancel,
    progress: &mut dyn FnMut(Stage, usize, usize),
) -> Result<Outcome> {
    let document = pages::open(pdfium, source)?;
    let total = document.pages().len() as usize;
    if total == 0 {
        return Err(Error::msg("Die PDF enthält keine Seiten."));
    }
    let temp = tempfile::Builder::new().suffix(".part").tempfile_in(dir)?;
    let mut pdf = ImagePdf::new(BufWriter::new(File::create(temp.path())?))?;
    let (mut areas, mut unmatched, mut blank) = (0usize, 0usize, 0usize);
    let mut detect = |text: &str| detector.detect(text);

    for (index, page) in document.pages().iter().enumerate() {
        cancel.check()?;
        progress(Stage::Detect, index + 1, total);
        let (width, height) = (page.width().value, page.height().value);
        if width.min(height) <= 0.0 {
            return Err(Error::msg("Die PDF enthält eine Seite ohne gültige Größe."));
        }
        let scale = pages::scale_for(width, height);
        let mut image = pages::render(&page, scale)?;
        let native: Lines = pages::native_lines(&page)?;
        let scanned = ocr.lines(&image, scale, &native)?;
        if native.is_empty() && scanned.is_empty() {
            blank += 1;
        }
        let mut rects: Vec<Rect> = Vec::new();
        for lines in [&native, &scanned] {
            let masks = masks_for(lines, &mut detect, &options.extra_terms, cancel)?;
            unmatched += masks.unmatched;
            for r in masks.rects {
                if !rects.iter().any(|x| x.key() == r.key()) {
                    rects.push(r);
                }
            }
        }
        areas += rects.len();
        let mut masks = Vec::new();
        for r in &rects {
            let (l, t) = ((r.left * scale).floor() as i64 - PAD as i64, (r.top * scale).floor() as i64 - PAD as i64);
            let (rt, b) = ((r.right * scale).ceil() as i64 + PAD as i64, (r.bottom * scale).ceil() as i64 + PAD as i64);
            image.blacken(l, t, rt, b);
            masks.push(Rect { left: l as f32 / scale, top: t as f32 / scale, right: (rt + 1) as f32 / scale, bottom: (b + 1) as f32 / scale });
        }
        let mut text: Vec<Segment> = Vec::new();
        if options.searchable {
            cancel.check()?;
            progress(Stage::Searchable, index + 1, total);
            for row in ocr.lines(&image, scale, &Vec::new())? {
                let seg = &row[0];
                let rect = seg.rect.within(width, height);
                let clean = seg.text.split_whitespace().collect::<Vec<_>>().join(" ");
                if !rect.is_empty() && !clean.is_empty() && !masks.iter().any(|m| rect.intersects(m)) {
                    text.push(Segment { text: clean, rect });
                }
            }
        }
        pdf.add(&image.rgb, image.width, image.height, width, height, &text)?;
    }
    drop(document);
    pdf.finish()?;
    cancel.check()?;
    let target = reserve_target(dir, source)?;
    if let Err(e) = temp.persist(&target) {
        let _ = fs::remove_file(&target);
        return Err(Error::msg(format!("Ausgabe nicht speicherbar: {e}")));
    }
    Ok(Outcome { output: target, areas, unmatched, blank_pages: blank })
}
