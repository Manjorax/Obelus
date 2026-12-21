# Changelog

All notable changes to Obelus are documented here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), the versions follow [Semantic Versioning](https://semver.org/). New entries go in the **Unreleased** section; release notes are generated from it (see [CONTRIBUTING.md](CONTRIBUTING.md)). A German version of this file is [CHANGELOG.de.md](CHANGELOG.de.md).

## [Unreleased]

### Added
- Pixel leak test in the test suite: synthetic scan pages (12 pt, 6 to 7 pt, rotated, noisy, at the page edge) are redacted, the output PDF is rendered, every ink pixel of every secret must be black, and the output is read again with OCR.
- Every file now shows a warning when a reliable "everything found" cannot be assumed: the language model was not involved in some text sections (only the fixed rules applied), pages without recognizable text (text recognition uncertain), or uncertain spots. The warning stays visible after saving.

### Changed
- Result files now get a neutral name by default (`Obelus_geschwaerzt_001.pdf`, `Obelus_pseudonymisiert_001.pdf`), because the original file name can itself reveal confidential details such as a name or a diagnosis. A new setting keeps the original name; it warns about the risk in the settings and after saving.
- Documentation and license notices no longer mention the earlier OCR library (ocrs); they now name PaddleOCR, which Obelus actually uses.
- The changelog is now bilingual: `CHANGELOG.md` (English) and `CHANGELOG.de.md` (German). Release notes contain both languages, English first. "What's new" in the app shows the notes in the interface language; older releases without a language split are shown unchanged.

### Fixed
- Redaction boxes were too tight at the end of a line: in an embedded image, the last digit of "Tel: 0151 9876543" could stay visible. Boxes now reserve about one character width at the start and end of each OCR line, and the padding around a redaction grows with the text height (at least 4 px).
- A crash in the reading-order sort of recognised text lines on some pages with many tilted lines.

### Added
- Pixel leak test in the test suite: synthetic scan pages (12 pt, 6 to 7 pt, rotated, noisy, at the page edge) are redacted, the output PDF is rendered, every ink pixel of every secret must be black, and the output is read again with OCR.
- English and more formats in the fixed rules: UK and US street addresses with postcodes, dates with month names ("14 March 1985", "March 14, 1985"), US Social Security and UK National Insurance numbers, NHS and driver licence labels, North American phone numbers, vehicle registrations after a label such as "Kennzeichen" or "registration", English titles ("Ms Kowalczyk") and the name after a closing phrase ("Kind regards"). IBANs, phone numbers, dates and addresses that wrap onto the next line are now covered whole.
- Free-prose test corpus (German and English, scanner and photo simulation) and a pixel-based evaluation (`scripts/eval/make_corpus_free.py`, `eval_pixels`); results and limits are in `docs/TESTS.md`.

### Changed
- The changelog is now bilingual: `CHANGELOG.md` (English) and `CHANGELOG.de.md` (German). Release notes contain both languages, English first. "What's new" in the app shows the notes in the interface language; older releases without a language split are shown unchanged.
- Findings of the language model that are relative dates ("end of the month"), English durations ("14 days") or amounts with a pound or dollar sign are dropped.
- The README states honestly how well English documents are covered.

### Security
- Each release now lists the installer's SHA-256 checksum in its notes and carries a GitHub build attestation (provenance), verifiable with `gh attestation verify`. This is not a code signature.
- The key that protects the local language-model server is now generated with the operating system's cryptographic random source on all platforms. Previously Windows used a fallback derived from the clock and process id.

## [0.1.9] - 2026-12-17

### Fixed
- Singular and plural: for exactly one finding, page or file, messages now use the singular (for example "1 Fundstelle ohne Position" instead of "1 Fundstellen …", "1 finding without position" instead of "1 findings …"), in German and English.

## [0.1.8] - 2026-12-17

### Changed
- The app is now called **Obelus** (formerly Schwest). Installer, interface, documentation, update check and download addresses use the new name; the installer is called `Obelus-Setup.exe`. On first start, the data folder `%LOCALAPPDATA%\Schwest` (language model, consent, log) is renamed to `%LOCALAPPDATA%\Obelus`, so the model does not need to be downloaded again; settings are kept. The installer removes an existing installation under the old name. Older versions still point to new releases but no longer download the installer themselves: the notice leads to the download page.

## [0.1.7] - 2026-12-17

### Fixed
- "Redact" did not start because the input field "Also redact" and the Gemma dialog shared the same identifier.

### Added
- Bilingual: the interface is available in German and English. The default is the system language; it can be switched under Settings → Language (System, Deutsch, English), takes effect immediately and is saved. Error messages and the placeholders in pseudonymized PDFs ("Address 1" instead of "Adresse 1") follow the language. The README is available in English (README.md) and German (README.de.md). The detection rules remain tuned to German documents.

## [0.1.6] - 2026-12-17

### Fixed
- Handwriting read with low confidence or unreadable (framed in orange) could not be redacted and was missing from the list. Such spots are now separate "Handwriting" findings in the page list, preselected and deselectable, like signatures.

### Added
- "What's new": the update notice shows the release notes of all versions since the installed one before you update. If they are missing or cannot be retrieved, the section is left out.

## [0.1.5] - 2026-12-17

### Changed
- Documentation-only changes (Markdown, `docs/`, license texts, issue templates, measurement scripts) no longer trigger a build or release. Their entries here appear in the next release with a product change.

## [0.1.4] - 2026-12-17

### Added
- This changelog. The release notes of a release consist of the new entries in the Unreleased section.

## [0.1.3] - 2026-12-17

### Added
- Update function: "Update now" downloads the new installer from the release, verifies the SHA-256 checksum, starts it and exits Obelus. On failure the link to the download page remains. A `.sha256` file is published with every installer (#23).

## [0.1.2] - 2026-12-17

### Changed
- A newer version replaces the installed one directly, without the "Uninstall first?" prompt. Language model and settings are kept (#22).

## [0.1.1] - 2026-12-17

### Changed
- Every merge to main creates its own release with the next patch version; old releases stay untouched (#21).

## [0.1.0] - 2026-12-17

First version of the rebuilt Rust app (Tauri).

### Added
- Fully local PDF redaction: text recognition with PaddleOCR (ONNX), umlauts and scans, detection by rules and a local language model (Gemma 3 4B, downloaded on first start after accepting the Gemma terms) (#2, #3, #5).
- Review view for adding and removing redactions, custom areas, search; pseudonymization with placeholders ("Person 1") instead of black areas (#3).
- Handwriting: uncertain and unreadable lines as well as ink without text (signatures, stamps) are marked; second reading with a German handwriting model (TrOCR) on uncertain lines (#9, #10).
- Signatures are separate findings in the review view, preselected and deselectable; areas you draw yourself can be removed again (#16).
- Update check with a button and optionally at start, without installation and without transmitting any content (#20).
- Log file `%LOCALAPPDATA%\Obelus\Protokoll\obelus.log`, caught crashes with an error message, "Open log" button (#19).
- Measurement program and results (`docs/TESTS.md`, `docs/HANDSCHRIFT.md`), license notices and license texts of the libraries (#4, #5, #8, #9).
- Windows installer via GitHub Actions, README, community files and badges (#1, #2).

### Changed
- Bundle identifier `de.schwest.desktop` instead of `de.schwest.app` (#14).
- Installer releases carry the tag `v<version>`; the handwriting model is a separate pre-release `hand-model-1` (#17).
- GitHub Actions moved to Node 24; time limit of the test `huge_text_stays_fast` set to 90 s (#11, #12).
- README: honest limits for handwriting, note on the SmartScreen warning (#9, #15).

### Fixed
- Phone numbers were detected incorrectly; the model aborted on payslips (#7).
- Amounts, tariff abbreviations and labels on payslips were wrongly redacted as personal data (#13).
- Photos (windows, facades) were detected as signatures; the ink search now only runs on document-like pages (#18).
- Download link in the README and a broken start page demo (#6, #12).

[Unreleased]: https://github.com/Manjorax/Obelus/compare/v0.1.9...HEAD
[0.1.9]: https://github.com/Manjorax/Obelus/compare/v0.1.8...v0.1.9
[0.1.8]: https://github.com/Manjorax/Obelus/compare/v0.1.7...v0.1.8
[0.1.7]: https://github.com/Manjorax/Obelus/compare/v0.1.6...v0.1.7
[0.1.6]: https://github.com/Manjorax/Obelus/compare/v0.1.5...v0.1.6
[0.1.5]: https://github.com/Manjorax/Obelus/compare/v0.1.4...v0.1.5
[0.1.4]: https://github.com/Manjorax/Obelus/compare/v0.1.3...v0.1.4
[0.1.3]: https://github.com/Manjorax/Obelus/compare/v0.1.2...v0.1.3
[0.1.2]: https://github.com/Manjorax/Obelus/compare/v0.1.1...v0.1.2
[0.1.1]: https://github.com/Manjorax/Obelus/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/Manjorax/Obelus/releases/tag/v0.1.0
