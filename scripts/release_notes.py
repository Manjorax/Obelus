#!/usr/bin/env python3
"""Builds the release notes of a release from CHANGELOG.md (English) and CHANGELOG.de.md (German).

Rule (no bump commit): if a changelog already has a section `## [X.Y.Z]` for the version, that is
the release's content. Otherwise the entries of `## [Unreleased]` that are not yet part of an earlier
release apply, so every automatic patch release gets exactly the changes since the previous one.

The notes contain both languages under fixed headings, English first:

    ## English
    ...
    ## Deutsch
    ...

The app splits on these two headings to show the part in the interface language. Both files must have
the same structure (same sections, same `###` headings, same number of entries in the same order);
`--check` verifies this. An entry counts as published if its English or its German line is already in
an earlier release.

Usage: python3 scripts/release_notes.py VERSION   notes on stdout (needs `gh` and GH_TOKEN for earlier releases)
       python3 scripts/release_notes.py --check   checks only the structure
       python3 scripts/release_notes.py --selftest
"""
import os
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
EN_FILE = ROOT / "CHANGELOG.md"
DE_FILE = ROOT / "CHANGELOG.de.md"

EN_HEADING = "## English"
DE_HEADING = "## Deutsch"
EN_EMPTY = "No new entries in the changelog."
DE_EMPTY = "Keine neuen Einträge im Änderungsprotokoll."
EN_FOOTER = "Windows installer (x64). Everything needed is included; the language model is downloaded once on first start."
DE_FOOTER = "Windows-Installer (x64). Alles Nötige ist enthalten, das Sprachmodell wird beim ersten Start einmalig geladen."


def sections(text):
    """Sections "## [Name] …" as {name: text}."""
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


def parse(body):
    """Entries of a section as [(heading, line)], in order. Other text is ignored."""
    out, head = [], None
    for line in body.splitlines():
        if line.startswith("### "):
            head = line.strip()
        elif line.strip().startswith("- "):
            out.append((head, line.rstrip()))
    return out


def render(items):
    """Entries as text with their `###` headings."""
    out, head = [], None
    for h, line in items:
        if h != head:
            out += ["", h] if h else [""]
            head = h
        out.append(line)
    return "\n".join(out).strip()


def structure(text):
    """Sections with the headings and the number of entries each, for the comparison of both languages."""
    result = {}
    for name, body in sections(text).items():
        counts, order = {}, []
        for head, _ in parse(body):
            if head not in counts:
                order.append(head)
            counts[head] = counts.get(head, 0) + 1
        result[name] = [(h, counts[h]) for h in order]
    return result


def check_structure(en, de):
    """Names the first difference between the two changelogs, or returns None."""
    a, b = structure(en), structure(de)
    if list(a) != list(b):
        return f"Sections differ: {list(a)} vs {list(b)}"
    for name in a:
        if a[name] != b[name]:
            return f"Section [{name}] differs: {a[name]} vs {b[name]}"
    return None


def published_bodies(limit=30):
    """Notes of all earlier installer releases (tags v…); empty on error."""
    out = subprocess.run(["gh", "release", "list", "--limit", str(limit), "--json", "tagName", "--jq", ".[].tagName"], capture_output=True, text=True)
    bodies = []
    for tag in out.stdout.split():
        if re.fullmatch(r"v\d+\.\d+\.\d+", tag):
            r = subprocess.run(["gh", "release", "view", tag, "--json", "body", "--jq", ".body"], capture_output=True, text=True)
            bodies.append(r.stdout)
    return "\n".join(bodies)


def notes_pair(en_text, de_text, version, published=""):
    """(English notes, German notes) of the version. Empty strings if there is nothing new."""
    en, de = sections(en_text), sections(de_text)
    if version in en and en[version]:
        return en[version], de.get(version, "")
    seen = {l.strip() for l in published.splitlines()}
    en_items, de_items = parse(en.get("Unreleased", "")), parse(de.get("Unreleased", ""))
    if len(en_items) != len(de_items):
        raise SystemExit("CHANGELOG.md and CHANGELOG.de.md have a different number of entries under [Unreleased]")
    keep = [i for i in range(len(en_items)) if en_items[i][1].strip() not in seen and de_items[i][1].strip() not in seen]
    return render([en_items[i] for i in keep]), render([de_items[i] for i in keep])


def combine(en, de, sha256=None):
    """Both languages under fixed headings, English first, each with its installer line at the end.

    With `sha256` each language gets the installer checksum and the command to verify the build provenance."""
    en_foot, de_foot = EN_FOOTER, DE_FOOTER
    if sha256:
        en_foot += f"\n\nSHA-256 of Obelus-Setup.exe: `{sha256}`\nBuild provenance (not a code signature): `gh attestation verify Obelus-Setup.exe -R Manjorax/Obelus`"
        de_foot += f"\n\nSHA-256 von Obelus-Setup.exe: `{sha256}`\nHerkunftsnachweis des Builds (keine Code-Signatur): `gh attestation verify Obelus-Setup.exe -R Manjorax/Obelus`"
    return f"{EN_HEADING}\n\n{en or EN_EMPTY}\n\n{en_foot}\n\n{DE_HEADING}\n\n{de or DE_EMPTY}\n\n{de_foot}"


def selftest():
    en = "## [Unreleased]\n\n### Added\n- A\n- B\n\n### Fixed\n- C\n\n## [0.1.0] - x\n\n### Added\n- Z\n"
    de = "## [Unreleased]\n\n### Added\n- a\n- b\n\n### Fixed\n- c\n\n## [0.1.0] - x\n\n### Added\n- z\n"
    assert notes_pair(en, de, "0.1.0") == ("### Added\n- Z", "### Added\n- z")
    assert notes_pair(en, de, "0.1.1") == ("### Added\n- A\n- B\n\n### Fixed\n- C", "### Added\n- a\n- b\n\n### Fixed\n- c")
    # An entry is published if either language is already in an earlier release (old releases were German only).
    assert notes_pair(en, de, "0.1.1", "### Added\n- a\n- b") == ("### Fixed\n- C", "### Fixed\n- c")
    assert notes_pair(en, de, "0.1.1", "- A\n- b\n- c") == ("", "")
    assert combine("### Fixed\n- C", "### Fixed\n- c") == f"## English\n\n### Fixed\n- C\n\n{EN_FOOTER}\n\n## Deutsch\n\n### Fixed\n- c\n\n{DE_FOOTER}"
    assert combine("x", "") == f"## English\n\nx\n\n{EN_FOOTER}\n\n## Deutsch\n\n{DE_EMPTY}\n\n{DE_FOOTER}"
    assert combine("", "").count("## ") == 2
    with_sum = combine("x", "y", "ab" * 32)
    assert with_sum.count("`" + "ab" * 32 + "`") == 2 and with_sum.count("gh attestation verify") == 2 and with_sum.count("## ") == 2
    assert check_structure(en, de) is None
    assert check_structure(en, de.replace("- b\n", "")) is not None
    assert check_structure(en, de.replace("### Fixed", "### Changed")) is not None
    print("ok")


if __name__ == "__main__":
    if "--selftest" in sys.argv:
        selftest()
        sys.exit()
    en_text, de_text = EN_FILE.read_text(encoding="utf-8"), DE_FILE.read_text(encoding="utf-8")
    if "--check" in sys.argv:
        assert "Unreleased" in sections(en_text), "Section [Unreleased] is missing in CHANGELOG.md"
        assert "Unreleased" in sections(de_text), "Section [Unreleased] is missing in CHANGELOG.de.md"
        problem = check_structure(en_text, de_text)
        assert problem is None, f"CHANGELOG.md and CHANGELOG.de.md differ in structure: {problem}"
        print("ok")
    else:
        version = sys.argv[1]
        pair = notes_pair(en_text, de_text, version, published_bodies())
        print(combine(*pair, os.environ.get("OBELUS_SETUP_SHA256") or None))
