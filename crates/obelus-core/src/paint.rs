//! Zeichnet Schwärzungen und Platzhalter in Seitenbilder.
use crate::pages::Image;
use ab_glyph::{Font, FontRef, PxScale, ScaleFont};

const FONT: &[u8] = include_bytes!("../assets/label.ttf");

/// Schwärzt ein Rechteck (Pixel, Grenzen inklusive).
pub fn black_box(img: &mut Image, left: i64, top: i64, right: i64, bottom: i64) {
    img.blacken(left, top, right, bottom);
}

/// Ersetzt ein Rechteck durch ein weißes Feld mit schwarzem Rand und zentriertem Platzhaltertext.
pub fn label_box(img: &mut Image, left: i64, top: i64, right: i64, bottom: i64, label: &str) {
    let (w, h) = ((right - left + 1).max(1), (bottom - top + 1).max(1));
    // Weißes Feld mit schwarzem Rand.
    let border = (h / 12).clamp(1, 3);
    img.fill(left, top, right, bottom, [0, 0, 0]);
    img.fill(left + border, top + border, right - border, bottom - border, [255, 255, 255]);
    // Lässt sich die eingebettete Schrift nicht laden, bleibt das Feld ohne Text (kein Absturz, nichts bleibt sichtbar).
    let Ok(font) = FontRef::try_from_slice(FONT) else { return };
    let mut size = ((h - 2 * border) as f32 * 0.72).max(6.0);
    let width_at = |size: f32| -> f32 {
        let scaled = font.as_scaled(PxScale::from(size));
        label.chars().map(|c| scaled.h_advance(font.glyph_id(c))).sum()
    };
    let available = (w - 2 * border - 4).max(1) as f32;
    let needed = width_at(size);
    if needed > available {
        size = (size * available / needed).max(4.0);
    }
    let scaled = font.as_scaled(PxScale::from(size));
    let text_w = width_at(size);
    let mut x = left as f32 + (w as f32 - text_w) / 2.0;
    let baseline = top as f32 + (h as f32 + scaled.ascent() + scaled.descent()) / 2.0;
    for c in label.chars() {
        let id = font.glyph_id(c);
        let glyph = id.with_scale_and_position(PxScale::from(size), ab_glyph::point(x, baseline));
        if let Some(outline) = font.outline_glyph(glyph) {
            let b = outline.px_bounds();
            outline.draw(|gx, gy, coverage| {
                let (px, py) = (b.min.x as i64 + gx as i64, b.min.y as i64 + gy as i64);
                img.blend_black(px, py, coverage);
            });
        }
        x += scaled.h_advance(id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_font_loads_and_label_box_draws_text() {
        assert!(FontRef::try_from_slice(FONT).is_ok());
        let mut img = Image { width: 200, height: 60, rgb: vec![200; 200 * 60 * 3] };
        label_box(&mut img, 10, 10, 189, 49, "Person 1");
        let dark = (0..200 * 60).filter(|i| img.rgb[i * 3] < 100).count();
        assert!(dark > 300, "Rand und Text müssen gezeichnet sein");
        assert_eq!(img.rgb[(30 * 200 + 15) * 3], 255, "Innenfläche ist weiß");
    }
}
