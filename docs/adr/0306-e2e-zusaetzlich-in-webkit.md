# 0306: Ganze E2E-Suite zusätzlich in WebKit

- **Datum:** 2026-12-22
- **Status:** vorgeschlagen (Projektmanager in der Nachtsession, empfohlene Option; Bestätigung durch den Inhaber offen)

## Kontext

Offene Frage M5 aus `docs/mac-release-plan.md` zum Mac-Release nach [0300](0300-macos-zuerst-bis-zum-release.md). Die betrachteten Optionen stehen dort unter M5.

## Entscheidung

Option 1 (Empfehlung): Die ganze Playwright-Suite läuft in der CI auf macOS zusätzlich in WebKit.

## Folgen

B16; Abweichungen von WebKit werden behoben, nicht ausgenommen. Bestätigt der Inhaber eine andere Option, ersetzt ein neues ADR dieses.
