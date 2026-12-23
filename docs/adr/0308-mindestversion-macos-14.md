# 0308: Mindestversion macOS 14

- **Datum:** 2026-12-22
- **Status:** angenommen (vom Inhaber bestätigt am 2026-12-23)

## Kontext

Offene Frage M7 aus `docs/mac-release-plan.md` zum Mac-Release nach [0300](0300-macos-zuerst-bis-zum-release.md). Die betrachteten Optionen stehen dort unter M7.

## Entscheidung

Option 1 (Empfehlung): macOS 14, oder die höhere Mindestversion des genutzten llama.cpp-Builds.

## Folgen

B12 setzt `minimumSystemVersion` und prüft die Mindestversion des Archivs. Bestätigt der Inhaber eine andere Option, ersetzt ein neues ADR dieses.
