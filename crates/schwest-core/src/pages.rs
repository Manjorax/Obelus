//! PDF-Seiten mit PDFium rendern und vorhandenen Text samt Position lesen.
use crate::geom::{Lines, Rect, Segment};
use crate::lang::tr;
use crate::{Error, Result};
use pdfium_render::prelude::*;
use std::path::Path;

/// Gerendertes Seitenbild (RGB, 8 Bit).
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub rgb: Vec<u8>,
}

impl Image {
    /// Füllt ein Pixelrechteck (Grenzen inklusive) schwarz.
    pub fn blacken(&mut self, left: i64, top: i64, right: i64, bottom: i64) {
        let (l, r) = (left.clamp(0, self.width as i64 - 1) as usize, right.clamp(0, self.width as i64 - 1) as usize);
        let (t, b) = (top.clamp(0, self.height as i64 - 1) as usize, bottom.clamp(0, self.height as i64 - 1) as usize);
        if l > r || t > b {
            return;
        }
        for y in t..=b {
            let row = y * self.width as usize * 3;
            self.rgb[row + l * 3..row + (r + 1) * 3].fill(0);
        }
    }
}

impl Image {
    pub fn fill(&mut self, left: i64, top: i64, right: i64, bottom: i64, color: [u8; 3]) {
        let (l, r) = (left.clamp(0, self.width as i64 - 1) as usize, right.clamp(0, self.width as i64 - 1) as usize);
        let (t, b) = (top.clamp(0, self.height as i64 - 1) as usize, bottom.clamp(0, self.height as i64 - 1) as usize);
        if l > r || t > b {
            return;
        }
        for y in t..=b {
            for x in l..=r {
                let i = (y * self.width as usize + x) * 3;
                self.rgb[i..i + 3].copy_from_slice(&color);
            }
        }
    }

    /// Mischt Schwarz mit der gegebenen Deckkraft in ein Pixel (außerhalb des Bildes ignoriert).
    pub fn blend_black(&mut self, x: i64, y: i64, coverage: f32) {
        if x < 0 || y < 0 || x >= self.width as i64 || y >= self.height as i64 {
            return;
        }
        let i = (y as usize * self.width as usize + x as usize) * 3;
        for c in 0..3 {
            self.rgb[i + c] = (self.rgb[i + c] as f32 * (1.0 - coverage.clamp(0.0, 1.0))) as u8;
        }
    }
}

/// Gemeinsame PDFium-Bindung. Mit dem Feature `thread_safe` von pdfium-render laufen alle Aufrufe
/// über eine globale Sperre, die Bindung darf deshalb zwischen Threads geteilt werden.
pub struct SharedPdfium(Pdfium);
unsafe impl Send for SharedPdfium {}
unsafe impl Sync for SharedPdfium {}

impl std::ops::Deref for SharedPdfium {
    type Target = Pdfium;
    fn deref(&self) -> &Pdfium {
        &self.0
    }
}

/// PDFium darf pro Prozess nur einmal gebunden werden: gemeinsame Instanz.
pub fn shared_pdfium(dir: Option<&Path>) -> Result<&'static Pdfium> {
    static CELL: std::sync::OnceLock<std::result::Result<SharedPdfium, String>> = std::sync::OnceLock::new();
    CELL.get_or_init(|| load_pdfium(dir).map(SharedPdfium).map_err(|e| e.to_string()))
        .as_ref()
        .map(|p| &p.0)
        .map_err(|e| Error::msg(e.clone()))
}

/// Bindet PDFium: zuerst neben der Programmdatei oder im angegebenen Ordner, dann systemweit.
pub fn load_pdfium(dir: Option<&Path>) -> Result<Pdfium> {
    let mut candidates = Vec::new();
    if let Some(d) = dir {
        candidates.push(d.to_path_buf());
    }
    if let Some(exe) = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)) {
        candidates.push(exe);
    }
    candidates.push(".".into());
    for d in candidates {
        if let Ok(b) = Pdfium::bind_to_library(Pdfium::pdfium_platform_library_name_at_path(&d)) {
            return Ok(Pdfium::new(b));
        }
    }
    Pdfium::bind_to_system_library()
        .map(Pdfium::new)
        .map_err(|_| Error::msg(tr("Die PDF-Bibliothek (pdfium) fehlt. Bitte Schwest neu installieren.", "The PDF library (pdfium) is missing. Please reinstall Schwest.")))
}

pub fn open<'a>(pdfium: &'a Pdfium, path: &Path) -> Result<PdfDocument<'a>> {
    pdfium
        .load_pdf_from_file(path, None)
        .map_err(|_| Error::msg(tr("Keine lesbare, unverschlüsselte PDF mit Seiten.", "No readable, unencrypted PDF with pages.")))
}

/// Skalierung: höchstens 3-fach, 10 Megapixel und 5200 Pixel Kantenlänge.
pub fn scale_for(width: f32, height: f32) -> f32 {
    3f32.min((10_000_000.0 / (width * height)).sqrt()).min(5200.0 / width.max(height))
}

pub fn render(page: &PdfPage, scale: f32) -> Result<Image> {
    let w = (page.width().value * scale).round().max(1.0) as i32;
    let h = (page.height().value * scale).round().max(1.0) as i32;
    let config = PdfRenderConfig::new().set_target_size(w, h).render_form_data(true);
    let bitmap = page.render_with_config(&config).map_err(|e| Error::msg(format!("Seite nicht darstellbar: {e}")))?;
    let rgba = bitmap.as_rgba_bytes();
    let mut rgb = Vec::with_capacity(rgba.len() / 4 * 3);
    for px in rgba.chunks_exact(4) {
        rgb.extend_from_slice(&px[..3]);
    }
    Ok(Image { width: bitmap.width() as u32, height: bitmap.height() as u32, rgb })
}

/// Vorhandener Text der Seite als Zeilen aus Wörtern, Positionen in Punkten (oben links).
#[allow(unused_assignments)]
pub fn native_lines(page: &PdfPage) -> Result<Lines> {
    const RES: f32 = 16.0;
    let config = PdfRenderConfig::new().set_target_size((page.width().value * RES).round() as i32, (page.height().value * RES).round() as i32);
    let to_device = |x: PdfPoints, y: PdfPoints| page.points_to_pixels(x, y, &config).ok();
    let text = page.text().map_err(|e| Error::msg(format!("Text nicht lesbar: {e}")))?;
    let mut lines: Lines = Vec::new();
    let mut row: Vec<Segment> = Vec::new();
    let mut word = String::new();
    let mut rect: Option<Rect> = None;
    macro_rules! finish_word {
        () => {
            if let (false, Some(r)) = (word.is_empty(), rect) {
                row.push(Segment { text: std::mem::take(&mut word), rect: r });
            }
            word.clear();
            rect = None;
        };
    }
    for ch in text.chars().iter() {
        let c = match ch.unicode_char() {
            Some(c) if !c.is_control() || c == '\n' || c == '\r' => c,
            _ => continue,
        };
        if c.is_whitespace() {
            finish_word!();
            if (c == '\n' || c == '\r') && !row.is_empty() {
                lines.push(std::mem::take(&mut row));
            }
            continue;
        }
        let Ok(b) = ch.tight_bounds() else { continue };
        let (Some(p0), Some(p1)) = (to_device(b.left(), b.bottom()), to_device(b.right(), b.top())) else { continue };
        let glyph = Rect {
            left: p0.0.min(p1.0) as f32 / RES,
            top: p0.1.min(p1.1) as f32 / RES,
            right: p0.0.max(p1.0) as f32 / RES,
            bottom: p0.1.max(p1.1) as f32 / RES,
        };
        word.push(c);
        rect = Some(rect.map_or(glyph, |r| r.union(glyph)));
    }
    finish_word!();
    if !row.is_empty() {
        lines.push(row);
    }
    Ok(lines)
}
