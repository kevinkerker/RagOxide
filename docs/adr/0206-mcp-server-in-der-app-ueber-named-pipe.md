# 0206: Der MCP-Server läuft in der App, Clients erreichen ihn über `ragoxide-mcp` und eine Named Pipe

- **Datum:** 2026-12-05
- **Status:** angenommen

## Kontext

ADR 0062 verlangt, dass App und MCP-Server eine Warteschlange der Antworten teilen, ADR 0122, dass nur ein Prozess die Datenbank öffnet. Ein MCP-Client startet einen stdio-Server aber als eigenen Kindprozess. Die Pakettabelle des Plans nennt für Paket J „stdio und HTTP“; die App hat heute keinen Kanal außer Tauri-IPC zum eigenen Fenster (`docs/abnahme-kb-mcp.md`, J-1, Widersprüche W1, W2, W5).

## Betrachtete Optionen

1. **Eigene Empfehlung:** Der MCP-Server läuft im Prozess der App über deren `KnowledgeBase`. Der Client startet das kleine Programm `ragoxide-mcp`, das zwischen stdio und einer Windows Named Pipe der App vermittelt (Name je Benutzer, nur lokale Verbindungen, erste Instanz). J liefert Server, Kanal-Funktion und Programm; die App öffnet den Kanal in Phase 2 mit einem Aufruf.
2. **State of the Art:** Streamable HTTP auf `127.0.0.1` in der App, dazu ein Programm, das stdio auf HTTP umsetzt. Deckt „stdio und HTTP“ ab, öffnet aber einen lauschenden Port für alle Prozesse und Benutzer des Rechners und passt am wenigsten zu ADR 0015 und ADR 0099.
3. **Minimal invasiv:** eigenständiger stdio-Server mit eigener `KnowledgeBase`, der nur läuft, wenn die App nicht läuft. App und MCP schließen sich gegenseitig aus, Modelle doppelt im Speicher, braucht einen `Ingestor`.
4. **Disruptiv:** Die App selbst ist der Server (`ragoxide.exe --mcp`), mit Einzelinstanz und Start ohne Fenster. MCP ginge auch ohne geöffnete App, verlangt aber Arbeit in `app/` und ein für stdio ungeprüftes Programm ohne Konsole.

## Entscheidung

Option 1 (Inhaber, 2026-12-05). Die Sicherheit des Kanals regelt ADR 0207.

## Folgen

- J liefert in `kb-mcp` den Server über einer `KnowledgeBase`, eine Kanal-Funktion, die eine Named Pipe je Benutzer öffnet (nur lokale Verbindungen, erste Instanz) und jede Verbindung über dieselbe `KnowledgeBase` bedient, und das Programm `ragoxide-mcp` unter `kb-mcp/src/bin/`. Getestet wird gegen die Mock-Wissensbasis.
- Eine Schlange, eine Datenbank, ein `llama-server`; kein Port, keine Netzverbindung, keine Änderung an `kb-core`.
- Abweichung vom Plan: Das HTTP der Pakettabelle J entfällt. Streamable HTTP und das veraltete HTTP+SSE gibt es nicht; ein HTTP-Zugang braucht ein neues ADR.
- Ohne laufende App gibt es keinen Zugriff auf die Wissensbasis (ADR 0209). Das Programm spricht dafür einen Teil des Protokolls selbst und spielt beim Verbinden den Verbindungsaufbau nach.
- Paket O nimmt `ragoxide-mcp.exe` in den Installer und in den Weg zum Signieren auf (Stufe 2 nach ADR 0248; signiert wird nach ADR 0241 erst in Phase 3). Programm und App kommen aus demselben Installer, damit Werkzeugliste und Serverangaben zusammenpassen.
- Phase 2: Die App ruft die Kanal-Funktion beim Start auf, sofern MCP eingeschaltet ist (ADR 0212), und schließt den Kanal beim Beenden.
- macOS braucht in Phase 3 einen Unix-Domain-Socket statt der Named Pipe.
