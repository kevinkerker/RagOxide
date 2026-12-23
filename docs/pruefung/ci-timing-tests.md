# Prüfbericht Härtung zeitabhängiger Tests (Branch `ci-timing-tests`)

## Erster Durchgang (2026-12-23)

- Bereich: `git diff origin/main...origin/ci-timing-tests`, HEAD `946dba2`, 9 Commits, 14 Dateien (540+/221−). Bericht des Baus: `docs/analyse/ci-timing-tests.md`.
- Maßstab (Auftrag): Die geprüfte Aussage keines Tests wird schwächer; keine Grenze, die in `docs/abnahme-*.md` als Kriterium steht, ändert sich (Abgleich mit der Abnahme und ADR 0258); keine Produktänderung; je geändertem Test eine eigene Gegenprobe und 10 Läufe unter Last.
- Umgebung: MacBook Pro M6 (12 Kerne), macOS, Rust laut `rust-toolchain.toml`. Parallel liefen Sitzungen anderer Agenten (Lastmittel 9 bis 30). Kurzes eigenes `TMPDIR` je Lauf (`/tmp/rp-…`).
- Arbeitsweise: Im Worktree wurde nur dieser Bericht angelegt. Gegenproben in einem eigenen, losgelösten Worktree (`/tmp/rp-k7/gp`, eigenes `CARGO_TARGET_DIR`), nach jeder Gegenprobe mit `git checkout` zurückgesetzt, danach entfernt.
- **Gesamtergebnis: PASS**

### Gesamturteil

- Keine Produktänderung. Geändert sind nur Testcode, der Test-Stand-in `kb-llm/fake-server` (eigenes `[[bin]]` mit `test = false`, nur für Tests) und eine Zeile in `kb-hub/BERICHT.md`.
- Keine Grenze aus einer Abnahme geändert: D18 100 ms, D32 1 s, H46 50 ms, `LOAD_LIMIT` 50 %, `HANG` 120 s sind unverändert. Geändert sind nur Ablaufwerte im Testaufbau (A67: Abstand 150 → 500 ms, Laufzeit von `a` 1 → 3 s), die in keinem Kriterium stehen.
- Alle geänderten Tests 10/10 grün unter Last, jede Gegenprobe rot.
- CI: alle drei Läufe im ersten Versuch grün (Windows Server 2025).
- Eine Änderung schwächt die Prüfung auf macOS praktisch ab, folgt aber genau dem Kriterium: H46 (und H36, H38, H39) lassen die Zeitprüfung jetzt auch auf macOS über 50 % Fremdlast aus. Siehe Hinweis H1.

### Prüfpunkte

| Nr. | Prüfpunkt | Urteil |
|---|---|---|
| P1 | Keine Produktänderung | PASS |
| P2 | Grenzen aus den Abnahmen und ADR 0258 unverändert | PASS |
| P3 | kb-llm: Stand-ins über Sperrdatei | PASS |
| P4 | kb-mcp J41 über die Pipe | PASS |
| P5 | kb-models C26 | PASS |
| P6 | kb-models C28 | PASS |
| P7 | kb-parse A67 | PASS |
| P8 | kb-hub D18 (eigenes Testprogramm) | PASS |
| P9 | kb-hub D32/D33 (`sync_all`, Diagnose in `settles` und `overlapping…`) | PASS |
| P10 | kb-ingest: Lastmessung auf macOS (H46, H36, H38, H39) | PASS mit Hinweis H1 |
| P11 | CI-Läufe 51274171574, 51279825460, 51283087647 | PASS |
| P12 | fmt und Clippy | PASS |
| P13 | `docs/analyse/ci-timing-tests.md` und ADR 0088 | Empfehlung E1 |

### Läufe unter Last

Last: eine Schleife `cargo test --locked -p kb-store -p kb-chunk` mit eigenem `CARGO_TARGET_DIR` (27 Runden, beim ersten Mal mit vollem Bau), dazu die Sitzungen anderer Agenten. Jeder Test 10 × einzeln über sein Testprogramm (`<test> --exact`).

| Test | Ergebnis |
|---|---|
| kb-llm `one_server_at_a_time` | 10/10 grün |
| kb-llm `idle_models_of_the_large_levels_are_unloaded` | 10/10 grün |
| kb-llm `many_alternating_calls_leave_nothing_behind` (mit Kind `child_alternates_100_calls`) | 10/10 grün |
| kb-mcp `j41_no_leaks_over_the_socket` (Muster der Pipe-Änderung; die Pipe gibt es nur unter Windows) | 10/10 grün |
| kb-models `c26_cancel_before_and_during_rerank` | 10/10 grün (keine Runde verworfen) |
| kb-models `c28_a_query_runs_before_the_remaining_chunks` | 10/10 grün (keine Runde verworfen) |
| kb-parse `a67_one_pdf_or_image_call_at_a_time_in_the_order_they_come` | 10/10 grün |
| kb-hub `the_checksum_cache_avoids_hashing_again_and_survives_a_restart` (`cache.rs`) | 10/10 grün |
| kb-hub `a_cancel_ends_hashing_copying_and_downloading_of_1_gb_within_a_second` | 10/10 grün |
| kb-hub `overlapping_calls_share_every_file_and_a_cancel_ends_only_its_own_call` | 10/10 grün |
| kb-ingest `h46_the_executor_is_never_blocked` | 10/10 grün; Zeitprüfung in 2 Läufen angewandt (41 %, 44 %), in 8 ausgelassen (51 bis 93 %); längste Lücke mit Arbeit 27,8 ms |

Dazu ein voller Lauf der sechs betroffenen Crates ohne eigene Zusatzlast (Sitzungen anderer Agenten liefen weiter): `TMPDIR=/tmp/rp-f3/ cargo test --locked -p kb-llm -p kb-mcp -p kb-models -p kb-parse -p kb-hub -p kb-ingest` → 471 bestanden, 0 rot, 1 ignoriert.

### Gegenproben

Jede Gegenprobe ändert nur den Code des Produkts (außer G2 und G3, siehe dort) und wurde danach zurückgesetzt.

| Nr. | Test | Eingebauter Fehler | Ergebnis |
|---|---|---|---|
| G1 | kb-llm `idle_models_of_the_large_levels_are_unloaded` | `manager.rs`, Entladen nach Leerlauf: Server wird nicht gestoppt (`std::mem::forget(server.clone())` statt `server.stop().await`) | rot: `server ended`, `left: 1, right: 0`. Ein lebender Stand-in wird über die Sperrdatei gezählt. |
| G2 | `instances_alive` (kb-llm, Hilfsfunktion) | Eigener Wegwerftest: `starts.jsonl` nennt die PID eines laufenden fremden Prozesses (`sleep 30`), dazu eine verwaiste `alive-<pid>.lock` | alte Zählung 1, neue 0. Die PID-Wiederverwendung zählt nicht mehr als lebender Stand-in. |
| G3 | kb-llm `one_server_at_a_time` | `manager.rs`, `begin_stop`: Slot gilt als frei, der alte Server wird erst 300 ms später gestoppt | rot (3/3): `a server started while another ran`. Siehe Hinweis H2 zum Zähler `most`. |
| G4 | kb-mcp `j41_no_leaks_over_the_socket` | `connection.rs`: je Werkzeugaufruf ein dauerhaft gehaltener Klon des Store (`std::mem::forget(Arc::clone(self.kb.store()))`) | rot: `condition not reached in time` nach der Frist von 20 s. Antwortgeber und Tasks sind dabei unverändert, es bleibt nur die Wartebedingung auf den Store. Die Pipe-Variante nutzt dieselbe `wait_for` mit derselben Frist. |
| G5 | kb-models `c26_cancel_before_and_during_rerank` | `reranker.rs`: Abbruch während des Aufrufs ignoriert (Prüfung in der Schleife → `break`, Gate ohne Token, Lauf mit neuem Token, Schlussprüfung entfernt) | rot: `tiny-reranker: Ok([0.73…, 0.69…, 0.66…])` (Teilergebnis statt `Cancelled`). Ohne den neuen Token im Lauf bricht ONNX Runtime den Lauf selbst ab und der Test bleibt zu Recht grün. |
| G6 | kb-models `c28_a_query_runs_before_the_remaining_chunks` | `gate.rs`: Vorrang der Anfrage entfernt | rot in 5/10 Läufen mit dem neuen Test, 7/10 mit dem Test von `main` (gleiche Gegenprobe). Ohne Vorrang ist die Reihenfolge zufällig; die Trefferquote je gültiger Runde ist unverändert, der neue Test verwirft nur Runden ohne laufenden Aufruf. |
| G7 | kb-parse `a67_…_in_the_order_they_come` | `parser.rs`: `Semaphore::const_new(3)` statt `1` | rot: `["start a", "start b", "start c", "end a", …]` |
| G8 | kb-hub D18 (`cache.rs`) | `cache.rs`: `matches` liefert immer `false` | rot: `no file content read again`, 3460411035 statt 1153470345 Bytes |
| G9 | kb-hub D18 (`cache.rs`) | `lib.rs`: 120 ms Verzögerung am Anfang von `missing` | rot: `124.53ms` |
| G10 | kb-hub D32 `a_cancel_ends_hashing_…_within_a_second` | `net.rs`: Abbruch im Empfang des Körpers wirkungslos (`std::future::pending`) | rot: `Some(1.014s)` (Teil-Datei wuchs nach dem Abbruch weiter). D33 bleibt bei dieser Gegenprobe grün; dort endet die gemeinsame Übertragung über einen anderen Weg. D33 ist im Diff nur in der Fehlermeldung geändert. |
| G11 | kb-ingest H46 | `lib.rs`, `sync`: `std::thread::sleep(120 ms)` auf dem Executor | bei gemessener Fremdlast ≤ 50 % rot (5 von 5: 23 bis 48 %, `listing took 135.6ms, limit 50ms`), darüber Zeitprüfung ausgelassen mit Vermerk (7 Läufe, 52 bis 99 %) |

### Prüfung je Änderung

**P1 Keine Produktänderung.** `git diff --name-only` außerhalb von `*/tests/`, `docs/`, `kb-hub/BERICHT.md` und `kb-llm/fake-server/`: leer. `kb-llm/fake-server/main.rs` ist laut `kb-llm/Cargo.toml` der Stand-in für `llama-server` „used by the tests“, kein Teil der Bibliothek.

**P2 Grenzen.** Abgleich mit `docs/abnahme-kb-hub.md` (D18 100 ms, D32 und D33 1 s), `docs/abnahme-kb-models.md` (C26: 0,5 s nur mit echten Modellen in `real_models.rs`, unverändert; C28: Reihenfolge), `docs/abnahme-kb-parse.md` (A67: keine Zeitgrenze), `docs/abnahme-kb-mcp.md` (J41: Zähler auf dem Ausgangswert, keine Zeitgrenze), `docs/abnahme-kb-ingest.md` (H46 50 ms, H38 2 s, H39 1 s, Lastregel ADR 0258/0294/0297). Alle Werte im Testcode unverändert. In C26 entfällt `assert!(at_cancel < 20)`; die Bedingung gilt weiter, weil eine Runde mit `at_cancel >= base + 20` verworfen wird und nicht in die Zusicherungen geht.

**P3 kb-llm.** `instances_alive` zählt eine PID nur, wenn sie läuft (ohne Zombies, wie auf `main`) und `alive-<pid>.lock` gehalten wird. Der Stand-in nimmt die Sperre vor dem Eintrag in `starts.jsonl` und hält sie bis zum Prozessende; Stand-in und Test nutzen dieselbe Art Sperre (`try_lock`, unter Windows `share_mode(0)`). Lässt sich die Sperrdatei unter Windows aus einem anderen Grund nicht öffnen, zählt der Prozess als lebend, also im Zweifel strenger. Gegenproben G1 bis G3.

**P4 kb-mcp J41.** Der Store-Zähler wird jetzt wie über den Socket (Commit 4dbe7ac) mit `wait_for` (Frist 20 s) statt sofort geprüft. Das Kriterium verlangt den Ausgangswert nach dem Test, keine sofortige Rückkehr; ein Leck bleibt rot (G4). Die Pipe-Tests sind `#![cfg(windows)]` und laufen nur in der CI (dort grün).

**P5/P6 kb-models.** Beide Tests verwerfen nur Runden, in denen beim Halten des Gates schon alle Läufe gestartet sind; in solchen Runden war keine Aussage über Abbruch oder Vorrang möglich. Höchstens 20 Runden, danach rot. Jede gültige Runde prüft dieselben Zusicherungen wie vorher. Gegenproben G5, G6.

**P7 kb-parse A67.** `b` wird erst abgeschickt, wenn `a` läuft, dazwischen 500 ms; `a` läuft 3 s, damit `b` und `c` sicher warten. Die erwartete Folge `start a, end a, start b, end b, start c, end c` ist unverändert; eine Abarbeitung nicht in Reihenfolge des Eintreffens (etwa LIFO) würde `c` vor `b` starten und bleibt rot. Gegenprobe G7.

**P8 kb-hub D18.** Der Test ist Zeile für Zeile identisch nach `kb-hub/tests/cache.rs` verschoben (`diff` der Funktionskörper leer), Grenze 100 ms unverändert, `kb-hub/BERICHT.md` nennt den neuen Ort. Gegenproben G8, G9.

**P9 kb-hub D32/D33.** `Content::write_to` ruft nach dem Schreiben `sync_all` auf (nur Testdaten). `settles` schreibt jede Größenänderung in die Ausgabe, `overlapping…` nennt in der Meldung die Ereignisse zu `layout.onnx`. Beides ändert keine Zusicherung. Gegenprobe G10.

**P10 kb-ingest.** Der Messer für macOS ist bis auf einen Import identisch mit dem in `kb-mcp/tests/common/load.rs` (ADR 0298). Der Windows-Messer ist nur in ein Modul verschoben. Regel und Grenzen unverändert. Siehe H1.

**P11 CI.** Alle drei Läufe auf `ci-timing-tests`, je `attempt 1`, beide Jobs `success` (Windows Server 2025): 51274171574 (`f958583`), 51279825460 (`3c0db6c`), 51283087647 (`946dba2`, leerer Commit zur Wiederholung). In keinem Log ein `FAILED`. Die geänderten Tests sind in den Logs mit `ok` aufgeführt, auch `j41_no_leaks_over_the_pipe`.

**P12 fmt und Clippy.** `cargo fmt --all --check` grün. `cargo clippy --locked -p kb-llm -p kb-mcp -p kb-models -p kb-parse -p kb-hub -p kb-ingest --all-targets -- -D warnings` auf macOS grün (prüft den neuen Zweig `meter_macos`); für Windows grün im CI-Job „fmt, clippy, test, deny“.

### Hinweise

- **H1 (H46 auf macOS, keine Abweichung vom Kriterium).** Bisher galt auf macOS die Grenze von 50 ms immer, weil keine Fremdlast gemessen wurde. Jetzt gilt die Regel aus H46 und ADR 0258 wie auf Windows: über 50 % entfällt die Zeitprüfung mit Vermerk. Das entspricht dem Wortlaut von H46 (plattformneutral). Praktisch prüft der Test auf einem ausgelasteten Entwicklerrechner die Zeit seltener: Unter meiner Last 2 von 10 Läufen mit Zeitprüfung. G11 zeigt, dass die Grenze greift, sobald gemessen ≤ 50 % ist. Der Messer mittelt `top` über volle Sekunden und zählt den eigenen `top`-Aufruf als Fremdlast (geringer Anteil). Die offene Kriterienfrage 1 des Baus (H46 auf dem macOS-Runner) bleibt offen und braucht eine Entscheidung.
- **H2 (Zähler `most` in `one_server_at_a_time`, schon auf `main`).** Der Stand-in wartet bei einem zweiten gleichzeitigen Start auf `instance.lock`, bevor er sich in `starts.jsonl` einträgt. Dadurch kann `most` nie 2 erreichen; mit G3 blieb `most` auch mit der alten Zählung bei 1. Die eigentliche Prüfung „ein Server zugleich“ ist `overlaps.jsonl` (unverändert, rot in G3). Die Änderung schwächt also nichts, aber die Zusicherung `most <= 1` ist strukturell ohne Wirkung. Vorschlag für `docs/todo.md`: ersetzen oder entfernen.
- **H3 (C28, zweiter Test, nicht im Diff).** Mit der Gegenprobe G6 (Vorrang entfernt, Reihenfolge der Wartenden zufällig) blieb `c28_a_query_runs_before_waiting_chunks` 10/10 grün. Das Kriterium verlangt die Gegenprobe mit einer fairen Sperre in Reihenfolge des Eintreffens, die G6 nicht ist; hier nur als Beobachtung.
- **H4 (Befunde des Baus).** Der Produktbefund zu ONNX Runtime (vermischte Pfade beim gleichzeitigen Laden zweier Modelle mit `model.onnx_data`) und das gegenseitige Löschen der Testordner durch `kb-parse/tests/common/mod.rs` `temp_dir` sind im Bericht des Baus nur dort festgehalten. Beides gehört vor dem Merge nach `docs/todo.md` (siehe E1).

### Empfehlung zu ADR 0088 (E1)

`docs/analyse/ci-timing-tests.md` gehört nach ADR 0088 nicht ins Repo. Die Datei ist eine Analyse mit Messprotokoll, also genau die Art Dokument, die ADR 0088 ins Projektgedächtnis legt; `docs/analyse/` enthält im Repo sonst nur die `README.md`. Sie enthält außerdem Sätze über die Arbeitsweise („Andere Sessions auf demselben Rechner kompilierten zeitweise mit“), wie sie die Prüfung von Tor 1 bemängelt hat (Kontext von ADR 0088).

Empfehlung:
1. Vor dem Merge aus dem Branch entfernen und unverändert als `analyse/ci-timing-tests.md` ins Projektgedächtnis legen (lesbar unter `docs/memory/analyse/`).
2. Die bleibenden Punkte nach `docs/todo.md` übernehmen: offene Kriterienfragen 1 bis 3, der Produktbefund zu ONNX Runtime, `temp_dir` in kb-parse, gleiches Rennen in C16 und den weiteren Tests von kb-models, H2 aus diesem Bericht, Kürzen der Einträge „Flaky Test in der CI“ und „Weitere zeitabhängige Tests“.
3. Nur wenn aus dem Repo auf die Datei verwiesen wird, eine Zeile in `docs/analyse/README.md` ergänzen (ADR 0089).

### Nicht geprüft

- Die Windows-Ursachen (PID-Wiederverwendung, Pipe, Schreibdrosselung) lassen sich auf dem Mac nicht nachstellen. Belegt sind sie über die Gegenproben am gleichen Mechanismus (G2, G4) und die drei grünen CI-Läufe; drei Läufe sind für seltene Flakes kein Beweis.
- `j41_no_leaks_over_the_pipe` lief nur in der CI, lokal die Socket-Variante.
- Wirkung von `sync_all` auf die Schreibdrosselung unter Windows: nur über die CI.
- Der künftige macOS-Job (Branch `mac-ci-hub`) und H46 auf dem macOS-Runner: nicht ausgeführt.
- Die Gegenprobe aus dem Kriterium C28 mit fairer Sperre: nicht nachgebaut (H3).
