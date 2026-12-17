# Mitmachen bei Obelus

Danke für dein Interesse! Fehlerberichte, Ideen und Pull Requests sind willkommen.

## Fehler und Ideen

- Nutze die [Issue-Vorlagen](https://github.com/Manjorax/Obelus/issues/new/choose).
- **Lade niemals echte, vertrauliche Dokumente hoch.** Beschreibe das Problem oder verwende ein erfundenes Beispiel-PDF.
- Sicherheitsrelevante Probleme bitte nicht öffentlich melden, sondern wie in [SECURITY.md](SECURITY.md) beschrieben.

## Entwicklungsumgebung

> Hinweis: Dieser Abschnitt beschreibt den aktuellen technischen Stand und kann sich ändern, falls Technik oder Oberfläche der App umgebaut werden.

Voraussetzung ist [Rust](https://rustup.rs) (stable). Der Kern lässt sich auf jedem Betriebssystem testen:

```bash
python scripts/fetch_assets.py --platform linux   # PDFium für die Tests (Linux)
OBELUS_PDFIUM_DIR=src-tauri/resources cargo test -p obelus-core
```

Den Windows-Installer baut der Workflow **Windows-Installer**. Lokal unter Windows x64: `python scripts/fetch_assets.py`, `cargo install tauri-cli --version "=2.13.1" --locked`, dann `cargo tauri build`. Die Oberfläche liegt als einfaches HTML, CSS und JavaScript in `ui/` und lässt sich ohne Build-Schritt im Browser ansehen (dort mit Beispieldaten). Hintergründe zur Technik: [docs/TECHSTACK.md](docs/TECHSTACK.md).

## Pull Requests

1. Forke das Repo und arbeite auf einem eigenen Branch.
2. Halte Änderungen klein und thematisch zusammenhängend.
3. Führe vor dem Einreichen `cargo test -p obelus-core` aus.
4. Beschreibe im Pull Request, was sich ändert und warum. Ergänze bei Änderungen an der Oberfläche einen Screenshot.
5. Aktualisiere die Dokumentation, wenn sich Verhalten ändert.
6. Trage deine Änderung in beide Änderungsprotokolle unter **Unreleased** ein: [CHANGELOG.md](CHANGELOG.md) auf Englisch und [CHANGELOG.de.md](CHANGELOG.de.md) auf Deutsch (Abschnitt Added, Changed, Fixed oder Removed, ein Satz, am Ende die PR-Nummer). Beide Dateien haben dieselbe Struktur: gleiche Abschnitte, gleiche `###`-Überschriften (englisch), gleich viele Einträge in derselben Reihenfolge. Das prüft der Workflow (`python3 scripts/release_notes.py --check`). Daraus entstehen die Release-Notes, beide Sprachen, Englisch zuerst: Jeder Merge auf main erzeugt ein Release, und dessen Notes sind die Einträge aus Unreleased, die noch in keinem früheren Release standen. „Was ist neu“ in der App zeigt den Teil in der Sprache der Oberfläche. Ein PR, der nur Dokumentation ändert (Markdown, `docs/`, Lizenztexte, Issue-Vorlagen, `scripts/eval/`), löst weder Build noch Release aus; sein Eintrag erscheint im nächsten Release mit Produktänderung. Wer eine neue Haupt- oder Nebenversion beginnt, verschiebt die Einträge in beiden Dateien in einen Abschnitt `## [X.Y.0] - Datum` und erhöht die Version in `src-tauri/tauri.conf.json`.
7. Commit-Nachrichten und PR-Titel schreibst du auf Englisch (kurzer Imperativ, zum Beispiel „Fix singular in status messages“). Die PR-Beschreibung darf Deutsch oder Englisch sein.

## Lizenz deiner Beiträge

Mit einem Beitrag erklärst du dich einverstanden, dass er unter der [Obelus-Lizenz](LICENSE) veröffentlicht wird. Neue Drittanbieter-Abhängigkeiten müssen mit dieser Lizenz vereinbar sein und in [THIRD_PARTY.md](THIRD_PARTY.md) aufgeführt werden.
