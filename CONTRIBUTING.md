# Mitmachen bei Schwest

Danke für dein Interesse! Fehlerberichte, Ideen und Pull Requests sind willkommen.

## Fehler und Ideen

- Nutze die [Issue-Vorlagen](https://github.com/Manjorax/Schwest/issues/new/choose).
- **Lade niemals echte, vertrauliche Dokumente hoch.** Beschreibe das Problem oder verwende ein erfundenes Beispiel-PDF.
- Sicherheitsrelevante Probleme bitte nicht öffentlich melden, sondern wie in [SECURITY.md](SECURITY.md) beschrieben.

## Entwicklungsumgebung

> Hinweis: Dieser Abschnitt beschreibt den aktuellen technischen Stand und kann sich ändern, falls Technik oder Oberfläche der App umgebaut werden.

Voraussetzung ist Windows x64 mit Python 3.12.

```powershell
python -m pip install -r requirements-build.txt
python fetch_llama_runtime.py
python smoke_test.py
python -m PyInstaller --noconfirm --clean Schwest.spec
```

Der Workflow **Windows EXE** baut die Datei, prüft sie auf Windows und veröffentlicht sie als Download. Der reguläre Smoke-Test prüft die eingebettete Laufzeit und den PDF-Export ohne echten Modell-Download. Mit der Option `verify_gemma` prüft der Workflow zusätzlich den ersten Modell-Download und eine echte Anfrage an die gepackte EXE.

`Schwest.exe` im Repo wird vom Workflow erzeugt. Bitte nicht von Hand ändern oder einchecken.

## Pull Requests

1. Forke das Repo und arbeite auf einem eigenen Branch.
2. Halte Änderungen klein und thematisch zusammenhängend.
3. Führe vor dem Einreichen `python smoke_test.py` aus.
4. Beschreibe im Pull Request, was sich ändert und warum. Ergänze bei Änderungen an der Oberfläche einen Screenshot.
5. Aktualisiere die Dokumentation, wenn sich Verhalten ändert.

## Lizenz deiner Beiträge

Mit einem Beitrag erklärst du dich einverstanden, dass er unter der [Schwest-Lizenz](LICENSE) veröffentlicht wird. Neue Drittanbieter-Abhängigkeiten müssen mit dieser Lizenz vereinbar sein und in [THIRD_PARTY.md](THIRD_PARTY.md) aufgeführt werden.
