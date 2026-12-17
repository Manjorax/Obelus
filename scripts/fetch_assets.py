"""Lädt die mitgelieferten Laufzeitdateien für Windows x64 nach src-tauri/resources.

Aufruf (nur Python-Standardbibliothek): python scripts/fetch_assets.py
Optional: --no-hand überspringt das Handschriftmodell (+48 MB Download, 63 MB entpackt).
Optional: --platform linux lädt PDFium für Linux (nur für Tests auf Entwicklungsrechnern).
"""
import hashlib
import io
import json
import sys
import tarfile
from pathlib import Path, PurePosixPath
from urllib.request import urlopen
from zipfile import ZipFile

RES = Path(__file__).resolve().parent.parent / "src-tauri" / "resources"

PDFIUM_TAG = "chromium%2F8206"  # PDFium 161.0.8206.0, BSD-3-Clause / Apache-2.0
PDFIUM_WIN_SHA256 = "6b24b1d1247e2471ef90042546ec8500bffc3d6948b03c367bc148e87dd45489"
LLAMA_TAG = "b13373"
LLAMA_ZIP = f"llama-{LLAMA_TAG}-bin-win-cpu-x64.zip"
LLAMA_SHA256 = "0d3eefe9dde53825fd060ed2040deca259a031068a1a3ea0c0c2b74a216f875a"
# OCR: PP-OCRv4-Erkennung (Zeilen finden) aus dem RapidOCR-Paket, PP-OCRv5-Latein-Erkennung (liest Umlaute und ß).
RAPIDOCR_WHEEL = "rapidocr_onnxruntime-1.4.4-py3-none-any.whl"
RAPIDOCR_SHA256 = "971d7d5f223a7a808662229df1ef69893809d8457d834e6373d3854bc1782cbf"
LATIN_BASE = "https://www.modelscope.cn/models/RapidAI/RapidOCR/resolve/v3.4.0/"
LATIN_REC = LATIN_BASE + "onnx/PP-OCRv5/rec/latin_PP-OCRv5_rec_mobile_infer.onnx"
LATIN_REC_SHA256 = "b20bd37c168a570f583afbc8cd7925603890efbcdc000a59e22c269d160b5f5a"
LATIN_DICT = LATIN_BASE + "paddle/PP-OCRv5/rec/latin_PP-OCRv5_rec_mobile_infer/ppocrv5_latin_dict.txt"
# Optionales Handschriftmodell (TrOCR klein, deutsch, ONNX int8), erzeugt mit scripts/export_hand_model.py,
# als Anhang des Releases `hand-model-1` im Repo (Workflow `hand-model.yml` erzeugt es). Lizenz AFL-3.0, siehe THIRD_PARTY.md.
HAND_URL = "https://github.com/Manjorax/Schwest/releases/download/hand-model-1/hand-model-1.zip"
HAND_SHA256_URL = HAND_URL + ".sha256"  # Prüfsumme liegt als Anhang neben der ZIP (Workflow „Handschriftmodell“)
ORT_VERSION = "1.32.0"  # ONNX Runtime (MIT), Bibliothek aus dem offiziellen PyPI-Paket


def download(url, limit):
    with urlopen(url, timeout=120) as response:
        data = response.read(limit + 1)
    if len(data) > limit:
        raise SystemExit(f"Download zu groß: {url}")
    return data


def pdfium(platform):
    name = {"win": "pdfium-win-x64.tgz", "linux": "pdfium-linux-x64.tgz"}[platform]
    data = download(f"https://github.com/bblanchon/pdfium-binaries/releases/download/{PDFIUM_TAG}/{name}", 60_000_000)
    if platform == "win" and hashlib.sha256(data).hexdigest() != PDFIUM_WIN_SHA256:
        raise SystemExit("Prüfsumme der PDFium-Bibliothek stimmt nicht.")
    wanted = {"win": ("bin/pdfium.dll", "pdfium.dll"), "linux": ("lib/libpdfium.so", "libpdfium.so")}[platform]
    with tarfile.open(fileobj=io.BytesIO(data)) as tar:
        (RES / wanted[1]).write_bytes(tar.extractfile(wanted[0]).read())
        (RES / "licenses").mkdir(exist_ok=True)
        (RES / "licenses" / "PDFium-LICENSE.txt").write_bytes(tar.extractfile("LICENSE").read())


def llama():
    data = download(f"https://github.com/ggml-org/llama.cpp/releases/download/{LLAMA_TAG}/{LLAMA_ZIP}", 80_000_000)
    if hashlib.sha256(data).hexdigest() != LLAMA_SHA256:
        raise SystemExit("Prüfsumme der llama.cpp-Laufzeit stimmt nicht.")
    target = RES / "llama_runtime"
    target.mkdir(parents=True, exist_ok=True)
    seen = set()
    with ZipFile(io.BytesIO(data)) as archive:
        for item in archive.infolist():
            name = PurePosixPath(item.filename).name
            dll = name.lower().endswith(".dll") and (not name.startswith("llama-") or name in ("llama-common.dll", "llama-server-impl.dll"))
            if item.is_dir() or not (name == "llama-server.exe" or dll or name.startswith("LICENSE")):
                continue
            if name in seen:
                raise SystemExit(f"Mehrdeutige Datei in der Laufzeit: {name}")
            seen.add(name)
            (target / name).write_bytes(archive.read(item))
    if "llama-server.exe" not in seen:
        raise SystemExit("llama-server.exe fehlt im Archiv.")
    (target / "LICENSE-llama.cpp.txt").write_bytes(
        download(f"https://raw.githubusercontent.com/ggml-org/llama.cpp/{LLAMA_TAG}/LICENSE", 100_000))


def ocr():
    target = RES / "ocr"
    target.mkdir(parents=True, exist_ok=True)
    wheel = download(f"https://pypi.org/pypi/rapidocr-onnxruntime/1.4.4/json", 1_000_000)
    entry = next(f for f in json.loads(wheel)["urls"] if f["filename"] == RAPIDOCR_WHEEL)
    data = download(entry["url"], 40_000_000)
    if hashlib.sha256(data).hexdigest() != RAPIDOCR_SHA256:
        raise SystemExit("Prüfsumme des RapidOCR-Pakets stimmt nicht.")
    with ZipFile(io.BytesIO(data)) as archive:
        (target / "det.onnx").write_bytes(archive.read("rapidocr_onnxruntime/models/ch_PP-OCRv4_det_infer.onnx"))
    rec = download(LATIN_REC, 40_000_000)
    if hashlib.sha256(rec).hexdigest() != LATIN_REC_SHA256:
        raise SystemExit("Prüfsumme des Latein-Erkennungsmodells stimmt nicht.")
    (target / "rec.onnx").write_bytes(rec)
    words = download(LATIN_DICT, 1_000_000)
    text = words.decode("utf-8")
    if "ü" not in text or "ß" not in text or text.count("\n") < 200:
        raise SystemExit("Die Zeichenliste des OCR-Modells ist unerwartet.")
    (target / "dict.txt").write_bytes(words)


def hand():
    """Lädt das optionale Handschriftmodell nach ocr/hand (Prüfsumme wird geprüft)."""
    try:
        data = download(HAND_URL, 80_000_000)
        expected = download(HAND_SHA256_URL, 1000).decode().strip()
    except OSError as error:  # Release noch nicht veröffentlicht oder offline: Schwest läuft auch ohne das Modell
        print(f"Hinweis: Handschriftmodell nicht geladen ({error}). Schwest läuft ohne; Erzeugen mit scripts/export_hand_model.py.")
        return
    if hashlib.sha256(data).hexdigest() != expected:
        raise SystemExit("Prüfsumme des Handschriftmodells stimmt nicht.")
    target = RES / "ocr" / "hand"
    target.mkdir(parents=True, exist_ok=True)
    with ZipFile(io.BytesIO(data)) as archive:
        for name in ("encoder.onnx", "decoder.onnx", "vocab.txt", "LICENSE-hand-model.txt"):
            (target / name).write_bytes(archive.read(name))


def onnxruntime(platform):
    """Lädt die ONNX-Runtime-Bibliothek (wird zur Laufzeit geladen) aus dem PyPI-Rad."""
    tag = {"win": "win_amd64", "linux": "manylinux_2_28_x86_64"}[platform]
    info = json.loads(download(f"https://pypi.org/pypi/onnxruntime/{ORT_VERSION}/json", 1_000_000))
    entry = next(f for f in info["urls"] if "-cp312-" in f["filename"] and f["filename"].endswith(f"{tag}.whl"))
    data = download(entry["url"], 80_000_000)
    if hashlib.sha256(data).hexdigest() != entry["digests"]["sha256"]:
        raise SystemExit("Prüfsumme der ONNX Runtime stimmt nicht.")
    wanted = {"win": ("onnxruntime/capi/onnxruntime.dll", "onnxruntime.dll"),
              "linux": (f"onnxruntime/capi/libonnxruntime.so.{ORT_VERSION}", "libonnxruntime.so")}[platform]
    with ZipFile(io.BytesIO(data)) as archive:
        (RES / wanted[1]).write_bytes(archive.read(wanted[0]))
        (RES / "licenses").mkdir(exist_ok=True)
        notice = next((n for n in archive.namelist() if n.endswith("LICENSE")), None)
        if notice:
            (RES / "licenses" / "ONNXRuntime-LICENSE.txt").write_bytes(archive.read(notice))


if __name__ == "__main__":
    platform = sys.argv[sys.argv.index("--platform") + 1] if "--platform" in sys.argv else "win"
    RES.mkdir(parents=True, exist_ok=True)
    pdfium(platform)
    if platform == "win":
        llama()
    onnxruntime(platform)
    ocr()
    if "--no-hand" not in sys.argv:
        hand()
    print("Fertig:", *sorted(str(p.relative_to(RES)) for p in RES.rglob("*") if p.is_file()), sep="\n  ")
