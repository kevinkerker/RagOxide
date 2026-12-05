# 0213: In Phase 1 wird MCP nur mit dem Client von `rmcp` getestet

- **Datum:** 2026-12-05
- **Status:** angenommen

## Kontext

Die Pakettabelle des Plans nennt als Abnahme von Paket J „Tools laufen mit dem MCP Inspector und in einem MCP-Client“. In Phase 1 wird nur gegen Mocks getestet; ein echter Client sähe nur die Mock-Wissensbasis (`docs/abnahme-kb-mcp.md`, J-7, W3).

## Betrachtete Optionen

1. **Eigene Empfehlung:** Ende-zu-Ende-Test über stdio mit dem MCP-Client von `rmcp` in der CI; der Prüfer prüft lokal mit dem MCP Inspector; ein echter Client ist Handprüfung, sonst nicht testbar bis Phase 2.
2. **State of the Art:** zusätzlich der Inspector im Kommandozeilenmodus in der CI. Download aus npm in jedem Lauf, der Rust-Job braucht Node.
3. **Minimal invasiv:** nur der Test mit dem Client von `rmcp`; Inspector und echter Client erst in Phase 2 mit der echten App. Die Abnahme der Pakettabelle ist in Phase 1 nur zur Hälfte erfüllt.
4. **Disruptiv:** aufgezeichnete Abläufe eines echten Clients, die der Test abspielt. Jede Änderung macht die Aufnahmen ungültig.

## Entscheidung

Option 3 (Inhaber, 2026-12-05).

## Folgen

- In Phase 1 belegt nur der Ende-zu-Ende-Test mit dem Client von `rmcp` (Kriterium J37) das Zusammenspiel mit einem Client; die CI braucht kein Node.
- Inspector und echter Client (etwa LM Studio oder Jan) sind Phase 2, nicht Teil der Abnahme in Phase 1; die Kriterien J38 und J39 stehen so in `docs/abnahme-kb-mcp.md` und sperren die Abnahme nicht.
- Die Abnahme der Pakettabelle ist in Phase 1 nur zur Hälfte erfüllt. Abnahmekriterien, Prüfbericht und Bericht des Pakets nennen das offen.
- Phase 2 prüft mit der echten App Inspector und einen echten Client, einschließlich Zeitlimits und Fortschritt (ADR 0215).
