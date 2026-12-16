# Schwest

Schwest schwärzt PDF-Dateien stapelweise unter Windows 10/11 (x64). Die App rendert jede Seite, erkennt Text in PDFs und Scans und erkennt sensible Angaben mit Ollama und festen Mustern. Die Ausgabe enthält nur neu erzeugte Seitenbilder.

## Starten

1. [Schwest.exe herunterladen](https://github.com/Manjorax/Schwest/raw/refs/heads/main/Schwest.exe).
2. Schwest starten, PDFs oder einen Ordner auswählen und **Stapel schwärzen** anklicken. Die Ordnerauswahl importiert PDFs direkt aus dem gewählten Ordner.
3. Beim ersten Start eines Stapels installiert Schwest bei Bedarf Ollama für Windows und lädt das gewählte Modell, falls es lokal fehlt. Dafür sind eine Internetverbindung und mehrere GB freier Speicher erforderlich. Optional lässt sich die Einrichtung vorab über **Jetzt einrichten** starten.
4. Die Ergebnisse per Doppelklick öffnen und vor der Weitergabe prüfen. Unter **Zusätzliche Begriffe** lassen sich bekannte Namen und andere Werte durch Kommas getrennt ergänzen.

Ministral 3B ist die Voreinstellung für 16 GB RAM. Auf PCs mit 32 GB kannst du zum Beispiel `ministral-3:8b` eingeben. Das Dropdown **Lokales Modell** zeigt die bereits installierten Modelle an, wenn Ollama läuft. Über **Modelle aktualisieren** kannst du die Liste neu einlesen. Das Feld ist weiterhin frei editierbar. Gib dort den Ollama-Namen mit Tag ein, zum Beispiel `qwen3:4b`. Schwest lädt den angegebenen Namen bei Bedarf automatisch. Ohne Tag verwendet Ollama `:latest`. Das gewählte Modell muss zur verfügbaren Hardware passen und Chat-Antworten als JSON liefern können. Eine dedizierte GPU ist optional. CPU-Verarbeitung kann bei großen PDFs dauern.

Schwest verarbeitet PDFs mit vorhandener Textebene ebenso wie Bild-PDFs aus dem Scanner ohne OCR. RapidOCR erkennt die Schrift lokal. Das gewählte Sprachmodell erhält Text und benötigt keine Vision-Funktion.

Die App nutzt Ollama über `127.0.0.1:11434` mit dem gewählten lokalen Modell. Nach der Einrichtung ist die Verarbeitung offline möglich. OCR läuft mit RapidOCR und ONNX Runtime. Die PDFs bleiben im Original erhalten. Schwest schreibt separate Dateien mit dem Suffix `_geschwaerzt.pdf` in den Ausgabeordner.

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
python smoke_test.py
python -m PyInstaller --noconfirm --clean Schwest.spec
```

Der Workflow **Windows EXE** baut die Datei, prüft sie auf Windows und legt sie im Repo ab. Der Smoke-Test prüft den OCR- und PDF-Export mit einem Modell-Ersatz. Die EXE lädt bei Bedarf den offiziellen Ollama-Installer, dessen SHA-256-Prüfsumme sie vor dem Start überprüft, und das gewählte lokale Modell. Der Smoke-Test lädt weder Installer noch Modell.

Die Quelltexte stehen unter der GNU AGPL v3. PyMuPDF und die übrigen Abhängigkeiten unterliegen ihren jeweiligen Lizenzen.
