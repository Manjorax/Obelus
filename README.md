<div align="center">

[Deutsch](README.de.md) · **English**

# Obelus

*Formerly named Schwest.*

**Redacts confidential details in PDFs, permanently, on your own computer and without the cloud.**

[![Windows installer](https://github.com/Manjorax/Obelus/actions/workflows/windows.yml/badge.svg)](https://github.com/Manjorax/Obelus/actions/workflows/windows.yml)
[![Release](https://img.shields.io/github/v/release/Manjorax/Obelus?label=Release)](https://github.com/Manjorax/Obelus/releases/latest)
[![License: free, no sale](https://img.shields.io/badge/License-free%2C%20no%20sale-blue)](LICENSE)
![Platform: Windows 10/11 x64](https://img.shields.io/badge/Platform-Windows%2010%2F11%20x64-0078D4)
![Processing: local](https://img.shields.io/badge/Processing-local-2ea44f)

[**⬇ Download Obelus (Windows)**](https://github.com/Manjorax/Obelus/releases/latest/download/Obelus-Setup.exe)

</div>

![Obelus in action: drop PDFs, review the findings, save](docs/screenshots/en/demo.gif)

| Start | Review | Result |
|---|---|---|
| ![Obelus start screen](docs/screenshots/en/start.png) | ![Review view with findings, handwriting and a signature marked](docs/screenshots/en/review.png) | ![Result list after redaction](docs/screenshots/en/result.png) |

_Interface preview with invented sample data._

## Why Obelus?

- **Your document never leaves your computer.** Text recognition and the language model run locally. There is no account, no cloud and no telemetry. After the one-time model download, everything works offline.
- **Truly redacted, not just covered.** The output consists of newly rendered page images. The redacted content is no longer in the PDF.
- **You have the last word.** Before saving, you review every finding and can remove hits or add more.
- **Scans, handwriting and signatures too.** Uncertain spots are marked instead of being skipped silently.
- **Made for batches.** Many PDFs or whole folders in one run, originals stay unchanged.

## Contents

- [Why Obelus?](#why-obelus)
- [Features](#features)
- [Installation](#installation)
- [Usage](#usage)
- [Privacy and models](#privacy-and-models)
- [What the output contains](#what-the-output-contains)
- [Limits and responsibility](#limits-and-responsibility)
- [Contributing](#contributing)
- [License](#license)

## Features

- **Batch processing:** several PDFs or whole folders in one run.
- **Text and scanned PDFs:** documents with a text layer as well as image PDFs from a scanner. Text recognition (OCR) runs locally.
- **Detection of sensitive details:** a language model plus fixed rules for known labels such as ID, registration and case numbers. You can add your own terms.
- **Review before saving:** the review view shows every finding. You can remove hits and add more by clicking a word, dragging a rectangle or searching for a term. Only then is the new PDF created.
- **Pseudonymize (optional):** instead of black boxes, Obelus inserts placeholders such as “Person 1”. Identical details get the same placeholder in all files of the same run. The switch is in the settings and is off by default.
- **Permanent redaction:** the output contains only newly rendered page images. The redacted content is no longer in the PDF.
- **Local first:** after the one-time model download, Obelus works offline.
- **German and English:** the interface follows the system language and can be switched in the settings (German, English or system). The fixed rules cover German and English formats (UK and US addresses, postcodes, dates with month names, National Insurance and Social Security numbers, phone numbers); how well that works is measured in [docs/TESTS.md](docs/TESTS.md) (German) and summarised in the [limits](#limits-and-responsibility).
- **Originals stay unchanged:** results are saved in a separate output folder with a neutral name such as `Obelus_geschwaerzt_001.pdf`, because the original file name can itself reveal confidential details. A setting keeps the original name instead.

## Installation

1. [Download Obelus-Setup.exe](https://github.com/Manjorax/Obelus/releases/latest/download/Obelus-Setup.exe).
2. Open the installer. It sets up Obelus for the current user, no administrator rights needed.

**About Windows SmartScreen:** the installer is not digitally signed because Obelus has no code-signing certificate. Windows therefore shows “Windows protected your PC” on launch. This is common for unsigned programs, but it also means Windows cannot confirm the origin. Download the installer only from this releases page. If you trust it, choose **More info** and then **Run anyway**. The source code and build instructions are in this repository.

**Requirements:** Windows 10 or 11 (x64). 16 GB of RAM is recommended. A dedicated graphics card is not needed.

Obelus brings everything it needs, including llama.cpp. No setup or separate server is required. For the first batch, Obelus asks you to accept the Gemma terms, then downloads the default model **Gemma 3 4B IT** (Q4_K_M, about 2.5 GB) once and checks its SHA-256 sum. This needs internet access and free disk space. The model is then stored under `%LOCALAPPDATA%\Obelus\Modelle`. It is subject to the [Gemma Terms of Use](https://ai.google.dev/gemma/terms).

## Usage

1. Drag PDFs or a folder onto the window, or add them with **Choose PDFs** or **Choose a whole folder**.
2. Optionally add known names and other terms, separated by commas, under **Settings → Also redact**.
3. Click **Redact**. Obelus looks for the spots and shows them for review.
4. Use **Review** to remove or add spots, then **Redact and save**. **Save** accepts all found spots without review.
5. Look at the results with **Open** and **check them before passing them on**.

The language can be changed under **Settings → Language** and takes effect immediately.

## Privacy and models

- **Local:** PDF contents, recognized text and hits are processed only on this computer. The language model runs through the bundled llama.cpp, text recognition through ONNX Runtime.
- **Only download:** for the first batch, Obelus downloads the language model **Gemma 3 4B IT** (about 2.5 GB) once and checks the SHA-256 sum. Before that it asks you to accept the [Gemma Terms of Use](https://ai.google.dev/gemma/terms). After that no internet is needed.
- **Update check:** on request, Obelus asks GitHub for a newer version. Only the request with the IP address is transmitted, no files or contents. The check on start can be turned off (see [Updates](#updates)).
- **Log without contents:** the local log contains program steps and errors, but no file names or document contents (see [If something goes wrong](#if-something-goes-wrong)).
- **Models and licenses:** all libraries and models with their licenses are listed in [THIRD_PARTY.md](THIRD_PARTY.md).

## What the output contains

Obelus permanently redacts detected spots in the page images. For detected spots in scans, the whole OCR line is covered. The text layer, attachments, forms, links and metadata of the original are not carried over.

With **Make the result searchable** (in the settings), Obelus additionally creates a new, invisible text layer. It is recognized only from the already redacted output. Lines that touch a redaction are left out as a precaution. This takes some time and runs locally.

## Limits and responsibility

> [!WARNING]
> Automatic detection can miss content or redact too much. Check every result before you pass it on.

- Language of the documents: the fixed rules cover German and English formats. On a synthetic test set of letters and notes in free prose (German and English, simulated scans and photos, 8 to 14 pt) the fixed rules alone fully covered about 58 % of the personal details (95 % confidence 56 to 61 %): phone numbers, dates, IBANs, email addresses and addresses mostly above 85 %, vehicle plates only after a label such as “registration”, and names mostly not (18 to 23 %). With the language model, a subset of the same set (36 documents, text layer) reached 90 to 95 %, but the model also flagged 3 to 17 % of the distractors (times, deadlines, train and order numbers). The test set is synthetic and uses one kind of document; real photos, handwriting and stamps are not covered. Treat the result as a first pass and always check it in the review view. Phone numbers, email addresses, IBANs and card numbers do not depend on the language.
- Handwriting: with the optional handwriting model (`ocr/hand`, +63 MB), Obelus reads uncertain lines a second time. On German sample lines the character error rate dropped from 12 % to 4 %, but that figure is too optimistic because the model probably knows these lines from its training. Other people's handwriting, short single values and stamps stay weak. The review view marks uncertain spots, illegible writing and signatures with a yellow dashed outline; a click redacts them. Numbers and limits: [docs/HANDSCHRIFT.md](docs/HANDSCHRIFT.md) (German).
- Poorly legible scans, small print and unusual layouts are also difficult.
- The number of redacted spots counts areas, not sensitive details.
- Pages without recognized text and model suggestions without a matching location appear in the status of the file concerned.
- Password-protected PDFs are skipped and reported as errors.

## Contributing

Bug reports, ideas and code contributions are welcome. See [CONTRIBUTING.md](CONTRIBUTING.md) for the development environment, build and pull requests. Please report security vulnerabilities as described in [SECURITY.md](SECURITY.md).

## License

Obelus is **source available but not open-source software** in the sense of the OSI definition, because selling it is prohibited.

Obelus may be used, modified and passed on free of charge, including for professional use. **Selling the app and modified versions is prohibited.** The exact text is in [LICENSE](LICENSE). Libraries and models keep their [own license terms](THIRD_PARTY.md).

Versions already published under the GNU AGPL v3 (up to and including source state `5ff3f43`) keep the rights from their [license at the time](licenses/legacy-AGPL-3.0.txt). The current installer contains PDFium instead of the earlier AGPL PDF library.

On first start, Obelus downloads the Gemma 3 language model. The [Gemma Terms of Use](https://ai.google.dev/gemma/terms) and the [Prohibited Use Policy](https://ai.google.dev/gemma/prohibited_use_policy) apply. Details are in [THIRD_PARTY.md](THIRD_PARTY.md).

## Technology

Obelus is written in Rust (Tauri 2, PDFium, PaddleOCR via ONNX Runtime, bundled llama.cpp with Gemma 3) and is ready to use without Ollama or a custom endpoint. Reasoning and open points are in [docs/TECHSTACK.md](docs/TECHSTACK.md) (German).

## If something goes wrong

Obelus writes a log with program steps and errors, but without file names or contents, to `%LOCALAPPDATA%\Obelus\Protokoll\obelus.log`. In the app, **Open log** opens the folder. For a crash without a message, the Windows Event Viewer also helps (Windows Logs, Application, source “Application Error”) with the faulting module and exception code.

## Updates

Obelus can check for a newer version (Settings → “Check for updates”) and, if you wish, does so on start. It queries the public release information on GitHub. No files or contents are transmitted, only the request itself with the IP address. When a new version exists, a notice appears. **Update now** downloads the installer from GitHub (from this project only), compares it with the SHA-256 checksum published with the release, starts it and closes Obelus. Without a checksum in the release, or on an error, the link to the download page remains. There is no background update: it happens only when you click. The checksum protects against damaged downloads, but it is not a digital signature: it lies in the same release as the installer, so it does not help if the release itself were replaced. Each release therefore also names the checksum in its notes and carries a GitHub build attestation (provenance) that ties the installer to its source commit and build run; you can verify it with `gh attestation verify Obelus-Setup.exe -R Manjorax/Obelus`. The installer is not code-signed, so Windows SmartScreen may warn about an unknown publisher. The check on start can be turned off in the settings.

## Versions

The repository tracks only the major and minor version (`src-tauri/tauri.conf.json`, currently 0.1). Every merge to main automatically builds the next patch version in the Windows build (v0.1.1, v0.1.2 …) and creates its own release with an installer. Earlier releases stay unchanged. To start a new major or minor version, raise the number in `tauri.conf.json`.
