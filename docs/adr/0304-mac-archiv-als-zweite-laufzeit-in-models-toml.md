# 0304: macOS-Archiv von llama-server als zweiter Eintrag unter `runtimes`

- **Datum:** 2026-12-22
- **Status:** vorgeschlagen (Projektmanager in der Nachtsession, empfohlene Option; Bestätigung durch den Inhaber offen)

## Kontext

Offene Frage M2 aus `docs/mac-release-plan.md` zum Mac-Release nach [0300](0300-macos-zuerst-bis-zum-release.md). Die betrachteten Optionen stehen dort unter M2.

## Entscheidung

Option 1 (Empfehlung): Zweiter Eintrag unter `runtimes` mit eigener `id` (etwa `llama-server-macos-arm64`); `kb-llm` wählt über eine Zuordnung Plattform → `id`. Kein neues Schema, `kb-core` bleibt unverändert.

## Folgen

B5 trägt das Archiv mit Prüfsummen ein, B6 baut die Wahl. Die Zuordnung ist eine kleine Tabelle in `kb-llm`, keine Namensmuster. Bestätigt der Inhaber eine andere Option, ersetzt ein neues ADR dieses.
