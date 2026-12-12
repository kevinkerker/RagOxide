# 0209: Ohne laufende App antwortet `ragoxide-mcp` selbst mit „nicht verfügbar“

- **Datum:** 2026-12-05
- **Status:** angenommen

## Kontext

Nach ADR 0206 vermittelt das Programm `ragoxide-mcp` zwischen dem Client und dem Kanal der App. Läuft die App nicht oder ist MCP ausgeschaltet (ADR 0212), findet es keinen Kanal und kann die beiden Fälle nicht unterscheiden (`docs/abnahme-kb-mcp.md`, J-3).

## Betrachtete Optionen

1. **Eigene Empfehlung:** Das Programm beantwortet den Verbindungsaufbau und die Listen selbst, jeder Aufruf ergibt einen Fehler `unavailable` mit dem Hinweis, die App zu starten oder MCP einzuschalten; bei jedem Aufruf versucht es erneut zu verbinden und spielt dann den Verbindungsaufbau nach.
2. **State of the Art:** Das Programm startet die App minimiert und wartet bis zu 30 s auf den Kanal. Eine Frage öffnet ungefragt die App und lädt Modelle, auch bei ausgeschaltetem MCP.
3. **Minimal invasiv:** Das Programm beendet sich mit Meldung auf stderr. Der Client meldet nur „Server getrennt“.
4. **Disruptiv:** wie ADR 0206 Option 4, die App ohne Fenster bedient selbst.

## Entscheidung

Option 1 (Inhaber, 2026-12-05).

## Folgen

- Ohne Verbindung beantwortet das Programm den Verbindungsaufbau (`initialize` bzw. `server/discover` nach ADR 0214), `tools/list` und `resources/templates/list` (ADR 0210) mit eingebauten Angaben derselben Fassung wie die App.
- Jedes `tools/call` ohne Verbindung ergibt ein Ergebnis mit `isError: true`, `kind` `unavailable` und einem festen Satz, der beide Ursachen nennt (App läuft nicht, MCP ist ausgeschaltet); `resources/list` und `resources/read` ergeben einen JSON-RPC-Fehler derselben Kategorie.
- Bei jeder solchen Anfrage versucht das Programm erneut zu verbinden; gelingt es, spielt es den gemerkten Verbindungsaufbau nach und reicht die Anfrage weiter. Endet der Kanal, bekommt jede offene Anfrage genau eine Antwort `unavailable`.
- Das Programm ist nicht rein durchreichend: Es kennt Werkzeugliste und Vorlage, merkt sich den Verbindungsaufbau und führt die offenen Kennungen.
- Das Programm startet die App nie selbst.
