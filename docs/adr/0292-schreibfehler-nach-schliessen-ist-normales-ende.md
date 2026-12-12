# 0292: Ein Schreibfehler, nachdem der Client geschlossen hat, ist ein normales Verbindungsende

- **Datum:** 2026-12-12
- **Status:** angenommen

## Kontext

F-J8 in `docs/abnahme-kb-mcp.md` verlangt, dass sich der Prozess über stdio nach dem Ende der Verbindung mit Code 0 beendet. Der Bau gibt einen Schreibfehler nach dem Ende der Eingabe als Fehler zurück und endet dann mit Code 1 (Bericht des Pakets, Auslegung 14). Die Prüfung hat das nachgestellt: Schließt der Client stdin und stdout zugleich, während Antworten ausstehen, enden das Beispiel und `ragoxide-mcp` ohne Kanal 10 von 10 Mal mit Code 1 (`docs/pruefung/kb-mcp.md`, F-J8 FAIL, Nacharbeit N1). Die Prüfung fragt, ob das noch ein Ende der Verbindung mit Code 0 ist.

## Betrachtete Optionen

1. **Normales Verbindungsende (gewählt):** Code 0 und eine Zeile auf stderr.
2. **Code 1 bleibt, F-J8 wird angepasst:** Clients und Protokolle zeigen dann einen Fehler, wo der Client nur beendet hat.
3. **Eigener Code 141:** unterscheidbar, nach eigener Kenntnis aber unter Windows unüblich, und Clients werten jeden Code ungleich 0 als Fehler.
4. **Beim Ende der Eingabe alle ausstehenden Antworten sofort verwerfen:** Es kommt kein Schreibfehler mehr vor, aber ein Client, der nur stdin schließt und weiterliest, verliert fertige Antworten.

## Entscheidung

Option 1 (Inhaber, 2026-12-12), wie von der Prüfung gewertet.

## Folgen

- Gilt für den Server über stdio und für das Programm `ragoxide-mcp`. Scheitert das Schreiben, weil der Client die Verbindung geschlossen hat (Ende von stdin, geschlossene Pipe auf stdout), endet die Verbindung wie beim Ende von stdin: Laufende Anfragen werden abgebrochen, ihre Ströme fallen gelassen. Der Prozess schreibt eine Zeile ohne Inhalte auf stderr und endet mit Code 0.
- Die Nacharbeit N1 aus dem ersten Prüfdurchgang bleibt Pflicht. F-J8 nennt den Fall ausdrücklich, J25 prüft ihn (`docs/abnahme-kb-mcp.md`).
