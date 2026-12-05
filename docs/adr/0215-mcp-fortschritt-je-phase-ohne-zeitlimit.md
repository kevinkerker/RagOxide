# 0215: Lange MCP-Antworten melden Fortschritt je Phase, der Server setzt kein Zeitlimit

- **Datum:** 2026-12-05
- **Status:** angenommen

## Kontext

Eine Antwort dauert typisch Sekunden bis über eine Minute, mit Warten auf eine Antwort der App länger und in höheren Stufen (ADR 0208) mehrere Minuten. Clients haben Zeitlimits (`docs/abnahme-kb-mcp.md`, J-9).

## Betrachtete Optionen

1. **Eigene Empfehlung:** Fortschrittsmeldungen je Phase, wenn der Client ein `progressToken` schickt, kein Vorab-Text, kein eigenes Zeitlimit; das README nennt die typischen Dauern und empfiehlt im Client ein Zeitlimit von mindestens 5 Minuten.
2. **State of the Art:** die Erweiterung `io.modelcontextprotocol/tasks` der Fassung 2026-07-28. Nur Clients mit dieser Erweiterung profitieren, Unterstützung in `rmcp` ungeprüft.
3. **Minimal invasiv:** keine Fortschrittsmeldungen.
4. **Disruptiv:** `ask` in Start und Abholen teilen; fünftes Werkzeug gegen ADR 0004.

## Entscheidung

Option 1 (Inhaber, 2026-12-05).

## Folgen

- Mit `progressToken` meldet der Server jede Phase der Antwort (Warten, Suchen, Start des Modells, Quellen lesen, Schreiben) als `notifications/progress`; ohne Token keine Meldung, kein Text vorab.
- Der Server bricht nichts von sich aus ab; Zeitlimits setzt der Client. Bricht er ab, gibt der Server die Schlange sofort frei.
- Das README nennt die typischen Dauern je Stufe und empfiehlt ein Zeitlimit von mindestens 5 Minuten, für `thorough` länger.
- Clients, die bei Fortschritt ihr Zeitlimit nicht verlängern, brechen lange Antworten ab; das Verhalten echter Clients prüft Phase 2 (ADR 0213).
