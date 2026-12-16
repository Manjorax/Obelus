#!/usr/bin/env python3
"""Sammelt Lizenztexte aller Rust-Abhängigkeiten, die in die Windows-App einfließen.

Schreibt `src-tauri/resources/licenses/RUST-CRATES.txt`, die der Installer mitliefert.
Voraussetzung: `cargo fetch` bzw. ein Build hat die Quellen unter ~/.cargo geladen.

    python3 scripts/gen_crate_licenses.py [--target x86_64-pc-windows-msvc]
"""
import argparse
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "src-tauri" / "resources" / "licenses" / "RUST-CRATES.txt"
NAMES = ("license", "licence", "copying", "notice", "unlicense", "copyright")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--target", default="x86_64-pc-windows-msvc")
    args = ap.parse_args()
    meta = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", args.target],
        cwd=ROOT))
    resolved = {n["id"] for n in meta["resolve"]["nodes"]}
    workspace = set(meta["workspace_members"])
    packages = sorted((p for p in meta["packages"] if p["id"] in resolved and p["id"] not in workspace),
                      key=lambda p: (p["name"], p["version"]))
    missing = []
    parts = [
        "Lizenzen der in Schwest enthaltenen Rust-Bibliotheken\n"
        "======================================================\n"
        "Jede Bibliothek steht unter den angegebenen Lizenzen. Wo eine Bibliothek mehrere Lizenzen zur Wahl\n"
        "anbietet, gilt die jeweils freizügigste für Schwest. Quelltexte: https://crates.io/crates/NAME\n"
    ]
    for p in packages:
        folder = Path(p["manifest_path"]).parent
        files = sorted(f for f in folder.iterdir() if f.is_file() and f.name.lower().startswith(NAMES))
        parts.append(f"\n\n----- {p['name']} {p['version']} ({p.get('license') or 'Lizenz laut Paket: ' + str(p.get('license_file'))}) -----\n")
        if p.get("repository"):
            parts.append(f"{p['repository']}\n")
        if not files:
            missing.append(p["name"])
            parts.append("(Das Paket enthält keine Lizenzdatei; maßgeblich ist die oben genannte Lizenzangabe.)\n")
        for f in files:
            text = f.read_text(encoding="utf-8", errors="replace").strip()
            parts.append(f"\n[{f.name}]\n{text}\n")
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text("".join(parts), encoding="utf-8")
    print(f"{len(packages)} Pakete, {OUT.stat().st_size // 1024} KB; ohne Lizenzdatei: {len(missing)}")
    if missing:
        print("  " + ", ".join(missing), file=sys.stderr)


if __name__ == "__main__":
    main()
