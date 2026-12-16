"""End-to-end export smoke test using synthetic data and a model stand-in."""
from pathlib import Path
import tempfile

import pymupdf as pdf

from redaction import Cancelled, make_ocr, redact


def run():
    with tempfile.TemporaryDirectory() as work:
        source = Path(work) / "probe.pdf"
        with pdf.open() as doc:
            page = doc.new_page(width=400, height=230)
            page.insert_text((32, 90), "Testperson Ada Beispiel", fontsize=18)
            page.insert_text((32, 125), "ada@example.org", fontsize=18)
            page.insert_text((32, 165), "Freigabe", fontsize=17)
            raster = page.get_pixmap(matrix=pdf.Matrix(3, 3))
            scan = doc.new_page(width=400, height=230)
            scan.insert_image(scan.rect, pixmap=raster)
            scan.set_rotation(90)
            doc.embfile_add("secret.txt", b"hidden original")
            doc.set_metadata({"author": "private source"})
            doc.save(source)

        ocr = make_ocr()
        calls = []

        def detector(text):
            calls.append(text)
            return ["Ada Beispiel"] if "Ada Beispiel" in text else []

        target, boxes, missed, unread = redact(source, work, detector, ocr)
        assert any("Ada Beispiel" in call for call in calls), calls
        assert len(calls) >= 2, calls
        assert boxes >= 4 and missed == 0 and unread == 0, (boxes, missed, unread, calls)
        with pdf.open(target) as output:
            assert len(output) == 2 and output[1].rect.height > output[1].rect.width
            assert output.embfile_count() == 0
            assert not output.metadata.get("author")
            assert all(not page.get_text() and len(page.get_images()) == 1 for page in output)
            pixels = output[0].get_pixmap()
            assert max(pixels.pixel(145, 83)) < 30, pixels.pixel(145, 83)
            assert max(pixels.pixel(60, 120)) < 30, pixels.pixel(60, 120)
            assert min(pixels.pixel(15, 100)) > 240

        before = set(Path(work).iterdir())
        try:
            redact(source, work, detector, ocr, cancelled=lambda: True)
        except Cancelled:
            assert set(Path(work).iterdir()) == before
        else:
            raise AssertionError("Cancellation exported a file")


if __name__ == "__main__":
    run()
