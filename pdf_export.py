"""Stream sanitized page images and optional invisible OCR text to PDF."""
from io import BytesIO
from itertools import groupby


class ImagePDF:
    """Write one JPEG per page without retaining the source or previous page images."""
    def __init__(self, stream):
        self.stream = stream
        self.offsets = {}
        self.pages = []
        self.next_number = 3
        self.glyph = None
        self.stream.write(b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n")

    def object(self, number, content, data=None):
        self.offsets[number] = self.stream.tell()
        self.stream.write(f"{number} 0 obj\n".encode())
        self.stream.write(content)
        if data is not None:
            self.stream.write(b"\nstream\n")
            self.stream.write(data)
            self.stream.write(b"\nendstream")
        self.stream.write(b"\nendobj\n")

    def reserve(self):
        number = self.next_number
        self.next_number += 1
        return number

    def stream_object(self, number, data):
        self.object(number, f"<< /Length {len(data)} >>".encode(), data)

    def searchable_font(self, chars):
        """Map one-byte glyph codes to Unicode. Glyphs have width and no artwork."""
        if self.glyph is None:
            self.glyph = self.reserve()
            self.stream_object(self.glyph, b"1000 0 d0")
        font = self.reserve()
        cmap = self.reserve()
        glyph_names = " ".join(f"/g{i}" for i in range(1, len(chars) + 1))
        glyphs = " ".join(f"/g{i} {self.glyph} 0 R" for i in range(1, len(chars) + 1))
        widths = " ".join("1000" for _ in chars)
        self.object(font, (
            f"<< /Type /Font /Subtype /Type3 /FontBBox [0 -200 1000 800]"
            f" /FontMatrix [.001 0 0 .001 0 0] /CharProcs << {glyphs} >>"
            f" /Encoding << /Type /Encoding /Differences [1 {glyph_names}] >>"
            f" /FirstChar 1 /LastChar {len(chars)} /Widths [{widths}] /Resources << >> /ToUnicode {cmap} 0 R >>"
        ).encode())
        mapping = [f"<{index:02X}> <{char.encode('utf-16-be', errors='replace').hex()}>"
                   for index, char in enumerate(chars, 1)]
        chunks = []
        for start in range(0, len(mapping), 100):
            block = mapping[start:start + 100]
            chunks += [f"{len(block)} beginbfchar", *block, "endbfchar"]
        data = "\n".join([
            "/CIDInit /ProcSet findresource begin", "12 dict begin", "begincmap",
            "/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def",
            "/CMapName /SchwestOCR def", "/CMapType 2 def",
            "1 begincodespacerange", "<00> <FF>", "endcodespacerange",
            *chunks, "endcmap", "CMapName currentdict /CMap defineresource pop", "end", "end",
        ]).encode()
        self.stream_object(cmap, data)
        return font

    def text_layer(self, text, height):
        chars = list(dict.fromkeys("".join(item.text for item in text)))
        fonts = []
        codes = {}
        for start in range(0, len(chars), 255):
            group = chars[start:start + 255]
            font_name = f"F{len(fonts)}"
            fonts.append(f"/{font_name} {self.searchable_font(group)} 0 R")
            codes.update({char: (font_name, i) for i, char in enumerate(group, 1)})
        lines = []
        for item in text:
            box = item.box
            size = box.bottom - box.top
            stretch = (box.right - box.left) / (size * len(item.text))
            baseline = height - box.top - size * 0.8
            lines.append(f"BT 3 Tr {stretch:.8f} 0 0 1 {box.left:.4f} {baseline:.4f} Tm")
            for font_name, group in groupby(item.text, key=lambda char: codes[char][0]):
                word = bytes(codes[char][1] for char in group).hex()
                lines.append(f"/{font_name} {size:.4f} Tf <{word}> Tj")
            lines.append("ET")
        resources = " /Font << " + " ".join(fonts) + " >>" if fonts else ""
        return resources, "\n".join(lines).encode()

    def add(self, image, width, height, text=()):
        page = self.reserve()
        self.pages.append(page)
        image_id = self.reserve()
        contents_id = self.reserve()
        buffer = BytesIO()
        image.save(buffer, format="JPEG", quality=94, subsampling=0)
        data = buffer.getbuffer()
        self.object(image_id, (
            f"<< /Type /XObject /Subtype /Image /Width {image.width} /Height {image.height}"
            f" /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length {len(data)} >>"
        ).encode(), data)
        command = f"q {width:.4f} 0 0 {height:.4f} 0 0 cm /Im0 Do Q\n".encode()
        fonts, layer = self.text_layer(text, height)
        self.stream_object(contents_id, command + layer)
        self.object(page, (
            f"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {width:.4f} {height:.4f}]"
            f" /Resources << /XObject << /Im0 {image_id} 0 R >>{fonts} >> /Contents {contents_id} 0 R >>"
        ).encode())

    def finish(self):
        self.object(1, b"<< /Type /Catalog /Pages 2 0 R >>")
        kids = " ".join(f"{page} 0 R" for page in self.pages)
        self.object(2, f"<< /Type /Pages /Count {len(self.pages)} /Kids [{kids}] >>".encode())
        start = self.stream.tell()
        count = len(self.offsets) + 1
        self.stream.write(f"xref\n0 {count}\n0000000000 65535 f \n".encode())
        for number in range(1, count):
            offset = self.offsets[number]
            if offset > 9_999_999_999:
                raise RuntimeError("Die Ausgabe übersteigt die unterstützte PDF-Größe.")
            self.stream.write(f"{offset:010} 00000 n \n".encode())
        self.stream.write(f"trailer\n<< /Size {count} /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n".encode())
