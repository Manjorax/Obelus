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
python3 scripts/export_hand_model.py                      # optional: Handschriftmodell (nach ocr/hand)
# Datensätze laden (siehe Tabelle), dann in PDFs mit Lösungsdateien umwandeln:
python3 scripts/eval/prep_handwriting.py --lines SHARD.parquet --forms FORMULARORDNER --out /tmp/hw/pdfs
cargo run --release -p schwest-core --example scan_dump -- /tmp/hw/pdfs \
  --ocr src-tauri/resources/ocr --ort src-tauri/resources/libonnxruntime.so --pdfium src-tauri/resources > /tmp/hw/dump.jsonl
python3 scripts/eval/handwriting_eval.py /tmp/hw/pdfs /tmp/hw/dump.jsonl
```

## Ergebnis

„vorher“ ist der Stand von PR #9 (nur Markierung), „jetzt“ mit zweiter Lesung und weniger Fehlalarmen. Gleiche Proben, gleiche CPU.

| Messung | vorher | jetzt |
|---|---|---|
| Echte deutsche Handschriftzeilen (150): Zeichenfehlerrate | 12 % (Median 10 %) | 4 % (Median 0 %) |
| Zeilen exakt gelesen | 3 % | 51 % |
| Umlaute und ß richtig gelesen | 8 % (7 von 91) | 90 % (82 von 91) |
| Zeilen markiert | 97 % | 51 % (stimmen beide Lesungen überein, entfällt die Markierung) |
| Stille Fehler (CER über 30 %, nicht markiert) | 0 | 0 |
| Handschriftfelder auf Formularen (357): richtig gelesen | 99 % | 98 % |
| Unterschriften markiert | 52 von 52 | 52 von 52 |
| Markierungen außerhalb von Handschrift auf Formularen | 1,4 je Seite | 0,7 je Seite |
| Gedruckte Scans (20 Dokumente): Markierungen | 0 | 0 |
| Rechenzeit | – | etwa 0,3 s je unsicherer Zeile zusätzlich; Dokumente ohne unsichere Zeilen unverändert |
| Größe im Installer | – | +63 MB (Modell 62 MB, Zeichenliste 1 MB) |

**Wichtiger Vorbehalt:** Das Handschriftmodell wurde auf genau diesem Datensatz (fhswf/german_handwriting, nur ein Trainingsteil) feinabgestimmt. Die 150 Zeilen sind sehr wahrscheinlich Teil seiner Trainingsdaten, die Zahl 4 % (und 0,3 % bei direktem Lesen der Zeilenbilder) ist deshalb zu gut. Laut Modellkarte liegt der Fehler auf zurückgehaltenen Zeilen derselben 15 Schreiber bei etwa 4 %; bei fremder Handschrift ist er höher. Ein unabhängiger Test mit echter, nicht im Training enthaltener deutscher Handschrift fehlt noch. Dafür sind echte Beispiele von Max oder aus einem weiteren freien Datensatz nötig.

Aus diesem Grund greift die zweite Lesung nur bei hoher Eigensicherheit (mittlere Zeichenwahrscheinlichkeit mindestens 0,9). Auf den Formularen, die das Modell nicht kennt (Handschrift-Schriftarten, englisch, kurze Werte), liest TrOCR allein mit 47 bis 55 % Zeichenfehlern schlecht, die Druckschrift-OCR mit 3 %. Ohne die Schwelle wäre die Kombination bei 10,1 % Fehlern, mit Schwelle 0,9 bei 3,2 % (Druckschrift-OCR allein 3,0 %). Bei unbekannter Handschrift fällt Schwest damit auf die erste Lesung zurück statt zu halluzinieren.

## Wie markiert und gelesen wird

- **Unsicher gelesen:** Die Erkennung bewertet jede Zeile (0 bis 1). Gedruckte Zeilen liegen bei 0,96 bis 1,0 (1 %-Quantil 0,957 auf 362 Scan-Zeilen), Handschrift fast immer darunter. Schwelle: 0,94 (`UNCERTAIN_SCORE` in `ocr.rs`).
- **Zweite Lesung (neu):** Nur für unsichere oder nicht lesbare Zeilen. Teilstücke derselben Zeile werden zusammengefasst und als Ganzes von TrOCR gelesen (`hand.rs`). Der Text ersetzt die erste Lesung, wenn das Modell sich sicher ist. Er geht danach durch die gleichen Regeln und das Sprachmodell wie jeder andere Text. Stimmen beide Lesungen überein (zum Beispiel bei Kästchen mit Beschriftung), gilt die Zeile als lesbar und wird nicht markiert. Fehlt der Ordner `ocr/hand`, bleibt alles wie in PR #9.
- **Schrift nicht lesbar:** Die Zeilenerkennung fand Schrift, keine der Lesungen lieferte etwas Brauchbares. Markiert.
- **Tinte ohne Text (Unterschrift):** Solche Stellen sind echte Markierungen der Art „Unterschrift“: Sie sind in der Prüfansicht vorausgewählt (werden also standardmäßig geschwärzt oder ersetzt), stehen in der Liste und lassen sich dort oder im Bild abwählen. Unterschriften und Paraphen haben meist keine Zeilenform. `ink.rs` sucht dunkle Bereiche, die weder erkannter Text noch lange gerade Linien sind. Flächig gefüllte Formen (Logos, Avatare, Dunkelanteil über 75 %) und winzige Flecken werden übergangen. Das war die Hauptquelle der Fehlalarme.

Grenzen: Gelesen wird nur, wo das Modell sich sicher ist; sonst bleibt die Stelle markiert, aber ungelesen. Handschrift in Fließtext wird deutlich besser erkannt, kurze Einzelwerte (Datum, Nummer, Name allein) bleiben bei der Druckschrift-OCR. Die Schwellen wurden an den oben genannten Proben eingestellt, nicht an echten Scans mit Stempeln, Fotos und Rauschen. Dort können Logos und Stempel weiterhin als „Tinte“ markiert werden und dichte, stark gefüllte Schrift könnte als Form durchrutschen.

## Geprüfte Kandidaten

Alle auf derselben CPU (4 Kerne) mit denselben Proben.

| Kandidat | Größe | Ergebnis |
|---|---|---|
| **TrOCR klein, deutsch (EpsilonGreedy), ONNX int8** | 63 MB | Fließtextzeilen 0,2 % Fehler direkt, 4 % in der ganzen Seite; 0,15 s je Zeile; auf unbekannter Schrift 47 bis 55 %, daher mit Schwelle. **Umgesetzt.** |
| PP-OCRv5 Server-Lesemodell (Paddle, mehrsprachig mit Umlauten) | 84 MB | Formularfelder 98 % wie das jetzige Modell, kein Gewinn; Lauf mit 37 Formularseiten dauerte über 20 Minuten (Gerät ausgelastet), Zeilen nicht mehr gemessen; viele zusätzliche Markierungen. Verworfen. |
| Gemma 3 4B mit Bild (llama.cpp, Q4_K_M plus Bildkomponente) | +851 MB | 12 Zeilen: 24 % Fehler, 4 von 12 exakt, 29 s je Zeile. Verworfen. |
| TrOCR groß (fhswf) | etwa 2,2 GB | wegen der Größe nicht gemessen. |

## Modell erzeugen

Das Modell ist nicht im Repo. `python scripts/export_hand_model.py` lädt EpsilonGreedy/TrOCR_small_german_handwritten (AFL-3.0), wandelt es in ONNX um, quantisiert auf int8 und schreibt nach `src-tauri/resources/ocr/hand` (benötigt einmalig torch und transformers). `scripts/fetch_assets.py` lädt stattdessen die fertigen Dateien (`hand-model-1.zip` samt `.sha256`, Anhang des Releases `hand-model-1`; den Release erzeugt der Workflow „Handschriftmodell“, einmal starten unter Actions); `--no-hand` lässt sie weg.

## Fotos statt Dokumente

Die Tintensuche (`ink.rs`) läuft nur auf Seiten, die wie ein Dokument aussehen: mindestens 55 % der Pixel müssen hell (alle Kanäle ≥ 200) und kaum farbig sein. Bei einem Foto, etwa einer Häuserzeile, hat die Suche sonst Fenster und Äste als „Unterschrift“ vorgeschlagen. Ein Regressionstest (`photo_with_windows_is_not_a_document`) bildet so ein Foto nach. Messung danach unverändert: 52 von 52 Unterschriften auf den Formularseiten gefunden.

## Markierungen als Treffer

Unsichere oder unlesbare Zeilen („orange umrahmt“ in früheren Versionen) und Tinte ohne Text sind eigene Treffer der Arten **Handschrift** und **Unterschrift**. Sie stehen in der Seitenliste, sind vorausgewählt und lassen sich abwählen. Liegt auf der Stelle schon ein Textfund (zum Beispiel ein erkannter Name), entfällt die zusätzliche Markierung. Der Preis: Zeilen, die die Erkennung nur unsicher liest, werden standardmäßig mitgeschwärzt und müssen in der Prüfansicht bei Bedarf abgewählt werden.
