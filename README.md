# Schwest

Schwest schwärzt PDF-Dateien stapelweise unter Windows 10/11 (x64). Die App rendert jede Seite, erkennt Text in PDFs und Scans und erkennt sensible Angaben mit Ollama und festen Mustern. Die Ausgabe enthält nur neu erzeugte Seitenbilder.

## Starten

1. [Schwest.exe herunterladen](https://github.com/Manjorax/Schwest/raw/refs/heads/main/Schwest.exe).
2. [Ollama für Windows installieren](https://ollama.com/download/windows) und starten.
3. Einmalig in PowerShell `ollama pull qwen2.5:3b` ausführen. Für einen PC mit 32 GB RAM steht optional `ollama pull qwen2.5:7b` zur Verfügung. 3B ist die Voreinstellung für 16 GB. Eine dedizierte GPU ist optional. CPU-Verarbeitung kann bei großen PDFs dauern.
4. Schwest starten, mehrere PDFs oder einen Ordner auswählen und **Stapel schwärzen** anklicken. Die Ordnerauswahl importiert PDFs direkt aus dem gewählten Ordner.
5. Die Ergebnisse per Doppelklick öffnen und vor der Weitergabe prüfen. Unter **Zusätzliche Begriffe** lassen sich bekannte Namen und andere Werte durch Kommas getrennt ergänzen.

Die App nutzt Ollama über `127.0.0.1:11434` mit einem der beiden lokal installierten Modelle. Nach der Einrichtung ist die Verarbeitung offline möglich. OCR läuft mit RapidOCR und ONNX Runtime. Die PDFs bleiben im Original erhalten. Schwest schreibt separate Dateien mit dem Suffix `_geschwaerzt.pdf` in den Ausgabeordner.

## Was die Ausgabe enthält

Schwest schwärzt erkannte Fundstellen dauerhaft in den Seitenbildern. Bei erkannten Stellen in Scans wird die jeweilige OCR-Zeile abgedeckt. Textschicht, Anhänge, Formulare, Links und Metadaten des Originals werden nicht übernommen. Die Ausgabe bleibt visuell lesbar, ist aber nicht durchsuchbar.

Die automatische Erkennung kann Inhalte übersehen oder zu viel schwärzen. Das gilt besonders für Handschrift, schwer lesbare Scans, kleine Schrift und ungewöhnliche Dokumentlayouts. Flächen im Status sind geschwärzte Bereiche und entsprechen nicht der Anzahl sensibler Angaben. Seiten ohne erkannten Text und Modellvorschläge ohne zuordenbare Fundstelle erscheinen bei der jeweiligen Datei im Status. Passwortgeschützte PDFs werden übersprungen und als Fehler gemeldet.

## Bauen

Unter Windows x64 mit Python 3.12:

```powershell
python -m pip install -r requirements-build.txt
python smoke_test.py
python -m PyInstaller --noconfirm --clean --onefile --windowed --name Schwest --collect-all rapidocr_onnxruntime --collect-binaries onnxruntime schwest.py
```

Der Workflow **Windows EXE** baut die Datei, prüft sie auf Windows und legt sie im Repo ab. Der Smoke-Test prüft den OCR- und PDF-Export mit einem Modell-Ersatz. Der Modell-Download ist getrennt von der EXE.

Die Quelltexte stehen unter der GNU AGPL v3. PyMuPDF und die übrigen Abhängigkeiten unterliegen ihren jeweiligen Lizenzen.
