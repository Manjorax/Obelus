<div align="center">

**Deutsch** · [English](README.md)

# Obelus

*Früher: Schwest.*

**Schwärzt vertrauliche Angaben in PDFs, dauerhaft, auf deinem Rechner und ohne Cloud.**

[![Windows-Installer](https://github.com/Manjorax/Obelus/actions/workflows/windows.yml/badge.svg)](https://github.com/Manjorax/Obelus/actions/workflows/windows.yml)
[![Release](https://img.shields.io/github/v/release/Manjorax/Obelus?label=Release)](https://github.com/Manjorax/Obelus/releases/latest)
[![Lizenz: kostenlos, kein Verkauf](https://img.shields.io/badge/Lizenz-kostenlos%2C%20kein%20Verkauf-blue)](LICENSE)
![Plattform: Windows 10/11 x64](https://img.shields.io/badge/Plattform-Windows%2010%2F11%20x64-0078D4)
![Verarbeitung: lokal](https://img.shields.io/badge/Verarbeitung-lokal-2ea44f)

[**⬇ Obelus herunterladen (Windows)**](https://github.com/Manjorax/Obelus/releases/latest/download/Obelus-Setup.exe)

</div>

![Obelus in Aktion: PDFs ablegen, Treffer prüfen, speichern](docs/screenshots/de/demo.gif)

| Start | Prüfansicht | Ergebnis |
|---|---|---|
| ![Obelus Startansicht](docs/screenshots/de/start.png) | ![Prüfansicht mit Treffern, Handschrift und Unterschrift markiert](docs/screenshots/de/pruefansicht.png) | ![Ergebnisliste nach dem Schwärzen](docs/screenshots/de/ergebnis.png) |

_Vorschau der Oberfläche mit erfundenen Beispieldaten._

## Warum Obelus?

- **Dein Dokument verlässt den Rechner nicht.** Texterkennung und Sprachmodell laufen lokal. Es gibt kein Konto, keine Cloud und keine Telemetrie. Nach dem einmaligen Modell-Download funktioniert alles offline.
- **Wirklich geschwärzt, nicht nur überdeckt.** Die Ausgabe besteht aus neu erzeugten Seitenbildern. Der geschwärzte Inhalt steckt nicht mehr im PDF.
- **Du hast das letzte Wort.** Vor dem Speichern prüfst du jede Fundstelle und kannst Treffer entfernen oder ergänzen.
- **Auch Scans, Handschrift und Unterschriften.** Unsichere Stellen werden markiert, statt sie still zu übergehen.
- **Für Stapel gemacht.** Viele PDFs oder ganze Ordner in einem Durchgang, Originale bleiben unverändert.

## Inhalt

- [Warum Obelus?](#warum-obelus)
- [Funktionen](#funktionen)
- [Installation](#installation)
- [Verwendung](#verwendung)
- [Datenschutz und Modelle](#datenschutz-und-modelle)
- [Was die Ausgabe enthält](#was-die-ausgabe-enthält)
- [Grenzen und Verantwortung](#grenzen-und-verantwortung)
- [Mitmachen](#mitmachen)
- [Lizenz](#lizenz)

## Funktionen

- **Stapelverarbeitung:** mehrere PDFs oder ganze Ordner in einem Durchgang.
- **Text- und Scan-PDFs:** Dokumente mit Textebene ebenso wie Bild-PDFs aus dem Scanner. Die Schrifterkennung (OCR) läuft lokal.
- **Erkennung sensibler Angaben:** ein Sprachmodell plus feste Regeln für bekannte Beschriftungen wie ID-, Registrierungs- und Vorgangsnummern. Eigene Begriffe lassen sich ergänzen.
- **Prüfen vor dem Speichern:** In der Prüfansicht sehen Sie jede gefundene Stelle, können Treffer wieder entfernen und weitere per Klick auf ein Wort, Rechteck oder Suchbegriff ergänzen. Erst danach entsteht die neue PDF.
- **Pseudonymisieren (optional):** Statt schwarzer Flächen setzt Obelus Platzhalter wie „Person 1“ ein. Gleiche Angaben bekommen in allen Dateien desselben Durchgangs denselben Platzhalter. Der Schalter steht in den Einstellungen und ist standardmäßig aus.
- **Dauerhafte Schwärzung:** Die Ausgabe enthält nur neu erzeugte Seitenbilder. Der geschwärzte Inhalt ist nicht mehr im PDF enthalten.
- **Lokal zuerst:** Nach dem einmaligen Modell-Download arbeitet Obelus offline.
- **Deutsch und Englisch:** Die Oberfläche folgt der Systemsprache und lässt sich in den Einstellungen umstellen. Die festen Regeln decken deutsche und englische Formate ab (britische und US-Anschriften, Postleitzahlen, Daten mit Monatsnamen, National-Insurance- und Social-Security-Nummern, Telefonnummern); wie gut das funktioniert, steht in [docs/TESTS.md](docs/TESTS.md) und in den [Grenzen](#grenzen-und-verantwortung).
- **Originale bleiben unverändert:** Ergebnisse landen in einem eigenen Ausgabeordner mit neutralem Namen wie `Obelus_geschwaerzt_001.pdf`, weil schon der Originalname vertrauliche Angaben verraten kann. Eine Einstellung behält stattdessen den Originalnamen.

## Installation

1. [Obelus-Setup.exe herunterladen](https://github.com/Manjorax/Obelus/releases/latest/download/Obelus-Setup.exe).
2. Installer öffnen. Er richtet Obelus für den aktuellen Benutzer ein, Administratorrechte sind nicht nötig.

**Hinweis zu Windows SmartScreen:** Der Installer ist nicht digital signiert, weil Obelus kein Code-Signing-Zertifikat besitzt. Windows zeigt deshalb beim Start „Der Computer wurde durch Windows geschützt“ an. Das ist bei unsignierten Programmen üblich, bedeutet aber auch, dass Windows die Herkunft nicht bestätigen kann. Laden Sie den Installer nur von dieser Releases-Seite. Wenn Sie ihm vertrauen, wählen Sie **Weitere Informationen** und dann **Trotzdem ausführen**. Den Quelltext und die Bauanleitung finden Sie in diesem Repository.

**Voraussetzungen:** Windows 10 oder 11 (x64). Empfohlen sind 16 GB RAM. Eine dedizierte Grafikkarte wird nicht benötigt.

Obelus bringt alles Nötige mit, auch llama.cpp. Eine Einrichtung oder ein eigener Server ist nicht erforderlich. Beim ersten Stapel fragt Obelus nach der Zustimmung zu den Gemma-Bedingungen und lädt dann einmalig das Standardmodell **Gemma 3 4B IT** (Q4_K_M, etwa 2,5 GB) herunter und prüft die SHA-256-Summe. Dafür werden Internetzugang und freier Speicher benötigt. Das Modell liegt danach unter `%LOCALAPPDATA%\Obelus\Modelle`. Es unterliegt den [Gemma-Nutzungsbedingungen](https://ai.google.dev/gemma/terms).

## Verwendung

1. PDFs oder einen Ordner auf das Fenster ziehen oder über **PDFs auswählen** bzw. **Ganzen Ordner auswählen** hinzufügen.
2. Optional unter **Einstellungen → Zusätzlich schwärzen** bekannte Namen und andere Begriffe, durch Kommas getrennt, ergänzen.
3. **Schwärzen** anklicken. Obelus sucht die Stellen und zeigt sie zur Prüfung an.
4. Mit **Prüfen** Stellen entfernen oder ergänzen, dann **Schwärzen und speichern**. Mit **Speichern** übernehmen Sie alle gefundenen Stellen ohne Prüfung.
5. Ergebnisse mit **Öffnen** ansehen und **vor der Weitergabe prüfen**.

## Datenschutz und Modelle

- **Lokal:** PDF-Inhalte, erkannter Text und Treffer werden nur auf diesem Computer verarbeitet. Das Sprachmodell läuft über das mitgelieferte llama.cpp, die Texterkennung über ONNX Runtime.
- **Einziger Download:** Beim ersten Stapel lädt Obelus einmalig das Sprachmodell **Gemma 3 4B IT** (etwa 2,5 GB) und prüft die SHA-256-Summe. Davor fragt es nach der Zustimmung zu den [Gemma-Nutzungsbedingungen](https://ai.google.dev/gemma/terms). Danach ist kein Internet mehr nötig.
- **Update-Prüfung:** Auf Wunsch fragt Obelus bei GitHub nach einer neueren Version. Übertragen wird nur die Anfrage mit der IP-Adresse, keine Dateien oder Inhalte. Die Prüfung beim Start lässt sich abschalten (siehe [Updates](#updates)).
- **Protokoll ohne Inhalte:** Das lokale Protokoll enthält Programmschritte und Fehler, aber keine Dateinamen oder Dokumentinhalte (siehe [Bei Problemen](#bei-problemen)).
- **Modelle und Lizenzen:** Alle Bibliotheken und Modelle samt Lizenzen stehen in [THIRD_PARTY.md](THIRD_PARTY.md).

## Was die Ausgabe enthält

Obelus schwärzt erkannte Fundstellen dauerhaft in den Seitenbildern. Bei erkannten Stellen in Scans wird die jeweilige OCR-Zeile abgedeckt. Textschicht, Anhänge, Formulare, Links und Metadaten des Originals werden nicht übernommen.

Mit **Ergebnis durchsuchbar machen** (in den Einstellungen) erzeugt Obelus zusätzlich eine neue, unsichtbare Textebene. Sie wird ausschließlich aus der bereits geschwärzten Ausgabe erkannt. Zeilen, die eine Schwärzung berühren, werden vorsichtshalber ausgelassen. Das kostet etwas Zeit und läuft lokal.

## Grenzen und Verantwortung

> [!WARNING]
> Die automatische Erkennung kann Inhalte übersehen oder zu viel schwärzen. Prüfe jedes Ergebnis, bevor du es weitergibst.

- Handschrift: Mit dem optionalen Handschriftmodell (`ocr/hand`, +63 MB) liest Obelus unsichere Zeilen ein zweites Mal. Auf deutschen Beispielzeilen sank der Zeichenfehler von 12 % auf 4 %, der Wert ist aber zu optimistisch, weil das Modell diese Zeilen vermutlich aus dem Training kennt. Fremde Handschrift, kurze Einzelwerte und Stempel bleiben schwach. Unsichere Stellen, nicht lesbare Schrift und Unterschriften markiert die Prüfansicht gelb gestrichelt; ein Klick schwärzt sie. Zahlen und Grenzen: [docs/HANDSCHRIFT.md](docs/HANDSCHRIFT.md).
- Sprache der Dokumente: Die festen Regeln decken deutsche und englische Formate ab. Auf einem synthetischen Testsatz aus Briefen und Notizen in freiem Fließtext (Deutsch und Englisch, simulierte Scans und Fotos, 8 bis 14 pt) schwärzten die festen Regeln allein etwa 58 % der personenbezogenen Angaben vollständig (95 % Vertrauensbereich 56 bis 61 %): Telefonnummern, Daten, IBAN, E-Mail-Adressen und Anschriften meist über 85 %, Kfz-Kennzeichen nur nach einer Beschriftung wie „Kennzeichen“ und Namen überwiegend nicht (18 bis 23 %). Mit dem Sprachmodell erreichte eine Teilmenge desselben Satzes (36 Dokumente, Textebene) 90 bis 95 %, das Modell markierte aber auch 3 bis 17 % der Ablenker (Uhrzeiten, Fristen, Zug- und Bestellnummern). Der Testsatz ist synthetisch und besteht aus einer Art Dokument; echte Fotos, Handschrift und Stempel sind nicht abgedeckt. Das Ergebnis ist ein erster Durchgang und gehört immer in der Prüfansicht kontrolliert. Telefonnummern, E-Mail-Adressen, IBAN und Kartennummern sind sprachunabhängig.
- Schwierig sind außerdem schlecht lesbare Scans, kleine Schrift und ungewöhnliche Layouts.
- Die Zahl der geschwärzten Stellen zählt Flächen, nicht sensible Angaben.
- Seiten ohne erkannten Text und Modellvorschläge ohne zuordenbare Fundstelle erscheinen im Status der jeweiligen Datei.
- Passwortgeschützte PDFs werden übersprungen und als Fehler gemeldet.

## Mitmachen

Fehler melden, Ideen einbringen und Code beitragen ist willkommen. Siehe [CONTRIBUTING.md](CONTRIBUTING.md) für Entwicklungsumgebung, Build und Pull Requests. Sicherheitslücken bitte gemäß [SECURITY.md](SECURITY.md) melden.

## Lizenz

Obelus ist **Source Available, aber keine Open-Source-Software** im Sinne der OSI-Definition, weil der Verkauf untersagt ist.

Obelus darf kostenlos genutzt, verändert und kostenlos weitergegeben werden, auch im beruflichen Einsatz. **Der Verkauf der App und veränderter Fassungen ist untersagt.** Der genaue Text steht in [LICENSE](LICENSE). Bibliotheken und Modelle behalten ihre [eigenen Lizenzbedingungen](THIRD_PARTY.md).

Fassungen, die bereits unter der GNU AGPL v3 veröffentlicht wurden (bis einschließlich Quellstand `5ff3f43`), behalten die Rechte aus ihrer [damaligen Lizenz](licenses/legacy-AGPL-3.0.txt). Der aktuelle Installer enthält PDFium anstelle der früheren AGPL-PDF-Bibliothek.

Obelus lädt beim ersten Start das Sprachmodell Gemma 3 herunter. Dafür gelten die [Gemma-Nutzungsbedingungen](https://ai.google.dev/gemma/terms) und die [Richtlinie zur unzulässigen Nutzung](https://ai.google.dev/gemma/prohibited_use_policy). Details stehen in [THIRD_PARTY.md](THIRD_PARTY.md).

## Technik

Obelus ist in Rust geschrieben (Tauri 2, PDFium, PaddleOCR über ONNX Runtime, mitgeliefertes llama.cpp mit Gemma 3) und ohne Ollama oder eigenen Endpunkt sofort einsatzbereit. Begründung und offene Punkte stehen in [docs/TECHSTACK.md](docs/TECHSTACK.md).

## Bei Problemen

Obelus schreibt ein Protokoll mit Programmschritten und Fehlern, aber ohne Dateinamen oder Inhalte, nach `%LOCALAPPDATA%\Obelus\Protokoll\obelus.log`. In der App öffnet **Protokoll öffnen** den Ordner. Bei einem Absturz ohne Meldung hilft zusätzlich die Windows-Ereignisanzeige (Windows-Protokolle, Anwendung, Quelle „Application Error“) mit dem fehlerhaften Modul und dem Ausnahmecode.

## Updates

Obelus kann nach einer neueren Version suchen (Einstellungen → „Auf Update prüfen“) und tut das auf Wunsch beim Start. Dafür fragt es die öffentliche Release-Angabe bei GitHub ab. Es werden keine Dateien oder Inhalte übertragen, nur die Anfrage selbst mit der IP-Adresse. Bei einer neuen Version erscheint ein Hinweis. **Jetzt aktualisieren** lädt den Installer von GitHub (nur aus diesem Projekt), vergleicht ihn mit der im Release mitveröffentlichten SHA-256-Prüfsumme, startet ihn und beendet Obelus. Ohne Prüfsumme im Release oder bei einem Fehler bleibt der Link zur Download-Seite. Es gibt kein Hintergrund-Update: Es passiert nur auf Ihren Klick. Die Prüfsumme schützt vor beschädigten Downloads, sie ist aber keine digitale Signatur: Sie liegt im selben Release wie der Installer und hilft daher nicht, falls das Release selbst ausgetauscht würde. Jedes Release nennt die Prüfsumme deshalb zusätzlich in den Release-Notes und enthält einen GitHub-Herkunftsnachweis (Build-Attestation), der den Installer an Quell-Commit und Build-Lauf bindet; prüfbar mit `gh attestation verify Obelus-Setup.exe -R Manjorax/Obelus`. Der Installer ist nicht Code-signiert, deshalb kann Windows SmartScreen vor einem unbekannten Herausgeber warnen. Die Suche beim Start lässt sich in den Einstellungen abschalten.

## Versionen

Das Repository führt nur Haupt- und Nebenversion (`src-tauri/tauri.conf.json`, derzeit 0.1). Jeder Merge auf main baut beim Windows-Build automatisch die nächste Patch-Version (v0.1.1, v0.1.2 …) und legt dafür ein eigenes Release mit Installer an. Frühere Releases bleiben unverändert stehen. Wer eine neue Haupt- oder Nebenversion beginnen will, erhöht die Zahl in `tauri.conf.json`.
