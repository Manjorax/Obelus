#!/usr/bin/env python3
"""Legt die Version des nächsten Installers fest und trägt sie in den Bau ein (nicht ins Repository).

Das Repository führt nur Hauptversion.Nebenversion (src-tauri/tauri.conf.json, z. B. 0.1.0). Jeder
Merge auf main bekommt beim Bauen die nächste freie Patch-Nummer: v0.1.1, v0.1.2 und so weiter.
So braucht es keinen Bump-Commit (und damit keine Endlosschleife), und alte Releases bleiben stehen.

Aufruf: python3 scripts/set_version.py            gibt nur die Version aus
        python3 scripts/set_version.py --write    schreibt sie in tauri.conf.json, src-tauri/Cargo.toml, Cargo.lock
"""
import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def next_version(base, tags):
    major, minor, _ = (int(x) for x in base.split("."))
    used = []
    for tag in tags:
        m = re.fullmatch(r"v(\d+)\.(\d+)\.(\d+)", tag)
        if m and (int(m[1]), int(m[2])) == (major, minor):
            used.append(int(m[3]))
    return f"{major}.{minor}.{max(used) + 1 if used else int(base.split('.')[2])}"


def release_tags():
    out = subprocess.run(["gh", "release", "list", "--limit", "500", "--json", "tagName", "--jq", ".[].tagName"], capture_output=True, text=True, check=True)
    return out.stdout.split()


def write(version):
    conf = ROOT / "src-tauri" / "tauri.conf.json"
    conf.write_text(re.sub(r'("version"\s*:\s*")[^"]+(")', rf"\g<1>{version}\g<2>", conf.read_text(), count=1))
    cargo = ROOT / "src-tauri" / "Cargo.toml"
    cargo.write_text(re.sub(r'(?m)^version = "[^"]+"', f'version = "{version}"', cargo.read_text(), count=1))
    lock = ROOT / "Cargo.lock"
    lock.write_text(re.sub(r'(name = "schwest"\nversion = ")[^"]+(")', rf"\g<1>{version}\g<2>", lock.read_text(), count=1))


if __name__ == "__main__":
    base = json.loads((ROOT / "src-tauri" / "tauri.conf.json").read_text())["version"]
    if "--selftest" in sys.argv:
        assert next_version("0.1.0", []) == "0.1.0"
        assert next_version("0.1.0", ["v0.1.0", "v0.1.1", "hand-model-1", "v0.2.0"]) == "0.1.2"
        assert next_version("0.2.0", ["v0.1.5"]) == "0.2.0"
        print("ok")
        sys.exit()
    version = next_version(base, release_tags())
    if "--write" in sys.argv:
        write(version)
    print(version)
