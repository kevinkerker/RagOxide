# 0303: Ende der Kindprozesse auf macOS über einen Wächter an stdin

- **Datum:** 2026-12-22
- **Status:** vorgeschlagen (Projektmanager in der Nachtsession, empfohlene Option; Bestätigung durch den Inhaber offen)

## Kontext

Offene Frage M1 aus `docs/mac-release-plan.md` zum Mac-Release nach [0300](0300-macos-zuerst-bis-zum-release.md). Die betrachteten Optionen stehen dort unter M1.

## Entscheidung

Option 1 (Empfehlung): Wächter über stdin: Ein Kind endet, wenn seine stdin-Verbindung zur App endet (das Betriebssystem schließt sie auch nach `kill -9`). `kb-parse-worker` prüft das selbst; für `llama-server` startet `kb-llm` einen kleinen eigenen Wächter, der den Server startet und beendet. Ohne `unsafe`, plattformneutral.

## Folgen

Ein Programm mehr im Bundle (B12). Betrifft B4 und B6; F-F4-mac, A06-mac, F-O10-mac. Bestätigt der Inhaber eine andere Option, ersetzt ein neues ADR dieses.
