# 0290: Der MCP-Server nutzt `rmcp` als Bibliothek, drei Fehler werden gepatcht

- **Datum:** 2026-12-12
- **Status:** ersetzt durch [0296](0296-mcp-server-mit-eigenem-kern.md)

## Kontext

J03 in `docs/abnahme-kb-mcp.md` verlangt `rmcp` mit den Features `server` und `transport-io` (Plan, Architektur „`rmcp`“). Der Bau von Paket J hat den Server stattdessen mit einem eigenen JSON-RPC-Kern über `serde_json` gebaut und `rmcp` nur als Client in den Tests genutzt (Bericht des Pakets, Abweichung 1). Der erste Prüfdurchgang (`docs/pruefung/kb-mcp.md`) wertet das in J03 als FAIL und bestätigt drei Fehler von `rmcp` 3.12.0:

1. Ohne `initialize` gibt es keinen Server (`ServerInitializeError::ExpectedInitializeRequest`, `server.rs:674`). Das widerspricht der Fassung 2026-07-28, in der ein Client ohne Verbindungsaufbau `server/discover` schickt (ADR 0214). Laut Bericht beendet derselbe Fehler die Verbindung auch, wenn vor `initialize` eine Nachricht kommt, die keine Anfrage ist (F-J12, J28).
2. Eine doppelte Kennung überschreibt das Abbruch-Token der laufenden Anfrage (`local_ct_pool.insert`, `service.rs:1655`). F-J12 verlangt `-32600` und lässt die laufende Anfrage unberührt.
3. Beim Schließen wartet `rmcp` bis zu 5 s (`QuitReason::Closed`, `service.rs:1838`). J25 verlangt höchstens 1 s.

Der Bericht nennt zwei weitere Gründe: Ein Panic in einem Werkzeug beendet die Aufgabe ohne Antwort (J32), und das Programm `ragoxide-mcp` braucht ohne App einen gemeinsamen Kern ohne die Laufzeit von `rmcp` (F-J15). Diese beiden hat die Prüfung nicht als Fehler von `rmcp` bestätigt.

## Betrachtete Optionen

1. **`rmcp` mit Patches (gewählt):** Der Server nutzt `rmcp` als Bibliothek, wie J03 verlangt. Die drei Fehler werden im Quelltext von `rmcp` behoben. Kosten: Umbau von J und Pflege der Patches.
2. **Eigener Kern als angenommene Abweichung (Empfehlung der Prüfung):** J03 wird angepasst, der vorhandene Kern bleibt. Kein Umbau, aber J pflegt den Protokollcode selbst.
3. **`rmcp` unverändert, Kriterien gelockert:** J25 mit 5 s, kein `server/discover` ohne `initialize`. Weicht von ADR 0214 und der Fassung 2026-07-28 ab.
4. **Später entscheiden:** J bleibt bis dahin im FAIL.

## Entscheidung

Option 1 (Inhaber, 2026-12-12), entgegen der Empfehlung der Prüfung. Wo die Patches liegen, regelt ADR 0291.

## Folgen

- Der Server von J läuft auf `rmcp` mit `server` und `transport-io`. Der eigene JSON-RPC-Kern entfällt für den Server. Die übrigen Kriterien von J bleiben, die vorhandenen Tests müssen nach dem Umbau grün sein. Danach ist ein neuer Prüfdurchgang nötig.
- Patch 1 behebt beide Folgen von `ExpectedInitializeRequest`: `server/discover` und Anfragen ohne vorheriges `initialize` sowie Nachrichten vor `initialize`, die keine Anfrage sind.
- Je Fehler gibt es einen Test im Fork und einen in J, die ohne den Patch rot werden (`docs/abnahme-kb-mcp.md`, J52 bis J54).
- Die zwei weiteren Gründe aus dem Bericht (Panic im Werkzeug, Programm ohne App) deckt diese Entscheidung nicht. Wie J sie mit `rmcp` erfüllt, ist offen (`docs/abnahme-kb-mcp.md`, W8).
- Zeigt sich im Umbau eine weitere Stelle, an der `rmcp` ein Kriterium verfehlt, steht sie als offene Frage im Bericht. Ein weiterer Patch braucht eine Entscheidung des Inhabers.
