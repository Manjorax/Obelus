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

## Nicht gemessen

Das Sprachmodell (Gemma) und die OCR-Qualität auf Scans und Handschrift ließen sich in der Entwicklungsumgebung nicht prüfen, weil huggingface.co dort gesperrt war. Das Messprogramm kann beides mit `--model-url` und `--ocr` auf einem normalen PC messen.

## Fremde Datensätze

Es sind keine fremden Datensätze im Repo. Kandidaten für eigene Läufe, jeweils mit Lizenz prüfen: `gretelai/synthetic_pii_finance_multilingual` (Apache-2.0, enthält deutsche Texte mit PII-Auszeichnung) und `ai4privacy/open-pii-masking-500k-ai4privacy` (CC-BY-4.0). Texte daraus lassen sich mit `make_corpus.py`-ähnlichem Code zu PDFs rendern; Namensnennung beachten.

## Stabilität

Der Test `huge_text_stays_fast` stellt sicher, dass 60 000 Wörter in unter 30 Sekunden verarbeitet werden. Auf Texten über etwa 64 KB wurde die Regex-Engine mit den E-Mail-, Telefon- und Adressmustern auf einem Block extrem langsam (Minuten). Die Muster laufen deshalb jetzt zeilenweise, die Nummernregel blockweise.
