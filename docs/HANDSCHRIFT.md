# Handschrift: Messung, Markierung, Grenzen

Handschrift liest Schwest nur eingeschränkt. Die OCR (PaddleOCR PP-OCRv5 Latein) ist für Druckschrift trainiert. Statt Handschrift schlecht zu lesen und still zu übergehen, markiert Schwest solche Stellen jetzt in der Prüfansicht (gelb gestrichelt). Ein Klick darauf legt eine Schwärzung über die Stelle.

## Datenquellen (nichts davon liegt im Repo)

| Quelle | Lizenz | Inhalt | Nutzung |
|---|---|---|---|
| [fhswf/german_handwriting](https://huggingface.co/datasets/fhswf/german_handwriting) (Hugging Face) | AFL-3.0 | etwa 10 000 echte deutsche Handschriftzeilen von 15 Personen (Mitschriften aus Schule und Hochschule) | 150 Zeilen aus dem ersten Teil (`train-00000-of-00008.parquet`), nur zum Messen |
| [hyperbots-inc/synthetic-handwritten-forms](https://huggingface.co/datasets/hyperbots-inc/synthetic-handwritten-forms) (Hugging Face) | CC-BY-4.0 | 100 englische Formulare, mit Handschrift-Schriftarten ausgefüllt (macOS-Schriften), mit Feldwerten, Unterschriften und Randnotizen samt Koordinaten; alle Angaben erfunden | 40 Seiten, nur zum Messen |

Beide werden bei Bedarf heruntergeladen und nicht eingecheckt. Namensnennung (CC-BY) und Lizenzhinweis (AFL-3.0) gelten für Weitergabe der Daten, die hier nicht stattfindet. Die Formulare sind **synthetisch** (Schriftarten, keine echten Hände): Sie sind deutlich sauberer als echte Handschrift und taugen vor allem für Unterschriften und Positionen. Die deutschen Zeilen sind echte Handschrift, aber sauber geschriebene Mitschriften auf weißem Grund, kein Formular mit Linien und Stempeln.

## Messprogramm

```bash
python3 scripts/fetch_assets.py --platform linux          # OCR-Modelle, PDFium, ONNX Runtime
# Datensätze laden (siehe Tabelle), dann in PDFs mit Lösungsdateien umwandeln:
python3 scripts/eval/prep_handwriting.py --lines SHARD.parquet --forms FORMULARORDNER --out /tmp/hw/pdfs
cargo run --release -p schwest-core --example scan_dump -- /tmp/hw/pdfs \
  --ocr src-tauri/resources/ocr --ort src-tauri/resources/libonnxruntime.so --pdfium src-tauri/resources > /tmp/hw/dump.jsonl
python3 scripts/eval/handwriting_eval.py /tmp/hw/pdfs /tmp/hw/dump.jsonl
```

## Ergebnis (CPU, Messumgebung wie in TESTS.md)

| Messung | vorher | jetzt |
|---|---|---|
| Echte deutsche Handschriftzeilen (150): Zeichenfehlerrate | 12 % (Median 10 %) | unverändert, das Lesemodell ist dasselbe |
| Zeilen exakt gelesen | 3 % | unverändert |
| Umlaute und ß richtig gelesen | 8 % (7 von 91) | unverändert |
| Zeilen als „unsicher“ markiert | 0 % | 97 % (145 von 150) |
| Unterschriften auf Formularen markiert | 0 von 52 | 52 von 52 |
| Handschriftfelder auf Formularen (357): gelesen / markiert | 99 % / 0 % | 99 % / 11 % |
| Randnotizen (37): gelesen / markiert | 92 % / 0 % | 92 % / 22 % |
| Gedruckte Scans (20 Dokumente, 362 Zeilen): Markierungen | – | 0 |
| Markierungen außerhalb von Handschrift auf den Formularen | – | 1,6 je Seite (Logos, Häkchen, kleine Schrift) |

Lesen: Die Erkennung wurde **nicht** besser, weil sie nicht verändert wurde. Neu ist, dass Handschrift nicht mehr unbemerkt bleibt. Die synthetischen Handschrift-Schriften liest das Modell fast fehlerfrei (99 %), deshalb werden sie kaum markiert. Das ist bei echter Handschrift anders, wie die deutschen Zeilen zeigen. Von dort kommen die verlässlichen Aussagen. Umlaute sind das größte Problem (8 % richtig): „blüht“ wird zu „bliht“, „Änderungen“ zu „Andrunin“.

## Wie markiert wird

- **Unsicher gelesen:** Die Erkennung bewertet jede Zeile (0 bis 1). Gedruckte Zeilen liegen bei 0,96 bis 1,0 (1 %-Quantil 0,957 auf den 362 Scan-Zeilen), Handschrift fast immer darunter. Schwelle: 0,94 (`UNCERTAIN_SCORE` in `ocr.rs`). Bei 0,94 blieben von 150 Handschriftzeilen keine mit mehr als 10 % Zeichenfehlern unmarkiert.
- **Schrift nicht lesbar:** Die Zeilenerkennung fand Schrift, das Lesemodell lieferte nichts Brauchbares.
- **Tinte ohne Text:** Unterschriften und Paraphen haben meist keine Zeilenform und werden vom Zeilensucher gar nicht gefunden. `ink.rs` sucht deshalb in dunklen Bereichen, die weder erkannter Text noch lange gerade Linien sind, nach zusammenhängenden Strichen. Das erkennt auch Stempel, Skizzen und Logos (Fehlalarme sind besser als stille Lücken).

Grenzen: Die Markierung zeigt, **wo** gelesen werden muss, sie liest nichts. Was in einer Handschriftzeile steht, weiß Schwest nicht, daher wird es auch nicht automatisch geschwärzt, sondern nur markiert. Handschrift in Formularfeldern, die das Modell gut liest, wird als normaler Text behandelt und von den Regeln und dem Sprachmodell gefunden (oder übersehen). Schwelle und Fehlalarmquote wurden nur an den oben genannten Proben gemessen, nicht an echten Scans mit Stempeln, Fotos und Rauschen.

## Geprüfte Alternativen (nicht umgesetzt)

Gemessen wurde nur die bestehende OCR. Die folgenden Punkte sind Einschätzungen ohne eigene Messung.

- **Handschrift-Lesemodell (z. B. TrOCR, IAM):** Die frei verfügbaren Gewichte sind englisch trainiert (kein ä, ö, ü, ß), rund 330 MB bis über 1 GB groß und brauchen eine eigene Zeilenerkennung. Passt nicht zu „klein und deutsch“.
- **Gemma 3 mit Bild:** brauchte zusätzlich die Bildkomponente (mmproj, etwa 0,8 GB) und läuft auf der CPU mit Minuten je Seite. Für eine Prüfhilfe zu langsam, als Option für später denkbar.
- **Größeres PaddleOCR-Lesemodell:** liest Handschrift etwas besser, bleibt aber auf Druck optimiert. Nicht gemessen.

Empfehlung: bei der Markierung bleiben, die klein, offline und unabhängig vom Lesemodell ist, und echte Handschrift-Daten sammeln, falls später ein eigenes Modell trainiert oder feinabgestimmt werden soll.
