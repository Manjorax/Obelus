#!/usr/bin/env python3
"""Erzeugt die Release-Notes eines Releases aus CHANGELOG.md.

Regel (ohne Bump-Commit): Gibt es im Changelog schon einen Abschnitt `## [X.Y.Z]` für die Version,
sind das die Notes. Sonst gelten die Einträge aus `## [Unreleased]`, die noch in keinem früheren
Release stehen. So bekommt jedes automatische Patch-Release genau die Änderungen seit dem letzten.

Aufruf: python3 scripts/release_notes.py VERSION   Notes auf stdout (braucht `gh` und GH_TOKEN für die bisherigen Releases)
        python3 scripts/release_notes.py --check                    prüft nur den Aufbau
"""
import re
import subprocess
import sys
from pathlib import Path

CHANGELOG = Path(__file__).resolve().parent.parent / "CHANGELOG.md"


def sections(text):
    """Abschnitte „## [Name] …“ als {Name: Text}."""
    out, name, body = {}, None, []
    for line in text.splitlines():
        m = re.match(r"## \[([^\]]+)\]", line)
        if m:
            if name:
                out[name] = "\n".join(body).strip()
            name, body = m[1], []
        elif name and not re.match(r"\[[^\]]+\]: http", line):
            body.append(line)
    if name:
        out[name] = "\n".join(body).strip()
    return out


def entries(body):
    return {l.strip() for l in body.splitlines() if l.strip().startswith("- ")}


def drop_published(body, published):
    """Entfernt Einträge, die schon im vorherigen Release stehen, samt leer gewordener Überschriften."""
    seen = {l.strip() for l in published.splitlines()}
    kept, head = [], None
    for line in body.splitlines():
        if line.startswith("### "):
            head = line
        elif line.strip().startswith("- "):
            if line.strip() in seen:
                continue
            if head:
                kept += ["", head]
                head = None
            kept.append(line)
        elif line.strip() and not line.startswith("#"):
            continue
    return "\n".join(kept).strip()


def published_bodies(limit=30):
    """Notes aller bisherigen Installer-Releases (Tags v…); bei Fehler leer."""
    out = subprocess.run(["gh", "release", "list", "--limit", str(limit), "--json", "tagName", "--jq", ".[].tagName"], capture_output=True, text=True)
    bodies = []
    for tag in out.stdout.split():
        if re.fullmatch(r"v\d+\.\d+\.\d+", tag):
            r = subprocess.run(["gh", "release", "view", tag, "--json", "body", "--jq", ".body"], capture_output=True, text=True)
            bodies.append(r.stdout)
    return "\n".join(bodies)


def notes(text, version, published=""):
    found = sections(text)
    if version in found and found[version]:
        return found[version]
    return drop_published(found.get("Unreleased", ""), published)


if __name__ == "__main__":
    text = CHANGELOG.read_text()
    if "--selftest" in sys.argv:
        t = "## [Unreleased]\n\n### Added\n- A\n- B\n\n### Fixed\n- C\n\n## [0.1.0] - x\n\n### Added\n- Z\n"
        assert notes(t, "0.1.0") == "### Added\n- Z"
        assert notes(t, "0.1.1") == "### Added\n- A\n- B\n\n### Fixed\n- C"
        assert notes(t, "0.1.1", "### Added\n- A\n- B") == "### Fixed\n- C"
        assert notes(t, "0.1.1", "- A\n- B\n- C") == ""
        print("ok")
    elif "--check" in sys.argv:
        s = sections(text)
        assert "Unreleased" in s, "Abschnitt [Unreleased] fehlt in CHANGELOG.md"
        print("ok")
    else:
        version = sys.argv[1]
        body = notes(text, version, published_bodies())
        print(body or "Keine neuen Einträge im Änderungsprotokoll.")
