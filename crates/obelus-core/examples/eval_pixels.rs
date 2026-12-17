//! Pixel-based measurement on the free-prose corpus (scripts/eval/make_corpus_free.py).
//!
//! cargo run --release -p obelus-core --example eval_pixels -- CORPUS_DIR --ocr MODELS --ort LIBONNXRUNTIME [--pdfium DIR] [--only TEXT]
//!
//! Every PDF is redacted with the fixed rules (and a language model if --model-url and --model are given), the output is rendered, and the ground-truth
//! masks decide what counts. A secret is complete if every one of its ink pixels is black in the output, partial
//! if some but not all are, and missed if none is. A decoy counts as hit if more than half of its ink is black.
//! Ordinary text that is blacked out is counted as collateral.
use obelus_core::llm::{Detector, Finding, OpenAiEndpoint};
use obelus_core::marks::Pseudonyms;
use obelus_core::ocr::Ocr;
use obelus_core::redact::{redact, Options, Stage};
use obelus_core::{pages, Cancel, Result};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Deserialize)]
struct Pii {
    id: u8,
    kind: String,
    text: String,
    page: usize,
    pt: f32,
}
#[derive(Deserialize)]
struct Decoy {
    id: u8,
    text: String,
    page: usize,
    /// A date that is not a birth date: redacting it is conservative rather than wrong; counted separately.
    #[serde(default)]
    ambiguous: bool,
}
#[derive(Deserialize)]
struct Truth {
    lang: String,
    variant: String,
    dpi: f32,
    pages: usize,
    pii: Vec<Pii>,
    decoys: Vec<Decoy>,
}

struct Nothing;
impl Detector for Nothing {
    fn detect(&self, _: &str) -> Result<Vec<Finding>> {
        Ok(vec![])
    }
}

fn read_pgm(path: &Path) -> (usize, usize, Vec<u8>) {
    let data = std::fs::read(path).unwrap();
    let mut pos = 0;
    let mut fields = Vec::new();
    while fields.len() < 4 {
        while data[pos].is_ascii_whitespace() {
            pos += 1;
        }
        let start = pos;
        while !data[pos].is_ascii_whitespace() {
            pos += 1;
        }
        fields.push(String::from_utf8_lossy(&data[start..pos]).to_string());
    }
    pos += 1;
    (fields[1].parse().unwrap(), fields[2].parse().unwrap(), data[pos..].to_vec())
}

/// Wilson 95 % interval for k of n.
fn wilson(k: usize, n: usize) -> (f64, f64) {
    if n == 0 {
        return (0.0, 1.0);
    }
    let (k, n, z) = (k as f64, n as f64, 1.96f64);
    let p = k / n;
    let d = 1.0 + z * z / n;
    let c = (p + z * z / (2.0 * n)) / d;
    let h = z * (p * (1.0 - p) / n + z * z / (4.0 * n * n)).sqrt() / d;
    ((c - h).max(0.0), (c + h).min(1.0))
}

#[derive(Default, Clone)]
struct Tally {
    complete: usize,
    partial: usize,
    missed: usize,
}
impl Tally {
    fn n(&self) -> usize {
        self.complete + self.partial + self.missed
    }
    fn show(&self) -> String {
        let (lo, hi) = wilson(self.complete, self.n());
        format!("{:>4} of {:<4} complete (>=99 % of ink) {:>5.1} % (95 % CI {:>4.1} to {:>5.1})  partial {:<3} missed (<1 %) {:<3}", self.complete, self.n(), 100.0 * self.complete as f64 / self.n().max(1) as f64, 100.0 * lo, 100.0 * hi, self.partial, self.missed)
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let corpus = PathBuf::from(args.next().expect("corpus folder missing"));
    let (mut pdfium_dir, mut ocr_dir, mut ort, mut only) = (None, None, None, String::new());
    let (mut url, mut model) = (None::<String>, None::<String>);
    while let Some(a) = args.next() {
        let v = args.next().expect("value missing");
        match a.as_str() {
            "--pdfium" => pdfium_dir = Some(PathBuf::from(v)),
            "--ocr" => ocr_dir = Some(PathBuf::from(v)),
            "--ort" => ort = Some(PathBuf::from(v)),
            "--only" => only = v,
            "--model-url" => url = Some(v),
            "--model" => model = Some(v),
            other => panic!("unknown option {other}"),
        }
    }
    let pdfium = pages::load_pdfium(pdfium_dir.as_deref().or(std::env::var_os("OBELUS_PDFIUM_DIR").map(PathBuf::from).as_deref())).expect("PDFium");
    let ocr = Ocr::load(&ocr_dir.expect("--ocr missing"), &ort.expect("--ort missing")).expect("OCR models");
    let detector: Box<dyn Detector> = match (url, model) {
        (Some(u), Some(m)) => Box::new(OpenAiEndpoint::new(&u, &m, "", true).expect("endpoint")),
        _ => Box::new(Nothing),
    };
    let mut files: Vec<PathBuf> = std::fs::read_dir(&corpus).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "pdf") && p.to_string_lossy().contains(&only)).collect();
    files.sort();
    let mut groups: BTreeMap<String, Tally> = BTreeMap::new();
    let (mut decoys, mut decoys_hit) = (0usize, 0usize);
    let (mut amb, mut amb_hit) = (0usize, 0usize);
    let (mut text_ink, mut text_ink_black) = (0usize, 0usize);
    let mut problems = Vec::new();
    let mut align: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let cancel = Cancel::default();
    for file in &files {
        let Ok(raw) = std::fs::read_to_string(file.with_extension("json")) else { continue };
        let truth: Truth = serde_json::from_str(&raw).unwrap();
        let stem = file.file_stem().unwrap().to_string_lossy().to_string();
        let tmp = tempfile::tempdir().unwrap();
        let keep = std::env::var_os("OBELUS_EVAL_KEEP").map(PathBuf::from);
        let mut none = |_: Stage, _: usize, _: usize| {};
        let (_, outcome) = redact(&pdfium, &ocr, detector.as_ref(), file, tmp.path(), &Options::default(), &mut Pseudonyms::default(), &cancel, &mut none).unwrap();
        if let Some(dir) = &keep {
            let _ = std::fs::copy(&outcome.output, dir.join(format!("{stem}_out.pdf")));
        }
        let scale = truth.dpi / 72.0;
        let input_doc = pages::open(&pdfium, file).unwrap();
        let output_doc = pages::open(&pdfium, &outcome.output).unwrap();
        let mut ink: BTreeMap<u8, (usize, usize)> = BTreeMap::new(); // id -> (ink pixels, black in output)
        for page in 0..truth.pages {
            let (w, h, mask) = read_pgm(&corpus.join(format!("{stem}.p{page}.pgm")));
            let input = pages::render(&input_doc.pages().get(page as u16).unwrap(), scale).unwrap();
            let output = pages::render(&output_doc.pages().get(page as u16).unwrap(), scale).unwrap();
            assert!((input.width as usize).abs_diff(w) <= 2 && (input.height as usize).abs_diff(h) <= 2, "{stem}: size {}x{} vs mask {w}x{h}", input.width, input.height);
            let (iw, ow) = (input.width as usize, output.width as usize);
            let (mw, mh) = (w, h);
            let (w, h) = (w.min(iw).min(ow), h.min(input.height as usize).min(output.height as usize));
            let _ = mh;
            // A pixel counts as covered only if it is black in the output and sits in a region where paper turned
            // black (unchanged ink is dark in both images): the blackened pixels, widened by 4 px.
            let mut region = vec![false; w * h];
            for y in 0..h {
                for x in 0..w {
                    region[y * w + x] = input.rgb[(y * iw + x) * 3] > 170 && output.rgb[(y * ow + x) * 3] < 70;
                }
            }
            let r = 4usize;
            let mut wide = vec![false; w * h];
            for y in 0..h {
                let mut run = 0usize; // distance since the last blackened pixel in this row
                let mut last: Option<usize> = None;
                for x in 0..w {
                    if region[y * w + x] {
                        last = Some(x);
                    }
                    let _ = &mut run;
                    if let Some(l) = last {
                        if x - l <= r {
                            wide[y * w + x] = true;
                        }
                    }
                }
                let mut next: Option<usize> = None;
                for x in (0..w).rev() {
                    if region[y * w + x] {
                        next = Some(x);
                    }
                    if let Some(n) = next {
                        if n - x <= r {
                            wide[y * w + x] = true;
                        }
                    }
                }
            }
            let mut region = vec![false; w * h];
            for x in 0..w {
                let mut last: Option<usize> = None;
                for y in 0..h {
                    if wide[y * w + x] {
                        last = Some(y);
                    }
                    if last.is_some_and(|l| y - l <= r) {
                        region[y * w + x] = true;
                    }
                }
                let mut next: Option<usize> = None;
                for y in (0..h).rev() {
                    if wide[y * w + x] {
                        next = Some(y);
                    }
                    if next.is_some_and(|n| n - y <= r) {
                        region[y * w + x] = true;
                    }
                }
            }
            for y in 0..h {
                for x in 0..w {
                    let id = mask[y * mw + x];
                    if id == 0 {
                        continue;
                    }
                    let a = align.entry(truth.variant.clone()).or_default();
                    a.0 += 1;
                    if input.rgb[(y * iw + x) * 3] > 140 {
                        continue; // not ink in the input
                    }
                    a.1 += 1;
                    let e = ink.entry(id).or_default();
                    e.0 += 1;
                    if region[y * w + x] && output.rgb[(y * ow + x) * 3] < 70 {
                        e.1 += 1;
                    }
                }
            }
            // The mask is a clean layout; the rendered input may differ by a pixel. Ids come from the mask only.
        }
        for p in &truth.pii {
            let (n, black) = ink.get(&p.id).copied().unwrap_or_default();
            let size = if p.pt < 9.0 { "small (<9 pt)" } else { "normal (9+ pt)" };
            let outcome = if n == 0 { continue } else if black * 100 >= n * 99 { 0 } else if black * 100 < n { 2 } else { 1 };
            for key in [format!("all"), format!("kind {}", p.kind), format!("lang {} / {}", truth.lang, truth.variant), format!("size {size}"), format!("{} / {}", p.kind, truth.variant)] {
                let t = groups.entry(key).or_default();
                match outcome {
                    0 => t.complete += 1,
                    1 => t.partial += 1,
                    _ => t.missed += 1,
                }
            }
            if outcome != 0 {
                problems.push(format!("{stem} [{}] {:?} {}: {black} of {n} ink pixels covered", if outcome == 1 { "PARTIAL" } else { "MISSED" }, p.text, p.kind));
            }
        }
        for d in &truth.decoys {
            let (n, black) = ink.get(&d.id).copied().unwrap_or_default();
            if n == 0 {
                continue;
            }
            let hit = black * 2 > n;
            if d.ambiguous {
                amb += 1;
                amb_hit += hit as usize;
                continue;
            }
            decoys += 1;
            if hit {
                decoys_hit += 1;
                problems.push(format!("{stem} [FALSE POSITIVE] {:?}: {black} of {n} ink pixels covered (page {})", d.text, d.page));
            }
        }
        if let Some((n, black)) = ink.get(&255) {
            text_ink += n;
            text_ink_black += black;
        }
        eprintln!("{stem}: done");
    }
    println!("\n== Secrets (pixel measurement, rules plus optional model) ==");
    for (k, t) in &groups {
        println!("{k:<28} {}", t.show());
    }
    let (lo, hi) = wilson(decoys_hit, decoys);
    for (v, (n, ink)) in &align {
        println!("mask alignment {v}: {:.1} % of mask pixels are dark in the input", 100.0 * *ink as f64 / (*n).max(1) as f64);
    }
    println!("\n== Decoys ==\nhit {decoys_hit} of {decoys} ({:.1} %, 95 % CI {:.1} to {:.1})", 100.0 * decoys_hit as f64 / decoys.max(1) as f64, 100.0 * lo, 100.0 * hi);
    println!("Dates that are not birth dates (conservative to redact): {amb_hit} of {amb}");
    println!("Ordinary text ink blacked out: {:.2} % ({text_ink_black} of {text_ink} pixels)", 100.0 * text_ink_black as f64 / text_ink.max(1) as f64);
    println!("\n== Problems ==");
    for p in problems {
        println!("{p}");
    }
}
