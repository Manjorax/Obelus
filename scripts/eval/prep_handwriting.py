"""Bereitet fremde Handschrift-Proben für die Messung vor (nichts davon kommt ins Repo).

Quellen (siehe docs/HANDSCHRIFT.md):
  - fhswf/german_handwriting (Hugging Face, AFL-3.0): echte deutsche Handschriftzeilen
  - hyperbots-inc/synthetic-handwritten-forms (Hugging Face, CC-BY-4.0): Formulare mit Handschrift-Schriftarten

Aufruf: python3 prep_handwriting.py --lines SHARD.parquet --forms FORMULARORDNER --out ORDNER [--n 150]
Erzeugt je Probe eine PDF (1 Pixel = 1 Punkt) und NAME.json mit der Lösung.
"""
import argparse
import io
import json
from pathlib import Path

from PIL import Image


def save_pdf(img, path):
    img.convert("RGB").save(path, "PDF", resolution=72.0)


def lines(parquet, out, n):
    import pyarrow.parquet as pq
    table = pq.ParquetFile(parquet)
    done = 0
    for batch in table.iter_batches(batch_size=16, columns=["image", "text"]):
        for row in batch.to_pylist():
            if done >= n or not row["text"].strip():
                continue
            img = Image.open(io.BytesIO(row["image"]["bytes"])).convert("RGB")
            img.thumbnail((1600, 400))
            # Weißer Rand wie bei einer Zeile auf einem Blatt
            page = Image.new("RGB", (img.width + 80, img.height + 80), "white")
            page.paste(img, (40, 40))
            name = f"zeile-{done:04d}"
            save_pdf(page, out / f"{name}.pdf")
            (out / f"{name}.json").write_text(json.dumps({"text": row["text"]}, ensure_ascii=False))
            done += 1
        if done >= n:
            break
    return done


def forms(src, out):
    meta = [json.loads(l) for l in (src / "metadata.jsonl").read_text().splitlines()]
    count = 0
    for m in meta:
        img_path = src / m["file_name"]
        if not img_path.exists():
            continue
        boxes = []
        for f in m["fields"]:
            if f["handwritten"]:
                boxes.append({"kind": "feld", "text": str(f["value"]), "bbox": f["bbox"]})
        for s in m["signatures"]:
            boxes.append({"kind": "unterschrift", "text": "", "bbox": s["bbox"]})
        for a in m["annotations"]:
            boxes.append({"kind": "randnotiz", "text": a["text"], "bbox": a["bbox"]})
        for cb in m["checkboxes"]:
            for o in cb.get("options", []):
                if o.get("checked") and o.get("bbox"):
                    boxes.append({"kind": "haken", "text": "", "bbox": o["bbox"]})
        name = f"formular-{count:04d}"
        save_pdf(Image.open(img_path), out / f"{name}.pdf")
        (out / f"{name}.json").write_text(json.dumps({"boxes": boxes, "font": m["writer_font"]}, ensure_ascii=False))
        count += 1
    return count


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("--lines")
    ap.add_argument("--forms")
    ap.add_argument("--out", required=True)
    ap.add_argument("--n", type=int, default=150)
    a = ap.parse_args()
    out = Path(a.out)
    out.mkdir(parents=True, exist_ok=True)
    if a.lines:
        print("Zeilen:", lines(a.lines, out, a.n))
    if a.forms:
        print("Formulare:", forms(Path(a.forms), out))
