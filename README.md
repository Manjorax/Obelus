<div align="center">

# Schwest

**PDFs stapelweise schwärzen – lokal, dauerhaft und ohne Cloud-Zwang.**

[![Windows EXE](https://github.com/Manjorax/Schwest/actions/workflows/windows.yml/badge.svg)](https://github.com/Manjorax/Schwest/actions/workflows/windows.yml)
[![Release](https://img.shields.io/github/v/release/Manjorax/Schwest?label=Release)](https://github.com/Manjorax/Schwest/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/Manjorax/Schwest/total?label=Downloads)](https://github.com/Manjorax/Schwest/releases)
[![Lizenz: kostenlos, kein Verkauf](https://img.shields.io/badge/Lizenz-kostenlos%2C%20kein%20Verkauf-blue)](LICENSE)
![Plattform: Windows 10/11 x64](https://img.shields.io/badge/Plattform-Windows%2010%2F11%20x64-0078D4)
![Verarbeitung: lokal](https://img.shields.io/badge/Verarbeitung-lokal-2ea44f)

[**⬇ Schwest.exe herunterladen**](https://github.com/Manjorax/Schwest/releases/latest/download/Schwest.exe)

</div>

<!-- Screenshot einfügen: docs/screenshots/hauptfenster.png -->
<!-- ![Schwest Hauptfenster](docs/screenshots/hauptfenster.png) -->

> **Screenshots folgen.** Ablageort: [`docs/screenshots/`](docs/screenshots/).

## Inhalt

- [Funktionen](#funktionen)
- [Installation](#installation)
- [Verwendung](#verwendung)
- [Modellanbieter](#modellanbieter)
- [Was die Ausgabe enthält](#was-die-ausgabe-enthält)
- [Grenzen und Verantwortung](#grenzen-und-verantwortung)
- [Mitmachen](#mitmachen)
- [Lizenz](#lizenz)

## Funktionen

- **Stapelverarbeitung:** mehrere PDFs oder ganze Ordner in einem Durchgang.
- **Text- und Scan-PDFs:** Dokumente mit Textebene ebenso wie Bild-PDFs aus dem Scanner. Die Schrifterkennung (OCR) läuft lokal.
- **Erkennung sensibler Angaben:** ein Sprachmodell plus feste Regeln für bekannte Beschriftungen wie ID-, Registrierungs- und Vorgangsnummern. Eigene Begriffe lassen sich ergänzen.
- **Dauerhafte Schwärzung:** Die Ausgabe enthält nur neu erzeugte Seitenbilder. Der geschwärzte Inhalt ist nicht mehr im PDF enthalten.
- **Lokal zuerst:** Nach dem einmaligen Modell-Download arbeitet Schwest offline.
- **Originale bleiben unverändert:** Ergebnisse landen als `*_geschwaerzt.pdf` in einem eigenen Ausgabeordner.

## Installation

1. [Schwest.exe herunterladen](https://github.com/Manjorax/Schwest/releases/latest/download/Schwest.exe).
2. Datei öffnen. Eine Installation ist nicht nötig.

**Voraussetzungen:** Windows 10 oder 11 (x64). Empfohlen sind 16 GB RAM. Eine dedizierte Grafikkarte wird nicht benötigt.

Beim ersten Stapel lädt Schwest einmalig das Standardmodell **Gemma 3 4B IT** (Q4_K_M, etwa 2,5 GB) herunter und prüft die SHA-256-Summe. Dafür werden Internetzugang und freier Speicher benötigt. Das Modell liegt danach unter `%LOCALAPPDATA%\Schwest\Modelle`. Es unterliegt den [Gemma-Nutzungsbedingungen](https://ai.google.dev/gemma/terms).

## Verwendung

1. PDFs oder einen Ordner hinzufügen. Die Ordnerauswahl importiert PDFs direkt aus dem gewählten Ordner.
2. Optional unter **Zusätzliche Begriffe** bekannte Namen und andere Werte, durch Kommas getrennt, ergänzen.
3. **Stapel schwärzen** anklicken.
4. Ergebnisse per Doppelklick öffnen und **vor der Weitergabe prüfen**.

## Modellanbieter

Standardmäßig nutzt Schwest das mitgelieferte, lokal laufende Modell. Unter **Modellanbieter** sind Alternativen wählbar.

<details>
<summary><strong>Ollama lokal</strong></summary>

Das Dropdown **Lokales Modell** zeigt installierte Modelle an, wenn Ollama läuft. Über **Modelle aktualisieren** lässt sich die Liste neu einlesen. Das Feld ist frei editierbar, etwa für `ministral-3:3b`. Ohne Tag verwendet Ollama `:latest`. Schwest installiert Ollama nur, wenn diese Option gewählt wird und Ollama fehlt.

</details>

<details>
<summary><strong>Eigener OpenAI-kompatibler Endpunkt</strong></summary>

Eingegeben werden Basis-URL (z. B. `http://127.0.0.1:1234/v1`), Modellname und bei Bedarf ein API-Schlüssel. Schwest nutzt die Chat-Completions-API. Auch eine vollständige URL mit `/chat/completions` ist möglich. Der API-Schlüssel bleibt nur für die laufende Sitzung im Speicher. Für entfernte Server bitte HTTPS verwenden.

**Datenschutz:** OCR bleibt lokal, aber Schwest sendet den erkannten Dokumenttext an den gewählten Endpunkt. Wähle für vertrauliche Dokumente einen Endpunkt, dem du vertraust.

</details>

## Was die Ausgabe enthält

Schwest schwärzt erkannte Fundstellen dauerhaft in den Seitenbildern. Bei erkannten Stellen in Scans wird die jeweilige OCR-Zeile abgedeckt. Textschicht, Anhänge, Formulare, Links und Metadaten des Originals werden nicht übernommen.

Mit **Geschwärzte PDFs durchsuchbar machen** erzeugt Schwest zusätzlich eine neue, unsichtbare Textebene. Sie wird ausschließlich aus der bereits geschwärzten Ausgabe erkannt. Zeilen, die eine Schwärzung berühren, werden vorsichtshalber ausgelassen. Das kostet etwas Zeit und läuft lokal.

## Grenzen und Verantwortung

> [!WARNING]
> Die automatische Erkennung kann Inhalte übersehen oder zu viel schwärzen. Prüfe jedes Ergebnis, bevor du es weitergibst.

- Schwierig sind Handschrift, schlecht lesbare Scans, kleine Schrift und ungewöhnliche Layouts.
- Die Flächenzahl im Status zählt geschwärzte Bereiche, nicht sensible Angaben.
- Seiten ohne erkannten Text und Modellvorschläge ohne zuordenbare Fundstelle erscheinen im Status der jeweiligen Datei.
- Passwortgeschützte PDFs werden übersprungen und als Fehler gemeldet.

## Mitmachen

Fehler melden, Ideen einbringen und Code beitragen ist willkommen. Siehe [CONTRIBUTING.md](CONTRIBUTING.md) für Entwicklungsumgebung, Build und Pull Requests. Sicherheitslücken bitte gemäß [SECURITY.md](SECURITY.md) melden.

## Lizenz

Schwest ist **Source Available, aber keine Open-Source-Software** im Sinne der OSI-Definition, weil der Verkauf untersagt ist.

Schwest darf kostenlos genutzt, verändert und kostenlos weitergegeben werden, auch im beruflichen Einsatz. **Der Verkauf der App und veränderter Fassungen ist untersagt.** Der genaue Text steht in [LICENSE](LICENSE). Bibliotheken und Modelle behalten ihre [eigenen Lizenzbedingungen](THIRD_PARTY.md).

Fassungen, die bereits unter der GNU AGPL v3 veröffentlicht wurden (bis einschließlich Quellstand `5ff3f43`), behalten die Rechte aus ihrer [damaligen Lizenz](licenses/legacy-AGPL-3.0.txt). Der aktuelle Download enthält PDFium anstelle der früheren AGPL-PDF-Bibliothek.

Schwest lädt beim ersten Start das Sprachmodell Gemma 3 herunter. Dafür gelten die [Gemma-Nutzungsbedingungen](https://ai.google.dev/gemma/terms) und die [Richtlinie zur unzulässigen Nutzung](https://ai.google.dev/gemma/prohibited_use_policy). Details stehen in [THIRD_PARTY.md](THIRD_PARTY.md).

## Technik

Schwest ist in Rust geschrieben (Tauri 2, PDFium, ocrs, mitgeliefertes llama.cpp mit Gemma 3) und ohne Ollama oder eigenen Endpunkt sofort einsatzbereit. Begründung und offene Punkte stehen in [docs/TECHSTACK.md](docs/TECHSTACK.md).
