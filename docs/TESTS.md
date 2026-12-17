# Tests und Erkennungsqualität

## Messprogramm

`scripts/eval/make_corpus.py` erzeugt ein **synthetisches deutsches Testkorpus**: Briefe, Rechnungen, Bescheide, Arztbriefe, Formulare und einen mehrseitigen Mietvertrag mit erfundenen Personen (Umlaute, ß, Doppelnamen, „von der Heide“). Alle Angaben sind Zufall mit festem Startwert und frei erfunden, das Korpus ist CC0 und wird nicht eingecheckt, sondern bei Bedarf neu erzeugt. Zu jedem PDF gehört eine Lösungsdatei mit den zu schwärzenden Angaben und mit **Ablenkern**, die nicht geschwärzt werden dürfen (Beträge, Paragraphen, Uhrzeiten, Messwerte, Artikelnummern, Versionsnummern).

```bash
python3 scripts/eval/make_corpus.py --out /tmp/korpus --count 60            # nur Text-PDFs
python3 scripts/eval/make_corpus.py --out /tmp/korpus-scan --count 60 --scan  # zusätzlich gerasterte Scans
python3 scripts/fetch_assets.py --platform linux
cargo run --release -p obelus-core --example eval -- /tmp/korpus --pdfium src-tauri/resources
# mit Sprachmodell (z. B. lokaler llama-server) und OCR:
cargo run --release -p obelus-core --example eval -- /tmp/korpus-scan --model-url http://127.0.0.1:8080/v1 --model gemma --ocr src-tauri/resources/ocr --ort PFAD/libonnxruntime.so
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

Nicht gemessen: echte Scans mit Fotos oder Stempeln und andere Modellgrößen. Handschrift: siehe [HANDSCHRIFT.md](HANDSCHRIFT.md). Mit `--log-model` zeigt das Messprogramm jede Fundstelle des Modells, mit `OBELUS_EVAL_DUMP=1` den gelesenen OCR-Text.

## Pixelmessung auf freiem Fließtext (Deutsch und Englisch)

Das ältere Korpus oben ist deutsch, synthetisch und besteht aus Formularen mit Beschriftungen. Es sagt wenig darüber, wie gut Angaben in laufenden Sätzen, in englischen Texten und auf schlechten Scans geschwärzt werden. Deshalb gibt es eine zweite Messung, getrennt von den Regeln:

- `scripts/eval/make_corpus_free.py` erzeugt Briefe und Notizen auf Deutsch und Englisch (UK, US), in denen Namen, Anschriften, Telefonnummern, E-Mail-Adressen, IBAN, Geburtsdaten, Ausweis- und Versicherungsnummern und Kfz-Kennzeichen mitten im Satz stehen. Dazwischen stehen Ablenker (Beträge, Uhrzeiten, Fristen, Artikel- und Versionsnummern, Paragraphen). Das Skript importiert nichts aus den Regeln und hat eigene Namenslisten und Satzvorlagen. Schriftarten (acht, Serifen und serifenlos), Größen (8 bis 14 pt) und Zeilenabstände wechseln.
- Je Dokument entstehen drei Varianten: mit Textebene, als simulierter Scan (leichte Drehung, Unschärfe, Rauschen, ungleichmäßiges Licht, JPEG) und als simuliertes Foto (stärkere Drehung und Verzerrung, 150 dpi, stärkere Kompression). Zu jeder Variante gehört eine Maske mit der genauen Tintenfläche jeder Angabe.
- `cargo run --release -p obelus-core --example eval_pixels -- KORPUS --ocr … --ort …` schwärzt jede PDF mit dem vollen Ablauf (optional mit `--model-url` und `--model` für ein lokales Modell), rendert die Ausgabe und zählt **Pixel, nicht Text**: Eine Angabe ist *vollständig* geschwärzt, wenn mindestens 99 % ihrer Tintenpixel in einer neu geschwärzten Fläche liegen, *teilweise*, wenn zwischen 1 und 99 % bedeckt sind (der Rest ist lesbar), und *übersehen* unter 1 %. Ablenker zählen als Fehlalarm, wenn mehr als die Hälfte ihrer Tinte geschwärzt ist. Angegeben sind außerdem der Anteil geschwärzter Tinte von normalem Text und Wilson-Intervalle (95 %).

```bash
python3 scripts/eval/make_corpus_free.py --out /tmp/frei --seed 1 --count 12              # 24 Dokumente x 3 Varianten
python3 scripts/eval/make_corpus_free.py --out /tmp/frei-alt --seed 11 --count 12 --templates alt
cargo run --release -p obelus-core --example eval_pixels -- /tmp/frei --ocr src-tauri/resources/ocr --ort src-tauri/resources/libonnxruntime.so
```

Ablauf der Messungen: Die Regeln wurden an Startwert 1 entwickelt. Die Startwerte 2 und 3 (je 12 Dokumente je Sprache, 3 Varianten) wurden nur gemessen. Weil alle drei Startwerte dieselben Satzvorlagen verwenden, sind sie nicht unabhängig voneinander. Deshalb gibt es eine zweite Vorlagenmenge mit anderen Formulierungen (`--templates alt`), die erst geschrieben wurde, nachdem die Regeln feststanden. Die Ergebnisse stammen von einem Lauf je Startwert; Wiederholungsläufe mit dem Sprachmodell wurden nicht gemacht (dessen Antworten können zwischen Läufen abweichen).

### Nur feste Regeln (ohne Sprachmodell), vollständig geschwärzte Angaben

| Messung | Angaben | vollständig | 95 %-Intervall |
|---|---|---|---|
| Vor den Regeländerungen (Startwerte 1 bis 3) | 2 832 | etwa 28 bis 30 % je Startwert | (alle drei Startwerte ähnlich) |
| Nach den Regeländerungen, Startwert 1 (Entwicklung) | 966 | 57,1 % | 54,0 bis 60,2 |
| Nach den Regeländerungen, Startwerte 2 und 3 (nur gemessen) | 1 866 | 58,7 % | 56,5 bis 60,9 |
| Andere Formulierungen (`alt`), Regeln eingefroren | 1 554 | 58,1 % | 55,6 bis 60,5 |

Der Wert „vorher“ nutzte für „vollständig“ noch die strengere Grenze 100 %. Nach Art (Startwerte 2 und 3, nach den Änderungen): Bank 100 %, Datum 96 %, E-Mail 94 %, Telefon 94 %, Anschrift 86 %, Kfz-Kennzeichen 77 %, Nummern 75 %, **Personennamen 23 %**. Auf den anders formulierten Sätzen: Telefon 98 %, Datum 98 %, Bank 97 %, E-Mail 93 %, Nummern 88 %, Anschrift 86 %, **Kfz-Kennzeichen 2 %**, Personennamen 18 %. Die Kennzeichen werden nur nach einer Beschriftung („Kennzeichen“, „registration“) erkannt, die Formulierung „Mein Kfz, B-AB 1234,“ bleibt unerkannt. Namen in laufenden Sätzen erkennen die festen Regeln nur nach Anrede, Beschriftung oder Grußformel; der Rest ist Aufgabe des Sprachmodells.

Nach Variante (Startwerte 1 bis 3, vollständig): Text-PDF und Scan liegen bei 56 bis 63 %, das simulierte Foto bei 48 bis 59 %. Deutsch und Englisch liegen nach den Regeländerungen nahe beieinander.

### Mit Sprachmodell (Gemma 3 4B, Q4_K_M, lokaler llama-server, CPU)

Aus Zeitgründen nur an den Text-PDFs einer Teilmenge:

| Teilmenge | Angaben | nur Regeln | Regeln + Modell | Fehlalarme bei Ablenkern |
|---|---|---|---|---|
| Startwert 2, 12 Dokumente | 169 | 57,4 % | 95,3 % (90,9 bis 97,6) | 4 von 115 (3,5 %) |
| `alt`, 24 Dokumente | 518 | etwa 60 % | 89,6 % (86,6 bis 91,9) | **47 von 280 (16,8 %)** |

Der erste Modelllauf auf Startwert 2 hatte noch 18 von 115 Fehlalarme (Zeitangaben wie „Ende des Monats“, „Dienstagabend“, „14 days“ und Beträge mit £ oder $); `llm::plausible` verwirft solche Funde jetzt. Auf den anders formulierten Texten meldet das Modell dagegen Zugnummern („EC 1234“) und Bestellnummern („B-86961417“) als Kennung, das Filter dafür gibt es nicht, weil es sonst auf diese Ablenker zugeschnitten wäre. Kennzeichen erkennt auch das Modell kaum (8 %).

### Grenzen dieser Messung

- Alles ist synthetisch: ein Dokumenttyp (Brief und Notiz), acht Schriftarten, simulierte statt echter Scans, keine Handschrift, keine Stempel, keine Tabellen. Es sagt nichts über echte Fotos und über Formulare.
- Die Satzvorlagen sind begrenzt. Die Zahlen auf den Startwerten 2 und 3 sind deshalb vermutlich zu gut, die Zahlen auf `alt` sind der ehrlichere Anhaltspunkt.
- Das Sprachmodell wurde nur an 36 Dokumenten gemessen, einmal je Dokument.
- Schräg liegende Zeilen werden mit achsenparallelen Rechtecken geschwärzt. Die Flächen ragen deshalb in Nachbarzeilen und Nachbarwörter: 5 bis 7 % der Tinte von normalem Text sind mitgeschwärzt (stärker bei Scan und Foto), und 2 bis 3 % der Ablenker (auf `alt` 5,5 %) werden miterfasst, meist Wörter direkt neben einer Fundstelle.
- Vollständige Daten, die kein Geburtsdatum sind (Termine), werden immer geschwärzt (konservativ; in der Messung getrennt als „Daten, die keine Geburtsdaten sind“ gezählt und nicht als Fehlalarm).

### Pixel-Leak-Test in der Testsuite

`crates/obelus-core/tests/leak.rs` schwärzt synthetische Scanseiten (12 pt, 6 bis 7 pt, gedreht um +3 und −2 Grad mit Rauschen, am Seitenrand), rendert die Ausgabe und verlangt, dass jeder Tintenpixel jeder Angabe schwarz ist. Danach liest er die Ausgabe erneut per OCR und sucht nach den Lösungsstrings. Vor der Anpassung der Boxen schlug er an den letzten Zeichen einer E-Mail-Adresse, einer IBAN und eines Namens an; dasselbe Muster trat bei „Tel: 0151 9876543“ im eingebetteten Bild auf. Beim Messen auf dem Foto-Korpus fiel außerdem ein Absturz in der Sortierung der OCR-Boxen auf (die Vergleichsfunktion war keine Totalordnung), der behoben ist.

## Handschrift

Auf 150 echten deutschen Handschriftzeilen sank der Zeichenfehler von 12 % auf 4 %, Umlaute und ß wurden statt zu 8 % zu 90 % richtig gelesen. Grund ist eine zweite Lesung mit einem kleinen Handschriftmodell (TrOCR, +63 MB) nur für unsichere Zeilen. Vorbehalt: Das Modell kennt diese Zeilen vermutlich aus dem Training. Unterschriften werden zu 100 % markiert, Fehlalarme auf Formularen halbierten sich (1,4 auf 0,7 je Seite). Quellen, Lizenzen, Kandidaten und Grenzen: [HANDSCHRIFT.md](HANDSCHRIFT.md).

## Fremde Datensätze

Es sind keine fremden Datensätze im Repo. Kandidaten für eigene Läufe, jeweils mit Lizenz prüfen: `gretelai/synthetic_pii_finance_multilingual` (Apache-2.0, enthält deutsche Texte mit PII-Auszeichnung) und `ai4privacy/open-pii-masking-500k-ai4privacy` (CC-BY-4.0). Texte daraus lassen sich mit `make_corpus.py`-ähnlichem Code zu PDFs rendern; Namensnennung beachten.

## Stabilität

Der Test `huge_text_stays_fast` stellt sicher, dass 60 000 Wörter in unter 90 Sekunden (im Debug-Build auf dem CI-Rechner etwa 25 bis 31 s, daher die großzügige Grenze) verarbeitet werden. Auf Texten über etwa 64 KB wurde die Regex-Engine mit den E-Mail-, Telefon- und Adressmustern auf einem Block extrem langsam (Minuten). Die Muster laufen deshalb jetzt zeilenweise, die Nummernregel blockweise.
