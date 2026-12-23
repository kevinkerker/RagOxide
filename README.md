# RagOxide

Lokale Wissens-App: Dokumente einlesen, durchsuchen und Fragen dazu beantworten, alles auf dem eigenen Rechner (Rust-Workspace, Desktop-App mit Tauri 2 unter `app/`, Oberfläche unter `ui/`). Lizenz: FSL-1.1-ALv2 (`LICENSE.md`).

## Installation unter macOS

Voraussetzung: macOS 14 oder neuer auf Apple Silicon. Das DMG aus dem Release öffnen und `RagOxide` auf den Verweis `Applications` ziehen (der Ordner „Programme“ im Finder).

**Erster Start (Gatekeeper):** Die App ist nur ad hoc signiert und nicht von Apple notarisiert (ADR 0302). macOS blockiert deshalb den ersten Start mit dem Hinweis, dass der Entwickler nicht verifiziert ist bzw. die App nicht geöffnet werden kann. So öffnet man sie trotzdem:

- **macOS 14:** im Finder unter `Programme` Rechtsklick (oder Ctrl-Klick) auf `RagOxide` → „Öffnen“, im Dialog erneut „Öffnen“.
- **ab macOS 15:** die App einmal öffnen und die Meldung mit „Fertig“ schließen. Dann Systemeinstellungen → „Datenschutz & Sicherheit“ → unten bei „RagOxide wurde blockiert …“ auf „Dennoch öffnen“ klicken und mit dem Passwort bestätigen.

Danach startet die App ohne Rückfrage. Aktualisieren, Entfernen und der Ort der Daten: `app/README.md`, Abschnitt „Handbuch: macOS“.

## Bauen

- Workspace: `cargo build`, `cargo test --workspace`.
- App und Paket für macOS: `app/README.md`; das DMG baut `app/bundle/build-macos.sh`.
- Abnahmen, Entscheidungen und Prüfberichte: `docs/` (`docs/adr/`, `docs/pruefung/`).
