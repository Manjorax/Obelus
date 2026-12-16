//! Texterkennung mit ocrs (reines Rust, keine zusätzliche Laufzeitbibliothek).
use crate::geom::{Lines, Rect, Segment};
use crate::pages::Image;
use crate::{Error, Result};
use ocrs::{ImageSource, OcrEngine, OcrEngineParams, TextItem};
use rten::Model;
use std::path::Path;

pub const DETECTION_MODEL: &str = "text-detection.onnx";
pub const RECOGNITION_MODEL: &str = "text-recognition.onnx";

pub struct Ocr {
    engine: Option<OcrEngine>,
}

fn normalized(text: &str) -> String {
    text.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

impl Ocr {
    /// Lädt die beiden Modelle aus `dir`.
    pub fn load(dir: &Path) -> Result<Self> {
        let load = |name: &str| {
            Model::load_file(dir.join(name)).map_err(|e| Error::msg(format!("OCR-Modell {name} fehlt oder ist defekt: {e}")))
        };
        let engine = OcrEngine::new(OcrEngineParams {
            detection_model: Some(load(DETECTION_MODEL)?),
            recognition_model: Some(load(RECOGNITION_MODEL)?),
            ..Default::default()
        })
        .map_err(|e| Error::msg(format!("OCR konnte nicht starten: {e}")))?;
        Ok(Self { engine: Some(engine) })
    }

    /// Ohne Texterkennung (nur vorhandener PDF-Text). Für Tests.
    pub fn disabled() -> Self {
        Self { engine: None }
    }

    /// Erkennt Zeilen. Zeilen, die vorhandenem PDF-Text entsprechen, werden ausgelassen.
    pub fn lines(&self, image: &Image, scale: f32, native: &Lines) -> Result<Lines> {
        let Some(engine) = &self.engine else { return Ok(Vec::new()) };
        let fail = |e: &dyn std::fmt::Display| Error::msg(format!("OCR fehlgeschlagen: {e}"));
        let source = ImageSource::from_bytes(&image.rgb, (image.width, image.height)).map_err(|e| fail(&e))?;
        let input = engine.prepare_input(source).map_err(|e| fail(&e))?;
        let words = engine.detect_words(&input).map_err(|e| fail(&e))?;
        let grouped = engine.find_text_lines(&input, &words);
        let recognized = engine.recognize_text(&input, &grouped).map_err(|e| fail(&e))?;
        let native_keys: Vec<(String, Rect)> = native
            .iter()
            .filter(|row| !row.is_empty())
            .map(|row| {
                let text = row.iter().map(|s| s.text.as_str()).collect::<Vec<_>>().join(" ");
                (normalized(&text), row.iter().skip(1).fold(row[0].rect, |a, s| a.union(s.rect)))
            })
            .collect();
        let mut rows = Vec::new();
        for line in recognized.into_iter().flatten() {
            let text = line.to_string();
            if text.trim().is_empty() {
                continue;
            }
            let b = line.bounding_rect();
            let rect = Rect { left: b.left() as f32 / scale, top: b.top() as f32 / scale, right: b.right() as f32 / scale, bottom: b.bottom() as f32 / scale };
            let key = normalized(&text);
            if native_keys.iter().any(|(k, r)| *k == key && rect.intersects(r)) {
                continue;
            }
            rows.push(vec![Segment { text, rect }]);
        }
        Ok(rows)
    }
}
