# Drittanbieter-Komponenten

Die Schwest-Lizenz gilt für die App und ihren eigenen Code. Drittanbieter-
Komponenten unterliegen weiterhin ihren jeweiligen Lizenzbedingungen. Die
Windows-Datei enthält die mitgelieferten Lizenztexte im Verzeichnis
`licenses` des Programmpakets.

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
- Das separat von Hugging Face heruntergeladene Gemma-Modell unterliegt
  den [Gemma-Nutzungsbedingungen](https://ai.google.dev/gemma/terms).
