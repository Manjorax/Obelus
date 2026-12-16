# -*- mode: python ; coding: utf-8 -*-
from importlib.metadata import distributions
from pathlib import Path, PureWindowsPath

from PyInstaller.utils.hooks import collect_all, collect_dynamic_libs

ocr_data, ocr_binaries, ocr_imports = collect_all("rapidocr_onnxruntime")

runtime = Path("build/llama_runtime")
if not (runtime / "llama-server.exe").is_file():
    raise SystemExit("Run python fetch_llama_runtime.py before building Schwest.")

notices = [("LICENSE", "licenses/Schwest"), ("THIRD_PARTY.md", "licenses")]
for distribution in distributions():
    for item in distribution.files or ():
        parts = item.parts
        if not parts or not parts[0].endswith(".dist-info"):
            continue
        if len(parts) < 2 or not parts[1].lower().startswith(("license", "copying", "notice", "authors")):
            continue
        source = distribution.locate_file(item)
        if source.is_file():
            notices.append((str(source), str(Path("licenses/python", parts[0], *parts[1:-1]))))

analysis = Analysis(
    ["schwest.py"],
    binaries=ocr_binaries + collect_dynamic_libs("onnxruntime"),
    datas=ocr_data + [(str(runtime), "llama_runtime")] + notices,
    hiddenimports=ocr_imports,
    excludes=["sympy", "mpmath"],
)

# Neither OCR nor PDF rendering uses OpenCV's video backend.
analysis.binaries = [
    entry for entry in analysis.binaries
    if not PureWindowsPath(entry[0]).name.lower().startswith("opencv_videoio_ffmpeg")
]

archive = PYZ(analysis.pure)
exe = EXE(
    archive, analysis.scripts, analysis.binaries, analysis.datas,
    name="Schwest", console=False, upx=False,
)
