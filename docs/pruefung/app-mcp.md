---
feature: app (Stufe 2, Teil MCP)
datum: 2026-12-26
commit: Branch paket-o-mcp bei a8202a9 (Code bfa47ea), Diff git diff main...paket-o-mcp (main 283cc46)
spec: docs/abnahme-app.md (O52, F-O22, F-O7-mac, O30-mac, O02, O23-mac, F-O19), docs/abnahme-kb-mcp.md (F-J1-mac, F-J17-mac), ADR 0212, 0238, 0248, 0279, 0284, 0303, 0305
ergebnis: FAIL (erster Durchgang), einziger FAIL O23-mac (Dateiliste im Bericht ohne ragoxide-mcp); alle MCP-Kriterien im engeren Sinn PASS
---

# Prüfbericht Paket O, Stufe 2 MCP (`app/src/mcp.rs`, `set_mcp_enabled`, `ragoxide-mcp` im Bundle)

## Erster Durchgang (2026-12-26)

- Prüfer: unabhängig (ADR 0011). Ich habe nichts gebaut und nichts korrigiert. Gegenproben wurden nur vorübergehend im Worktree geändert und danach zurückgesetzt (`git checkout`).
- Worktree `RagOxide-wt/o2mcp`, Branch `paket-o-mcp`, Kopf `a8202a9`. Rechner: MacBook (macOS, Apple Silicon).
- CI: Lauf 51912101424 (bfa47ea) grün in allen vier Jobs. Lauf 51914310204 (a8202a9): im ersten Versuch Windows rot an `kb-ingest` `h45_09_watch_reads_changes_behind_a_junction` (`special.rs:629`, `unwrap()` auf `None`, Beobachter unter Windows). Der Test hängt nicht mit MCP zusammen. Im zweiten Versuch grün. `tests/mcp.rs` läuft in der CI unter Windows (7 Tests, der Rechtetest nur unter unix) und unter macOS (8 Tests).

### Tabelle

| Kriterium | Urteil | Nachweis |
|---|---|---|
| O52: ohne Datei aus, Kanal zu | PASS | Test `without_a_file_mcp_is_off_and_the_channel_closed`. In der App (DMG, eigenes `HOME`): ohne `mcp.json` entsteht kein Ordner `mcp/`. `ragoxide-mcp` beantwortet `initialize` und `tools/list` selbst, `tools/call` ergibt `unavailable`. Gegenprobe: `read_switch` liefert bei Fehler „an“ (`is_none_or`) → 2 Tests rot |
| O52: nicht lesbare oder kaputte Datei → aus | PASS | Test `an_unreadable_file_is_off` (leer, `true`, falscher Typ, abgeschnitten, Ordner statt Datei). Gegenprobe wie oben |
| O52: `set_mcp_enabled(true)` schreibt atomar und öffnet | PASS | Test `turning_on_…`. Inhalt `{"enabled":true}`, keine `.tmp` übrig. `write_switch`: temporäre Datei, `sync_all`, `rename`. `initialize` über den Socket liefert `serverInfo` |
| O52: `set_mcp_enabled(false)` schreibt und schließt | PASS | Gleicher Test: `{"enabled":false}`, Socket-Datei weg, Verbinden scheitert |
| O52: Fehler beim Öffnen → Fehler des Befehls, Schalter aus | PASS | Test `an_error_while_opening_…` (`AddrInUse` → `resource_busy`, Datei `false`). Eigene Probe für jede Fehlerart, jeweils in rund 4 ms erkannt, jeweils `is_open() == false` und Datei `{"enabled":false}`: Pfad zu lang (149 Byte) → `InvalidInput`/`io` mit Länge; fremder Besitzer (`/usr` als Ordner) → `PermissionDenied`/`io` „belongs to user id 0“; Ordner `0755` → `io` mit „0755“ (Test der Entwicklung); Elternordner `0500` → `PermissionDenied`/`io`; Datei statt Socket → `AlreadyExists`/`io`, die Datei bleibt unangetastet. Gegenprobe: Erkennung des Öffnens abgeschaltet (`if false && …`) → 4 Tests rot |
| O52: nach Neustart gilt der gespeicherte Wert | PASS | Test `after_a_restart_…`. In der App: `mcp.json` an → Protokoll `mcp channel open`, Ordner `drwx------`, Socket `srw-------`, beide Besitzer `kerker`. Über `ragoxide-mcp` aus dem DMG: `initialize` → `ragoxide 0.1.0`, `tools/list` → 4 Werkzeuge, `tools/call list_documents` → „0 in total“, beantwortet von der App |
| O52: `Settings` und Bindings von `kb-core` unverändert | PASS | `git diff main...paket-o-mcp -- kb-core` leer. Der Test vergleicht `Settings` vorher und nachher |
| F-O22: eigene Datei, atomar, kein Feld in `Settings`, Befehl meldet Öffnungsfehler | PASS | wie O52. Der Schalter in den Einstellungen gehört zu Phase 2 und war nicht Gegenstand |
| Einschalten öffnet zuerst | PASS (Code) | `set_enabled`: erst `open`, dann `write(true)`. Scheitert das Schreiben, wird der Kanal wieder geschlossen (eigene Probe mit schreibgeschütztem Datenordner: Fehler `io`, Kanal zu, Socket weg). Testlücke: Wird zuerst geschrieben und dann geöffnet, bleiben alle Tests grün, weil nach einem Fehler ohnehin `false` geschrieben wird |
| Fehlerarten (`resource_busy`, `cancelled`, `io`) | PASS | `mcp_error_kind`; Tests für `ResourceBusy`, `Cancelled` und `Io`. Nach `shutdown` gilt: an/aus → `cancelled`, Schalter unverändert |
| Reihenfolge beim Beenden: Kanal vor den Komponenten | PASS (Code, Praxis) | `lib.rs` `shutdown`: `mcp.shutdown()` steht vor `Wired::shutdown`. `McpChannel::shutdown` setzt `server = None`, der Kanal hält danach keine `KnowledgeBase` mehr. Praxis: Beenden mit offener Verbindung von `ragoxide-mcp` → `shutdown done after 0 ms`, Socket-Datei entfernt, `ragoxide-mcp` endet mit 0. Testlücke: Wird die Reihenfolge vertauscht, bleiben alle Tests mit `mock-backend` grün (Gegenprobe) |
| Belegter Socket: anderes Programm | PASS | Probe: Ein Python-Listener liegt am Socket der App, die App startet mit Schalter an → `mcp channel not opened: AddrInUse`, App bereit, `mcp.json` bleibt `true`, fremder Socket bleibt (Inode gleich). Nach Beenden der App liegt der fremde Socket noch da |
| Belegter Socket: zweite Instanz | PASS (Test) | Test `an_error_while_opening_…` (zweiter `McpChannel` am selben Ort → `AddrInUse`, der erste bedient weiter). Eine zweite App beendet schon das Single-Instance-Plugin |
| Verwaiste Socket-Datei | PASS | App mit `kill -9` beendet → Socket bleibt. Neustart → `mcp channel open`, neue Inode, `initialize`/`tools/list`/`list_documents` gehen. Eigene Probe ebenso mit Rechten `0700`/`0600` |
| Rennen beim schnellen An/Aus | PASS | Probe: 5 Runden mit je 12 gleichzeitigen `set_enabled` (gemischt an/aus). Danach in jeder Runde `read_switch == is_open == Socket vorhanden`. Ein `set_enabled(true)`, das auf das Schloss wartet, während `shutdown` läuft → `cancelled`, nichts offen, kein Socket. Alle Aufrufe laufen über ein `tokio::sync::Mutex` nacheinander |
| 200-ms-Fenster erkennt echte Öffnungsfehler | PASS | Alle Schritte des Öffnens in `kb-mcp::socket::open` (Länge, Ordner, Besitzer, Rechte, erste Instanz, `bind`, `chmod`) laufen synchron im ersten Poll, außer `UnixStream::connect` in `take_over`. Gemessen kommen Fehler nach rund 4 ms, Erfolg nach 208 ms. Nach dem `bind` endet das Future nur noch durch das Token, Fehler bei `accept` werden protokolliert und übergangen. Ein spät erkannter Fehler nach einem falschen „offen“ ist damit nicht möglich. Gegenprobe `OPEN_WAIT = 0`: alle 8 Tests grün, die Tests messen also nur die Erkennung, nicht die Breite des Fensters (siehe Hinweise) |
| F-O7-mac: `ragoxide-mcp` in `Contents/MacOS/`, arm64, keine Bibliothek außerhalb | PASS | DMG `target/macos-bundle/RagOxide_0.1.0_aarch64.dmg` (SHA-256 `894e1055…6c36` = `SHA256SUMS`, nicht neu gebaut), schreibgeschützt eingehängt: `Contents/MacOS/ragoxide-mcp` 916.992 Byte, `Mach-O 64-bit executable arm64`. `otool -L`: nur `libiconv`, `libSystem`. `tests/bundle.rs` mit `RAGOXIDE_TEST_APP_BUNDLE` auf das DMG: 5 grün (Programm beantwortet `initialize`, Code 0) |
| O30-mac: Signatur | PASS | `codesign -dv` für `ragoxide-mcp`: `Signature=adhoc`. `codesign --verify --strict` für das Programm und `--deep --strict` für die `.app`: „valid on disk“, „satisfies its Designated Requirement“. App `Signature=adhoc` |
| O02: kein `kb-core/mock` (mit `kb-mcp`) | PASS | `cargo tree -p ragoxide-app -p kb-parse -p kb-mcp -e normal,features -i kb-core`: kein `mock`. Skript und CI prüfen `ragoxide-app` und `kb-mcp` getrennt. Im DMG enthalten `ragoxide` und `ragoxide-mcp` keine der Zeichenfolgen „mindestens einmal jährlich“ (`app/src/mock.rs`), „Wie oft wird ein Gerät“ oder „StartingModel at position“ (`kb-core/src/mock/`) |
| O23-mac: Dateiliste der `.app` mit SHA-256 im Bericht | **FAIL** | Reproduktion: `grep -n 'Contents/MacOS/' app/BERICHT.md` zeigt in der Dateiliste (Zeilen 252 bis 254) nur `kb-llm-watchdog`, `kb-parse-worker` und `ragoxide`. `target/macos-bundle/app-files.sha256` des Baus enthält `RagOxide.app/Contents/MacOS/ragoxide-mcp` (`bec7e3a8…f0f2`). Die Liste im Bericht ist damit unvollständig, die Hashes stammen aus einem älteren Bau, und Zeile 260 („ändern sich mit jedem Bau“) nennt `ragoxide-mcp` nicht |
| F-O19: MCP-Anfragen zählen als Nutzung | PASS (Aufbau) | Der Server läuft über einen Klon derselben `KnowledgeBase` mit denselben Hüllen. Es gibt keinen eigenen Pfad. Kein eigener Test dazu (geprüft nur am Code) |
| Schnittstelle: 30 Befehle, Bindings, UI-Mock | PASS | `tests/bindings.rs` grün (Bindings aktuell), `COMMAND_NAMES` mit `set_mcp_enabled`, Mock-Test in `mock.test.ts`. UI mit pnpm 12.6.0: `lint`, `check` (`--fail-on-warnings`) und `test` grün (26 Dateien, 469 Tests) |
| F-O7, O30 Windows (`ragoxide-mcp.exe`) | NICHT TESTBAR | zurückgestellt (ADR 0300). Der Kanal übersetzt und testet unter Windows in der CI (Named Pipe) |

### Testläufe (lokal, macOS)

| Lauf | Ergebnis |
|---|---|
| `cargo test --workspace --locked --no-fail-fast` (`TMPDIR=/tmp/o2r`, Ersatzserver und Worker gesetzt) | 1121 bestanden, 0 fehlgeschlagen, 4 ignoriert |
| `cargo test --locked -p ragoxide-app --features mock-backend` | alle grün, davon `mcp` 8, `backend` 25, `shutdown` 3, `bindings` 2, `bundle` 5 |
| `cargo fmt --all --check` | grün |
| `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings` und `cargo clippy -p ragoxide-app --all-targets --locked -- -D warnings` | grün |
| UI (`mise exec pnpm@12.6.0 -- pnpm lint/check/test`) | grün |
| Gegenproben (je zurückgesetzt) | Leseschalter „an bei Fehler“ → 2 rot. Erkennung des Öffnens aus → 4 rot. `OPEN_WAIT = 0` → grün (Hinweis 1). Beenden in vertauschter Reihenfolge und „erst schreiben, dann öffnen“ → grün (Testlücken) |

Die eigenen Proben liefen als vorübergehende Testdatei `app/tests/zz_probe.rs`. Sie wurde danach gelöscht und nicht committet.

### Praktischer Lauf

Lauf aus dem eingehängten DMG mit `HOME=/tmp/o2h` und `TMPDIR=/tmp/o2h/tmp/`. Ein kurzes HOME ist nötig: Unter dem Scratchpad wäre der Socket-Pfad länger als 103 Byte. Der echte Datenordner `~/Library/Application Support/dev.kerker.ragoxide` existierte vorher nicht und wurde nicht angelegt. Die App wurde über `NSRunningApplication.terminate` der eigenen PID beendet, dabei wurde auf die PID gewartet.

1. Ohne `mcp.json`: `ready after 206 ms`, kein `mcp/`. `ragoxide-mcp` antwortet selbst, `tools/call` → `unavailable`.
2. Mit `{"enabled":true}`: `mcp channel open`, `ready after 373 ms`. Rechte `drwx------` (Ordner) und `srw-------` (Socket). `initialize`, `tools/list` und `list_documents` über `ragoxide-mcp` gehen.
3. Beenden mit offener MCP-Verbindung: `shutdown done after 0 ms`, Socket weg, Ordner `mcp/` bleibt leer zurück, `ragoxide-mcp` Code 0.
4. `kill -9` → verwaister Socket. Neustart ersetzt ihn, Kanal offen.
5. Fremder Listener am Pfad: `mcp channel not opened: AddrInUse`, App läuft, Schalter bleibt `true`, fremder Socket unangetastet.

### Anträge im BERICHT

1. **Lesebefehl für den Schalter** (`get_mcp_state` o. ä.): Kein Kriterium verlangt ihn. O52 und F-O22 nennen nur `set_mcp_enabled`. Er blockiert nichts. Für den Schalter in den Einstellungen (Phase 2) wird er gebraucht. Er ändert die Schnittstelle (31. Befehl oder Feld in `SetupState`) und braucht deshalb eine Entscheidung des Inhabers bzw. ein ADR.
2. **Anzeige von Öffnungsfehlern am Start:** F-O22 verlangt, dass der Befehl den Fehler meldet. Das ist erfüllt. Am Start gibt es keinen Befehl, und O52 sagt dazu nichts. Die Forderung steht im README von J (Zeile 198: „zeigt die App …“). Sie ist kein Kriterium von O und blockiert nichts. Sie gehört zusammen mit Antrag 1 zur Oberfläche in Phase 2. Bis dahin sieht der Nutzer einen Startfehler nicht. Der Schalter bleibt an, und jeder Neustart versucht erneut zu öffnen.

### Gesamturteil

**FAIL (erster Durchgang)**, nur wegen O23-mac: Die Dateiliste im Bericht nennt `ragoxide-mcp` nicht und ist nicht auf diesen Bau aktualisiert. Es fehlt nur Doku. Kanal, Schalter, Befehl, Fehlerarten, Lebenszyklus, Bundle, Signatur und O02 sind PASS. Kein Befund blockiert die Funktion.

### Hinweise (kein FAIL)

1. **Breite des Fensters ungetestet:** Mit `OPEN_WAIT = 0` bleiben alle Tests grün, weil `tokio::time::timeout` das innere Future zuerst pollt und alle Fehler im ersten Poll entstehen. Das Fenster ist eine Reserve, falls `connect` in `take_over` einmal „pending“ liefert. Liefe es länger als 200 ms, würde der Kanal fälschlich als offen gemeldet und `true` geschrieben. `is_open()` zeigte danach `false`. Unter macOS habe ich das nicht erzeugen können (Unix-Socket-`connect` ist sofort fertig). Das Risiko ist nur theoretisch.
2. **Testlücken** ohne Wirkung auf das Urteil: Die Reihenfolge beim Beenden (Kanal vor Komponenten) und „erst öffnen, dann schreiben“ sind nur durch Code und Praxis belegt. Eine Vertauschung macht keinen Test rot.
3. **Start um rund 200 ms später bereit**, wenn der Schalter an ist: `start_mcp` liegt vor `set_ready` (373 ms gegenüber 206 ms ohne Schalter).
4. **Beenden während des Starts:** Nimmt `shutdown` das leere `McpSlot`, bevor `start_mcp` es füllt, öffnet der Kanal danach noch. Der Socket bliebe dann als verwaiste Datei zurück und würde beim nächsten Start ersetzt. Das ist eine schmale Lücke, nicht reproduziert.
5. **Schreiben nach Öffnungsfehler scheitert:** `let _ = self.write(false)` übergeht den Fehler. Stand der Schalter vorher auf `true` (Startfehler) und ist der Datenordner nicht beschreibbar, bleibt `true` stehen. Das ist ein Randfall.
6. **`kb-mcp` (Paket J, nicht in diesem Diff):** Ein lebender Server am Pfad, dessen Warteschlange voll ist (128 unangenommene Verbindungen, `listen(0)`), gilt für `take_over` als verwaist, weil macOS `ECONNREFUSED` liefert. Die App löscht seinen Socket und übernimmt den Pfad. Reproduziert mit Python-Listener und `set_enabled(true)` → `Ok`, Inode neu. Das passiert nur bei einem hängenden Fremdprogramm. Die App meldet dabei kein falsches „offen“, sie bedient tatsächlich.
7. **`ragoxide-mcp` mit sofort endender Eingabe** (`< datei`): Bei laufender App kommt keine Antwort, weil das Ende von stdin die Verbindung beendet und laufende Anfragen abbricht (F-J8, so spezifiziert). Ohne App antwortet das Programm selbst. Clients halten stdin offen, das betrifft nur Proben von Hand.
8. Nach dem Beenden bleibt der leere Ordner `mcp/` (`0700`) im Datenordner. Das ist unkritisch und wird beim nächsten Öffnen wiederverwendet.

### Nicht geprüft

- `set_mcp_enabled` über die echte Oberfläche bzw. IPC: Es gibt keine Seite in der Oberfläche (Phase 2). Geprüft wurde über `McpChannel` in Tests und über `mcp.json` beim Start der App.
- Windows (Named Pipe in der App, `ragoxide-mcp.exe`, Signatur): zurückgestellt (ADR 0300). Nur die CI-Tests unter Windows wurden geprüft.
- Zweites Benutzerkonto (fremde UID am Socket): kein Konto vorhanden. Abgedeckt in der Prüfung von J (J21-mac).
- Start in der Umgebung nach F-O13-mac (B14) und echte Modelle: `search` und `ask` über MCP mit Modellen wurden nicht geprüft.
- Neubau des DMG: Ich habe das vorhandene DMG geprüft (gebaut 08:15 nach dem Code-Commit 07:55). Es enthält die Zeichenfolgen `set_mcp_enabled`, `mcp channel open` und `mcp.json`.
