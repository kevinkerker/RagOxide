# 0288: Der MCP-Server bildet `resource_busy` wie jede andere Fehlerart ab

- **Datum:** 2026-12-12
- **Status:** angenommen, ergänzt [0280](0280-allgemeine-fehlerart-resource-busy.md) und [0216](0216-eine-mcp-frage-je-verbindung.md)

## Kontext

Mit ADR 0280 kommt in `kb-core` Fassung 13 die Fehlerart `resource_busy` dazu. Der MCP-Server (Paket J) bildet jede Art von `ErrorKind` nach F-J10 in `docs/abnahme-kb-mcp.md` ab; `model_missing` bekommt dabei einen festen Hinweissatz. J hat außerdem eine eigene Kategorie `busy` für zu viele gleichzeitige Anfragen einer Verbindung (ADR 0216). J28 ließ offen, wie `resource_busy` geprüft wird.

## Betrachtete Optionen

1. **Wie jede andere Art (gewählt):** Ergebnis mit `isError: true`, `kind` `resource_busy` und der Meldung unverändert, ohne festen Zusatzsatz.
2. **Fester Hinweissatz wie bei `model_missing`:** etwa „Another program is using the library. Try again later.“ Mehr Text, den J pflegen muss.
3. **Auf `busy` abbilden:** eine Kategorie für beides. `busy` meint aber die Begrenzung je Verbindung (ADR 0216), nicht eine belegte Datei; der Client könnte beides nicht mehr trennen.
4. **Später entscheiden:** J28 bleibt offen bis nach Fassung 13.

## Entscheidung

Option 1 (Inhaber, 2026-12-12).

## Folgen

- Ab Fassung 13 nennt F-J10 18 Kategorien von `ErrorKind`; `resource_busy` steht bei den Arten, die mit Kategorie und Meldung abgebildet werden. J28 prüft sie wie jede andere Art, nicht ausgenommen wie `model_missing`.
- Ergänzt ADR 0216: `busy` bleibt die eigene Kategorie für die Begrenzung je Verbindung und wird nicht mit `resource_busy` vermischt.
- Bei `resources/list` und `resources/read` gilt für `resource_busy` dieselbe Regel wie für jede andere Art: `-32603` mit `data.kind` gleich `resource_busy`.
