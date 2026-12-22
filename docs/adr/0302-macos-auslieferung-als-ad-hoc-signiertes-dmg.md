# 0302: Auslieferung auf macOS als ad-hoc signiertes DMG

- **Datum:** 2026-12-22 (Entscheidung des Inhabers vom selben Tag)
- **Status:** angenommen

## Kontext

Mit ADR 0300 wird zuerst für macOS ausgeliefert. Paket O war auf einen Windows-Installer ausgelegt. Unter macOS entscheidet Gatekeeper, ob eine heruntergeladene App ohne Rückfrage startet.

## Betrachtete Optionen

1. Mit Developer-ID signiertes und notarisiertes DMG (braucht ein kostenpflichtiges Apple-Developer-Konto).
2. **Ad-hoc signiertes DMG (gewählt).**
3. Nur eine lokal gebaute `.app` ohne Release-Paket.

## Entscheidung

Option 2 (Inhaber, 2026-12-22).

## Folgen

- Paket O baut mit Tauri ein `.dmg` mit ad-hoc signierter `.app` (Apple Silicon, arm64); mitgeliefert werden `llama-server` (Metal, ADR 0301), `kb-parse-worker` und die Hinweisdatei mit den Lizenztexten.
- Gatekeeper warnt beim ersten Start; das README und die Hinweise zum Release beschreiben das Öffnen per Rechtsklick → „Öffnen“ bzw. über die Systemeinstellungen.
- Notarisierung bleibt möglich, sobald ein Developer-Konto vorhanden ist; dafür ein neues ADR.
