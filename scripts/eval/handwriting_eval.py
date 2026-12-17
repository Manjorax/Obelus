"""Wertet die Ausgabe von `scan_dump` für Handschrift-Proben aus (siehe docs/HANDSCHRIFT.md).

Aufruf: python3 handwriting_eval.py PDF_ORDNER DUMP.jsonl
Kennzahlen:
  Zeilen:      Zeichenfehlerrate (CER), Anteil exakt gelesener Zeilen, Umlaute/ß richtig gelesen,
               Anteil der Zeilen, die als „unsicher/unlesbar“ markiert wurden, und stille Fehler
               (CER über 30 % und nicht markiert).
  Formulare:   je handschriftlichem Feld, Unterschrift und Randnotiz: korrekt gelesen, markiert,
               still verloren (weder korrekt gelesen noch markiert); dazu Fehlalarme.
"""
import json
import sys
import unicodedata
from difflib import SequenceMatcher
from pathlib import Path

UMLAUT = set("äöüÄÖÜß")


def norm(s):
    s = unicodedata.normalize("NFC", s)
    return "".join(s.split()).lower()


def lev(a, b):
    prev = list(range(len(b) + 1))
    for i, ca in enumerate(a, 1):
        cur = [i]
        for j, cb in enumerate(b, 1):
            cur.append(min(prev[j] + 1, cur[j - 1] + 1, prev[j - 1] + (ca != cb)))
        prev = cur
    return prev[-1]


def cer(ref, hyp):
    ref, hyp = norm(ref), norm(hyp)
    return lev(ref, hyp) / max(1, len(ref))


def overlap(a, b):
    w = min(a[2], b[2]) - max(a[0], b[0])
    h = min(a[3], b[3]) - max(a[1], b[1])
    return max(0, w) * max(0, h)


def area(r):
    return max(1e-6, (r[2] - r[0]) * (r[3] - r[1]))


def pct(n, d):
    return f"{100 * n / d:.0f} % ({n}/{d})" if d else "-"


def main(folder, dump):
    rows = {}
    for line in Path(dump).read_text().splitlines():
        j = json.loads(line)
        rows[j["file"]] = j
    # Zeilen
    n = exact = marked = silent = 0
    cers, um_ref, um_ok = [], 0, 0
    conf_good, conf_bad = [], []
    for f in sorted(Path(folder).glob("zeile-*.json")):
        truth = json.loads(f.read_text())["text"]
        r = rows.get(f.stem)
        if not r:
            continue
        hyp = " ".join(w["t"] for w in r["words"])
        c = cer(truth, hyp)
        cers.append(c)
        n += 1
        exact += norm(truth) == norm(hyp)
        flagged = bool(r["flags"])
        marked += flagged
        silent += (c > 0.3) and not flagged
        ref, h = unicodedata.normalize("NFC", truth), unicodedata.normalize("NFC", hyp)
        for tag, i1, i2, j1, j2 in SequenceMatcher(None, ref, h, autojunk=False).get_opcodes():
            if tag == "equal":
                um_ok += sum(ch in UMLAUT for ch in ref[i1:i2])
        um_ref += sum(ch in UMLAUT for ch in ref)
    if n:
        cers.sort()
        print(f"ZEILEN (echte deutsche Handschrift, {n} Zeilen)")
        print(f"  Zeichenfehlerrate im Mittel: {100 * sum(cers) / n:.0f} %, Median {100 * cers[n // 2]:.0f} %")
        print(f"  Zeile exakt gelesen:         {pct(exact, n)}")
        print(f"  Umlaute/ß richtig gelesen:   {pct(um_ok, um_ref)}")
        print(f"  Zeile markiert (unsicher):   {pct(marked, n)}")
        print(f"  Stille Fehler (CER>30 %, nicht markiert): {pct(silent, n)}")
    # Formulare
    kinds = {}
    false_flags = pages = 0
    for f in sorted(Path(folder).glob("formular-*.json")):
        truth = json.loads(f.read_text())
        r = rows.get(f.stem)
        if not r:
            continue
        pages += 1
        boxes = truth["boxes"]
        for b in boxes:
            if b["kind"] == "haken":  # handschriftliches Kreuz im Kästchen: zählt nicht als Fehlalarm, wird nicht bewertet
                continue
            bb = b["bbox"]
            inside = [w for w in r["words"] if overlap(w["r"], bb) > 0.5 * area(w["r"])]
            text = " ".join(w["t"] for w in inside)
            if b["kind"] == "unterschrift":
                read = not inside  # nichts Lesbares hineingeraten zählt als „kein falscher Text“
            else:
                read = cer(b["text"], text) <= 0.2
            mark = any(overlap(fl["r"], bb) > 0.3 * area(bb) or overlap(fl["r"], bb) > 0.5 * area(fl["r"]) for fl in r["flags"])
            k = kinds.setdefault(b["kind"], [0, 0, 0, 0])
            k[0] += 1
            k[1] += read and b["kind"] != "unterschrift"
            k[2] += mark
            k[3] += (not read or b["kind"] == "unterschrift") and not mark
        for fl in r["flags"]:
            if not any(overlap(fl["r"], b["bbox"]) > 0.3 * area(fl["r"]) for b in boxes):
                false_flags += 1
    if pages:
        print(f"FORMULARE (Handschrift-Schriftarten, {pages} Seiten)")
        for kind, (tot, ok, mk, lost) in kinds.items():
            extra = "" if kind == "unterschrift" else f"korrekt gelesen {pct(ok, tot)}; "
            print(f"  {kind:13s} {tot:4d}: {extra}markiert {pct(mk, tot)}; still verloren {pct(lost, tot)}")
        print(f"  Markierungen außerhalb von Handschrift (Fehlalarme): {false_flags / pages:.1f} je Seite")


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
