"""Prepare the local model server without sending any document data."""
import http.client
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time
from urllib.request import urlopen

from redaction import Cancelled, Ollama

INSTALLER_URL = "https://ollama.com/download/OllamaSetup.exe"
MINIMUM_VERSION = (0, 13, 1)
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)


def installed_executable():
    from_path = shutil.which("ollama.exe")
    if from_path:
        return Path(from_path)
    for env in ("LOCALAPPDATA", "ProgramFiles"):
        if os.environ.get(env):
            base = Path(os.environ[env])
            if env == "LOCALAPPDATA":
                base /= "Programs"
            candidate = base / "Ollama" / "ollama.exe"
            if candidate.is_file():
                return candidate
    return None


def download_installer(target, cancelled, progress):
    maximum = 5 * 1024**3
    with urlopen(INSTALLER_URL, timeout=60) as response, target.open("wb") as file:
        total = int(response.headers.get("Content-Length", "0"))
        if total > maximum:
            raise RuntimeError("Das Ollama-Installationspaket ist unerwartet groß.")
        received = 0
        while chunk := response.read(1024 * 1024):
            if cancelled():
                raise Cancelled()
            received += len(chunk)
            if received > maximum:
                raise RuntimeError("Das Ollama-Installationspaket ist unerwartet groß.")
            file.write(chunk)
            if progress and received // (32 * 1024**2) != (received - len(chunk)) // (32 * 1024**2):
                suffix = f" / {total // (1024**2)} MB" if total else " MB"
                progress(f"Ollama wird geladen · {received // (1024**2)}{suffix}")
        if (total and received != total) or received == 0:
            raise RuntimeError("Der Ollama-Download ist unvollständig.")


def install(cancelled, progress):
    if sys.platform != "win32":
        raise RuntimeError("Die automatische Ollama-Installation ist unter Windows verfügbar.")
    progress("Ollama wird heruntergeladen …")
    with tempfile.TemporaryDirectory(prefix="Schwest-Ollama-") as work:
        installer = Path(work) / "OllamaSetup.exe"
        download_installer(installer, cancelled, progress)
        if cancelled():
            raise Cancelled()
        env = os.environ.copy()
        env["SCHWEST_OLLAMA_INSTALLER"] = str(installer)
        verify = (
            "$s = Get-AuthenticodeSignature -LiteralPath $env:SCHWEST_OLLAMA_INSTALLER; "
            "if ($s.Status -ne 'Valid' -or $s.SignerCertificate.Subject -notmatch 'Ollama') { exit 1 }"
        )
        system_root = Path(os.environ.get("SystemRoot", r"C:\Windows"))
        powershell = system_root / "System32" / "WindowsPowerShell" / "v1.0" / "powershell.exe"
        result = subprocess.run(
            [str(powershell), "-NoProfile", "-NonInteractive", "-Command", verify],
            env=env, capture_output=True, creationflags=NO_WINDOW, timeout=120,
        )
        if result.returncode:
            raise RuntimeError("Die digitale Signatur des Ollama-Installers konnte nicht bestätigt werden.")
        progress("Ollama wird installiert …")
        result = subprocess.run(
            [str(installer), "/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/SP-"],
            creationflags=NO_WINDOW, timeout=900,
        )
        if result.returncode != 0:
            raise RuntimeError(f"Die Ollama-Installation endete mit Code {result.returncode}.")


def server_version():
    try:
        version = Ollama.request("GET", "/api/version", timeout=3)["version"]
        return tuple(int(part) for part in version.split("-", 1)[0].split(".")[:3])
    except (RuntimeError, ValueError, TypeError, KeyError, AttributeError):
        return None


def wait_server(cancelled, seconds):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        if cancelled():
            raise Cancelled()
        version = server_version()
        if version is not None:
            return version
        time.sleep(0.5)
    return None


def start_server(executable):
    env = os.environ.copy()
    env["OLLAMA_HOST"] = "127.0.0.1:11434"
    env["OLLAMA_NO_CLOUD"] = "1"
    subprocess.Popen([str(executable), "serve"], env=env, creationflags=NO_WINDOW,
                     stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)


def pull(model, cancelled, progress):
    progress(f"{model} wird heruntergeladen …")
    connection = http.client.HTTPConnection("127.0.0.1", 11434, timeout=120)
    last = -1
    try:
        connection.request("POST", "/api/pull", json.dumps({"model": model, "stream": True}),
                           {"Content-Type": "application/json"})
        response = connection.getresponse()
        if response.status != 200:
            try:
                error = json.loads(response.read(65536)).get("error", "")
            except (ValueError, AttributeError):
                error = ""
            raise RuntimeError(f"Modell-Download fehlgeschlagen (HTTP {response.status}). {error}")
        while line := response.readline(65537):
            if cancelled():
                raise Cancelled()
            status = json.loads(line)
            if status.get("error"):
                raise RuntimeError(f"Modell-Download fehlgeschlagen. {status['error']}")
            total = status.get("total", 0)
            if total >= 32 * 1024**2 and "completed" in status:
                percent = min(100, status["completed"] * 100 // total)
                if percent != last:
                    last = percent
                    progress(f"{model} wird geladen · {percent} %")
            if status.get("status") == "success":
                return
    except (OSError, ValueError, http.client.HTTPException) as exc:
        raise RuntimeError("Der lokale Modell-Download wurde unterbrochen.") from exc
    finally:
        connection.close()
    raise RuntimeError("Der Modell-Download wurde nicht abgeschlossen.")


def prepare(model, cancelled, progress):
    if cancelled():
        raise Cancelled()
    llm = Ollama(model)
    progress("Lokales Ollama wird geprüft …")
    version = server_version()
    if version is None:
        executable = installed_executable()
        if executable:
            start_server(executable)
            version = wait_server(cancelled, 12)
    if version is None or version < MINIMUM_VERSION:
        install(cancelled, progress)
        version = wait_server(cancelled, 7)
        if version is None:
            executable = installed_executable()
            if executable:
                start_server(executable)
                version = wait_server(cancelled, 25)
        if version is None or version < MINIMUM_VERSION:
            raise RuntimeError("Das aktuelle Ollama konnte lokal nicht gestartet werden.")
    if not llm.available():
        pull(model, cancelled, progress)
    llm.check()
    return llm
