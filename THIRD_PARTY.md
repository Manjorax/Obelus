# Drittanbieter-Komponenten

Die Schwest-Lizenz gilt für die App und ihren eigenen Code. Drittanbieter-
Komponenten unterliegen weiterhin ihren jeweiligen Lizenzbedingungen. Die
Windows-Installer enthält die mitgelieferten Lizenztexte im Verzeichnis
`licenses` des Programmpakets, darunter `RUST-CRATES.txt` mit den Lizenztexten aller
Rust-Bibliotheken (erzeugt von `scripts/gen_crate_licenses.py` beim Bauen).

- [llama.cpp](https://github.com/ggml-org/llama.cpp) unter der MIT-Lizenz.
  Das Windows-Paket enthält auch LLVM OpenMP. Dessen Lizenztext liegt neben
  der Laufzeit.
- [PDFium](https://pdfium.googlesource.com/pdfium) (BSD-3-Clause und Apache-2.0)
  über [pdfium-render](https://github.com/ajrcarey/pdfium-render) und die
  Binärdateien von [pdfium-binaries](https://github.com/bblanchon/pdfium-binaries).
- [PaddleOCR](https://github.com/PaddlePaddle/PaddleOCR) (Apache-2.0) mit den über
  [RapidOCR](https://github.com/RapidAI/RapidOCR) bereitgestellten ONNX-Modellen sowie
  [ONNX Runtime](https://github.com/microsoft/onnxruntime) (MIT) und [ort](https://github.com/pykeio/ort) für die Texterkennung.
- [Tauri](https://tauri.app) (MIT oder Apache-2.0) und weitere Rust-Bibliotheken
  mit ihren jeweiligen Lizenzen. Die Oberfläche nutzt die Schrift
  [Atkinson Hyperlegible Next](https://github.com/googlefonts/atkinson-hyperlegible-next)
  unter der SIL Open Font License (`ui/fonts/OFL.txt`).
- Rust-Bibliotheken mit abweichenden Bedingungen (Stand `cargo license`):
  MPL-2.0 für `cssparser`, `selectors`, `dtoa-short`, `option-ext` (dateibezogenes
  Copyleft; Schwest verändert sie nicht, der Quelltext ist bei crates.io
  verfügbar), CDLA-Permissive-2.0 für `webpki-roots`, BSD-3-Clause für
  `brotli`, `subtle` und weitere. Wo eine Doppellizenz mit LGPL-2.1 angeboten
  wird (`r-efi`), wählt Schwest MIT oder Apache-2.0. Lizenztexte und
  Urhebervermerke liefert das Quellpaket jeder Bibliothek; die genaue Liste
  steht in `Cargo.lock`.
- Optionales Handschriftmodell: [EpsilonGreedy/TrOCR_small_german_handwritten](https://huggingface.co/EpsilonGreedy/TrOCR_small_german_handwritten)
  (Academic Free License 3.0), abgeleitet von
  [microsoft/trocr-small-handwritten](https://huggingface.co/microsoft/trocr-small-handwritten) (MIT) und feinabgestimmt auf
  [fhswf/german_handwriting](https://huggingface.co/datasets/fhswf/german_handwriting) (AFL-3.0). Schwest wandelt es mit
  `scripts/export_hand_model.py` in ONNX um (int8) und legt einen Lizenzhinweis daneben.
- Die OCR-Modelle von ocrs wurden laut Projekt auf offenen Datensätzen
  trainiert, darunter HierText (CC BY-SA 4.0). Eine eigene Lizenzdatei für die
  Modelle nennt das Projekt nicht (Stand der Prüfung).
- Das separat von Hugging Face heruntergeladene Gemma-Modell unterliegt
  den [Gemma-Nutzungsbedingungen](https://ai.google.dev/gemma/terms).
  Schwest liefert die Modelldatei nicht selbst aus. Sie wird nach ausdrücklicher Zustimmung zu den
  Gemma-Bedingungen beim ersten Start direkt von Hugging Face geladen (Quantisierung von bartowski, fester Stand
  per SHA-256 geprüft).

## Hinweis zu Gemma

Gemma is provided under and subject to the Gemma Terms of Use found at
https://ai.google.dev/gemma/terms. Die Richtlinie zur unzulässigen Nutzung
steht unter https://ai.google.dev/gemma/prohibited_use_policy. Wer Schwest
zusammen mit dem Modell weitergibt (zum Beispiel auf einem USB-Stick), muss
dem Empfänger die Gemma-Nutzungsbedingungen mitgeben und die dortigen
Nutzungsbeschränkungen weiterreichen.
