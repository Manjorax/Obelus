//! Pixel leak test: redact synthetic scan pages, render the output, and check the pixels.
//!
//! Every secret is drawn with a known ink footprint (a per-pixel id map that is rotated together with the page).
//! After redaction the output PDF is rendered at the scan resolution and every footprint pixel must be black.
//! The output is also read again with OCR, and none of the secret strings may be found in it.
//!
//! Runs only with OBELUS_PDFIUM_DIR, OBELUS_OCR_DIR and OBELUS_ORT_LIB (see e2e.rs); otherwise it is skipped.
use ab_glyph::{point, Font, FontRef, PxScale, ScaleFont};
use obelus_core::llm::{Detector, Finding};
use obelus_core::marks::{Kind, Pseudonyms};
use obelus_core::ocr::Ocr;
use obelus_core::pdfout::ImagePdf;
use obelus_core::redact::{redact, Options, Stage};
use obelus_core::{pages, Cancel, Result};
use std::path::{Path, PathBuf};

const FONT: &[u8] = include_bytes!("../assets/label.ttf");
const DPI: f32 = 200.0;
const W: usize = 1654; // A4 at 200 dpi
const H: usize = 2339;

struct Names(Vec<Finding>);
impl Detector for Names {
    fn detect(&self, _: &str) -> Result<Vec<Finding>> {
        Ok(self.0.clone())
    }
}

/// Grayscale page plus an id map: 0 = background or ordinary text, n = ink of secret n.
struct Canvas {
    gray: Vec<u8>,
    ids: Vec<u16>,
}

impl Canvas {
    fn new() -> Self {
        Self { gray: vec![255; W * H], ids: vec![0; W * H] }
    }

    /// Draws `text` with its baseline at `y`. `id` > 0 marks the pixels as secret ink. Returns the end x.
    fn text(&mut self, x: f32, y: f32, px: f32, text: &str, id: u16) -> f32 {
        let font = FontRef::try_from_slice(FONT).unwrap();
        let scaled = font.as_scaled(PxScale::from(px));
        let mut cursor = x;
        for c in text.chars() {
            let gid = font.glyph_id(c);
            let glyph = gid.with_scale_and_position(PxScale::from(px), point(cursor, y));
            if let Some(outline) = font.outline_glyph(glyph) {
                let b = outline.px_bounds();
                outline.draw(|gx, gy, cov| {
                    let (xx, yy) = (b.min.x as i64 + gx as i64, b.min.y as i64 + gy as i64);
                    if xx < 0 || yy < 0 || xx >= W as i64 || yy >= H as i64 {
                        return;
                    }
                    let i = yy as usize * W + xx as usize;
                    let v = (255.0 * (1.0 - cov)) as u8;
                    self.gray[i] = self.gray[i].min(v);
                    if id > 0 && cov > 0.35 {
                        self.ids[i] = id;
                    }
                });
            }
            cursor += scaled.h_advance(gid);
        }
        cursor
    }

    /// A label followed by a secret: "Tel: " ordinary, the value as secret `id`.
    fn field(&mut self, x: f32, y: f32, px: f32, label: &str, value: &str, id: u16) {
        let after = self.text(x, y, px, label, 0);
        self.text(after + px * 0.3, y, px, value, id);
    }

    fn rotate(&self, degrees: f32) -> Canvas {
        let mut out = Canvas::new();
        let (s, c) = degrees.to_radians().sin_cos();
        let (cx, cy) = (W as f32 / 2.0, H as f32 / 2.0);
        for y in 0..H {
            for x in 0..W {
                let (dx, dy) = (x as f32 - cx, y as f32 - cy);
                let (sx, sy) = (cx + dx * c + dy * s, cy - dx * s + dy * c);
                if sx < 0.0 || sy < 0.0 || sx >= (W - 1) as f32 || sy >= (H - 1) as f32 {
                    continue;
                }
                let (ix, iy) = (sx as usize, sy as usize);
                let (fx, fy) = (sx - ix as f32, sy - iy as f32);
                let g = |xx: usize, yy: usize| self.gray[yy * W + xx] as f32;
                let v = g(ix, iy) * (1.0 - fx) * (1.0 - fy) + g(ix + 1, iy) * fx * (1.0 - fy) + g(ix, iy + 1) * (1.0 - fx) * fy + g(ix + 1, iy + 1) * fx * fy;
                out.gray[y * W + x] = v as u8;
                out.ids[y * W + x] = self.ids[(sy.round() as usize).min(H - 1) * W + (sx.round() as usize).min(W - 1)];
            }
        }
        out
    }

    /// Deterministic sensor noise and a slight blur, as on a photographed page.
    fn degrade(&mut self, seed: u32, noise: f32) {
        let mut state = seed.max(1);
        let mut next = || {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            (state as f32 / u32::MAX as f32) - 0.5
        };
        let src = self.gray.clone();
        for y in 1..H - 1 {
            for x in 1..W - 1 {
                let mut sum = 0.0;
                for (dy, dx) in [(0i64, 0i64), (-1, 0), (1, 0), (0, -1), (0, 1)] {
                    sum += src[(y as i64 + dy) as usize * W + (x as i64 + dx) as usize] as f32 * if dx == 0 && dy == 0 { 2.0 } else { 1.0 };
                }
                let v = sum / 6.0 + next() * 2.0 * noise;
                self.gray[y * W + x] = v.clamp(0.0, 255.0) as u8;
            }
        }
    }

    fn pdf(&self, path: &Path) {
        let rgb: Vec<u8> = self.gray.iter().flat_map(|&g| [g, g, g]).collect();
        let mut pdf = ImagePdf::new(Vec::new()).unwrap();
        pdf.add(&rgb, W as u32, H as u32, W as f32 * 72.0 / DPI, H as f32 * 72.0 / DPI, &[]).unwrap();
        std::fs::write(path, pdf.finish().unwrap()).unwrap();
    }
}

struct Case {
    name: &'static str,
    /// Secrets in the order of their ids 1..: (text as it should not survive, kind label for the report).
    secrets: Vec<&'static str>,
    canvas: Canvas,
}

const BODY: &[&str] = &[
    "Dear customer, thank you for your enquiry of last week.",
    "We have checked your file and confirm the appointment.",
    "The invoice will be settled within the usual period of payment.",
];

/// Phone number as the last item on a line, 12 pt, no rotation: the reported failure.
fn phone_page() -> Case {
    let mut c = Canvas::new();
    c.text(200.0, 300.0, 36.0, "Kundenservice Musterstadt", 0);
    c.field(200.0, 420.0, 34.0, "Tel:", "0151 9876543", 1);
    c.field(200.0, 520.0, 34.0, "E-Mail:", "petra.nowak@beispiel.de", 2);
    c.field(200.0, 620.0, 34.0, "IBAN:", "DE89 3704 0044 0532 0130 00", 3);
    c.text(200.0, 720.0, 34.0, "Frau", 0);
    c.text(300.0, 720.0, 34.0, "Petra Nowak", 4);
    for (i, l) in BODY.iter().enumerate() {
        c.text(200.0, 900.0 + i as f32 * 60.0, 34.0, l, 0);
    }
    Case { name: "12 pt, upright, clean", secrets: vec!["0151 9876543", "petra.nowak@beispiel.de", "DE89 3704 0044 0532 0130 00", "Petra Nowak"], canvas: c }
}

fn small_page() -> Case {
    let mut c = Canvas::new();
    c.text(200.0, 300.0, 34.0, "Application form", 0);
    c.field(200.0, 400.0, 20.0, "Tel:", "0151 9876543", 1); // about 7 pt
    c.field(200.0, 470.0, 20.0, "E-Mail:", "max.mustermann@beispiel.de", 2);
    c.field(200.0, 540.0, 17.0, "IBAN:", "DE89 3704 0044 0532 0130 00", 3); // about 6 pt
    for (i, l) in BODY.iter().enumerate() {
        c.text(200.0, 700.0 + i as f32 * 60.0, 34.0, l, 0);
    }
    Case { name: "6 to 7 pt", secrets: vec!["0151 9876543", "max.mustermann@beispiel.de", "DE89 3704 0044 0532 0130 00"], canvas: c }
}

/// Value that runs into the right edge of the page: the part that is visible must be covered.
fn edge_page() -> Case {
    let mut c = Canvas::new();
    c.text(200.0, 300.0, 34.0, "Contact", 0);
    c.field(1230.0, 420.0, 34.0, "Tel:", "0151 9876543", 1);
    c.field(300.0, 2300.0, 34.0, "Tel:", "0151 1234567", 2); // close to the bottom edge
    Case { name: "at the page edge", secrets: vec!["0151 9876543", "0151 1234567"], canvas: c }
}

fn rotated_page(degrees: f32) -> Case {
    let mut c = Canvas::new();
    c.text(200.0, 300.0, 36.0, "Kundenservice Musterstadt", 0);
    c.field(200.0, 420.0, 34.0, "Tel:", "0151 9876543", 1);
    c.field(200.0, 520.0, 34.0, "E-Mail:", "petra.nowak@beispiel.de", 2);
    c.field(1000.0, 1400.0, 34.0, "Tel:", "030 1234567", 3); // far right, last item on its line
    for (i, l) in BODY.iter().enumerate() {
        c.text(200.0, 900.0 + i as f32 * 60.0, 34.0, l, 0);
    }
    let mut r = c.rotate(degrees);
    r.degrade(7, 8.0);
    let name = if degrees > 0.0 { "rotated +3 degrees, noise" } else { "rotated -2 degrees, noise" };
    Case { name, secrets: vec!["0151 9876543", "petra.nowak@beispiel.de", "030 1234567"], canvas: r }
}

fn alnum(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(|c| c.to_lowercase()).collect()
}

#[test]
fn redacted_output_leaks_no_pixels() {
    let (Some(dir), Some(models), Some(lib)) = (std::env::var_os("OBELUS_PDFIUM_DIR"), std::env::var_os("OBELUS_OCR_DIR"), std::env::var_os("OBELUS_ORT_LIB")) else {
        return eprintln!("skipped: OBELUS_PDFIUM_DIR, OBELUS_OCR_DIR and OBELUS_ORT_LIB are required");
    };
    let pdfium = pages::load_pdfium(Some(&PathBuf::from(dir))).unwrap();
    let ocr = Ocr::load(Path::new(&models), Path::new(&lib)).unwrap();
    let detector = Names(vec![Finding { text: "Petra Nowak".into(), kind: Kind::Person }]);
    let cancel = Cancel::default();
    let mut failures = Vec::new();
    let mut report = Vec::new();
    for case in [phone_page(), small_page(), edge_page(), rotated_page(3.0), rotated_page(-2.0)] {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("scan.pdf");
        case.canvas.pdf(&src);
        let mut none = |_: Stage, _: usize, _: usize| {};
        let (_, outcome) = redact(&pdfium, &ocr, &detector, &src, tmp.path(), &Options::default(), &mut Pseudonyms::default(), &cancel, &mut none).unwrap();
        let doc = pages::open(&pdfium, &outcome.output).unwrap();
        let page = doc.pages().get(0).unwrap();
        let out = pages::render(&page, DPI / 72.0).unwrap();
        assert_eq!((out.width as usize, out.height as usize), (W, H), "output page size differs from the scan");
        // 1. Pixels: every ink pixel of every secret must be black in the output.
        for (n, secret) in case.secrets.iter().enumerate() {
            let id = n as u16 + 1;
            let (mut total, mut left) = (0usize, 0usize);
            let (mut bx0, mut bx1, mut by0, mut by1) = (usize::MAX, 0, usize::MAX, 0);
            for i in 0..W * H {
                if case.canvas.ids[i] == id && case.canvas.gray[i] < 160 {
                    bx0 = bx0.min(i % W);
                    bx1 = bx1.max(i % W);
                    by0 = by0.min(i / W);
                    by1 = by1.max(i / W);
                }
            }
            for i in 0..W * H {
                if case.canvas.ids[i] == id && case.canvas.gray[i] < 160 {
                    total += 1;
                    if out.rgb[i * 3] > 60 {
                        left += 1;
                        eprintln!("  leak at ({}, {}) of {bx0}..{bx1} x {by0}..{by1}", i % W, i / W);
                    }
                }
            }
            report.push(format!("{:<28} {:<30} ink pixels {total:>5}, visible after redaction {left}", case.name, secret));
            if total == 0 || left > 0 {
                failures.push(format!("{} / {secret}: {left} of {total} ink pixels still visible", case.name));
            }
        }
        // 2. OCR on the output: no secret may be readable.
        let reread: Vec<String> = ocr.lines(&out, DPI / 72.0, &Vec::new()).unwrap().iter().map(|r| r.iter().map(|s| s.text.as_str()).collect::<Vec<_>>().join(" ")).collect();
        let all = alnum(&reread.join(" "));
        for secret in &case.secrets {
            let s = alnum(secret);
            // The last 6 characters are enough: a partial leak of the tail is still a leak.
            let tail = &s[s.len().saturating_sub(6)..];
            if all.contains(tail) {
                failures.push(format!("{} / {secret}: OCR reads its tail {tail:?} in the output: {reread:?}", case.name));
            }
        }
    }
    eprintln!("{}", report.join("\n"));
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
