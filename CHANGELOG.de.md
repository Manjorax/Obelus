# Änderungsprotokoll

Alle nennenswerten Änderungen an Obelus stehen hier. Das Format folgt [Keep a Changelog](https://keepachangelog.com/de/1.1.0/), die Versionen [Semantic Versioning](https://semver.org/lang/de/). Neue Einträge kommen in den Abschnitt **Unreleased**; aus ihm entstehen die Release-Notes (siehe [CONTRIBUTING.md](CONTRIBUTING.md)). Die englische Fassung dieser Datei ist [CHANGELOG.md](CHANGELOG.md).

## [Unreleased]

### Added
- Pixel-Leak-Test in der Testsuite: Synthetische Scan-Seiten (12 pt, 6 bis 7 pt, gedreht, verrauscht, am Seitenrand) werden geschwärzt, die Ausgabe-PDF wird gerendert, jeder Tintenpixel jeder Angabe muss schwarz sein, und die Ausgabe wird erneut per OCR gelesen.
- Jede Datei zeigt jetzt einen Warnhinweis, wenn man sich nicht blind auf „alles gefunden“ verlassen kann: Das Sprachmodell war bei einigen Textabschnitten nicht beteiligt (nur feste Regeln), Seiten ohne erkennbaren Text (Texterkennung unsicher) oder unsichere Stellen. Der Hinweis bleibt auch nach dem Speichern sichtbar.

### Changed
- Ergebnisdateien bekommen jetzt standardmäßig einen neutralen Namen (`Obelus_geschwaerzt_001.pdf`, `Obelus_pseudonymisiert_001.pdf`), weil schon der Originalname vertrauliche Angaben wie einen Namen oder eine Diagnose verraten kann. Eine neue Einstellung behält den Originalnamen; sie warnt in den Einstellungen und nach dem Speichern vor dem Risiko.
- Dokumentation und Lizenzhinweise nennen nicht mehr die frühere OCR-Bibliothek (ocrs), sondern PaddleOCR, das Obelus tatsächlich verwendet.
- Das Änderungsprotokoll ist zweisprachig: `CHANGELOG.md` (Englisch) und `CHANGELOG.de.md` (Deutsch). Die Release-Notes enthalten beide Sprachen, Englisch zuerst. „Was ist neu“ in der App zeigt die Notes in der Sprache der Oberfläche; ältere Releases ohne Sprachtrennung erscheinen unverändert.

### Fixed
- Schwärzungsboxen waren am Zeilenende zu knapp: In einem eingebetteten Bild konnte die letzte Ziffer von „Tel: 0151 9876543“ sichtbar bleiben. Die Boxen reservieren jetzt etwa eine Zeichenbreite am Anfang und Ende jeder OCR-Zeile, und der Rand um eine Schwärzung wächst mit der Schrifthöhe (mindestens 4 px).
- Ein Absturz bei der Sortierung der erkannten Textzeilen auf manchen Seiten mit vielen schrägen Zeilen.

### Added
- Pixel-Leak-Test in der Testsuite: Synthetische Scan-Seiten (12 pt, 6 bis 7 pt, gedreht, verrauscht, am Seitenrand) werden geschwärzt, die Ausgabe-PDF wird gerendert, jeder Tintenpixel jeder Angabe muss schwarz sein, und die Ausgabe wird erneut per OCR gelesen.
- Englisch und weitere Formate in den festen Regeln: britische und US-Anschriften mit Postleitzahl, Daten mit Monatsnamen („14 March 1985“, „March 14, 1985“), US-Social-Security- und britische National-Insurance-Nummern, Beschriftungen für NHS und Führerschein, nordamerikanische Telefonnummern, Kfz-Kennzeichen nach einer Beschriftung wie „Kennzeichen“ oder „registration“, englische Anreden („Ms Kowalczyk“) und der Name nach einer Grußformel („Kind regards“). IBAN, Telefonnummern, Daten und Anschriften, die in die nächste Zeile umbrechen, werden jetzt ganz erfasst.
- Testkorpus mit freiem Fließtext (Deutsch und Englisch, Scanner- und Fotosimulation) und eine pixelbasierte Auswertung (`scripts/eval/make_corpus_free.py`, `eval_pixels`); Ergebnisse und Grenzen stehen in `docs/TESTS.md`.

### Changed
- Das Änderungsprotokoll ist zweisprachig: `CHANGELOG.md` (Englisch) und `CHANGELOG.de.md` (Deutsch). Die Release-Notes enthalten beide Sprachen, Englisch zuerst. „Was ist neu“ in der App zeigt die Notes in der Sprache der Oberfläche; ältere Releases ohne Sprachtrennung erscheinen unverändert.
- Funde des Sprachmodells, die relative Zeitangaben („Ende des Monats“), englische Fristen („14 days“) oder Beträge mit Pfund- oder Dollarzeichen sind, werden verworfen.
- Die README sagt ehrlich, wie gut englische Dokumente abgedeckt sind.

### Security
- Jedes Release nennt jetzt die SHA-256-Prüfsumme des Installers in den Release-Notes und enthält einen GitHub-Herkunftsnachweis (Build-Attestation), prüfbar mit `gh attestation verify`. Das ist keine Code-Signatur.
- Der Schlüssel, der den lokalen Sprachmodell-Server schützt, wird auf allen Plattformen aus der kryptografischen Zufallsquelle des Betriebssystems erzeugt. Unter Windows kam er bisher aus einem Ersatzverfahren auf Basis von Uhrzeit und Prozess-ID.

## [0.1.9] - 2026-12-17

### Fixed
- Einzahl und Mehrzahl: Bei genau einem Treffer, einer Seite oder einer Datei stehen die Meldungen jetzt in der Einzahl (zum Beispiel „1 Fundstelle ohne Position“ statt „1 Fundstellen …“, „1 finding without position“ statt „1 findings …“), in Deutsch und Englisch.

## [0.1.8] - 2026-12-17

### Changed
- Die App heißt jetzt **Obelus** (früher Schwest). Installer, Oberfläche, Dokumentation, Update-Prüfung und Download-Adressen verwenden den neuen Namen; der Installer heißt `Obelus-Setup.exe`. Beim ersten Start wird der Datenordner `%LOCALAPPDATA%\Schwest` (Sprachmodell, Zustimmung, Protokoll) nach `%LOCALAPPDATA%\Obelus` umbenannt, das Modell muss nicht neu geladen werden; Einstellungen bleiben erhalten. Der Installer entfernt eine vorhandene Installation unter dem alten Namen. Ältere Versionen weisen weiterhin auf neue Releases hin, laden den Installer aber nicht mehr selbst: Der Hinweis führt zur Download-Seite.

## [0.1.7] - 2026-12-17

### Fixed
- „Schwärzen“ startete nicht, weil das Eingabefeld „Zusätzlich schwärzen“ und der Gemma-Dialog dieselbe Kennung hatten.

### Added
- Zweisprachig: Die Oberfläche gibt es auf Deutsch und Englisch. Standard ist die Systemsprache, umschaltbar unter Einstellungen → Sprache (System, Deutsch, English), sofort wirksam und gespeichert. Fehlermeldungen und die Platzhalter in pseudonymisierten PDFs („Address 1“ statt „Adresse 1“) folgen der Sprache. README gibt es auf Englisch (README.md) und Deutsch (README.de.md). Die Erkennungsregeln bleiben auf deutsche Dokumente abgestimmt.

## [0.1.6] - 2026-12-17

### Fixed
- Unsicher gelesene oder unlesbare Handschrift (orange umrahmt) war nicht schwärzbar und fehlte in der Liste. Solche Stellen sind jetzt eigene Treffer „Handschrift“ in der Seitenliste, vorausgewählt und abwählbar, wie Unterschriften.

### Added
- „Was ist neu“: Der Update-Hinweis zeigt die Release-Notes aller Versionen seit der installierten, bevor man aktualisiert. Fehlen sie oder ist die Abfrage nicht möglich, bleibt der Bereich weg.

## [0.1.5] - 2026-12-17

### Changed
- Reine Doku-Änderungen (Markdown, `docs/`, Lizenztexte, Issue-Vorlagen, Messskripte) lösen keinen Build und kein Release mehr aus. Ihre Einträge hier erscheinen im nächsten Release mit Produktänderung.

## [0.1.4] - 2026-12-17

### Added
- Dieses Änderungsprotokoll. Die Release-Notes eines Releases bestehen aus den neuen Einträgen dieses Abschnitts.

## [0.1.3] - 2026-12-17

### Added
- Update-Funktion: „Jetzt aktualisieren“ lädt den neuen Installer aus dem Release, prüft die SHA-256-Summe, startet ihn und beendet Obelus. Bei Fehler bleibt der Link zur Download-Seite. Zu jedem Installer wird eine `.sha256`-Datei veröffentlicht (#23).

## [0.1.2] - 2026-12-17

### Changed
- Eine neuere Version ersetzt die installierte direkt, ohne die Rückfrage „Vorher deinstallieren?“. Sprachmodell und Einstellungen bleiben erhalten (#22).

## [0.1.1] - 2026-12-17

### Changed
- Jeder Merge auf main erzeugt ein eigenes Release mit der nächsten Patch-Version, alte Releases bleiben unverändert stehen (#21).

## [0.1.0] - 2026-12-17

Erste Version der neu gebauten Rust-App (Tauri).

### Added
- Schwärzen von PDFs vollständig lokal: Texterkennung mit PaddleOCR (ONNX), Umlaute und Scans, Erkennung durch Regeln und ein lokales Sprachmodell (Gemma 3 4B, Download beim ersten Start nach Zustimmung zu den Gemma-Bedingungen) (#2, #3, #5).
- Prüfansicht zum Nach- und Entschwärzen, eigene Bereiche, Suche; Pseudonymisierung mit Platzhaltern („Person 1“) statt schwarzer Flächen (#3).
- Handschrift: unsichere und unlesbare Zeilen sowie Tinte ohne Text (Unterschriften, Stempel) werden markiert; zweite Lesung mit einem deutschen Handschriftmodell (TrOCR) auf unsicheren Zeilen (#9, #10).
- Unterschriften sind in der Prüfansicht eigene Treffer, vorausgewählt und abwählbar; selbst gezogene Bereiche lassen sich wieder entfernen (#16).
- Update-Prüfung mit Knopf und optional beim Start, ohne Installation und ohne Übertragung von Inhalten (#20).
- Protokolldatei `%LOCALAPPDATA%\Obelus\Protokoll\obelus.log`, abgefangene Abstürze mit Fehlermeldung, Knopf „Protokoll öffnen“ (#19).
- Messprogramm und Ergebnisse (`docs/TESTS.md`, `docs/HANDSCHRIFT.md`), Lizenzhinweise und Lizenztexte der Bibliotheken (#4, #5, #8, #9).
- Windows-Installer über GitHub Actions, README, Community-Dateien und Abzeichen (#1, #2).

### Changed
- Bundle-Kennung `de.schwest.desktop` statt `de.schwest.app` (#14).
- Installer-Releases tragen den Tag `v<Version>`, das Handschrift-Modell liegt als eigenes Pre-release `hand-model-1` (#17).
- GitHub-Actions auf Node 24 gehoben; Zeitgrenze des Tests `huge_text_stays_fast` auf 90 s (#11, #12).
- README: ehrliche Grenzen bei Handschrift, Hinweis zur SmartScreen-Warnung (#9, #15).

### Fixed
- Telefonnummern wurden falsch erkannt; das Modell brach bei Gehaltsmitteilungen ab (#7).
- Beträge, Tarifkürzel und Beschriftungen auf Gehaltsabrechnungen wurden fälschlich als persönliche Daten geschwärzt (#13).
- Fotos (Fenster, Fassaden) wurden als Unterschrift erkannt; die Tintensuche läuft nur noch auf dokumentartigen Seiten (#18).
- Download-Link in der README und fehlerhafte Startseiten-Demo (#6, #12).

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
