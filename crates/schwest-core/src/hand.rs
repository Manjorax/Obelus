//! Zweite Lesung für Handschriftzeilen mit TrOCR (klein, deutsch feinabgestimmt, ONNX, int8).
//!
//! Läuft nur auf Zeilen, die die Druckschrift-OCR unsicher oder gar nicht lesen konnte.
//! Das Ergebnis zählt nur bei hoher Eigensicherheit des Modells (`MIN_CONFIDENCE`), sonst
//! bleibt es bei der ersten Lesung. Fehlen die Modelldateien, bleibt alles wie vorher.
use crate::pages::Image;
use crate::{Error, Result};
use ort::session::Session;
use ort::value::Tensor;
use std::path::Path;

pub const ENCODER: &str = "encoder.onnx";
pub const DECODER: &str = "decoder.onnx";
pub const VOCAB: &str = "vocab.txt";

const SIDE: usize = 384;
const MAX_TOKENS: usize = 64;
const END: i64 = 2;
const START: i64 = 0;
/// Mittlere Wahrscheinlichkeit der gewählten Zeichen, ab der die zweite Lesung übernommen wird.
pub const MIN_CONFIDENCE: f32 = 0.9;

pub struct Hand {
    encoder: Session,
    decoder: Session,
    vocab: Vec<String>,
}

fn err(e: impl std::fmt::Display) -> Error {
    Error::msg(format!("Handschrift-Erkennung fehlgeschlagen: {e}"))
}

impl Hand {
    /// `None`, wenn der Ordner die Dateien nicht enthält.
    pub fn available(dir: &Path) -> bool {
        [ENCODER, DECODER, VOCAB].iter().all(|f| dir.join(f).is_file())
    }

    pub fn load(dir: &Path, open: &dyn Fn(&Path) -> Result<Session>) -> Result<Self> {
        let vocab = std::fs::read_to_string(dir.join(VOCAB))?.lines().map(str::to_string).collect();
        Ok(Self { encoder: open(&dir.join(ENCODER))?, decoder: open(&dir.join(DECODER))?, vocab })
    }

    /// Liest den Bildausschnitt (Pixelgrenzen). Liefert Text und mittlere Sicherheit (0 bis 1).
    pub fn read(&mut self, image: &Image, left: f32, top: f32, right: f32, bottom: f32) -> Result<Option<(String, f32)>> {
        let (pw, ph) = (((right - left) * 0.03).max(2.0), ((bottom - top) * 0.1).max(2.0));
        let (l, t) = ((left - pw).max(0.0), (top - ph).max(0.0));
        let (r, b) = ((right + pw).min(image.width as f32), (bottom + ph).min(image.height as f32));
        if r - l < 4.0 || b - t < 4.0 {
            return Ok(None);
        }
        let input = crop_tensor(image, l, t, r, b);
        let tensor = Tensor::from_array(([1usize, 3, SIDE, SIDE], input)).map_err(err)?;
        let out = self.encoder.run(ort::inputs![tensor]).map_err(err)?;
        let (shape, hidden) = out[0].try_extract_tensor::<f32>().map_err(err)?;
        let dims: Vec<usize> = shape.iter().map(|d| *d as usize).collect();
        let hidden = hidden.to_vec();
        let mut ids = vec![START];
        let (mut sum, mut n) = (0f32, 0usize);
        for _ in 0..MAX_TOKENS {
            let tokens = Tensor::from_array(([1usize, ids.len()], ids.clone())).map_err(err)?;
            let memory = Tensor::from_array((dims.clone(), hidden.clone())).map_err(err)?;
            let out = self.decoder.run(ort::inputs!["input_ids" => tokens, "encoder_hidden_states" => memory]).map_err(err)?;
            let (shape, logits) = out[0].try_extract_tensor::<f32>().map_err(err)?;
            let classes = shape[shape.len() - 1] as usize;
            let last = &logits[logits.len() - classes..];
            let max = last.iter().cloned().fold(f32::MIN, f32::max);
            let total: f32 = last.iter().map(|v| (v - max).exp()).sum();
            let (best, _) = last.iter().enumerate().fold((0usize, f32::MIN), |a, (i, v)| if *v > a.1 { (i, *v) } else { a });
            sum += 1.0 / total;
            n += 1;
            if best as i64 == END || best >= self.vocab.len() {
                break;
            }
            ids.push(best as i64);
        }
        let text: String = ids[1..].iter().filter(|i| **i > 3).map(|i| self.vocab[*i as usize].as_str()).collect::<String>().replace('\u{2581}', " ");
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        Ok(if text.is_empty() { None } else { Some((text, sum / n.max(1) as f32)) })
    }
}

/// Ausschnitt quadratisch auf 384×384 gestaucht (bikubisch, wie der Bildvorverarbeiter des Modells), RGB, auf −1 bis 1 normiert.
fn crop_tensor(img: &Image, l: f32, t: f32, r: f32, b: f32) -> Vec<f32> {
    let (x0, y0) = (l.floor() as usize, t.floor() as usize);
    let (cw, ch) = ((r.ceil() as usize).min(img.width as usize) - x0, (b.ceil() as usize).min(img.height as usize) - y0);
    let wx = weights(cw, SIDE);
    let wy = weights(ch, SIDE);
    // Zuerst waagerecht: cw → SIDE für jede Zeile des Ausschnitts, dann senkrecht.
    let mut mid = vec![0f32; ch * SIDE * 3];
    for y in 0..ch {
        for (ox, (start, ws)) in wx.iter().enumerate() {
            for c in 0..3 {
                let mut acc = 0f32;
                for (k, w) in ws.iter().enumerate() {
                    acc += w * img.rgb[((y0 + y) * img.width as usize + x0 + start + k) * 3 + c] as f32;
                }
                mid[(y * SIDE + ox) * 3 + c] = acc;
            }
        }
    }
    let mut out = vec![0f32; 3 * SIDE * SIDE];
    for (oy, (start, ws)) in wy.iter().enumerate() {
        for x in 0..SIDE {
            for c in 0..3 {
                let mut acc = 0f32;
                for (k, w) in ws.iter().enumerate() {
                    acc += w * mid[((start + k) * SIDE + x) * 3 + c];
                }
                out[c * SIDE * SIDE + oy * SIDE + x] = (acc.clamp(0.0, 255.0) / 255.0 - 0.5) / 0.5;
            }
        }
    }
    out
}

fn cubic(x: f32) -> f32 {
    let a = -0.5;
    let x = x.abs();
    if x < 1.0 {
        ((a + 2.0) * x - (a + 3.0)) * x * x + 1.0
    } else if x < 2.0 {
        (((x - 5.0) * x + 8.0) * x - 4.0) * a
    } else {
        0.0
    }
}

/// Gewichte je Zielpixel wie in Pillow (Bikubisch mit Verbreiterung beim Verkleinern): Startindex und Gewichte.
fn weights(src: usize, dst: usize) -> Vec<(usize, Vec<f32>)> {
    let scale = src as f32 / dst as f32;
    let filter_scale = scale.max(1.0);
    let support = 2.0 * filter_scale;
    (0..dst)
        .map(|i| {
            let center = (i as f32 + 0.5) * scale;
            let lo = ((center - support + 0.5).floor().max(0.0)) as usize;
            let hi = (((center + support + 0.5).floor()) as usize).min(src);
            let hi = hi.max(lo + 1).min(src);
            let lo = lo.min(hi - 1);
            let mut ws: Vec<f32> = (lo..hi).map(|x| cubic((x as f32 - center + 0.5) / filter_scale)).collect();
            let sum: f32 = ws.iter().sum();
            if sum.abs() > 1e-6 {
                ws.iter_mut().for_each(|w| *w /= sum);
            }
            (lo, ws)
        })
        .collect()
}

/// Verteilt den gelesenen Text anteilig nach Zeichenzahl auf die Zeilenbreite.
pub fn spread_words(text: &str, left: f32, top: f32, right: f32, bottom: f32) -> Vec<(String, [f32; 4])> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let total: usize = words.iter().map(|w| w.chars().count() + 1).sum::<usize>().max(1);
    let mut x = left;
    words
        .iter()
        .map(|w| {
            let width = (right - left) * (w.chars().count() + 1) as f32 / total as f32;
            let rect = [x, top, (x + width * 0.9).min(right), bottom];
            x += width;
            (w.to_string(), rect)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resize_weights_sum_to_one_and_cover_source() {
        for (src, dst) in [(1000usize, 384usize), (50, 384), (384, 384)] {
            let w = weights(src, dst);
            assert_eq!(w.len(), dst);
            for (start, ws) in &w {
                assert!(start + ws.len() <= src);
                assert!((ws.iter().sum::<f32>() - 1.0).abs() < 1e-3);
            }
        }
    }

    #[test]
    fn words_are_spread_inside_the_line() {
        let words = spread_words("Die Seerose blüht", 10.0, 20.0, 210.0, 40.0);
        assert_eq!(words.len(), 3);
        assert!(words.windows(2).all(|p| p[0].1[2] <= p[1].1[0]));
        assert!(words.iter().all(|(_, r)| r[0] >= 10.0 && r[2] <= 210.0));
    }
}
