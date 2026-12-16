"""End-to-end export smoke test using synthetic data and a model stand-in."""
from contextlib import closing
import hashlib
from io import BytesIO
import json
from pathlib import Path
import subprocess
import sys
import tempfile
from unittest.mock import patch

import pypdfium2 as pdfium
from pypdf import PdfReader, PdfWriter
from reportlab.lib.utils import ImageReader
from reportlab.pdfgen.canvas import Canvas

from bundled_gemma import ensure_model, local_gemma, runtime_executable
from ollama_setup import prepare
from openai_backend import OpenAIEndpoint
from pdf_pages import render_page
from redaction import Cancelled, MODELS, Ollama, make_ocr, redact


def run():
    if getattr(sys, "frozen", False):
        result = subprocess.run([str(runtime_executable()), "--version"], capture_output=True, timeout=30)
        assert result.returncode == 0, (result.returncode, result.stdout, result.stderr)

    with tempfile.TemporaryDirectory() as work:
        miniature = b"GGUF model download fixture"
        with patch("bundled_gemma.model_directory", return_value=Path(work)), \
                patch("bundled_gemma.MODEL_SIZE", len(miniature)), \
                patch("bundled_gemma.MODEL_SHA256", hashlib.sha256(miniature).hexdigest()), \
                patch("bundled_gemma.urlopen", return_value=BytesIO(miniature)) as download:
            cached = ensure_model(lambda: False, lambda status: None)
            assert cached.read_bytes() == miniature
            assert ensure_model(lambda: False, lambda status: None) == cached
            download.assert_called_once()

    with tempfile.TemporaryDirectory() as work:
        source = Path(work) / "identifiers.pdf"
        original = Canvas(str(source), pagesize=(400, 260))
        original.setFont("Helvetica", 18)
        original.drawString(32, 260 - 58, "ID-Nr. AB-55019")
        original.drawString(32, 260 - 105, "Registrierungsnummer:")
        original.drawString(32, 260 - 128, "HRB 120889")
        original.drawString(32, 260 - 175, "Reg.-Nr. DE-38452")
        original.save()
        target, boxes, *_ = redact(source, work, lambda text: [], lambda image: ([], None))
        assert boxes >= 4, boxes
        with pdfium.PdfDocument(target) as output, closing(output[0]) as page:
            visual = render_page(page, 1)
            for point in [(111, 51), (55, 121), (144, 168)]:
                assert max(visual.getpixel(point)) < 30, (point, visual.getpixel(point))

    assert Ollama("qwen3").model == "qwen3:latest"
    assert Ollama("hf.co/example/model:Q4_K_M").model == "hf.co/example/model:Q4_K_M"
    try:
        Ollama("example:cloud")
    except ValueError:
        pass
    else:
        raise AssertionError("A cloud-only model was accepted in local mode.")

    with patch.object(Ollama, "request", return_value={"models": [
        {"name": "qwen3:4b"},
        {"model": "ministral-3:3b"},
        {"name": "ministral-3:3b"},
        {"name": "cloud-alias:latest", "remote_model": "service"},
        {"name": "example:cloud"},
        {"name": None},
    ]}) as request:
        assert Ollama.installed_models() == ("ministral-3:3b", "qwen3:4b")
        request.assert_called_once_with("GET", "/api/tags", timeout=5)

    # A missing model must be fetched even when Ollama is already installed.
    with patch("ollama_setup.Ollama") as ollama, patch("ollama_setup.server_version", return_value=(0, 40, 0)), \
            patch("ollama_setup.pull") as pull_model, patch("ollama_setup.install") as install:
        ollama.return_value.available.return_value = False
        ollama.return_value.model = MODELS[0]
        prepare(MODELS[0], lambda: False, lambda detail: None)
        assert not install.called
        assert pull_model.call_args.args[0] == MODELS[0]
        ollama.return_value.check.assert_called_once()

    # Exercise Chat Completions, including a full base URL, authentication and JSON parsing.
    backend = OpenAIEndpoint("https://example.test/gateway/v1/", "local-model", "test-token")
    with patch("openai_backend.http.client.HTTPSConnection") as connect:
        connection = connect.return_value
        response = connection.getresponse.return_value
        response.status = 200
        response.read.return_value = json.dumps({
            "choices": [{"message": {"content": '{"stellen":["Ada Beispiel"]}'}, "finish_reason": "stop"}],
        }).encode()
        assert backend.detect("Testperson Ada Beispiel") == ["Ada Beispiel"]
        method, path, body, headers = connection.request.call_args.args
        assert (method, path) == ("POST", "/gateway/v1/chat/completions")
        assert headers["Authorization"] == "Bearer test-token"
        assert json.loads(body)["model"] == "local-model"
        assert "Ada Beispiel" in json.loads(body)["messages"][1]["content"]
        connection.close.assert_called_once()

    with tempfile.TemporaryDirectory() as work:
        source = Path(work) / "probe.pdf"
        base = BytesIO()
        fixture = Canvas(base, pagesize=(400, 230))
        fixture.setFont("Helvetica", 18)
        fixture.drawString(32, 140, "Testperson Ada Beispiel")
        fixture.drawString(32, 105, "ada@example.org")
        fixture.setFont("Helvetica", 17)
        fixture.drawString(32, 65, "Freigabe")
        fixture.save()
        with pdfium.PdfDocument(base.getvalue()) as rendered, closing(rendered[0]) as page:
            raster = render_page(page, 3)
        scan_source = Path(work) / "nur-bild.pdf"
        scan = Canvas(str(scan_source), pagesize=(400, 230))
        scan.drawImage(ImageReader(raster), 0, 0, width=400, height=230)
        scan.save()
        assert not PdfReader(scan_source).pages[0].extract_text()

        mixed = PdfWriter()
        mixed.add_page(PdfReader(base).pages[0])
        mixed.add_page(PdfReader(scan_source).pages[0].rotate(90))
        mixed.add_attachment("secret.txt", b"hidden original")
        mixed.add_metadata({"/Author": "private source"})
        mixed.write(source)

        ocr = make_ocr()
        calls = []

        def detector(text):
            calls.append(text)
            return ["Ada Beispiel"] if "Ada Beispiel" in text else []

        target, boxes, missed, unread = redact(source, work, detector, ocr)
        assert any("Ada Beispiel" in call for call in calls), calls
        assert len(calls) >= 2, calls
        assert boxes >= 4 and missed == 0 and unread == 0, (boxes, missed, unread, calls)
        output = PdfReader(target)
        assert len(output.pages) == 2 and output.pages[1].mediabox.height > output.pages[1].mediabox.width
        assert not output.attachments and not output.metadata
        assert all(not page.extract_text() and len(page.images) == 1 for page in output.pages)
        with pdfium.PdfDocument(target) as rendered, closing(rendered[0]) as page:
            pixels = render_page(page, 1)
            assert max(pixels.getpixel((145, 83))) < 30, pixels.getpixel((145, 83))
            assert max(pixels.getpixel((60, 120))) < 30, pixels.getpixel((60, 120))
            assert min(pixels.getpixel((15, 100))) > 240

        # Test a scanner-style PDF with no source text layer.
        calls.clear()
        stages = []
        searchable, count, missed, unread = redact(
            scan_source, work, detector, ocr, searchable=True,
            ocr_progress=lambda page, total: stages.append((page, total)),
        )
        assert any("Ada Beispiel" in call for call in calls), calls
        assert count >= 2 and not missed and not unread, (count, missed, unread)
        assert stages == [(1, 1)]
        with pdfium.PdfDocument(searchable) as output, closing(output[0]) as page:
            with closing(page.get_textpage()) as layer:
                text = layer.get_text_range()
                assert "Freigabe" in text, text
                assert "Ada" not in text and "Beispiel" not in text and "example.org" not in text, text
            assert max(render_page(page, 1).getpixel((145, 83))) < 30

        before = set(Path(work).iterdir())
        try:
            redact(source, work, detector, ocr, cancelled=lambda: True)
        except Cancelled:
            assert set(Path(work).iterdir()) == before
        else:
            raise AssertionError("Cancellation exported a file")


def live_gemma():
    with local_gemma(lambda: False, lambda detail: print(detail, flush=True)) as model:
        terms = model.detect("Kontakt der Testperson: ada.beispiel@example.org")
        assert any("ada.beispiel@example.org" in term for term in terms), terms
        print("Gemma 3 detected the synthetic address locally.", flush=True)


if __name__ == "__main__":
    if "--live-gemma" in sys.argv:
        live_gemma()
    elif "--live-ollama" in sys.argv:
        model = prepare(MODELS[0], lambda: False, lambda detail: print(detail, flush=True))
        assert isinstance(model, Ollama)
        terms = model.detect("Kontakt der Testperson: ada.beispiel@example.org")
        assert any("ada.beispiel@example.org" in term for term in terms), terms
    else:
        run()
