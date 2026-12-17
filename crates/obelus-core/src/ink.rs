//! Findet Tinte außerhalb erkannter Schrift: Unterschriften, Paraphen, Handskizzen und Stempel.
//!
//! Die Texterkennung sieht dünne Federstriche meist nicht als Textzeile. Diese Stellen sollen
//! trotzdem in der Prüfansicht auffallen, damit man sie von Hand schwärzen kann. Das Verfahren
//! ist bewusst einfach: dunkle Pixel gröber rastern, bereits erkannten Text und lange gerade
//! Linien (Formularlinien, Tabellen) ausblenden, Reste zu Flecken verbinden.
use crate::geom::Rect;
use crate::pages::Image;

/// Rasterweite in Punkten.
const CELL_PT: f32 = 1.5;
/// Strichstücke werden um so viele Zellen verbreitert, damit Schleifen einer Unterschrift zusammenhängen.
const JOIN: usize = 4;
/// Gerade Ketten ab dieser Länge (in Punkten) gelten als Linie, nicht als Schrift.
const LINE_PT: f32 = 40.0;
const MIN_W_PT: f32 = 24.0;
const MIN_H_PT: f32 = 9.0;
const MIN_CELLS: usize = 60;
const DARK: u16 = 150;
/// Ab diesem Anteil dunkler Pixel in den belegten Zellen gilt ein Fleck als gefüllte Form, nicht als Schrift.
const SOLID: f32 = 0.75;

/// Mindestanteil „Papier“ (hell, kaum farbig) an der Seite. Fotos von Häusern, Landschaften oder
/// Personen haben Himmel, Fassaden und Schatten, aber kaum weißen, ruhigen Grund; dort wären
/// Fenster und Äste sonst „Unterschriften“.
const MIN_PAPER: f32 = 0.55;

/// Ob die Seite wie ein Dokument aussieht (überwiegend heller, ungefärbter Grund).
pub fn looks_like_document(image: &Image) -> bool {
    let n = image.width as usize * image.height as usize;
    if n == 0 {
        return false;
    }
    let mut paper = 0usize;
    // Jeder 2. Pixel in beiden Richtungen reicht für den Anteil.
    let mut total = 0usize;
    for y in (0..image.height as usize).step_by(2) {
        let row = y * image.width as usize * 3;
        for x in (0..image.width as usize).step_by(2) {
            let p = &image.rgb[row + x * 3..row + x * 3 + 3];
            let (mx, mn) = (p[0].max(p[1]).max(p[2]), p[0].min(p[1]).min(p[2]));
            total += 1;
            if mn >= 200 && mx - mn <= 40 {
                paper += 1;
            }
        }
    }
    paper as f32 >= total as f32 * MIN_PAPER
}

/// Bereiche der Seite (in Punkten), die nicht von Hand geprüft werden müssen: erkannter Text.
pub fn blobs(image: &Image, scale: f32, covered: &[Rect]) -> Vec<Rect> {
    if !looks_like_document(image) {
        return Vec::new();
    }
    let cell = (CELL_PT * scale).max(1.0);
    let (cw, ch) = ((image.width as f32 / cell).ceil() as usize, (image.height as f32 / cell).ceil() as usize);
    if cw < 4 || ch < 4 {
        return Vec::new();
    }
    let mut ink = vec![false; cw * ch];
    let mut dark = vec![0u32; cw * ch];
    for y in 0..image.height as usize {
        let row = y * image.width as usize * 3;
        let cy = (y as f32 / cell) as usize;
        for x in 0..image.width as usize {
            let p = &image.rgb[row + x * 3..row + x * 3 + 3];
            // Hell gewichtete Helligkeit; farbige Tinte (blau) ist dunkler als der Grauwert vermuten lässt.
            let lum = (p[0] as u16 * 3 + p[1] as u16 * 6 + p[2] as u16) / 10;
            if lum < DARK {
                let i = cy * cw + (x as f32 / cell) as usize;
                ink[i] = true;
                dark[i] += 1;
            }
        }
    }
    // Erkannten Text ausblenden (mit etwas Rand).
    for r in covered {
        let pad = 2.0;
        let (x0, x1) = (((r.left - pad) * scale / cell).floor().max(0.0) as usize, (((r.right + pad) * scale / cell).ceil() as usize).min(cw));
        let (y0, y1) = (((r.top - pad) * scale / cell).floor().max(0.0) as usize, (((r.bottom + pad) * scale / cell).ceil() as usize).min(ch));
        for y in y0..y1 {
            ink[y * cw + x0.min(x1)..y * cw + x1].fill(false);
        }
    }
    // Lange gerade Ketten (waagerecht und senkrecht) entfernen.
    let line_cells = (LINE_PT / CELL_PT) as usize;
    let mut remove = vec![false; cw * ch];
    for y in 0..ch {
        let mut run = 0;
        for x in 0..=cw {
            if x < cw && ink[y * cw + x] {
                run += 1;
            } else {
                if run >= line_cells {
                    remove[y * cw + x - run..y * cw + x].fill(true);
                }
                run = 0;
            }
        }
    }
    for x in 0..cw {
        let mut run = 0;
        for y in 0..=ch {
            if y < ch && ink[y * cw + x] {
                run += 1;
            } else {
                if run >= line_cells {
                    for k in y - run..y {
                        remove[k * cw + x] = true;
                    }
                }
                run = 0;
            }
        }
    }
    for (i, r) in remove.iter().enumerate() {
        if *r {
            ink[i] = false;
        }
    }
    // Verbreitern (Rechteck, getrennt in x und y) und Flecken suchen.
    let grown = grow(&grow_axis(&ink, cw, ch, JOIN, true), cw, ch, JOIN, false);
    let mut seen = vec![false; cw * ch];
    let mut out = Vec::new();
    let mut stack = Vec::new();
    for start in 0..cw * ch {
        if !grown[start] || seen[start] {
            continue;
        }
        let (mut x0, mut y0, mut x1, mut y1, mut cells, mut dark_px) = (cw, ch, 0, 0, 0usize, 0u64);
        seen[start] = true;
        stack.push(start);
        while let Some(i) = stack.pop() {
            let (x, y) = (i % cw, i / cw);
            if ink[i] {
                cells += 1;
                dark_px += dark[i] as u64;
                x0 = x0.min(x);
                x1 = x1.max(x);
                y0 = y0.min(y);
                y1 = y1.max(y);
            }
            for (dx, dy) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] {
                let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                if nx < 0 || ny < 0 || nx >= cw as i32 || ny >= ch as i32 {
                    continue;
                }
                let n = ny as usize * cw + nx as usize;
                if grown[n] && !seen[n] {
                    seen[n] = true;
                    stack.push(n);
                }
            }
        }
        if cells == 0 {
            continue;
        }
        let rect = Rect {
            left: x0 as f32 * cell / scale,
            top: y0 as f32 * cell / scale,
            right: (x1 + 1) as f32 * cell / scale,
            bottom: (y1 + 1) as f32 * cell / scale,
        };
        let (w, h) = (rect.right - rect.left, rect.bottom - rect.top);
        let page_w = image.width as f32 / scale;
        let page_h = image.height as f32 / scale;
        // Flächig gefüllte Formen (Logos, Avatare) haben fast nur dunkle Pixel; Federstriche lassen viel Weiß.
        let coverage = dark_px as f32 / (cells as f32 * cell * cell);
        if coverage <= SOLID && cells >= MIN_CELLS && w >= MIN_W_PT && h >= MIN_H_PT && w < page_w * 0.7 && h < page_h * 0.3 {
            out.push(rect);
        }
    }
    out
}

fn grow_axis(src: &[bool], cw: usize, ch: usize, r: usize, horizontal: bool) -> Vec<bool> {
    let mut out = vec![false; cw * ch];
    for y in 0..ch {
        for x in 0..cw {
            if !src[y * cw + x] {
                continue;
            }
            if horizontal {
                out[y * cw + x.saturating_sub(r)..y * cw + (x + r + 1).min(cw)].fill(true);
            } else {
                for k in y.saturating_sub(r)..(y + r + 1).min(ch) {
                    out[k * cw + x] = true;
                }
            }
        }
    }
    out
}

fn grow(src: &[bool], cw: usize, ch: usize, r: usize, horizontal: bool) -> Vec<bool> {
    grow_axis(src, cw, ch, r, horizontal)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page() -> Image {
        Image { width: 600, height: 800, rgb: vec![255; 600 * 800 * 3] }
    }

    #[test]
    fn scribble_is_found_but_rule_and_covered_text_are_not() {
        let mut img = page();
        // Formularlinie quer über die Seite
        img.fill(50, 400, 550, 401, [0, 0, 0]);
        // „Unterschrift“: wellige Linie
        for x in 100..220i64 {
            let y = 300 + ((x as f32 / 6.0).sin() * 14.0) as i64;
            img.fill(x, y, x + 1, y + 1, [20, 20, 120]);
        }
        // Text, der bereits erkannt wurde
        img.fill(100, 100, 160, 112, [0, 0, 0]);
        let covered = [Rect { left: 95.0, top: 95.0, right: 165.0, bottom: 116.0 }];
        let found = blobs(&img, 1.0, &covered);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].left < 110.0 && found[0].right > 210.0 && found[0].top > 270.0 && found[0].bottom < 340.0);
    }

    #[test]
    fn photo_with_windows_is_not_a_document() {
        // Foto einer Häuserzeile: Himmel, Fassaden mit Textur, dunkle Fenster.
        let (w, h) = (600usize, 450usize);
        let mut img = Image { width: w as u32, height: h as u32, rgb: vec![0; w * h * 3] };
        let mut seed = 12345u32;
        for y in 0..h {
            for x in 0..w {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                let noise = (seed >> 24) as i32 % 30 - 15;
                let base: [i32; 3] = if y < 120 { [110, 150, 210] } else if x < 300 { [225, 170, 90] } else { [120, 115, 110] };
                for c in 0..3 {
                    img.rgb[(y * w + x) * 3 + c] = (base[c] + noise).clamp(0, 255) as u8;
                }
            }
        }
        for row in 0..3 {
            for col in 0..5 {
                let (x, y) = (30 + col * 55, 140 + row * 90);
                img.fill(x, y, x + 25, y + 45, [30, 35, 45]);
            }
        }
        assert!(!looks_like_document(&img));
        assert!(blobs(&img, 1.0, &[]).is_empty());
        assert!(looks_like_document(&page()));
    }
}
