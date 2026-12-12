# 0211: MCP-Ergebnisse sind lesbar, mit Quellenliste und ohne absolute Pfade

- **Datum:** 2026-12-05
- **Status:** angenommen

## Kontext

Der Vertrag liefert Zitate mit Chunk und Herkunft; wie ein MCP-Ergebnis sie zeigt, legt Paket J fest. Absolute Pfade enthalten unter Windows meist den Benutzernamen, auch Meldungen der Komponenten können sie enthalten (`docs/abnahme-kb-mcp.md`, J-5).

## Betrachtete Optionen

1. **Eigene Empfehlung:** Textinhalt aus der Antwort mit unveränderten Marken und einer Quellenliste nur der zitierten Quellen („[n] Datei, Fundstelle – Überschriftenpfad“), dazu `structuredContent` mit allen Feldern; Dateiname und Dokumentkennung, kein absoluter Pfad in erfolgreichen Ergebnissen. Meldungen der Komponenten in Fehlern gehen unverändert hinaus. Der Textinhalt ist eine lesbare Fassung, nicht das serialisierte JSON.
2. **State of the Art:** wie Option 1, aber der Textinhalt ist das serialisierte JSON des `structuredContent` oder je Zitat ein eingebetteter Ressourcen-Inhalt.
3. **Minimal invasiv:** nur der Antworttext mit Dateinamen, ohne `structuredContent`.
4. **Disruptiv:** zusätzlich absoluter Pfad und Sprunglink in die App.

## Entscheidung

Option 1 (Inhaber, 2026-12-05).

## Folgen

- Clients ohne `structuredContent` zeigen eine lesbare Antwort mit Belegen, Clients mit ihm können Fundstellen weiterverarbeiten.
- Kein absoluter Pfad in erfolgreichen Ergebnissen und Ressourcen; ein Client kann die Datei nicht selbst öffnen, nur über `get_document` oder die Ressource lesen (ADR 0210).
- Meldungen der Komponenten gehen in Fehlern unverändert hinaus und können Pfade enthalten, weil sich Pfade darin nicht verlässlich erkennen lassen; das README nennt das.
- Abweichung von der Empfehlung der Spezifikation (Textinhalt als serialisiertes JSON, SHOULD); ältere Clients, die das JSON im Text erwarten, bekommen es nicht.
- Die `resource_link`-Inhalte nach ADR 0210 stehen zusätzlich hinter dem Textinhalt.
