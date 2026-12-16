"""Run Schwest's default model with the bundled llama.cpp CPU executable."""
from contextlib import contextmanager
import hashlib
import http.client
import os
from pathlib import Path
import secrets
import shutil
import socket
import subprocess
import sys
import tempfile
import time
from urllib.request import urlopen

from openai_backend import OpenAIEndpoint
from redaction import Cancelled

MODEL_FILE = "google_gemma-3-4b-it-Q4_K_M.gguf"
MODEL_URL = (
    "https://huggingface.co/bartowski/google_gemma-3-4b-it-GGUF/resolve/"
    "71506238f970075ca85125cd749c28b1b0eee84e/" + MODEL_FILE
)
MODEL_SIZE = 2_489_758_112
MODEL_SHA256 = "4996030242583a40aa151ff93f49ed787ac8c25e4120c3ae4588b2e2a7d1ae94"
MODEL_ALIAS = "gemma-3-4b-it"
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)


def runtime_executable():
    filename = "llama-server.exe" if sys.platform == "win32" else "llama-server"
    if getattr(sys, "frozen", False):
        root = Path(__file__).parent / "llama_runtime"
    else:
        root = Path(__file__).parent / "build" / "llama_runtime"
    executable = root / filename
    if not executable.is_file():
        raise RuntimeError("Die integrierte llama.cpp-Laufzeit fehlt. Lade die vollständige Schwest.exe herunter.")
    return executable


def model_directory():
    appdata = Path(os.environ["LOCALAPPDATA"]) if os.environ.get("LOCALAPPDATA") else Path.home() / ".cache"
    return appdata / "Schwest" / "Modelle"


def ensure_model(cancelled, progress):
    if cancelled():
        raise Cancelled()
    directory = model_directory()
    directory.mkdir(parents=True, exist_ok=True)
    target = directory / MODEL_FILE
    if target.is_file() and target.stat().st_size == MODEL_SIZE:
        return target
    if shutil.disk_usage(directory).free < MODEL_SIZE:
        raise RuntimeError("Für Gemma 3 werden etwa 2,5 GB freier Speicher benötigt.")

    progress("Gemma 3 wird einmalig heruntergeladen · 0 %")
    temporary = None
    try:
        try:
            with urlopen(MODEL_URL, timeout=60) as response:
                with tempfile.NamedTemporaryFile(dir=directory, suffix=".part", delete=False) as file:
                    temporary = Path(file.name)
                    digest = hashlib.sha256()
                    received = 0
                    last_percent = 0
                    while chunk := response.read(1024 * 1024):
                        if cancelled():
                            raise Cancelled()
                        received += len(chunk)
                        if received > MODEL_SIZE:
                            raise RuntimeError("Der Gemma-Download ist größer als erwartet.")
                        digest.update(chunk)
                        file.write(chunk)
                        percent = received * 100 // MODEL_SIZE
                        if percent != last_percent:
                            progress(f"Gemma 3 wird einmalig heruntergeladen · {percent} %")
                            last_percent = percent
        except (OSError, http.client.HTTPException) as exc:
            raise RuntimeError("Der Gemma-Download wurde unterbrochen. Prüfe Internetverbindung und Speicherplatz.") from exc
        if cancelled():
            raise Cancelled()
        if received != MODEL_SIZE or digest.hexdigest() != MODEL_SHA256:
            raise RuntimeError("Der Gemma-Download ist unvollständig oder seine Prüfsumme stimmt nicht.")
        if target.is_file() and target.stat().st_size == MODEL_SIZE:
            return target
        os.replace(temporary, target)
        return target
    finally:
        if temporary is not None:
            temporary.unlink(missing_ok=True)


def wait_until_ready(process, port, cancelled):
    deadline = time.monotonic() + 180
    while time.monotonic() < deadline:
        if cancelled():
            raise Cancelled()
        exit_code = process.poll()
        if exit_code is not None:
            raise RuntimeError(f"Die lokale Gemma-Laufzeit konnte nicht starten (Code {exit_code}).")
        connection = http.client.HTTPConnection("127.0.0.1", port, timeout=1)
        try:
            connection.request("GET", "/health")
            response = connection.getresponse()
            if response.status == 200:
                return
        except (OSError, http.client.HTTPException):
            pass
        finally:
            connection.close()
        time.sleep(0.35)
    raise RuntimeError("Gemma 3 konnte nicht rechtzeitig geladen werden.")


@contextmanager
def local_gemma(cancelled, progress):
    executable = runtime_executable()
    model = ensure_model(cancelled, progress)
    progress("Gemma 3 wird lokal gestartet …")
    with socket.socket() as reservation:
        reservation.bind(("127.0.0.1", 0))
        port = reservation.getsockname()[1]
    key = secrets.token_hex(24)
    environment = os.environ.copy()
    # Do not let inherited llama.cpp settings change the listener or model.
    for name in tuple(environment):
        if name.startswith("LLAMA_ARG_") or name == "LLAMA_API_KEY":
            del environment[name]
    environment["LLAMA_API_KEY"] = key
    flags = [
        str(executable), "--model", str(model), "--alias", MODEL_ALIAS, "--host", "127.0.0.1",
        "--port", str(port), "--ctx-size", "4096", "--parallel", "1",
        "--threads", str(min(8, os.cpu_count() or 1)), "--n-gpu-layers", "0", "--no-webui", "--jinja",
    ]
    try:
        process = subprocess.Popen(
            flags, cwd=executable.parent, env=environment, creationflags=NO_WINDOW,
            stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
        )
    except OSError as exc:
        raise RuntimeError("Die mitgelieferte llama.cpp-Laufzeit konnte nicht gestartet werden.") from exc
    try:
        wait_until_ready(process, port, cancelled)
        yield OpenAIEndpoint(f"http://127.0.0.1:{port}/v1", MODEL_ALIAS, key, structured=True)
    finally:
        if process.poll() is None:
            process.terminate()
            try:
                process.wait(timeout=5)
            except subprocess.TimeoutExpired:
                process.kill()
                process.wait()
