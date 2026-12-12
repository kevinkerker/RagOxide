# 0230: Die Kommandozeile gibt Text aus und mit `--json` eine Zeile je Objekt mit den Serde-Formen aus `kb-core`

- **Datum:** 2026-12-05
- **Status:** angenommen

## Kontext

Die Typen aus `kb-core` sind mit Serde serialisierbar (`snake_case`, Feld `type` bei Aufzählungen) und erzeugen auch die TypeScript-Typen der Oberfläche. Skripte brauchen eine maschinenlesbare Ausgabe, Menschen eine lesbare. Die Frage stand als N-5 in `docs/abnahme-kb-cli-eval.md`.

## Betrachtete Optionen

1. **Eigene Empfehlung:** Text als Standard; `--json` mit einer Zeile je Objekt und einem Feld `kind` (`ingest`, `scope`, `answer`, `hits`, `status`, `summary`, `error`), darin die Serde-Formen aus `kb-core` unverändert; `search` und `status` je eine Zeile, Fehler als letzte Zeile; Zitatnummern nach Vertrag; dazu `--output`.
2. **State of the Art:** eigenes, versioniertes Ausgabeschema mit JSON-Schema-Datei, abgestimmt mit der Form der MCP-Ergebnisse (J-5); Abbildungscode und eine zweite Beschreibung derselben Daten.
3. **Minimal invasiv:** nur Text; Skripte müssen Text zerlegen.
4. **Disruptiv:** nur JSON; für die Fehlersuche von Hand unbequem.

## Entscheidung

Option 1 (Inhaber, 2026-12-05).

## Folgen

- Kein eigenes Schema für die Inhalte; das Format der Inhalte ändert sich nur mit `kb-core`, also nur per Änderungsantrag.
- Gleiche Felder wie in der Oberfläche. Ob die MCP-Ergebnisse dieselbe Form bekommen, entscheidet J-5 in `docs/abnahme-kb-mcp.md`.
