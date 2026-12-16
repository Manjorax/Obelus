"""Read and render PDF pages without retaining native PDF objects in exports."""
from contextlib import closing
from ctypes import byref, c_int
from dataclasses import dataclass

import pypdfium2 as pdfium
from pypdfium2 import raw


@dataclass(frozen=True)
class Box:
    left: float
    top: float
    right: float
    bottom: float

    def union(self, other):
        return Box(min(self.left, other.left), min(self.top, other.top),
                   max(self.right, other.right), max(self.bottom, other.bottom))

    def intersects(self, other):
        return (self.left < other.right and self.right > other.left
                and self.top < other.bottom and self.bottom > other.top)

    def within(self, width, height):
        return Box(max(0, self.left), max(0, self.top), min(width, self.right), min(height, self.bottom))

    @property
    def empty(self):
        return self.right <= self.left or self.bottom <= self.top


@dataclass
class Segment:
    text: str
    box: Box


def native_lines(page):
    width, height = (round(value * 16) for value in page.get_size())
    lines = []
    row = []
    chars = []
    box = None

    def finish_word():
        nonlocal box
        if chars and box is not None:
            row.append(Segment("".join(chars), box))
        chars.clear()
        box = None

    with closing(page.get_textpage()) as text:
        for index in range(text.count_chars()):
            value = raw.FPDFText_GetUnicode(text, index)
            char = chr(value) if 0 < value <= 0x10FFFF else ""
            if not char or char.isspace():
                finish_word()
                if char in ("\r", "\n") and row:
                    lines.append(row)
                    row = []
                continue
            try:
                left, bottom, right, top = text.get_charbox(index)
            except pdfium.PdfiumError:
                continue
            x0, y0, x1, y1 = c_int(), c_int(), c_int(), c_int()
            corners = (
                raw.FPDF_PageToDevice(page, 0, 0, width, height, 0, left, bottom, byref(x0), byref(y0)),
                raw.FPDF_PageToDevice(page, 0, 0, width, height, 0, right, top, byref(x1), byref(y1)),
            )
            if not all(corners):
                continue
            glyph = Box(min(x0.value, x1.value) / 16, min(y0.value, y1.value) / 16,
                        max(x0.value, x1.value) / 16, max(y0.value, y1.value) / 16)
            chars.append(char)
            box = glyph if box is None else box.union(glyph)
        finish_word()
        if row:
            lines.append(row)
    return lines


def render_page(page, scale):
    with closing(page.render(scale=scale, draw_annots=True)) as bitmap:
        return bitmap.to_pil().convert("RGB")
