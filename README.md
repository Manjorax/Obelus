# Schwest

Schwest schwärzt PDF-Dateien stapelweise unter Windows 10/11 (x64). Die App rendert jede Seite, erkennt Text in PDFs und Scans und erkennt sensible Angaben mit Ollama und festen Mustern. Die Ausgabe enthält nur neu erzeugte Seitenbilder.

## Starten

1. [Schwest.exe herunterladen](https://github.com/Manjorax/Schwest/releases/latest/download/Schwest.exe) und öffnen.
2. PDFs oder einen Ordner hinzufügen und **Stapel schwärzen** anklicken. Die Ordnerauswahl importiert PDFs direkt aus dem gewählten Ordner.
3. Die Ergebnisse per Doppelklick öffnen und vor der Weitergabe prüfen. Unter **Zusätzliche Begriffe** lassen sich bekannte Namen und andere Werte durch Kommas getrennt ergänzen.

Die Windows-EXE enthält llama.cpp. Beim ersten Stapel lädt sie automatisch **Gemma 3 4B IT** (Q4_K_M, etwa 2,5 GB) herunter und prüft die SHA-256-Summe. Der Modell-Download benötigt einmalig Internetzugang und freien Speicher. Schwest speichert das Modell unter `%LOCALAPPDATA%\Schwest\Modelle`. Weitere Stapel laufen offline. Die Voreinstellung ist für PCs mit 16 GB RAM ausgelegt und benötigt keine dedizierte GPU. Die Modellgewichte unterliegen den [Gemma-Nutzungsbedingungen](https://ai.google.dev/gemma/terms).

Schwest verarbeitet PDFs mit vorhandener Textebene ebenso wie Bild-PDFs aus dem Scanner ohne OCR. RapidOCR erkennt die Schrift lokal. Das Sprachmodell erhält nur Text und benötigt keine Vision-Funktion. Regeln für bekannte Beschriftungen erkennen unter anderem ID-, Registrierungs- und Vorgangsnummern zusätzlich zur Modellerkennung. Die PDFs bleiben im Original erhalten. Schwest schreibt separate Dateien mit dem Suffix `_geschwaerzt.pdf` in den Ausgabeordner.

## Optional mit Ollama

Wähle unter **Modellanbieter** den Eintrag **Ollama lokal**. Das Dropdown **Lokales Modell** zeigt die installierten Modelle an, wenn Ollama läuft. Über **Modelle aktualisieren** kannst du die Liste neu einlesen. Das Feld ist frei editierbar, etwa für `ministral-3:3b`. Schwest lädt das gewählte lokale Modell bei Bedarf. Ohne Tag verwendet Ollama `:latest`. Schwest installiert Ollama nur, wenn du diese Option verwendest und Ollama fehlt.

## Eigener OpenAI-kompatibler Endpunkt

Unter **Modellanbieter → Eigener OpenAI-Endpunkt** lassen sich die Basis-URL (z. B. `http://127.0.0.1:1234/v1`), der Modellname und bei Bedarf ein API-Schlüssel eingeben. Schwest verwendet die Chat-Completions-API. Auch eine vollständige URL mit `/chat/completions` ist möglich. Der API-Schlüssel bleibt für die laufende Sitzung im Speicher. Für entfernte Server HTTPS verwenden.

Bei dieser Auswahl bleibt OCR lokal. Schwest sendet den erkannten Dokumenttext an den gewählten Endpunkt. Die Ollama-Einrichtung wird dabei übersprungen.

## Was die Ausgabe enthält

Schwest schwärzt erkannte Fundstellen dauerhaft in den Seitenbildern. Bei erkannten Stellen in Scans wird die jeweilige OCR-Zeile abgedeckt. Textschicht, Anhänge, Formulare, Links und Metadaten des Originals werden nicht übernommen. Standardmäßig besteht die Ausgabe aus Seitenbildern. Mit **Geschwärzte PDFs durchsuchbar machen** erzeugt Schwest anschließend eine neue, unsichtbare Textebene per OCR. Sie wird ausschließlich aus der bereits geschwärzten Ausgabe erkannt. Erkannte Zeilen, die eine Schwärzung berühren, werden vorsichtshalber ausgelassen. Die zusätzliche OCR läuft lokal und braucht etwas mehr Zeit.

Die automatische Erkennung kann Inhalte übersehen oder zu viel schwärzen. Das gilt besonders für Handschrift, schwer lesbare Scans, kleine Schrift und ungewöhnliche Dokumentlayouts. Flächen im Status sind geschwärzte Bereiche und entsprechen nicht der Anzahl sensibler Angaben. Seiten ohne erkannten Text und Modellvorschläge ohne zuordenbare Fundstelle erscheinen bei der jeweiligen Datei im Status. Passwortgeschützte PDFs werden übersprungen und als Fehler gemeldet.

## Bauen

Unter Windows x64 mit Python 3.12:

```powershell
python -m pip install -r requirements-build.txt
python fetch_llama_runtime.py
python smoke_test.py
python -m PyInstaller --noconfirm --clean Schwest.spec
```

Der Workflow **Windows EXE** baut die Datei, prüft sie auf Windows und veröffentlicht sie als Download und im Repo. Der reguläre Smoke-Test prüft die eingebettete Laufzeit und den PDF-Export ohne echten Modell-Download. Mit der Option `verify_gemma` prüft der Workflow zusätzlich den ersten Modell-Download und eine echte Anfrage an die gepackte EXE.


## Lizenz

Schwest darf kostenlos genutzt, verändert und kostenlos weitergegeben werden, auch im beruflichen Einsatz. Der Verkauf der App und veränderter Fassungen ist untersagt. Der genaue Lizenztext steht in [LICENSE](LICENSE). Bibliotheken und Modelle behalten ihre [eigenen Lizenzbedingungen](THIRD_PARTY.md).

Bereits unter GNU AGPL v3 veröffentlichte Fassungen bis einschließlich des früheren Quellstands `5ff3f43` behalten die Rechte aus ihrer [damaligen Lizenz](licenses/legacy-AGPL-3.0.txt). Der neue Download enthält PDFium anstelle der früheren AGPL-PDF-Bibliothek.
