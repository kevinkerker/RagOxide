# Bericht Paket I: RAG und Zitate (`kb-rag`)

Stand 2026-12-22. Gebaut auf dem Branch `paket-i-kb-rag` (Basis `main` bei `a615b7e` mit `kb-core` Fassung 13 und der Nacharbeit von F, am 2026-12-22 mit `main` bei `3c3a201` samt Paket J zusammengeführt) auf einem MacBook (Apple M6, 12 Kerne, rustc 1.96.0). Die Kriterien stehen in `docs/abnahme-kb-rag.md` (Fassung 2, ergänzt am 2026-12-12). Diesen Bericht hat der Bau geschrieben; die unabhängige Prüfung (ADR 0011) steht noch aus.

## Stand

- **Fertig:** Bibliothek, CI-Tests, Gegenproben, README, dieser Bericht, Teil mit echten Modellen geschrieben (kompiliert, meldet ohne Variablen „übersprungen“).
- **Offen, nur mit echten Modellen auf dem Messgerät (MacBook Pro M6, ADR 0300; gesammelt in B17):** I22, der echte Teil von I39, I43 und der Lauf von I48 mit den Variablen aus F-I12 (I44 und I45 sind seit B17 gemessen, siehe Tabelle). Dazu kommen die Messwerte im README (Länge der Anweisung in Token, Trefferquoten, Vorschläge für `min_relevance` und `min_similarity`, Zeiten).
- **Offen, außerhalb des Baus:** die unabhängige Prüfung (ADR 0011).

## Nacharbeit Mac (B11, 2026-12-23)

Branch `mac-rag` (Basis `main` bei `001b19d` mit dem macOS-Archiv in `models.toml` und dem Wächter aus B5/B6). Betrifft nur die Testhilfe mit echten Modellen und das Messprogramm; die Bibliothek ist unverändert.

- **Archiv je Plattform (F-I12-mac):** `tests/real/mod.rs` wählt den Eintrag von `llama-server` mit `kb_llm::server_runtime_for_target` und das Programm mit `kb_llm::server_file` (macOS: `llama-b12359/llama-server` ohne `.exe`, Windows: `llama-server.exe`) und prüft die SHA-256 aller Dateien, die `models.toml` im Archiv der Plattform führt. Eine falsche oder fehlende Datei nennt Pfad, Prüfsummen und das Archiv, das `RAGOXIDE_TEST_LLAMA_SERVER_DIR` nennen muss. **Überholt durch ADR 0315:** unter macOS liegt `llama-server` direkt im Ausgabeordner von `app/bundle/build-llama-server.sh`, ohne Prüfsumme; geprüft werden Vorhandensein und `--version` (README, Testmittel).
- **Wächter:** Außerhalb von Windows läuft der Server unter `kb-llm-watchdog` wie in der App (ADR 0303). Die Testhilfe sucht ihn neben dem Test- bzw. Messprogramm im Build-Ordner und scheitert ohne ihn mit dem Befehl, der ihn baut. Begründung: Eine Abhängigkeit auf ein Programm eines anderen Pakets kann Cargo stabil nicht ausdrücken, und ein Bau aus dem laufenden Test heraus würde mit der Sperre des Build-Ordners kollidieren; `cargo test --workspace` baut den Wächter ohnehin.
- **„Kein llama-server läuft mehr“ (Hinweis H2b der Prüfung):** zählt nur Server dieses Laufs: `llama-server` und `kb-llm-watchdog` unterhalb des eigenen Prozesses und jeden Prozess, dessen Programm der Server aus der Variable ist (auch verwaist). Fremde Server gleichen Namens zählen nicht und werden nicht angefasst. Die Prozessliste kommt aus `ps -axo pid=,ppid=,stat=,comm=` (macOS, ohne Zombies) bzw. `Win32_Process` (Windows, mit `ExecutablePath`). Vorher zählte `pgrep -x llama-server` bzw. `tasklist` jeden Prozess des Namens.
- **Messprotokoll:** Prozessor (`sysctl -n machdep.cpu.brand_string`), Maschine und Arbeitsspeicher (`hw.model`, `hw.memsize`; unter Windows `Win32_ComputerSystem`), System, Zahl fremder `llama-server` und die Schichten auf der GPU aus der Befehlszeile des laufenden Servers (`-ngl`/`-ngld`, unter macOS `all` = alle Schichten über Metal).
- **Tests:** `tests/server_processes.rs` (10 Tests): fünf Fälle mit erdachten Prozesslisten (fremder Server gleichen Namens, Wächter und Server darunter, verwaister Server aus der Variable, andere Kinder, Schleife der Eltern-Ids), die echte Prozessliste enthält den Testprozess (läuft auch in der Windows-CI), Ersatzprozesse namens `llama-server` (Verweis auf `sleep` unter macOS, Kopie von `PING.EXE` unter Windows) als Kind und als fremder Prozess, die Meldung zum fehlenden Wächter, das Lesen von `-ngl` aus der Befehlszeile und die Zeile zu Maschine und Arbeitsspeicher.
- **Gegenproben** (Zeile gebrochen, Test rot, danach zurückgesetzt):

| Bruch | rot |
| --- | --- |
| nur nach dem Namen zählen (alter Stand) | `a_foreign_server_of_the_same_name_does_not_count`, `a_loop_of_parent_ids_ends`, `the_configured_server_counts_without_its_parent`, `only_the_servers_of_this_run_count_among_real_processes` |
| Abstammung nicht prüfen | `a_foreign_server_…`, `the_watchdog_and_the_server_under_it_count`, `only_the_servers_…` |
| Programm aus der Variable nicht zählen | `the_configured_server_counts_without_its_parent`, `only_the_servers_…` |
| nur direkte Kinder | `the_watchdog_and_the_server_under_it_count` |
| Wächter nicht als Server | `the_watchdog_and_the_server_under_it_count` |
| Programmspalte nur bis zum ersten Leerzeichen | `only_the_servers_…` (Pfad mit Leerzeichen) |

- **Ohne Modelle geprüft:** Ohne Variablen melden die drei Tests und das Messprogramm „übersprungen“ mit dem Namen der Variable. Mit beiden Variablen auf einem leeren Ordner scheitert der Test mit „…/llama-b12359/llama-server cannot be read: no file (RAGOXIDE_TEST_LLAMA_SERVER_DIR must name the folder the archive llama-b12359-bin-macos-arm64.tar.gz is unpacked into)“, mit einer falschen Datei an ihrer Stelle mit „… does not match models.toml: SHA-256 …, expected 685941b8…“. Ein Lauf mit echten Modellen und echtem Server war nicht möglich: Modelle und das entpackte Archiv liegen auf dem Mac nicht vor; heruntergeladen wurde nichts (Auftrag). (Meldungen vom Stand vor ADR 0315; heute meldet ein leerer Ordner „…/llama-server cannot be read: no file (RAGOXIDE_TEST_LLAMA_SERVER_DIR must name the folder of llama-server)“.)
- **Prüfläufe** (Mac, 2026-12-23): `cargo fmt --all --check` sauber; `cargo clippy --workspace --all-targets --locked -- -D warnings` und `cargo clippy -p kb-rag --all-targets --all-features --locked -- -D warnings` sauber; `cargo test --workspace --locked` 1.082 bestanden, 0 gescheitert, 4 ignoriert (vor den letzten zwei Tests von `server_processes.rs`); danach `cargo test -p kb-rag --locked` 85 bestanden (davon 3 „übersprungen“); `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked` sauber. CI siehe Abschlussmeldung.

## Prüfläufe

Auf dem Mac am 2026-12-22 nach dem Zusammenführen mit `main` (`3c3a201`):

| Lauf | Ergebnis |
| --- | --- |
| `cargo fmt --all --check` | sauber |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | sauber |
| `cargo clippy -p kb-rag --all-targets --all-features --locked -- -D warnings` | sauber |
| `cargo test --workspace --locked` | 1.026 bestanden, 0 gescheitert, 4 ignoriert (kein bekannter Flake aufgetreten) |
| `cargo test -p kb-rag --locked` | 75 bestanden (davon 3 „übersprungen“ ohne Variablen) |
| `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked` | sauber |
| `cargo deny check` (0.22.3) | advisories, bans, licenses, sources ok |
| `cargo tree -p kb-rag -e normal` | nur `futures` und `kb-core` |

CI auf `windows-latest`: Der Zwischenstand (`2e729bd`) war grün (Lauf 50644303240). Den Lauf für den Stand nach dem Zusammenführen nennt die Abschlussmeldung.

## Was gebaut wurde

- `src/answerer.rs`: `RagAnswerer` (Konstruktion nach F-I1, `search`, `ask`).
  - Die Antwort ist ein Zustandsautomat über `stream::unfold`: ein Schritt je Poll, mit einem Ausgang für die Ereignisse.
  - Jeder Schritt, der auf eine Komponente wartet, läuft gegen das Abbruch-Token: Warten, Verlauf zählen, Umformulieren und Suche, Prompt zählen, Antwortaufruf starten und jedes Element seines Stroms.
  - Der Platz in der Schlange geht beim Herausgeben von `Done` oder beim Fallenlassen des Stroms weiter, ein abgebrochener wartender Platz sofort.
- `src/citations.rs`: Zitatprüfung nach F-I6.
  - Sie läuft inkrementell je `Delta` und in linearer Zeit; offen bleibt nur der Text ab dem letzten `[` ohne `]`.
  - Das Ergebnis gleicht `verify_citations` des Mocks. Das prüft jede Antwort der Tests über `answer_order_violation`.
- `src/prompt.rs`: Anweisung der Antwort (mit Beispiel) und Anweisung zum Umformulieren, Reserve von 128 Token, Aufbau der User-Nachricht.
- `src/queue.rs`: Warteschlange nach F-I8. Die Sperre wird nie über ein `await` gehalten, und der Waker wird nach dem Freigeben geweckt.
- Tests in `tests/` (siehe unten), Testdoubles in `tests/common/mod.rs`.
- Teil mit echten Modellen: `tests/real_models.rs`, `tests/real/mod.rs` und das Messprogramm `examples/measure.rs` (Beispiel `measure-rag`).
- `README.md` nach I50.

Die Bibliothek setzt kein Sampling (`temperature` immer `None`, keine Konstante), kennt keinen Modellnamen und startet keine Laufzeit und keinen Task.

## Tests

Auf dem Mac ohne die Variablen aus F-I12 laufen 75 Tests, alle grün. Die drei Tests mit echten Modellen melden dabei „übersprungen“ mit dem Namen der Variable.

| Datei | Tests | Kriterien |
| --- | --- | --- |
| `src/` (Unit) | 3 | F-I6 (Stücke gleich ganzer Text), F-I8 |
| `tests/search.rs` | 9 | I07, I08, I09 |
| `tests/sequence.rs` | 14 | I10 bis I16, I31, I32 |
| `tests/sources.rs` | 13 | I17 bis I21, I23, I24, I53 |
| `tests/citations.rs` | 4 | I25 bis I27 (500 erzeugte Texte) |
| `tests/rewriting.rs` | 5 | I28 bis I30 |
| `tests/queue.rs` | 5 | I33 bis I36 |
| `tests/errors.rs` | 8 | I37 bis I41 |
| `tests/mock_comparison.rs` | 7 | I42 (neun Abläufe) |
| `tests/executor.rs` | 4 | I05, I49 |
| `tests/real_models.rs` | 3 | I22, I39 (echter Teil), I43; ohne Variablen „übersprungen“ |

Jeder Test, der eine Antwort bis `Done` liest, prüft die Folge mit `answer_order_violation`. Tests mit echten Modellen und das Messprogramm sind nicht gelaufen: Auf dem Mac fehlen die Modelle und das entpackte `llama-server`-Archiv `b12359` für macOS.

Workspace-Prüfungen und CI: siehe „Prüfläufe“.

## Kriterien

| Kriterium | Stand | Nachweis |
| --- | --- | --- |
| I01 | erfüllt mit Ausnahme | Diff nur unter `kb-rag/` und `Cargo.lock`; dazu `docs/todo.md` in einem eigenen Commit, weil der Auftrag das verlangt (Widerspruch 1 unten). |
| I02 | erfüllt | `cargo tree -p kb-rag -e normal`: nur `kb-core` aus dem Workspace; `kb-models`, `kb-llm` und `mock` nur unter `[dev-dependencies]`. |
| I03 | erfüllt | `cargo deny check` ok. Abhängigkeiten mit Zweck und Lizenz im README; `tokio` mit `=1.54.1`, die übrigen über den Workspace. Keine neuen Pakete in `Cargo.lock`. |
| I04 | erfüllt | Suche nach Modellnamen und 40-/64-stelligen Hexfolgen in `src/` ohne Treffer. |
| I05 | erfüllt | `executor::an_answer_does_not_block_the_executor`: Laufzeit mit einem Thread, Antwort von 1 MB mit 20.000 Marken bei 8 Quellen zu je 2.000 Wörtern, längster Abstand der Ticks 3,1 bis 3,8 ms (Grenze 50 ms). Der Testgenerator gibt zwischen den Stücken den Executor frei wie ein echtes Backend (Abschnitt „Abweichungen“). Kein `unsafe`, keine eigene Laufzeit, keine `std::sync`-Sperre über ein `await`. |
| I06 | erfüllt | `git diff main... -- kb-core` leer. |
| I07 | erfüllt | `search::construction_rejects_invalid_configs`; Klone teilen die Schlange: `queue::app_and_mcp_share_the_queue_through_one_answerer`, getrennt: `queue::two_values_have_separate_queues`. |
| I08 | erfüllt | `search::with_a_reranker_candidates_are_fetched_reranked_and_cut` (drei Modi, mit und ohne Filter, `limit` 3 und 25, gleiche Liste wie `MockAnswerer::search`), `search_applies_no_threshold`, `without_a_reranker_the_index_hits_come_unchanged`. |
| I09 | erfüllt | `search::invalid_requests_call_no_component`, `a_bad_reranker_fails_the_search_without_fallback`, `component_errors_keep_their_kind`, `a_cancel_ends_the_search_at_once`, `search_does_not_join_the_answer_queue`. |
| I10 | erfüllt | `sequence::checks_before_the_stream_call_nothing_else_and_take_no_ticket` (auch über `KnowledgeBase::ask` nichts gespeichert). |
| I11 | erfüllt | `sequence::ask_returns_the_stream_at_once`; kein `Err`-Element: `common::collect` bricht bei jedem ab. |
| I12 | erfüllt | `sequence::case_a_shows_searching_then_sources_then_starting_model`, `sources_come_before_the_first_counting_call`, `reading_progress_and_writing_pass_through_unchanged`. |
| I13 | erfüllt | `sequence::case_b_starts_the_model_before_searching`. |
| I14 | erfüllt | `sequence::the_case_follows_from_the_history_alone`. |
| I15 | erfüllt | `sequence::a_second_answer_waits_until_the_first_is_done`. |
| I16 | erfüllt | `sequence::every_call_uses_the_level_of_the_question`. |
| I17 | erfüllt | `sources::ask_searches_hybrid_with_max_sources_and_the_rewritten_question`. |
| I18 | erfüllt | `sources::thresholds_include_the_value_itself` (zwei Werte für `min_relevance`, nächstkleinerer `f32`). |
| I19 | erfüllt | `sources::without_a_relevant_hit_no_answer_call_and_a_fixed_text` (Deutsch, Englisch, leerer Index, Fall A und B). |
| I20 | erfüllt | `sources::trailing_sources_are_dropped_leading_ones_kept_none_skipped`; Fall (a) liegt mit 3.940 zwischen Grenze und Budget. |
| I21 | erfüllt | `sources::the_first_source_is_shortened_if_none_fits`, `if_not_even_a_start_fits_the_model_is_not_called`, `a_cancel_while_shortening_ends_at_once`. |
| I22 | offen | Nur mit echtem Server messbar; Test `real_models::i22_…` geschrieben, nicht gelaufen. |
| I23 | erfüllt | `sources::the_prompt_has_instruction_numbered_sources_and_question`, `the_instruction_has_the_parts_of_adr_0195`; Wortlaut im README. Die Länge in Token fehlt (I22). |
| I24 | erfüllt | `sources::only_the_rewritten_question_stands_in_the_prompt`. |
| I25 | erfüllt | `citations::fixed_cases_give_the_expected_text_and_citations` (alle Fälle der Tabelle, 7 von 8 Quellen im Prompt). |
| I26 | erfüllt | `citations::generated_texts_always_give_a_valid_sequence` (500 Texte bis 2.000 Zeichen, fester Startwert, Deltas zufällig geteilt, jede dritte Antwort `Failed`). |
| I27 | erfüllt | `citations::cut_markers_go_only_from_incomplete_answers`, `numbers_are_not_renumbered`; `Cancelled` in `sequence::a_cancel_ends_every_phase_at_once` (Writing). |
| I28 | erfüllt | `rewriting::the_newest_whole_turns_within_the_budget_go_in_chronologically`, `if_not_even_the_newest_turn_fits_there_is_no_rewriting`. |
| I29 | erfüllt | `rewriting::the_search_uses_the_trimmed_result_or_the_question`, `a_failing_rewriting_call_ends_before_the_sources`. |
| I30 | erfüllt | `rewriting::a_very_long_question_is_not_rewritten` (Kontext 5.120, Fragen mit 3.500 und 900 Token). |
| I31 | erfüllt | `sequence::a_cancel_ends_every_phase_at_once` (Suche A/B, Zählen A/B, Umformulieren, Prompt zählen in B, ReadingSources A/B, Writing), `a_cancel_while_waiting_leaves_the_queue_at_once`, `a_token_cancelled_before_ask_ends_with_empty_sources`. Gemessen unter 100 ms, ohne Meldung über der Grenze. |
| I32 | erfüllt | `sequence::dropping_a_running_answer_starts_the_next_and_drops_the_generation` (mit `Arc::strong_count` und `num_alive_tasks`), `a_stream_never_read_holds_its_place_until_dropped`. |
| I33 | erfüllt | `queue::the_order_follows_the_execution_of_the_futures`, `a_new_question_does_not_overtake_a_waiting_one`. |
| I34 | erfüllt | `queue::twenty_answers_never_overlap` (Laufzeit mit vier Threads, Generator gibt zwischen allen Schritten frei, nie mehr als ein Aufruf gleichzeitig). |
| I35 | erfüllt | `queue::app_and_mcp_share_the_queue_through_one_answerer`; README, Abschnitt „Warteschlange“. |
| I36 | erfüllt | `queue::two_values_have_separate_queues`; README nennt die Folge. |
| I37 | erfüllt | `errors::retrieval_failures_end_with_empty_sources`, `a_failed_search_is_stored_as_a_turn_without_text`. |
| I38 | erfüllt | `errors::generation_failures_keep_the_text_written_so_far`. |
| I39 | erfüllt mit Testdouble, echter Teil offen | `errors::a_prompt_over_the_context_ends_with_invalid_input` (Grenze 2.048, Startwerte, acht volle Quellen); `real_models::i39_…` nicht gelaufen. |
| I40 | erfüllt | `errors::messages_carry_no_content` (18 Meldungen), `component_messages_pass_unchanged`. |
| I41 | erfüllt | `errors::every_done_is_stored_as_one_turn` (alle vier Ankerarten, Folgefrage als Fall B, `ask_again` als Fall A, ohne Chat nichts), `no_sources_cancelled_and_failed_turns_are_stored_too`; `sources::a_fallback_turn_is_saved_as_complete`. |
| I42 | erfüllt | `tests/mock_comparison.rs`, Abläufe 1 bis 9, jedes genannte Feld gleich. Abweichungen in nicht genannten Feldern im README. |
| I43 | offen | Echte Modelle; `real_models::i43_…` geschrieben, nicht gelaufen. |
| I44 | gemessen (B17, M6, 2026-12-26) | `examples/measure.rs` auf dem M6 mit Metal, Protokoll `docs/pruefung/messung-b17-m6.md`: rel unter `Sources` mit 20 Kandidaten 86,5 % (bge) und 92,3 % (gte), ohne Reranker 71,2 %; Zitate auf einer rel-Passage 85,2 %, Antworten mit Zitat 90,4 %. Vorschläge `min_relevance` 0,00 (bge) und 0,40 (gte), `min_similarity` 0,65. |
| I45 | gemessen (I45-mac, B17, M6, 2026-12-26) | Protokoll `docs/pruefung/messung-b17-m6.md`. Acht volle Quellen, Stufe Schnell, 8 Threads: bis `Sources` 3,18 s mit bge und 20 Kandidaten (Reranking 3,19 s), erstes `Delta` 3,72 s, `Done` 3,97 s; mit gte 1,46 / 2,00 / 2,28 s; 8 Zählaufrufe, zusammen 0,02 s. Vergleich: Reranking 36 % unter 4,96 s (ADR 0183) und deutlich unter 6,2 bis 6,8 s unter Last (`kb-models/BERICHT.md`), Ursache schnellerer Prozessor ohne Fremdlast. Zum Antwortmodell (`kb-llm/BERICHT.md`, F38 unter Windows mit CPU: erster Text bei 3.313 Token 7,98 s mit E2B): hier 0,54 s von `Sources` bis zum ersten `Delta`, passend zu F38-mac (0,44 s bei 3.313 Token mit Metal); Ursache Metal statt CPU (ADR 0301). Zielwerte auf dem M6 (10 s, 60 s) erfüllt. |
| I46 | erfüllt | Ohne Variablen laufen alle Kriterien außer den echten Teilen; Prüfsummen gegen `models.toml` vor der Nutzung, sichtbares „übersprungen“ mit Namen der Variable. |
| I47 | erfüllt | Gegenproben unten. |
| I48 | erfüllt bis auf den Lauf mit Variablen | Alle Läufe aus „Prüfläufe“ sauber, CI auf `windows-latest` grün. Offen: `cargo test -p kb-rag` mit den Variablen aus F-I12 auf dem M6 (B17). |
| I49 | erfüllt | `executor::the_citation_check_grows_linearly`, `odd_input_does_not_panic`, `nothing_is_left_after_many_answers` (200 vollständige und 200 abgebrochene Antworten). |
| I50 | erfüllt bis auf Messwerte | `README.md`; die Token der Anweisung fehlen noch (I22). Das Messprotokoll zu I44 und I45 steht seit B17 in `docs/pruefung/messung-b17-m6.md`, die Kurzfassung im README. |
| I51 | erfüllt | Dieser Bericht. |
| I52 | erfüllt | Bezeichner und Kommentare englisch, README und Bericht deutsch, Prompt englisch, jede öffentliche Einheit dokumentiert (`missing_docs`, `cargo doc` mit `-D warnings`). Keine Pfade von Benutzern, Werkzeugen oder Sitzungen. UTF-8 ohne BOM mit LF. Die Tests legen keine Ordner an. |
| I53 | erfüllt | `sources::a_failing_reranker_falls_back_in_ask_only` (a bis c, Fall A und B, auch `no_sources`, `search` ergibt `Model`), `a_fallback_turn_is_saved_as_complete`, `a_cancel_while_the_reranker_hangs_is_no_fallback`. |

## Zeiten (I49, I05)

Gemessen auf dem Mac im Debug-Build unter Last 2,8 bis 3,7 (Last-Mittel bei 12 Kernen, andere Sitzungen liefen). Je Klasse ist die Zeit einer ganzen Antwort mit dem Text als Antwortstrom in Stücken von 4 KiB angegeben, Zitatprüfung eingeschlossen.

| Klasse | 100 KB | 1 MB | Faktor |
| --- | --- | --- | --- |
| Fließtext | 0,8 ms | 0,9 ms | 1,1 |
| dichte Marken `[1]` | 26 ms | 166 ms | 6,3 |
| nur `[` | 7,7 ms | 71 ms | 9,2 |
| lange ungültige Paare | 4,1 ms | 41 ms | 9,9 |

Bei I05 dauerte die Antwort von 1 MB 35 bis 50 ms; der längste Abstand zweier Ticks lag bei 3,1 bis 3,8 ms.

## Gegenproben (I47)

Jede Fehlumsetzung wurde einzeln in `src/` eingesetzt, `cargo test -p kb-rag --tests --lib --no-fail-fast` lief, danach wurde der Code zurückgesetzt. Alle 34 Gegenproben machen mindestens einen Test rot. Genannt sind bis zu vier der roten Tests; die vollständige Liste lag im Lauf vor.

| Gegenprobe | Ergebnis |
| --- | --- |
| Stufe vor dem Strom | rot: `checks_before_the_stream_call_nothing_else_and_take_no_ticket`, `flow_8_level_without_model` |
| Fall aus dem Verlauf | rot: `a_cancel_ends_every_phase_at_once`, `a_failing_reranker_falls_back_in_ask_only`, `a_failing_rewriting_call_ends_before_the_sources`, `a_second_answer_waits_until_the_first_is_done` (+24) |
| Searching erst nach dem ersten Zählen (B) | rot: `a_cancel_ends_every_phase_at_once`, `a_failing_reranker_falls_back_in_ask_only`, `a_failing_rewriting_call_ends_before_the_sources`, `a_second_answer_waits_until_the_first_is_done` (+23) |
| Sources vor dem Zählen | rot: `a_cancel_ends_every_phase_at_once`, `a_cancel_while_shortening_ends_at_once`, `case_a_shows_searching_then_sources_then_starting_model`, `search_does_not_join_the_answer_queue` (+2) |
| StartingModel des Generators nicht weitergeben | rot: `a_cancel_ends_every_phase_at_once`, `a_failing_reranker_falls_back_in_ask_only`, `a_fallback_turn_is_saved_as_complete`, `a_prompt_over_the_context_ends_with_invalid_input` (+28) |
| Fortschritt unverändert | rot: `reading_progress_and_writing_pass_through_unchanged` |
| Schwelle >= (min_relevance) | rot: `thresholds_include_the_value_itself` |
| Schwelle >= (min_similarity) | rot: `a_failing_reranker_falls_back_in_ask_only`, `thresholds_include_the_value_itself` |
| Budget: alle behalten | rot: `a_cancel_while_shortening_ends_at_once`, `an_answer_does_not_block_the_executor`, `cut_markers_go_only_from_incomplete_answers`, `fixed_cases_give_the_expected_text_and_citations` (+7) |
| Budget: überspringen | rot: `a_cancel_while_shortening_ends_at_once`, `the_first_source_is_shortened_if_none_fits`, `trailing_sources_are_dropped_leading_ones_kept_none_skipped` |
| Budget: alle verwerfen | rot: `a_prompt_over_the_context_ends_with_invalid_input`, `cut_markers_go_only_from_incomplete_answers`, `every_done_is_stored_as_one_turn`, `fixed_cases_give_the_expected_text_and_citations` (+5) |
| Reserve 128 Token | rot: `cut_markers_go_only_from_incomplete_answers`, `fixed_cases_give_the_expected_text_and_citations`, `generated_texts_always_give_a_valid_sequence`, `numbers_are_not_renumbered` (+2) |
| Kürzen nur der ersten Quelle | rot: `odd_input_does_not_panic`, `the_first_source_is_shortened_if_none_fits` |
| Kein Antwortaufruf ohne Quelle | rot: `if_not_even_a_start_fits_the_model_is_not_called` |
| Rückfall statt Failed in ask | rot: `a_failing_reranker_falls_back_in_ask_only`, `a_fallback_turn_is_saved_as_complete`, `flow_9_fallback_without_reranker` |
| Kein Rückfall in search | rot: `a_bad_reranker_fails_the_search_without_fallback`, `a_failing_reranker_falls_back_in_ask_only`, `messages_carry_no_content` |
| Rückfall in Reihenfolge des Index | rot: `a_failing_reranker_falls_back_in_ask_only`, `flow_9_fallback_without_reranker` |
| Nur umformulierte Frage im Prompt | rot: `only_the_rewritten_question_stands_in_the_prompt` |
| Zitat: Leerraum trimmen | rot: `citations::tests::pieces_give_the_same_result_as_one_text`, `fixed_cases_give_the_expected_text_and_citations`, `generated_texts_always_give_a_valid_sequence` |
| Zitat: Halbgeviertstrich | rot: `fixed_cases_give_the_expected_text_and_citations`, `generated_texts_always_give_a_valid_sequence` |
| Zitat: doppelte Zahl im Paar | rot: `fixed_cases_give_the_expected_text_and_citations`, `generated_texts_always_give_a_valid_sequence` |
| Zitat: Nummer außerhalb des Prompts | rot: `fixed_cases_give_the_expected_text_and_citations`, `flow_9_fallback_without_reranker`, `generated_texts_always_give_a_valid_sequence`, `the_first_source_is_shortened_if_none_fits` (+1) |
| Zitat: inneres [ macht äußeres zu Text | rot: `citations::tests::pieces_give_the_same_result_as_one_text`, `fixed_cases_give_the_expected_text_and_citations`, `generated_texts_always_give_a_valid_sequence`, `the_citation_check_grows_linearly` |
| Zitat: abgeschnittene Marke nur bei unvollständig | rot: `citations::tests::a_cut_marker_stays_in_a_complete_answer`, `cut_markers_go_only_from_incomplete_answers`, `generated_texts_always_give_a_valid_sequence`, `the_citation_check_grows_linearly` |
| Zitat: absteigender Bereich | rot: `fixed_cases_give_the_expected_text_and_citations`, `generated_texts_always_give_a_valid_sequence` |
| Verlauf: Auswahl neueste zuerst | rot: `if_not_even_the_newest_turn_fits_there_is_no_rewriting`, `the_newest_whole_turns_within_the_budget_go_in_chronologically` |
| Verlauf: nicht überspringen | rot: `if_not_even_the_newest_turn_fits_there_is_no_rewriting`, `the_newest_whole_turns_within_the_budget_go_in_chronologically` |
| Lange Frage nicht umformulieren | rot: `a_very_long_question_is_not_rewritten`, `only_the_rewritten_question_stands_in_the_prompt` |
| Abbruch: Suche/Zählen/Umformulieren gegen das Token | rot, Test hängt (Zeitüberschreitung 300 s) |
| Abbruch: Antwortstrom gegen das Token | rot: `a_cancel_ends_every_phase_at_once` |
| Schlange in Aufrufreihenfolge (Einreihen beim ersten Poll) | rot: `a_stream_never_read_holds_its_place_until_dropped`, `flow_6_two_questions_in_the_queue`, `the_order_follows_the_execution_of_the_futures` |
| Freigabe bei Done (nicht bei Writing) | rot: `a_second_answer_waits_until_the_first_is_done`, `twenty_answers_never_overlap` |
| max_tokens gesetzt | rot: `every_call_uses_the_level_of_the_question`, `the_prompt_has_instruction_numbered_sources_and_question` |
| temperature None | rot: `every_call_uses_the_level_of_the_question`, `the_prompt_has_instruction_numbered_sources_and_question` |

Nicht als eigene Mutation geprüft, weil der Aufbau sie ausschließt: Phasen des Umformulierens weitergeben (der Aufruf läuft in `Shared::rewrite` ohne Zugang zum Ausgang des Stroms), Freigabe beim Fallenlassen (`Drop` des Tickets; belegt durch `dropping_a_running_answer_starts_the_next_and_drops_the_generation`), kein `Err`-Element (der Strom erzeugt nur `Ok`; jeder Test liest über `common::collect`, das bei `Err` scheitert), keine Neunummerierung (belegt durch `numbers_are_not_renumbered` und den Vergleich mit dem Mock in `answer_order_violation`).

## Abhängigkeiten und `Cargo.lock`

| Crate | Art | Zweck | Lizenz |
| --- | --- | --- | --- |
| `kb-core` | normal | Vertrag | FSL-1.1-ALv2 |
| `futures` (Workspace) | normal | Strom, `select` gegen das Token, `poll_fn` | MIT OR Apache-2.0 |
| `kb-core` mit `mock` | dev | Mocks und Prüfer | FSL-1.1-ALv2 |
| `tokio` `=1.54.1` | dev | Testlaufzeiten, Zeitgeber, Metriken | MIT |
| `kb-models`, `kb-llm` | dev | echte Modelle (ADR 0202) | FSL-1.1-ALv2 |
| `serde_json` (Workspace) | dev | Fragen und Passagen des Embedding-Tests | MIT OR Apache-2.0 |
| `tempfile` `=3.27.0` | dev | temporäre Ordner der Ersatzprozesse (B11) | MIT OR Apache-2.0 |

`Cargo.lock` ändert sich nur in der Liste der Abhängigkeiten von `kb-rag` (`futures`, `kb-llm`, `kb-models`, `serde_json`, `tempfile`, `tokio`). Es kommt kein neues Paket hinzu (`tempfile` 3.27.0 nutzen schon andere Pakete).

## Widersprüche und Entscheidungen

1. **Auftrag gegen I01 und ADR 0110:**
   - Der Auftrag verlangt, `docs/todo.md` zu aktualisieren, zu committen und zu pushen. I01 erlaubt im Diff nur `kb-rag/` und `Cargo.lock`, und nach ADR 0110 committet der Bau nicht.
   - Entscheidung: Der Auftrag der Hauptsitzung ist jünger und ausdrücklich. Die Änderung an `docs/todo.md` steht in einem eigenen Commit, damit die Hauptsitzung sie getrennt übernehmen oder zurücknehmen kann.
   - Der Prüfer sollte I01 ohne diesen Commit bewerten.
2. **„Nicht im Umfang: macOS“ gegen ADR 0298 und ADR 0300:** Seit ADR 0300 kommt macOS zuerst. Plattformabhängiges gibt es in der Bibliothek nicht; der Teil mit echten Modellen wählt Archiv und Programm über `kb-llm` (ADR 0304), außerhalb von Windows den Wächter und liest die Prozessliste mit `ps` bzw. `Win32_Process` (Nacharbeit B11).
3. **I05 und die Freigabe des Executors:**
   - Ein Testgenerator, der seinen ganzen Strom ohne `Pending` liefert, ließe jeden Leser den Executor bis zum Ende halten, auch einen ohne eigene Arbeit.
   - Der Test für I05 nutzt deshalb einen Generator, der zwischen den Stücken freigibt, wie ein echtes Backend, das über das Netz liefert.
   - Die Arbeit des Pakets je Stück ist linear im Stück, und `Done` kopiert nur den fertigen Text.
4. **Zählen der Frage in Fall B (ADR 0199):**
   - Die Länge der Frage wird nur gezählt, wenn mindestens ein Turn des Verlaufs passt. Ohne Turn wird ohnehin nicht umformuliert.
   - Der erste Zählaufruf in Fall B ist damit immer der des neuesten Turns. `Searching` kommt danach (I13).
5. **Relevanz eines Treffers ohne Reranker, der einen `rerank_score` trägt:**
   - Nach Vertrag liefert der Index nie einen. Der Mock wertete ihn als nicht relevant, das Paket wendet die Regel ohne Reranker an (`min_similarity`).
   - Nicht verglichen in I42, weil kein Index des Vertrags das liefert.
6. **Reranker bei leerer Trefferliste:** Das Paket ruft ihn nicht auf, der Mock schon. Ergebnis und Ereignisse sind gleich.
7. **Kandidaten bei der Messung (I44, I45):** Mit 5 Kandidaten holt `ask` nach F-I2 trotzdem `max(max_sources, 5)` = 8 Treffer. Das Messprogramm misst so, wie `ask` sucht, und nennt das im Protokoll.

## Kandidaten für Änderungsanträge (F-I13 und weitere)

1. **Rustdoc von `Answerer::ask`, Kürzen:** Ein Satz, dass die erste Quelle gekürzt wird, wenn keine ins Budget passt, und dass das Zitat `[1]` auf den ganzen Chunk zeigt (ADR 0198).
2. **Länge der Frage:** Ein Satz, dass eine Frage über `rewrite_history_tokens` nicht umformuliert wird (ADR 0199). Bisher nennen `answer.rs` und `traits.rs` nur den Verlauf als Grund.
3. **Rückfall sichtbar machen:** ein Feld oder Ereignis für den Rückfall ohne Reranker (ADR 0201). Nach der Entscheidung bleibt er unsichtbar; der Kandidat bleibt nur für Phase 2 notiert.
4. **Frage im Prompt:** Ein Satz im Rustdoc von `ask`, dass im Prompt nur die umformulierte Frage steht (ADR 0203).
5. **Budgetrechnung:** Die Rechnung in `config.rs` (Rustdoc von `PipelineConfig`) zählt die Vorlage in die 4.000 Token und die Anweisung mit rund 100. Mit Beispiel kostet die Anweisung rund 200, und die Reserve von 128 Token (ADR 0204) fehlt in der Rechnung (W3).
6. **Prompt über dem Kontext:** erledigt mit Fassung 13 (K67).
7. **Neu, Zitatprüfung als öffentliche Funktion:** Die Regeln von `verify_citations` stehen jetzt zweimal, im Mock (quadratisch) und im Paket (linear). `answer_order_violation` rechnet mit der Fassung des Mocks nach.
   - Vorschlag: Die lineare Fassung als öffentliche Funktion in `kb-core` (ohne `mock`), die Mock, Paket und Prüfer gemeinsam nutzen.
   - Das entfernt die doppelte Umsetzung und das quadratische Verhalten im Mock-Backend der Oberfläche.

## Was nicht geprüft werden konnte und warum

- **Echte Modelle und echter Server** (I22, echter Teil von I39, I43, der Lauf von I48 mit Variablen): Beim Bau fehlten auf dem Mac Modellordner und Server; die Tests und das Messprogramm sind geschrieben und kompilieren, ohne Variablen melden sie „übersprungen“. Offen sind deshalb die Länge der Anweisung in Token und die Kosten der Chat-Vorlage je Stufe. I44 und I45 (Trefferquoten, Vorschläge für `min_relevance` und `min_similarity`, Zeiten) sind seit B17 auf dem MacBook Pro M6 mit Metal gemessen (`docs/pruefung/messung-b17-m6.md`).
- **Ob ein Zitat die Aussage belegt:** gehört in Phase 2 zu Paket N; eine Stichprobe ordnet nur der Inhaber an.
- **Fragenkatalog `corpus/questions.toml`:** nach ADR 0202 bei Paket N.
- **Referenzgerät:** für das Mac-Release das MacBook Pro M6 mit 32 GB (ADR 0300); gemessen wird dort in B17.
- **Fremdlast:** Alle Zeiten entstanden unter der Last anderer Sitzungen (Last-Mittel rund 3 bei 12 Kernen). Die Grenze „sofort“ wurde in keinem Lauf über 100 ms gerissen.
- **Windows:** Lokal lief nur der Mac. Unter Windows prüft die CI, aber ohne echte Modelle; die Ersatzprozesse unter Windows (`PING.EXE`) und die Prozessliste über `Win32_Process` laufen nur dort.

## Offene Fragen

- **Wortlaut der Anweisungen:** Er ist ein Startwert nach ADR 0195. Ob das kleine Modell die Regel „jede Aussage belegen“ mit dem Beispiel einhält und beim Umformulieren keinen Vorspann schreibt, zeigt erst der Lauf mit echten Modellen (I43) und Phase 2.
