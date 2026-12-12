# 0210: Der MCP-Server bietet die Dokumente zusätzlich als Ressourcen an

- **Datum:** 2026-12-05
- **Status:** angenommen, ergänzt [0004](0004-mcp-nur-server.md)

## Kontext

ADR 0004 legt die vier Werkzeuge `search`, `ask`, `get_document` und `list_documents` fest. Offen war, was darüber hinaus oder darin gilt: Ressourcen, Gesprächsverlauf, Umfang von `get_document` (`docs/abnahme-kb-mcp.md`, J-4).

## Betrachtete Optionen

1. **Eigene Empfehlung:** genau die vier Werkzeuge, keine Ressourcen und Prompts; `ask` ohne Verlauf; `get_document` abschnittsweise mit Zeichenbudget, `list_documents` seitenweise.
2. **State of the Art:** wie Option 1 und zusätzlich Ressourcen: jedes Dokument über die Vorlage `ragoxide://document/{id}`, Treffer und Zitate als `resource_link`, sodass Clients Dokumente als Kontext anhängen können. Bequemer in Clients mit Ressourcen-Auswahl; `resources/list` über tausende Dokumente, Unterstützung je Client uneinheitlich, mehr Kriterien.
3. **Minimal invasiv:** nur `search` und `ask`; Abweichung von ADR 0004.
4. **Disruptiv:** `ask` mit Gesprächsverlauf, als Chat der App gespeichert; J schriebe in den Store.

## Entscheidung

Option 2 (Inhaber, 2026-12-05).

## Folgen

- Die vier Werkzeuge aus ADR 0004 bleiben unverändert, die Werkzeugliste wächst nicht. `ask` läuft ohne Verlauf, `get_document` und `list_documents` wie in Option 1.
- Zusätzlich meldet der Server die Fähigkeit Ressourcen, ohne Abonnieren und ohne Änderungsmeldungen der Liste: `resources/templates/list` mit der Vorlage `ragoxide://document/{id}`, `resources/list` seitenweise mit Cursor (auch bei tausenden Dokumenten), `resources/read` mit dem Text des Dokuments in Lesereihenfolge wie bei `get_document`, mit einer Obergrenze.
- Treffer von `search` und Zitate von `ask` tragen die Adresse ihres Dokuments im strukturierten Ergebnis und je Dokument einen Inhalt `resource_link`. Der Textinhalt bleibt aus sich heraus verständlich, weil nicht jeder Client Ressourcen nutzt (ADR 0211).
- Ressourcen nennen Dateinamen und Dokumentkennungen, keine Pfade (ADR 0211). Prompts, Abonnieren und Schreiben gibt es weiter nicht.
- Mehr Kriterien und Code in Paket J (`docs/abnahme-kb-mcp.md`, F-J16, J06, J49 bis J51).
