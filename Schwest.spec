# -*- mode: python ; coding: utf-8 -*-
from pathlib import Path, PureWindowsPath

from PyInstaller.utils.hooks import collect_all, collect_dynamic_libs

ocr_data, ocr_binaries, ocr_imports = collect_all("rapidocr_onnxruntime")

runtime = Path("build/llama_runtime")
if not (runtime / "llama-server.exe").is_file():
    raise SystemExit("Run python fetch_llama_runtime.py before building Schwest.")

analysis = Analysis(
    ["schwest.py"],
    binaries=ocr_binaries + collect_dynamic_libs("onnxruntime"),
    datas=ocr_data + [(str(runtime), "llama_runtime")],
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
