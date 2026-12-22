# 0309: Stufe 16 GB auf dem M6 messen, rechnen und nachstellen

- **Datum:** 2026-12-22
- **Status:** vorgeschlagen (Projektmanager in der Nachtsession, empfohlene Option; Bestätigung durch den Inhaber offen)

## Kontext

Offene Frage M8 aus `docs/mac-release-plan.md` zum Mac-Release nach [0300](0300-macos-zuerst-bis-zum-release.md). Die betrachteten Optionen stehen dort unter M8.

## Entscheidung

Option 1 (Empfehlung): Auf dem M6 messen, für 16 GB rechnen und die Grenze des GPU-Speichers einrechnen; zusätzlich als Probe die Grenze des GPU-Speichers auf dem M6 absenken.

## Folgen

B17; das Absenken (`sysctl`) braucht Administratorrechte und macht der Inhaber. Bestätigt der Inhaber eine andere Option, ersetzt ein neues ADR dieses.
