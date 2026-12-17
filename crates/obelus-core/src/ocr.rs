//! Texterkennung mit PaddleOCR (PP-OCRv4, über ONNX Runtime). Erkennt auch Umlaute und ß.
//!
//! Ablauf: Textzeilen finden (DB-Netz), jede Zeile zuschneiden und lesen (CRNN, CTC).
use crate::geom::{Lines, Rect, Segment};
use crate::lang::tr;
use crate::pages::Image;
use crate::{Error, Result};
use ort::session::Session;
use ort::value::Tensor;
use std::collections::VecDeque;
use std::path::Path;
use std::sync::{Mutex, OnceLock};

pub const DETECTION_MODEL: &str = "det.onnx";
pub const RECOGNITION_MODEL: &str = "rec.onnx";
pub const DICTIONARY: &str = "dict.txt";

const MEAN_STD: f32 = 0.5;
const MIN_SIDE: f32 = 736.0;
const MAX_SIDE: f32 = 2000.0;
const THRESHOLD: f32 = 0.3;
const BOX_THRESHOLD: f32 = 0.5;
const UNCLIP_RATIO: f32 = 1.6;
const TEXT_SCORE: f32 = 0.5;
const REC_HEIGHT: usize = 48;
/// Zeilen mit geringerer Sicherheit gelten als unsicher gelesen (Handschrift, Stempel, schlechter Scan).
pub const UNCERTAIN_SCORE: f32 = 0.94;

struct Engines {
    detector: Session,
    recognizer: Session,
    alphabet: Vec<String>,
    /// Zweite Lesung für unsichere Zeilen (Handschrift), falls die Modelldateien vorhanden sind.
    hand: Option<crate::hand::Hand>,
}

/// Art einer Stelle, die die Erkennung nicht sicher lesen konnte.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlagKind {
    /// Schrift erkannt, aber nicht lesbar (oft Handschrift, Unterschrift, Stempel).
    Unreadable,
    /// Text gelesen, aber mit geringer Sicherheit.
    Uncertain,
    /// Tinte ohne erkannte Schrift (Unterschrift, Paraphe, Stempel, Skizze).
    Ink,
}

/// Stelle auf der Seite (Punkte, oben links), die man von Hand prüfen sollte.
#[derive(Clone, Copy, Debug)]
pub struct Flag {
    pub rect: Rect,
    pub kind: FlagKind,
    pub score: f32,
}

/// Ergebnis der Seitenerkennung: Zeilen und unsichere Stellen.
#[derive(Default)]
pub struct Scan {
    pub lines: Lines,
    pub flags: Vec<Flag>,
    /// Sicherheit der Erkennung je Zeile in `lines` (0 bis 1).
    pub scores: Vec<f32>,
}

pub struct Ocr {
    engines: Option<Mutex<Engines>>,
}

/// Zwei Lesungen gelten als gleich, wenn höchstens jedes zehnte Zeichen abweicht.
fn similar(a: &str, b: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    if a.is_empty() || b.is_empty() {
        return false;
    }
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut cur = vec![i + 1];
        for (j, cb) in b.iter().enumerate() {
            cur.push((prev[j + 1] + 1).min(cur[j] + 1).min(prev[j] + usize::from(ca != cb)));
        }
        prev = cur;
    }
    // Ein Kästchen oder Aufzählungszeichen vor dem Text liest eine der beiden Lesungen als Zusatzzeichen.
    let (short, long) = if a.len() <= b.len() { (&a, &b) } else { (&b, &a) };
    let contained = short.len() >= 2 && long.len() <= short.len() + 3 && long.windows(short.len()).any(|w| w == short.as_slice());
    contained || prev[b.len()] * 10 <= a.len().max(b.len())
}

fn normalized(text: &str) -> String {
    text.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

fn ocr_err(e: impl std::fmt::Display) -> Error {
    Error::msg(format!("OCR fehlgeschlagen: {e}"))
}

/// Zeilenbox in Bildpixeln. `left..bottom` ist immer das umschließende Rechteck;
/// `tilt` enthält bei schräg liegenden Zeilen (gescannte Blätter) Winkel, halbe Länge und halbe Höhe.
#[derive(Clone, Copy, Debug)]
struct PxBox {
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
    tilt: Option<(f32, f32, f32)>,
}

impl PxBox {
    fn plain(left: f32, top: f32, right: f32, bottom: f32) -> Self {
        Self { left, top, right, bottom, tilt: None }
    }
}

/// Bildausschnitt einer (ggf. schrägen) Zeile, gerade gerichtet auf die Zielgröße.
fn tensor_line(img: &Image, area: PxBox, out_w: usize, out_h: usize) -> Vec<f32> {
    let Some((angle, hw, hh)) = area.tilt else { return tensor_bgr(img, area, out_w, out_h) };
    let (iw, ih) = (img.width as usize, img.height as usize);
    let (cx, cy) = ((area.left + area.right) / 2.0, (area.top + area.bottom) / 2.0);
    let (sin, cos) = angle.sin_cos();
    let mut out = vec![0f32; 3 * out_w * out_h];
    for y in 0..out_h {
        let v = ((y as f32 + 0.5) / out_h as f32 - 0.5) * 2.0 * hh;
        for x in 0..out_w {
            let u = ((x as f32 + 0.5) / out_w as f32 - 0.5) * 2.0 * hw;
            let sx = (cx + u * cos - v * sin - 0.5).clamp(0.0, iw as f32 - 1.0);
            let sy = (cy + u * sin + v * cos - 0.5).clamp(0.0, ih as f32 - 1.0);
            let (x0, fx, y0, fy) = (sx.floor() as usize, sx - sx.floor(), sy.floor() as usize, sy - sy.floor());
            let (x1, y1) = ((x0 + 1).min(iw - 1), (y0 + 1).min(ih - 1));
            for c in 0..3 {
                let at = |xx: usize, yy: usize| img.rgb[(yy * iw + xx) * 3 + c] as f32;
                let val = at(x0, y0) * (1.0 - fx) * (1.0 - fy) + at(x1, y0) * fx * (1.0 - fy) + at(x0, y1) * (1.0 - fx) * fy + at(x1, y1) * fx * fy;
                out[(2 - c) * out_w * out_h + y * out_w + x] = (val / 255.0 - MEAN_STD) / MEAN_STD;
            }
        }
    }
    out
}

/// Bildausschnitt als normierter BGR-Tensor (NCHW) in der Zielgröße, bilinear skaliert.
fn tensor_bgr(img: &Image, area: PxBox, out_w: usize, out_h: usize) -> Vec<f32> {
    let (iw, ih) = (img.width as usize, img.height as usize);
    let (aw, ah) = ((area.right - area.left).max(1.0), (area.bottom - area.top).max(1.0));
    let mut out = vec![0f32; 3 * out_w * out_h];
    for y in 0..out_h {
        let sy = (area.top + (y as f32 + 0.5) * ah / out_h as f32 - 0.5).clamp(0.0, ih as f32 - 1.0);
        let (y0, fy) = (sy.floor() as usize, sy - sy.floor());
        let y1 = (y0 + 1).min(ih - 1);
        for x in 0..out_w {
            let sx = (area.left + (x as f32 + 0.5) * aw / out_w as f32 - 0.5).clamp(0.0, iw as f32 - 1.0);
            let (x0, fx) = (sx.floor() as usize, sx - sx.floor());
            let x1 = (x0 + 1).min(iw - 1);
            for c in 0..3 {
                let at = |xx: usize, yy: usize| img.rgb[(yy * iw + xx) * 3 + c] as f32;
                let v = at(x0, y0) * (1.0 - fx) * (1.0 - fy) + at(x1, y0) * fx * (1.0 - fy) + at(x0, y1) * (1.0 - fx) * fy + at(x1, y1) * fx * fy;
                // RGB -> BGR: Kanal 0 des Tensors ist Blau.
                out[(2 - c) * out_w * out_h + y * out_w + x] = (v / 255.0 - MEAN_STD) / MEAN_STD;
            }
        }
    }
    out
}

/// DB-Nachbearbeitung: Wahrscheinlichkeitskarte -> Zeilenboxen (Bildpixel der Karte).
fn boxes_from_map(map: &[f32], w: usize, h: usize) -> Vec<PxBox> {
    let mut mask: Vec<bool> = map.iter().map(|&p| p > THRESHOLD).collect();
    // Dilatation mit 2x2-Kern wie in RapidOCR.
    let src = mask.clone();
    for y in 0..h {
        for x in 0..w {
            if src[y * w + x] {
                continue;
            }
            if (x > 0 && src[y * w + x - 1]) || (y > 0 && src[(y - 1) * w + x]) || (x > 0 && y > 0 && src[(y - 1) * w + x - 1]) {
                mask[y * w + x] = true;
            }
        }
    }
    let mut seen = vec![false; w * h];
    let mut boxes = Vec::new();
    let mut queue = VecDeque::new();
    for start in 0..w * h {
        if !mask[start] || seen[start] {
            continue;
        }
        seen[start] = true;
        queue.push_back(start);
        let (mut l, mut t, mut r, mut b) = (w, h, 0usize, 0usize);
        let (mut sum, mut count) = (0f32, 0usize);
        let mut pixels: Vec<(f32, f32)> = Vec::new();
        while let Some(i) = queue.pop_front() {
            let (x, y) = (i % w, i / w);
            pixels.push((x as f32, y as f32));
            l = l.min(x);
            r = r.max(x);
            t = t.min(y);
            b = b.max(y);
            sum += map[i];
            count += 1;
            let mut push = |nx: usize, ny: usize| {
                let n = ny * w + nx;
                if mask[n] && !seen[n] {
                    seen[n] = true;
                    queue.push_back(n);
                }
            };
            if x > 0 { push(x - 1, y) }
            if x + 1 < w { push(x + 1, y) }
            if y > 0 { push(x, y - 1) }
            if y + 1 < h { push(x, y + 1) }
        }
        let (bw, bh) = ((r - l + 1) as f32, (b - t + 1) as f32);
        if count < 4 || bw.min(bh) < 3.0 || sum / (count as f32) < BOX_THRESHOLD {
            continue;
        }
        let d = bw * bh * UNCLIP_RATIO / (2.0 * (bw + bh));
        // Schräge Zeilen: Neigung aus der Ausgleichsgeraden durch die Punkte der Zeile.
        let n = pixels.len() as f32;
        let (mx, my) = (pixels.iter().map(|p| p.0).sum::<f32>() / n, pixels.iter().map(|p| p.1).sum::<f32>() / n);
        let var_x: f32 = pixels.iter().map(|p| (p.0 - mx) * (p.0 - mx)).sum();
        let cov: f32 = pixels.iter().map(|p| (p.0 - mx) * (p.1 - my)).sum();
        let angle = if bw > 4.0 * bh && var_x > 0.0 { (cov / var_x).atan() } else { 0.0 };
        if angle.abs() > 0.004 && angle.abs() < 0.2 {
            let (sin, cos) = angle.sin_cos();
            let (mut u0, mut u1, mut v0, mut v1) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
            for &(x, y) in &pixels {
                let (u, v) = ((x - mx) * cos + (y - my) * sin, -(x - mx) * sin + (y - my) * cos);
                u0 = u0.min(u);
                u1 = u1.max(u);
                v0 = v0.min(v);
                v1 = v1.max(v);
            }
            let (rw, rh) = (u1 - u0 + 1.0, v1 - v0 + 1.0);
            let d = rw * rh * UNCLIP_RATIO / (2.0 * (rw + rh));
            let (hw, hh) = ((rw + 2.0 * d) / 2.0, (rh + 2.0 * d) / 2.0);
            let (cu, cv) = ((u0 + u1) / 2.0, (v0 + v1) / 2.0);
            let (cx, cy) = (mx + cu * cos - cv * sin + 0.5, my + cu * sin + cv * cos + 0.5);
            let (ex, ey) = (hw * cos.abs() + hh * sin.abs(), hw * sin.abs() + hh * cos.abs());
            boxes.push(PxBox {
                left: (cx - ex).max(0.0),
                top: (cy - ey).max(0.0),
                right: (cx + ex).min(w as f32),
                bottom: (cy + ey).min(h as f32),
                tilt: Some((angle, hw, hh)),
            });
            continue;
        }
        boxes.push(PxBox::plain(
            (l as f32 - d).max(0.0),
            (t as f32 - d).max(0.0),
            (r as f32 + 1.0 + d).min(w as f32),
            (b as f32 + 1.0 + d).min(h as f32),
        ));
    }
    boxes
}

/// CTC-Greedy-Dekodierung eines Ausgabetensors [T, K]. Liefert Zeichen mit Zeitschritt und mittlere Sicherheit.
fn ctc_decode(probs: &[f32], steps: usize, classes: usize, alphabet: &[String]) -> (Vec<(String, usize)>, f32) {
    let (mut out, mut score, mut last) = (Vec::new(), 0f32, 0usize);
    for t in 0..steps {
        let row = &probs[t * classes..(t + 1) * classes];
        let (idx, &p) = row.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).unwrap_or((0, &0.0));
        if idx != 0 && idx != last {
            if let Some(c) = alphabet.get(idx) {
                out.push((c.clone(), t));
                score += p;
            }
        }
        last = idx;
    }
    let n = out.len();
    (out, if n == 0 { 0.0 } else { score / n as f32 })
}

/// Typical distance between two decoded characters in CTC steps (median of the gaps), at least 2.
fn char_pitch(chars: &[(String, usize)]) -> f32 {
    let mut gaps: Vec<usize> = chars.windows(2).map(|w| w[1].1.saturating_sub(w[0].1)).filter(|g| *g > 0).collect();
    if gaps.is_empty() {
        return 3.0;
    }
    gaps.sort_unstable();
    (gaps[gaps.len() / 2] as f32).max(2.0)
}

/// Teilt dekodierte Zeichen an Leerzeichen in Wörter mit Position innerhalb der Zeile (0..steps).
///
/// A CTC decoder reports a character at one step of its extent, not at its edges. The first and the last
/// character of a line therefore get a reserve of about one character pitch on the open side, so that the
/// last digit of a phone number is not cut off. Between words the midpoint to the neighbour is used, widened
/// by a quarter pitch.
fn words_from_chars(chars: &[(String, usize)], steps: usize) -> Vec<(String, f32, f32)> {
    let steps = steps as f32;
    let pitch = char_pitch(chars);
    let mut words: Vec<(String, f32, f32)> = Vec::new();
    let mut current: Option<(String, f32, f32)> = None;
    for (i, (c, t)) in chars.iter().enumerate() {
        let t = *t as f32;
        let (first, last) = (i == 0, i + 1 == chars.len());
        let prev = if first { t - pitch * 1.5 } else { chars[i - 1].1 as f32 };
        let next = if last { t + pitch * 1.5 } else { chars[i + 1].1 as f32 };
        let (from, to) = ((((prev + t) / 2.0) - 0.25 * pitch).max(0.0), (((t + next) / 2.0) + 0.5 + 0.25 * pitch).min(steps));
        if c.trim().is_empty() {
            if let Some(w) = current.take() {
                words.push(w);
            }
            continue;
        }
        match &mut current {
            Some((text, _, right)) => {
                text.push_str(c);
                *right = to;
            }
            None => current = Some((c.clone(), from, to)),
        }
    }
    words.extend(current);
    words
}

/// Reading order: top to bottom, within a line left to right. Lines are formed greedily from boxes sorted by their
/// top edge; a box joins the current line if its vertical centre lies within half its height of the line's first box.
/// (A comparator with a tolerance is not a total order and makes `sort_by` panic on some pages.)
fn reading_order(mut boxes: Vec<PxBox>) -> Vec<PxBox> {
    boxes.sort_by(|a, b| a.top.total_cmp(&b.top).then(a.left.total_cmp(&b.left)));
    let mut lines: Vec<Vec<PxBox>> = Vec::new();
    for b in boxes {
        let centre = (b.top + b.bottom) / 2.0;
        let fits = |line: &Vec<PxBox>| {
            let first = line[0];
            let tol = (first.bottom - first.top).min(b.bottom - b.top) / 2.0;
            (centre - (first.top + first.bottom) / 2.0).abs() < tol
        };
        match lines.last_mut().filter(|l| fits(l)) {
            Some(line) => line.push(b),
            None => lines.push(vec![b]),
        }
    }
    lines.into_iter().flat_map(|mut line| {
        line.sort_by(|a, b| a.left.total_cmp(&b.left));
        line
    }).collect()
}

impl Ocr {
    /// Lädt `det.onnx` und `rec.onnx` aus `models`. `ort_lib` ist der Pfad zur ONNX-Runtime-Bibliothek
    /// (`onnxruntime.dll` bzw. `libonnxruntime.so`), die mit der App ausgeliefert wird.
    pub fn load(models: &Path, ort_lib: &Path) -> Result<Self> {
        static ENV: OnceLock<std::result::Result<ort::environment::Environment, String>> = OnceLock::new();
        let env = ENV
            .get_or_init(|| {
                ort::init_from(ort_lib)
                    .map_err(|e| format!("ONNX Runtime konnte nicht geladen werden ({}): {e}", ort_lib.display()))?
                    .with_name("obelus")
                    .build()
                    .map_err(|e| format!("ONNX Runtime konnte nicht starten: {e}"))
            })
            .as_ref()
            .map_err(|e| Error::msg(e.clone()))?;
        let threads = std::thread::available_parallelism().map(|n| n.get().min(4)).unwrap_or(2);
        let open = |name: &str| -> Result<Session> {
            let fail = |e: &dyn std::fmt::Display| Error::msg(format!("OCR-Modell {name} fehlt oder ist defekt: {e}"));
            let builder = Session::builder(env).map_err(|e| fail(&e))?;
            let mut builder = builder.with_intra_threads(threads).map_err(|e| fail(&e))?;
            builder.commit_from_file(models.join(name)).map_err(|e| fail(&e))
        };
        let (detector, recognizer) = (open(DETECTION_MODEL)?, open(RECOGNITION_MODEL)?);
        // Zeichenliste: bevorzugt dict.txt neben dem Modell, sonst die Metadaten des Modells.
        let characters = std::fs::read_to_string(models.join(DICTIONARY))
            .ok()
            .or_else(|| recognizer.metadata().ok().and_then(|m| m.custom("character")))
            .ok_or_else(|| Error::msg("Dem OCR-Modell fehlt die Zeichenliste."))?;
        // „blank“ am Anfang (CTC), Leerzeichen am Ende.
        let mut alphabet = vec![String::new()];
        alphabet.extend(characters.lines().map(str::to_string));
        alphabet.push(" ".into());
        let hand_dir = models.join("hand");
        let hand = if crate::hand::Hand::available(&hand_dir) {
            let open_path = |path: &Path| -> Result<Session> {
                let fail = |e: &dyn std::fmt::Display| Error::msg(format!("Handschrift-Modell {} fehlt oder ist defekt: {e}", path.display()));
                let builder = Session::builder(env).map_err(|e| fail(&e))?;
                let mut builder = builder.with_intra_threads(threads).map_err(|e| fail(&e))?;
                builder.commit_from_file(path).map_err(|e| fail(&e))
            };
            Some(crate::hand::Hand::load(&hand_dir, &open_path)?)
        } else {
            None
        };
        Ok(Self { engines: Some(Mutex::new(Engines { detector, recognizer, alphabet, hand })) })
    }

    /// Ohne Texterkennung (nur vorhandener PDF-Text). Für Tests.
    pub fn disabled() -> Self {
        Self { engines: None }
    }

    fn detect(engines: &mut Engines, image: &Image) -> Result<Vec<PxBox>> {
        let (w, h) = (image.width as f32, image.height as f32);
        let mut ratio = if w.min(h) < MIN_SIDE { MIN_SIDE / w.min(h) } else { 1.0 };
        if w.max(h) * ratio > MAX_SIDE {
            ratio = MAX_SIDE / w.max(h);
        }
        let round32 = |v: f32| ((v / 32.0).round().max(1.0) as usize) * 32;
        let (rw, rh) = (round32(w * ratio), round32(h * ratio));
        let input = tensor_bgr(image, PxBox::plain(0.0, 0.0, w, h), rw, rh);
        let tensor = Tensor::from_array(([1usize, 3, rh, rw], input)).map_err(ocr_err)?;
        let outputs = engines.detector.run(ort::inputs![tensor]).map_err(ocr_err)?;
        let (shape, map) = outputs[0].try_extract_tensor::<f32>().map_err(ocr_err)?;
        let (mh, mw) = (shape[shape.len() - 2] as usize, shape[shape.len() - 1] as usize);
        let (sx, sy) = (w / mw as f32, h / mh as f32);
        Ok(boxes_from_map(map, mw, mh)
            .into_iter()
            .map(|b| PxBox {
                left: b.left * sx,
                top: b.top * sy,
                right: (b.right * sx).min(w),
                bottom: (b.bottom * sy).min(h),
                tilt: b.tilt.map(|(a, hw, hh)| (a, hw * (sx + sy) / 2.0, hh * (sx + sy) / 2.0)),
            })
            .collect())
    }

    fn recognize(engines: &mut Engines, image: &Image, area: PxBox) -> Result<(Vec<(String, PxBox)>, f32)> {
        let (aw, ah) = match area.tilt {
            Some((_, hw, hh)) => ((2.0 * hw).max(1.0), (2.0 * hh).max(1.0)),
            None => ((area.right - area.left).max(1.0), (area.bottom - area.top).max(1.0)),
        };
        let width = ((REC_HEIGHT as f32 * aw / ah).ceil() as usize).clamp(16, 4000);
        let input = tensor_line(image, area, width, REC_HEIGHT);
        let tensor = Tensor::from_array(([1usize, 3, REC_HEIGHT, width], input)).map_err(ocr_err)?;
        let outputs = engines.recognizer.run(ort::inputs![tensor]).map_err(ocr_err)?;
        let (shape, probs) = outputs[0].try_extract_tensor::<f32>().map_err(ocr_err)?;
        let (steps, classes) = (shape[shape.len() - 2] as usize, shape[shape.len() - 1] as usize);
        if classes != engines.alphabet.len() {
            return Err(Error::msg(format!("Zeichenliste ({}) und OCR-Modell ({classes}) passen nicht zusammen.", engines.alphabet.len())));
        }
        let (chars, score) = ctc_decode(probs, steps, classes, &engines.alphabet);
        if score < TEXT_SCORE {
            return Ok((Vec::new(), score));
        }
        let words = words_from_chars(&chars, steps)
            .into_iter()
            .map(|(text, from, to)| {
                let (f, t) = (from / steps as f32, to / steps as f32);
                let word = match area.tilt {
                    None => PxBox::plain(area.left + aw * f, area.top, area.left + aw * t, area.bottom),
                    Some((angle, hw, hh)) => {
                        // Wortrechteck: umschließendes Rechteck der vier Ecken im geneigten Streifen.
                        let (cx, cy) = ((area.left + area.right) / 2.0, (area.top + area.bottom) / 2.0);
                        let (sin, cos) = angle.sin_cos();
                        let (mut l, mut tp, mut r, mut bt) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
                        for u in [(f - 0.5) * 2.0 * hw, (t - 0.5) * 2.0 * hw] {
                            for v in [-hh, hh] {
                                let (x, y) = (cx + u * cos - v * sin, cy + u * sin + v * cos);
                                l = l.min(x);
                                r = r.max(x);
                                tp = tp.min(y);
                                bt = bt.max(y);
                            }
                        }
                        PxBox::plain(l, tp, r, bt)
                    }
                };
                (text, word)
            })
            .collect();
        Ok((words, score))
    }

    /// Erkennt Zeilen. Zeilen, die vorhandenem PDF-Text entsprechen, werden ausgelassen.
    pub fn lines(&self, image: &Image, scale: f32, native: &Lines) -> Result<Lines> {
        Ok(self.scan(image, scale, native)?.lines)
    }

    /// Wie `lines`, meldet zusätzlich Stellen, die nicht oder nur unsicher gelesen wurden.
    pub fn scan(&self, image: &Image, scale: f32, native: &Lines) -> Result<Scan> {
        let Some(engines) = &self.engines else { return Ok(Scan::default()) };
        let mut engines = engines.lock().map_err(|_| Error::msg(tr("OCR ist nicht verfügbar.", "OCR is not available.")))?;
        let mut boxes = Self::detect(&mut engines, image)?;
        // Lesereihenfolge: von oben nach unten, bei gleicher Zeile von links nach rechts.
        boxes = reading_order(boxes);
        let native_keys: Vec<(String, Rect)> = native
            .iter()
            .filter(|row| !row.is_empty())
            .map(|row| {
                let text = row.iter().map(|s| s.text.as_str()).collect::<Vec<_>>().join(" ");
                (normalized(&text), row.iter().skip(1).fold(row[0].rect, |a, s| a.union(s.rect)))
            })
            .collect();
        let mut covered: Vec<Rect> = boxes
            .iter()
            .map(|b| Rect { left: b.left / scale, top: b.top / scale, right: b.right / scale, bottom: b.bottom / scale })
            .collect();
        covered.extend(native.iter().flatten().map(|s| s.rect));
        let mut rows = Vec::new();
        let mut flags = Vec::new();
        let mut scores = Vec::new();
        let mut entries: Vec<(PxBox, Vec<(String, PxBox)>, f32, u8)> = Vec::new();
        for b in boxes {
            let (words, score) = Self::recognize(&mut engines, image, b)?;
            entries.push((b, words, score, 0));
        }
        // Handschrift: unsichere Zeilen als Ganzes zweimal lesen (Teilstücke einer Zeile zusammenfassen).
        if engines.hand.is_some() {
            let mut merged = Vec::with_capacity(entries.len());
            let mut i = 0;
            while i < entries.len() {
                let mut j = i + 1;
                let mut union = entries[i].0;
                while j < entries.len() {
                    let n = entries[j].0;
                    let h = (union.bottom - union.top).min(n.bottom - n.top).max(1.0);
                    let overlap = union.bottom.min(n.bottom) - union.top.max(n.top);
                    if overlap < 0.5 * h || n.left - union.right > 2.0 * h {
                        break;
                    }
                    union = PxBox::plain(union.left.min(n.left), union.top.min(n.top), union.right.max(n.right), union.bottom.max(n.bottom));
                    j += 1;
                }
                let group = &entries[i..j];
                let low = group.iter().map(|e| e.2).fold(1.0f32, f32::min);
                let line_rect = Rect { left: union.left / scale, top: union.top / scale, right: union.right / scale, bottom: union.bottom / scale };
                let on_text = native_keys.iter().any(|(_, r)| line_rect.intersects(r));
                let mut taken = false;
                if low < UNCERTAIN_SCORE && !on_text {
                    if let Some((text, confidence)) = engines.hand.as_mut().and_then(|h| h.read(image, union.left, union.top, union.right, union.bottom).ok().flatten()) {
                        if confidence >= crate::hand::MIN_CONFIDENCE {
                            // Stimmen beide Lesungen überein, ist die Zeile gut lesbar: keine Markierung nötig.
                            let first = group.iter().flat_map(|e| e.1.iter().map(|(t, _)| t.as_str())).collect::<Vec<_>>().join(" ");
                            let agree = similar(&normalized(&first), &normalized(&text));
                            let words = crate::hand::spread_words(&text, union.left, union.top, union.right, union.bottom)
                                .into_iter()
                                .map(|(w, r)| (w, PxBox::plain(r[0], r[1], r[2], r[3])))
                                .collect();
                            merged.push((union, words, low, if agree { 2 } else { 1 }));
                            taken = true;
                        }
                    }
                }
                if !taken {
                    merged.extend(entries[i..j].iter().cloned());
                }
                i = j;
            }
            entries = merged;
        }
        for (b, words, score, state) in entries {
            let hand_read = state > 0;
            let line = words.iter().map(|(t, _)| t.as_str()).collect::<Vec<_>>().join(" ");
            let key = normalized(&line);
            let line_rect = Rect { left: b.left / scale, top: b.top / scale, right: b.right / scale, bottom: b.bottom / scale };
            let on_native_text = native_keys.iter().any(|(_, r)| line_rect.intersects(r));
            if key.is_empty() {
                // Schrift gefunden, aber nicht lesbar. Nur kleine Flecken (Rauschen) ausnehmen.
                if !hand_read && !on_native_text && b.bottom - b.top >= 6.0 && b.right - b.left >= 12.0 {
                    flags.push(Flag { rect: line_rect, kind: FlagKind::Unreadable, score });
                }
                continue;
            }
            if native_keys.iter().any(|(k, r)| *k == key && line_rect.intersects(r)) {
                continue;
            }
            if score < UNCERTAIN_SCORE && !on_native_text && state != 2 {
                flags.push(Flag { rect: line_rect, kind: FlagKind::Uncertain, score });
            }
            scores.push(score);
            rows.push(
                words
                    .into_iter()
                    .map(|(text, w)| Segment { text, rect: Rect { left: w.left / scale, top: w.top / scale, right: w.right / scale, bottom: w.bottom / scale } })
                    .collect(),
            );
        }
        for rect in crate::ink::blobs(image, scale, &covered) {
            flags.push(Flag { rect, kind: FlagKind::Ink, score: 0.0 });
        }
        Ok(Scan { lines: rows, flags, scores })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reading_order_is_total_and_left_to_right_within_lines() {
        let b = |l: f32, t: f32| PxBox::plain(l, t, l + 30.0, t + 10.0);
        // Slightly staggered boxes of one line, then the next line; many boxes that chain by tolerance.
        let mut boxes = vec![b(100.0, 2.0), b(0.0, 0.0), b(50.0, 4.0), b(0.0, 30.0), b(60.0, 31.0)];
        let ordered = reading_order(boxes.clone());
        let lefts: Vec<f32> = ordered.iter().map(|x| x.left).collect();
        assert_eq!(lefts, vec![0.0, 50.0, 100.0, 0.0, 60.0]);
        // Boxes whose tops drift by 3 px each, as on a tilted page, must not panic the sort.
        boxes = (0..300).map(|i| b((i * 7 % 500) as f32, (i * 3) as f32)).collect();
        assert_eq!(reading_order(boxes).len(), 300);
    }

    #[test]
    fn similar_readings_tolerate_checkbox_noise() {
        assert!(similar("yes", "oyes"));
        assert!(similar("modulanmichael", "modulanmichael"));
        assert!(!similar("handodlft", "handschrift"));
        assert!(!similar("", "a"));
    }

    #[test]
    fn ctc_collapses_repeats_and_blanks() {
        let alphabet: Vec<String> = ["", "a", "b", " "].iter().map(|s| s.to_string()).collect();
        // Schritte: a a blank a b b -> "aab"
        let rows = [1usize, 1, 0, 1, 2, 2];
        let mut probs = Vec::new();
        for r in rows {
            let mut v = vec![0.0; 4];
            v[r] = 0.9;
            probs.extend(v);
        }
        let (chars, score) = ctc_decode(&probs, rows.len(), 4, &alphabet);
        assert_eq!(chars.iter().map(|c| c.0.as_str()).collect::<String>(), "aab");
        assert!(score > 0.8);
    }

    #[test]
    fn words_get_positions_between_their_characters() {
        let c = |s: &str, t: usize| (s.to_string(), t);
        let chars = [c("a", 2), c("b", 4), c(" ", 8), c("c", 12), c("d", 14)];
        let words = words_from_chars(&chars, 20);
        assert_eq!(words.len(), 2);
        assert_eq!(words[0].0, "ab");
        assert_eq!(words[1].0, "cd");
        assert!(words[0].2 <= words[1].1 + 2.0, "Wörter überlappen stark: {words:?}");
        assert!(words[0].1 < 2.0 && words[1].2 > 14.0);
    }

    #[test]
    fn last_character_gets_a_reserve_on_the_open_side() {
        // Digits decoded at steps 10, 16, 22: the last peak may sit at the left edge of its glyph.
        let chars: Vec<(String, usize)> = [("1", 10), ("2", 16), ("3", 22)].iter().map(|(c, t)| (c.to_string(), *t)).collect();
        let words = words_from_chars(&chars, 80);
        assert_eq!(words.len(), 1);
        let (_, from, to) = words[0].clone();
        assert!(to >= 22.0 + 6.0, "right end {to} leaves less than one pitch after the last peak");
        assert!(from <= 10.0 - 3.0, "left end {from} leaves too little before the first peak");
        assert!(to <= 80.0);
    }

    #[test]
    fn db_postprocess_finds_a_line_and_ignores_noise() {
        let (w, h) = (100, 40);
        let mut map = vec![0.0f32; w * h];
        for y in 15..22 {
            for x in 10..80 {
                map[y * w + x] = 0.9;
            }
        }
        map[5 * w + 5] = 0.9; // einzelnes Rauschpixel
        let boxes = boxes_from_map(&map, w, h);
        assert_eq!(boxes.len(), 1);
        let b = boxes[0];
        assert!(b.left < 10.0 && b.right > 80.0 && b.top < 15.0 && b.bottom > 22.0);
    }
}
