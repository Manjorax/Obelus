"""Lädt die mitgelieferten Laufzeitdateien für Windows x64 nach src-tauri/resources.

Aufruf (nur Python-Standardbibliothek): python scripts/fetch_assets.py
Optional: --platform linux lädt PDFium für Linux (nur für Tests auf Entwicklungsrechnern).
"""
import hashlib
import io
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
OCR_MODELS = ("text-detection.rten", "text-recognition.rten")  # ocrs, MIT/Apache-2.0
OCR_URL = "https://ocrs-models.s3-accelerate.amazonaws.com/"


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
    for name in OCR_MODELS:
        data = download(OCR_URL + name, 40_000_000)
        if len(data) < 1_000_000:
            raise SystemExit(f"OCR-Modell {name} ist unerwartet klein.")
        (target / name).write_bytes(data)


if __name__ == "__main__":
    platform = sys.argv[sys.argv.index("--platform") + 1] if "--platform" in sys.argv else "win"
    RES.mkdir(parents=True, exist_ok=True)
    pdfium(platform)
    if platform == "win":
        llama()
        ocr()
    print("Fertig:", *sorted(str(p.relative_to(RES)) for p in RES.rglob("*") if p.is_file()), sep="\n  ")
