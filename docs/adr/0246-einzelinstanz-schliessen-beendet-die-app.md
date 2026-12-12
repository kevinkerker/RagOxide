# 0246: Die App läuft als Einzelinstanz, Schließen beendet sie

- **Datum:** 2026-12-05
- **Status:** angenommen, ergänzt [0122](0122-nur-ein-prozess-oeffnet-die-datenbank.md)

## Kontext

Ein zweiter Start der App bekäme den Fehler der Datenbank (ADR 0122); den Index schützt keine Sperre gegen einen zweiten Prozess (`kb-index/README.md`). Offen war auch, ob die App beim Schließen weiterläuft oder mit Windows startet.

## Betrachtete Optionen

1. **Eigene Empfehlung:** Einzelinstanz über `tauri-plugin-single-instance`, als erstes Plugin registriert; der zweite Start holt das Fenster nach vorn; Schließen beendet die App; kein Autostart, kein Symbol im Infobereich.
2. **State of the Art:** Symbol im Infobereich, Schließen blendet nur aus, Überwachung und MCP laufen weiter.
3. **Minimal invasiv:** keine Einzelinstanz; der zweite Start meldet „läuft schon“ über den Fehler der Datenbank.
4. **Disruptiv:** Autostart mit Windows im Infobereich.

## Entscheidung

Option 1 (Inhaber, 2026-12-05).

## Folgen

- Der zweite Start öffnet weder Datenbank noch Index; ADR 0122 bleibt die zweite Sicherung.
- Das Plugin gibt dem Webview keine Berechtigung (S04).
- Die Ordnerüberwachung und der MCP-Kanal (ADR 0206) laufen nur bei offener App; verpasste Änderungen holt der Abgleich beim Start nach.
