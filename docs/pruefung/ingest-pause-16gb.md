# Prüfbericht: Einlesen pausiert bei „Gründlich“ auf 16 GB (ADR 0326)

- **Datum:** 2026-12-27
- **Gegenstand:** Branch `mac-pause-ingest` bei `42e6917`: `app/src/ingest_pause.rs` (`IngestPause`, `AnswerHold`, `PausingParser`, `PausingAnswerer`, `HeldStream`), Verdrahtung in `app/src/wiring.rs`, Tests `app/tests/ingest_pause.rs` (13), Doku in `app/README.md`, `app/BERICHT.md` und `docs/todo.md`.
- **Maßstab:** ADR 0326. Wirkungen auf `docs/abnahme-app.md` und `docs/abnahme-kb-ingest.md`. Wechselwirkung mit ADR 0324 (App Nap, `app/src/activity.rs` auf `main`). ADR 0327 (auf `main`, vorgeschlagen) ist nur Kontext.
- **Prüfer:** unabhängig nach ADR 0011, hat nicht gebaut und nichts korrigiert. Gegenproben und Proben liefen vorübergehend im Worktree und sind zurückgenommen (`git status` sauber). Der Probe-Merge lief in einem Wegwerf-Worktree, der danach entfernt wurde.

## Gesamturteil

**PASS**, mit Hinweisen H1 bis H6. Kein FAIL.

ADR 0326 ist Punkt für Punkt erfüllt. Der Zähler ist rennfrei, ein Wecken geht nicht verloren, und die Freigabe greift in allen Pfaden, auch bei einem Panic (eigene Probe). Es gibt keinen Deadlock-Pfad und kein Blockieren eines Executor-Threads. Ein Abbruch und das Beenden der App beenden das Warten. Mit `main` (App Nap) gibt es keinen Konflikt im Code; nach dem Merge bauen und testen beide zusammen. Die vom Entwickler genannte Lücke (Hülle des Answerers in der Verdrahtung nicht durch einen Test belegt) bestätigt die Gegenprobe M5. Durch Lesen ist die Verdrahtung aber korrekt.

## Urteil je Punkt

| Punkt | Urteil | Begründung, Reproduktion |
|---|---|---|
| 1a ADR 0326 erfüllt | **PASS** mit H1 | Siehe Tabelle „ADR 0326“. |
| 1b Korrektheit | **PASS** mit H2, H3 | Siehe Abschnitt 1. |
| 2a Bestehende Kriterien | **PASS** mit H4 | Siehe Abschnitt 2. |
| 2b Merge mit `main`, App Nap | **PASS** | Siehe Abschnitt 3. |
| 3 Tests und Gegenproben | **PASS** mit H1 | 13 von 13 grün. Gegenproben M1 bis M6: fünf rot oder hängend, M5 grün (H1). Dazu eigene Proben P1 bis P3. |
| 4 fmt, clippy, Tests | **PASS** | `cargo fmt --all --check` sauber. `cargo clippy --workspace --all-targets`: 0 Warnungen. `cargo test --workspace --no-fail-fast` (TMPDIR=/tmp/prpz): 1.138 bestanden, 0 fehlgeschlagen, 4 ignoriert. Im ersten Lauf (ohne `--no-fail-fast`) war kb-llm `one_server_at_a_time` rot (`lifecycle.rs:220`, 11 statt 10 Starts). Der Test ist als wackelnd bekannt (`docs/todo.md`, Zeile 36), der Branch ändert `kb-llm` nicht, und im Neulauf war er grün. Kein Befund gegen den Branch. |
| 5 Doku | **PASS** mit H5, H6 | Siehe Abschnitt 4. |
| Messung mit echten Modellen | **NICHT TESTBAR** | Es gibt kein Gerät mit 16 GB. Parallel misst ein Mess-Agent B17 (App aus `RagOxide-wt/b17m` läuft). Gemessen habe ich deshalb nicht. Speicherdruck und Auslagern auf 16 GB bleiben ungemessen. |

### ADR 0326

| Folge laut ADR | Urteil | Beleg |
|---|---|---|
| Nur bei ≤ 16 GB physischem Speicher | **PASS** | `IngestPause::new`: `total_ram_bytes <= max_ram_bytes`. Den Wert liefert `hub.hardware()`, dieselbe Messung wie für `HardwareTier`. 16 GiB gilt einschließlich (`hw.memsize` eines 16-GB-Mac ist genau 16 GiB). Windows meldet etwas weniger und liegt damit ebenfalls darunter. Test `the_limit_is_16_gib_and_includes_it`; Gegenprobe M6 (`<` statt `<=`): 9 rot. |
| Während einer Antwort in „Gründlich“ startet keine neue Parser-Arbeit | **PASS** | `PausingParser` liegt außen um `IngestionParser`, das `DoclingParser` aufruft (ein Worker-Prozess je Datei, `kb-parse/src/parser.rs`). Eine wartende Datei startet also keinen Worker und hält keinen Speicher. Tests `on_16_gb_no_parse_starts…` und `on_16_gb_the_wired_parser_waits…`. |
| Laufende Arbeit endet regulär | **PASS** | Gewartet wird nur vor `inner.parse`. Test `a_running_parse_ends_normally_and_the_next_one_waits`. |
| Danach weiter, auch bei Abbruch, Fehler, gedropptem Strom | **PASS** | RAII über `AnswerHold`. Freigegeben wird beim Ende des Stroms (`Poll::Ready(None)`), beim Drop des Stroms, beim Fehler von `inner.ask` und beim Drop des Futures von `ask`. Es gibt je einen Test; Gegenproben M1 und M3 sind rot. Bei einem Panic im Strom gibt meine Probe P1 die Pause ebenfalls frei. |
| Über 16 GB keine Änderung | **PASS** | `IngestPause(None)`: `hold` und `wait` tun nichts, und `PausingAnswerer` reicht direkt durch (`!is_active()`). Tests `above_16_gb_nothing_waits`, `above_16_gb_the_wired_parser_does_not_wait`. |
| Grenze als Konstante mit Testparameter, englischer Name | **PASS** | `PAUSE_INGEST_MAX_RAM_BYTES`, `IngestPause::new(total, max)`. |
| Oberfläche und MCP gleich | **PASS** (gelesen) mit H1 | `PausingAnswerer` umhüllt den Answerer direkt vor `KnowledgeBase::new`. Backend (`ask`, `ask_again`) und MCP (`kb-mcp/src/tools.rs`, `ask`) gehen durch diese eine `KnowledgeBase`. Andere `KnowledgeBase::new` gibt es nur in Mock, Beispiel, `kb-cli` und `kb-eval`, also außerhalb der App. Ein Test der Hülle in der Verdrahtung fehlt (H1). |
| Handbuch und `app/README.md` nennen das Verhalten | **PASS** mit H5 | README hat den Abschnitt „Einlesen während ‚Gründlich‘ auf 16 GB“ und im „Handbuch: macOS“ den Punkt „Mac mit 16 GB“. |

## 1. Korrektheit (Code gelesen, Proben)

- **Rennen im Zähler:** Der Zähler ist ein `tokio::sync::watch::Sender<usize>` und wird nur über `send_modify` geändert, also unter der internen Sperre des Kanals. Erhöhen und Verringern sind atomar. `saturating_sub` verhindert einen Unterlauf, und jede Verringerung gehört zu genau einem `AnswerHold`. Kein Rennen.
- **Verlorenes Wecken:** `wait` abonniert zuerst und liest dann (`borrow_and_update`). `wait_for(|n| *n == 0)` prüft den aktuellen Wert vor dem ersten Warten. Fällt der Zähler zwischen Lesen und Warten auf 0, sieht `wait_for` das. Der Sender lebt in `Shared`, das der Wartende über `&self` hält, daher endet der Kanal nicht. Kein verlorenes Wecken.
- **Kurzzeitige Null:** Endet eine Antwort und beginnt die nächste, bevor die wartende Task läuft, verpasst `wait_for` die 0 und wartet weiter (Probe P3: 0 Parses). Das deckt sich mit der ADR, denn es läuft ja wieder eine Antwort. Folge: Laufen Antworten in „Gründlich“ ohne Lücke hintereinander, liest das Einlesen nicht weiter. Kein Befund.
- **Prüfen und Starten nicht atomar:** Zwischen dem Ende von `wait` und dem Start des Workers (eine `metadata`-Abfrage in `IngestionParser`) kann eine Antwort beginnen. Der Worker läuft dann neben ihr wie eine „laufende Arbeit“. Das Fenster ist Mikro- bis Millisekunden kurz und betrifft höchstens eine Datei je Slot (H3).
- **Freigabe in allen Pfaden, auch bei Panic:** `hold` ist bis zur Übergabe an `HeldStream` eine lokale Variable. Bei einem Fehler, einem Drop des Futures oder einem Panic in `inner.ask` wird sie beim Abwickeln freigegeben. Ein Panic in `poll_next` gibt `HeldStream` beim Abwickeln frei. Probe P1 (Strom, der beim Poll in Panik gerät, in eigener Task): danach startet der Parse sofort.
- **Zähler `waiting` (nur für Tests):** `PausingParser::parse` läuft in kb-ingest in `race(&token, …)` (`kb-ingest/src/util.rs`). Bei einem Abbruch kann `race` das Future fallen lassen, bevor `wait` seinen eigenen Zweig für den Abbruch nimmt. Dann fehlt `fetch_sub`, und `waiting()` bleibt erhöht (Probe P2: 1 statt 0). Funktional folgenlos, weil im Produktcode nichts `waiting()` liest (H2).
- **Deadlock:** Eine Antwort wartet auf nichts, was am Einlesen hängt. `RagAnswerer` wartet nur in der Antwort-Warteschlange (`kb-rag/src/queue.rs`) auf andere Antworten, und beim Embedder auf dessen `tokio::sync::Mutex` in `lazy.rs`. Den hält eine wartende Datei nicht, denn `PausingParser` wartet vor `hold_embedder` in `IngestionParser`. Einbetten bereits umgewandelter Dateien läuft unabhängig zu Ende. kb-ingest hält während `parse` keine Sperre auf Speicher oder Index: `upsert(Queued)` kommt davor, `delete_document`, `add` und `save_content` danach. MCP `ask` und Backend `ask` warten auf keinen Abgleich. Kein Deadlock-Pfad gefunden.
- **Antwort in der Warteschlange:** Gehalten wird ab dem Aufruf von `ask`, also auch, solange eine Frage in „Gründlich“ hinter einer anderen Antwort wartet (`AnswerPhase::Waiting`). Das ist großzügiger als nötig, aber im Sinn der ADR (laut README „das Laden des Modells belegt schon Speicher“). Kein Befund.
- **Abbruch des Einlesens während des Wartens:** `tokio::select!` mit `cancel.cancelled()` ergibt `Error::Cancelled`. Test `a_waiting_parse_ends_on_cancellation`. Die Datei bleibt im Zustand nach einem Abbruch (`Queued` ohne Hash, F3), wie bei einem Abbruch während des Parsens.
- **Beenden der App mit wartender Datei:** `Backend::shutdown` bricht alle Operationen und den Beobachter ab (`backend.rs` 193 ff.). Damit endet das Warten über das Token, und zugleich enden laufende Antworten (Drop des Stroms gibt den Halt frei). Ein Warten über das Beenden hinaus gibt es nicht, O16 und O16-mac sind nicht berührt. Beim harten Beenden (O18) wartet nur eine Task, kein Prozess läuft.
- **Kein Blockieren eines Executor-Threads:** Gewartet wird nur mit `wait_for` und `cancelled()`. Es gibt keinen std-Mutex über `await` und keinen blockierenden Aufruf. Test `waiting_blocks_no_executor_thread` auf einer Laufzeit mit einem Thread.

## 2. Wirkungen auf bestehende Kriterien

Die Pause greift nur auf Geräten mit ≤ 16 GB und nur während einer Antwort in „Gründlich“. In diesem Fenster gilt die ADR 0326 bewusst vor den folgenden Kriterien:

- **H34, H38 (kb-ingest, Ordnerüberwachung, Fristen von 5 s bzw. 2 s):** Eine neue Datei wird erst nach der Antwort umgewandelt. Die Frist von H38 gilt bis `Queued` und bleibt eingehalten, H34 (`Indexed` nach 5 s) wird in diesem Fenster überschritten. Die Tests von kb-ingest nutzen eigene Parser und laufen grün; ihr Kriterium gilt für das Paket, nicht für die App auf 16 GB (H4).
- **Fortschritt und Status:** Die wartende Datei meldet `FileStatus::Parsing` („wird gelesen“), denn das Ereignis kommt vor `parse`. Ihr Datensatz steht auf `Queued`. Ein Abgleich, der auf das Ende wartet (`sync` aus der Oberfläche oder über MCP), dauert entsprechend länger. Ein Zeitlimit dafür gibt es in kb-ingest und in der App nicht (gesucht: `timeout`, `deadline`). Der Entwickler hat das genannt; ADR 0327 nimmt es auf.
- **Abgleich beim Start, H41 (stündlich), H37:** Sie laufen über dieselbe Parser-Hülle und warten genauso. Ordner prüfen, Hashen und Entfernen laufen weiter.
- **H32, H39 (Abbruch, Drop):** Das Warten endet mit dem Token oder mit dem Drop des Futures, ohne Sperre und ohne verbliebene Task. Die Tests von kb-ingest sind grün.
- **O16, O16-mac, F-O9 (Beenden in 5 s):** Siehe Abschnitt 1, nicht berührt.
- **F-O19 (Entladen):** Eine wartende Datei hält den Embedder nicht (`UseGuard` erst nach dem Warten). Das Entladen läuft unverändert.
- **MAX_PARALLEL_FILES = 2:** Bis zu zwei Dateien können zugleich warten, beide Slots sind dann belegt. Andere Dateien rücken ohnehin nicht nach, weil sie ebenfalls warten würden. Kein Befund.

## 3. Merge mit `main` und App Nap

- `git merge-tree --write-tree main mac-pause-ingest`: Der Code (`wiring.rs`, `lib.rs`, `README.md`, `BERICHT.md`) lässt sich automatisch zusammenführen. Ein Konflikt entsteht nur in `docs/todo.md` (benachbarte Zeilen B1 und 16 GB), rein textlich.
- Probe-Merge in `RagOxide-wt/pz-merge` (`main` 2415c49 + `42e6917`, `todo.md` aus dem Branch übernommen): `cargo fmt --check` sauber, `cargo clippy --workspace --all-targets` 0 Warnungen, `cargo test -p ragoxide-app --no-fail-fast` grün (15 Unit-Tests, `app_nap` 3, `ingest_pause` 13, `wiring` 10, `lazy` 7, `ingestion` 4 und die übrigen). Danach ist der Worktree entfernt. Andere Crates ändert keiner der beiden Branches gegenüber dem gemeinsamen Stand mit Code.
- Nach dem Merge gilt die Reihenfolge `PausingAnswerer(AwakeAnswerer(RagAnswerer))` und `AwakeIngestor(FileIngestor(PausingParser(IngestionParser(…))))`. Beide Hüllen sind unabhängig, die Reihenfolge ist egal.
- **Hält ein wartender Parser die App-Nap-Aktivität dauerhaft?** Nein. Aus der Ordnerüberwachung hält `watch` keine Aktivität. Die Aktivität der Modellarbeit kommt aus `Slot::hold` (`hold_embedder` in `IngestionParser`), und die erreicht eine wartende Datei erst nach dem Warten. Bei einem `sync` hält `AwakeIngestor` die Aktivität für den ganzen Abgleich, also auch während des Wartens. Dann läuft aber die Antwort, die selbst eine Aktivität hält. Nach ihrem Ende geht der Abgleich weiter und endet regulär. Ein dauerhafter Halt entstünde nur bei einem verlorenen `AnswerHold`, und den gibt es nach Abschnitt 1 nicht.

## 4. Doku

- `app/README.md`: Verhalten, Grenze, Messquelle je Plattform, Hüllen, Abbruch, Status „wird gelesen“ und die offene Lücke mit dem 12B nach der Antwort stimmen mit dem Code überein. „Zerlegen und Einbetten bereits umgewandelter Dateien laufen weiter“: stimmt.
- `app/BERICHT.md`: stimmt. Die Angabe zu `MAX_PARALLEL_FILES` = 2 ist korrekt (`kb-ingest/src/lib.rs:47`). Die genannten Gegenproben decken sich mit meinen M1 bis M5. Der Abschnitt „Merge mit `mac-reload-speed`“ stimmt mit dem Probe-Merge überein.
- `docs/todo.md`: Eintrag „16 GB RAM“ stimmt; beim Merge mit `main` gibt es einen Textkonflikt (siehe 3).
- Nicht im Branch, aber zu beachten: ADR 0327 (auf `main`, vorgeschlagen) erweitert die Pause womöglich bis zum Entladen des 12B. Bis zur Entscheidung gilt ADR 0326 in der umgesetzten Form, und das ist kein Befund.

## Gegenproben und Proben

Gegenproben (jeweils `cargo test -p ragoxide-app --test ingest_pause`, danach `git checkout`):

| Nr. | Änderung | Ergebnis |
|---|---|---|
| M1 | `AnswerHold::drop` verringert nicht | hängt (Parse wartet ewig, Lauf nach etwa 3 min abgebrochen) → rot |
| M2 | `wait` kehrt immer sofort zurück | 8 rot |
| M3 | `HeldStream` gibt beim Ende des Stroms nicht frei | 2 rot |
| M4 | Halten bei „Ausgewogen“ statt „Gründlich“ | hängt (`other_levels_hold_nothing_back`, Lauf nach etwa 3 min abgebrochen) → rot |
| M5 | `PausingAnswerer` in `wiring.rs` entfernt | **13 grün** → H1 |
| M6 | `<` statt `<=` an der Grenze | 9 rot |

Eigene Proben (vorübergehend `app/tests/zz_probe.rs`, wieder entfernt):

| Nr. | Probe | Ergebnis |
|---|---|---|
| P1 | Strom gerät beim Poll in Panik (in eigener Task), danach Parse mit 2 s Zeitlimit | Parse startet sofort: Freigabe bei Panic belegt |
| P2 | Wartendes Future von `parse` fallen lassen (wie `race` in kb-ingest beim Abbruch) | `waiting()` bleibt 1 → H2 |
| P3 | Antwort endet, neue beginnt sofort, Laufzeit mit einem Thread | Parse startet nicht (0) → kurzzeitige Null wird verpasst; im Sinn der ADR |

## Hinweise

- **H1 (Testlücke, vom Entwickler genannt):** Kein Test belegt, dass `PausingAnswerer` in `wire` sitzt. Gegenprobe M5 (Zeile entfernt) bleibt grün. Die Verdrahtung ist durch Lesen korrekt, auch nach dem Merge mit `main`. Vorschlag: Ein Testmanifest mit einer Stufe „Gründlich“ und `kb-llm-fake-server`. Billiger wäre eine Prüfung, dass `wired.ingest_pause` während `backend.ask(…, Thorough)` gehalten wird, etwa über eine Antwort, die am Ersatzserver hängt.
- **H2 (Kosmetik):** Der Testzähler `waiting` wird nicht zurückgezählt, wenn das Future von `parse` während des Wartens fallen gelassen wird (P2; kb-ingest tut das bei einem Abbruch über `race`). Funktional folgenlos, weil im Produktcode nichts `waiting()` liest. Ein Drop-Guard statt `fetch_sub` nach `select!` würde das beheben.
- **H3 (theoretisch):** Prüfen und Starten des Workers sind nicht atomar. Beginnt eine Antwort genau zwischen dem Ende von `wait` und dem Spawn, läuft eine Datei neben ihr. Das Fenster ist sehr kurz, die Folge ist dieselbe wie bei „laufende Arbeit endet regulär“. Keine Nacharbeit nötig.
- **H4 (Kriterien):** Auf Geräten mit ≤ 16 GB überschreitet die App während einer Antwort in „Gründlich“ bewusst die Fristen von H34 (und der Sache nach den Fortschritt beim Einlesen). Ein Vermerk in `docs/abnahme-kb-ingest.md` bzw. `docs/abnahme-app.md` („gilt nicht während der Pause nach ADR 0326“) würde spätere Prüfungen vor einem Scheinbefund bewahren.
- **H5 (Handbuch Windows):** Die Pause greift auch unter Windows mit ≤ 16 GB. Im Handbuchteil steht der Hinweis nur unter „Handbuch: macOS“. Der Abschnitt „Einlesen während ‚Gründlich‘“ nennt Windows, für das spätere Windows-Handbuch (O43) fehlt er noch.
- **H6 (Oberfläche, vom Entwickler genannt):** Die wartende Datei steht auf „wird gelesen“, einen Hinweis auf die Pause gibt es nicht. Nach ADR 0326 nicht verlangt; ADR 0327 nennt es als Folge.

## Nicht geprüft

- Lauf auf einem echten Gerät mit 16 GB, Speicherdruck, Auslagern und Antwortzeit mit und ohne Pause. Es gibt kein Gerät, und parallel läuft die Messung B17.
- Eine Antwort in „Gründlich“ über die echte Verdrahtung (12B oder Ersatzserver mit Stufe „Gründlich“), siehe H1.
- Windows: weder gebaut noch getestet. Der Code ist plattformneutral, und die RAM-Angabe kommt aus `sysinfo` über `hub.hardware()`, nur gelesen.
- Die Workspace-Tests nach dem Probe-Merge liefen nur für `ragoxide-app`. Die übrigen Crates ändert keiner der beiden Branches im Code.
- E2E der Oberfläche (Playwright): Der Branch ändert die UI nicht.
