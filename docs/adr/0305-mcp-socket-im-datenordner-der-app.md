# 0305: MCP-Socket auf macOS im Datenordner der App

- **Datum:** 2026-12-22
- **Status:** vorgeschlagen (Projektmanager in der Nachtsession, empfohlene Option; Bestätigung durch den Inhaber offen)

## Kontext

Offene Frage M3 aus `docs/mac-release-plan.md` zum Mac-Release nach [0300](0300-macos-zuerst-bis-zum-release.md). Die betrachteten Optionen stehen dort unter M3.

## Entscheidung

Option 1 (Empfehlung): Unix-Socket unter `~/Library/Application Support/<identifier>/mcp/mcp.sock`, Ordner `0700`, Socket `0600`; Pfade über 104 Byte enden mit einem klaren Fehler.

## Folgen

B9 baut den Kanal mit UID-Prüfung beider Seiten über `peer_cred`; `pipe_name` bleibt Windows. Bestätigt der Inhaber eine andere Option, ersetzt ein neues ADR dieses.
