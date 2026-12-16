# -*- mode: python ; coding: utf-8 -*-
from pathlib import PureWindowsPath

from PyInstaller.utils.hooks import collect_all, collect_dynamic_libs

ocr_data, ocr_binaries, ocr_imports = collect_all("rapidocr_onnxruntime")

analysis = Analysis(
    ["schwest.py"],
    binaries=ocr_binaries + collect_dynamic_libs("onnxruntime"),
    datas=ocr_data,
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
