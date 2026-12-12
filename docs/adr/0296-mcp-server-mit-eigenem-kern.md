# 0296: Der MCP-Server behält seinen eigenen JSON-RPC-Kern, `rmcp` bleibt Client der Tests

- **Datum:** 2026-12-12
- **Status:** angenommen, ersetzt [0290](0290-mcp-server-mit-rmcp-und-drei-patches.md) und [0291](0291-rmcp-patches-im-eigenen-fork-ohne-meldung.md)

## Kontext

Der Plan sieht für den MCP-Server `rmcp` vor (Architektur „`rmcp`“), J03 in `docs/abnahme-kb-mcp.md` verlangt es. Der Bau von Paket J hat einen eigenen JSON-RPC-Kern über `serde_json` gebaut und nutzt `rmcp` nur als Client in den Tests. ADR 0290 entschied am selben Tag, auf `rmcp` umzubauen und drei Fehler zu patchen, ADR 0291 legte die Patches in einen eigenen Fork. Eine Analyse des Stands der Technik danach (Analyse sota-rmcp-2026-12-12 im Projektgedächtnis) ergab:

- OpenAI Codex und goose nutzen `rmcp` ungepatcht. Zed hat einen eigenen Kern, weil es nicht auf tokio läuft. Keines der geprüften Projekte pflegt einen gepatchten Fork.
- `rmcp` hatte etwa 20 brechende Versionen in 21 Monaten und erscheint zurzeit etwa wöchentlich. Auch kleinere Versionen ändern das Verhalten auf der Leitung.
- Patch 1 ist weitgehend gegenstandslos: `rmcp` 3.12.0 beantwortet `server/discover` und Anfragen nach 2026-07-28 ohne `initialize`. `ExpectedInitializeRequest` fällt nur bei einer Benachrichtigung oder Antwort des Clients vor der ersten Anfrage, Benachrichtigungen übergeht 3.12.1. Die Begründung in ADR 0290 und im ersten Prüfbericht zu J (`docs/pruefung/kb-mcp.md`, J03) ist insoweit falsch.
- Es gibt zwei weitere Abweichungen: Eine Zeile ohne JSON übergeht `rmcp` ohne Antwort (J28 verlangt `-32700`), eine Zeile über 16 MiB ergibt `-32600` (F-J12 verlangt `-32700`). Beides ist gewolltes Verhalten des Originals.
- Realistisch wären also 4 bis 5 Patches nötig, 3 davon gegen gewolltes Verhalten des Originals und damit dauerhaft (5 s Wartezeit beim Schließen, Zeile ohne JSON, überlange Zeile).
- Netto spart `rmcp` nur etwa 200 bis 350 Zeilen. Der Protokollteil des eigenen Kerns hat rund 870 Zeilen. Das Programm `ragoxide-mcp`, die Grenzen je Verbindung und das Abfangen von Panics bleiben in jedem Fall eigener Code, dazu käme ein Adapter auf die Typen von `rmcp`.
- `rmcp` brächte rund 62.000 Zeilen Fremdcode mit weiteren Abhängigkeiten in den Prozess der App, der Zugriff auf die Wissensdatenbank hat.

## Betrachtete Optionen

1. **A: `rmcp` mit Patches im eigenen Fork (ADR 0290, ADR 0291):** realistisch 4 bis 5 Patches, eigene Vorschicht, eigenes Programm. Hoher Aufwand jetzt und hohe Pflegelast bei wöchentlichen Versionen.
2. **B: eigener Kern als angenommene Abweichung (gewählt, Empfehlung der Analyse und der Prüfung):** heutiger Stand des Baus, J03 wird angepasst. Kleinste Angriffsfläche, das Protokoll pflegt J selbst.
3. **C: eigener Kern mit den Typen aus `rmcp::model`:** Hüllen und Ergebnisse als Strukturen aus `rmcp` ohne dessen Server. Typänderungen jeder Hauptversion von `rmcp` sind nachzuziehen.
4. **D: `rmcp` ungepatcht aus crates.io:** Kriterien an das Verhalten des Originals angepasst (J25 mit 5 s, `-32700` und `-32600` wie dort), Pull Requests für doppelte Kennung und einstellbare Wartezeit. Lockert Kriterien von J.

## Entscheidung

Option B (Inhaber, 2026-12-12). ADR 0290 und ADR 0291 sind damit ersetzt.

## Folgen

- J03 folgt dem heutigen Stand des Baus: Server und Programm `ragoxide-mcp` nutzen den eigenen Kern. `rmcp` steht nur unter den Test-Abhängigkeiten als Client (J37, ADR 0213). Das ist eine angenommene Abweichung vom Plan.
- Es gibt keinen Fork von `rmcp`, keinen Eintrag in `allow-git` von `deny.toml` und kein `patches/rmcp/`. Die Kriterien J52 bis J55 entfallen. ADR 0032 und ADR 0033 gelten wieder nur für docling.rs.
- Absicherung: `rmcp` als Client der Tests wird regelmäßig auf die aktuelle Version gehoben, als Frühwarnung für Änderungen der Spezifikation. Zu prüfen ist, ob die offizielle Konformitätssuite für MCP gegen den Server laufen kann. Bei jeder neuen Fassung der MCP-Spezifikation wird diese Entscheidung neu bewertet (`docs/todo.md`).
- Einen Panic in einer Werkzeugfunktion fängt J selbst ab. J32 gilt wie bisher.
- W8 in `docs/abnahme-kb-mcp.md` ist erledigt. Das Programm `ragoxide-mcp` behält seine eigene Schicht und teilt Werkzeugliste und Serverangaben mit dem Server.
- ADR 0292 (Code 0 nach Schreibfehler) und ADR 0293 (J04 unter Fremdlast) gelten weiter, ebenso die Nacharbeiten N1 bis N4 aus dem ersten Prüfdurchgang und der Regressionstest J56.
- Der angelegte Fork `kevinkerker/rust-sdk` wird nicht gebraucht. Gelöscht wird er nur nach OK des Inhabers (`docs/todo.md`).
