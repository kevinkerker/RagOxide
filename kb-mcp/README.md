# kb-mcp – die Wissensbasis als MCP-Server

`kb-mcp` macht die Wissensbasis von RagOxide (`kb_core::KnowledgeBase`) für andere KI-Werkzeuge über das Model Context Protocol (MCP) nutzbar: vier Werkzeuge (`search`, `ask`, `get_document`, `list_documents`) und die Dokumente als Ressourcen (ADR 0004, ADR 0210). Das Paket liest nur, es schreibt nichts in Bibliothek, Chats oder Einstellungen.

## Aufbau und Transport (ADR 0206)

Der Server läuft im Prozess der App, weil nur ein Prozess die Datenbank und den Index öffnen kann (ADR 0122). Ein MCP-Client startet das kleine Programm `ragoxide-mcp`; es verbindet stdio des Clients über den Kanal der App mit ihr: unter Windows eine Named Pipe, unter macOS ein Unix-Domain-Socket (F-J1-mac, ADR 0305).

```
MCP-Client (LM Studio, Jan, Inspector …)
   │ stdio, eine JSON-Zeile je Nachricht
   ▼
ragoxide-mcp(.exe)  (Programm, kein Zugriff auf Daten)
   │ Windows: Named Pipe \\.\pipe\ragoxide-mcp-<16 Hex-Ziffern>, nur eigener Benutzer
   │ macOS:   Socket ~/Library/Application Support/dev.kerker.ragoxide/mcp/mcp.sock,
   │          Ordner 0700, Socket 0600, UID beider Seiten geprüft
   ▼
RagOxide-App  ── McpServer::serve_pipe / serve_socket ──► KnowledgeBase ──► Datenbank, Index, Modelle
```

Bausteine der Bibliothek:

| Baustein | Zweck |
|---|---|
| `McpServer::new(kb)` | Server über einer `KnowledgeBase`; Klone teilen `Answerer` und Schlange. |
| `McpServer::serve_connection(reader, writer)` | bedient eine beliebige Byte-Verbindung bis zu deren Ende (Tests, Kanal). |
| `McpServer::serve_stdio()` | bedient stdin und stdout (Beispielserver). |
| `McpServer::serve_pipe(token)` | Kanal der App (nur Windows): erste Instanz, nur lokale Clients, Rechte nach F-J17, bis das Token ausgelöst wird. |
| `pipe_name()`, `pipe_name_for(user)` | nur Windows: Name des Kanals, `ragoxide-mcp-` und die ersten 16 Hex-Ziffern des SHA-256 des Benutzernamens. |
| `McpServer::serve_socket(token)`, `serve_socket_at(path, token)` | Kanal der App unter unix (F-J1-mac): Ordner `0700`, Socket `0600`, erste Instanz, nur Prozesse des eigenen Benutzers, bis das Token ausgelöst wird. |
| `socket_path()`, `socket_path_in(data_dir)` | nur unix: Pfad des Sockets, `mcp/mcp.sock` im Datenordner der App (`APP_IDENTIFIER` `dev.kerker.ragoxide`); Grenze `MAX_SOCKET_PATH_BYTES`. |
| `run_bridge(input, output, &BridgeOptions)` | Ablauf des Programms `ragoxide-mcp` (F-J15, F-J15-mac). `BridgeOptions` hat unter Windows `pipe_name` und `expected_owner` (SID), unter unix `socket_path` und `expected_uid`. |
| `pipe_security` | nur Windows, einziges Modul mit `unsafe` (siehe unten). |
| `socket_security` | nur unix: `current_uid`, `check_peer_owner` (UID des Gegenübers), ohne `unsafe`. |

Kein HTTP, keine Netzverbindung, keine eigene Laufzeit in der Bibliothek: Alles läuft auf der Laufzeit des Aufrufers (in Phase 2 die `tokio`-Laufzeit von Tauri). Jede Verbindung ist ein Future; ihre Anfragen laufen als Futures in einem `FuturesUnordered`, nicht als eigene Tasks. Große Ergebnisse werden auf dem Blocking-Pool der Laufzeit in eine Zeile übersetzt und große Listen dort freigegeben, damit kein Aufruf den Executor blockiert (J04).

## Ablauf im Programm `ragoxide-mcp` (F-J15, ADR 0209, ADR 0214)

1. Beim Start und bei jedem `tools/call`, `resources/list` oder `resources/read` ohne Verbindung öffnet es den Kanal (Pipe bzw. Socket) und prüft vor dem ersten Byte, dass der Prozess dahinter dem eigenen Benutzer gehört (SID bzw. UID).
2. Ohne Verbindung beantwortet es selbst: `initialize` (wie der Server derselben Version), `server/discover`, `ping`, `tools/list` (eingebaute Werkzeugliste), `resources/templates/list` (eingebaute Vorlage). `tools/call` ergibt ein Ergebnis mit `isError: true` und `kind` `unavailable`, `resources/list` und `resources/read` den JSON-RPC-Fehler `-32000` mit `data.kind` `unavailable`. Der Satz lautet: „RagOxide is not running, or MCP access is turned off in its settings. Start the app or turn MCP on and try again.“
3. Beim Verbinden spielt es ein gemerktes `initialize` mit eigener Kennung (`ragoxide-mcp-replay-<n>`) und `notifications/initialized` nach und verschluckt die Antwort. In der Fassung 2026-07-28 gibt es kein `initialize` und nichts nachzuspielen.
4. Danach reicht es Zeilen byte-gleich in beide Richtungen weiter und führt die offenen Kennungen.
5. Endet der Kanal, bekommt jede offene Anfrage genau eine Antwort `unavailable` in ihrer Form, und das Programm antwortet wieder selbst.
6. Endet stdin, schließt es den Kanal (die App bricht die laufenden Anfragen dieser Verbindung ab) und endet mit Code 0.

Das Programm startet die App nie, hat keine Mock-Komponenten und kein `unsafe`. Es ist ein Konsolenprogramm (kein `windows_subsystem = "windows"`). Unter macOS sucht es den Socket über den Benutzerordner (`HOME`) im Datenordner der App.

## Sicherheit des Kanals (F-J17, ADR 0207)

Die Pipe hat eine geschützte DACL mit genau zwei Einträgen: der aktuelle Benutzer (SID aus dem Token des Prozesses) und System (`S-1-5-18`); keine geerbten Einträge, keine Administratoren, kein „Jeder“, anonym oder Netzwerk. Verbindungen von anderen Rechnern lehnt sie ab (`reject_remote_clients`). Existiert eine Pipe des Namens schon, endet `serve_pipe` mit einem Fehler der Art `AddrInUse`, statt eine weitere Instanz anzulegen. Das Programm prüft über `GetNamedPipeServerProcessId` und das Token des Serverprozesses, dass der Server dem eigenen Benutzer gehört, sonst verhält es sich wie ohne App und schreibt eine Diagnose ohne Inhalte auf stderr.

Dafür braucht es Aufrufe der Windows-API. Der Workspace verbietet `unsafe` über seine Lints im Wurzel-`Cargo.toml`; einzige Ausnahme ist `src/pipe_security.rs`, nur unter Windows übersetzt: Die erste Attributzeile des Moduls erlaubt dort `unsafe`, die zweite macht die Clippy-Regel für Blöcke ohne `// SAFETY:`-Kommentar zum Fehler. Der Test `tests/source.rs` hält das fest (J48). Das Modul hat genau zwei Aufgaben und gibt nur sichere Funktionen heraus: `create_pipe_instance` (Rechte) und `check_server_owner` (Besitzer), dazu `current_user_sid`. Jeder `unsafe`-Block trägt einen `// SAFETY:`-Kommentar; Handles und Speicher der API geben Wächter mit `Drop` frei, auch auf Fehlerpfaden.

### macOS (F-J1-mac, F-J17-mac, ADR 0300, ADR 0305)

- **Ort:** `~/Library/Application Support/dev.kerker.ragoxide/mcp/mcp.sock` (`socket_path`; unter anderen unix-Systemen `$XDG_DATA_HOME` bzw. `~/.local/share` statt `Library/Application Support`). Die App kann über `serve_socket_at(&socket_path_in(<Datenordner>), token)` ihren eigenen Datenordner übergeben; das Programm findet den Socket dann nur, wenn dieser Ordner der Standardort ist.
- **Länge:** Eine Socket-Adresse fasst auf macOS 104 Byte samt abschließendem Nullbyte, der Pfad also höchstens 103 Byte (`MAX_SOCKET_PATH_BYTES`). Mit `/Users/<Name>` reicht das für Benutzernamen bis 35 Byte. Darüber endet `serve_socket` sofort mit `InvalidInput` („the path of the MCP socket is <n> bytes long, a socket address takes at most 103 …“), ohne etwas anzulegen; das Programm findet dann keinen Kanal und meldet `unavailable`.
- **Rechte:** Den Ordner `mcp` legt die Kanal-Funktion mit genau `0700` an (unabhängig von der umask). Einen vorhandenen Ordner nimmt sie nur, wenn er ein echter Ordner (kein Link) des eigenen Benutzers mit genau `0700` ist; sonst endet sie mit `PermissionDenied` und ändert nichts. Der Socket bekommt direkt nach dem Anlegen `0600`; bis dahin hält der Ordner alle anderen fern.
- **Erste Instanz:** Liegt unter dem Pfad ein Socket, an dem ein Server antwortet, endet sie mit `AddrInUse`. Lehnt das Betriebssystem das Verbinden ab (`ConnectionRefused`), ist es eine verwaiste Datei eines früheren Laufs; sie wird ersetzt. Etwas anderes als ein Socket unter dem Pfad wird nicht entfernt (`AlreadyExists`).
- **Gegenüber:** Für jede angenommene Verbindung liest die Kanal-Funktion die UID des Prozesses über `peer_cred` von `tokio::net::UnixStream` und schließt Verbindungen anderer Benutzer, ohne ein Byte zu lesen oder zu senden. Das Programm prüft ebenso die UID des Servers vor dem ersten Byte (`check_peer_owner`, erwartete UID als Parameter für Tests). Die eigene UID liest `current_uid` über ein verbundenes Socket-Paar (`UnixStream::pair` und `peer_cred`), braucht dafür eine laufende `tokio`-Laufzeit und meldet ohne sie einen Fehler.
- **Ende:** Nach dem Auslösen des Tokens nimmt sie keine Verbindungen mehr an, entfernt die Socket-Datei (nur wenn unter dem Pfad noch genau ihre Datei liegt, verglichen über Gerät und Inode; ebenso, wenn ihr Future fallen gelassen wird) und schließt alle Verbindungen in höchstens 1 s.
- **Kein `unsafe`:** Unter macOS wird `pipe_security.rs` nicht übersetzt; alle Aufrufe gehen über sichere Schnittstellen von `std` und `tokio` (J48-mac).

## Werkzeuge

Alle Werkzeuge liefern einen lesbaren Textinhalt und `structuredContent` nach ihrem `outputSchema` (Erfolg und Fehler; bei Erfolg ist `error` `null`). Die Inhalte sind Auszüge aus den Dokumenten des Nutzers. Kein Ergebnis enthält einen absoluten Pfad (ADR 0211). Annotationen: `readOnlyHint: true`, `openWorldHint: false`.

### `search` (F-J3)

Eingabe: `query` (Text, nicht leer), `limit` (1 bis 20, Standard 8), `document_ids` (wahlweise, höchstens 10.000; leere Liste ergibt keine Treffer). Ruft `KnowledgeBase::search` hybrid auf und wartet nicht in der Schlange der Antworten.

Ausgabe je Treffer: `rank`, `document_id`, `resource_uri`, `chunk_id`, `file_name`, `heading_path`, `location`, `anchors`, `text`, `rerank_score`, `vector_score`. Nach dem Text je Dokument ein `resource_link`.

```json
{"name": "search", "arguments": {"query": "Prüfplan Messmittel", "limit": 3}}
```

### `ask` (F-J4, ADR 0208)

Eingabe: `question` (Text, nicht leer), `level` (`fast`, `balanced` oder `thorough`, Standard `fast`). Fragt ohne Chat (nichts wird gespeichert) in der Stufe aus `level`; `Settings::answer_level` wird weder gelesen noch geschrieben, und der Server weicht nie auf eine andere Stufe aus.

Ausgabe: `answer` (mit den Marken `[n]` des Vertrags), `no_sources`, `level`, `outcome` (`complete`, `cancelled`, `failed`), `error`, `citations` (je Zitat `number`, `document_id`, `resource_uri`, `chunk_id`, `file_name`, `heading_path`, `location`, `anchors`, `text`). Der Text endet mit einer Quellenliste („Quellen:“ bzw. „Sources:“ nach `Settings::ui_language`), danach je Dokument ein `resource_link`.

```json
{"name": "ask", "arguments": {"question": "Wie oft wird ein Gerät geprüft?"}}
```

Typische Dauern: `fast` Sekunden bis etwa eine Minute bis zum ersten Wort (mit acht vollen Quellen auf dem Referenzgerät bis 60 s, ADR 0083), dazu die Antwort selbst; `balanced` und `thorough` laden gegebenenfalls ein anderes Antwortmodell und verdrängen das Modell des Nutzers, `thorough` belegt die Schlange mehrere Minuten. Wartet die Frage auf eine Antwort der App, kommt diese Zeit hinzu.

### `get_document` (F-J5)

Eingabe: `document_id`, höchstens ein Startpunkt (`start_element` ab 0, `page` für PDF und Bild, `slide` für PPTX, `sheet` für XLSX), `max_chars` (1.000 bis 100.000, Standard 20.000). Ausgabe: `document_id`, `resource_uri`, `file_name`, `format`, `title`, `language`, `status`, `outdated`, `elements_total`, `start_element`, `next_element`, `text` (Markdown aus ganzen Elementen mit Marken `<!-- page n -->` usw.).

```json
{"name": "get_document", "arguments": {"document_id": "doc-…", "page": 2, "max_chars": 5000}}
```

### `list_documents` (F-J6)

Eingabe: `offset` (ab 0), `limit` (1 bis 1.000, Standard 200). Ausgabe: `total`, `offset`, `documents` (je Eintrag `document_id`, `resource_uri`, `file_name`, `format`, `title`, `status`), alle Einträge in der Reihenfolge der Fassade, auch wartende und gescheiterte.

```json
{"name": "list_documents", "arguments": {"offset": 0, "limit": 50}}
```

## Ressourcen (F-J16, ADR 0210)

- Vorlage `ragoxide://document/{id}` (`resources/templates/list`), `mimeType` `text/markdown`.
- `resources/list`: je indexiertem Dokument `uri`, `name`, `title`, `mimeType`; Seiten zu höchstens 200 Einträgen mit undurchsichtigem `nextCursor`.
- `resources/read`: der Text wie `get_document` ab Element 0, höchstens 1.000.000 Zeichen, danach gegebenenfalls `<!-- truncated: continue with get_document, start_element n -->`.
- Unbekanntes Dokument: `-32002` (2025-11-25) bzw. `-32602` (2026-07-28); ungültige Adresse oder Cursor `-32602`.
- Kein `subscribe`, kein `listChanged`.

## Begrenzung je Verbindung (ADR 0216)

Je Verbindung läuft höchstens eine `ask`-Anfrage und höchstens 8 andere Anfragen (`search`, `get_document`, `list_documents`, `resources/list`, `resources/read`) zugleich. Darüber kommt `busy`: bei Werkzeugen als Ergebnis mit `isError: true`, bei Ressourcen als `-32000` mit `data.kind` `busy`. Eine Frage der App wartet so höchstens auf eine MCP-Antwort je verbundenem Client.

## Ohne App, MCP aus, ohne Modelle

- **App läuft nicht oder MCP ist aus:** Das Programm antwortet selbst und meldet `unavailable` (siehe oben); es versucht bei jeder Anfrage erneut zu verbinden.
- **Ohne Modelle:** `ask` endet mit `model_missing` und davor einem festen Satz (bei `fast` „The answer model is not installed yet. Open RagOxide to set it up.“). Eine Stufe, die der Rechner nicht anbietet, ist `invalid_input` mit dem Satz „This computer does not offer this level. Ask again with level "fast".“ `search` braucht nur das Embedding-Modell.

## Abbruch und Verbindungsende (F-J8)

`notifications/cancelled` bricht eine laufende Anfrage ab: `ask` und `search` über ihr Token, die übrigen durch Fallenlassen des Futures. Danach kommt für diese Kennung nichts mehr. Ist das Ergebnis schon fertig, wird der Abbruch übergangen; unbekannte und fehlerhafte Abbrüche ebenso. Endet die Verbindung, werden alle ihre Anfragen abgebrochen und ihre Ströme fallen gelassen; die Schlange der App ist sofort frei. Über stdio endet der Prozess danach mit Code 0. Schließt der Client stdin und stdout zugleich, während noch Antworten oder Fortschrittsmeldungen ausstehen, scheitert deren Schreiben; das ist ein normales Verbindungsende (ADR 0292): Beispielserver (`serve_stdio`) und Programm (`run_bridge`) schreiben dann genau eine Zeile ohne Inhalte auf stderr (`ragoxide-mcp: the client closed the connection before all answers were written`) und enden mit Code 0. Als geschlossen gilt der Client bei den Fehlern `BrokenPipe`, `ConnectionReset`, `ConnectionAborted` beim Schreiben (unter Windows liefert ein geschlossenes stdout `ERROR_NO_DATA`, das die Standardbibliothek als `BrokenPipe` meldet). Wird der Kanal beim Beenden der App geschlossen, antworten laufende Fragen noch kurz mit `cancelled` (`isError: true`), höchstens 1 s später sind alle Verbindungen zu.

## Fortschritt und Zeitlimit (F-J9, ADR 0215)

Mit `_meta.progressToken` meldet `ask` jede neue Phase als `notifications/progress` mit wachsendem `progress` und der Nachricht `waiting`, `searching`, `starting_model`, `reading_sources` (mit `done/total`, falls geliefert) oder `writing`. Der Server setzt kein eigenes Zeitlimit. Empfehlung für Clients: Zeitlimit mindestens 5 Minuten, für `thorough` länger, und Fortschritt zum Verlängern nutzen.

## Fehlerabbildung (F-J10)

Werkzeugfehler sind Ergebnisse mit `isError: true`, Text `<kind>: <message>` und `structuredContent.error = {kind, message}`. Fehler bei `resources/list` und `resources/read` sind JSON-RPC-Fehler.

| Kategorie (`kind`) | Werkzeuge | Ressourcen |
|---|---|---|
| `invalid_input` | Schemafehler und Fehler der Komponenten, `isError` | ungültige Adresse oder Cursor: `-32602`; aus Komponente `-32603` |
| `not_found` | unbekanntes Dokument, Dokument ohne Inhalt | `-32002` (2025-11-25) bzw. `-32602` (2026-07-28) |
| `cancelled` | nur ohne Abbruch des Clients; nach Abbruch keine Antwort | `-32603` |
| `model_missing` | mit festem Satz davor | – |
| `unsupported_format`, `parse`, `chunk`, `model`, `embedding_mismatch`, `index`, `network`, `storage_full`, `checksum_mismatch`, `generator`, `store`, `config`, `io`, `resource_busy` (ADR 0288, nicht dasselbe wie `busy`) | Kategorie und Meldung unverändert | `-32603`, `data = {kind, message}` |
| `busy` (eigene) | `isError` | `-32000`, `data.kind` `busy` |
| `unavailable` (eigene, Programm) | `isError` | `-32000`, `data.kind` `unavailable` |

Protokollfehler: unlesbare Zeile und Zeile über 16 MiB `-32700`, ungültige Anfrage, Liste (Batch) und noch laufende Kennung `-32600`, unbekannte Methode `-32601`, unbekanntes Werkzeug und ungültige Parameter `-32602`, nicht unterstützte Fassung `-32022` (2026-07-28). Ein Panic in einer Werkzeugfunktion ergibt `-32603` „Internal error“; die Verbindung bleibt.

Meldungen der Komponenten gehen unverändert hinaus und können Pfade enthalten; das Paket selbst fügt keine Inhalte aus Fragen oder Dokumenten in Meldungen ein.

## Nur lesen (F-J11)

Von der Fassade ruft das Paket nur `search`, `ask` (ohne Chat), `documents`, `document`, `document_content` und `store().settings()` auf, nie eine schreibende Methode.

## Protokollversionen (ADR 0214)

Server und Programm sprechen beide Fassungen: 2025-11-25 mit `initialize` und 2026-07-28 ohne Verbindungsaufbau, mit `server/discover` und der Version je Anfrage in `_meta` (`io.modelcontextprotocol/protocolVersion`). In 2026-07-28 tragen Ergebnisse `resultType` und, wo zwischenspeicherbar, `ttlMs` und `cacheScope`.

## Datenschutz (ADR 0211, ADR 0212, J35)

MCP ist in der App standardmäßig aus; der Nutzer schaltet es in den Einstellungen ein. Ein MCP-Client gibt die Ergebnisse an sein eigenes Sprachmodell, das außerhalb des Rechners laufen kann. Die Zusage aus ADR 0015 („nichts verlässt den Rechner“) gilt deshalb nach ADR 0212 für die Grundeinstellung; bei eingeschaltetem MCP gilt sie für die Inhalte nur bis zur Übergabe an den Client. Ein Ergebnis oder eine Ressource enthält: Auszüge aus Dokumenten, über `resources/read` ganze Dokumenttexte (bis 1.000.000 Zeichen), Dateinamen, Fundstellen, Dokumentkennungen und Meldungen der Komponenten, die Pfade enthalten können. Erfolgreiche Ergebnisse, Ressourcenlisten, gelesene Ressourcen und Cursor enthalten keinen absoluten Pfad. Die Bibliothek öffnet den Kanal nur auf Aufruf der App und hat keinen Weg, sich selbst einzuschalten.

Diagnose: nur auf stderr, nur mit der Umgebungsvariable `RAGOXIDE_MCP_LOG` (`error`, `info`, `debug`; Standard aus), und nur Methode, Kennung, Dauer und Fehlerkategorie.

## Beispielserver (J36)

`examples/mock_server.rs` startet den Server über stdio auf der Mock-Wissensbasis mit den Testdaten aus `kb-core/testdata`:

```
cargo run -p kb-mcp --example mock_server
```

Eintrag in einem Client (Platzhalter statt Pfaden):

```json
{
  "mcpServers": {
    "ragoxide-mock": {
      "command": "<Pfad zum Repository>/target/debug/examples/mock_server.exe"
    }
  }
}
```

Unter macOS heißt das Beispiel ohne Endung (`target/debug/examples/mock_server`). Für die App trägt man unter macOS das Programm im Bundle ein (J45-mac, Name nach F-O7-mac): `"command": "/Applications/RagOxide.app/Contents/MacOS/ragoxide-mcp"`.

Nur für Tests liest das Beispiel zwei Umgebungsvariablen: `RAGOXIDE_MCP_EXAMPLE_DELAY_MS` verzögert jedes Element des Antwortmodells (für Abbrüche laufender Fragen), `RAGOXIDE_MCP_EXAMPLE_PANIC` nennt einen Suchtext, bei dem das Embedding der Frage einen Panic auslöst (für J32). Das ausgelieferte Programm `ragoxide-mcp` liest keine Testvariablen.

## Phase 2: Inspector und echter Client (J38, J39)

- Inspector gegen das Beispiel: `npx @modelcontextprotocol/inspector <Pfad>/mock_server.exe`; gegen die App: `npx @modelcontextprotocol/inspector <Installationsordner>/ragoxide-mcp.exe` bei laufender App mit eingeschaltetem MCP. Werkzeuge und Ressourcen listen, jedes Werkzeug und `resources/read` einmal aufrufen.
- Echter Client (LM Studio oder Jan): `ragoxide-mcp.exe` als stdio-Server eintragen (`"command": "<Installationsordner>/ragoxide-mcp.exe"`), mit lokalem Modell alle Werkzeuge und eine lange Antwort mit Fortschritt prüfen.

## Was die App in Phase 2 einbinden und Paket O ausliefern muss

- Die App ruft `McpServer::new(kb.clone()).serve_pipe(token)` auf ihrer `tokio`-Laufzeit auf, nur wenn MCP in den Einstellungen eingeschaltet ist, und löst das Token beim Ausschalten und Beenden aus.
- Ein Schalter in den Einstellungen, standardmäßig aus, mit Hinweis zum Datenschutz (ADR 0212). Die App speichert ihn in einer eigenen Datei in ihrem Datenordner, atomar geschrieben; fehlt die Datei oder ist sie nicht lesbar, ist MCP aus (ADR 0279). Er ist kein Feld von `Settings`, `kb-core` bleibt dafür unverändert. Geschrieben wird er in Phase 2 über den eigenen Befehl `set_mcp_enabled`, der die Datei schreibt, den Kanal öffnet oder schließt und einen Fehler beim Öffnen meldet (ADR 0284, O Stufe 2).
- Unter macOS ruft sie stattdessen `serve_socket(token)` auf (oder `serve_socket_at` mit `socket_path_in(<Datenordner>)`, solange der Datenordner der Standardort ist, siehe oben).
- Endet `serve_pipe` bzw. `serve_socket` mit `AddrInUse`, zeigt die App, dass der Kanal belegt ist; unter macOS zeigt sie auch `PermissionDenied` (Rechte des Ordners) und `InvalidInput` (Pfad zu lang) mit der Meldung an.
- Paket O nimmt `ragoxide-mcp.exe` in den Installer und in den Weg zum Signieren auf (ADR 0248). Programm und App kommen aus demselben Installer, damit Werkzeugliste und Serverangaben übereinstimmen.

## Testmittel (F-J13)

Nur Mocks aus `kb-core` und eigene Testdoubles (`tests/common/mod.rs`): Mock-Wissensbasis mit und ohne `MockReranker`, aufzeichnender `Answerer` und `Store`, Tore, Generatoren für besondere Phasen und große Antworten, scheiternde Komponenten. Als Client roh JSON-Zeilen und der MCP-Client von `rmcp` (nur unter `[dev-dependencies]`), als Schemaprüfer `jsonschema` ohne Standard-Features. Zeitmessungen laufen über In-Memory-Verbindungen; Kindprozesse (Beispiel, Programm) prüfen Verhalten mit Grenzen von 1 bis 5 s. Pipes haben je Test eindeutige Namen; das Programm sucht in Tests über einen eigenen Benutzernamen (`USERNAME`) eine Pipe des Tests, nie den Kanal einer echten App. Die Rechte der Pipe liest ein PowerShell-Kindprozess über .NET aus. Sockets liegen je Test in einem eigenen Ordner unter dem temporären Ordner; das Programm bekommt in Tests einen eigenen Benutzerordner (`HOME` unter `/tmp`, weil `/var/folders/…` mit dem Aufbau des Datenordners über 103 Byte käme) und findet so nur den Socket des Tests. Die Rechte liest der Test mit `std::fs::symlink_metadata`.

Unter macOS (ADR 0298) laufen die Tests mit den Testpfaden in der Form der Plattform (`kb_core::mock::fixtures::fixture_path`). Die Kanaltests gibt es je Plattform: `tests/pipe.rs` und in `tests/stdio.rs` `j33_both_versions_over_the_program` und `j37_end_to_end_over_the_program_and_the_channel` nur unter Windows, `tests/socket.rs` und `j33_both_versions_over_the_program_and_the_socket`, `j37_end_to_end_over_the_program_and_the_socket` (mit J34-mac über `lsof`) nur unter unix, dazu der Unit-Test `socket::tests::j21_mac_channel_refuses_a_process_of_another_user`. Das Programm ohne App (J25, J56) läuft überall. J40 liest die Spitze des Arbeitsspeichers unter macOS aus `/usr/bin/time -l`.

## Abhängigkeiten (J03)

| Abhängigkeit | Version | Art | Zweck | Lizenz |
|---|---|---|---|---|
| `kb-core` | Workspace | normal | Vertrag und Fassade `KnowledgeBase` (ohne Feature `mock`) | Workspace |
| `tokio` | `=1.54.1` | normal (`io-util`, `io-std`, `macros`, `rt`, `time`; unter Windows und unix `net`) | Ein- und Ausgabe, Zeit, Named Pipe, Unix-Socket und `peer_cred` | MIT |
| `futures` | Workspace (0.3.34) | normal | Ströme, `FuturesUnordered`, Abbruch | MIT OR Apache-2.0 |
| `serde_json` | Workspace (1.0.157) | normal; dev zusätzlich mit `raw_value` und `preserve_order` (J56) | JSON-RPC-Nachrichten | MIT OR Apache-2.0 |
| `sha2` | Workspace (0.10.9) | normal | Name der Pipe aus dem Benutzernamen | MIT OR Apache-2.0 |
| `windows-sys` | `=0.61.2` | nur `cfg(windows)` (`Win32_Foundation`, `Win32_Security`, `Win32_Security_Authorization`, `Win32_System_Pipes`, `Win32_System_Threading`) | Rechte der Pipe, Besitzerprüfung (F-J17) | MIT OR Apache-2.0 |
| `kb-core` mit `mock` | Workspace | dev | Mock-Wissensbasis für Tests und Beispiel | Workspace |
| `async-trait` | Workspace (0.1.92) | dev | Testdoubles der Traits | MIT OR Apache-2.0 |
| `jsonschema` | `=0.63.2`, ohne Standard-Features | dev | Prüfung gegen `outputSchema` (J07) | MIT |
| `rmcp` | `=3.12.0`, ohne Standard-Features (`client`, `transport-async-rw`, `transport-child-process`) | dev | MCP-Client für die Ende-zu-Ende-Tests (J37) | Apache-2.0 |

`rmcp` dient nur als Client in Tests; der Server ist eine eigene schmale Schicht (Begründung im BERICHT unter „Abweichungen“). Unter den normalen Abhängigkeiten steht kein HTTP-Stack.

## Zeittest unter Last (J04, ADR 0293, ADR 0299)

`j04_no_call_blocks_the_executor` misst alle drei Anfragen gleichzeitig genau einmal (ADR 0299) und während seiner Messung die Auslastung des Rechners durch andere Prozesse (`tests/common/load.rs`, übernommen aus den Tests von `kb-ingest` nach ADR 0258): unter Windows Leerlauf des Rechners und Prozessorzeit des Testprozesses aus den Leistungszählern, vorher und nachher über PowerShell; unter macOS die Last jeder Sekunde aus `top` und die Prozessorzeit des Testprozesses aus `ps` (ADR 0298). Bis 50 % Fremdlast gilt die Grenze von 50 ms zwischen zwei Ticks. Darüber prüft der Test nur, dass alle drei Antworten vollständig und richtig sind, und schreibt in seine Ausgabe `J04: time check left out, load of other processes <Wert> % > 50 %` mit den gemessenen Zeiten. Die Ausgabe sieht man mit `cargo test -p kb-mcp --test load -- --nocapture`. Gemessen wird im Test-Profil ohne Debug-Informationen; ein Lauf im Release-Profil ist in Phase 1 nicht verlangt.

## Regressionstest RUSTSEC-2026-0650 (J56)

Die Nutzlast aus Befund B1 der Prüfung, gebaut wie in der Meldung: fünf Schichten aus dem privaten Schlüssel `$serde_json::private::RawValue`, je mit 120 verschachtelten Listen als Text um die nächste Schicht, als `params` einer Anfrage. `serde_json` unter 1.0.157 umgeht damit seine Tiefengrenze, und der Prozess stirbt am Stapelüberlauf, wenn die Features `raw_value` und `preserve_order` an sind. Im Workspace-Lauf schalten andere Pakete beide ein; damit der Test auch mit `cargo test -p kb-mcp` greift, schaltet `kb-mcp` sie in seinen Dev-Abhängigkeiten selbst ein. Die Tests schicken die Zeile an den Beispielserver und an das Programm und verlangen eine Fehlerantwort (gemessen: `-32700`) und danach eine Antwort auf `tools/list`.

Gegenprobe (2026-12-12): Mit `serde_json` 1.0.154 im Lock (dafür vorübergehend auch die Pinnung in `kb-models/Cargo.toml` gelockert) enden beide Kindprozesse ohne Antwort, beide Tests sind rot. Danach sind `Cargo.lock` und `kb-models/Cargo.toml` wiederhergestellt (Prüfsummen gleich).

## Kriterien und Tests

| Kriterium | Test |
|---|---|
| J01, J02, J03, J05 | Aufbau: `Cargo.toml`, `cargo tree`, `git diff -- kb-core` (Prüfer) |
| J04 | `tests/load.rs` `j04_no_call_blocks_the_executor`, Fremdlast über `tests/common/load.rs` (ADR 0293) |
| J06, J07 | `tests/server.rs` `j06_…`, `j07_tool_list_is_fixed` |
| J08 bis J10 | `tests/search.rs` |
| J11, J12, J14, J15 | `tests/ask.rs` `j11_…`, `j12_…`, `j14_…`, `j15_…` |
| J13, J16 bis J18 | `tests/documents.rs` |
| J19, J20, J24, J25, J42 | `tests/queue.rs`; J25 über einen Kindprozess in `tests/stdio.rs` `j25_end_of_stdin_while_a_question_runs`, Schließen beider Richtungen in `j25_example_ends_with_code_0_when_the_client_closes_both` und `j25_program_ends_with_code_0_when_the_client_closes_both` (je 10 Runden) |
| J21 | `tests/pipe.rs` `j21_…` (Rechte, vier Verbindungen, belegter Name, Besitzer, fremder Server) |
| J21-mac | `tests/socket.rs` `j21_mac_…` (Rechte von Ordner und Socket, vier Verbindungen, antwortender Server, verwaiste Datei, Ordner mit anderen Rechten, Länge des Pfads, UID-Prüfung, fremder Server, Pfad des Benutzers); fremde UID an der Kanal-Funktion: Unit-Test `socket::tests::j21_mac_channel_refuses_a_process_of_another_user` |
| J22 | `tests/pipe.rs` `j22_…`, `tests/socket.rs` `j22_…`; Programm als Kindprozess in `tests/stdio.rs` `j33_both_versions_over_the_program` bzw. `…_and_the_socket` |
| J23 | `tests/pipe.rs` `j23_…`, `tests/socket.rs` `j23_…` |
| J26, J27, J29, J30 | `tests/ask.rs` |
| J28 | `tests/server.rs` `j28_protocol_errors_keep_the_connection`, `tests/errors.rs` `j28_every_kind_from_a_component` |
| J31 | `tests/errors.rs` `j31_…`; stderr in `tests/stdio.rs` `j32_…` |
| J32 | `tests/stdio.rs` `j32_stdout_carries_only_messages` |
| J33 | `tests/server.rs` `j33_…`, `tests/stdio.rs` `j33_both_versions_over_stdio`, `j33_both_versions_over_the_program` |
| J34 | `tests/stdio.rs` `j37_end_to_end_over_the_program_and_the_channel` (Laufzeitprobe), Codesuche (Prüfer) |
| J34-mac | `tests/stdio.rs` `j37_end_to_end_over_the_program_and_the_socket` (`lsof -nP -i -a -p <pid>` für Programm, Beispielserver und Testprozess mit dem Kanal) |
| J35 | Pfadmarke `FOLDER_MARK` in `tests/common/mod.rs`: `Client::next` prüft jedes erfolgreiche Ergebnis (auch Ressourcenlisten, gelesene Ressourcen und Cursor) in allen Tests, dazu gezielt `tests/documents.rs` und `tests/resources.rs` |
| J36 | `tests/stdio.rs` `j36_example_answers_sensibly` |
| J37 | `tests/stdio.rs` `j37_end_to_end_with_the_example`, `j37_end_to_end_over_the_program_and_the_channel` |
| J38, J39 | Phase 2 |
| J40 | `tests/server.rs` `j40_robust_against_hostile_input`, Speicher in `tests/stdio.rs` `j40_…` |
| J41 | `tests/queue.rs` `j41_no_leaks_in_memory`, `tests/pipe.rs` `j41_no_leaks_over_the_pipe`, `tests/socket.rs` `j41_no_leaks_over_the_socket` |
| J43 bis J47 | Bericht, README, Prüfer |
| J48 | `tests/source.rs` (Codesuche aus J48 a, `// SAFETY:` vor jedem Block, Modul nur unter Windows), dazu Gegenproben und Zeilenprüfung (Prüfer) |
| J49 bis J51 | `tests/resources.rs` |
| J56 | `tests/stdio.rs` `j56_raw_value_payload_over_stdio`, `j56_raw_value_payload_over_the_program` |

## Bekannte Grenzen

- Den Kanal gibt es unter Windows (Pipe) und unix (Socket). Unter macOS hängt er am Standardort des Datenordners; ein Benutzername über 35 Byte macht den Pfad zu lang (klarer Fehler der Kanal-Funktion, das Programm meldet `unavailable`).
- Weichen Programm und App nach einem Update voneinander ab, passen Werkzeugliste und Serverangaben des Programms ohne App nicht zur App.
- Ein Client, der Fortschritt nicht zum Verlängern seines Zeitlimits nutzt, bricht lange Antworten ab.
- Eine Frage in `balanced` oder `thorough` verdrängt das Antwortmodell des Nutzers.
- Inspector, echte Clients und die echte App sind erst in Phase 2 geprüft (ADR 0213).
