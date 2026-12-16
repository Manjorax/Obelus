"""Fetch the pinned official Windows CPU runtime for the Schwest build."""
import hashlib
import os
from pathlib import Path, PurePosixPath
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
from urllib.request import urlopen
from zipfile import ZipFile

TAG = "b13373"
ZIP_NAME = f"llama-{TAG}-bin-win-cpu-x64.zip"
ROOT = f"https://github.com/ggml-org/llama.cpp/releases/download/{TAG}/"
SHA256 = "0d3eefe9dde53825fd060ed2040deca259a031068a1a3ea0c0c2b74a216f875a"


def fetch():
    destination = Path(__file__).parent / "build" / "llama_runtime"
    with TemporaryDirectory() as work:
        archive = Path(work) / ZIP_NAME
        with urlopen(ROOT + ZIP_NAME, timeout=120) as response:
            data = response.read(40_000_001)
        if hashlib.sha256(data).hexdigest() != SHA256:
            raise RuntimeError("Unexpected checksum for the llama.cpp Windows release.")
        archive.write_bytes(data)
        destination.mkdir(parents=True, exist_ok=True)
        with ZipFile(archive) as source:
            names = set()
            for item in source.infolist():
                name = PurePosixPath(item.filename).name
                needed_dll = name.lower().endswith(".dll") and (
                    not name.startswith("llama-") or name in ("llama-common.dll", "llama-server-impl.dll")
                )
                if item.is_dir() or not (name == "llama-server.exe" or needed_dll or name.startswith("LICENSE")):
                    continue
                if name in names:
                    raise RuntimeError(f"Ambiguous runtime file: {name}")
                names.add(name)
                (destination / name).write_bytes(source.read(item))
        if "llama-server.exe" not in names:
            raise RuntimeError("llama-server.exe is missing from the release.")
    license_url = f"https://raw.githubusercontent.com/ggml-org/llama.cpp/{TAG}/LICENSE"
    with urlopen(license_url, timeout=30) as response:
        (destination / "LICENSE-llama.cpp.txt").write_bytes(response.read(100_000))

    if sys.platform == "win32":
        copy_microsoft_runtime(destination)


def copy_microsoft_runtime(destination):
    names = ("msvcp140.dll", "vcruntime140.dll", "vcruntime140_1.dll")
    options = []
    program_files = os.environ.get("ProgramFiles(x86)")
    if program_files:
        locator = Path(program_files) / "Microsoft Visual Studio" / "Installer" / "vswhere.exe"
        if locator.is_file():
            install = subprocess.run(
                [str(locator), "-latest", "-products", "*", "-property", "installationPath"],
                check=True, capture_output=True, text=True,
            ).stdout.strip()
            if install:
                redist = Path(install) / "VC" / "Redist" / "MSVC"
                options.extend(sorted(redist.glob("*/x64/Microsoft.VC*.CRT"), reverse=True))
    options.append(Path(os.environ.get("SystemRoot", r"C:\Windows")) / "System32")
    for folder in options:
        if all((folder / name).is_file() for name in names):
            for name in names:
                shutil.copyfile(folder / name, destination / name)
            return
    raise RuntimeError("The Microsoft Visual C++ x64 redistributable DLLs are unavailable on the build PC.")


if __name__ == "__main__":
    fetch()
