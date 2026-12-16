# Tech-Stack: Bewertung und Entscheidung

Ziel: Schwest soll leichtgewichtig sein, out of the box funktionieren (ohne eigenen Endpunkt, ohne Ollama), llama.cpp und Gemma 3 lokal nutzen und eine Oberfläche haben, die für alle einfach zu bedienen ist.

Die bisherige Python-App war mit 126 MB groß, weil PyInstaller Python, Tkinter, ONNX Runtime, OpenCV, NumPy und Pillow einpackt. Die eigentliche Arbeit machen aber nur PDFium, ein OCR-Modell und llama.cpp.

## Optionen

| | Tauri 2 (Rust + System-WebView) | egui / eframe (reines Rust) | Slint (Rust) | Python behalten, Qt |
|---|---|---|---|---|
| Programmgröße ohne Laufzeitdateien | ca. 3–5 MB | ca. 5–8 MB | ca. 4–7 MB | über 100 MB |
| Windows 10/11 | WebView2 ist ab Windows 11 vorinstalliert, bei Windows 10 lädt der Installer es nach | läuft ohne Zusatz | läuft ohne Zusatz | ja |
| Oberfläche | HTML/CSS: volle Gestaltungsfreiheit, echte Screenreader-Unterstützung durch den Browser | eigene Zeichnung, Barrierefreiheit über AccessKit noch lückenhaft | gut, Barrierefreiheit im Aufbau | Qt Widgets, sperriger |
| Drag-and-drop mit Dateipfaden | eingebaut | eingebaut | eingebaut | eingebaut |
| PDFium, OCR, llama.cpp | alles aus Rust ansprechbar | gleich | gleich | gleich |
| Aufwand | mittel | mittel, für „schön“ aber hoch | mittel | gering, aber Größe bleibt |

## Entscheidung: Tauri 2 mit Rust-Kern

Gewählt ist Tauri, weil die Oberfläche für „schön und für alle einfach“ entscheidend ist. HTML bringt Tastaturbedienung, Fokusführung, Screenreader-Rollen, Zoom, Hochkontrast und Dunkelmodus mit, die eine selbst gezeichnete GUI erst nachbauen müsste. Die Oberfläche braucht keinen Build-Schritt, keine Node-Abhängigkeiten und lädt nichts aus dem Netz (Schrift Atkinson Hyperlegible Next ist eingebettet).

Ablauf im Rust-Kern (`crates/schwest-core`):

1. **PDFium** (`pdfium-render`) rendert Seiten und liefert vorhandenen Text samt Position. Die DLL liegt neben der App (ca. 4 MB).
2. **OCR** mit `ocrs` (reines Rust, ONNX-frei, zwei Modelle von zusammen etwa 12 MB). Das ersetzt RapidOCR, ONNX Runtime und OpenCV.
3. **Erkennung**: feste Muster und ID-Regeln (1:1 aus der Python-Version übernommen, mit Tests) plus **Gemma 3 4B** über ein mitgeliefertes `llama-server.exe` von llama.cpp. Das Modell (2,5 GB) wird beim ersten Start einmalig geladen und per SHA-256 geprüft. Ollama und eigene Endpunkte entfallen.
4. **Ausgabe**: wie bisher nur neu erzeugte Seitenbilder, optional mit neuer unsichtbarer OCR-Textebene.

Erwartete Größe des Installers: grob 35 bis 45 MB statt 126 MB (App, PDFium, llama.cpp-Laufzeit, OCR-Modelle). Der Workflow meldet die echte Größe bei jedem Build.

## Offene Punkte

- **OCR-Qualität (geprüft, mit Einschränkung)**: Die OCR läuft im Test auf einer gerenderten Seite und schwärzt Scans korrekt. `ocrs` erkennt aber **Umlaute und ß nicht** und liefert ein „?“ (aus „Müller“ wird „M?ller“). Das Sprachmodell sieht denselben Text, die Schwärzung trifft deshalb trotzdem, aber die optionale Suchebene enthält „?“ statt Umlauten. Falls das nicht reicht, ist PaddleOCR über `ort` der Plan B. Er kostet etwa 15 MB mehr, weil die ONNX Runtime dazukommt. Die OCR-Anbindung sitzt hinter `ocr.rs` und ist austauschbar.
- **Nicht in dieser Umgebung geprüft**: der Windows-Build, der Start von `llama-server.exe` und echte Gemma-Anfragen.
- **Geprüft** sind Regeln, PDF-Ausgabe, PDFium-Rendering, OCR auf einer Scan-Seite, Text-Schwärzung, Abbruch, Modell-Download und die Oberfläche im Browser.
- **Windows 10 ohne WebView2**: der Installer lädt es dabei einmalig nach (siehe `tauri.conf.json`).
