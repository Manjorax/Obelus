# Tests und Erkennungsqualität

## Messprogramm

`scripts/eval/make_corpus.py` erzeugt ein **synthetisches deutsches Testkorpus**: Briefe, Rechnungen, Bescheide, Arztbriefe, Formulare und einen mehrseitigen Mietvertrag mit erfundenen Personen (Umlaute, ß, Doppelnamen, „von der Heide“). Alle Angaben sind Zufall mit festem Startwert und frei erfunden, das Korpus ist CC0 und wird nicht eingecheckt, sondern bei Bedarf neu erzeugt. Zu jedem PDF gehört eine Lösungsdatei mit den zu schwärzenden Angaben und mit **Ablenkern**, die nicht geschwärzt werden dürfen (Beträge, Paragraphen, Uhrzeiten, Messwerte, Artikelnummern, Versionsnummern).

```bash
python3 scripts/eval/make_corpus.py --out /tmp/korpus --count 60            # nur Text-PDFs
python3 scripts/eval/make_corpus.py --out /tmp/korpus-scan --count 60 --scan  # zusätzlich gerasterte Scans
python3 scripts/fetch_assets.py --platform linux
cargo run --release -p schwest-core --example eval -- /tmp/korpus --pdfium src-tauri/resources
# mit Sprachmodell (z. B. lokaler llama-server) und OCR:
cargo run --release -p schwest-core --example eval -- /tmp/korpus-scan --model-url http://127.0.0.1:8080/v1 --model gemma --ocr src-tauri/resources/ocr --ort PFAD/libonnxruntime.so
```

Ausgabe: je Art (Name, Adresse, E-Mail, Telefon, IBAN/Karte, Datum, Nummer) gefundene und übersehene Angaben, Falschtreffer bei Ablenkern und die Liste der Fehler.

## Ergebnis der festen Regeln (ohne Sprachmodell, Text-PDFs, 60 Dokumente)

| Art | vorher | jetzt |
|---|---|---|
| Telefon, IBAN, E-Mail, Datum | 100 % (Karten und Monatsdaten wie „12. März 1984“ fehlten) | 100 % |
| Nummern (Ausweis, Versicherung, Aktenzeichen, Steuer-ID) | 67 % | 100 % |
| Adressen (Straße mit Nr., PLZ und Ort) | 0 % | 100 % |
| Namen | 0 % | 40 % (nur nach „Name:“, „Patient:“ usw. und nach „Herr/Frau“; der Rest ist Aufgabe des Sprachmodells) |
| Falschtreffer bei Ablenkern | 0 von 770 | 0 von 770 |

## Messung mit Sprachmodell und OCR

Gemessen mit Gemma 3 4B (`gemma-3-4b-it-Q4_K_M.gguf`, ggml-org auf Hugging Face) im llama-server b13373 auf der CPU (4 Kerne, etwa 7 Token/s) und mit den OCR-Modellen aus `scripts/fetch_assets.py`. Das Latein-Erkennungsmodell kam dabei aus `PaddlePaddle/latin_PP-OCRv5_mobile_rec_onnx` (Hugging Face), weil modelscope.cn in der Messumgebung gesperrt war. Korpus: je 30 synthetische Dokumente als Text-PDF und als Scan (Startwert fest). Der Lauf mit Modell dauert auf der CPU etwa 25 Minuten.

| Messung | vorher | jetzt |
|---|---|---|
| Regeln allein, Text-PDFs: Namen | 43 % | 97 % |
| Regeln + Gemma, Text-PDFs: gefunden | 217 von 220 | 219 von 220 |
| Regeln + Gemma: Falschtreffer bei Ablenkern | 165 von 385 | 4 von 385 (alle vier danach durch Filter für „Puls 72/min“ und „BIC: …“ behoben, nur an einem Dokument nachgemessen) |
| OCR auf Scans (Regeln allein): gefunden | 170 von 220 | 212 von 220 |
| OCR auf Scans: nicht lesbar | 20 | 8 |
| OCR auf Scans: Namen | 26 % | 100 % |

Ursachen und Maßnahmen:

- **OCR, schräge Zeilen:** Gescannte Blätter liegen leicht schief. Die Zeilenfenster waren achsparallel und enthielten Teile der Nachbarzeilen, lange Zeilen unten auf der Seite (IBAN, Telefon, E-Mail) wurden zu Buchstabensalat. Die Erkennung bestimmt jetzt den Winkel jeder Zeile und schneidet sie gerade aus.
- **Gemma, Falschtreffer:** Das Modell schwärzte Fristen („12 Monate“, „3. Werktag“), Paragraphen, Messwerte, Beträge und BIC-Codes. Der Prompt nennt diese Arten jetzt ausdrücklich als Nichtfunde, und `llm::plausible` verwirft solche Funde auch dann, wenn das Modell sie trotzdem liefert.
- **Namen ohne Beschriftung:** Neue Regeln für einen Namen allein in einer Zeile über der Anschrift, für Rollen in Klammern („Käthe Köhler (Mieter)“) und für den Wert in der Zeile nach „Rechnungsempfänger:“. Liefert das Modell nur den Vornamen einer reinen Namenszeile („Zilly“ in „Zilly Zahnfee“), gilt die ganze Zeile.
- **Bezügebescheid (dichtes Layout, synthetisch):** Mit Modell werden Namen ohne Beschriftung und Kindernamen gefunden, alle Nummern, Daten und Anschriften ebenfalls, ohne Falschtreffer bei den Beträgen.

Nachtrag Gehaltsabrechnung: Auf einem echten Bezügebescheid (Muster, Scan) meldete Gemma 3 4B Geldbeträge („290,58“), kleine Zahlen („1“, „30“) und Beschriftungen („IBAN“, „Kontoinhaber“, „ZV-Kasse“) als Fund. `llm::plausible` verwirft jetzt reine Beträge und Zahlen bis drei Ziffern, Nummern mit weniger als vier Ziffern, Anschriften ohne Ziffer oder Straßenwort, Bankangaben ohne vier Ziffern, Daten ohne Tag, und Behörden- oder Kassennamen als Person oder Anschrift. Die festen Regeln halten „20020 TV-L AN“ und „Leitstelle IuK“ nicht mehr für Anschrift und Namen. Danach meldete das Modell auf diesem Bescheid keinen Betrag mehr. Offen: Das Modell findet bei jedem Lauf etwas andere Kleinigkeiten (Tarifnummer „20020“, Kopfzeilen-Nummern wie Arbeitgeber-Nr), die sich nicht von echten Kennungen unterscheiden lassen.

Nicht gemessen: echte Scans mit Fotos oder Stempeln und andere Modellgrößen. Handschrift: siehe [HANDSCHRIFT.md](HANDSCHRIFT.md). Mit `--log-model` zeigt das Messprogramm jede Fundstelle des Modells, mit `SCHWEST_EVAL_DUMP=1` den gelesenen OCR-Text.

## Handschrift

Auf 150 echten deutschen Handschriftzeilen sank der Zeichenfehler von 12 % auf 4 %, Umlaute und ß wurden statt zu 8 % zu 90 % richtig gelesen. Grund ist eine zweite Lesung mit einem kleinen Handschriftmodell (TrOCR, +63 MB) nur für unsichere Zeilen. Vorbehalt: Das Modell kennt diese Zeilen vermutlich aus dem Training. Unterschriften werden zu 100 % markiert, Fehlalarme auf Formularen halbierten sich (1,4 auf 0,7 je Seite). Quellen, Lizenzen, Kandidaten und Grenzen: [HANDSCHRIFT.md](HANDSCHRIFT.md).

## Fremde Datensätze

Es sind keine fremden Datensätze im Repo. Kandidaten für eigene Läufe, jeweils mit Lizenz prüfen: `gretelai/synthetic_pii_finance_multilingual` (Apache-2.0, enthält deutsche Texte mit PII-Auszeichnung) und `ai4privacy/open-pii-masking-500k-ai4privacy` (CC-BY-4.0). Texte daraus lassen sich mit `make_corpus.py`-ähnlichem Code zu PDFs rendern; Namensnennung beachten.

## Stabilität

Der Test `huge_text_stays_fast` stellt sicher, dass 60 000 Wörter in unter 90 Sekunden (im Debug-Build auf dem CI-Rechner etwa 25 bis 31 s, daher die großzügige Grenze) verarbeitet werden. Auf Texten über etwa 64 KB wurde die Regex-Engine mit den E-Mail-, Telefon- und Adressmustern auf einem Block extrem langsam (Minuten). Die Muster laufen deshalb jetzt zeilenweise, die Nummernregel blockweise.
