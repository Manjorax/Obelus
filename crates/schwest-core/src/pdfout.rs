//! Schreibt bereinigte Seitenbilder und optional unsichtbaren OCR-Text als PDF.
use crate::geom::Segment;
use crate::lang::tr;
use crate::{Error, Result};
use std::collections::HashMap;
use std::io::Write;

pub struct ImagePdf<W: Write> {
    out: W,
    pos: u64,
    offsets: HashMap<u32, u64>,
    pages: Vec<u32>,
    next: u32,
    glyph: Option<u32>,
}

impl<W: Write> ImagePdf<W> {
    pub fn new(out: W) -> Result<Self> {
        let mut pdf = Self { out, pos: 0, offsets: HashMap::new(), pages: vec![], next: 3, glyph: None };
        pdf.raw(b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n")?;
        Ok(pdf)
    }

    fn raw(&mut self, data: &[u8]) -> Result<()> {
        self.out.write_all(data)?;
        self.pos += data.len() as u64;
        Ok(())
    }

    fn object(&mut self, number: u32, content: &[u8], stream: Option<&[u8]>) -> Result<()> {
        self.offsets.insert(number, self.pos);
        self.raw(format!("{number} 0 obj\n").as_bytes())?;
        self.raw(content)?;
        if let Some(data) = stream {
            self.raw(b"\nstream\n")?;
            self.raw(data)?;
            self.raw(b"\nendstream")?;
        }
        self.raw(b"\nendobj\n")
    }

    fn reserve(&mut self) -> u32 {
        self.next += 1;
        self.next - 1
    }

    fn stream_object(&mut self, number: u32, data: &[u8]) -> Result<()> {
        self.object(number, format!("<< /Length {} >>", data.len()).as_bytes(), Some(data))
    }

    /// Ordnet Ein-Byte-Glyphen Unicode zu. Die Glyphen haben Breite, aber keine Zeichnung.
    fn searchable_font(&mut self, chars: &[char]) -> Result<u32> {
        let glyph = match self.glyph {
            Some(g) => g,
            None => {
                let g = self.reserve();
                self.stream_object(g, b"1000 0 d0")?;
                self.glyph = Some(g);
                g
            }
        };
        let (font, cmap) = (self.reserve(), self.reserve());
        let n = chars.len();
        let names: Vec<String> = (1..=n).map(|i| format!("/g{i}")).collect();
        let procs: Vec<String> = (1..=n).map(|i| format!("/g{i} {glyph} 0 R")).collect();
        let widths = vec!["1000"; n].join(" ");
        self.object(font, format!(
            "<< /Type /Font /Subtype /Type3 /FontBBox [0 -200 1000 800] /FontMatrix [.001 0 0 .001 0 0] \
             /CharProcs << {} >> /Encoding << /Type /Encoding /Differences [1 {}] >> \
             /FirstChar 1 /LastChar {n} /Widths [{widths}] /Resources << >> /ToUnicode {cmap} 0 R >>",
            procs.join(" "), names.join(" ")).as_bytes(), None)?;
        let mapping: Vec<String> = chars.iter().enumerate().map(|(i, c)| {
            let mut buf = [0u16; 2];
            let hex: String = c.encode_utf16(&mut buf).iter().map(|u| format!("{u:04X}")).collect();
            format!("<{:02X}> <{hex}>", i + 1)
        }).collect();
        let mut body = vec![
            "/CIDInit /ProcSet findresource begin".to_string(), "12 dict begin".into(), "begincmap".into(),
            "/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def".into(),
            "/CMapName /SchwestOCR def".into(), "/CMapType 2 def".into(),
            "1 begincodespacerange".into(), "<00> <FF>".into(), "endcodespacerange".into(),
        ];
        for block in mapping.chunks(100) {
            body.push(format!("{} beginbfchar", block.len()));
            body.extend(block.iter().cloned());
            body.push("endbfchar".into());
        }
        body.extend(["endcmap".into(), "CMapName currentdict /CMap defineresource pop".into(), "end".into(), "end".into()]);
        self.stream_object(cmap, body.join("\n").as_bytes())?;
        Ok(font)
    }

    fn text_layer(&mut self, text: &[Segment], height: f32) -> Result<(String, Vec<u8>)> {
        let mut chars: Vec<char> = Vec::new();
        for c in text.iter().flat_map(|s| s.text.chars()) {
            if !chars.contains(&c) {
                chars.push(c);
            }
        }
        let mut fonts = Vec::new();
        let mut codes: HashMap<char, (usize, u8)> = HashMap::new();
        for (group_index, group) in chars.chunks(255).enumerate() {
            let font = self.searchable_font(group)?;
            fonts.push(format!("/F{group_index} {font} 0 R"));
            for (i, c) in group.iter().enumerate() {
                codes.insert(*c, (group_index, i as u8 + 1));
            }
        }
        let mut lines = Vec::new();
        for item in text {
            let r = item.rect;
            let size = r.bottom - r.top;
            let count = item.text.chars().count() as f32;
            if size <= 0.0 || count == 0.0 {
                continue;
            }
            let stretch = (r.right - r.left) / (size * count);
            let baseline = height - r.top - size * 0.8;
            lines.push(format!("BT 3 Tr {stretch:.8} 0 0 1 {:.4} {baseline:.4} Tm", r.left));
            let mut run: Vec<char> = Vec::new();
            let mut current = usize::MAX;
            let flush = |run: &mut Vec<char>, current: usize, lines: &mut Vec<String>| {
                if !run.is_empty() {
                    let hex: String = run.iter().map(|c| format!("{:02x}", codes[c].1)).collect();
                    lines.push(format!("/F{current} {size:.4} Tf <{hex}> Tj"));
                    run.clear();
                }
            };
            for c in item.text.chars() {
                let group = codes[&c].0;
                if group != current {
                    flush(&mut run, current, &mut lines);
                    current = group;
                }
                run.push(c);
            }
            flush(&mut run, current, &mut lines);
            lines.push("ET".into());
        }
        let resources = if fonts.is_empty() { String::new() } else { format!(" /Font << {} >>", fonts.join(" ")) };
        Ok((resources, lines.join("\n").into_bytes()))
    }

    /// Fügt eine Seite hinzu. `rgb` enthält Breite*Höhe*3 Bytes.
    pub fn add(&mut self, rgb: &[u8], px_w: u32, px_h: u32, width: f32, height: f32, text: &[Segment]) -> Result<()> {
        let page = self.reserve();
        self.pages.push(page);
        let (image, contents) = (self.reserve(), self.reserve());
        let mut jpeg = Vec::new();
        let mut encoder = jpeg_encoder::Encoder::new(&mut jpeg, 94);
        encoder.set_sampling_factor(jpeg_encoder::SamplingFactor::F_1_1);
        encoder
            .encode(rgb, px_w as u16, px_h as u16, jpeg_encoder::ColorType::Rgb)
            .map_err(|e| Error::msg(format!("Bild nicht kodierbar: {e}")))?;
        self.object(image, format!(
            "<< /Type /XObject /Subtype /Image /Width {px_w} /Height {px_h} /ColorSpace /DeviceRGB \
             /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>", jpeg.len()).as_bytes(), Some(&jpeg))?;
        let (fonts, layer) = self.text_layer(text, height)?;
        let mut content = format!("q {width:.4} 0 0 {height:.4} 0 0 cm /Im0 Do Q\n").into_bytes();
        content.extend(layer);
        self.stream_object(contents, &content)?;
        self.object(page, format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {width:.4} {height:.4}] \
             /Resources << /XObject << /Im0 {image} 0 R >>{fonts} >> /Contents {contents} 0 R >>").as_bytes(), None)
    }

    pub fn finish(mut self) -> Result<W> {
        self.object(1, b"<< /Type /Catalog /Pages 2 0 R >>", None)?;
        let kids: Vec<String> = self.pages.iter().map(|p| format!("{p} 0 R")).collect();
        self.object(2, format!("<< /Type /Pages /Count {} /Kids [{}] >>", self.pages.len(), kids.join(" ")).as_bytes(), None)?;
        let start = self.pos;
        let count = self.offsets.len() as u32 + 1;
        self.raw(format!("xref\n0 {count}\n0000000000 65535 f \n").as_bytes())?;
        for n in 1..count {
            let offset = self.offsets[&n];
            if offset > 9_999_999_999 {
                return Err(Error::msg(tr("Die Ausgabe übersteigt die unterstützte PDF-Größe.", "The output exceeds the supported PDF size.")));
            }
            self.raw(format!("{offset:010} 00000 n \n").as_bytes())?;
        }
        self.raw(format!("trailer\n<< /Size {count} /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n").as_bytes())?;
        self.out.flush()?;
        Ok(self.out)
    }
}
