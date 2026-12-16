"""End-to-end export smoke test using synthetic data and a model stand-in."""
import hashlib
from io import BytesIO
import json
from pathlib import Path
import subprocess
import sys
import tempfile
from unittest.mock import patch

import pymupdf as pdf

from bundled_gemma import ensure_model, local_gemma, runtime_executable
from ollama_setup import prepare
from openai_backend import OpenAIEndpoint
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
        with pdf.open() as original:
            page = original.new_page(width=400, height=260)
            page.insert_text((32, 58), "ID-Nr. AB-55019", fontsize=18)
            page.insert_text((32, 105), "Registrierungsnummer:", fontsize=18)
            page.insert_text((32, 128), "HRB 120889", fontsize=18)
            page.insert_text((32, 175), "Reg.-Nr. DE-38452", fontsize=18)
            original.save(source)
        target, boxes, *_ = redact(source, work, lambda text: [], lambda image: ([], None))
        assert boxes >= 4, boxes
        with pdf.open(target) as output:
            visual = output[0].get_pixmap()
            for point in [(111, 51), (55, 121), (144, 168)]:
                assert max(visual.pixel(*point)) < 30, (point, visual.pixel(*point))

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

        # Test a scanner-style PDF with no source text layer.
        scan_source = Path(work) / "nur-bild.pdf"
        with pdf.open() as image_only:
            page = image_only.new_page(width=400, height=230)
            page.insert_image(page.rect, pixmap=raster)
            assert not page.get_text()
            image_only.save(scan_source)
        calls.clear()
        stages = []
        searchable, count, missed, unread = redact(
            scan_source, work, detector, ocr, searchable=True,
            ocr_progress=lambda page, total: stages.append((page, total)),
        )
        assert any("Ada Beispiel" in call for call in calls), calls
        assert count >= 2 and not missed and not unread, (count, missed, unread)
        assert stages == [(1, 1)]
        with pdf.open(searchable) as output:
            page = output[0]
            text = page.get_text()
            assert "Freigabe" in text, text
            assert "Ada" not in text and "Beispiel" not in text and "example.org" not in text, text
            assert page.search_for("Freigabe")
            assert max(page.get_pixmap().pixel(145, 83)) < 30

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
