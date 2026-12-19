# 0216: Je MCP-Verbindung höchstens eine Frage und acht andere Anfragen zugleich

- **Datum:** 2026-12-05
- **Status:** angenommen; ergänzt durch [0288](0288-mcp-bildet-resource-busy-wie-jede-art-ab.md) (`busy` bleibt getrennt von `resource_busy`)

## Kontext

Nach eigener Kenntnis verlangt die MCP-Spezifikation, dass Server Werkzeugaufrufe begrenzen. Ohne Grenze kann ein Client in einer Schleife viele Fragen in die gemeinsame Schlange stellen (ADR 0062); die FIFO-Regel verhindert nur das Überholen, nicht das Warten hinter vielen eigenen Fragen (`docs/abnahme-kb-mcp.md`, J-10).

## Betrachtete Optionen

1. **Eigene Empfehlung:** je Verbindung höchstens eine laufende oder wartende `ask`-Anfrage und höchstens 8 gleichzeitige andere Anfragen; jede weitere ergibt sofort `busy`.
2. **State of the Art:** Token-Bucket je Verbindung. Mehrere `ask` können gleichzeitig in der Schlange stehen, Zahlen ohne Messung gegriffen.
3. **Minimal invasiv:** keine eigene Grenze, nur die Schlange.
4. **Disruptiv:** höchstens eine MCP-Frage zugleich über alle Verbindungen. Mehrere Clients behindern sich gegenseitig.

## Entscheidung

Option 1 (Inhaber, 2026-12-05).

## Folgen

- Eine Frage des Nutzers wartet höchstens auf eine MCP-Antwort je verbundenem Client. Mit dem Parameter `level` (ADR 0208) kann diese eine Antwort in einer höheren Stufe Minuten dauern; die Grenze gilt unabhängig von der Stufe.
- Eine zweite `ask`-Anfrage derselben Verbindung, solange die erste läuft oder wartet, ergibt sofort `busy`, ohne die Fassade aufzurufen; nach dem Ende der ersten wird eine neue angenommen.
- Ein Client, der parallel fragen will, muss nacheinander fragen.
- Welche Anfragen zu den acht anderen zählen (auch die Ressourcen nach ADR 0210) und wie `busy` außerhalb von Werkzeugen gemeldet wird, legt `docs/abnahme-kb-mcp.md` fest.
