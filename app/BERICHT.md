# Bericht Paket O (app/): Verdrahtung

Stand 2026-12-22, Nacharbeit B13 vom 2026-12-23, Stufe 2 MCP und B14 (Smoke-Test) vom 2026-12-26 (Abschnitte unten), Branch `paket-o-app` auf `main` 3c3a201, gebaut und geprüft auf einem MacBook (macOS, Apple Silicon). Abnahme: `docs/abnahme-app.md` (Fassung 2 mit Ergänzungen vom 2026-12-12). Die macOS-Fassungen der Abnahme (ADR 0300 bis 0302, Commit c2a0669 auf dem Haupt-Checkout) sind nach dem Start dieses Branches entstanden und hier nur für die Verdrahtung berücksichtigt.

## Umfang und Richtungswechsel

Gebaut wurde die Verdrahtung nach F-O1 bis F-O9 mit Tests. Während des Baus kam die Vorgabe des Inhabers über den Koordinator: macOS zuerst bis zum Release, Windows danach; keine Arbeit an Windows-Installer, WebView2, Visual-C++-Laufzeit, Release-Workflow oder Paketierung, bis das ADR zur macOS-Paketierung da ist. Deshalb gibt es kein `runtimes.toml`, keinen Installer- oder Release-Workflow, keine Hinweisdatei, kein Skript für Offline-Paket oder Smoke-Test und kein Job-Objekt. Vor dem Richtungswechsel geladene Dateien (WebView2-Laufzeit, Visual-C++-Installationsprogramm) sind gelöscht, nichts davon ist im Repo.

Stufe: Zuerst Stufe 1 (Commit f1d0edd): Einlesen (H) war schon auf `main` und deshalb echt, Antworten (I) als Platzhalter `PendingAnswerer`. Nach dem Merge von I nach `main` (b26fd4f) hat der Koordinator den Austausch freigegeben, soweit die Abnahme ihn zulässt: ADR 0238 setzt Stufe 2 nach dem Zusammenführen von H und I an, und O14 verlangt ab Stufe 2 keine Platzhalter mehr. `origin/main` ist gemergt, `RagAnswerer` verdrahtet, `pending.rs` entfernt. Die Verdrahtung ist damit Stufe 2; die Kriterien mit [Stufe 2] sind deshalb nicht automatisch erfüllt, sondern hier je Kriterium bewertet.

## Nacharbeit B1: App Nap und Speicher nach dem Entladen (2026-12-26)

Branch `mac-reload-speed` auf `main` 1203b81. Auftrag: Befund B1 der B17-Messung (`docs/pruefung/messung-b17-m6.md`): nach dem ersten Entladen jede Suche rund zehnmal so langsam, Speicher nach dem Entladen höher als vor dem ersten Laden. ADR 0324 (angenommen 2026-12-26).

### Ursache

Nicht das Entladen, sondern App Nap. Belege:

- Programm ohne Fenster (Beispiel über `kb-models`, Embedder und `bge-reranker-v2-m3` mit 8 Threads, Embedding einer Frage und Reranking von 20 Kandidaten, Laden, Nutzung, Fallenlassen, Neuladen, drei Runden): 1,95 s vor und nach jedem Neuladen, Laden 0,63 bis 0,79 s. Eine neu gebaute Sitzung läuft also nicht anders als die erste.
- Gebaute App, Fenster ausgeblendet, Suche über MCP (unabhängige Prüfung, `messung-b17-m6-pruefung-2.md` im Branch `mac-messung-b17`, und eigene Messung unten): nach ein bis zwei Minuten Leerlauf laufen alle Threads mit Priorität 4 (`ps -M`), auch mit geladenen Modellen; die Suche dauert dann 4 bis 10 s, nach dem Entladen 13 bis 20 s. Mit `-NSAppSleepDisabled YES` blieb sie bei 1,6 s (erste nach dem Entladen) und 0,95 s (warm).
- Die App hielt keine Aktivität von `NSProcessInfo`; MCP-Anfragen und `activate` heben App Nap nicht auf.

### Behebung

`app/src/activity.rs`: `Activity` (RAII, Zähler): Solange mindestens eine lebt, läuft ein Thread in `performActivityWithOptions:reason:usingBlock:` mit `NSActivityUserInitiatedAllowingIdleSystemSleep`; kurz nach der letzten endet die Aktivität, im Leerlauf darf die App wieder schlafen. `beginActivity`/`endActivity` ginge nur mit `unsafe` (`endActivity:` ist in `objc2-foundation` `unsafe`), das der Workspace außer in `kb-mcp/src/pipe_security.rs` verbietet (ADR 0207). Gehalten wird sie

- während jeder Suche und jeder Antwort bis zum Ende ihres Stroms (`AwakeAnswerer`) und jedes Abgleichs (`AwakeIngestor`), in `wiring.rs` um `RagAnswerer` und `FileIngestor` gelegt; damit gilt sie für Oberfläche und MCP gleich;
- solange Embedder oder Reranker laden oder in Gebrauch sind (`Slot::hold` in `lazy.rs`), also auch beim Einlesen aus der Ordnerüberwachung (`watch` selbst hält keine, sonst schliefe die App nie).

Unter Windows tut `Activity` nichts. Neue Abhängigkeiten nur für macOS: `objc2-foundation` =0.3.2 (Features `std`, `block2`, `NSProcessInfo`, `NSString`) und `block2` =0.6.2, beide MIT und schon über Tauri im Lockfile (`Cargo.lock` nur um die Kanten gewachsen).

### Tests

`app/tests/app_nap.rs` (nur macOS, eigenes Testprogramm, weil der Zähler prozessweit ist; die drei Tests laufen nacheinander):

- Zähler und Wächter: zwei überlappende `Activity` teilen eine Systemaktivität, sie endet erst nach der letzten und beginnt nach einer Pause neu (`activity::active` wird im Block gesetzt; dass macOS die Aktivität tatsächlich hält, belegen die Tests nicht, sondern nur die Messung, siehe `docs/pruefung/app-nap-b1.md`, H1).
- Suche, Antwort (bis der Strom fallen gelassen wird) und Abgleich halten sie, `watch` nicht.
- Laden und Nutzung von Embedder und Reranker sowie `hold_embedder` halten sie, auch beim Neuladen nach dem Entladen.

Rot mit altem Code: der Modelltest gegen `lazy.rs` ohne den Haken (`loading the embedder without activity`), der Test der Hüllen mit entfernter Aktivität in `search` und `sync` (`search without activity`). Danach grün.

### Prüfläufe (lokal, macOS)

`cargo fmt --all --check` sauber; `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings` und `cargo clippy --package ragoxide-app --all-targets --locked -- -D warnings` sauber; `cargo test --workspace --locked --no-fail-fast` 1.128 Tests grün (TMPDIR kurz); die Tests mit `mock-backend` (`backend`, `shutdown`, `mcp`, `bindings`) 43 grün. `cargo deny` läuft nur in der CI (Windows).

### Messung mit der gebauten App (2026-12-26, MacBook Pro M6)

Aufbau wie O48-mac (B17): Datenordner der Nacharbeit B17 als APFS-Klon (19 Korpusdateien und 1.000 erzeugte, echte Modelle), App mit eigenem `HOME`, Fenster 8 s nach dem Start ausgeblendet (nur der eigene Prozess), Suche über `ragoxide-mcp` (`search`, 8 Treffer, Reranking von 20 Kandidaten), dann 60 s Leerlauf und eine Suche mit noch geladenen Modellen, danach dreimal 330 s Leerlauf (Entladen) mit erster und warmer Suche. Ohne Startargument. „Alt“: Bundle aus B17 (`main` vor dieser Nacharbeit), „neu“: dasselbe Bundle mit der Programmdatei dieses Branches (ad-hoc neu signiert). Fremdlast vor den Reihen: 1-Minuten-Last 2,1 (neu) und 1,8 (alt), keine VM. Skript und Rohdaten: Scratchpad der Sitzung (`b1app.py`, `b1run.log`).

| | alt | neu |
|---|---|---|
| erste Suche nach dem Start (erstes Laden) | 2,14 s | 2,27 s |
| warme Suche direkt danach | 1,44 s | 1,44 s |
| warme Suche nach 60 s Leerlauf, Modelle geladen | **15,67 s** | 1,48 s |
| erste Suche nach dem Entladen, Runden 2 bis 4 | **19,10 / 19,73 / 19,89 s** | 2,09 / 2,09 / 2,11 s |
| warme Suche nach dem Entladen, Runden 2 bis 4 | **14,99 / 15,70 / 15,67 s** | 1,44 / 1,44 / 1,44 s |
| Prioritäten der Threads im Leerlauf (`ps -M`) | alle 4 | alle 4 (App schläft im Leerlauf weiter) |
| Prioritäten direkt nach einer Suche | alle 4 | 31 bzw. 20, nach Runde 4 schon wieder 4 (die Aktivität endet mit der Suche) |

Speicher von `ragoxide` (`phys_footprint`), O48 (1):

| Runde | vor dem Laden bzw. nach dem Entladen davor | nach der Nutzung | nach dem Entladen |
|---|---|---|---|
| neu 1 | 193,7 MB | 2.230,6 MB | 677,4 MB |
| neu 2 | 677,4 MB | 1.930,2 MB | 586,8 MB |
| neu 3 | 586,8 MB | 1.830,7 MB | 540,9 MB |
| alt 1 | 192,6 MB | 2.200,3 MB | 598,2 MB |
| alt 2 | 598,2 MB | 1.313,7 MB | 718,6 MB |
| alt 3 | 718,6 MB | 1.180,7 MB | 581,6 MB |

Das Neuladen kostet mit der Behebung rund 0,65 s (erste minus warme Suche), wie das erste Laden (0,8 s); der Abstand zu den 10 s aus ADR 0078 ist damit groß. In der alten Reihe lief nach Runde 1 einmal `vmmap` gegen den Prozess; die Werte „nach der Nutzung“ der alten Runden 2 und 3 sind deshalb nur bedingt vergleichbar (gedrosselt und nach `vmmap`).

### Speicher nach dem Entladen: Allokator, kein lebendes Objekt

Die App gibt Embedder und Reranker ganz frei: `Slot` nimmt den Wert heraus und lässt ihn auf einem blockierenden Thread fallen; Aufrufer halten nur Klone für die Dauer eines Aufrufs, Zähler und Chunker halten nur den Tokenizer (rund 32 MB, F-O3). Dasselbe Bild zeigt ein Programm ohne App (Beispiel über `kb-models`, Embedder und `bge-reranker-v2-m3`, 8 Threads, drei Runden Laden, Nutzung, Fallenlassen):

- `phys_footprint` vor dem ersten Laden 4 MB, nach der Nutzung 1.900 / 1.655 / 1.666 MB, nach dem Fallenlassen 440 / 456 / 460 MB, wächst also nicht über die Runden.
- `vmmap -summary` nach dem Fallenlassen: Die Standardzone von malloc hält 622 bis 627 MB resident, davon sind nur **9,8 MB belegt** („ALLOCATED“), Fragmentierung 91 bis 99 %. Es lebt also kein Objekt mehr; der Rest ist freigegebener Speicher, den libmalloc behält.
- `malloc_zone_pressure_relief(NULL, 0)` gibt davon 0 MB an das System zurück.

Ergebnis: ONNX Runtime gibt beim Fallenlassen alles an malloc zurück, aber der Allokator von macOS behält rund 400 bis 500 MB (in der App 540 bis 680 MB). Kein Fehler in App oder `kb-models`, deshalb kein Umbau. Kandidat nach F-O16 (3), zu entscheiden mit der Messung in Phase 2: Embedder und Reranker in einem eigenen Prozess (Speicher geht mit dem Prozess), Arena des Rerankers aus (`CPU_ARENA` in `kb-models/src/reranker.rs`, weniger große Blöcke) oder ein anderer Allokator; jeweils mit Messung der Wirkung auf Zeit und Speicher.

## Stufe 2: MCP (2026-12-26)

Branch `paket-o-mcp` auf `main` 283cc46. Auftrag: `kb-mcp` (J, auf `main`) in die App einbinden (ADR 0248, 0284, 0305; F-O22, O52, F-O7-mac). Gebaut und geprüft auf dem MacBook Pro M6.

### Was gebaut wurde

- **`app/src/mcp.rs`:** `McpChannel` über einem Klon der `KnowledgeBase` (gleiche Schlange wie die App, ADR 0062). Endpunkt unter unix `kb_mcp::socket_path_in(<Datenordner>)` = `~/Library/Application Support/dev.kerker.ragoxide/mcp/mcp.sock` (der Datenordner der App ist `app_local_data_dir()`, also genau der Ort, an dem `ragoxide-mcp` sucht, ADR 0305), unter Windows `kb_mcp::pipe_name()`. Schalter in `mcp.json` im Datenordner (`{"enabled":true|false}`), atomar geschrieben (temporäre Datei, `sync_all`, `rename`); fehlt, unlesbar oder kaputt → aus.
- **Öffnen erkennen:** `serve_socket_at`/`serve_pipe_named` von J öffnen und bedienen in einem Future und haben keinen getrennten Schritt „offen“. Die App treibt das Future bis zu `OPEN_WAIT` (200 ms) selbst: endet es in dieser Zeit, ist das der Fehler beim Öffnen (Länge, Rechte, erste Instanz, Bind sind lokale Schritte, die sofort enden); läuft es noch, gilt der Kanal als offen und das Future wird als Task weitergeführt. Kein Eingriff in `kb-mcp`. Folge: Einschalten dauert immer rund 200 ms.
- **Lebenszyklus in `lib.rs` (Naht aus Stufe 1):** `start_mcp` nach der Verdrahtung (auch mit `mock-backend`) und vor `set_ready`, damit der erste Befehl den Kanal findet; ein Fehler beim Öffnen am Start kommt nur mit seiner Art ins Protokoll (ADR 0247), der Schalter bleibt an. In `shutdown` schließt die App den Kanal zuerst (Token, Task abwarten; J schließt in ≤ 1 s und entfernt die Socket-Datei) und lässt den Server fallen, damit `Wired::shutdown` die letzten Referenzen auf die Komponenten hält.
- **Befehl `set_mcp_enabled(McpEnabledArgs { enabled }) -> null`:** an: öffnen, dann schreiben; scheitert das Öffnen, Fehler des Befehls und Schalter aus geschrieben. Aus: schreiben, schließen. Fehlerart: `AddrInUse` → `resource_busy`, Ende der App → `cancelled`, sonst `io` mit der Meldung von J (Rechte des Ordners, Pfad zu lang). Nach dem Ende der App öffnet nichts mehr, der Schalter bleibt unverändert. Kein Ereignis.
- **Schnittstelle:** 30 Befehle (neu `set_mcp_enabled`, ADR 0284 sieht ihn vor), 6 Ereignisse unverändert (seit ADR 0322: 31 Befehle, 7 Ereignisse, Abschnitt „Zustand des Kanals“ unten); `ui/api/bindings.ts` neu erzeugt, `ui/README.md` (Befehlstabelle), Mock der Oberfläche mit `set_mcp_enabled` (keine Wirkung, ein Test). Keine Seite in der Oberfläche: Der Schalter in den Einstellungen gehört nach F-O22 zu Phase 2, O52 verlangt ihn nicht.
- **Bundle (B12 erweitert, F-O7-mac):** `ragoxide-mcp` in eigenem `cargo build --release -p kb-mcp --bin ragoxide-mcp`, `externalBin` in `bundle/tauri.macos-release.json` → `Contents/MacOS/ragoxide-mcp`, ad-hoc signiert durch den Bundler; Prüfung im Skript (Datei vorhanden, arm64, keine Bibliothek außerhalb), `cargo about` zusätzlich für `kb-mcp/Cargo.toml` in die Hinweisdatei, Prüfung auf `kb-core/mock` auch für `-p kb-mcp`. Keine neuen Crates außerhalb des Lockfiles (`Cargo.lock` nur um die Kante `ragoxide-app → kb-mcp` gewachsen); `scan-llama-notices.sh` nicht betroffen (nur llama.cpp).
- **CI:** `--test mcp` in beiden Schritten mit `mock-backend`; Prüfung auf `kb-core/mock` für `ragoxide-app` und `kb-mcp` (H8 der Prüfung, soweit es die getrennten Bauaufrufe betrifft).

### Tests

`app/tests/mcp.rs` (8, braucht `mock-backend`, plattformneutral; Socket-Teile nur unter unix, unter Windows je Test eine eigene Pipe): ohne Datei aus und kein Socket; unlesbare Inhalte und Ordner statt Datei → aus; an schreibt `{"enabled":true}`, öffnet, `initialize` über den Socket liefert `serverInfo`, zweimal an hält einen Kanal; aus schreibt `false`, schließt, Socket-Datei weg; belegter Endpunkt → `AddrInUse`/`resource_busy`, Schalter `false`, danach frei → an geht; falsche Rechte des Ordners (`0755`) → `io` mit Grund; Neustart (neuer Kanal) übernimmt an und aus; Fehler am Start lässt den Schalter an; nach dem Ende `cancelled` und Schalter unverändert; `Settings` vorher = nachher. Gegenprobe: ohne Ausschreiben nach gescheitertem Öffnen rot (`left: None, right: Some("{\"enabled\":false}")`). `tests/bundle.rs`: `ragoxide-mcp` unter den `externalBin` und neben der Programmdatei; mit `RAGOXIDE_TEST_APP_BUNDLE` beantwortet das Programm aus dem Bundle `initialize` und endet mit 0.

### Kriterien (Stand des Baus)

| Kriterium | Stand |
|---|---|
| O52 | erfüllt: Tests oben; `kb-core` (inkl. `Settings` und Bindings) unverändert (`git diff main -- kb-core` leer) |
| F-O22 | gebaut bis auf den Schalter in den Einstellungen (Phase 2); Dateiname `mcp.json`, Format oben |
| F-O7-mac | `ragoxide-mcp` in `Contents/MacOS/`, auch im DMG (Prüfläufe unten); Start in der Umgebung nach F-O13-mac ist B14 |
| O30-mac | `ragoxide-mcp` ad-hoc signiert, `codesign --verify --deep --strict` grün (Prüfläufe unten) |
| O02 | `cargo tree -p kb-mcp -e normal,features -i kb-core`: kein `mock`; Skript und CI prüfen es |
| F-O19 | MCP-Anfragen laufen über dieselbe `KnowledgeBase` und dieselben Hüllen, zählen damit als Nutzung (kein eigener Code) |
| F-O7, O30 (Windows, `ragoxide-mcp.exe`) | ZURÜCKGESTELLT (Windows, ADR 0300); der Kanal selbst übersetzt unter Windows (Named Pipe), die CI zeigt es |

### Prüfläufe (lokal, macOS, 2026-12-26)

| Prüfung | Ergebnis |
|---|---|
| `cargo fmt --all --check` | grün |
| `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`, `cargo clippy -p ragoxide-app --all-targets --locked -- -D warnings` | grün |
| `cargo test --workspace --locked --no-fail-fast` (`TMPDIR=/tmp/o2m`, Ersatzserver und Worker gesetzt) | 1121 bestanden, 0 fehlgeschlagen, 4 ignoriert; kein Flake |
| `cargo test --workspace --locked --features ragoxide-app/mock-backend --test backend --test shutdown --test mcp --test bindings` | 25 + 3 + 8 + 2 bestanden |
| `ui/`: `pnpm lint`, `pnpm check`, `pnpm test` (pnpm 12.6.0) | grün; vitest 26 Dateien, 469 Tests |
| `mise exec pnpm@12.6.0 -- app/bundle/build-macos.sh` | DMG 115,2 MB (`894e1055…`), App 293 MiB entpackt; alle Prüfungen des Skripts grün |
| Bundle | `Contents/MacOS/ragoxide-mcp` (917 kB), `arm64`, lädt nur `libiconv` und `libSystem`, `Signature=adhoc`; `codesign --verify --deep --strict` „valid on disk“, „satisfies its Designated Requirement“; Hinweisdatei nennt das Programm. Im DMG ebenso; `RAGOXIDE_TEST_APP_BUNDLE=<DMG>/RagOxide.app cargo test -p ragoxide-app --test bundle` 5 bestanden (Programm beantwortet `initialize`) |
| Probe mit laufender App (aus `target/release/bundle`, Datenordner vorher nicht vorhanden, danach gelöscht; `mcp.json` mit `enabled: true` vorab) | Protokoll `mcp channel open`, Ordner `mcp` `drwx------`, Socket `srw-------`. Über `ragoxide-mcp` aus dem Bundle: `initialize` → `ragoxide 0.1.0`, `tools/list` → `search`, `ask`, `get_document`, `list_documents`; `tools/call list_documents` → `total 0`, kein Fehler (also von der App beantwortet); `search` → `model_missing` (keine Modelle). Beenden über AppleScript: `shutdown done after 0 ms`, Socket-Datei entfernt; danach antwortet das Programm `unavailable` |

### Anträge

Beide Anträge sind durch ADR 0322 (Inhaber, 2026-12-26) erledigt, siehe „Zustand des Kanals (ADR 0322)“ unten.

1. **Lesebefehl für den Schalter:** Für den Schalter in den Einstellungen (Phase 2) braucht die Oberfläche den gespeicherten Wert; kein Kriterium und kein ADR sieht dafür einen Befehl vor (O52 nennt nur `set_mcp_enabled`). Vorschlag: `get_mcp_state() -> { enabled, open }` oder ein Feld in `SetupState`. Nicht gebaut.
2. **Fehler am Start sichtbar machen:** Ist der Schalter an und der Kanal am Start nicht zu öffnen (etwa belegt), steht das nur im Protokoll. Der README von J verlangt, dass die App `AddrInUse`, `PermissionDenied` und `InvalidInput` anzeigt; ohne Ereignis oder Lesebefehl geht das in der Oberfläche nicht. Mit Antrag 1 zu entscheiden (z. B. `open: false` mit Fehlerart).

### Nacharbeit nach dem ersten Durchgang (FAIL O23-mac, `docs/pruefung/app-mcp.md` 4a801ce)

| Punkt | Stand | Nachweis und Gegenprobe |
|---|---|---|
| 1 O23-mac Dateiliste | erledigt | DMG neu gebaut (`5e5348d7…eb752`, 115.210.222 Byte; nach ADR 0322 ein weiteres Mal: `5dc961d2…f1bb7`, Liste daraus, `tests/bundle.rs` mit `RAGOXIDE_TEST_APP_FILES` und `RAGOXIDE_TEST_APP_BUNDLE` 6 grün). `build-macos.sh` schreibt jetzt neben `app-files.sha256` auch `app-files.md` (Pfad, Größe, SHA-256 als Tabelle); die Dateiliste im Abschnitt B12 (O23-mac, „aktueller Bau“) ist daraus übernommen, mit `Contents/MacOS/ragoxide-mcp` (`bec7e3a8…f0f2`). Test `the_file_list_in_the_report_names_every_program_and_matches_the_build`: jedes `externalBin` muss in der Liste stehen (läuft immer); mit `RAGOXIDE_TEST_APP_FILES=<Bau>/app-files.sha256` müssen Dateien und Hashes gleich dem Bau sein. Gegenproben: Zeile `ragoxide-mcp` entfernt → rot („missing in the file list“); ein Hash verändert → rot. Gegen den neuen Bau: 6 grün (mit `RAGOXIDE_TEST_APP_BUNDLE` auf das DMG) |
| 2a erst öffnen, dann schreiben | erledigt | Test `turning_on_opens_before_it_writes` (unix): belegter Endpunkt und nicht beschreibbarer Datenordner → Fehler des Öffnens (`AddrInUse`), keine Datei. Gegenprobe „erst schreiben“ → rot |
| 2b Reihenfolge beim Beenden | erledigt | Das Ende läuft über `mcp::finish(mcp, components)`; Test `the_end_closes_the_channel_before_the_components`: wenn die Komponenten freigegeben werden, ist der Kanal zu, der Socket weg, und er öffnet nicht mehr. Gegenprobe (Komponenten zuerst) → rot |
| 2c Breite des Fensters | erledigt | Öffnen über `mcp::start_serving`; Unit-Test `a_failure_after_a_while_within_the_window_is_an_error` (Fehler nach 100 ms gilt als Fehler beim Öffnen) und `a_serving_future_that_runs_on_counts_as_open`. Gegenprobe `OPEN_WAIT = 0` → rot |
| 3a Beenden während des Starts | erledigt | `McpSlot` ist nach `take` geschlossen; `start_mcp` öffnet nicht mehr, wenn er zu ist, und schließt einen Kanal, den der Slot nach dem Öffnen ablehnt. Tests `a_closed_slot_refuses_a_late_channel` (Integration), `taking_closes_the_slot` (Unit). Rest-Lücke: Endet der Prozess, während der Kanal gerade öffnet, bleibt die Socket-Datei; der nächste Start ersetzt sie (F-J1-mac) |
| 3b Schreiben nach Öffnungsfehler scheitert | erledigt | Fehlerart ins Protokoll (`mcp switch not written off: …`); der Befehl meldet weiter den Fehler des Öffnens |
| 4 Befund in `kb-mcp` | in `docs/todo.md` mit Reproduktion | nicht in diesem Branch behoben |
| 5 Flake `h45_09_watch_reads_changes_behind_a_junction` | in `docs/todo.md` bei den Timing-Flakes | |

Prüfläufe nach der Nacharbeit: `cargo fmt --all --check` grün; beide Clippy-Läufe grün; `cargo test --workspace --locked --no-fail-fast` 1125 bestanden, 0 fehlgeschlagen, 4 ignoriert; mit `mock-backend` backend 25, shutdown 3, mcp 11, bindings 2 grün; `tests/bundle.rs` mit `RAGOXIDE_TEST_APP_FILES` 6 grün. UI nicht berührt.

### Zustand des Kanals (ADR 0322, 2026-12-26)

Zusatzauftrag nach der Entscheidung des Inhabers; `origin/main` (1293101) gemergt.

- **Befehl `get_mcp_state() -> McpState`** und **Ereignis `mcp_state_changed(McpState)`** mit `McpState { enabled, open, error: ApiError | null }`: `enabled` ist der gespeicherte Schalter (`mcp.json`), `open`, ob der Kanal läuft, `error` Art und Grund des letzten gescheiterten Öffnens (bzw. des Schreibens beim Einschalten), mit denselben Arten wie `set_mcp_enabled` (`resource_busy`, `io`). Ein gelungenes Öffnen und das Ausschalten löschen ihn. Das Ende der App ist kein Fehler des Kanals.
- **Wann das Ereignis kommt:** nach jedem `set_mcp_enabled` (auch wenn es scheitert) und beim Start, wenn der Schalter an ist, auch wenn das Öffnen scheitert. Beim Start mit Schalter aus kommt keins (nichts geändert); die Oberfläche liest den Zustand mit `get_mcp_state`. Ein Fehler beim Start ist danach über `get_mcp_state` lesbar.
- **Schnittstelle:** 31 Befehle, 7 Ereignisse; `ui/api/bindings.ts` neu erzeugt, `ui/README.md` (Befehls- und Ereignistabelle), Mock der Oberfläche hält den Schalter und sendet `mcp_state_changed` (Test). Keine Einstellungsseite (Phase 2).
- **Tests:** `the_state_follows_every_change_and_is_announced` (aus, an, aus, belegt mit `resource_busy` und Grund, wieder an löscht den Fehler; die angekündigten Zustände in genau dieser Folge), `a_failure_at_the_start_is_readable_and_announced` (Schalter an, Endpunkt belegt → `{ enabled: true, open: false, error: resource_busy }`, einmal angekündigt). Gegenproben: ohne Meldung beim Start → rot; Fehler bei Erfolg nicht gelöscht → rot.

## Einlesen pausiert bei „Gründlich“ auf 16 GB (ADR 0326, 2026-12-26)

Branch `mac-pause-ingest` auf `main` 411cdbc. Auftrag: ADR 0326 umsetzen. Gebaut und geprüft auf dem MacBook Pro M6 (32 GB; 16 GB nur über einen Hub-Double).

### Was gebaut wurde

- **Wo Parser-Arbeit startet:** `kb-ingest` ruft je Datei `Parser::parse` (höchstens `MAX_PARALLEL_FILES` = 2 Dateien gleichzeitig), `kb-parse` startet je Aufruf einen eigenen `kb-parse-worker` (ADR 0011). Eine Pause oder Drossel gab es nicht (`pause_reports` in `kb-ingest` ist nur ein Test-Haken der Ordnerüberwachung). Der kleinste Eingriff liegt deshalb in der App vor `parse`: kein Eingriff in `kb-ingest`, `kb-parse` oder `kb-core`.
- **`app/src/ingest_pause.rs`:** `IngestPause` (Zähler laufender Antworten in „Gründlich“ über `tokio::sync::watch`), aktiv bei `total_ram_bytes <= PAUSE_INGEST_MAX_RAM_BYTES` (16 GiB); `IngestPause::new(total, max)` nimmt die Grenze als Parameter für Tests, `for_machine` die Konstante. `PausingParser` wartet vor jeder Datei asynchron (`wait_for` gegen das Abbruch-Token, kein blockierender Aufruf), bis keine solche Antwort läuft. `PausingAnswerer` hält die Pause bei `AnswerLevel::Thorough` vom Aufruf von `ask` an bis zum Ende oder Fallenlassen des Stroms; scheitert der Aufruf oder wird sein Future fallen gelassen, endet sie mit ihm. `search` und die anderen Stufen gehen unverändert durch.
- **Verdrahtung (`wiring.rs`):** Speichergröße aus `ModelHub::hardware()` (dieselbe Messung wie die Hardware-Stufe; `sysinfo`, unter macOS `hw.memsize`, unter Windows `GlobalMemoryStatusEx`; kein neuer Code je Plattform, keine neue Abhängigkeit). `PausingParser` liegt außen um `IngestionParser` (so hält eine wartende Datei den Embedder nicht), `PausingAnswerer` um den Answerer direkt vor `KnowledgeBase::new`, damit Oberfläche und MCP dieselbe Pause nutzen. `Wired::ingest_pause` für Tests.
- **Merge mit `mac-reload-speed`:** Die Hüllen dort (`AwakeAnswerer`, `AwakeIngestor`) ändern die Zeilen von Ingestor und Answerer; dieser Branch ändert die Parser-Zeilen und fügt eine eigene Zeile vor `KnowledgeBase::new` ein, getrennt durch Leerzeile und Kommentar. Die Reihenfolge der Hüllen ist egal.

### Tests

`app/tests/ingest_pause.rs` (13): Grenze 16 GiB einschließlich (15,5 GiB aktiv, 16 GiB + 1 Byte und 18 GiB nicht); bei 16 GB startet während einer Antwort in „Gründlich“ kein Parse und nach dem Ende des Stroms (Strom noch gehalten) läuft er normal; fallen gelassener Strom (Abbruch), gescheiterter Aufruf und abgebrochenes Future des Aufrufs lassen das Einlesen weiterlaufen; zwei Antworten: Warten bis zur letzten; ein laufender Parse endet normal, die nächste Datei wartet; Abbruch beendet das Warten mit `Cancelled`; über 16 GB und in „Schnell“ und „Ausgewogen“ wartet nichts; auf einer Laufzeit mit einem Thread laufen Timer und Antwort weiter, während ein Parse wartet (kein blockierter Executor-Thread). Über die echte Verdrahtung mit einem Hub, der 16 bzw. 32 GiB meldet, und fehlendem Worker: bei 16 GiB wartet die Datei, solange eine Antwort gehalten wird, und scheitert erst danach mit `parse`; bei 32 GiB scheitert sie sofort.

Gegenproben (jeweils rot): `PausingParser` ohne Warten → 8 rot; `PausingAnswerer` ohne Halten → 7 rot; Verdrahtung ohne `PausingParser` → der Verdrahtungstest bei 16 GiB rot; Halten nur beim Fallenlassen statt beim Ende des Stroms → 2 rot.

### Nicht geprüft und offen

- Die Hülle des Answerers in der Verdrahtung ist nur durch Lesen belegt: Eine Antwort in „Gründlich“ über die echte Verdrahtung bräuchte das 12B oder einen Ersatzserver mit einer Stufe „Gründlich“ im Testmanifest.
- Kein Lauf auf einem echten 16-GB-Gerät; Speicherdruck und Auslagern sind nicht gemessen.
- Nach der Antwort bleibt das Antwortmodell bis zum Entladen geladen (ADR 0170, 5 Minuten); nach ADR 0326 geht das Einlesen schon mit dem Ende der Antwort weiter, also neben dem geladenen 12B. Ob die Pause bis zum Entladen dauern soll, entscheidet der Inhaber.
- Die Oberfläche zeigt die wartende Datei als „wird gelesen“ ohne Hinweis auf die Pause.

## Pause bis zum Entladen des Modells von „Gründlich“ (ADR 0327, 2026-12-27)

Branch `mac-pause-unload` auf `main` d87ce6f. Auftrag: ADR 0327 (Option 1) umsetzen, dazu H1 und H5 aus `docs/pruefung/ingest-pause-16gb.md`. Gebaut und geprüft auf dem MacBook Pro M6 (32 GB; 16 GB über den Hub-Double, Antwortmodell über `kb-llm-fake-server`, keine echten Modelle).

### Was gebaut wurde

- **Haken in kb-llm (kleiner öffentlicher Zusatz, kein Eingriff in kb-core):** `LlamaGenerator::resident_level() -> watch::Receiver<Option<AnswerLevel>>`. Der Wert kommt aus dem Zustandsautomaten des Servers (`manager.rs`): Jede Änderung des Slots läuft jetzt über `State::set_slot`, das `Starting`/`Running` als `Some(level)` und `Empty` als `None` veröffentlicht; `Stopping` behält die Stufe, weil der Prozess noch läuft. `Empty` entsteht erst nach dem Ende des Prozesses (Entladen nach der Leerlaufzeit über `stop`, Absturz über `wait_exit`, gescheiterter Start, Wechsel), unter macOS also erst nach dem Ende des Wächters, der seinerseits auf den Server wartet. `shut_down` (Generator fallen gelassen) meldet sofort `None`. Laden zählt mit, weil es schon Speicher belegt.
- **App (`ingest_pause.rs`):** `IngestPause::follow_model(receiver)` startet eine Task, die einen `AnswerHold` hält, solange der Wert `Some(Thorough)` ist, und endet, wenn der Kanal schließt; damit läuft die neue Bedingung über denselben Zähler wie die Antworten (Feld umbenannt in `holds`). `PausingAnswerer` bleibt: Er deckt die Zeit vor dem Laden (Suche, Umschreiben) und Antworten ab, deren Laden scheitert. Ohne aktive Pause (über 16 GiB) startet keine Task.
- **Verdrahtung (`wiring.rs`):** Schritt 8 holt den Empfänger vom `LlamaGenerator`, bevor er zu `Arc<dyn Generator>` wird.
- **Grenzfälle:** Server stürzt ab oder wird beendet → Slot `Empty` → `None` → Pause frei. App-Beenden mit wartender Datei: Das Warten endet wie bisher am Abbruch-Token des Einlesens; zusätzlich gibt `Wired::shutdown` den Generator frei, `shut_down` meldet `None`, die Task endet. Andere Stufen und ein Wechsel nach „Schnell“ oder „Ausgewogen“ halten nichts bzw. geben frei. Über 16 GiB unverändert.
- **Doku:** `app/README.md` (Abschnitt 16 GB, Handbuch macOS, neuer Abschnitt „Handbuch: Windows“ mit dem Hinweis, H5), `kb-llm/README.md` (`resident_level`), `docs/todo.md`.

### Tests

- `kb-llm/tests/lifecycle.rs`: `the_resident_level_follows_load_unload_crash_and_drop` (Leerlauf 1 s): `None` vor dem ersten Aufruf, `Thorough` schon während des Ladens, nach dem Aufruf noch `Thorough`, nach dem Entladen `None` mit beendetem Prozess; Absturz (`/fake-exit`) → `None`; Wechsel nach `Fast` meldet `Fast` und bleibt; Fallenlassen → `None`.
- `app/tests/ingest_pause.rs` (21, vorher 13): mit einem Double der Stufe: geladenes „Gründlich“ hält, Entladen gibt frei; nach einer Antwort (Strom zu Ende und fallen gelassen) wartet der Parse weiter, bis entladen ist; Wechsel nach „Ausgewogen“ gibt frei, „Schnell“/„Ausgewogen“ halten nichts; geschlossener Kanal (Ende der App) gibt frei; über 16 GiB hält nichts. **Mit kurzer Entladezeit** (`with_a_short_idle_time_parsing_goes_on_once_the_thorough_model_is_unloaded`): echter `LlamaGenerator` über den Ersatzserver, Leerlauf 1,5 s, `count_tokens` in „Gründlich“; der Parse wartet, solange das Modell geladen ist, und startet erst nach dem Entladen (frühestens 1,5 s nach dem Aufruf, `loaded_level()` dann `None`). Über die Verdrahtung mit 16-GiB-Hub und Testmanifest mit Stufe „Gründlich“: **H1** `on_16_gb_the_wired_answerer_holds_the_pause_during_a_thorough_answer` (gehaltener Antwortstrom über `KnowledgeBase::ask` hält, Fallenlassen gibt frei, „Schnell“ hält nicht) und `on_16_gb_the_wired_thorough_model_holds_the_pause_until_the_end` (nach dem Laden über den Ersatzserver hält die Pause ohne Antwort, `shutdown` gibt sie frei). Die Tests mit Ersatzserver laufen nur mit `RAGOXIDE_TEST_FAKE_LLAMA_SERVER` (in der CI gesetzt).

Gegenproben (nach dem Commit je Änderung einzeln, danach Datei aus `HEAD`):

| Nr. | Änderung | Ergebnis |
|---|---|---|
| G1 | Verdrahtung ohne `follow_model` | 1 rot (`…wired_thorough_model…`) |
| G2 | `follow_model` ohne Wirkung | 6 rot, darunter der Test mit kurzer Entladezeit |
| G3 | Verdrahtung ohne `PausingAnswerer` (M5 der Prüfung) | 1 rot (H1-Test) |
| G4 | Halten bei „Ausgewogen“ statt „Gründlich“ | 6 rot |
| K2 | kb-llm: `Empty` veröffentlicht nichts | rot |
| K3 | kb-llm: Laden (`Starting`) zählt nicht | rot |
| K1 | kb-llm: `Stopping` meldet sofort `None` | **grün**: Der Ersatzserver endet nach dem Kill in wenigen Millisekunden, das Fenster ist nicht beobachtbar (auch mit `hold_memory_mb` 512 nicht). Die Reihenfolge ist nur durch Lesen belegt. |

### Nicht geprüft und offen

- Kein Lauf auf einem echten 16-GB-Gerät und kein echtes 12B; Speicherdruck nicht gemessen.
- Windows nicht gebaut und nicht getestet (Code plattformneutral).
- H6: Die Oberfläche zeigt eine wartende Datei weiter als „wird gelesen“, jetzt bis zu 5 Minuten nach einer Antwort in „Gründlich“. ADR 0327 nennt die Anzeige „wartet“ als Folge; nicht umgesetzt (nicht beauftragt).
- H4, Vorschlag für die Abnahmen (nicht geändert): in `docs/abnahme-kb-ingest.md` bei H34 und in `docs/abnahme-app.md` beim Einlesen ein Vermerk „Auf Geräten mit höchstens 16 GiB gilt die Frist nicht, solange das Modell von ‚Gründlich‘ geladen ist oder eine Antwort in ‚Gründlich‘ läuft (ADR 0326, ADR 0327); die Frist beginnt mit dem Ende der Pause.“
- H2 und H3 der Prüfung unverändert (Testzähler beim Drop des wartenden Futures; Fenster zwischen Ende des Wartens und Start des Workers).

## Nacharbeit 1 (Prüfung erster Durchgang FAIL, `docs/pruefung/app.md`)

`origin/main` mit ADR 0312 (8f9a4aa) gemergt. Je Punkt:

| Punkt | Stand | Nachweis und Gegenprobe |
|---|---|---|
| 1 O10 Worker | erledigt | `IngestionParser` meldet einen fehlenden Worker als `parse`; Test `a_missing_parse_worker_fails_the_file_with_parse`; ohne die Prüfung rot mit `Io` |
| 2 O10/F-O5-mac Sprache | erledigt | Einstellungen, sonst `sys-locale` (macOS: CFLocale, unabhängig von `LANG`); Tests in `tests/ingestion.rs` und `start_error.rs`; ohne Lesen der Einstellungen rot |
| 3 O12 | erledigt | Feature `docling` in `kb-parse` (ADR 0312), App ohne es; `cargo tree … -i docling-pdf` leer; Prüfung in der CI |
| 4 O40 | erledigt | Prüfung vor dem Anlegen von Ordnern, Code 18, Meldung mit größter Länge (183 Zeichen); Test mit `max + 1` und `max`; ohne die Prüfung rot |
| 5 O51 | erledigt | Aufruf in `wire`, Test über `wire`; ohne den Aufruf rot |
| 6 Testlücken | erledigt | H1: Ticks je Abschnitt, Modellverwaltung direkt gebaut → rot. H2: `the_end_frees_the_store_off_the_executor_thread` (Laufzeit mit einem Thread, Speicher mit Kennung des Threads beim Fallenlassen; beim Beenden und nach einem Startfehler): `drop(self)` statt `spawn_blocking` → rot, ebenso im Fehlerpfad. H3: `parsing_for_ingestion_keeps_the_embedder`, ohne Halt → rot; dazu hält der Chunker. H4: `after_rebuilding_the_index_every_document_is_read_in_again` mit echtem Worker (`RAGOXIDE_TEST_PARSE_WORKER`, in der CI gesetzt), ohne `requeue_all` → rot |
| 7 O01 todo | erledigt | Vermerk bei O01; keine weiteren Commits an `docs/todo.md` |

## Nacharbeit B13: Lebenszyklus auf macOS (2026-12-23)

Branch `mac-app-lifecycle` auf `main` 6928237 (Paket O Verdrahtung). Auftrag nach `docs/mac-release-plan.md`, B13: Beenden über ⌘Q und Menü, letztes Fenster (ADR 0310, vorgeschlagen), Abmelden, Einzelinstanz, Menü „Bearbeiten“ (O53-mac), Pfade nach F-O6-mac. Gebaut und geprüft auf dem MacBook Pro M6 (macOS 27.2.1), unter künstlicher Fremdlast eines parallelen Agenten (Load bis über 100).

### Was Tauri/tao auf macOS liefert (selbst geprüft)

Quelltext von tao 0.37.2 (`platform_impl/macos/app_delegate.rs`, `app_state.rs`) und tauri-runtime-wry 2.12.3, bestätigt mit der gebauten App:

- ⌘Q, „Beenden“ im Menü (vordefinierter Eintrag, `terminate:`), „Beenden“ im Dock und Abmelden, Neustarten, Ausschalten: macOS schickt die Aufforderung zum Beenden, AppKit ruft `applicationWillTerminate`, tao macht daraus das Ende der Schleife (`LoopDestroyed` → `RunEvent::Exit`). **`RunEvent::ExitRequested` kommt dabei nicht** (gegen die Annahme in F-O9-mac); es gibt auch kein `applicationShouldTerminate`, also kein Abbrechen. Der Prozess endet (AppKit ruft `exit`), sobald der Handler zurückkehrt. Beleg: Das Protokoll der gebauten App zeigt nach dem Beenden über `NSRunningApplication.terminate` nur `shutdown done …`, kein `exit requested`.
- Letztes Fenster schließen (auch ⌘W): `ExitRequested { code: None }`, dann `Exit`.
- `AppHandle::exit` (Startfehler): `ExitRequested { code: Some(..) }`, dann `Exit` mit dem Code.

Alle Wege treffen sich damit in `RunEvent::Exit`; dort beendet die App wie bisher (F-O9). Neu wird `ExitRequested` ins Protokoll geschrieben, damit der Weg nachweisbar ist.

### Fehler gefunden und behoben: jedes Beenden panikte

Der erste Lauf mit gebauter App zeigte im Protokoll `panic at app/src/lib.rs:216`: `shutdown` baute `tokio::time::timeout(...)` auf dem Hauptthread, außerhalb der Laufzeit, und übergab es erst dann an `block_on`. Ein Timer braucht beim Anlegen den Zeittreiber der Laufzeit („there is no reactor running, must be called from the context of a Tokio 1.x runtime“). Folge auf macOS: Die Panik in `applicationWillTerminate` beendete den Prozess sofort, ohne `Backend::shutdown` (keine als abgebrochen gespeicherte Antwort, Speicher nicht geschlossen, Socket der Einzelinstanz blieb liegen). Unter Windows gilt derselbe Weg. Die Tests über `Wired::shutdown` und `Backend::shutdown` liefen immer innerhalb einer Laufzeit und konnten das nicht zeigen.

Behebung: `finish_within(limit, work)` legt den Timer innerhalb von `block_on` an. Test `lib.rs::tests::the_end_waits_on_the_runtime_from_a_thread_outside_it` (gewöhnlicher Test-Thread ohne Laufzeit, wie der Hauptthread): Ende innerhalb der Frist ergibt `true`, eine zu lange Arbeit wird nach 100 ms abgeschnitten. **Gegenprobe:** alte Form (`block_on(timeout(..))`) → Test rot mit genau dieser Panik. Nach der Behebung: `shutdown done after 0–1 ms`, Socket entfernt.

### Gebaut

| Datei | Inhalt |
|---|---|
| `src/menu.rs` | Menü für macOS (O53-mac): App-Menü (Über, Dienste, Ausblenden, Andere ausblenden, Alle einblenden, Beenden ⌘Q), „Bearbeiten“ (Widerrufen, Wiederholen, Ausschneiden, Kopieren, Einsetzen, Alles auswählen), „Fenster“ (Im Dock ablegen, Zoomen, Fenster schließen). Nur vordefinierte Einträge von macOS, damit die Bearbeiten-Aktionen die WebView erreichen. Aufbau ohne Tauri-Typen (`layout`), testbar überall; Tauri-Teil nur unter macOS, Windows bekommt keine Menüleiste. |
| `src/i18n.json` | 17 Texte `menu_*` je Sprache |
| `src/lib.rs` | eigenes Menü statt des englischen Standardmenüs (`enable_macos_default_menu(false)`), Sprache des Systems beim Start, danach die der Einstellungen (bereit und bei `settings_changed`); `finish_within` (Behebung oben); `ExitRequested` im Protokoll; Doku der Wege zum Ende |
| `tests/menu.rs` | Aufbau und Texte in beiden Sprachen aus `i18n.json` |
| `tests/wiring.rs` | `the_end_releases_the_answer_model_and_its_server`: Nach `Wired::shutdown` hält niemand mehr das Antwortmodell (`Weak` leer), und der Ersatzserver läuft nicht mehr (`ps`, höchstens 5 s) |
| `scripts/check-lifecycle-macos.sh` | Prüfskript für die gebaute `.app` (HOME und TMPDIR im Ausgabeordner, keine Bedienungshilfen-Rechte nötig) |
| `README.md` | Abschnitte Beenden, Menü, Einzelinstanz |

Keine Änderung außerhalb von `app/`, kein neues Crate, `Cargo.lock` unverändert. `llama-server` selbst (Ende ohne Job-Objekt, Wächter nach ADR 0303) bleibt B6 (Branch `mac-llm`); die App sorgt nur dafür, dass sie das Antwortmodell beim Beenden fallen lässt.

### Ergebnisse mit gebauter App

Bau: `pnpm tauri build --debug --bundles app --config '{"bundle":{"active":true}}'` (nur lokal, kein DMG; Paketierung ist B12). Lauf: `app/scripts/check-lifecycle-macos.sh target/debug/bundle/macos/RagOxide.app <Ordner>`, Stand des dritten Laufs nach der Behebung:

| Schritt | Ergebnis |
|---|---|
| Start | bereit nach 582–671 ms (Debug-Bau, ohne Modelle), ein Fenster auf dem Bildschirm, Socket `/tmp/dev_kerker_ragoxide_si.sock` angelegt |
| Einzelinstanz: `open -n`, `open` (wie Doppelklick), Aufruf der Programmdatei | je weiter genau 1 Prozess, kein neuer Start im Protokoll (keine zweite Datenbank, kein zweiter Index); Programmdatei endet mit Code 0. `open` startet keinen Prozess, LaunchServices holt die laufende App nach vorn |
| Beenden über die Aufforderung von macOS (`NSRunningApplication.terminate`, dieselbe Aufforderung wie ⌘Q, Menü, Dock, Abmelden) | Prozessliste nach 84–93 ms leer, Protokoll `shutdown done after 0 ms`, kein `exit requested`, Socket entfernt |
| Neustart danach | bereit, kein Startfehler |
| `kill -9`, dann Neustart | Socket bleibt verwaist, der nächste Start ersetzt ihn und läuft als einzige Instanz; kein Startfehler im Protokoll |
| Dateien | im Datenordner `index/`, `library.sqlite`, `library.sqlite-journal` (0 Byte, `journal_mode=TRUNCATE` von G), `logs/`, `work/`; `$TMPDIR` der App nach dem Ende leer; die `.app` ist unverändert (SHA-256 aller Dateien vorher = nachher); keine Prozesse übrig |

Orte, an denen WebKit (das System, unabhängig von HOME und TMPDIR) Daten der App ablegt (F-O6-mac): `~/Library/WebKit/dev.kerker.ragoxide/` (WebsiteData, 11 Dateien), `~/Library/Caches/dev.kerker.ragoxide/` (2 Dateien), im Cache-Ordner des Benutzers (`getconf DARWIN_USER_CACHE_DIR`) `com.apple.WebKit.GPU+ragoxide-<…>` (2 Dateien, Shader) sowie leere Ordner `dev.kerker.ragoxide` und `com.apple.WebKit.{Networking,WebContent}+ragoxide-<…>`, im Temp-Ordner des Benutzers (`getconf DARWIN_USER_TEMP_DIR`) vier leere Ordner gleichen Namens. Bei O11-mac zählen diese leeren Ordner wie die bekannten von LanceDB.

Vordergrund nach dem zweiten Start: nicht eindeutig messbar. In 2 von 4 Versuchen (Programmdatei, `open -n`) war RagOxide danach vorn; in den anderen holte sich eine andere App des Rechners den Vordergrund, einmal sogar nach einem normalen `open`. Auf macOS 14 und neuer darf sich eine App im Hintergrund nach eigener Kenntnis nur eingeschränkt selbst aktivieren. Das Fenster wird sicher gezeigt und entminimiert; ob es nach vorn kommt, braucht eine Sichtprüfung.

### Kriterien-Stand (B13)

| Kriterium | Stand | Nachweis |
|---|---|---|
| F-O5-mac | erfüllt (Teil Dialog in gebauter App offen) | Sprache wie bisher (Nacharbeit 1). Dialog und Ausgangscode in der gebauten App nicht geprüft: Ein Startfehler braucht einen präparierten Datenordner, und der Dialog braucht einen Klick (keine Bedienungshilfen-Rechte in der Nachtsession). Der Code bis `exit(code)` ist derselbe Weg wie oben (`ExitRequested { code: Some }`), und das Beenden danach panikt nicht mehr |
| F-O6-mac | erfüllt | Datenordner unter `app_local_data_dir()` (`~/Library/Application Support/dev.kerker.ragoxide`), Unterordner wie F-O6; Orte der WKWebView oben genannt |
| F-O9-mac | erfüllt bis auf Sichtprüfungen | alle Wege enden in `RunEvent::Exit` → `shutdown` (oben); Panik behoben und getestet; gebaute App endet über die Aufforderung von macOS in unter 100 ms ohne laufende Arbeit; Freigabe des Antwortmodells getestet |
| F-O10-mac | Sache von B4/B6 | App braucht nach F-O10-mac keinen eigenen Mechanismus; B4 ist auf `main`, B6 nicht |
| O11-mac | erfüllt bis auf `codesign` | siehe Dateien; `codesign --verify --deep --strict` scheitert am Debug-Bau („code has no resources but signature indicates they must be present“, nur vom Linker signiert), die Signatur gehört zu B12. [Stufe 2] Einlesen und Frage: nicht geprüft (keine Modelle) |
| O15-mac | erfüllt bis auf Sichtprüfung „nach vorn“ | `open -n`, `open`, Programmdatei: 1 Prozess, kein zweiter Start, Code 0 |
| O16-mac | teilweise | Weg und Zeit (unter 100 ms ohne Last) mit gebauter App; Logik mit laufender Antwort und Abgleich in `tests/shutdown.rs`; Antwortmodell und Server frei in `tests/wiring.rs`. Offen: echter Download und laufende Antwort in der gebauten App (Release `models-1` fehlt, ADR 0162; keine Modelle), ⌘Q als Tastendruck und Schließen des letzten Fensters per Klick (keine Bedienungshilfen-Rechte; gleicher Weg wie die Aufforderung bzw. `ExitRequested`) |
| O17-mac | teilweise | Aufforderung zum Beenden mit gebauter App wie oben, Neustart ohne Fehler. Echtes Abmelden auf dem Referenzgerät nicht gemacht (hätte die Nachtsession und die parallelen Agenten beendet) |
| O18-mac | Teil App erfüllt | `kill -9` und Neustart ohne Fehler, Einzelinstanz übernimmt; Ende von Server und Worker nach `kill -9` ist B4/B6 |
| O53-mac | erfüllt bis auf Tastentest | Aufbau und Texte getestet; vordefinierte Einträge von macOS. Die Wirkung von ⌘C, ⌘V, ⌘X, ⌘A, ⌘Z in der WebView braucht Tastendrücke in der gebauten App (Bedienungshilfen-Rechte bzw. Sichtprüfung), nicht geprüft |

### Entscheidungen

- **Beenden in `RunEvent::Exit`, nicht in `ExitRequested`:** Auf macOS kommt `ExitRequested` bei ⌘Q und Abmelden nicht; nur `Exit` erreichen alle Wege. Kein `prevent_exit`.
- **Letztes Fenster beendet die App** (ADR 0310, vorgeschlagen): Standard von Tauri, unverändert.
- **Eigenes Menü statt Tauris Standardmenü:** Tauris Menü ist englisch und hat Einträge ohne Nutzen (Vollbild, Hilfe); O53-mac verlangt Texte aus `i18n.json`. Vordefinierte Einträge, weil nur sie die Bearbeiten-Aktionen an die WebView geben. Sprache: Einstellungen wie die Oberfläche, vorher die des Systems.
- **Kein Umbau der Einzelinstanz:** Das Plugin nutzt auf macOS einen Socket in `/tmp`; das reicht für O15-mac. Schwäche (nur Hinweis): Der Socket liegt im gemeinsamen `/tmp`; läuft die App bei einem anderen Benutzer zuerst, kann der zweite Benutzer weder verbinden noch den Socket ersetzen und startet ohne Einzelinstanz-Schutz (zweite Sicherung bleibt ADR 0122).
- **Prüfskript im Repo** statt nur im Bericht, damit die Prüfung es wiederholen kann; es setzt HOME und TMPDIR der App in den Ausgabeordner und braucht keine Bedienungshilfen-Rechte.

### Nacharbeit B12: Paket für macOS (2026-12-23)

Branch `mac-dmg` auf `main` 54738a1, danach `origin/main` 001b19d (mit B13) gemergt. Auftrag nach `docs/mac-release-plan.md`, B12 und B15. Gebaut und geprüft auf dem MacBook Pro M6 (macOS 27.2), parallel zu anderen Agenten. Ablauf und Aufbau: `README.md`, Abschnitte „Paket für macOS“ und „Handbuch: macOS“.

### Was gebaut wurde

| Datei | Inhalt |
|---|---|
| `bundle/build-macos.sh` | Bau des DMG: Laufzeit aus `models.toml` laden und prüfen, Worker und Wächter getrennt bauen, Prüfungen des App-Baus (H8, H11), Hinweisdatei, App über die Tauri-CLI, Prüfungen der App, DMG mit `hdiutil` |
| `bundle/tauri.macos-release.json` | schaltet das Bundle ein: `externalBin` (Worker, Wächter), `resources` (`llama-server/`, Hinweisdatei) |
| `bundle/notices.mjs`, `bundle/about.toml`, `bundle/licenses/onnxruntime/` | Hinweisdatei (F-O12-mac) |
| `tauri.conf.json` | `targets` `app`, `macOS.minimumSystemVersion` 14.0, `macOS.signingIdentity` `-`; `active` bleibt `false` |
| `src/paths.rs` | `Programs::for_os`: macOS `Contents/Resources/llama-server/llama-server`, Worker und Wächter in `Contents/MacOS`; Feld `watchdog` |
| `src/wiring.rs` | `generator_config` setzt den Wächter (Vorschlag V1 aus `docs/pruefung/kb-llm.md`) |
| `tests/bundle.rs`, Tests in `src/paths.rs`, `tests/wiring.rs` | siehe Gegenproben |
| `../.github/workflows/release-macos.yml` | Release-Workflow, nur Tag `v*` und von Hand; nicht ausgelöst |
| `../.github/workflows/ci.yml` | Prüfung auf `docling-pdf`: ein anderer Fehler von `cargo tree` ist rot (H11); sonst unverändert, keine Mehrzeit |
| `../README.md` (neu), `README.md` | Gatekeeper-Hinweis (B15, O43-mac), Handbuch macOS |

### Lokale Probe (DMG nach dem Merge von B13)

| Prüfung | Ergebnis |
|---|---|
| Bau `app/bundle/build-macos.sh` | grün; alle Prüfungen des Skripts bestanden |
| DMG | `RagOxide_0.1.0_aarch64.dmg`, 120.901.595 Byte (115,3 MiB), LZFSE; Inhalt: `RagOxide.app`, `Applications` → `/Applications`, `LICENSE.md`, `THIRD-PARTY-NOTICES.txt` |
| Größe der App (O22-mac) | 317 MB (302,4 MiB) entpackt: `ragoxide` 239,1 MB, `kb-parse-worker` 44,7 MB, `kb-llm-watchdog` 0,6 MB, `llama-server/` 31,6 MB, Hinweisdatei 1,1 MB. **Über dem Zielwert 150 MB**; der größte Teil ist `__text` der App (176 MB: LanceDB/DataFusion, ONNX Runtime statisch, WebKit-Anbindung) |
| Inhalt (O23-mac) | 19 Dateien, Liste mit SHA-256 im Abschnitt „Nacharbeit nach der Prüfung“ (Stand des letzten Baus); kein `.dSYM`, kein `kb-llm-fake-server`, keine Modelle, keine Testdaten |
| Dateien von `llama-server` | alle elf mit SHA-256 gleich `models.toml` (Bibliotheken unter dem Ladenamen, z. B. `libggml.1.dylib` = `libggml.1.0.0.dylib`), dazu `LICENSE` des Archivs; `llama-server --version` aus dem Bundle: build 12359 |
| Start aus dem gemounteten DMG | eigenes `HOME`/`TMPDIR` im Scratchpad: `start, version 0.1.0`, `ready after 187 ms`; Beenden nur der eigenen PID über `NSRunningApplication.terminate`: `shutdown done after 0 ms`, Ausgangscode 0 |
| Programme im Bundle (`tests/bundle.rs` mit `RAGOXIDE_TEST_APP_BUNDLE` auf das gemountete DMG) | Worker aus `Contents/MacOS` wandelt eine Markdown-Datei; Wächter aus `Contents/MacOS` startet `llama-server` aus `Contents/Resources/llama-server` (`--version`, Code 0). Pfade aus `Programs::for_os`, wie die App sie nimmt |
| Abhängigkeiten (O25-mac) | `otool -L`: App, Worker, Wächter nur `/System/Library/Frameworks` und `/usr/lib`, kein `LC_RPATH`; `llama-server` und Bibliotheken nur `@rpath/…` (im Ordner, `LC_RPATH` `@loader_path`) und System |
| Architektur, Mindestversion | `lipo -archs` = `arm64` für jede Programmdatei; `minos` 14.0 (App, Worker, Wächter), 13.3 (llama.cpp); `LSMinimumSystemVersion` 14.0; `CFBundleShortVersionString` = `CFBundleVersion` = 0.1.0 = Workspace = Name des DMG (O29-mac) |
| Signatur (O30-mac) | `codesign -dv`: `Signature=adhoc`, `flags=0x10002(adhoc,runtime)` für App, Worker, Wächter; `llama-server` und Bibliotheken behalten die Linker-Signatur des Archivs (`adhoc,linker-signed`, Bytes unverändert). `codesign --verify --deep --strict --verbose=2`: „valid on disk“, „satisfies its Designated Requirement“. Ohne Developer-ID keine Notarisierung (ADR 0302) |
| `spctl -a -vv` / `spctl --assess --type execute` | `rejected` (erwartet; ohne Quarantäne-Kennzeichen, das DMG ist lokal gebaut). Die Probe mit Browser-Download ist O31-mac (B14) |
| Aufräumen | App beendet, DMG ausgehängt, keine eigenen Prozesse (`pgrep` auf `ragoxide`, Worker, Wächter, `llama-server` leer). Den Datenordner `~/Library/Application Support/dev.kerker.ragoxide`, den die erste Probe vor dem Hinweis des Koordinators im echten `HOME` angelegt hatte, habe ich gelöscht (er bestand vorher nicht, enthielt nur die eigenen Einträge) |

Erste Probe vor dem Merge (DMG aus 076eec6): Start aus dem DMG mit echtem `HOME`, `ready after 309 ms`. Beim Beenden über Apple Event panikte die App (`panic at app/src/lib.rs:203`, Zeitgeber außerhalb der Laufzeit); das behebt B13, nach dem Merge endet sie sauber. In diese Probe griff ein Prüfer von B13 ein (`open`/`terminate` auf dieselbe Kennung, 13:07 bis 13:08); deshalb gilt nur die Probe oben.

### Gegenproben

| Nr. | Mutation | Ergebnis |
|---|---|---|
| G1 | `Programs::for_os("macos")` sucht `llama-server` neben der Programmdatei (alter Stand) | rot: `programs_on_macos_lie_in_the_app_bundle`, `the_release_configuration_puts_the_programs_where_the_app_looks`, `the_programs_of_a_built_app_run_from_the_bundle` |
| G2 | `generator_config` setzt den Wächter nicht | rot: `the_answer_model_runs_under_the_watchdog_of_the_package` |
| G3 | ein Byte mehr im geladenen Archiv | Bau bricht ab: „… does not match models.toml: 16907812 bytes, SHA-256 4e53…; expected 16907811 bytes, 82b0…“ |
| G4 | Ordner `llama-server` ohne `libmtmd.1.dylib` (Prüfschleife des Skripts) | Abbruch: „llama-server needs @rpath/libmtmd.1.dylib, which is not in the folder“ |
| G5 | `kb-llm-watchdog` aus `externalBin` entfernt | rot: `the_release_configuration_puts_the_programs_where_the_app_looks` |

### Entscheidungen im Bau

- **DMG mit `hdiutil`, nicht mit dem DMG-Ziel von Tauri:** Tauris `DmgConfig` kennt keine weiteren Dateien; F-O12-mac verlangt `LICENSE.md` im DMG. Außerdem richtet Tauri das Fenster per AppleScript über Finder ein (Rückfrage zur Automatisierung, Fehlerquelle in der CI). Tauri baut nur die `.app` (`targets` `app`). Folge: kein Hintergrundbild, kein vorgegebenes Fensterlayout.
- **Bibliotheken unter dem Ladenamen statt symbolischer Links:** `llama-server` lädt `@rpath/libggml.1.dylib` usw.; das Archiv löst das über Links. Im Bundle liegt jede Bibliothek einmal als gewöhnliche Datei unter dem Namen aus `otool -D`. Keine Änderung an den Mach-O-Dateien (`install_name_tool`), damit Bytes und Linker-Signatur gleich `models.toml` bleiben.
- **Bundle-Einstellungen in einer eigenen Datei:** `tauri.macos.conf.json` würde auch `cargo build` auf dem Mac lesen, und `tauri-build` bräche ohne vorherigen Lauf des Skripts an den fehlenden Ressourcen ab. Deshalb `bundle/tauri.macos-release.json` mit `--config`; `tauri.conf.json` hält nur Ziel, Mindestversion und Signatur (F-O11-mac).
- **Kein LTO:** Thin-LTO bricht beim Linken der App ab (`___isPlatformVersionAtLeast` aus `host_utils.mm.o`/`model.mm.o` von ONNX Runtime fehlt); mit `libclang_rt.osx.a` von Hand gelinkt baut es, ist aber größer (247,6 MB statt 240,5 MB). `STRIP=symbols` nicht für Build-Skripte und Proc-Macros (`CARGO_PROFILE_RELEASE_BUILD_OVERRIDE_STRIP=false`): gestrippt findet rustc die Proc-Macro-Bibliotheken nicht mehr („can't find crate for `rustversion`“).
- **Hardened Runtime** (Standard von Tauri) bleibt an; die App lädt keine Bibliotheken außerhalb des Systems, `llama-server` ist ein eigener Prozess mit eigener Signatur.
- **Hinweisdatei:** eine Textdatei `THIRD-PARTY-NOTICES.txt` (1,06 MB, 685 Crates). Rust über `cargo about` je Bauaufruf (App, Worker, Wächter; Ziel `aarch64-apple-darwin`, ohne Dev- und Build-Abhängigkeiten). Die Texte von ONNX Runtime liegen im Repo (`LICENSE`, `ThirdPartyNotices.txt` vom Tag `v1.31.0`, Commit 402979a wie in `models.toml`), weil `ort` sie nicht mitbringt. CDLA-Permissive-2.0 kommt im Graphen für macOS nicht vor (nur `webpki-roots` außerhalb des Ziels), daher kein solcher Text. Die Lizenzen von `qcms`/`quickjs` aus `pdfjs-dist/wasm` sind nicht aufgenommen: Das Bundle enthält diese Dateien nicht (nur die beiden Ersatzdecoder).
- **Release-Profil:** Umgebungsvariablen nach F-O11 (`LTO=false`, `STRIP=symbols`, `CODEGEN_UNITS=16`, `OPT_LEVEL=3`), `MACOSX_DEPLOYMENT_TARGET` aus `tauri.conf.json` auch für Worker und Wächter.
- **Release-Workflow:** Bau auf `macos-latest`, Entwurf eines Release mit `gh` in einem eigenen Job auf `ubuntu-latest` nur bei Tag. Nicht ausgelöst; `workflow_dispatch` erscheint erst, wenn die Datei auf `main` liegt.

### Kriterien (Stand des Baus, Bewertung durch die Prüfung)

| Kriterium | Stand |
|---|---|
| F-O7-mac | gebaut; Wächter zusätzlich im Bundle (ADR 0303, V1); `ragoxide-mcp` erst in Stufe 2 |
| F-O11-mac | gebaut; Workflow nicht gelaufen (O41-mac offen) |
| F-O12-mac, O33-mac | gebaut; Abgleich gegen `pnpm licenses list --prod` und `cargo about` im Skript, nicht gegen `cargo metadata` von Hand |
| O21-mac | DMG mit App und Verweis auf `/Applications`, `arm64`; Installation in der Umgebung nach F-O13-mac ist B14 |
| O22-mac | gemessen, 317 MB (302,4 MiB) entpackt, 120,9 MB (115,3 MiB) DMG: über 150 MB |
| O23-mac, O25-mac, O29-mac, O30-mac | erfüllt nach Probe oben; Start der drei Programme in der Umgebung nach F-O13-mac ist B14 |
| O31-mac | B14 |
| O41-mac | Release-Workflow nicht ausgelöst (Auftrag); bestehende CI auf `macos-latest` ist B1 |
| O43-mac | Gatekeeper, Installation, Aktualisieren, Entfernen, Datenort, FileVault, Bau und Signatur in `README.md`; Smoke-Test fehlt (B14) |
| O12-mac | `cargo tree -p ragoxide-app -e normal -i docling-pdf` leer, auch im Skript; Programmdatei ohne docling.rs |

### Prüfläufe (lokal, nach dem Merge von B13)

| Befehl | Ergebnis |
|---|---|
| `cargo fmt --all --check` | Exit 0 |
| `cargo clippy --workspace --all-targets --locked -- -D warnings`, dazu `--all-features` (mit `mock-backend`) und `-p ragoxide-app` allein | Exit 0 |
| `cargo test --workspace --locked --no-fail-fast` (Ersatzserver und Worker gesetzt) | 1081 grün, 0 rot, 4 ignoriert; vor dem Merge 1075 grün |
| `cargo test -p ragoxide-app --test bundle` mit `RAGOXIDE_TEST_APP_BUNDLE` auf das gemountete DMG | 4 grün |
| `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked` | Exit 0 |
| `cargo deny check` | advisories, bans, licenses, sources ok |
| `ui`: `pnpm lint`, `pnpm check`, `pnpm test` | Exit 0; 0 Fehler, 0 Warnungen; 466 Tests grün (`ui` unverändert) |

### Nacharbeit nach der Prüfung (B12 FAIL, `docs/pruefung/app.md` 54b2873)

| Punkt | Stand | Nachweis |
|---|---|---|
| F-O12-mac, O33-mac: Drittteile in `llama-server` | erledigt | Lizenztexte unter `bundle/licenses/llama.cpp/`, von `notices.mjs` in den Abschnitt „llama.cpp“ aufgenommen; fehlt eine Datei, bricht der Bau ab. Herkunft: Tag `b12359` von llama.cpp (Commit b1b770d90): `vendor/cpp-httplib/LICENSE`, `licenses/LICENSE-jsonhpp`, `vendor/hash/{xxhash,sha256}/LICENSE`, `vendor/hash/rotate-bits/LICENSE.md`; aus den Köpfen bzw. Enden der Quelltexte: `vendor/miniaudio/miniaudio.h` (Public Domain oder MIT-0), `vendor/stb/stb_image.h` (MIT oder Public Domain), `vendor/sheredom/subprocess.h` (Unlicense), `vendor/hash/sha1/sha1.c` (Public Domain). Dazu BoringSSL `0.20261105.0` (Commit 5e7f779, `LICENSE`), das der Bau des Archivs für cpp-httplib holt (`vendor/cpp-httplib/CMakeLists.txt`, `BORINGSSL_VERSION`) |
| Suche nach weiteren eingebauten Teilen | erledigt | `nm -C` und `strings` über `llama-server` und alle zehn Bibliotheken gegen die Liste in `vendor/`: cpp-httplib (`httplib`: libllama-common, libllama-server-impl), nlohmann/json (libllama-common), miniaudio (`ma_decoder`) und stb_image (`stbi_`) in libmtmd, subprocess.h (`subprocess_*`: libllama-common, libllama-server-impl, libmtmd), SHA-256 aus `vendor/hash` (`hash_sha256_hex`, `_sha256_*`: libmtmd), BoringSSL (`EVP_aead_*`, Pfade `_deps/boringssl-src`: libllama-common, libllama-server-impl). `XXH*` und das SHA-1 aus `vendor/hash` sind nicht als Symbol sichtbar; sie gehören zur selben statischen Bibliothek `vendor-hash` und stehen vorsorglich mit drin. Andere `_deps/` als BoringSSL kommen in den Zeichenketten nicht vor. In `THIRD-PARTY-NOTICES.txt` je mindestens ein Treffer für httplib, BoringSSL, Niels Lohmann, miniaudio, stb_image, sheredom, Igor Pavlov, Steve Reid, xxHash, William Casarin |
| O23-mac: Dateiliste im Bericht | erledigt | Tabelle unten |
| H21 Release-Workflow | erledigt (a, b; c teilweise) | (a) Schritt „release notes“ schneidet den Abschnitt „Installation unter macOS“ aus `README.md` (bricht ab ohne „Dennoch öffnen“), der Entwurf nutzt ihn mit `--notes-file`; (b) `GH_TOKEN` nur noch im Schritt des Entwurfs; (c) `cargo-about@0.9.3` festgelegt, die Actions bleiben per Tag gepinnt wie in `ci.yml` |
| H22 Größen | erledigt | Angaben in MB und MiB getrennt |
| H23 Name des Verweises | erledigt | README und Handbuch: „auf den Verweis `Applications` ziehen (der Ordner „Programme“ im Finder)“ |

Neuer Bau und Probe (eigenes `HOME`/`TMPDIR` im Scratchpad, beendet nur die eigene PID): Bau grün; DMG 120.888.609 Byte, SHA-256 `f1de3802…2e31b9b8`; Hinweisdatei `9baffae7…5c1c81f9c`. Start aus dem gemounteten DMG `ready after 180 ms`, `shutdown done after 0 ms`, Code 0; `codesign --verify --deep --strict` gültig, `Signature=adhoc`, `spctl -a -vv` `rejected`; `tests/bundle.rs` gegen das DMG 4 grün; DMG ausgehängt, keine eigenen Prozesse.

Dateien der `.app` (O23-mac, aktueller Bau: `main` 7b1156b vom 2026-12-27 mit App Nap, Pause nach ADR 0326/0327, Fortschritt nach ADR 0328, App-Icon nach ADR 0329, fester Fortschrittszeile nach ADR 0331 und `min_relevance` 0,002 für bge nach ADR 0332, DMG `d752f679…86e7`, 115.619.028 Byte; Größe in Byte; übernommen aus `target/macos-bundle/app-files.md`, `tests/bundle.rs` vergleicht mit `RAGOXIDE_TEST_APP_FILES`):

| Datei | Größe | SHA-256 |
|---|---|---|
| `Contents/_CodeSignature/CodeResources` | 3866 | `702db430f0adffc6f760ccea892c18b837580d5747e028bedd930db1666269d1` |
| `Contents/Info.plist` | 964 | `70591b7ac10502ddf09af80a169b81b4beadb631ca35ae979997a471326df0d3` |
| `Contents/MacOS/kb-llm-watchdog` | 601296 | `fb880e6096e09c16dfae7326128941e9f01f541d8ae6b78b0ff31d7250413eee` |
| `Contents/MacOS/kb-parse-worker` | 44725344 | `9cb8b05f3aee22509d64b854b4cc0beac018c44e5de14424ca0d71294f219004` |
| `Contents/MacOS/ragoxide` | 239828384 | `a107c5958ae34abffd22a9ec0e196dc4a939eb4849bf8839120b853655138e40` |
| `Contents/MacOS/ragoxide-mcp` | 916992 | `bec7e3a8093d52157288a989f75c408163105b5e16a67efc96e2eb9b75f9d0f2` |
| `Contents/Resources/icon.icns` | 448435 | `ba8950530fdeb3733ddb888f7dc6783909f892dd83a0daab191a05ca7af9032b` |
| `Contents/Resources/llama-server/LICENSE` | 1078 | `94f29bbed6a22c35b992c5c6ebf0e7c92f13b836b90f36f461c9cf2f0f1d010d` |
| `Contents/Resources/llama-server/llama-server` | 20236848 | `37f89f9a68ff52958be1b53d728672d7b7eb651f2009c64f3c2bd2cee2582dee` |
| `Contents/Resources/THIRD-PARTY-NOTICES.txt` | 1118167 | `6a2e5dd4b9a92d52574dd3471dadd50a45c7aad26ff13ed9644e57efc7a45bf9` |

`llama-server/` enthält seit ADR 0315 nur noch das selbst gebaute `llama-server` und die `LICENSE` von llama.cpp. `ragoxide`, `kb-parse-worker`, `kb-llm-watchdog`, `ragoxide-mcp`, `llama-server`, `Info.plist` und `CodeResources` ändern sich mit jedem Bau (Signatur, Bau); die Liste jedes Baus liegt als `app-files.sha256` neben dem DMG und im Artefakt des Workflows.

### Nacharbeit nach dem zweiten Durchgang (B12 FAIL, `docs/pruefung/app.md` 737d29a)

Entscheidung des Koordinators (Option 1): Lizenztexte der eingebauten Web-Oberfläche von llama.cpp ergänzen, `tools/ui` nicht selbst bauen.

| Punkt | Stand | Nachweis |
|---|---|---|
| F-O12-mac, O33-mac: Web-Oberfläche in `libllama-server-impl.dylib` | erledigt | `bundle/licenses/llama.cpp/webui/THIRD-PARTY.txt` (617 kB), erzeugt von `webui/collect.mjs` aus `tools/ui` des Tags `b12359` (Sparse-Checkout in den Scratchpad, `npm ci --ignore-scripts` aus `package-lock.json`, nichts gebaut, nichts veröffentlicht). `notices.mjs` nimmt die Datei in den Abschnitt „llama.cpp“; fehlt sie, bricht der Bau ab. **402 npm-Pakete** (je Name, Version, SPDX und alle `LICENSE`/`LICENCE`/`COPYING`/`NOTICE`-Dateien) und die drei Ordner unter `src/lib/vendors/` (big-integer, decimal.js, nerdamer-prime). Neun Pakete haben keine Lizenzdatei, alle MIT laut `package.json` (`@polka/url`, `fastdom`, `is-reference`, `locate-character`, `mdast`, `rehype-katex`, `remark-math`, `sirv`, `strictdom`); für sie steht der MIT-Text mit dem Autor aus `package.json` in der Datei |
| Auswahl der Pakete | begründet | Alle 84 Pakete von `tools/ui/package.json` sind `devDependencies` (Vite bündelt sie), die Regel „ohne devDependencies“ trennt also nichts. Genommen: die Pakete, die `src/` importiert (ohne Tests und Stories), die Imports und Plugins von `src/app.css` (tailwindcss, @tailwindcss/forms, @tailwindcss/typography, tw-animate-css), die Laufzeit von SvelteKit, Svelte und dem Service-Worker (workbox-window, -precaching, -routing, -core, -strategies), transitiv mit ihren `dependencies` aus `package-lock.json`. Ohne `optionalDependencies` (native Node-Bauten wie `@napi-rs/canvas`) und ohne `peerDependencies` (die zieht sonst Vite, Rollup und esbuild herein; ausgelieferte Peers wie Svelte sind selbst Wurzeln). Die PWA-Plugins (`@vite-pwa/sveltekit`, `vite-plugin-pwa`) laufen beim Bau; nur sie selbst sind drin. Ergebnis ist eine Obermenge dessen, was Vite bündelt (etwa die Server-Teile von `@modelcontextprotocol/sdk`); 1.076 Pakete installiert, 402 genommen |
| Abgleich mit den Assets | Stichprobe | Die 60 gzip-Teile aus `libllama-server-impl.dylib` entpackt (größter 9.810.310 Byte JavaScript, wie im Prüfbericht). Kopfkommentare sind fast alle weg-minifiziert; der einzige erhaltene ist der von decimal.js (Michael Mclaughlin, Ordner `vendors/`), er steht in der Liste. Zeichenketten-Stichprobe in den Assets und Liste: mermaid, katex, dompurify, dexie, highlight.js, @codemirror/view, svelte, d3, dayjs, cytoscape, marked, uuid, zod, ajv je in Assets und Liste; pdfjs-dist, fflate, workbox-window, lodash-es, khroma, roughjs, stylis, dagre-d3-es, @braintree/sanitize-url, tailwind-merge in der Liste (in den minifizierten Assets nicht am Namen erkennbar). Kein in den Assets erkanntes Paket fehlt in der Liste |
| H25 fiat-crypto | erledigt | `boringssl-fiat.LICENSE` (`third_party/fiat/LICENSE` des Tags `0.20261105.0`, mit „Copyright 2015-2020 the fiat-crypto authors“) |
| H26 YaRN | erledigt | `yarn.LICENSE` mit dem Hinweis aus dem Metal-Quelltext in `libggml-metal` |

Neuer Bau und Probe (eigenes `HOME`/`TMPDIR`, beendet nur die eigene PID): Bau grün; DMG 120.932.873 Byte, SHA-256 `a6464566…a4c96cfb`; Hinweisdatei 1.700.527 Byte, `dc09c1f3…62dae7d46d`. Start aus dem gemounteten DMG `ready after 225 ms`, `shutdown done after 0 ms`, Code 0; `codesign --verify --deep --strict` gültig, `Signature=adhoc`, `spctl -a -vv` `rejected`; `tests/bundle.rs` gegen das DMG 4 grün; DMG ausgehängt, PID beendet. Dateiliste oben auf diesen Bau aktualisiert (geändert: `ragoxide`, `CodeResources`, Hinweisdatei).

### Nacharbeit nach dem dritten Durchgang (B12 FAIL 65a53a4; ADR 0315, 0316)

Der Inhaber hat entschieden: `llama-server` auf macOS selbst bauen, aus `b12359`, mit Metal, ohne Weboberfläche (ADR 0315); das Größenziel gilt für das DMG (ADR 0316). `origin/main` (bb34e78) ist gemergt. Damit sind das offizielle macOS-Archiv, die zehn Bibliotheken, `webui/THIRD-PARTY.txt`, `webui/collect.mjs` und die Texte zu BoringSSL, fiat-crypto, xxHash und SHA-1 entfallen; die Abschnitte oben zu Archiv, Ladenamen und Web-Oberfläche beschreiben den früheren Stand.

| Punkt | Stand | Nachweis |
|---|---|---|
| Bauskript | `bundle/build-llama-server.sh` | Quelle: GitHubs Archiv des Commits `b1b770d90d94cad9e9ea5b993bdbc383a522fb28` (Tag `b12359`) von `codeload.github.com`, SHA-256 `ae855667…ddde1acb4`, 38.905.965 Byte; lokal über beide Adressen von GitHub gleich. Prüfung gegen `models.toml`, sonst Abbruch (G7). Gebaut wird nur das Ziel `llama-server`, Zwischenstand und Quelle in `target/llama-server-build/` mit Stempel (Prüfsumme der Quelle und Schalter); rund 75 s auf dem M6 |
| CMake-Schalter | fest, im Skript und in `models.toml` | `CMAKE_BUILD_TYPE=Release`, `CMAKE_OSX_ARCHITECTURES=arm64`, `CMAKE_OSX_DEPLOYMENT_TARGET=14.0`, `BUILD_SHARED_LIBS=OFF`, `GGML_NATIVE=OFF`, `GGML_METAL=ON`, `GGML_METAL_EMBED_LIBRARY=ON`, `GGML_BLAS=ON`, `GGML_RPC=OFF`, `GGML_CCACHE=OFF`, `LLAMA_BUILD_UI=OFF`, `LLAMA_USE_PREBUILT_UI=OFF`, `LLAMA_OPENSSL=OFF`, `LLAMA_BUILD_TESTS=OFF`, `LLAMA_BUILD_EXAMPLES=OFF`, `LLAMA_BUILD_TOOLS=ON`, `LLAMA_BUILD_SERVER=ON`, `LLAMA_BUILD_APP=OFF`, `LLAMA_CONNECT=OFF`, `LLAMA_BUILD_NUMBER=12359`, `LLAMA_BUILD_COMMIT=b1b770d90`. Begründung je Schalter: Weboberfläche kommt nach `scripts/ui-assets.cmake` aus `tools/ui/dist`, aus `npm` (`LLAMA_BUILD_UI`, Standard aus) oder als Download vom HF-Bucket (`LLAMA_USE_PREBUILT_UI`, Standard **an**), deshalb beide aus; `LLAMA_OPENSSL` (Standard an) fände sonst das OpenSSL von Homebrew und linkte es dynamisch, die App spricht den Server nur über HTTP auf 127.0.0.1 an; `GGML_NATIVE=OFF`, damit kein `-mcpu=native` des Bau-Rechners (M6) auf älteren Apple-Chips fehlt; statisch, damit keine Bibliotheken und kein `@rpath` nötig sind; Build-Nummer und Commit fest, weil das Archiv kein Git hat (und `GIT_CEILING_DIRECTORIES` verhindert, dass CMake den Commit von RagOxide nimmt). Der Test `the_llama_server_build_follows_models_toml` vergleicht die Listen in Skript und `models.toml` |
| Belege des Baus | im Skript geprüft und selbst nachgesehen | `ui.cpp` mit `std::array<llama_ui_asset, 0>`; im Programm 0 gzip-Teile über 1 kB (vorher 60), 0 Treffer für `_app/immutable`, `workbox`, `mermaid`, `EVP_`, `boringssl`; `otool -L` nur Accelerate, Foundation, Metal, MetalKit, CoreFoundation, `libSystem`, `libc++`, `libobjc`; `lipo` arm64, `minos 14.0`; `--version` `build 12359, commit b1b770d90`; `--list-devices` `MTL0: Apple M6`. Gegenprobe G8: `ui.cpp` mit drei Assets → Abbruch „the build embeds web assets“ |
| `models.toml` | umgestellt | Eintrag `llama-server-macos-arm64` (Id und Version unverändert): `source` auf den Commit, Datei 1 das Quellarchiv mit SHA-256 und Größe (ohne `source`-Feld: das Schema kennt nur Release-Assets und Hugging Face), Datei 2 `llama-server` ohne Prüfsumme; Schalter und Begründung im Kommentar |
| Prüfsummen der gebauten Datei | entschieden | Nicht in `models.toml`: Der Bau ist über Xcode-Fassungen und Rechner nicht bytegleich (Mach-O-UUID, Code des Compilers), eine feste Prüfsumme bräche jeden Bau in der CI. Festgehalten werden stattdessen die Prüfsumme der Quelle und die Schalter (`models.toml`) und die SHA-256 jedes Baus in `app-files.sha256` (Artefakt) und in der Dateiliste dieses Berichts. Dieser Bau: `85397aa0…b7c53f77`, 20.253.360 Byte |
| kb-llm | angepasst | `server_file` sucht das Programm am Namen, auch ohne Archiv (Windows unverändert im Archiv). Test `the_runtime_follows_the_platform`: macOS-Programm `llama-server` ohne Archiv und Prüfsumme, Quellarchiv des Commits mit SHA-256 und Größe. `tests/common/real.rs` `verify_server`: prüft weiter jede Archivdatei (Windows), unter macOS nur, dass das Programm da ist. `real_server` mit `RAGOXIDE_TEST_LLAMA_SERVER_DIR` auf `Contents/Resources/llama-server` im gemounteten DMG: Prüfung der Serverdateien besteht, dann wie vorher Abbruch „the model of Fast with drafter is required“ (keine Modelle) |
| kb-rag | angepasst | `tests/real/mod.rs` `verify_server`: das Programm muss da sein, Archivdateien wie bisher (Windows); `measure` nutzt dieselbe Prüfung |
| kb-core | **nicht betroffen** | `kb-core/tests/manifest.rs` (gesperrt) prüft für `llama-server-macos-arm64` nur Id und Version `b12359`, beide unverändert; `every_pinned_file_keeps_its_measured_values` führt den Eintrag nicht. 26 grün, keine Änderung nötig |
| Lizenzen | nur noch der eigene Bau | Gesucht mit `nm`/`strings` im Programm und mit `grep` nach Copyright-, Lizenz- und Public-Domain-Vermerken in allen 158 kompilierten Quelldateien (aus den Objektdateien des Baus, dazu die Unity-Dateien von `src/` und `tools/mtmd/` und die Metal-Kernels). Enthalten und aufgenommen: `LICENSE` von llama.cpp, cpp-httplib (`httplib`), nlohmann/json, miniaudio (`ma_decoder`), stb_image (`stbi_`), subprocess.h, SHA-256 aus `vendor/hash` (`hash_sha256_hex`) mit rotate-bits (Header), neu `common/base64.hpp` (Unlicense), tinyBLAS von llamafile (`ggml-cpu/llamafile/sgemm.cpp`, MIT, Mozilla Foundation), YaRN (CPU und Metal), der aus ggllm.cpp übernommene BPE-Tokenizer (MIT, Vermerk in `src/llama-vocab.cpp`). Nicht enthalten und entfernt: Weboberfläche, BoringSSL/fiat-crypto, xxHash und SHA-1 aus `vendor/hash` (keine Symbole; das SHA-1 im Programm ist das von cpp-httplib) |
| Release-Workflow, CI | angepasst | Release: Ninja installieren, Bau über `build-macos.sh`. CI: neuer Job „llama-server for macOS (own build)“ auf `macos-latest`, parallel zu den Windows-Jobs, mit Cache von `target/llama-server-build` je Skript und `models.toml`; führt das Bauskript samt aller Prüfungen aus |
| O22-mac (ADR 0316) | erfüllt | DMG 114.670.108 Byte (114,7 MB, 109,4 MiB) < 150 MB; entpackte App 305.802.401 Byte (305,8 MB), davon `llama-server` 20,3 MB statt vorher 31,6 MB in elf Dateien |

Neuer Bau und Probe (eigenes `HOME`/`TMPDIR`, beendet nur die eigene PID): Bau grün; DMG SHA-256 `641500e9…38d06a62`; Hinweisdatei 1.070.907 Byte, `89f3cf0f…ef3566d41`. Start aus dem gemounteten DMG `ready after 212 ms`, `shutdown done after 0 ms`, Code 0; `codesign --verify --deep --strict` gültig, App `Signature=adhoc`, `llama-server` `adhoc,linker-signed`; `spctl -a -vv` `rejected`; `tests/bundle.rs` gegen das DMG 5 grün (Worker wandelt, Wächter startet `llama-server --version` aus dem Bundle); DMG ausgehängt, PID beendet.

Prüfbefehle nach dieser Nacharbeit: `cargo fmt --all --check` Exit 0; `cargo clippy` (Workspace, `--all-features`, `-p ragoxide-app` allein) Exit 0; `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked` Exit 0; `cargo deny check` ok; `cargo test --workspace --locked --no-fail-fast` 1114 grün, 1 rot: `kb-mcp` `stdio` `j25_program_ends_with_code_0_when_the_client_closes_both` (Ende nach 1,43 s unter Last; `kb-mcp` nicht berührt), einzeln dreimal wiederholt 3 von 3 grün; 4 ignoriert.

Gegenproben: G7 ein Byte mehr im Quellarchiv → „… does not match models.toml: 38905966 bytes …“; G8 Web-Assets in `ui.cpp` → „the build embeds web assets“; die Schalterlisten in Skript und `models.toml` vergleicht ein Test.

### Nacharbeit nach dem vierten Durchgang (B12 FAIL 8790fba)

| Punkt | Stand | Nachweis |
|---|---|---|
| Suche nach Herkunftsvermerken | systematisch | Alle Dateien, die in `llama-server` eingehen: übersetzte Quellen aus `ninja -t commands llama-server`, eingebundene Header aus `ninja -t deps` ohne SDK (zusammen 602), die eingebetteten Metal-Quellen. Darin `grep -iE` nach „adapted from“, „ported from“, „based on“, „derived from“, „taken from“, „borrowed from“, „inspired by“, „copied from“, „copyright“, „(c) <Jahr>“, „licen[cs]e“ (ohne `vendor/`, dessen Teile schon einzeln geprüft sind); 140 Treffer, jeder gelesen |
| Aufgenommen | neu | **Arm optimized-routines** (`ggml-cpu/vec.h`, sechs `expf`/`silu`-Routinen, Zweig `__ARM_NEON && __aarch64__`): `arm-optimized-routines.LICENSE` (LICENSE des Repos ARM-software/optimized-routines, Stand Commit 189dfef, MIT OR Apache-2.0 WITH LLVM-exception, „Copyright (c) 1999-2022, Arm Limited“). **Pillow** (`tools/mtmd/mtmd-image.cpp`, Resampling, im Programm `img_tool::resize_pillow`): `pillow.LICENSE` (HPND/MIT-CMU, LICENSE von python-pillow/Pillow, Stand Commit 7c12163). **whisper.cpp** (`tools/mtmd/mtmd-audio.cpp`, „some of the code here is copied from whisper.cpp“; MIT der ggml-Autoren wie llama.cpp): Vermerk. **DRY-Sampler** (`src/llama-sampler.cpp`, „Ported from Koboldcpp … (Original author: pi6am)“): Vermerk mit der MIT-Freigabe des Autors (unten). **Unicode-Daten** (`src/unicode-data.cpp`, erzeugt aus der Unicode-Datenbank, H33): `unicode.LICENSE` (Unicode License v3, aus `unicode-ident` 1.0.27) |
| Begründet weggelassen | | `ggml-cpu/vec.h` Z. 1109 „borrowed from … openvino“ (`exp_ps_sve`): nur unter `__ARM_FEATURE_SVE`, der Bau hat keine SVE-Schalter (`ninja -t commands`: 0 × `sve`), Apple-Chips kennen kein SVE. Reine Verfahren ohne übernommenen Code: Z-Algorithmus (Vermerk „public domain“), SentencePiece-Viterbi („based on … algorithm“), Abramowitz-Stegun, Aufbau von Modellen nach Referenzen in transformers/torchvision (`llama4.cpp`, „approach suggested by Acly“), „Inspired by hf apply_chat_template“. Übernahmen innerhalb von llama.cpp selbst („copied from qwen2“, „adapted from deepseek32.cpp“, `copied from common_tokenize`) |
| DRY-Sampler (H32) | recherchiert, **offen für den Inhaber** | Der Code kam mit llama.cpp PR #9702 (wwoodsTM, gemergt 2024-10-25) aus koboldcpp (AGPL-3.0, PR LostRuins/koboldcpp#982, Autor pi6am). In derselben PR schreibt pi6am am 2024-10-18: „I don't have any objections to porting any or all of my DRY implementation from koboldcpp into llama.cpp. I officially give permission to incorporate it into llama.cpp under the MIT license.“ (https://github.com/ggml-org/llama.cpp/pull/9702#discussion_r1805786189); wwoodsTM bestätigt das am selben Tag und führt pi6am als Mitautor. Nach der Quelle ist der Teil damit unter MIT in llama.cpp; ob eine Freigabe in einem PR-Kommentar genügt, entscheidet der Inhaber. Bis dahin steht ein Vermerk mit Link in der Hinweisdatei |
| H31 Pfade im Programm | erledigt | `-ffile-prefix-map` für Quell- und Bauordner (C, C++, Objective-C); das Skript bricht ab, wenn der Bauordner im Programm steht. `strings -a llama-server \| grep -c /Users/` → 0 (vorher 279). Zweiter Bau aus frischem Bauordner: gleiche SHA-256 `37f89f9a…2582dee`, also auf derselben Xcode-Fassung bytegleich. Eine Prüfsumme in `models.toml` bleibt trotzdem aus (der CI-Runner hat eine andere Clang-Fassung) |
| H39 Tests | erledigt | `verify_server` in `kb-llm/tests/common/real.rs` und `kb-rag/tests/real/mod.rs`: für ein Programm ohne Prüfsumme zusätzlich `--version`, erwartet „build 12359, commit b1b770d90“ aus Version und Commit in `models.toml`. Gegenprobe: Ordner mit `/usr/bin/true` als `llama-server` → kb-llm und kb-rag „… is not the build of models.toml: expected "build 12359, commit b1b770d90", got """; mit dem Bau aus dem DMG besteht die Prüfung, danach Abbruch an den fehlenden Modellen |
| H37 README | erledigt | Voraussetzungen (Command Line Tools, CMake, Ninja), Schreibort `target/llama-server-build/`, Satz zu 13.3 ersetzt; den Abschnitt „Handbuch: macOS“ (B16) nicht angefasst |
| H35 Abnahmetexte | erledigt, eigener Commit | F-O7-mac, F-O12-mac, O23-mac, O33-mac (`docs/abnahme-app.md`), F-F12-mac, F40-mac, F-F1-mac, F44-mac (`docs/abnahme-kb-llm.md`) auf ADR 0315 |

Prüfbefehle: `cargo fmt --all --check` Exit 0; `cargo clippy` (Workspace, `--all-features`) Exit 0; `cargo doc` mit `-D warnings` Exit 0; `cargo deny check` ok; `cargo test --workspace --locked --no-fail-fast` 1115 grün, 0 rot, 4 ignoriert.

Neuer Bau und Probe (eigenes `HOME`/`TMPDIR`, beendet nur die eigene PID): DMG 114.631.176 Byte, SHA-256 `e47fc152…59cf9d325`; Hinweisdatei 1.088.864 Byte, `545ad7ea…675f7341`; `llama-server` 20.236.848 Byte. Start aus dem gemounteten DMG `ready after 195 ms`, `shutdown done after 0 ms`, Code 0; `codesign --verify --deep --strict` gültig, `Signature=adhoc`, `spctl -a -vv` `rejected`; `tests/bundle.rs` gegen das DMG 5 grün; in der Hinweisdatei je mindestens ein Treffer für „Arm Limited“, „Secret Labs“ (Pillow), „pi6am“, „UNICODE LICENSE V3“, „whisper.cpp“; DMG ausgehängt, PID beendet. Entpackte App 305.803.846 Byte.

### Nacharbeit nach dem fünften Durchgang (B12 FAIL e9272ae)

Abschließende, mechanische Suche statt Stichworten von Hand.

| Punkt | Stand | Nachweis |
|---|---|---|
| Skript | `bundle/scan-llama-notices.sh` | Liest den fertigen Bau in `target/llama-server-build/`: jede Quelle aus `ninja -t commands llama-server`, jeder Header aus den Abhängigkeitsdateien (`ninja -t deps`, ohne SDK und Toolchain, **mit `vendor/`**) und die Metal-Quellen. Sucht (ohne Groß-/Kleinschreibung) `copyright`, `©`, `(c) <Jahr>`, `SPDX-FileCopyrightText`, `SPDX-License-Identifier`, `ref:`, „adapted from/by“, „ported from“, „based on“, „derived from“, „copied from“, „borrowed from“, „inspired by“, „taken from“, `licen[cs]e`. Ausgabe sortiert als TSV (Datei, Zeile, Text), also wiederholbar und vergleichbar |
| Ergebnis | 549 Treffer | Text im Code, kein Herkunftsvermerk 175; aufgenommen 161; Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code 112; Methode/Referenz 58; nicht gelinkt 20; Bezeichner im Code 18; Methode 4; nicht übersetzt 1 (Einordnung je Zeile unten) |
| Neu aufgenommen | | **FP16** (`ggml-impl.h` Z. 383 „ref: https://github.com/Maratyszcza/FP16“, Umwandlung FP16/FP32 inline in jeder Rechenroutine): `fp16.LICENSE` (MIT, Facebook, Georgia Tech, Google; LICENSE des Repos, Commit ba1d31f). **Teile in nlohmann/json** (`nlohmann-json-parts.LICENSE`): UTF-8-Decoder von Björn Hoehrmann (MIT), Grisu2 von Florian Loitsch (MIT), Hedley von Evan Nemerson (im Kopf als MIT gekennzeichnet; Text von Hedley CC0-1.0, COPYING Commit 24576ef), `integer_sequence` aus Abseil (Apache-2.0, LICENSE am genannten Commit 10cb35e), `priority_tag`/`static_const` aus range-v3 (BSL-1.0, LICENSE.txt Commit 7ed3da0), `is_complete_type` von Xiang Fan (mit Zustimmung laut Vermerk). **Teile in miniaudio** (`miniaudio-parts.LICENSE`): Pink Noise nach Tonic und MurmurHash3 (beide public domain), die eingebauten dr_libs desselben Autors. **IJG** (`ijg.LICENSE`): IDCT in stb_image „derived from IJG's jidctint“, mit dem von der IJG verlangten Satz. SHA-256: Vermerk zu Crypto++ (public domain) ergänzt |
| Nicht gelinkt bzw. nicht übersetzt | mit Beleg | xxHash (`vendor/hash/xxhash`, 20 Treffer): in der statischen Bibliothek, aber `nm` 0 × `XXH`. `exp_ps_sve` aus OpenVINO (`vec.h` Z. 1109): nur mit `__ARM_FEATURE_SVE`, keine SVE-Schalter im Bau, `nm` 0 × `exp_ps_sve` |
| Methode/Referenz | eingeordnet | Verweise auf Spezifikationen (Metal, OCP, RIFF, WebP), Paper (arXiv), Referenzimplementierungen von Modellen (transformers, gemma_pytorch, mamba, segment-anything, mlx, whisper) und Konfigurationen auf Hugging Face, an denen Verhalten oder Formeln nachgebaut sind; kein übernommener Code. Der Verweis auf text-generation-webui (`server-schema.cpp` Z. 243) betrifft nur das Format einer Parameterliste |

Neuer Bau und Probe (eigenes `HOME`/`TMPDIR`, beendet nur die eigene PID): `llama-server` unverändert (`37f89f9a…2582dee`); DMG 114.659.251 Byte, SHA-256 `8efdb8ec…e7564e`; Hinweisdatei 1.118.153 Byte, `677ea1cc…8070e017`; entpackte App 305.833.135 Byte. Start aus dem gemounteten DMG `ready after 187 ms`, `shutdown done after 0 ms`, Code 0; `codesign --verify --deep --strict` gültig, `Signature=adhoc`, `spctl -a -vv` `rejected`; `tests/bundle.rs` gegen das DMG 5 grün; in der Hinweisdatei je mindestens ein Treffer für FP16 (Georgia Institute), Hoehrmann, Loitsch, Evan Nemerson, Abseil, range-v3, Xiang Fan, Tonic, MurmurHash3, Independent JPEG Group, Crypto++; DMG ausgehängt, PID beendet.

Prüfbefehle: `cargo fmt --all --check` Exit 0; `cargo clippy --workspace --all-targets --all-features` Exit 0; `cargo deny check` ok; `cargo test -p ragoxide-app` 47 grün; Rust-Code seit dem vierten Durchgang unverändert (dort Workspace 1115 grün); `scan-llama-notices.sh` zweimal gelaufen, gleiche 549 Zeilen.

<details>
<summary>Alle 549 Treffer mit Einordnung (Ausgabe von <code>app/bundle/scan-llama-notices.sh</code>)</summary>

| Datei | Zeile | Text | Einordnung |
|---|---|---|---|
| `common/arg.cpp` | 164 | const static int n_char_per_line_help = 70; // TODO: detect this based on current console | Text im Code, kein Herkunftsvermerk |
| `common/arg.cpp` | 3795 | "set custom jinja chat template (default: template taken from model's metadata)\n" | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `common/arg.cpp` | 3807 | "set custom jinja chat template file (default: template taken from model's metadata)\n" | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `common/base64.hpp` | 9 | In jurisdictions that recognize copyright laws, the author or authors | aufgenommen: base64.hpp |
| `common/base64.hpp` | 10 | of this software dedicate any and all copyright interest in the | aufgenommen: base64.hpp |
| `common/base64.hpp` | 15 | software under copyright law. | aufgenommen: base64.hpp |
| `common/base64.hpp` | 25 | For more information, please refer to <http://unlicense.org> | aufgenommen: base64.hpp |
| `common/chat-auto-parser-generator.cpp` | 83 | // Set grammar triggers based on tool section markers (fall back to per-call markers) | Text im Code, kein Herkunftsvermerk |
| `common/chat-auto-parser-generator.cpp` | 298 | // Build call_id parser based on position (if supported) | Text im Code, kein Herkunftsvermerk |
| `common/chat-auto-parser-generator.cpp` | 418 | // Build call_id parser based on position (if supported) | Text im Code, kein Herkunftsvermerk |
| `common/chat-auto-parser.h` | 84 | // Reasoning handling mode (derived from R1-R3 comparisons) | Text im Code, kein Herkunftsvermerk |
| `common/chat-auto-parser.h` | 104 | // Content wrapping mode (derived from C1 comparison) | Text im Code, kein Herkunftsvermerk |
| `common/chat-auto-parser.h` | 147 | // Tool call format classification (derived from T1-T5, A1-A3 comparisons) | Text im Code, kein Herkunftsvermerk |
| `common/chat-auto-parser.h` | 318 | // Extract tool calling 'haystack' for further analysis and delegate further analysis based on format | Text im Code, kein Herkunftsvermerk |
| `common/chat-auto-parser.h` | 321 | // Analyze format based on position of function and argument name in needle | Text im Code, kein Herkunftsvermerk |
| `common/chat-peg-parser.cpp` | 940 | // Dispatch to the appropriate builder based on the JSON layout mode | Text im Code, kein Herkunftsvermerk |
| `common/chat.cpp` | 397 | " (ref: https://github.com/ggml-org/llama.cpp/issues/8367)"); | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `common/chat.cpp` | 432 | "Expected 'content' or 'tool_calls' (ref: https://github.com/ggml-org/llama.cpp/issues/8367 & " | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `common/chat.cpp` | 948 | // Ref: https://github.com/ggml-org/llama.cpp/pull/15230#issuecomment-3173959633 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `common/chat.cpp` | 959 | // Ref: https://github.com/ggml-org/llama.cpp/pull/17713#issuecomment-3631342664 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `common/chat.cpp` | 1526 | // Resolve based on message content | Text im Code, kein Herkunftsvermerk |
| `common/chat.h` | 346 | // should be derived from common_chat_params | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `common/common.h` | 183 | COMMON_SPECULATIVE_TYPE_NGRAM_SIMPLE,  // simple self-speculative decoding based on n-grams | Text im Code, kein Herkunftsvermerk |
| `common/common.h` | 293 | // these are populated by the server/CLI based on chat template params | Text im Code, kein Herkunftsvermerk |
| `common/common.h` | 962 | // Auto-detect if colors can be enabled based on terminal and environment | Text im Code, kein Herkunftsvermerk |
| `common/hf-cache.h` | 7 | // Ref: https://huggingface.co/docs/hub/local-cache.md | Methode/Referenz (Spezifikation, Paper, Verhalten eines Modells), kein übernommener Code |
| `common/jinja/lexer.cpp` | 140 | // options set dynamically based on current/last block | Text im Code, kein Herkunftsvermerk |
| `common/json-schema-to-grammar.cpp` | 951 | case common_chat_schema::KIND_REF: | Bezeichner im Code |
| `common/json-schema.cpp` | 417 | case common_chat_schema::KIND_REF: { | Bezeichner im Code |
| `common/json-schema.cpp` | 465 | case common_chat_schema::KIND_REF: { | Bezeichner im Code |
| `common/json-schema.cpp` | 510 | case KIND_REF:     return "ref"; | Bezeichner im Code |
| `common/ngram-cache.h` | 81 | // nc_context:         ngram cache based on current context. | Text im Code, kein Herkunftsvermerk |
| `common/ngram-cache.h` | 82 | // nc_dynamic:         ngram cache based on previous user generations. | Text im Code, kein Herkunftsvermerk |
| `common/ngram-map.h` | 12 | // ref: https://github.com/ggml-org/llama.cpp/pull/18471 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `common/ngram-mod.h` | 9 | // ref: https://github.com/ggml-org/llama.cpp/pull/19164 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `common/parsers/gemma4.cpp` | 91 | case common_chat_schema::KIND_REF:    return visit_ref(node.as<common_chat_schema_ref>()); | Bezeichner im Code |
| `common/parsers/gemma4.cpp` | 104 | case common_chat_schema::KIND_REF: | Bezeichner im Code |
| `common/parsers/kimi-k3.cpp` | 104 | // attribute. the type is taken from the tool schema instead, as it tells | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `common/peg-parser.cpp` | 1514 | // ref: https://github.com/ggml-org/llama.cpp/pull/24839 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `common/sampling.h` | 13 | //  - custom sampler logic based on the parameters | Text im Code, kein Herkunftsvermerk |
| `common/speculative.cpp` | 321 | // ref: https://github.com/ggml-org/llama.cpp/pull/29385#discussion_r4124743243 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `common/speculative.cpp` | 1778 | // ref: https://github.com/ggml-org/llama.cpp/pull/24340/changes#r3413498544 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `common/speculative.cpp` | 1966 | // ref: https://github.com/ggml-org/llama.cpp/pull/24340#discussion_r3448031546 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `common/speculative.cpp` | 1978 | // ref: https://github.com/huggingface/transformers/blob/effde20942e3f82a1b97449f60b3a48c5ff96145/docs/source/en/model_doc/gemma4_assistant.md?plain=1#L36-L37 | Methode/Referenz (Spezifikation, Paper, Verhalten eines Modells), kein übernommener Code |
| `common/speculative.cpp` | 2917 | // Compute the implementations to use based on the config and their order of preference | Methode/Referenz (Spezifikation, Paper, Verhalten eines Modells), kein übernommener Code |
| `common/speculative.h` | 26 | // return the max number of draft tokens based on the speculative parameters | Text im Code, kein Herkunftsvermerk |
| `common/speculative.h` | 64 | // can be used to constraint the max draft based on the remaining context size | Text im Code, kein Herkunftsvermerk |
| `ggml/include/ggml-backend.h` | 285 | // The backends are selected based on: | Text im Code, kein Herkunftsvermerk |
| `ggml/include/ggml-backend.h` | 442 | // create a new meta device from "simple" devices, meta buffer type/buffer/backend is then derived from this: | Text im Code, kein Herkunftsvermerk |
| `ggml/include/ggml-metal.h` | 51 | // ref: https://developer.apple.com/metal/Metal-Feature-Set-Tables.pdf | Methode/Referenz (Spezifikation, Paper, Verhalten eines Modells), kein übernommener Code |
| `ggml/include/ggml.h` | 67 | // ref: https://github.com/ggml-org/llama.cpp/pull/18628 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `ggml/include/ggml.h` | 1003 | // some backends may fallback to approximation based on Abramowitz and Stegun formula | Text im Code, kein Herkunftsvermerk |
| `ggml/include/ggml.h` | 2195 | // Ref: https://github.com/CompVis/stable-diffusion/blob/main/ldm/modules/diffusionmodules/util.py#L151 | Methode/Referenz (Spezifikation, Paper, Verhalten eines Modells), kein übernommener Code |
| `ggml/include/ggml.h` | 2411 | // ref: https://github.com/ggml-org/llama.cpp/pull/19468#discussion_r2786394306 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `ggml/include/ggml.h` | 2634 | // this is useful for creating graphs that have constant topology but compute different things based on the input | Text im Code, kein Herkunftsvermerk |
| `ggml/include/ggml.h` | 2635 | // ref: https://github.com/ggml-org/llama.cpp/pull/18550 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `ggml/src/ggml-backend-impl.h` | 52 | //       ref: https://github.com/ggml-org/llama.cpp/pull/30881#discussion_r4400299490 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `ggml/src/ggml-backend-impl.h` | 261 | // Optional: obtain a score for the backend based on the system configuration | Methode/Referenz (Spezifikation, Paper, Verhalten eines Modells), kein übernommener Code |
| `ggml/src/ggml-backend-meta.cpp` | 1246 | //       ref: https://github.com/ggml-org/llama.cpp/pull/30217 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `ggml/src/ggml-backend.cpp` | 1245 | // ref: https://github.com/ggml-org/llama.cpp/pull/17617 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `ggml/src/ggml-backend.cpp` | 1337 | // returns the backend that should be used for the node based on the current locations | Text im Code, kein Herkunftsvermerk |
| `ggml/src/ggml-backend.cpp` | 1372 | // skip ROPE since the rope freqs tensor is too small to choose a backend based on it | Text im Code, kein Herkunftsvermerk |
| `ggml/src/ggml-backend.cpp` | 1375 | // skip FLASH_ATTN_EXT since the sinks tensor is too small to choose a based based on it | Text im Code, kein Herkunftsvermerk |
| `ggml/src/ggml-backend.cpp` | 1741 | // check if we should start a new split based on the sources of the current node | Text im Code, kein Herkunftsvermerk |
| `ggml/src/ggml-common.h` | 1125 | // ref: https://www.opencompute.org/documents/ocp-microscaling-formats-mx-v1-0-spec-final-pdf | Methode/Referenz (Spezifikation, Paper, Verhalten eines Modells), kein übernommener Code |
| `ggml/src/ggml-cpu/amx/mmq.cpp` | 200 | // ref: https://www.intel.com/content/www/us/en/developer/articles/code-sample/ | Methode/Referenz (Spezifikation, Paper, Verhalten eines Modells), kein übernommener Code |
| `ggml/src/ggml-cpu/arch-fallback.h` | 119 | // ref: https://github.com/ggml-org/llama.cpp/pull/14146#issuecomment-2972561679 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `ggml/src/ggml-cpu/ggml-cpu-impl.h` | 80 | // ref: https://github.com/ggml-org/llama.cpp/pull/5404 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `ggml/src/ggml-cpu/ggml-cpu.c` | 1292 | //       the code needs to be refactored to enable this (src1 is currently converted based on vec_dot_type alone) | Text im Code, kein Herkunftsvermerk |
| `ggml/src/ggml-cpu/ggml-cpu.c` | 1436 | // distribute the work across the inner or outer loop based on which one is larger | Text im Code, kein Herkunftsvermerk |
| `ggml/src/ggml-cpu/ggml-cpu.c` | 1446 | // distribute the thread work across the inner or outer loop based on which one is larger | Text im Code, kein Herkunftsvermerk |
| `ggml/src/ggml-cpu/ggml-cpu.c` | 1587 | //       the code needs to be refactored to enable this (src1 is currently converted based on vec_dot_type alone) | Text im Code, kein Herkunftsvermerk |
| `ggml/src/ggml-cpu/ggml-cpu.c` | 3221 | // Perhaps, we can adjust it dynamically based on load and things. | Text im Code, kein Herkunftsvermerk |
| `ggml/src/ggml-cpu/llamafile/sgemm.cpp` | 1 | // Copyright 2024 Mozilla Foundation | aufgenommen: tinyBLAS (llamafile) |
| `ggml/src/ggml-cpu/llamafile/sgemm.cpp` | 7 | // distribute, sublicense, and/or sell copies of the Software, and to | aufgenommen: tinyBLAS (llamafile) |
| `ggml/src/ggml-cpu/llamafile/sgemm.cpp` | 11 | // The above copyright notice and this permission notice shall be | aufgenommen: tinyBLAS (llamafile) |
| `ggml/src/ggml-cpu/llamafile/sgemm.cpp` | 17 | // NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS | aufgenommen: tinyBLAS (llamafile) |
| `ggml/src/ggml-cpu/ops.cpp` | 6081 | // YaRN algorithm based on LlamaYaRNScaledRotaryEmbedding.py from https://github.com/jquesnelle/yarn | aufgenommen: YaRN |
| `ggml/src/ggml-cpu/ops.cpp` | 6082 | // MIT licensed. Copyright (c) 2023 Jeffrey Quesnelle and Bowen Peng. | aufgenommen: YaRN |
| `ggml/src/ggml-cpu/ops.cpp` | 6103 | // ref: https://github.com/jquesnelle/yarn/blob/master/scaled_rope/LlamaYaRNScaledRotaryEmbedding.py | aufgenommen: YaRN |
| `ggml/src/ggml-cpu/ops.cpp` | 6120 | // ref: https://github.com/jquesnelle/yarn/blob/master/scaled_rope/LlamaYaRNScaledRotaryEmbedding.py | aufgenommen: YaRN |
| `ggml/src/ggml-cpu/ops.cpp` | 8847 | // ref: https://arxiv.org/pdf/2112.05682.pdf | Methode/Referenz (Spezifikation, Paper, Verhalten eines Modells), kein übernommener Code |
| `ggml/src/ggml-cpu/ops.cpp` | 9944 | // ref: https://github.com/state-spaces/mamba/blob/62db608da60f6fc790b8ed9f4b3225e95ca15fde/mamba_ssm/ops/triton/softplus.py#L16 | Methode/Referenz (Spezifikation, Paper, Verhalten eines Modells), kein übernommener Code |
| `ggml/src/ggml-cpu/ops.cpp` | 10041 | // ref: https://github.com/state-spaces/mamba/blob/62db608da60f6fc790b8ed9f4b3225e95ca15fde/mamba_ssm/ops/triton/softplus.py#L16 | Methode/Referenz (Spezifikation, Paper, Verhalten eines Modells), kein übernommener Code |
| `ggml/src/ggml-cpu/ops.cpp` | 10400 | // ref: https://github.com/facebookresearch/segment-anything/blob/main/segment_anything/modeling/image_encoder.py#L292-L322 | Methode/Referenz (Spezifikation, Paper, Verhalten eines Modells), kein übernommener Code |
| `ggml/src/ggml-cpu/ops.cpp` | 10455 | // ref: https://github.com/facebookresearch/segment-anything/blob/main/segment_anything/modeling/image_encoder.py#L357-L359 | Methode/Referenz (Spezifikation, Paper, Verhalten eines Modells), kein übernommener Code |
| `ggml/src/ggml-cpu/ops.h` | 10 | // diverged based on include order and undersized the work buffer. | Text im Code, kein Herkunftsvermerk |
| `ggml/src/ggml-cpu/ops.h` | 11 | // ref: https://github.com/ggml-org/llama.cpp/pull/28882 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `ggml/src/ggml-cpu/repack.cpp` | 1739 | // Calculate base offsets for Q2 unpacking based on SB | Text im Code, kein Herkunftsvermerk |
| `ggml/src/ggml-cpu/simd-mappings.h` | 182 | // we define a common set of C macros which map to specific intrinsics based on the current architecture | Text im Code, kein Herkunftsvermerk |
| `ggml/src/ggml-cpu/tiled/tiled-kernel.cpp` | 213 | // Different paths based on subblock size as it affects when/where we multiply in scales and apply mins | Text im Code, kein Herkunftsvermerk |
| `ggml/src/ggml-cpu/tiled/tiled.cpp` | 1098 | // distribute the work across the inner or outer loop based on which one is larger | Text im Code, kein Herkunftsvermerk |
| `ggml/src/ggml-cpu/vec.cpp` | 632 | // ref: https://github.com/ggml-org/llama.cpp/pull/15953#pullrequestreview-3310928344 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `ggml/src/ggml-cpu/vec.h` | 1106 | #error "ref: https://github.com/ggml-org/llama.cpp/pull/7154#issuecomment-2143844461" | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `ggml/src/ggml-cpu/vec.h` | 1109 | /* Below function was borrowed from the GitHub repository: | nicht übersetzt: nur mit `__ARM_FEATURE_SVE` (keine SVE-Schalter im Bau), `nm` 0 × `exp_ps_sve` |
| `ggml/src/ggml-cpu/vec.h` | 1186 | // adapted from arm limited optimized routine | aufgenommen: Arm optimized-routines |
| `ggml/src/ggml-cpu/vec.h` | 1232 | // adapted from arm limited optimized routine | aufgenommen: Arm optimized-routines |
| `ggml/src/ggml-cpu/vec.h` | 1282 | // adapted from arm limited optimized routine | aufgenommen: Arm optimized-routines |
| `ggml/src/ggml-cpu/vec.h` | 1352 | // adapted from arm limited optimized routine | aufgenommen: Arm optimized-routines |
| `ggml/src/ggml-cpu/vec.h` | 1405 | // adapted from arm limited optimized routine | aufgenommen: Arm optimized-routines |
| `ggml/src/ggml-cpu/vec.h` | 1452 | // adapted from arm limited optimized routine | aufgenommen: Arm optimized-routines |
| `ggml/src/ggml-impl.h` | 49 | // ref: https://stackoverflow.com/a/53923785/4039976 | Methode/Referenz (Spezifikation, Paper, Verhalten eines Modells), kein übernommener Code |
| `ggml/src/ggml-impl.h` | 383 | // ref: https://github.com/Maratyszcza/FP16 | aufgenommen: FP16 (Maratyszcza) |
| `ggml/src/ggml-metal/ggml-metal-common.cpp` | 213 | // ref: https://github.com/ggml-org/llama.cpp/pull/15966 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `ggml/src/ggml-metal/ggml-metal-device.h` | 378 | // Metal buffer based on the host memory pointer | Text im Code, kein Herkunftsvermerk |
| `ggml/src/ggml-metal/ggml-metal-device.m` | 884 | // ref: https://developer.apple.com/documentation/metal/mtlcomputecommandencoder/setthreadgroupmemorylength(_:index:) | Methode/Referenz (Spezifikation, Paper, Verhalten eines Modells), kein übernommener Code |
| `ggml/src/ggml-metal/ggml-metal-device.m` | 907 | // ref: https://github.com/ggml-org/llama.cpp/pull/15906 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `ggml/src/ggml-metal/ggml-metal-fusion.cpp` | 31 | std::vector<ggml_op> ops;     // non-empty op sequence, derived from ops_all | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `ggml/src/ggml-metal/ggml-metal-ops.cpp` | 2792 | // TODO: determine the optimal parameters based on grid utilization | Text im Code, kein Herkunftsvermerk |
| `ggml/src/ggml-metal/ggml-metal-ops.cpp` | 2867 | // ref: https://developer.apple.com/metal/Metal-Shading-Language-Specification.pdf (Table 2.5) | Methode/Referenz (Spezifikation, Paper, Verhalten eines Modells), kein übernommener Code |
| `ggml/src/ggml-metal/ggml-metal-ops.cpp` | 2987 | // ref: https://developer.apple.com/metal/Metal-Shading-Language-Specification.pdf (Table 2.5) | Methode/Referenz (Spezifikation, Paper, Verhalten eines Modells), kein übernommener Code |
| `ggml/src/ggml-metal/ggml-metal-ops.cpp` | 3210 | // ref: https://github.com/ggml-org/llama.cpp/pull/27390 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `ggml/src/ggml-metal/ggml-metal-ops.cpp` | 3216 | // ref: https://github.com/ggml-org/llama.cpp/pull/27390#issuecomment-5355152767 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `ggml/src/ggml-metal/ggml-metal-ops.cpp` | 3348 | // - ref: https://github.com/ggml-org/llama.cpp/pull/13435 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `ggml/src/ggml-metal/ggml-metal-tuning.cpp` | 77 | // ref: https://github.com/ggml-org/llama.cpp/pull/27824 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `ggml/src/ggml-metal/ggml-metal.cpp` | 1104 | // ref: https://github.com/ggml-org/llama.cpp/issues/20141#issuecomment-4272947703 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `ggml/src/ggml-metal/kernels/fa_aux.metal` | 6 | // - ref: https://github.com/ggml-org/llama.cpp/pull/27390 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `ggml/src/ggml-metal/kernels/fa_common.metal` | 17 | // ref: https://arxiv.org/pdf/2307.08691.pdf | Methode/Referenz (Spezifikation, Paper, Verhalten eines Modells), kein übernommener Code |
| `ggml/src/ggml-metal/kernels/fa_tensor.metal` | 10 | // ref: https://arxiv.org/pdf/2307.08691.pdf | Methode/Referenz (Spezifikation, Paper, Verhalten eines Modells), kein übernommener Code |
| `ggml/src/ggml-metal/kernels/mul_mm.metal` | 69 | // ref: https://github.com/ggml-org/llama.cpp/pull/27064 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `ggml/src/ggml-metal/kernels/mul_mm.metal` | 138 | // ref: https://github.com/ggml-org/llama.cpp/pull/28748 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `ggml/src/ggml-metal/kernels/mul_mv.metal` | 3196 | // ref: https://github.com/ggml-org/llama.cpp/pull/26980 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `ggml/src/ggml-metal/kernels/rope.metal` | 11 | // YaRN algorithm based on LlamaYaRNScaledRotaryEmbedding.py from https://github.com/jquesnelle/yarn | aufgenommen: YaRN |
| `ggml/src/ggml-metal/kernels/rope.metal` | 12 | // MIT licensed. Copyright (c) 2023 Jeffrey Quesnelle and Bowen Peng. | aufgenommen: YaRN |
| `ggml/src/ggml-metal/kernels/softmax.metal` | 76 | // ref: https://github.com/ggml-org/ggml/pull/621#discussion_r1425156335 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `ggml/src/ggml-metal/kernels/softmax.metal` | 184 | // ref: https://github.com/ggml-org/ggml/pull/621#discussion_r1425156335 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `ggml/src/ggml-metal/kernels/ssm.metal` | 6 | // ref: ggml.c:ggml_compute_forward_ssm_conv_f32 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `ggml/src/ggml-metal/kernels/ssm.metal` | 163 | // ref: ggml.c:ggml_compute_forward_ssm_scan_f32, Mamba-2 part | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `include/llama.h` | 74 | LLAMA_VOCAB_TYPE_SPM    = 1, // LLaMA tokenizer based on byte-level BPE with byte fallback | Text im Code, kein Herkunftsvermerk |
| `include/llama.h` | 75 | LLAMA_VOCAB_TYPE_BPE    = 2, // GPT-2 tokenizer based on byte-level BPE | Text im Code, kein Herkunftsvermerk |
| `include/llama.h` | 76 | LLAMA_VOCAB_TYPE_WPM    = 3, // BERT tokenizer based on WordPiece | Text im Code, kein Herkunftsvermerk |
| `include/llama.h` | 77 | LLAMA_VOCAB_TYPE_UGM    = 4, // T5 tokenizer based on Unigram | Text im Code, kein Herkunftsvermerk |
| `include/llama.h` | 78 | LLAMA_VOCAB_TYPE_RWKV   = 5, // RWKV tokenizer based on greedy tokenization | Text im Code, kein Herkunftsvermerk |
| `include/llama.h` | 79 | LLAMA_VOCAB_TYPE_PLAMO2 = 6, // PLaMo-2 tokenizer based on Aho-Corasick with dynamic programming | Text im Code, kein Herkunftsvermerk |
| `include/llama.h` | 209 | LLAMA_LOAD_MODE_AUTO       = -1, // auto-detect based on device capabilities | Text im Code, kein Herkunftsvermerk |
| `include/llama.h` | 384 | // ref: https://github.com/ggml-org/llama.cpp/pull/2054 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `include/llama.h` | 415 | //       ref: https://github.com/ggml-org/llama.cpp/pull/13845#issuecomment-2924800573 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `include/llama.h` | 418 | // ref: https://github.com/ggml-org/llama.cpp/pull/14363 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `include/llama.h` | 565 | //       ref: https://github.com/ggml-org/llama.cpp/pull/17046#discussion_r2503085732 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `include/llama.h` | 1112 | // TODO: deprecate in favor of llama_get_logits_ith() (ref: https://github.com/ggml-org/llama.cpp/pull/14853#issuecomment-3113143522) | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `include/llama.h` | 1127 | // TODO: deprecate in favor of llama_get_embeddings_ith() (ref: https://github.com/ggml-org/llama.cpp/pull/14853#issuecomment-3113143522) | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `include/llama.h` | 1317 | /// Apply chat template. Inspired by hf apply_chat_template() on python. | Text im Code, kein Herkunftsvermerk |
| `include/llama.h` | 1504 | /// @param eta The learning rate used to update 'mu' based on the error between the target and observed surprisal of the sampled word. A larger learning rate will cause 'mu' to be updated more quickly | Text im Code, kein Herkunftsvermerk |
| `include/llama.h` | 1506 | /// @param mu Maximum cross-entropy. This value is initialized to be twice the target cross-entropy ('2 * tau') and is updated in the algorithm based on the error between the target and observed surpr | Text im Code, kein Herkunftsvermerk |
| `include/llama.h` | 1517 | /// @param eta The learning rate used to update 'mu' based on the error between the target and observed surprisal of the sampled word. A larger learning rate will cause 'mu' to be updated more quickly | Text im Code, kein Herkunftsvermerk |
| `include/llama.h` | 1518 | /// @param mu Maximum cross-entropy. This value is initialized to be twice the target cross-entropy ('2 * tau') and is updated in the algorithm based on the error between the target and observed surpr | Text im Code, kein Herkunftsvermerk |
| `include/llama.h` | 1588 | /// ref: https://github.com/ggml-org/llama.cpp/pull/17927 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `src/llama-adapter.cpp` | 301 | //       ref: https://github.com/ggml-org/llama.cpp/pull/12593#pullrequestreview-2718659948 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `src/llama-adapter.h` | 52 | // get actual scale based on rank and alpha | Text im Code, kein Herkunftsvermerk |
| `src/llama-arch.cpp` | 208 | { LLM_KV_GENERAL_LICENSE,                        "general.license"                       }, | Bezeichner im Code |
| `src/llama-arch.cpp` | 1418 | // these models pick weights, routing or input meaning per ubatch based on token vs embd input | Text im Code, kein Herkunftsvermerk |
| `src/llama-arch.h` | 212 | LLM_KV_GENERAL_LICENSE, | Bezeichner im Code |
| `src/llama-batch.h` | 206 | // create the next ubatch based on the provided batch indices (idxs) and the number of sequence sets (n_seqs) | Text im Code, kein Herkunftsvermerk |
| `src/llama-batch.h` | 219 | //       ref: https://github.com/ggml-org/llama.cpp/issues/13694#issuecomment-2983871762 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `src/llama-chat.cpp` | 191 | // ref: https://huggingface.co/LGAI-EXAONE/EXAONE-3.0-7.8B-Instruct/discussions/8#66bae61b1893d14ee8ed85bb | Methode/Referenz (Spezifikation, Paper, Verhalten eines Modells), kein übernommener Code |
| `src/llama-chat.cpp` | 248 | // Taken from the research: https://github.com/ggml-org/llama.cpp/issues/5527 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `src/llama-chat.cpp` | 569 | // ref: https://huggingface.co/LGAI-EXAONE/EXAONE-3.0-7.8B-Instruct/discussions/8#66bae61b1893d14ee8ed85bb | Methode/Referenz (Spezifikation, Paper, Verhalten eines Modells), kein übernommener Code |
| `src/llama-chat.cpp` | 821 | // OpenAI MoE (based on Harmony chat template) | Text im Code, kein Herkunftsvermerk |
| `src/llama-context.cpp` | 276 | // ref: https://github.com/huggingface/transformers/blob/6d00f6b0a5679c36510f203e4226e36f517c3032/src/transformers/modeling_rope_utils.py#L336-L348 | Methode/Referenz (Spezifikation, Paper, Verhalten eines Modells), kein übernommener Code |
| `src/llama-context.cpp` | 301 | // ref: https://github.com/ggml-org/llama.cpp/discussions/7416 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `src/llama-context.cpp` | 408 | // ref: https://github.com/ggml-org/llama.cpp/pull/17046#discussion_r2503085732 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `src/llama-context.cpp` | 1964 | //       ref: https://github.com/ggml-org/llama.cpp/pull/12181#issuecomment-2730451223 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `src/llama-context.cpp` | 2747 | // copied from the backend for each output row. | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `src/llama-context.cpp` | 3209 | // the experts in the MoE cache are copied from device memory, the others are uploaded | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `src/llama-ext.h` | 73 | // Returns true if this tensor should be quantized (based on name, dims, params). | Text im Code, kein Herkunftsvermerk |
| `src/llama-grammar.cpp` | 263 | case LLAMA_GRETYPE_RULE_REF:       fprintf(file, "RULE_REF");       break; | Bezeichner im Code |
| `src/llama-grammar.cpp` | 275 | case LLAMA_GRETYPE_RULE_REF: | Bezeichner im Code |
| `src/llama-grammar.cpp` | 323 | case LLAMA_GRETYPE_RULE_REF: | Bezeichner im Code |
| `src/llama-grammar.cpp` | 904 | case LLAMA_GRETYPE_RULE_REF: { | Bezeichner im Code |
| `src/llama-graph.cpp` | 1737 | // ref: https://github.com/ggml-org/llama.cpp/pull/26223 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `src/llama-graph.cpp` | 2587 | //       ref: https://github.com/ggml-org/llama.cpp/pull/30656#issuecomment-6269597922 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `src/llama-graph.cpp` | 2645 | // value is correct). ref: https://github.com/ggml-org/llama.cpp/pull/14753 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `src/llama-graph.cpp` | 2827 | // select one of the 3 inputs, based on the batch contents | Text im Code, kein Herkunftsvermerk |
| `src/llama-graph.cpp` | 2828 | // ref: https://github.com/ggml-org/llama.cpp/pull/18550 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `src/llama-graph.cpp` | 2897 | // ref: https://github.com/ggml-org/llama.cpp/pull/18599 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `src/llama-graph.cpp` | 2954 | //       ref: https://github.com/ggml-org/llama.cpp/pull/14275#issuecomment-2987424471 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `src/llama-graph.h` | 89 | //       ref: https://github.com/ggml-org/llama.cpp/pull/11213#discussion_r1969892524 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `src/llama-graph.h` | 401 | // ref: https://github.com/ggml-org/llama.cpp/pull/19067 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `src/llama-graph.h` | 782 | //   these are used by the llama_context to extact the relevant data, based on the compute parameters | Text im Code, kein Herkunftsvermerk |
| `src/llama-hparams.h` | 415 | // ref: https://github.com/ggml-org/llama.cpp/pull/8141 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `src/llama-kv-cache-dsa-iswa.cpp` | 57 | LLAMA_LOG_WARN("%s: using full-size SWA cache (ref: %s)\n", | Bezeichner im Code |
| `src/llama-kv-cache-dsv4.cpp` | 1905 | //TODO: do not clear the kv-cache during 'seq_rm', ref: https://github.com/ggml-org/llama.cpp/pull/26490#discussion_r3798143663 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `src/llama-kv-cache-iswa.cpp` | 77 | LLAMA_LOG_WARN("%s: using full-size SWA cache (ref: %s)\n", | Bezeichner im Code |
| `src/llama-kv-cache.cpp` | 335 | // ref: https://github.com/ggml-org/llama.cpp/pull/21038#issuecomment-4141323088 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `src/llama-kv-cache.cpp` | 343 | // ref: https://github.com/ggml-org/llama.cpp/pull/21038#issuecomment-4146397570 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `src/llama-kv-cache.cpp` | 1214 | //       ref: https://github.com/ggml-org/llama.cpp/pull/13746#issuecomment-2916057092 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `src/llama-kv-cache.cpp` | 1782 | // ref:  https://github.com/ggml-org/llama.cpp/pull/18842 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `src/llama-kv-cache.cpp` | 2127 | // ref: https://github.com/ggml-org/llama.cpp/pull/13870 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `src/llama-kv-cache.h` | 213 | // store k_cur and v_cur in the cache based on the provided head location | Text im Code, kein Herkunftsvermerk |
| `src/llama-kv-cache.h` | 432 | // store k_cur and v_cur in the cache based on the provided head location | Text im Code, kein Herkunftsvermerk |
| `src/llama-memory-hybrid-idx.cpp` | 558 | // Derived from mem instead of being cached. | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `src/llama-memory-recurrent.h` | 91 | int32_t   src  = -1; // used to know where states should be copied from | Text im Code, kein Herkunftsvermerk |
| `src/llama-model-loader.cpp` | 646 | // ref: https://github.com/ggml-org/llama.cpp/pull/31185 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `src/llama-model-loader.cpp` | 812 | // determine file type based on the number of tensors for each quantization and print meta data | Text im Code, kein Herkunftsvermerk |
| `src/llama-model-saver.cpp` | 192 | // add_kv(LLM_KV_GENERAL_LICENSE,                   ???); | Bezeichner im Code |
| `src/llama-model.cpp` | 2924 | // choose long/short freq factors based on the context size | Text im Code, kein Herkunftsvermerk |
| `src/llama-moe-cache.cpp` | 374 | stats stats_copy;  // experts copied from the cache for large batches | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `src/llama-moe-cache.cpp` | 870 | LLAMA_LOG_INFO("llama_moe_cache: large batches: %zu experts copied from the cache, %.2f MiB\n", stats_copy.hits, stats_copy.bytes/1024.0/1024.0); | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `src/llama-quant.cpp` | 506 | // internal standard logic for selecting the target tensor type based on tensor category, ftype, and model arch | Text im Code, kein Herkunftsvermerk |
| `src/llama-quant.cpp` | 813 | // get more optimal quantization type based on the tensor shape, layer, etc. | Text im Code, kein Herkunftsvermerk |
| `src/llama-quant.cpp` | 832 | // if not manual - use the standard logic for choosing the quantization type based on the selected mixture | Text im Code, kein Herkunftsvermerk |
| `src/llama-sampler.cpp` | 1941 | // Sort tokens based on the shifted_scores and their corresponding indices | Text im Code, kein Herkunftsvermerk |
| `src/llama-sampler.cpp` | 3302 | // Ported from Koboldcpp, original PR: https://github.com/LostRuins/koboldcpp/pull/982 (Original author: pi6am) | aufgenommen: DRY-Sampler (Vermerk mit MIT-Freigabe) |
| `src/llama-sampler.cpp` | 3366 | // Ported from Koboldcpp, original PR: https://github.com/LostRuins/koboldcpp/pull/982 (Original author: pi6am) | aufgenommen: DRY-Sampler (Vermerk mit MIT-Freigabe) |
| `src/llama-sampler.cpp` | 3451 | // The code below is adapted from the public domain implementation by the same author here: | Methode (Z-Algorithmus, Vorlage public domain) |
| `src/llama-sampler.cpp` | 3535 | // Step 4: Apply logit penalties based on the maximum repeat length for relevant tokens. | Text im Code, kein Herkunftsvermerk |
| `src/llama-sampler.cpp` | 3721 | // ref: https://github.com/ggml-org/llama.cpp/pull/17927 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `src/llama-vocab.cpp` | 244 | // adapted from https://github.com/cmp-nct/ggllm.cpp [MIT License] | aufgenommen: ggllm.cpp (BPE) |
| `src/llama-vocab.cpp` | 523 | // Groups digits with leading 1-2 based on total length modulo 3 | Text im Code, kein Herkunftsvermerk |
| `src/llama-vocab.cpp` | 721 | // fix for gemma 4, ref: https://github.com/ggml-org/llama.cpp/pull/21343 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `src/llama-vocab.cpp` | 1055 | /* This implementation is based on SentencePiece optimized Viterbi algorithm for | Text im Code, kein Herkunftsvermerk |
| `src/llama-vocab.cpp` | 3008 | // ref: https://github.com/ggml-org/llama.cpp/pull/21500 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `src/llama-vocab.cpp` | 3063 | //       for now, we apply this workaround to find the tokens based on their text | Text im Code, kein Herkunftsvermerk |
| `src/llama-vocab.cpp` | 3251 | // this is currently determined based on the token text, which is obviously not ideal | Text im Code, kein Herkunftsvermerk |
| `src/llama-vocab.cpp` | 3252 | // ref: https://github.com/ggml-org/llama.cpp/issues/9606 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `src/llama-vocab.cpp` | 3655 | // ref: https://github.com/huggingface/tokenizers/blob/fdd26ba9a3f0c133427aab0423888cbde91362d7/tokenizers/src/tokenizer/mod.rs#L726 | Methode/Referenz (Spezifikation, Paper, Verhalten eines Modells), kein übernommener Code |
| `src/llama-vocab.cpp` | 4078 | // ref: https://github.com/ggml-org/llama.cpp/pull/7587#discussion_r1620983843 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `src/llama.cpp` | 262 | // ref: https://github.com/ggml-org/llama.cpp/pull/23897 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `src/llama.cpp` | 264 | // ref: https://github.com/ggml-org/llama.cpp/pull/23897#issuecomment-5264222997 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `src/models/clef.cpp` | 245 | // the backbone is copied from llama_model_qwen35::graph, without the memory module | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `src/models/clef.cpp` | 515 | // ref: JointSchemaHead in joint_schema_model.py of the model repo | Methode/Referenz (Spezifikation, Paper, Verhalten eines Modells), kein übernommener Code |
| `src/models/deepseek4.cpp` | 62 | // ref: get_window_topk_idxs_visible in the reference impl | Methode/Referenz (Spezifikation, Paper, Verhalten eines Modells), kein übernommener Code |
| `src/models/deepseek41.cpp` | 13 | // ref: deepseek-ai/DeepSeek-V4.1-Flash-1017 inference/model.py, engram.py | Methode/Referenz (Spezifikation, Paper, Verhalten eines Modells), kein übernommener Code |
| `src/models/dots3note.cpp` | 6 | // note: code adapted from deepseek32.cpp (DSA indexer + absorbed MLA) and step35.cpp (head-wise output gate) | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `src/models/dream.cpp` | 54 | //copied from qwen2 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `src/models/gemma-embedding.cpp` | 117 | // ref: https://github.com/google/gemma_pytorch/blob/014acb7ac4563a5f77c76d7ff98f31b568c16508/gemma/model.py#L315 | Methode/Referenz (Spezifikation, Paper, Verhalten eines Modells), kein übernommener Code |
| `src/models/gemma2.cpp` | 24 | // ref: https://github.com/google/gemma_pytorch/blob/014acb7ac4563a5f77c76d7ff98f31b568c16508/gemma/config.py#L173 | Methode/Referenz (Spezifikation, Paper, Verhalten eines Modells), kein übernommener Code |
| `src/models/gemma3.cpp` | 28 | // ref: https://github.com/google/gemma_pytorch/blob/014acb7ac4563a5f77c76d7ff98f31b568c16508/gemma/config.py#L289 | Methode/Referenz (Spezifikation, Paper, Verhalten eines Modells), kein übernommener Code |
| `src/models/gemma3.cpp` | 132 | // ref: https://github.com/google/gemma_pytorch/blob/014acb7ac4563a5f77c76d7ff98f31b568c16508/gemma/model.py#L315 | Methode/Referenz (Spezifikation, Paper, Verhalten eines Modells), kein übernommener Code |
| `src/models/gemma4.cpp` | 30 | // ref: use_bidirectional_attention == "vision" in HF config | Methode/Referenz (Spezifikation, Paper, Verhalten eines Modells), kein übernommener Code |
| `src/models/gemma4.cpp` | 167 | // ref: https://github.com/ggml-org/llama.cpp/pull/30160 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `src/models/gemma4.cpp` | 218 | //       ref: https://github.com/ggml-org/llama.cpp/pull/31356#discussion_r4455286628 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `src/models/glm4-moe.cpp` | 68 | // Check if this layer uses MoE or dense FFN based on n_layer_dense_lead | Text im Code, kein Herkunftsvermerk |
| `src/models/limite.cpp` | 5 | // ref: https://github.com/paradigma-inc/limite-violetto | Methode/Referenz (Spezifikation, Paper, Verhalten eines Modells), kein übernommener Code |
| `src/models/mistral3.cpp` | 58 | // optional ada rms norm (voxtral realtime), the hidden size is taken from the tensor itself | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `src/models/models.h` | 13 | // ref: https://github.com/ggml-org/llama.cpp/pull/28068 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `src/models/phi2.cpp` | 85 | // ref: https://github.com/ml-explore/mlx-examples/blob/08e862336ade809bc37d1035f94b359e7d1a5152/phi2/phi2.py#L64-L66 | Methode/Referenz (Spezifikation, Paper, Verhalten eines Modells), kein übernommener Code |
| `src/unicode.cpp` | 1116 | // AFMOE digit handling: splits digits with leading 1-2 based on total length modulo 3 | Text im Code, kein Herkunftsvermerk |
| `src/unicode.cpp` | 1159 | // Split based on total length modulo 3 | Text im Code, kein Herkunftsvermerk |
| `src/unicode.cpp` | 1534 | // ref: https://github.com/ggml-org/llama.cpp/pull/6920#issuecomment-2081479935 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `tools/mtmd/models/deepseek4v.cpp` | 16 | // ref: inference/vision.py and inference/image_processor.py in the HF repo | Methode/Referenz (Spezifikation, Paper, Verhalten eines Modells), kein übernommener Code |
| `tools/mtmd/models/deepseekocr.cpp` | 3 | // Implementation based on approach suggested by Acly | Text im Code, kein Herkunftsvermerk |
| `tools/mtmd/models/deepseekocr.cpp` | 26 | // Implementation based on approach suggested by Acly | Text im Code, kein Herkunftsvermerk |
| `tools/mtmd/models/deepseekocr2.cpp` | 24 | // query based on numbers of image tokens (in SAM output) | Text im Code, kein Herkunftsvermerk |
| `tools/mtmd/models/glm4v.cpp` | 84 | // ref: https://github.com/huggingface/transformers/blob/40dc11cd3eb4126652aa41ef8272525affd4a636/src/transformers/models/glm4v/modeling_glm4v.py#L116-L130 | Methode/Referenz (Spezifikation, Paper, Verhalten eines Modells), kein übernommener Code |
| `tools/mtmd/models/granite-speech.cpp` | 16 | // Calculate projector input dimension based on feature layers | Text im Code, kein Herkunftsvermerk |
| `tools/mtmd/models/granite4-vision.cpp` | 274 | // ref: https://github.com/huggingface/transformers/blob/v5.0.0/src/transformers/models/llava_next/modeling_llava_next.py#L266 | Methode/Referenz (Spezifikation, Paper, Verhalten eines Modells), kein übernommener Code |
| `tools/mtmd/models/internvl.cpp` | 16 | // ref: https://github.com/ggml-org/llama.cpp/pull/13443#issuecomment-2869786188 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `tools/mtmd/models/internvl.cpp` | 59 | // ref: https://huggingface.co/OpenGVLab/InternVL3-8B-Instruct/blob/a34d3e4e129a5856abfd6aa6de79776484caa14e/modeling_internvl_chat.py#L79 | Methode/Referenz (Spezifikation, Paper, Verhalten eines Modells), kein übernommener Code |
| `tools/mtmd/models/llama4.cpp` | 36 | // ref: https://github.com/huggingface/transformers/blob/40a493c7ed4f19f08eadb0639cf26d49bfa5e180/src/transformers/models/llama4/modeling_llama4.py#L1312 | Methode/Referenz (Spezifikation, Paper, Verhalten eines Modells), kein übernommener Code |
| `tools/mtmd/models/llama4.cpp` | 37 | // ref: https://github.com/Blaizzy/mlx-vlm/blob/a57156aa87b33cca6e5ee6cfc14dd4ef8f611be6/mlx_vlm/models/llama4/vision.py#L441 | Methode/Referenz (Spezifikation, Paper, Verhalten eines Modells), kein übernommener Code |
| `tools/mtmd/models/llama4.cpp` | 53 | // based on Llama4VisionPixelShuffleMLP | Text im Code, kein Herkunftsvermerk |
| `tools/mtmd/models/llama4.cpp` | 79 | // based on Llama4VisionMLP2 (always uses GELU activation, no bias) | Text im Code, kein Herkunftsvermerk |
| `tools/mtmd/models/llava.cpp` | 11 | // Calculate the deepest feature layer based on hparams and projector type | Text im Code, kein Herkunftsvermerk |
| `tools/mtmd/models/pixtral.cpp` | 28 | // ref: https://github.com/huggingface/transformers/blob/7a3e208892c06a5e278144eaf38c8599a42f53e7/src/transformers/models/mistral3/modeling_mistral3.py#L67 | Methode/Referenz (Spezifikation, Paper, Verhalten eines Modells), kein übernommener Code |
| `tools/mtmd/mtmd-audio.cpp` | 13 | // some of the code here is copied from whisper.cpp | aufgenommen: whisper.cpp |
| `tools/mtmd/mtmd-audio.cpp` | 338 | // ref: https://github.com/openai/whisper/blob/main/whisper/audio.py#L110-L157 | Methode/Referenz (Spezifikation, Paper, Verhalten eines Modells), kein übernommener Code |
| `tools/mtmd/mtmd-audio.cpp` | 1177 | void mtmd_audio_preprocessor_chatterbox_ref::initialize() { | Bezeichner im Code |
| `tools/mtmd/mtmd-audio.cpp` | 1233 | bool mtmd_audio_preprocessor_chatterbox_ref::process(const float *                 samples, | Bezeichner im Code |
| `tools/mtmd/mtmd-helper.cpp` | 308 | // RIFF ref: https://en.wikipedia.org/wiki/Resource_Interchange_File_Format | Methode/Referenz (Spezifikation, Paper, Verhalten eines Modells), kein übernommener Code |
| `tools/mtmd/mtmd-helper.cpp` | 309 | // WAV ref: https://www.mmsp.ece.mcgill.ca/Documents/AudioFormats/WAVE/WAVE.html | Methode/Referenz (Spezifikation, Paper, Verhalten eines Modells), kein übernommener Code |
| `tools/mtmd/mtmd-helper.cpp` | 432 | // WEBP ref: https://developers.google.com/speed/webp/docs/riff_container | Methode/Referenz (Spezifikation, Paper, Verhalten eines Modells), kein übernommener Code |
| `tools/mtmd/mtmd-helper.h` | 71 | //   - audio files will be auto-detected based on magic bytes | Text im Code, kein Herkunftsvermerk |
| `tools/mtmd/mtmd-image.cpp` | 202 | // Adapted from https://github.com/python-pillow/Pillow/blob/main/src/libImaging/Resample.c | aufgenommen: Pillow |
| `tools/mtmd/mtmd-image.cpp` | 1467 | // ref: grid_tokens() | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `tools/mtmd/mtmd-image.cpp` | 1476 | // ref: solve_resize_ratio() | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `tools/mtmd/mtmd-image.cpp` | 1510 | // ref: safe_resize() | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `tools/mtmd/mtmd-image.cpp` | 1523 | // ref: load_image() | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `tools/mtmd/mtmd-image.h` | 106 | * Selects the best resolution from a list of possible resolutions based on the original size. | Text im Code, kein Herkunftsvermerk |
| `tools/mtmd/mtmd-image.h` | 184 | // ref: inference/image_processor.py in the HF repo (DeepSeek-V4-Flash-Vision) | Methode/Referenz (Spezifikation, Paper, Verhalten eines Modells), kein übernommener Code |
| `tools/mtmd/mtmd-image.h` | 200 | // ref: inference/image_processor.py in the HF repo (DeepSeek-V4.1-Flash): plan_image_grid / load_image | Methode/Referenz (Spezifikation, Paper, Verhalten eines Modells), kein übernommener Code |
| `tools/mtmd/mtmd-image.h` | 248 | // ref: https://github.com/huggingface/transformers/blob/v5.1.0/src/transformers/models/lfm2_vl/image_processing_lfm2_vl_fast.py | Methode/Referenz (Spezifikation, Paper, Verhalten eines Modells), kein übernommener Code |
| `tools/mtmd/mtmd-image.h` | 278 | // ref: https://github.com/huggingface/transformers/blob/main/src/transformers/models/cohere2_vision/image_processing_cohere2_vision.py | Methode/Referenz (Spezifikation, Paper, Verhalten eines Modells), kein übernommener Code |
| `tools/mtmd/mtmd-image.h` | 311 | // ref: https://huggingface.co/stepfun-ai/Step3-VL-10B/blob/main/processing_step3.py | Methode/Referenz (Spezifikation, Paper, Verhalten eines Modells), kein übernommener Code |
| `tools/mtmd/mtmd-impl.h` | 815 | // MiniCPM-V 4.7: set on the overview entry, the decoder positions of all tiles are derived from it | Text im Code, kein Herkunftsvermerk |
| `tools/mtmd/mtmd-impl.h` | 910 | // ref: https://github.com/huggingface/transformers/blob/v5.0.0/src/transformers/models/llava_next/modeling_llava_next.py#L109 | Methode/Referenz (Spezifikation, Paper, Verhalten eines Modells), kein übernommener Code |
| `tools/mtmd/mtmd-impl.h` | 928 | // deepseek41v: [START] ([IMAGE]*n_llm_w [NEWLINE])*n_llm_h [END], ref: num_image_tokens() in image_processor.py | Methode/Referenz (Spezifikation, Paper, Verhalten eines Modells), kein übernommener Code |
| `tools/mtmd/mtmd-model.cpp` | 452 | // ref: https://huggingface.co/LiquidAI/LFM2.5-VL-1.6B/blob/main/processor_config.json | Methode/Referenz (Spezifikation, Paper, Verhalten eines Modells), kein übernommener Code |
| `tools/mtmd/mtmd-model.cpp` | 474 | // ref: https://huggingface.co/mistral-community/pixtral-12b/blob/main/preprocessor_config.json | Methode/Referenz (Spezifikation, Paper, Verhalten eines Modells), kein übernommener Code |
| `tools/mtmd/mtmd-model.cpp` | 596 | // ref: load_image in inference/image_processor.py (V4.1), PIL ImageOps.pad on gray 127 | Methode/Referenz (Spezifikation, Paper, Verhalten eines Modells), kein übernommener Code |
| `tools/mtmd/mtmd-model.cpp` | 670 | // ref: https://huggingface.co/Qwen/Qwen2.5-VL-7B-Instruct/blob/main/preprocessor_config.json | Methode/Referenz (Spezifikation, Paper, Verhalten eines Modells), kein übernommener Code |
| `tools/mtmd/mtmd-model.cpp` | 825 | // note: the step3vl preprocessor slices based on a fixed window grid, so it does not support custom min/max image tokens | Text im Code, kein Herkunftsvermerk |
| `tools/mtmd/mtmd-subcontext.cpp` | 237 | LOG_WRN("%s: ref: https://github.com/ggml-org/llama.cpp/pull/16837#issuecomment-3461676118\n", __func__); | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `tools/mtmd/mtmd-subcontext.cpp` | 1389 | // ref: build_image_block in inference/image_processor.py | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `tools/mtmd/mtmd.cpp` | 1030 | // images with its own tokens, so decide based on the text model vocab | Text im Code, kein Herkunftsvermerk |
| `tools/mtmd/mtmd.cpp` | 1303 | // get the subcontext based on chunk type | Text im Code, kein Herkunftsvermerk |
| `tools/mtmd/mtmd.cpp` | 1809 | LOG_ERR("%s: no image tokens produced by preprocessor (ref: https://github.com/ggml-org/llama.cpp/pull/24769)\n", __func__); | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `tools/mtmd/mtmd.cpp` | 2212 | // copied from common_tokenize | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `tools/mtmd/mtmd.h` | 212 | // these getters/setters are dedicated functions, so you can for example calculate the hash of the image based on mtmd_bitmap_get_data() | Text im Code, kein Herkunftsvermerk |
| `tools/server/server-common.cpp` | 1934 | // ref: https://arxiv.org/pdf/2409.12186 | Methode/Referenz (Spezifikation, Paper, Verhalten eines Modells), kein übernommener Code |
| `tools/server/server-common.h` | 790 | // ref: https://github.com/ggml-org/llama.cpp/issues/17862 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `tools/server/server-connect.cpp` | 17 | // ref: https://github.com/ggml-org/llama-connect/blob/master/src/protocol.rs | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `tools/server/server-context.cpp` | 3820 | // ref: https://github.com/ggml-org/llama.cpp/pull/24786 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `tools/server/server-context.cpp` | 3829 | // ref: https://github.com/ggml-org/llama.cpp/pull/16818#discussion_r2473269481 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `tools/server/server-context.cpp` | 4211 | // ref: https://github.com/ggml-org/llama.cpp/pull/24110 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `tools/server/server-context.cpp` | 4540 | // ref: https://github.com/ggml-org/llama.cpp/pull/20288 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `tools/server/server-context.cpp` | 4738 | // TODO: update slot state based on llama_memory_seq_pos_min() and llama_memory_seq_pos_max() | Text im Code, kein Herkunftsvermerk |
| `tools/server/server-context.cpp` | 4778 | //       ref: https://github.com/ggml-org/llama.cpp/pull/22728#issuecomment-4400925384 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `tools/server/server-context.cpp` | 5476 | // ref: https://github.com/ggml-org/llama.cpp/pull/16486#discussion_r2419657309 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `tools/server/server-context.cpp` | 6838 | // dispatch to the appropriate tokenizer based on the shape of the input | Text im Code, kein Herkunftsvermerk |
| `tools/server/server-http.cpp` | 177 | // Ref: https://docs.cloud.google.com/vertex-ai/docs/predictions/custom-container-requirements#aip-variables | Methode/Referenz (Spezifikation, Paper, Verhalten eines Modells), kein übernommener Code |
| `tools/server/server-http.cpp` | 643 | // ref: https://github.com/yhirose/cpp-httplib/pull/2368 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `tools/server/server-queue.h` | 106 | // ref: https://github.com/ggml-org/llama.cpp/pull/27041 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `tools/server/server-schema.cpp` | 243 | // Ref: https://github.com/oobabooga/text-generation-webui/blob/d1af7a41ade7bd3c3a463bfa640725edb818ebaf/extensions/openai/typing.py#L39 | Methode/Referenz (Spezifikation, Paper, Verhalten eines Modells), kein übernommener Code |
| `tools/server/server-schema.cpp` | 574 | // TODO @ngxson : change the default values based on model | Text im Code, kein Herkunftsvermerk |
| `tools/server/server-task.cpp` | 1015 | // Pre-compute state updates based on diffs (for next chunk) | Text im Code, kein Herkunftsvermerk |
| `tools/server/server-task.cpp` | 1371 | // use local copies of streaming state (copied from task_result_state in update()) | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `tools/server/server-task.h` | 494 | // ref: https://github.com/ggml-org/llama.cpp/pull/23884 | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `tools/server/server-task.h` | 508 | // Streaming state copied from task_result_state for this chunk | Verweis innerhalb von llama.cpp/ggml oder auf ein enthaltenes Teil, kein fremder Code |
| `vendor/cpp-httplib/httplib.cpp` | 5366 | // NOTE: The following Range check is based on '14.2. Range' in RFC 9110 | Text im Code, kein Herkunftsvermerk |
| `vendor/cpp-httplib/httplib.cpp` | 11678 | // New method for robust client setup (based on basic_manual_redirect.cpp | Text im Code, kein Herkunftsvermerk |
| `vendor/cpp-httplib/httplib.cpp` | 11749 | // Each new client should generate its own headers based on its target host | Text im Code, kein Herkunftsvermerk |
| `vendor/cpp-httplib/httplib.cpp` | 16201 | // Copied from the owning MbedTlsContext at creation, so a handshake only | Text im Code, kein Herkunftsvermerk |
| `vendor/cpp-httplib/httplib.h` | 4 | //  Copyright (c) 2026 Yuji Hirose. All rights reserved. | aufgenommen: cpp-httplib |
| `vendor/cpp-httplib/httplib.h` | 5 | //  MIT License | Text im Code, kein Herkunftsvermerk |
| `vendor/cpp-httplib/httplib.h` | 732 | // This is based on | Text im Code, kein Herkunftsvermerk |
| `vendor/hash/sha256/sha256.c` | 3 | This code is based on public domain code from Wei Dai's Crypto++ library. */ | aufgenommen: SHA-256 (mit Crypto++-Vermerk) |
| `vendor/hash/xxhash/xxhash.c` | 3 | * Copyright (C) 2012-2023 Yann Collet | nicht gelinkt: `nm` 0 × `XXH` |
| `vendor/hash/xxhash/xxhash.c` | 5 | * BSD 2-Clause License (https://www.opensource.org/licenses/bsd-license.php) | nicht gelinkt: `nm` 0 × `XXH` |
| `vendor/hash/xxhash/xxhash.c` | 11 | *    * Redistributions of source code must retain the above copyright | nicht gelinkt: `nm` 0 × `XXH` |
| `vendor/hash/xxhash/xxhash.c` | 14 | *      copyright notice, this list of conditions and the following disclaimer | nicht gelinkt: `nm` 0 × `XXH` |
| `vendor/hash/xxhash/xxhash.c` | 18 | * THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS | nicht gelinkt: `nm` 0 × `XXH` |
| `vendor/hash/xxhash/xxhash.c` | 21 | * A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT | nicht gelinkt: `nm` 0 × `XXH` |
| `vendor/hash/xxhash/xxhash.h` | 4 | * Copyright (C) 2012-2023 Yann Collet | nicht gelinkt: `nm` 0 × `XXH` |
| `vendor/hash/xxhash/xxhash.h` | 6 | * BSD 2-Clause License (https://www.opensource.org/licenses/bsd-license.php) | nicht gelinkt: `nm` 0 × `XXH` |
| `vendor/hash/xxhash/xxhash.h` | 12 | *    * Redistributions of source code must retain the above copyright | nicht gelinkt: `nm` 0 × `XXH` |
| `vendor/hash/xxhash/xxhash.h` | 15 | *      copyright notice, this list of conditions and the following disclaimer | nicht gelinkt: `nm` 0 × `XXH` |
| `vendor/hash/xxhash/xxhash.h` | 19 | * THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS | nicht gelinkt: `nm` 0 × `XXH` |
| `vendor/hash/xxhash/xxhash.h` | 22 | * A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT | nicht gelinkt: `nm` 0 × `XXH` |
| `vendor/hash/xxhash/xxhash.h` | 1158 | * This variant generates a custom secret on the fly based on default secret | nicht gelinkt: `nm` 0 × `XXH` |
| `vendor/hash/xxhash/xxhash.h` | 1199 | * It will generate a proper high entropy secret derived from the blob of bytes. | nicht gelinkt: `nm` 0 × `XXH` |
| `vendor/hash/xxhash/xxhash.h` | 1400 | * This variant generates a custom secret on the fly based on default secret | nicht gelinkt: `nm` 0 × `XXH` |
| `vendor/hash/xxhash/xxhash.h` | 1427 | * It will generate a proper high entropy secret derived from the blob of bytes. | nicht gelinkt: `nm` 0 × `XXH` |
| `vendor/hash/xxhash/xxhash.h` | 4230 | /* Adapted from https://github.com/google/highwayhash/blob/master/highwayhash/hh_vsx.h. */ | nicht gelinkt: `nm` 0 × `XXH` |
| `vendor/hash/xxhash/xxhash.h` | 4517 | * inspired by Pelle Evensen's rrmxmx | nicht gelinkt: `nm` 0 × `XXH` |
| `vendor/hash/xxhash/xxhash.h` | 4522 | /* this mix is inspired by Pelle Evensen's rrmxmx */ | nicht gelinkt: `nm` 0 × `XXH` |
| `vendor/hash/xxhash/xxhash.h` | 5960 | * Generate a custom key based on alteration of default XXH3_kSecret with the seed, | nicht gelinkt: `nm` 0 × `XXH` |
| `vendor/miniaudio/miniaudio.h` | 2 | Audio playback and capture library. Choice of public domain or MIT-0. See license statements at the end of this file. | Text im Code, kein Herkunftsvermerk |
| `vendor/miniaudio/miniaudio.h` | 395 | The start/stop time needs to be specified based on the absolute timer which is controlled by the | Text im Code, kein Herkunftsvermerk |
| `vendor/miniaudio/miniaudio.h` | 1175 | attenuated based on the listener's direction. When a sound is between the inner and outer cones, it | Text im Code, kein Herkunftsvermerk |
| `vendor/miniaudio/miniaudio.h` | 1354 | By default sounds will be spatialized based on the closest listener. If a sound should always be | Text im Code, kein Herkunftsvermerk |
| `vendor/miniaudio/miniaudio.h` | 2373 | only be done based on the global clock because the local clock will not be running while the node | Text im Code, kein Herkunftsvermerk |
| `vendor/miniaudio/miniaudio.h` | 2376 | advanced based on the output frame count. | Text im Code, kein Herkunftsvermerk |
| `vendor/miniaudio/miniaudio.h` | 2396 | The time is absolute and must be based on the global clock. An example is below: | Text im Code, kein Herkunftsvermerk |
| `vendor/miniaudio/miniaudio.h` | 2727 | formats. Use 'ma_pcm_convert()' to convert based on a 'ma_format' variable. Use | Text im Code, kein Herkunftsvermerk |
| `vendor/miniaudio/miniaudio.h` | 2809 | based on a mixing mode which is specified when initializing the 'ma_channel_converter_config' | Text im Code, kein Herkunftsvermerk |
| `vendor/miniaudio/miniaudio.h` | 2821 | The 'ma_channel_mix_mode_rectangle' mode uses spacial locality based on a rectangle to compute a | Text im Code, kein Herkunftsvermerk |
| `vendor/miniaudio/miniaudio.h` | 2839 | \| ma_standard_channel_map_rfc3551   \| RFC 3551. Based on AIFF.                                  \| | Text im Code, kein Herkunftsvermerk |
| `vendor/miniaudio/miniaudio.h` | 3570 | offset from each other based on the stride. To manage your sub-buffers you can use | Text im Code, kein Herkunftsvermerk |
| `vendor/miniaudio/miniaudio.h` | 4350 | ma_channel_mix_mode_rectangular = 0,   /* Simple averaging based on the plane(s) the channel is sitting on. */ | Text im Code, kein Herkunftsvermerk |
| `vendor/miniaudio/miniaudio.h` | 5536 | ma_channel_conversion_path_weights      /* Blended based on weights. */ | Text im Code, kein Herkunftsvermerk |
| `vendor/miniaudio/miniaudio.h` | 6100 | The size of the buffer is based on the capture side since that's what'll be written to the buffer. It is based on the capture period size | Text im Code, kein Herkunftsvermerk |
| `vendor/miniaudio/miniaudio.h` | 7237 | 4) Data is delivered to and from the device by the backend. This is always done based on the native format returned by the prior call | Text im Code, kein Herkunftsvermerk |
| `vendor/miniaudio/miniaudio.h` | 7264 | inspect both of these variables. If 'periodSizeInFrames' is set, it should take priority, otherwise it needs to be derived from the period | Text im Code, kein Herkunftsvermerk |
| `vendor/miniaudio/miniaudio.h` | 9609 | 'pDescriptor' object. Since buffer size calculations based on time depends on the sample rate, a | Text im Code, kein Herkunftsvermerk |
| `vendor/miniaudio/miniaudio.h` | 9628 | zero, miniaudio will fall back to a buffer size based on the performance profile. The profile | Text im Code, kein Herkunftsvermerk |
| `vendor/miniaudio/miniaudio.h` | 9718 | The returned backends are determined based on compile time settings, not the platform it's currently running on. For | Text im Code, kein Herkunftsvermerk |
| `vendor/miniaudio/miniaudio.h` | 10072 | Seeks to a PCM frame based on its absolute index. | Text im Code, kein Herkunftsvermerk |
| `vendor/miniaudio/miniaudio.h` | 10799 | MA_ATOMIC(8, ma_uint64) stateTimes[2];      /* Indexed by ma_node_state. Specifies the time based on the global clock that a node should be considered to be in the relevant state. */ | Text im Code, kein Herkunftsvermerk |
| `vendor/miniaudio/miniaudio.h` | 10836 | ma_uint32 processingSizeInFrames;   /* This is the preferred processing size for node processing callbacks unless overridden by a node itself. Can be 0 in which case it will be based on the frame coun | Text im Code, kein Herkunftsvermerk |
| `vendor/miniaudio/miniaudio.h` | 11184 | ma_engine* pEngine;                                 /* A pointer to the engine. Set based on the value from the config. */ | Text im Code, kein Herkunftsvermerk |
| `vendor/miniaudio/miniaudio.h` | 17539 | /* This is based on the calculation in ma_linear_resampler_get_expected_output_frame_count(). */ | Text im Code, kein Herkunftsvermerk |
| `vendor/miniaudio/miniaudio.h` | 19247 | /* The new counter is taken from the expected value. */ | Text im Code, kein Herkunftsvermerk |
| `vendor/miniaudio/miniaudio.h` | 19254 | Lock free queue implementation based on the paper by Michael and Scott: Nonblocking Algorithms and Preemption-Safe Locking on Multiprogrammed Shared Memory Multiprocessors | Methode (Algorithmus aus einem Paper) |
| `vendor/miniaudio/miniaudio.h` | 20389 | /* The frames processed this iteration for a duplex device will always be based on the capture side. Leave it unmodified. */ | Text im Code, kein Herkunftsvermerk |
| `vendor/miniaudio/miniaudio.h` | 23898 | Get the internal channel map based on the channel mask. There is a possibility that GetMixFormat() returns | Text im Code, kein Herkunftsvermerk |
| `vendor/miniaudio/miniaudio.h` | 26097 | /* The format is always an integer format and is based on the bits per sample. */ | Text im Code, kein Herkunftsvermerk |
| `vendor/miniaudio/miniaudio.h` | 26291 | /* Get the native channel map based on the channel mask. */ | Text im Code, kein Herkunftsvermerk |
| `vendor/miniaudio/miniaudio.h` | 26441 | /* Get the internal channel map based on the channel mask. */ | Text im Code, kein Herkunftsvermerk |
| `vendor/miniaudio/miniaudio.h` | 27673 | /* The format should be based on the device's actual format. */ | Text im Code, kein Herkunftsvermerk |
| `vendor/miniaudio/miniaudio.h` | 27711 | /* The format should be based on the device's actual format. */ | Text im Code, kein Herkunftsvermerk |
| `vendor/miniaudio/miniaudio.h` | 30408 | PulseAudio will immediately fire its write or read callback. This is *technically* correct (based on the wording in the documentation) | Text im Code, kein Herkunftsvermerk |
| `vendor/miniaudio/miniaudio.h` | 30420 | continuously fire the callback at regular intervals based on the size of the internal buffer. This will only ever be fired when the device | Text im Code, kein Herkunftsvermerk |
| `vendor/miniaudio/miniaudio.h` | 33956 | be updated to determine the mapping based on the tag. | Text im Code, kein Herkunftsvermerk |
| `vendor/miniaudio/miniaudio.h` | 35955 | /* The input/output buses need to be explicitly enabled and disabled. We set the flag based on the output unit first, then we just swap it for input. */ | Text im Code, kein Herkunftsvermerk |
| `vendor/miniaudio/miniaudio.h` | 42827 | /* We need a heap allocated cache. We want to size this based on the period size. */ | Text im Code, kein Herkunftsvermerk |
| `vendor/miniaudio/miniaudio.h` | 44246 | case, set the session category based on the device type. | Text im Code, kein Herkunftsvermerk |
| `vendor/miniaudio/miniaudio.h` | 44439 | For safety, make sure the length is based on the truncated output string rather than the | Text im Code, kein Herkunftsvermerk |
| `vendor/miniaudio/miniaudio.h` | 51669 | /* The cursor is somewhere inside the fading period. We can figure this out with a simple linear interpolation between volumeBeg and volumeEnd based on our cursor position. */ | Text im Code, kein Herkunftsvermerk |
| `vendor/miniaudio/miniaudio.h` | 51892 | Doppler Effect calculation taken from the OpenAL spec, with two main differences: | Methode (Formel aus der OpenAL-Spezifikation) |
| `vendor/miniaudio/miniaudio.h` | 52039 | /* Swap the forward direction if we're left handed (it was initialized based on right handed). */ | Text im Code, kein Herkunftsvermerk |
| `vendor/miniaudio/miniaudio.h` | 52420 | /* Swap the forward direction if we're left handed (it was initialized based on right handed). */ | Text im Code, kein Herkunftsvermerk |
| `vendor/miniaudio/miniaudio.h` | 52568 | might not have a world or any listeners, in which case we just spatializer based on the | Text im Code, kein Herkunftsvermerk |
| `vendor/miniaudio/miniaudio.h` | 52724 | the code below is not based on any specific algorithm. I'm just implementing this off the top of my head and | Text im Code, kein Herkunftsvermerk |
| `vendor/miniaudio/miniaudio.h` | 52734 | Calculate our per-channel gains. We do this based on the normalized relative position of the sound and it's | Text im Code, kein Herkunftsvermerk |
| `vendor/miniaudio/miniaudio.h` | 53200 | space. This allows calculations to work based on the sound being relative to the | Text im Code, kein Herkunftsvermerk |
| `vendor/miniaudio/miniaudio.h` | 53258 | So what's happening here? Basically we need to adjust the fractional component of the time advance based on the new rate. The old time advance will | Text im Code, kein Herkunftsvermerk |
| `vendor/miniaudio/miniaudio.h` | 53259 | be based on the old sample rate, but we are needing to adjust it to that it's based on the new sample rate. | Text im Code, kein Herkunftsvermerk |
| `vendor/miniaudio/miniaudio.h` | 53328 | /* Our timer was based on the old rate. We need to adjust it so that it's based on the new rate. */ | Text im Code, kein Herkunftsvermerk |
| `vendor/miniaudio/miniaudio.h` | 54711 | When building the shuffle table we just do a 1:1 mapping based on the first occurrence of a channel. If the | Text im Code, kein Herkunftsvermerk |
| `vendor/miniaudio/miniaudio.h` | 56361 | /* We have a channel converter and/or resampler so we'll need channel conversion based on the mid format. */ | Text im Code, kein Herkunftsvermerk |
| `vendor/miniaudio/miniaudio.h` | 59861 | assume they've set it based on some higher level knowledge of the structure of the sound bank. | Text im Code, kein Herkunftsvermerk |
| `vendor/miniaudio/miniaudio.h` | 62239 | ma_dr_wav_metadata_type_list_info_copyright         = 1 << 10, | Text im Code, kein Herkunftsvermerk (auch Bezeichner `ma_dr_wav_metadata_type_list_info_copyright`) |
| `vendor/miniaudio/miniaudio.h` | 62253 | \| ma_dr_wav_metadata_type_list_info_copyright | Text im Code, kein Herkunftsvermerk (auch Bezeichner `ma_dr_wav_metadata_type_list_info_copyright`) |
| `vendor/miniaudio/miniaudio.h` | 63656 | If an explicit format was not specified, try picking the closest match based on the internal | Text im Code, kein Herkunftsvermerk |
| `vendor/miniaudio/miniaudio.h` | 66521 | /* Getting here means we couldn't load a specific decoding backend based on the encoding format. */ | Text im Code, kein Herkunftsvermerk |
| `vendor/miniaudio/miniaudio.h` | 67349 | /* First try loading based on the file extension so we don't waste time opening and closing files. */ | Text im Code, kein Herkunftsvermerk |
| `vendor/miniaudio/miniaudio.h` | 67491 | /* First try loading based on the file extension so we don't waste time opening and closing files. */ | Text im Code, kein Herkunftsvermerk |
| `vendor/miniaudio/miniaudio.h` | 69314 | Pink noise generation based on Tonic (public domain) with modifications. https://github.com/TonicAudio/Tonic/blob/master/src/Tonic/Noise.h | aufgenommen: Tonic (`miniaudio-parts`) |
| `vendor/miniaudio/miniaudio.h` | 69582 | /* MurmurHash3. Based on code from https://github.com/PeterScott/murmur3/blob/master/murmur3.c (public domain). */ | aufgenommen: MurmurHash3 (`miniaudio-parts`) |
| `vendor/miniaudio/miniaudio.h` | 74684 | /* Bus counts are determined by the vtable, unless they're set to 'MA_NODE_BUS_COUNT_UNKNWON', in which case they're taken from the config. */ | Text im Code, kein Herkunftsvermerk |
| `vendor/miniaudio/miniaudio.h` | 74797 | /* The capacity of the cache is based on our callback processing size. */ | Text im Code, kein Herkunftsvermerk |
| `vendor/miniaudio/miniaudio.h` | 75384 | /* Trim based on the start offset. We need to silence the start of the buffer. */ | Text im Code, kein Herkunftsvermerk |
| `vendor/miniaudio/miniaudio.h` | 75396 | /* Trim based on the end offset. We don't need to silence the tail section because we'll just have a reduced value written to pFramesRead. */ | Text im Code, kein Herkunftsvermerk |
| `vendor/miniaudio/miniaudio.h` | 76992 | fading based on the output sample rate. | Text im Code, kein Herkunftsvermerk |
| `vendor/miniaudio/miniaudio.h` | 77576 | Spatialization comes next. We spatialize based on the node's output channel count. It's up the caller to | Text im Code, kein Herkunftsvermerk |
| `vendor/miniaudio/miniaudio.h` | 77789 | /* Not using a fixed sized processing callback. Need to estimate the processing size based on the backend. */ | Text im Code, kein Herkunftsvermerk |
| `vendor/miniaudio/miniaudio.h` | 81458 | } else if (ma_dr_wav__chunk_matches(allowedMetadataTypes, subchunkId, ma_dr_wav_metadata_type_list_info_copyright, "ICOP")) { | Text im Code, kein Herkunftsvermerk (auch Bezeichner `ma_dr_wav_metadata_type_list_info_copyright`) |
| `vendor/miniaudio/miniaudio.h` | 81459 | subchunkBytesRead = ma_dr_wav__metadata_process_info_text_chunk(pParser, subchunkDataSize,  ma_dr_wav_metadata_type_list_info_copyright); | Text im Code, kein Herkunftsvermerk (auch Bezeichner `ma_dr_wav_metadata_type_list_info_copyright`) |
| `vendor/miniaudio/miniaudio.h` | 82410 | case ma_dr_wav_metadata_type_list_info_copyright:    pID = "ICOP"; break; | Text im Code, kein Herkunftsvermerk (auch Bezeichner `ma_dr_wav_metadata_type_list_info_copyright`) |
| `vendor/miniaudio/miniaudio.h` | 96902 | This software is available as a choice of the following licenses. Choose | aufgenommen: miniaudio |
| `vendor/miniaudio/miniaudio.h` | 96906 | ALTERNATIVE 1 - Public Domain (www.unlicense.org) | aufgenommen: miniaudio |
| `vendor/miniaudio/miniaudio.h` | 96914 | In jurisdictions that recognize copyright laws, the author or authors of this | aufgenommen: miniaudio |
| `vendor/miniaudio/miniaudio.h` | 96915 | software dedicate any and all copyright interest in the software to the public | aufgenommen: miniaudio |
| `vendor/miniaudio/miniaudio.h` | 96919 | this software under copyright law. | aufgenommen: miniaudio |
| `vendor/miniaudio/miniaudio.h` | 96928 | For more information, please refer to <http://unlicense.org/> | aufgenommen: miniaudio |
| `vendor/miniaudio/miniaudio.h` | 96933 | Copyright 2026 David Reid | aufgenommen: miniaudio |
| `vendor/miniaudio/miniaudio.h` | 96938 | use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies | aufgenommen: miniaudio |
| `vendor/miniaudio/miniaudio.h` | 96945 | AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER | aufgenommen: miniaudio |
| `vendor/nlohmann/json.hpp` | 6 | // SPDX-FileCopyrightText: 2013 - 2025 Niels Lohmann <https://nlohmann.me> | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 7 | // SPDX-License-Identifier: MIT | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 40 | // SPDX-FileCopyrightText: 2013 - 2025 Niels Lohmann <https://nlohmann.me> | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 41 | // SPDX-License-Identifier: MIT | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 53 | // SPDX-FileCopyrightText: 2013 - 2025 Niels Lohmann <https://nlohmann.me> | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 54 | // SPDX-License-Identifier: MIT | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 166 | // SPDX-FileCopyrightText: 2013 - 2025 Niels Lohmann <https://nlohmann.me> | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 167 | // SPDX-License-Identifier: MIT | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 192 | // SPDX-FileCopyrightText: 2013 - 2025 Niels Lohmann <https://nlohmann.me> | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 193 | // SPDX-License-Identifier: MIT | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 212 | // SPDX-FileCopyrightText: 2013 - 2025 Niels Lohmann <https://nlohmann.me> | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 213 | // SPDX-License-Identifier: MIT | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 228 | // SPDX-FileCopyrightText: 2013 - 2025 Niels Lohmann <https://nlohmann.me> | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 229 | // SPDX-License-Identifier: MIT | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 240 | // SPDX-FileCopyrightText: 2013 - 2025 Niels Lohmann <https://nlohmann.me> | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 241 | // SPDX-License-Identifier: MIT | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 253 | // SPDX-FileCopyrightText: 2013 - 2025 Niels Lohmann <https://nlohmann.me> | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 254 | // SPDX-License-Identifier: MIT | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 340 | // SPDX-FileCopyrightText: 2013 - 2025 Niels Lohmann <https://nlohmann.me> | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 341 | // SPDX-FileCopyrightText: 2016 - 2021 Evan Nemerson <evan@nemerson.com> | aufgenommen: Hedley (`nlohmann-json-parts`) |
| `vendor/nlohmann/json.hpp` | 342 | // SPDX-License-Identifier: MIT | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 3081 | // SPDX-FileCopyrightText: 2013 - 2025 Niels Lohmann <https://nlohmann.me> | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 3082 | // SPDX-License-Identifier: MIT | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 3156 | // SPDX-FileCopyrightText: 2013 - 2025 Niels Lohmann <https://nlohmann.me> | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 3157 | // SPDX-License-Identifier: MIT | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 3198 | // SPDX-FileCopyrightText: 2013 - 2025 Niels Lohmann <https://nlohmann.me> | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 3199 | // SPDX-FileCopyrightText: 2018 The Abseil Authors | aufgenommen: Abseil (`nlohmann-json-parts`) |
| `vendor/nlohmann/json.hpp` | 3200 | // SPDX-License-Identifier: MIT | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 3233 | // The following code is taken from https://github.com/abseil/abseil-cpp/blob/10cb35e459f5ecca5b2ff107635da0bfa41011b4/absl/utility/utility.h | aufgenommen: Abseil (`nlohmann-json-parts`) |
| `vendor/nlohmann/json.hpp` | 3234 | // which is part of Google Abseil (https://github.com/abseil/abseil-cpp), licensed under the Apache License 2.0. | aufgenommen: Abseil (`nlohmann-json-parts`) |
| `vendor/nlohmann/json.hpp` | 3341 | // dispatch utility (taken from ranges-v3) | aufgenommen: range-v3 (`nlohmann-json-parts`) |
| `vendor/nlohmann/json.hpp` | 3345 | // taken from ranges-v3 | aufgenommen: range-v3 (`nlohmann-json-parts`) |
| `vendor/nlohmann/json.hpp` | 3372 | // SPDX-FileCopyrightText: 2013 - 2025 Niels Lohmann <https://nlohmann.me> | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 3373 | // SPDX-License-Identifier: MIT | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 3389 | // SPDX-FileCopyrightText: 2013 - 2025 Niels Lohmann <https://nlohmann.me> | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 3390 | // SPDX-License-Identifier: MIT | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 3457 | // SPDX-FileCopyrightText: 2013 - 2025 Niels Lohmann <https://nlohmann.me> | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 3458 | // SPDX-License-Identifier: MIT | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 3477 | // SPDX-FileCopyrightText: 2013 - 2025 Niels Lohmann <https://nlohmann.me> | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 3478 | // SPDX-License-Identifier: MIT | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 3501 | // SPDX-FileCopyrightText: 2013 - 2025 Niels Lohmann <https://nlohmann.me> | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 3502 | // SPDX-License-Identifier: MIT | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 3885 | // The following implementation of is_complete_type is taken from | aufgenommen: Xiang Fan (`nlohmann-json-parts`) |
| `vendor/nlohmann/json.hpp` | 4352 | // SPDX-FileCopyrightText: 2013 - 2025 Niels Lohmann <https://nlohmann.me> | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 4353 | // SPDX-License-Identifier: MIT | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 4772 | // SPDX-FileCopyrightText: 2013 - 2025 Niels Lohmann <https://nlohmann.me> | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 4773 | // SPDX-License-Identifier: MIT | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 4796 | // SPDX-FileCopyrightText: 2013 - 2025 Niels Lohmann <https://nlohmann.me> | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 4797 | // SPDX-License-Identifier: MIT | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 5379 | // SPDX-FileCopyrightText: 2013 - 2025 Niels Lohmann <https://nlohmann.me> | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 5380 | // SPDX-License-Identifier: MIT | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 5405 | // SPDX-FileCopyrightText: 2013 - 2025 Niels Lohmann <https://nlohmann.me> | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 5406 | // SPDX-License-Identifier: MIT | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 5429 | // SPDX-FileCopyrightText: 2013 - 2025 Niels Lohmann <https://nlohmann.me> | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 5430 | // SPDX-License-Identifier: MIT | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 6185 | // SPDX-FileCopyrightText: 2013 - 2025 Niels Lohmann <https://nlohmann.me> | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 6186 | // SPDX-License-Identifier: MIT | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 6297 | // SPDX-FileCopyrightText: 2013 - 2025 Niels Lohmann <https://nlohmann.me> | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 6298 | // SPDX-License-Identifier: MIT | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 6430 | // SPDX-FileCopyrightText: 2013 - 2025 Niels Lohmann <https://nlohmann.me> | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 6431 | // SPDX-License-Identifier: MIT | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 6459 | // SPDX-FileCopyrightText: 2013 - 2025 Niels Lohmann <https://nlohmann.me> | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 6460 | // SPDX-License-Identifier: MIT | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 7014 | // SPDX-FileCopyrightText: 2013 - 2025 Niels Lohmann <https://nlohmann.me> | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 7015 | // SPDX-License-Identifier: MIT | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 7033 | // SPDX-FileCopyrightText: 2013 - 2025 Niels Lohmann <https://nlohmann.me> | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 7034 | // SPDX-License-Identifier: MIT | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 9010 | // The start position will be set below based on the length of the string representation | Text im Code, kein Herkunftsvermerk |
| `vendor/nlohmann/json.hpp` | 9405 | // The start position will be set below based on the length of the string representation | Text im Code, kein Herkunftsvermerk |
| `vendor/nlohmann/json.hpp` | 9657 | // SPDX-FileCopyrightText: 2013 - 2025 Niels Lohmann <https://nlohmann.me> | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 9658 | // SPDX-License-Identifier: MIT | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 12865 | // SPDX-FileCopyrightText: 2013 - 2025 Niels Lohmann <https://nlohmann.me> | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 12866 | // SPDX-License-Identifier: MIT | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 13394 | // SPDX-FileCopyrightText: 2013 - 2025 Niels Lohmann <https://nlohmann.me> | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 13395 | // SPDX-License-Identifier: MIT | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 13407 | // SPDX-FileCopyrightText: 2013 - 2025 Niels Lohmann <https://nlohmann.me> | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 13408 | // SPDX-License-Identifier: MIT | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 13566 | // SPDX-FileCopyrightText: 2013 - 2025 Niels Lohmann <https://nlohmann.me> | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 13567 | // SPDX-License-Identifier: MIT | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 14337 | // SPDX-FileCopyrightText: 2013 - 2025 Niels Lohmann <https://nlohmann.me> | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 14338 | // SPDX-License-Identifier: MIT | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 14472 | // SPDX-FileCopyrightText: 2013 - 2025 Niels Lohmann <https://nlohmann.me> | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 14473 | // SPDX-License-Identifier: MIT | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 14514 | // SPDX-FileCopyrightText: 2013 - 2025 Niels Lohmann <https://nlohmann.me> | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 14515 | // SPDX-License-Identifier: MIT | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 15509 | // SPDX-FileCopyrightText: 2013 - 2025 Niels Lohmann <https://nlohmann.me> | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 15510 | // SPDX-License-Identifier: MIT | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 15603 | // SPDX-FileCopyrightText: 2013 - 2025 Niels Lohmann <https://nlohmann.me> | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 15604 | // SPDX-License-Identifier: MIT | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 15629 | // SPDX-FileCopyrightText: 2013 - 2025 Niels Lohmann <https://nlohmann.me> | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 15630 | // SPDX-License-Identifier: MIT | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 17609 | // SPDX-FileCopyrightText: 2008 - 2009 Björn Hoehrmann <bjoern@hoehrmann.de> | aufgenommen: Hoehrmann (`nlohmann-json-parts`) |
| `vendor/nlohmann/json.hpp` | 17610 | // SPDX-FileCopyrightText: 2013 - 2025 Niels Lohmann <https://nlohmann.me> | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 17611 | // SPDX-License-Identifier: MIT | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 17635 | // SPDX-FileCopyrightText: 2009 Florian Loitsch <https://florian.loitsch.com/> | aufgenommen: Grisu2, Loitsch (`nlohmann-json-parts`) |
| `vendor/nlohmann/json.hpp` | 17636 | // SPDX-FileCopyrightText: 2013 - 2025 Niels Lohmann <https://nlohmann.me> | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 17637 | // SPDX-License-Identifier: MIT | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 17663 | The code is distributed under the MIT license, Copyright (c) 2009 Florian Loitsch. | aufgenommen: Grisu2, Loitsch (`nlohmann-json-parts`) |
| `vendor/nlohmann/json.hpp` | 19739 | // Fast int2ascii implementation inspired by "Fastware" talk by Andrei Alexandrescu | Methode (Verfahren aus einem Vortrag, kein Code) |
| `vendor/nlohmann/json.hpp` | 19869 | @copyright Copyright (c) 2008-2009 Bjoern Hoehrmann <bjoern@hoehrmann.de> | aufgenommen: Hoehrmann (`nlohmann-json-parts`) |
| `vendor/nlohmann/json.hpp` | 19972 | // SPDX-FileCopyrightText: 2013 - 2025 Niels Lohmann <https://nlohmann.me> | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 19973 | // SPDX-License-Identifier: MIT | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 20520 | result["copyright"] = "(C) 2013-2025 Niels Lohmann"; | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 20583 | /// The data types to store a JSON value. These types are derived from | Text im Code, kein Herkunftsvermerk |
| `vendor/nlohmann/json.hpp` | 22030 | std::is_same<typename JsonRef::value_type, basic_json>>::value, int> = 0 > | Bezeichner im Code (JsonRef) |
| `vendor/nlohmann/json.hpp` | 26165 | // SPDX-FileCopyrightText: 2013 - 2025 Niels Lohmann <https://nlohmann.me> | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 26166 | // SPDX-License-Identifier: MIT | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 26211 | // SPDX-FileCopyrightText: 2013 - 2025 Niels Lohmann <https://nlohmann.me> | aufgenommen: nlohmann/json |
| `vendor/nlohmann/json.hpp` | 26212 | // SPDX-License-Identifier: MIT | aufgenommen: nlohmann/json |
| `vendor/sheredom/subprocess.h` | 14 | In jurisdictions that recognize copyright laws, the author or authors | aufgenommen: subprocess.h |
| `vendor/sheredom/subprocess.h` | 15 | of this software dedicate any and all copyright interest in the | aufgenommen: subprocess.h |
| `vendor/sheredom/subprocess.h` | 20 | software under copyright law. | aufgenommen: subprocess.h |
| `vendor/sheredom/subprocess.h` | 30 | For more information, please refer to <http://unlicense.org/> | aufgenommen: subprocess.h |
| `vendor/stb/stb_image.h` | 45 | LICENSE | aufgenommen: stb_image |
| `vendor/stb/stb_image.h` | 47 | See end of file for license information. | aufgenommen: stb_image |
| `vendor/stb/stb_image.h` | 267 | // On x86, SSE2 will automatically be used when available based on a run-time | Text im Code, kein Herkunftsvermerk |
| `vendor/stb/stb_image.h` | 1927 | //      - quality integer IDCT derived from IJG's 'slow' | aufgenommen: Independent JPEG Group (`ijg`) |
| `vendor/stb/stb_image.h` | 2429 | // derived from jidctint -- DCT_ISLOW | aufgenommen: Independent JPEG Group (`ijg`) |
| `vendor/stb/stb_image.h` | 3557 | // horizontal filter works the same based on shifted vers of current | Text im Code, kein Herkunftsvermerk |
| `vendor/stb/stb_image.h` | 3597 | // horizontal filter works the same based on shifted vers of current | Text im Code, kein Herkunftsvermerk |
| `vendor/stb/stb_image.h` | 7950 | This software is available under 2 licenses -- choose whichever you prefer. | aufgenommen: stb_image |
| `vendor/stb/stb_image.h` | 7952 | ALTERNATIVE A - MIT License | aufgenommen: stb_image |
| `vendor/stb/stb_image.h` | 7953 | Copyright (c) 2017 Sean Barrett | aufgenommen: stb_image |
| `vendor/stb/stb_image.h` | 7957 | use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies | aufgenommen: stb_image |
| `vendor/stb/stb_image.h` | 7960 | The above copyright notice and this permission notice shall be included in all | aufgenommen: stb_image |
| `vendor/stb/stb_image.h` | 7965 | AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER | aufgenommen: stb_image |
| `vendor/stb/stb_image.h` | 7970 | ALTERNATIVE B - Public Domain (www.unlicense.org) | aufgenommen: stb_image |
| `vendor/stb/stb_image.h` | 7975 | In jurisdictions that recognize copyright laws, the author or authors of this | aufgenommen: stb_image |
| `vendor/stb/stb_image.h` | 7976 | software dedicate any and all copyright interest in the software to the public | aufgenommen: stb_image |
| `vendor/stb/stb_image.h` | 7980 | this software under copyright law. | aufgenommen: stb_image |

</details>

### Offen und Hinweise

- **O22-mac:** nach ADR 0316 erfüllt (DMG 114,7 MB). Frühere Notiz: entpackt 317 MB statt 150 MB. Hebel: Fat-LTO (nicht versucht; Thin-LTO brachte nichts), `opt-level = "s"`, Funktionen von LanceDB/DataFusion abschalten, ONNX Runtime ohne CoreML. Entscheidung des Inhabers nötig (ADR 0253 gilt für Windows mit WebView2).
- Die Daten der Web-Ansicht liegen unter `~/Library/WebKit/dev.kerker.ragoxide` und `~/Library/Caches/dev.kerker.ragoxide` (F-O6-mac; Ordner nach dem Start vorhanden).
- Die Hinweise zum Entwurf des Release schneidet der Workflow aus dem Abschnitt „Installation unter macOS“ des `README.md` (seit der Nacharbeit nach der Prüfung).
- Lokal braucht das Skript pnpm 12; im Worktree löste `pnpm` auf 9.15.9 auf (mise), deshalb `mise exec pnpm@12.6.0 -- app/bundle/build-macos.sh`.
- `cargo-about` 0.9.3 lokal installiert (`cargo install cargo-about --locked --features cli`).

## Nacharbeit B14: Smoke-Test macOS (2026-12-26)

Branch `mac-smoke-b14` auf `main` 283cc46. Auftrag nach `docs/mac-release-plan.md`, B14: Skript und Umgebung für den Smoke-Test (F-O13-mac, ADR 0307), Probe Gatekeeper, Aktualisieren, Zurück, Entfernen, Netzmitschnitt. Mit Freigabe des Inhabers (über den Koordinator, 2026-12-26) hat der Bau die VM selbst eingerichtet und beide Läufe in Tart ausgeführt.

### Gebaut

| Datei | Inhalt |
|---|---|
| `smoke/macos/prepare-host.sh` | Freigabeordner: DMG als `old.dmg`, eine abgeleitete „neuere“ Fassung (`CFBundleShortVersionString` +0.0.1, ad hoc neu signiert, gleicher Bau) als `new.dmg` oder ein zweites echtes DMG (`--old-dmg`), Modellpaket `<id>/<pfad>` aus `--models` und `--release-assets` (Zuordnung über `asset` in `models.toml`, nur Dateien mit Größe und SHA-256 nach `models.toml`), `SHA256SUMS`, `MANIFEST.txt` |
| `smoke/macos/smoke-macos.sh` | Schritte `env`, `install`, `gatekeeper`, `start`, `programs`, `models`, `restart`, `update`, `downgrade`, `remove`, `net`; Protokoll `protocol.md` (PASS, FAIL, MANUELL, NICHT TESTBAR, INFO), `run.log`, Bildschirmfotos, Schnappschüsse der Daten, Netzmitschnitt; mit Person Fragen und Dialog-Wortlaut, ohne Person `--batch`; `--dry-run`; für Probeläufe `--apps` und `--home` statt `/Applications` und `$HOME`. Nur Werkzeuge eines frischen macOS (kein `lipo`, `otool`, Python) |
| `smoke/macos/run-in-tart.sh` | Lauf ohne Person: `tart clone` der Basis, `tart run --no-graphics` mit `--dir` (Freigabe schreibgeschützt, Ausgabe beschreibbar), Netz aus mit `--net-host`, Anmeldung per SSH (`admin`/`admin` der Images, `SSH_ASKPASS`, kein zusätzliches Werkzeug), Gatekeeper in der VM einschalten, Smoke-Test, `tart stop`, `tart delete` |
| `smoke/macos/README.md` | Schritte und Kriterien, Grenzen, Anleitung für die VM mit Tart (einmalig, je Lauf, mit Person, Download mit Safari für O31-mac, Benutzer mit Umlaut, Entfernen der Images) |
| `README.md` | Abschnitt „Smoke-Test macOS“, Stand |
| `.github/workflows/ci.yml` | Job „llama-server for macOS“: `zsh -n` für `smoke/macos/*.sh` und `scripts/*.sh` |

### Läufe

DMG frisch gebaut mit `app/bundle/build-macos.sh` (`mise exec pnpm@12.6.0 --`), `RagOxide_0.1.0_aarch64.dmg`, 114.661.798 Byte, SHA-256 `a04771b9…f1c72e`. Modellquelle `~/ragoxide-mess/release-models-1` (die zwei Dateien des Release `models-1`) und `~/ragoxide-mess/app-models`: 4 von 28 Dateien aus `models.toml` mit passender Prüfsumme (EmbeddingGemma vollständig, vom Reranker nur `model_int8.onnx`); Parser- und Antwortmodelle fehlen, die Grundausstattung ist damit nicht vollständig.

| Lauf | Umgebung | Ergebnis |
|---|---|---|
| lokal, Probe | macOS 27.2.1 (M6), `--apps`/`--home` im Scratchpad, `--batch --no-shots`, ohne `gatekeeper` | 22 PASS, 0 FAIL, 8 MANUELL, 2 NICHT TESTBAR; `net` mit 20 s Leerlauf: keine Sockets der App |
| VM ohne Netz | Tart, `macos-tahoe-vanilla` (macOS 26.6.2, 25G83), 8 GB, `--net-host`, `--simulate-quarantine` | 26 PASS, 0 FAIL, 8 MANUELL, 3 NICHT TESTBAR (`vm-offline/run/protocol.md`, Auszug unten) |
| VM mit Netz | wie oben mit NAT, `env,install,gatekeeper,net`, 600 s Leerlauf | 11 PASS, 0 FAIL, 1 NICHT TESTBAR (Öffnen nach README); im Mitschnitt über Start, 20 s Einrichtung ohne Bedienung, 600 s Leerlauf und Beenden kein Socket eines Prozesses der App und keine Verbindung der WKWebView nach außen |

VM ohne Netz, wichtigste Zeilen: Netz abgeschaltet (huggingface.co, github.com nicht erreichbar); DMG-Inhalt, `arm64` für alle vier Programme, `codesign --verify --deep --strict` und `Signature=adhoc`; Quarantäne vom DMG auf die App übertragen; Gatekeeper eingeschaltet, `spctl --assess`: „rejected“, `syspolicy_check distribution`: „Adhoc Signed App“ (Warnung) und „Notary Ticket Missing“ (fatal); erster Start blockiert (Prozess wartet aus App Translocation vor dem Start); Start als normaler Benutzer bereit nach 2,6 s; `llama-server --version` (build 12359, commit b1b770d90), `kb-parse-worker` und `kb-llm-watchdog` starten (H20: auf macOS 26 kein Problem mit `librdma`); Modelldateien mit SHA-256 im Datenordner; Neustart ohne Startfehler, Daten gleich; Aktualisieren 0.1.0 → 0.1.1, Daten erhalten (Modelle mit SHA-256, Zeilen je Tabelle, Index); Zurück: `start failed: DatabaseNewer`, Datenordner ohne `logs/` bitgleich, danach weiter mit 0.1.1; Entfernen: App im Papierkorb, kein Prozess, Daten unverändert, `~/Library/WebKit/dev.kerker.ragoxide` und `~/Library/Caches/dev.kerker.ragoxide` bleiben (wie im Handbuch).

### Befunde aus der VM

- **Gatekeeper ist in den Images aus:** `spctl --status` „assessments disabled“, `spctl --assess` „accepted; override=security disabled“. Ohne Einschalten (`sudo spctl --global-enable` in der VM) gilt keine Probe; `run-in-tart.sh` schaltet es ein, das Protokoll prüft `spctl --status`.
- **Gesperrter Pfad nach blockiertem Start:** Nach dem blockierten ersten Start einer App mit Kennzeichen bleibt jeder Start eines Programms unter `/Applications/RagOxide.app` in `dyld_start` hängen (gesehen mit `sample`), auch nach `xattr -dr` und auch für eine frische Kopie am selben Ort; eine Kopie an anderem Ort startet. Erst ein Neustart von `syspolicyd` (Root) löst das; mit einer Person beendet die Antwort auf den Dialog es. Ohne Fenster ersetzt das Skript die App deshalb durch eine Kopie ohne Kennzeichen und startet `syspolicyd` neu (in der VM per `sudoers`-Eintrag nur für diesen Befehl). Für das Handbuch bedeutsam: Wer die Warnung nur wegklickt und die App ersetzt, sieht beim nächsten Start dieselbe Sperre.
- **Programme beenden sich ohne offene stdin:** `kb-parse-worker` und `kb-llm-watchdog` enden mit Code 3, wenn stdin geschlossen ist (Wächter nach ADR 0303); die Probe hält stdin offen.
- **Vanilla-Images ohne Gast-Agent:** `tart exec` geht nicht, Steuerung per SSH.
- **Tart:** Die Formel ist von `cirruslabs/cli` nach `openai/tools` umgezogen; Homebrew verlangt Vertrauen in den Tap (`brew trust --formula openai/tools/tart`, `…/softnet`).

### Kriterien-Stand (B14, Bewertung durch die Prüfung)

| Kriterium | Stand |
|---|---|
| F-O13-mac | Umgebung und Skript vorhanden, je Lauf frischer Klon, Netz abschaltbar und im Lauf geprüft, Nachweise ohne Pfade des Rechners im Repo. Lauf mit Fenster und Person steht aus |
| O21-mac | in der VM: DMG einhängen, App nach `/Applications` (`ditto`, nicht per Finder gezogen), Start als normaler Benutzer ohne Admin-Abfrage. Hineinziehen im Finder und der Weg nach dem Hinweis von Gatekeeper brauchen eine Person |
| O25-mac (Start in der Umgebung) | alle drei Programme starten in der VM (macOS 26). Start auf macOS 14 offen (Image `macos-sonoma-vanilla` nicht gezogen) |
| O26-mac | Ersetzen und Daten erhalten belegt, mit abgeleiteter Fassung; Verhalten bei laufender App (Finder) braucht eine Person |
| O27-mac | Meldung im Protokoll (`DatabaseNewer`), Datenbank unverändert, mit nachgestellter neuerer Datenbank (`user_version` 999). Wortlaut des Dialogs und Ausgangscode 13 brauchen eine Person; Index [Stufe 2] NICHT TESTBAR |
| O28-mac | belegt: Papierkorb entfernt das Programm, Daten bleiben |
| O31-mac | `spctl --assess` und `syspolicy_check` mit Quarantäne, erster Start blockiert. Nicht gültig im Sinn von F-O13-mac: Kennzeichen nachgestellt, kein Download mit Browser aus dem Artefakt der CI; Wortlaut der Meldung, „Dennoch öffnen“ und der Start ohne Rückfrage danach brauchen eine Person (NICHT TESTBAR ohne Fenster) |
| O35-mac | Mitschnitt über Start, Leerlauf 600 s und Beenden in der VM mit Netz: keine Verbindung der App und der WKWebView. Einrichtung nur 20 s ohne Bedienung; Download-Abschnitt (Hugging Face, GitHub) NICHT TESTBAR bis `models-1`; DNS über `mDNSResponder` ist nicht zugeordnet; `lsof` je Sekunde sieht kurze Verbindungen unter einer Sekunde nicht ([Stufe 2]: Einlesen und Frage offen) |
| O38-mac (vor „Grundausstattung“) | Installation, Start, Beenden und wieder öffnen, Papierkorb belegt; Einrichtung sichtbar, Bibliothek und Einstellungen bedienbar und die Bildschirmfotos brauchen eine Person. Benutzer mit Umlaut und Leerzeichen offen |
| O38-mac (ab „Grundausstattung“) | Modellordner vorbefüllt und geprüft; Offline-Paket über die Einrichtung NICHT TESTBAR bis `models-1`; Einlesen, Frage, Zitat [Stufe 2] mit Person und vollständigen Modellen |
| O46-mac | Teil „O21-mac und O38-mac vor Grundausstattung in der Umgebung“ ohne Person belegt, Sichtprüfung und O31-mac mit Browser-Download offen |

### Nur mit Person oder später

Lauf mit Fenster (`tart run` ohne `--no-graphics`, Anleitung in `smoke/macos/README.md`): Gatekeeper-Dialoge im Wortlaut und „Dennoch öffnen“, Bildschirmfotos, Einrichtung, Bibliothek, Einstellungen, Hineinziehen im Finder bei laufender App, Wortlaut der Meldung beim Zurückgehen. O31-mac mit einem in der VM per Safari aus dem CI-Artefakt geladenen DMG. macOS 14 (`macos-sonoma-vanilla`). Benutzer mit Umlaut und Leerzeichen. Grundausstattung über das Offline-Paket und Download nach `models-1`.

### Prüfläufe B14

| Prüfung | Ergebnis |
|---|---|
| `zsh -n` aller drei Skripte | grün; `shellcheck` nicht vorhanden und für zsh nicht geeignet |
| `prepare-host.sh` mit B12- und neuem DMG | Freigabe vollständig, abgeleitete Fassung verifiziert (`codesign --verify --deep --strict`, `hdiutil verify`) |
| `smoke-macos.sh --dry-run` | Plan ohne Änderung |
| lokale Probe und zwei VM-Läufe | siehe „Läufe“ |
| gefundene und behobene Fehler der Skripte | `path` als Variable überschrieb `PATH` (zsh), `$share:ro` als Modifikator `:r`, `local a=$1 b=${a…}` unter `set -u`, `int()` ohne `zsh/mathfunc`, `print "-…"` als Option, Prozess aus App Translocation nicht gefunden, Programme ohne Zeitgrenze hingen am gesperrten Pfad |

Aufgeräumt: VM-Klone gelöscht (`tart list` zeigt nur `ragoxide-base`). Bleibt: Basis `ragoxide-base` (28 GB) und der Image-Cache, laut `du` zusammen 52 GB unter `~/.tart` (entfernen: `tart delete ragoxide-base` und `tart prune --entries=caches`); Tart bleibt installiert.

### Nacharbeit nach der Prüfung (B14 FAIL, `docs/pruefung/mac-smoke-b14.md` 8f252b1)

| Punkt | Stand | Nachweis |
|---|---|---|
| FAIL: `prepare-host.sh` lässt `$TMPDIR/ragoxide-prepare.*` (rund 293 MB) liegen | behoben | Der EXIT-Trap ist eine Funktion mit `no_err_exit`, `hdiutil detach … \|\| true` je Einhängepunkt, danach immer `rm -rf`; ebenso in `smoke-macos.sh` und `run-in-tart.sh`. Neuer Test `smoke/macos/test-prepare-host.sh` (kleine ad hoc signierte App im DMG, Lauf mit Erfolg und Lauf mit Fehler nach dem Anlegen des Arbeitsordners, je `TMPDIR` danach leer, kein Image eingehängt): vor der Behebung 2 FAIL („TMPDIR nach dem Lauf leer“, „… nach dem Fehler leer“), danach alle grün; läuft in der CI (Job „llama-server for macOS“) |
| Reste des Baus | gelöscht | drei `ragoxide-prepare.*` (je 293 MB), `ragoxide-smoke.LwakXC`, `ragoxide-askpass.vUsq7O`; nach den neuen Läufen kein `ragoxide-*` des Skripts in `TMPDIR` |
| Hinweis 3: „Erster Start blockiert“ | umgesetzt | PASS nur, wenn ein Prozess der App vor dem Start wartet (von Gatekeeper gehalten), sonst FAIL „die App startet nicht“; ohne Person dazu „Gegenstück: Start ohne Kennzeichen“ (PASS nur, wenn dieselbe App ohne Quarantäne startet) |
| Hinweis 4: Einrichtung im Netzschritt, Bildschirmfotos | umgesetzt | eigene Zeilen: „Einrichtung im Netzmitschnitt“ NICHT TESTBAR, „Bildschirmfoto <name>“ MANUELL |
| Hinweis 5: Meldung von `codesign` im FAIL | umgesetzt | FAIL „Signatur“ nennt die ersten Zeilen von `codesign --verify` |
| Lokaler Probelauf beendet fremde RagOxide | abgesichert | Mit `--home` zählen nur Prozesse der Kopie unter `--apps` (Beenden per PID über `NSRunningApplication`, `kill_held` nur unter diesem Pfad); läuft schon eine RagOxide, bricht das Skript ab (gemeinsamer Socket der Einzelinstanz); Warnung in `smoke/macos/README.md` |
| Beobachtet beim lokalen Lauf | abgefangen | Ein `open` direkt nach dem Ende erreichte einmal nichts (kein Start in 60 s); `stop_app` wartet nun 1 s nach dem Ende, `start_ready` öffnet nach 15 s ohne Start einmal erneut |

Läufe nach der Nacharbeit: lokal (`--apps`/`--home`, ohne `gatekeeper`) 22 PASS, 0 FAIL, 8 MANUELL, 2 NICHT TESTBAR; VM ohne Netz 27 PASS, 0 FAIL, 14 MANUELL (davon 6 Bildschirmfotos), 3 NICHT TESTBAR; VM mit Netz (Leerlauf 120 s; 600 s gilt aus dem ersten Lauf) 12 PASS, 0 FAIL, 1 MANUELL, 2 NICHT TESTBAR (neu: Einrichtung NICHT TESTBAR, Gegenstück PASS), keine Verbindung der App oder der WKWebView. Klone gelöscht, `TMPDIR` ohne Reste.

## Vorschläge für docs/todo.md (nicht committet)

- F-O9-mac in der Abnahme berichtigen: Unter macOS kommt die Aufforderung zum Beenden als `RunEvent::Exit` ohne `ExitRequested` an.
- Sichtprüfung durch den Inhaber oder die Prüfung: ⌘C/⌘V/⌘X/⌘A/⌘Z in Eingabefeld und markierter Antwort, ⌘Q und Schließen des letzten Fensters per Klick, Fenster nach zweitem Start vorn, einmal echtes Abmelden (O17-mac).
- Startdialog und Ausgangscode (F-O5-mac, O10) in der gebauten App: Skript mit präpariertem Datenordner, Dialog per Hand bestätigen.
- Socket der Einzelinstanz in `/tmp` (mehrere Benutzer, siehe Entscheidungen); bei Bedarf im Plugin bzw. mit eigenem Ort (vgl. M3).
- Lokal: Die Tauri-CLI setzt `MACOSX_DEPLOYMENT_TARGET=10.13`; wer abwechselnd `cargo test` und `pnpm tauri build` laufen lässt, übersetzt sonst jedes Mal LanceDB neu (im Debug-Bau über eine Stunde). Hängt mit M7 (Mindestversion) zusammen.

### Prüfläufe B13

| Prüfung | Ergebnis |
|---|---|
| `cargo fmt --all --check` | grün |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | grün |
| `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings` | grün |
| `cargo clippy -p ragoxide-app --all-targets [--features mock-backend] -- -D warnings` | beide grün |
| `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked` | grün |
| `cargo test --workspace --locked` mit Ersatzserver und Worker | 1062 bestanden, 0 fehlgeschlagen, 4 ignoriert; kein Flake, keine Wiederholung nötig |
| `cargo test -p ragoxide-app --features mock-backend` | 67 bestanden |
| neue Tests | `tests/menu.rs` (2), `the_end_releases_the_answer_model_and_its_server`, `the_end_waits_on_the_runtime_from_a_thread_outside_it` |
| Gegenproben | Antwortmodell beim Beenden festgehalten (`mem::forget` eines Klons in `Wired::shutdown`) → `the_end_releases…` rot; Timer außerhalb der Laufzeit (alte Form) → `the_end_waits…` rot mit „there is no reactor running“; gebaute App vor der Behebung: `panic at app/src/lib.rs:216`, Socket blieb liegen |
| `ui/`: eslint, prettier, svelte-check, vitest | grün; svelte-check 530 Dateien ohne Fehler und Warnungen, vitest 26 Dateien, 465 Tests (`ui/` unverändert) |
| gebaute App | `scripts/check-lifecycle-macos.sh`, drei Läufe, Ergebnis oben |

CI (Windows): Lauf 51277163736 (810ca10) rot in Clippy: `menu::Shown` wird unter Windows nie gelesen (`dead_code`); behoben in 2bc8ba5 (Prüfung „schon gezeigt“ im gemeinsamen Teil). Lauf 51278972499 (2bc8ba5): Clippy grün, UI-Job grün; im Check-Job war `kb-llm --test lifecycle`, `the_old_server_ends_before_the_new_one_starts` rot („the watcher saw every server“, 0 statt 10), bekannt als V7 in `docs/todo.md`, `kb-llm` nicht berührt; Wiederholung mit `gh run rerun --failed`: beide Jobs grün.

## Vorschläge für docs/todo.md

Nicht committet (Punkt 7):

- Paket O, Eintrag vom 2026-12-22: „Anträge aus dem Bericht: `kb-parse` ohne docling.rs“ ist mit ADR 0312 und der Nacharbeit erledigt; ADR 0312 wartet auf die Bestätigung des Inhabers.
- Neuer Flake (Prüfung H6): `kb-models`, `construction::files_are_loaded_once_when_built` scheiterte einmal im vollen Lauf (gekürzter Pfad `tiny-embedd/…`).
- Hinweis an D: Die Datei `<Teil-Datei> sha256` neben einer Teil-Datei ist 7 Zeichen länger als die Teil-Datei, `check_paths` prüft sie nicht.
- Abnahme O10: Das Protokoll unter `logs/` ist bei „keine geänderte Datei“ ausgenommen (Prüfung H7).
- Phase Windows: größte Länge des Datenordners für den Index (LanceDB) unter Windows ermitteln; dort bricht der Index vor der Grenze der Modellverwaltung (O40).
- Neuer Flake in der CI (Windows): `kb-parse --test process`, `a67_one_pdf_or_image_call_at_a_time_in_the_order_they_come` (Reihenfolge c vor b bei 150 ms Abstand unter Last); lokal dreimal grün, Logik von A nicht berührt.

## Was gebaut wurde

| Datei | Inhalt |
|---|---|
| `Cargo.toml` | Feature `mock-backend` (einziger Weg zu `kb-core/mock`), echte Crates, neue Abhängigkeiten |
| `src/wiring.rs` | `wire`: Verdrahtung F-O2 ohne Tauri-Typen, Nahtstellen `Components`, Neuaufbau des Index bei `EmbeddingMismatch`, Threads F-O8 |
| `src/lazy.rs` | `LazyModels`: Laden bei erster Nutzung, Entladen im Leerlauf, `OnnxLoader` |
| `src/slot.rs` | `BackendSlot`: Befehle warten auf die Verdrahtung |
| `src/start_error.rs` | Fehlerarten beim Start, Texte, Ausgangscodes |
| `src/paths.rs` | Datenordner und Programme |
| `src/log.rs` | Protokoll nach ADR 0247 |
| `src/backend.rs` | `Backend::shutdown`, keine neuen Operationen nach dem Ende |
| `src/commands.rs` | Befehle über `BackendSlot`; Kommentar zu `offline_package_levels` (O06) |
| `src/lib.rs` | Start im Hintergrund, Dialog bei Startfehler, Einzelinstanz, Anbieter für rustls, Beenden |
| `tests/wiring.rs`, `tests/lazy.rs`, `tests/shutdown.rs`, `tests/tls_provider*.rs`, `tests/version.rs`, `tests/common/` | neue Tests |

## Änderungen außerhalb von app/ (O01)

- `Cargo.lock`: neue Kanten von `ragoxide-app` (darunter `kb-rag` nach dem Merge) und das neue Paket `tauri-plugin-single-instance` 2.5.5; sonst nur, was der Merge von `main` mitbringt.
- `.github/workflows/ci.yml` zusätzlich: `protoc` im UI-Job, weil der Schritt „app with embedded interface“ die App jetzt samt Index baut (erster CI-Lauf 51029745155 scheiterte dort).
- `kb-parse/` (ADR 0312, Freigabe durch den Koordinator): Feature `docling` (Standard an) in `Cargo.toml`, dazu `optional` an docling.rs und den nur von der Umwandlung genutzten Crates, `required-features` an den beiden Programmen und den vier Testprogrammen; `#[cfg(feature = "docling")]` in `src/convert/mod.rs` und `src/worker.rs`; ein Absatz im README. Kein Testcode geändert.
- `.github/workflows/ci.yml`: Clippy für `app` ohne Feature, Prüfung „kein `kb-core/mock` im echten Bau“ (`cargo tree`), Bau von `kb-llm-fake-server` und Variable `RAGOXIDE_TEST_FAKE_LLAMA_SERVER` für `cargo test`, Test von `app` mit `mock-backend`.
- `ui/api/bindings.ts` (ADR 0250 c): neu erzeugt nach dem geänderten Kommentar (O06), zwei Zeilen.
- `ui/api/index.ts` und `ui/vite.config.ts` (ADR 0250 b): Konstante `__RAGOXIDE_MOCK_BACKEND__`; im Bundle der Tauri-CLI (`TAURI_ENV_PLATFORM`) fehlt das Mock-Backend, Mock-Module gelten als frei von Nebenwirkungen. Gemessen: `index-*.js` 428,77 kB (gzip 131,85) mit Mock, 370,83 kB (gzip 114,65) ohne; die Fixture-Texte (`Jedes Gerät wird mindestens …`) fehlen im Bundle ohne Mock. Erster Ansatz (ohne Mock bei jedem `vite build`) brach `viewer/e2e/bundle.spec.ts`, der das gebaute Bundle mit Mock im Browser prüft; daher die Bedingung über die Tauri-CLI. Konflikt mit M in `vite.config.ts` möglich (W13 in der Abnahme von M).

## Abhängigkeiten (O03)

| Crate | Version | Zweck | Lizenz |
|---|---|---|---|
| `tauri-plugin-single-instance` | =2.5.5 | Einzelinstanz (ADR 0246) | Apache-2.0 OR MIT |
| `tokio` | =1.54.1 | Laden, Entladen, Warten | MIT |
| `rustls` | =0.23.46, Feature `aws_lc_rs` | Anbieter beim Start | Apache-2.0 OR ISC OR MIT |
| `sys-locale` | =0.3.2 | Sprache des Systems für den Startdialog (Nacharbeit 1) | MIT OR Apache-2.0 |
| `objc2-foundation` (nur macOS) | =0.3.2, Features `std`, `block2`, `NSProcessInfo`, `NSString` | Aktivität gegen App Nap (Befund B1) | MIT |
| `block2` (nur macOS) | =0.6.2 | Block für `performActivityWithOptions` (Befund B1) | MIT |
| `tempfile` (dev) | =3.27.0 | Testordner | Apache-2.0 OR MIT |
| `sha2` (dev) | 0.10.9 | Prüfsummen im Testmanifest | Apache-2.0 OR MIT |

Dazu die Workspace-Crates `kb-chunk`, `kb-hub`, `kb-index`, `kb-ingest`, `kb-llm`, `kb-models`, `kb-parse`, `kb-store`. `cargo deny check`: advisories, bans, licenses, sources ok; `deny.toml` unverändert. `rustls` in der App mit den Features `aws_lc_rs`, `aws-lc-rs`, `ring`, `std`, `tls12` (vereinigt über `kb-index` und `kb-hub`).

## Prüfläufe (lokal, macOS)

| Prüfung | Ergebnis |
|---|---|
| `cargo fmt --all --check` | grün |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | grün |
| `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings` | grün (enthält `mock-backend`) |
| `cargo clippy -p ragoxide-app --all-targets [--features mock-backend] -- -D warnings` | beide grün |
| `cargo test --workspace --locked` mit `RAGOXIDE_TEST_FAKE_LLAMA_SERVER` | Stufe 1: 948 bestanden; nach dem Merge von `main` (mit I): 1023 bestanden, 0 fehlgeschlagen, 4 ignoriert; kein bekannter Flake nötig |
| `cargo test -p ragoxide-app` | 26 bestanden (echter Bau) |
| `cargo test -p ragoxide-app --features mock-backend` | 54 bestanden (zusätzlich 25 alte Tests in `tests/backend.rs`, 3 in `tests/shutdown.rs`) |
| `tests/lazy.rs`, `tests/wiring.rs`, `tests/shutdown.rs` | je drei bis fünf Wiederholungen grün (zeitabhängig) |
| `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked` | grün |
| `cargo deny check` | advisories, bans, licenses, sources ok |
| `ui/`: eslint, prettier, svelte-check, vitest, vite build | grün; vitest 26 Dateien, 465 Tests |
| `ui/`: Playwright (Chromium von Playwright, macOS) | 169 bestanden, 3 übersprungen; `viewer/e2e/bundle.spec.ts` nach der Korrektur einzeln: 15 bestanden, 2 übersprungen. Lokal braucht der Bundle-Test `pnpm` 12 (Shim auf `npx pnpm@12.6.0`) |

Kein Prozess `kb-llm-fake-server` oder `kb-parse-worker` blieb nach den Tests übrig (`ps`).

## CI

| Lauf | Commit | Ergebnis | Dauer |
|---|---|---|---|
| 51029745155 | f1d123d (Stufe 1) | Check-Job grün (61 min, kalter Cache), UI-Job rot: „app with embedded interface“ ohne `protoc`, seit die App den Index baut | – |
| 51038227821 | nach Merge, `kb-rag` | grün | 60 min (kalter Cache nach geändertem `Cargo.lock`) |
| 51050269408 | CI-Schritte zusammengelegt | grün | 24 min Wandzeit: Check-Job 18:41 min, UI-Job 24:04 min |

Vergleich mit `main` (Lauf 51026124473): 18:34 min Wandzeit (Check-Job 18:34, UI-Job 10:49). Mehrzeit mit warmem Cache im Check-Job 0:07 min; die Wandzeit steigt um rund 5,5 min, weil der UI-Job die App jetzt mit allen Crates baut („app with embedded interface“ 13:26 min statt 0:30, in diesem Lauf ohne Treffer im Cache des UI-Jobs). Innerhalb von O41 (höchstens +10 min). Die Tests mit `mock-backend` und die Bindings-Prüfung laufen im Workspace mit `--features ragoxide-app/mock-backend`, damit nur die App neu gebaut wird (0:40 min).

## Kriterien

„erfüllt“ heißt: Nachweis lokal auf macOS. „offen: Windows“ heißt: nach ADR 0300 bis zur Phase Windows zurückgestellt oder nur unter Windows prüfbar. „wartet auf ADR“: Paketierung, nach Vorgabe des Koordinators nicht begonnen.

| Kriterium | Stand | Nachweis / Grund |
|---|---|---|
| O01 | erfüllt mit Vermerk | Abschnitt „Änderungen außerhalb von app/“. Die zwei Commits an `docs/todo.md` (f1d123d, de5f953) verstoßen gegen „Verzeichnis“; sie bleiben nach Vorgabe des Koordinators stehen, künftige todo-Änderungen nennt der Bericht nur (Abschnitt „Vorschläge für docs/todo.md“) |
| O02 | teilweise | `cargo tree --package ragoxide-app --edges normal,features --invert kb-core`: nur `default`, `ts`; mit `--features mock-backend` zusätzlich `mock` (Gegenprobe). Alte Tests in `tests/backend.rs` (25) mit Feature grün, unverändert. Prüfung der Programmdateien des Installers: wartet auf ADR |
| O03 | erfüllt | Tabelle oben, `cargo deny check` grün |
| O04 | erfüllt | keine Modellnamen, Prüfsummen oder Archivnamen in `app/src/`; `MODELS_TOML` per `include_str!` |
| O05 | erfüllt | `tests/lazy.rs`: `loading_does_not_block_the_only_executor_thread_and_builds_once` (Bau der Modelle) und `the_wiring_runs_beside_other_work_on_one_thread`, der seit der Nacharbeit die Ticks je Abschnitt zählt: 41 während des blockierenden Baus der Modellverwaltung, 40 während des langsamen Öffnens des Speichers (je 300 ms, Schwelle 20). Gegenproben: `spawn_blocking` in `Slot::acquire` entfernt → „only 0 ticks during 300ms of building“; Modellverwaltung direkt gebaut (G08 der Prüfung) → „only 0 ticks while the hub was built“. Freigabe des Speichers siehe F-O9 unten |
| O06 | erfüllt | Kommentar in `commands.rs`, Bindings neu erzeugt, `tests/bindings.rs` grün |
| O07 | erfüllt | `wiring.rs`; `cargo tree -p ragoxide-app` nennt `kb-store`, `kb-index`, `kb-parse`, `kb-chunk`, `kb-models`, `kb-hub`, `kb-llm`, `kb-ingest`, `kb-rag`; Test `the_app_starts_without_models_and_loads_them_after_providing` baut das Backend in einem leeren Datenordner mit Testmodellen, Testmanifest und Ersatzserver |
| O08 | teilweise | Befehle warten und antworten danach (`tests/lazy.rs`, `tests/shutdown.rs`, `BackendSlot`); Fenster vor dem Öffnen von Speicher und Index durch Aufbau (`setup` startet nur einen Task). Zeitmessung Start bis Fenster: offen (braucht gebaute App, Messung auf dem Referenzgerät) |
| O09 | erfüllt | gleicher Test: ohne Modelle `models_ready` falsch, Bibliothek, Umfang und Einstellungen gehen, nichts gebaut; `model_missing` vor dem Bereitstellen; nach `provide_models(fast)` aus dem Offline-Paket laden Embedder, Zähler und Reranker ohne Neustart. Suchen und Fragen nach dem Bereitstellen ohne Neustart: im selben Test (leere Bibliothek, `search` leer, `ask` mit `no_sources`); Einlesen echter Dateien braucht den Worker (Variablen) und ist offen |
| O10 | erfüllt bis auf Dialog und Ausgangscode des Prozesses | `tests/wiring.rs`: neuere Datenbank, schreibgeschützt, Datenordner nicht anlegbar, Index unlesbar → eigene Art, Code ≠ 0, Prüfsummen vorher = nachher; fehlender `llama-server` → `generator`. Fehlender Worker → `parse` (`tests/ingestion.rs::a_missing_parse_worker_fails_the_file_with_parse`; Gegenprobe ohne die Prüfung in `IngestionParser`: rot mit `Io`, „cannot start worker“). Sprache des Dialogs: Einstellungen, wenn der Speicher offen war, sonst Sprache des Systems über `sys-locale` (`the_start_dialog_speaks_the_language_of_the_settings`, Unit-Tests in `start_error.rs`; Gegenprobe ohne Lesen der Einstellungen: rot, `None`). `EmbeddingMismatch`: umbenannt, neuer Index, Hinweis, und das Dokument wird neu eingelesen und ist im neuen Index auffindbar (`after_rebuilding_the_index_every_document_is_read_in_again` mit echtem Worker; Gegenprobe ohne `requeue_all`: rot, `Unchanged`). Nicht geprüft: der native Dialog und der Ausgangscode des laufenden Prozesses (gebaute App, B13) |
| O11 | teilweise | Ordner nach F-O6 im Test; Temp-Ordner und Programmordner nach einem Lauf: offen (gebaute App) |
| O12 | erfüllt im Code und Baum (Test mit PDF offen) | Nach ADR 0312: `kb-parse` hat das Feature `docling` (Standard an), die App bindet `kb-parse` mit `default-features = false`. `cargo tree -p ragoxide-app -e normal -i docling-pdf`: „did not match any packages“ (leer); `-i ort` nennt nur noch `kb-models`. Gegenprobe: `cargo tree -p kb-parse -e normal -i docling-pdf` zeigt es. Die CI prüft das im Schritt „no mock of kb-core and no docling.rs in the real app“. Tests von A unverändert und grün (Workspace-Lauf). Test der Reihenfolgen mit PDF braucht echte Parser-Modelle |
| O13 | teilweise | Konstante `MAX_THREADS` = 8, README; Last bei gleichzeitigem Einlesen und Antworten: Stufe 2 |
| O14 | erfüllt (Stufe 2) | keine Platzhalter mehr im Code (`pending.rs` entfernt); in Stufe 1 endete `search` mit `config` und „answering is not wired yet“ (Test in f1d0edd). Vor dem Bereitstellen enden `search` und `ask` jetzt mit `model_missing` (Test) |
| O15 | teilweise | Plugin als erstes registriert, Ausgangscode 0 aus dem Quelltext des Plugins; Test mit zwei Prozessen: offen (gebaute App) |
| O16 | teilweise | `tests/shutdown.rs`: laufende Antwort abgebrochen, als abgebrochen gespeichert, `shutdown` kehrt erst danach zurück, unter 5 s; Abgleich abgebrochen oder abgewiesen; danach keine neue Operation. Mit echtem Download und Prozessliste: offen (gebaute App) |
| O17 | offen: Windows | Weg im Code: tao wandelt `WM_ENDSESSION` in das Ende der Ereignisschleife, die App beendet in `RunEvent::Exit`. Auf macOS gilt O17-mac (Beenden-Aufforderung → `ExitRequested` → `Exit`), ungeprüft |
| O18 | offen: Windows | Job-Objekt nach F-O10 nicht gebaut (Windows-Anpassung, zurückgestellt); macOS nach F-O10-mac über F und A |
| O19, O20, O48 | offen | Messkriterien, brauchen gebaute App und Referenzgerät; gemessen nur mit Testmodellen: erstes Laden des Embedders 5 bis 17 ms, erneutes Laden 3 ms (`tests/wiring.rs`, aussagelos für echte Modelle) |
| O47 | erfüllt | `tests/lazy.rs`: getrenntes Entladen (Aufrufe nur des Embedders halten den Reranker nicht), laufender Aufruf und `hold_embedder` verhindern es, erneutes Laden mit gleichem Ergebnis, gleichzeitige Aufrufe bauen einmal (beim ersten Laden und nach dem Entladen), Laufzeit mit einem Thread; `tests/wiring.rs::models_unload_when_idle_and_load_again` mit echten Hüllen. Seit der Nacharbeit: `parsing_for_ingestion_keeps_the_embedder` (der Parser hält den Embedder während der Umwandlung; Gegenprobe ohne `hold_embedder` im Parser: rot), und der Chunker hält ihn ebenfalls, sodass zwischen Umwandeln und Einbetten keine Lücke bleibt. Standard 5 Minuten als `DEFAULT_IDLE_UNLOAD` |
| O21 bis O28, O30, O31, O33, O35, O37, O38, O41 (Release-Workflow), O49, O50 | wartet auf ADR / offen: Windows | Paketierung nicht begonnen |
| O29 | teilweise | `tests/version.rs`: `tauri.conf.json` = Workspace-Version; Installer und Dateieigenschaften: wartet auf ADR |
| O32 | erfüllt | kein Updater im Code |
| O34 | offen | gehört zu Lizenzhinweisen und Paketierung |
| O36 | erfüllt | `capabilities/default.json` unverändert, `tests/capabilities.rs` grün; das Plugin der Einzelinstanz braucht keine Fähigkeit; CSP unverändert |
| O39 | offen | braucht echte Modelle (`RAGOXIDE_TEST_APP_MODELS_DIR` u. a.) und den Worker; nicht gebaut |
| O40 | erfüllt (Teil PDF offen) | Umlaute und Leerzeichen wie bisher. Pfadlänge: `tests/ingestion.rs::a_data_folder_over_the_path_limit_ends_the_start_with_its_own_message` – ein Datenordner von `max + 1` Zeichen endet vor dem Anlegen von Ordnern mit `DataFolderTooLong` (Code 18) und einer Meldung mit der größten Länge; einer von genau `max` Zeichen startet, und die Modellverwaltung nimmt alle Modelldateien an. Gegenprobe ohne die Prüfung: rot („the start must fail“). Größte zulässige Länge des Datenordners mit dem heutigen `models.toml`: 183 Zeichen (`paths::max_data_dir_chars`, Unit-Test). Die Grenze von `kb-hub` gilt auf allen Plattformen (Zeichen, unter Windows UTF-16-Einheiten). **Offen: Windows:** Unter Windows öffnet der Index (LanceDB) einen Datenordner von 183 Zeichen nicht („cannot create index table“, `IndexUnreadable`, CI-Lauf 51068036278, Versuch 4), weil die eigenen Dateipfade von LanceDB die Grenze der Win32-Pfade früher erreichen; die größte zulässige Länge ist dort kleiner und noch nicht ermittelt. Der Teil „größte Länge startet“ läuft deshalb nur außerhalb von Windows; die Meldung über der Grenze gilt überall. Die Datei `<Teil-Datei> sha256` ist 7 Zeichen länger als die Teil-Datei; `kb-hub` prüft sie nicht (Hinweis an D) |
| O41 (bestehender Workflow) | erfüllt | grün; Clippy für `app` mit (`--all-features`) und ohne Feature, Tests im echten Bau (`cargo test --workspace`) und mit Feature; +5,5 min Wandzeit (Abschnitt CI). Release-Workflow: wartet auf ADR |
| O42 | erfüllt (macOS) | siehe Prüfläufe |
| O43 | teilweise | `README.md` für den gebauten Teil; Installer, WebView2, Signatur, Smoke-Test, Handbuch-Hinweise: wartet auf ADR |
| O44 | dieser Bericht | |
| O45 | erfüllt | englische Bezeichner, deutsche Doku, keine Rechnerpfade im Repo |
| O46 | offen | Tor-2-Teil zum Installer wartet auf ADR |
| O51 | erfüllt | Der Aufruf `install_crypto_provider()` steht als Schritt (0) in `wiring::wire`, den der Start der App nutzt (`run` → `start` → `wire`), und nicht mehr in `run`. `tests/tls_provider.rs` startet über `wire` und baut danach `ClientConfig::builder()` ohne Anbieter. Gegenprobe: Aufruf in `wire` entfernt → rot („no default provider after the start: wire must install one“). `tests/tls_provider_missing.rs` zeigt weiter, dass ohne Anbieter eine Panik kommt |
| O52 | erfüllt (Stufe 2 MCP, 2026-12-26) | siehe Abschnitt „Stufe 2: MCP“ oben; Tests `tests/mcp.rs` |

## Entscheidungen im Bau

- H echt statt Platzhalter, weil auf `main` (Stand vor Briefing); I nach dem Merge ebenso.
- MCP: in Stufe 1 nicht eingebunden (ADR 0248); seit Stufe 2 MCP (2026-12-26) mit Kanal, Schalter und `set_mcp_enabled` sowie `get_mcp_state` und `mcp_state_changed` nach ADR 0322 (31 Befehle, 7 Ereignisse), siehe Abschnitt „Stufe 2: MCP“.
- Neuaufbau des Index nach `EmbeddingMismatch` schon jetzt (F-O5 nennt ihn Stufe 2), weil mit echtem H ein Abbruch des Starts F-O5 widerspräche. Der Hinweis kommt als nativer Dialog, ohne neues Ereignis.
- Beenden in `RunEvent::Exit` blockierend auf dem Hauptthread (kein Executor-Thread), höchstens 5 s; deckt Schließen, ⌘Q und unter Windows `WM_ENDSESSION` (tao ruft vor `exit(0)` das Ende der Schleife). Kein `prevent_exit`.
- Sprache des Startdialogs: Einstellungen, sonst `sys-locale` (neue Abhängigkeit, MIT OR Apache-2.0), nach F-O5 und F-O5-mac.
- `install_crypto_provider` nur noch in `wire`; der Bau mit `mock-backend` nutzt kein TLS.
- Startfehler des Speichers werden am Text von `kb-store` unterschieden (neuere, schreibgeschützte Datenbank, Ordner), weil `kb-core` dafür keine Arten hat (Antrag unten).
- Ein `MockAnswerer` kommt nie in den echten Bau; die Tests der echten Verdrahtung nutzen eigene Doubles ohne `kb-core/mock`.

## Kandidaten für Änderungsanträge

1. An A (`kb-parse`): erledigt mit ADR 0312 (vorgeschlagen) in dieser Nacharbeit.
2. An `kb-core`/G: eigene Arten oder Kennzeichen für „Datenbank aus neuerer Version“ und „schreibgeschützt“, statt der Erkennung am Text.
3. Aus F-O16 unverändert: Schließen an `Store` und `Index`; „nur kopieren“ an `ModelHub::provide`; Entladen im Vertrag von Embedder und Reranker, falls die Messung O48 zeigt, dass das Fallenlassen den Speicher nicht freigibt.

## Widersprüche und Abweichungen

- Briefing gegen `main`: H ist fertig (Briefing: „H hat noch nicht begonnen“); siehe Entscheidungen.
- `docs/todo.md` und F-O3 sprechen von rund 180 MB für die feste WebView2-Laufzeit; das Archiv der Fassung 159.0.4402.78 (x64, 2026-12-21) hat 437 MB (nur geladen, vor dem Richtungswechsel). Für ADR 0253 relevant, wenn Windows wieder dran ist.
- F-O7-mac legt `llama-server` nach `Contents/Resources/llama-server/`; seit Nacharbeit B12 sucht die App ihn dort (`paths::Programs::for_os`).
- F-O9-mac und Frage M9: Die App endet beim Schließen des letzten Fensters auch auf macOS (Standard von Tauri, kein `prevent_exit`), entspricht ADR 0310 (vorgeschlagen).
- F-O9-mac nimmt an, die Aufforderung zum Beenden komme als `RunEvent::ExitRequested`; tatsächlich kommt nur `RunEvent::Exit` (Nacharbeit B13).
- O53-mac (Menü): mit B13 gebaut (`menu.rs`).

## Nicht geprüft und warum

- Alles mit gebauter oder installierter App (Fenster-Zeiten, Einzelinstanz mit zwei Prozessen, Prozessliste nach dem Beenden, Startdialog und Ausgangscode, Messkriterien): auf dem Mac ohne Paketierung und Referenzgerät nicht sinnvoll; Paketierung wartet auf ADR.
- Echte Modelle (`RAGOXIDE_TEST_APP_MODELS_DIR`): nicht gesetzt, nicht genutzt.
- Windows: CI-Lauf ist der einzige Nachweis unter Windows.

## Teile für das Referenzgerät und Phase 2

O08 (Zeit), O15 (zwei Prozesse), O16 bis O18 mit echten Prozessen, O19, O20, O48, O38, O39 und alle [Referenzgerät]-Teile der Abnahme; O09 mit eingelesenen Dokumenten, O12-Test, O39.

## Messung B17 auf dem M6 (2026-12-26)

Protokoll: `docs/pruefung/messung-b17-m6.md` (mit Nacharbeit nach dem Merge von `models-1` und MCP und Nacharbeit 2 nach dem Fix gegen App Nap; Suche und Frage über `ragoxide-mcp`, App mit eigenem `HOME`).
- O19-mac, App + WebKit (`phys_footprint`): (a) 253 MB, (b) 274 MB, (c) 2.236 MB, (d) 2.269 MB (+ `llama-server` 308 MB), (e) 769 MB, (f) 874 MB. Leerlauf an (f) 374 MB über 500 MB, weil `ragoxide` nach dem Entladen rund 600 MB mehr behält als vor dem ersten Laden; hingenommen als Effekt des Allokators (ADR 0325).
- O20-mac: Fenster warm im Median 242 ms (leer) bzw. 264 ms (1.019 Dokumente), bereit 395 bzw. 571 ms, Beenden 160 bzw. 132 ms; erster Start nach dem Bau 1.666 ms; erstes Laden der Hüllen 0,4 bis 0,7 s, erneutes Laden nach dem Entladen rund 0,65 s (Median, ohne Drosselung, Fenster im Hintergrund). Der frühere Wert 4,4 s stand unter der Drosselung durch App Nap und gilt nicht. Größen des Baus der Nacharbeit 2: `.app` 307,3 MB, `ragoxide` 239,7 MB, `ragoxide-mcp` 0,9 MB, `kb-parse-worker` 44,7 MB, `llama-server/` 20,2 MB, DMG 115,2 MB.
- O48-mac: (1) nach dem Entladen 583 bis 838 MB statt 193 MB (ADR 0325); (2) Suche bis zur Quellenliste warm 1,47 s, erste nach dem Entladen 2,12 s (Median aus zehn), Anteil des Ladens 0,65 s, Fremdlast vor jeder Runde unter 4.
- Befund B1 (langsame Suche nach dem Entladen) war App Nap, siehe Abschnitt „Nacharbeit B1“ oben (ADR 0324).
