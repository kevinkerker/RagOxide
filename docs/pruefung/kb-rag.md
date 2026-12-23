---
feature: kb-rag
datum: 2026-12-22
commit: Branch paket-i-kb-rag bei 3dd4375 (Merge-Basis mit main 3c3a201)
spec: docs/abnahme-kb-rag.md (Fassung 2, ergänzt 2026-12-12; macOS-Fassungen vom 2026-12-22 auf origin/main, ADR 0300 bis 0302)
ergebnis: PASS (erster Durchgang 2026-12-22; kein FAIL; Teile mit echten Modellen und I48-mac NICHT TESTBAR)
---

# Prüfbericht Paket I (`kb-rag`, RAG und Zitate)

## Erster Durchgang (2026-12-22)

- Datum: 2026-12-22
- Commit/Bereich: Worktree `RagOxide-wt/i`, Branch `paket-i-kb-rag`, Kopf `3dd4375`. Maßgeblich ist `git diff origin/main...HEAD` (Merge-Basis `3c3a201`). `origin/main` ist inzwischen um vier Doku-Commits weiter (`dd2e639` bis `6917fb7`), die den Code nicht berühren.
- Spezifikation: `docs/abnahme-kb-rag.md` auf dem Branch (Fassung 2 mit Ergänzung vom 2026-12-12, I01 bis I53, F-I1 bis F-I13). Dazu die macOS-Fassungen vom 2026-12-22 aus `git show origin/main:docs/abnahme-kb-rag.md` (F-I12-mac, I45-mac, I48-mac) und ADR 0300 bis 0302.
- Prüfort: MacBook Pro, Apple M6, 12 Kerne, rustc 1.96.0, im Worktree selbst und mit dessen Target. Fremdlast: Last-Mittel 5,6 bis 12,7 bei 12 Kernen (andere Sitzungen und Bauten liefen parallel).
- Gesamtergebnis: **PASS.** Kein Kriterium ist FAIL. NICHT TESTBAR sind die Teile mit echten Modellen (I22, I43, I44, I45, I45-mac, die echten Teile von I23, I39, I48 und I50) und I48-mac. Grund für die echten Modelle: Auf macOS fehlt `llama-server` mit Metal bis zur Nacharbeit B5/B6 nach ADR 0301. `models.toml` nennt nur das Windows-Archiv `llama-b12359-bin-win-cpu-x64.zip`. Nach ADR 0300 werden diese Kriterien auf dem M6 gemessen, nicht unter Windows.

### Prüfbefehle

| Befehl | Ergebnis |
|---|---|
| `cargo fmt --all --check` | Exit 0, keine Ausgabe |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | Exit 0 |
| `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings` | Exit 0 |
| `cargo clippy -p kb-rag --all-targets --all-features --locked -- -D warnings` (nach `touch kb-rag/src/lib.rs`) | Exit 0 |
| `cargo test --workspace --locked` | Exit 0, 1.026 passed, 0 failed, 4 ignored, 129 Testziele. Kein bekannter Timing-Flake aus `docs/todo.md` trat auf (kb-hub `concurrency`, kb-parse `a67`, kb-index `add_and_search_do_not_block…`), deshalb war keine Wiederholung nötig. |
| `cargo test -p kb-rag --locked -- --nocapture` (3×) | 3× Exit 0, 75 Tests des Pakets grün. Dazu lief der eigene Differenztest, siehe unten. Die drei Tests mit echten Modellen melden „übersprungen, RAGOXIDE_TEST_APP_MODELS_DIR ist nicht gesetzt“. |
| `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked` | Exit 0. Zusätzlich `cargo doc -p kb-rag --no-deps` nach `touch` neu gebaut: Exit 0 |
| `cargo deny check` (0.22.3) | Exit 0: advisories ok, bans ok, licenses ok, sources ok |
| `cargo tree -p kb-rag -e normal --locked` | Aus dem Workspace nur `kb-core`. Extern nur `futures` mit Unterbaum. |
| `gh run view 51024268140` | `success`, `headSha` 3dd437562be5…, Branch `paket-i-kb-rag`, Image `windows-2025-vs2026`. Job „fmt, clippy, test, deny“ grün (41 min 42 s), Job „ui …“ grün. Im Log: alle 11 Testziele von `kb-rag` ok (3+3+4+8+4+7+5+3+5+9+14+13 Tests), die drei echten Tests „übersprungen“, `cargo deny`: advisories, bans, licenses, sources ok. Ein Job auf `macos-latest` existiert nicht (siehe I48-mac). |

### Kriterien

Testnachweise beziehen sich auf `cargo test -p kb-rag` (dreimal grün) und den CI-Lauf 51024268140. „P“ verweist auf die Tabelle „Eigene Gegenproben“.

| ID | Kriterium | Ergebnis | Nachweis |
|---|---|---|---|
| I01 | Diff nur `kb-rag/` und `Cargo.lock` | PASS (ohne `2e729bd`) | `git diff --stat origin/main...HEAD`: 23 Dateien. Außerhalb von `kb-rag/` stehen nur `Cargo.lock` und `docs/todo.md`. `docs/todo.md` kommt allein aus dem getrennten Commit `2e729bd` („docs: todo zu Paket I …“, +2/−1). Das zeigen `git log origin/main..HEAD -- docs/todo.md` (nur `2e729bd` und der Merge `1f632df`) und der gleiche Umfang +2/−1. Ohne diesen Commit umfasst der Diff 22 Dateien, nur `kb-rag/` und `Cargo.lock`. Die Änderung an `Cargo.lock` betrifft nur die Liste der Abhängigkeiten von `kb-rag` (+`futures`, `kb-llm`, `kb-models`, `serde_json`, `tokio`), es kommt kein neues Paket hinzu. Das steht so auch im Bericht. `git status` ist sauber. **Vermerk:** `2e729bd` verstößt gegen I01 und ADR 0110. Der Bau hat ihn als Widerspruch 1 im BERICHT offen benannt. Die Hauptsitzung entscheidet, ob er übernommen oder zurückgenommen wird. |
| I02 | Bibliothek hängt nur von `kb-core` ab, `mock`, `kb-models` und `kb-llm` nur dev | PASS | `cargo tree -p kb-rag -e normal`: aus dem Workspace nur `kb-core`. `kb-rag/Cargo.toml`: `kb-core` mit `mock`, `kb-models`, `kb-llm` nur unter `[dev-dependencies]`. |
| I03 | Feste Versionen, Zweck und Lizenz, deny grün | PASS | `tokio = "=1.54.1"`, `futures` und `serde_json` über den Workspace. `kb-models` und `kb-llm` sind Pfad-Abhängigkeiten auf Workspace-Crates, also intern und ohne Version. README und BERICHT nennen Zweck und Lizenz. `deny.toml` ist unverändert, `cargo deny check` grün, lokal und in der CI. |
| I04 | Keine Modellnamen, Prüfsummen, Verzweigung nach Modell | PASS | `grep -rnwiE "gemma\|qwen\|bge\|gte\|embeddinggemma\|gguf\|onnx\|b12359" kb-rag/src` und die Suche nach 40-stelligen Hexfolgen ergeben keinen Treffer. |
| I05 | Executor nicht blockiert (≤ 50 ms) | PASS | `executor::an_answer_does_not_block_the_executor`: 1 MB mit 20.000 Marken, 8 Quellen zu je 2.000 Wörtern. Längste Lücke 3,07 / 3,06 / 3,13 ms, Antwort 48 bis 55 ms. Eigene Probe ohne `.yielding()` im Testgenerator (Strom ohne `Pending`): Lücke 25,6 ms, auch ohne Freigabe durch das Backend unter 50 ms. Kein `unsafe`, kein `block_on`, keine Laufzeit und kein `spawn` in `src/`. Die einzige `std::sync::Mutex` (`queue.rs`) wird nur in synchronen Abschnitten gehalten, auch im `poll_fn` von `turn()`. |
| I06 | `kb-core` unverändert | PASS | `git diff origin/main...HEAD -- kb-core Cargo.toml deny.toml models.toml .github corpus` ist leer. |
| I07 | Konstruktion nach F-I1 | PASS | `search::construction_rejects_invalid_configs`, `queue::app_and_mcp_share_the_queue_through_one_answerer`, `queue::two_values_have_separate_queues`. Im Code (`answerer.rs:63-90`): `validate`, `max_sources` 0, NaN und unendlich ergeben `Error::Config`. Der Konstruktor nimmt keinen `Store`. |
| I08 | `search` mit und ohne Reranker | PASS | `with_a_reranker_candidates_are_fetched_reranked_and_cut`: drei Modi, mit und ohne Filter, `limit` 3 und 25, stabile Sortierung, `FullText` ohne `vector_score`, gleich `MockAnswerer::search`. Dazu `search_applies_no_threshold` und `without_a_reranker_the_index_hits_come_unchanged` (Code und Test gelesen). |
| I09 | Eingaben, Abbruch, ungültige Scores, Kategorien, keine Schlange | PASS | Die fünf Tests aus `tests/search.rs` sind grün. Code: `checked_scores` (Zahl, `[0, 1]` schließt NaN und unendlich aus). Kein Rückfall bei `fallback == false`. |
| I10 | Prüfungen vor dem Strom | PASS | `checks_before_the_stream_call_nothing_else_and_take_no_ticket` ist grün. Code: Leere Frage und `check_level` werden geprüft, bevor `TurnQueue::join` läuft (`answerer.rs:389-394`). |
| I11 | Strom sofort, nie `Err`-Element | PASS | `ask_returns_the_stream_at_once`. `common::collect` bricht bei jedem `Err` ab. Der Strom erzeugt nur `Ok` (`answerer.rs:406-410`). |
| I12 | Fall A, Folge und Zeitpunkte | PASS | `case_a_shows_searching_then_sources_then_starting_model`, `sources_come_before_the_first_counting_call`, `reading_progress_and_writing_pass_through_unchanged`. |
| I13 | Fall B | PASS | `case_b_starts_the_model_before_searching` |
| I14 | Fall allein aus dem Verlauf | PASS | `the_case_follows_from_the_history_alone` |
| I15 | Warten | PASS | `a_second_answer_waits_until_the_first_is_done` |
| I16 | Stufe der Frage, `max_tokens` | PASS | `every_call_uses_the_level_of_the_question`. P12 und P13 machen ihn rot. |
| I17 | Suche in `ask` | PASS | `ask_searches_hybrid_with_max_sources_and_the_rewritten_question` |
| I18 | Schwellen mit `>=` | PASS | `thresholds_include_the_value_itself` (nächstkleinerer `f32`, zwei Werte für `min_relevance`). Eigene Gegenprobe P10 (Treffer ohne `vector_score` relevant) wird rot. |
| I19 | Ohne relevanten Treffer | PASS | `without_a_relevant_hit_no_answer_call_and_a_fixed_text` (DE, EN, leerer Index, Fall A und B). |
| I20 | Hintere Quellen fallen weg | PASS | `trailing_sources_are_dropped_leading_ones_kept_none_skipped`: (a) 3.940 liegt zwischen 3.872 und 4.000, dazu (b) und (c). Hinweis H1: Der Grenzfall „genau gleich der Grenze“ ist nicht abgedeckt (P04 bleibt grün). |
| I21 | Kürzen der ersten Quelle | PASS | `the_first_source_is_shortened_if_none_fits` (längstes Stück, ≤ 20 Zählaufrufe, ganzer Chunk im Zitat), `if_not_even_a_start_fits_the_model_is_not_called`, `a_cancel_while_shortening_ends_at_once`. P05 (ohne „…“), P06 (nicht das längste Stück) und P16 (Reserve 64) machen sie rot. |
| I22 | Messung Chat-Vorlage je Stufe | NICHT TESTBAR | Braucht einen echten Server. Auf macOS fehlt `llama-server` mit Metal bis B5/B6 (ADR 0301), Messort ist nach ADR 0300 der M6. Der Test `real_models::i22_chat_template_tokens_per_level` ist geschrieben und meldet „übersprungen“. |
| I23 | Prompt nach F-I4, `temperature` `None` | PASS (Tokenlänge NICHT TESTBAR) | `the_prompt_has_instruction_numbered_sources_and_question` (Umlaute, ß, Tabelle, Zeilenumbrüche, `[`/`]` im Chunk, kein früherer Turn, `temperature` `None` für Antwort und Umformulieren) und `the_instruction_has_the_parts_of_adr_0195`. Teile selbst geprüft: Nur-Quellen-Regel, `[n]` und `[1][3]`, Satz ohne Marke, Sprachregel. Das Beispiel (Leuchtturm) steht in der System-Nachricht, ist als Beispiel gekennzeichnet, hat keinen Kopf `[n] … \| …` und nichts aus `corpus/`. Der Wortlaut steht nur in `src/prompt.rs`. Ein Abgleich per Skript zeigt beide Texte wörtlich im README (846 bzw. 319 Zeichen). Gegenproben P12, P13 und P15 (Verlauf im Prompt) machen den Test rot. Die Länge in Token mit echtem Modell fehlt, siehe I22. |
| I24 | Nur die umformulierte Frage im Prompt | PASS | `only_the_rewritten_question_stands_in_the_prompt` |
| I25 | Tabelle fester Zitatfälle | PASS | `fixed_cases_give_the_expected_text_and_citations`. P02 und P03 machen ihn rot. |
| I26 | `Done.text` gleich den geprüften Deltas, 500 erzeugte Texte | PASS | `generated_texts_always_give_a_valid_sequence`. Eigener Differenztest: 6.000 zufällige Texte (bis 40 Bausteine aus `[`, `]`, Ziffern, `,`, `-`, `–`, U+0020, U+3000, Tab, `^`, Klammern, Umlaut, `00`, Zahl über `u32`), zufällig geteilt, k = 1 bis 8 Quellen im Prompt, jede zweite Antwort `Failed`. Jede Folge ist gültig nach `answer_order_violation`, und kein Zitat liegt über k. Der Test lief 3× grün. Er erkennt P01, P02 und P03 (rot). Danach entfernt. Code-Vergleich mit `verify_citations`/`marker_numbers`/`trim_cut_marker` des Mocks: Die Regeln sind gleich, die Umsetzung inkrementell und linear. |
| I27 | Abgeschnittene Marke, keine Neunummerierung | PASS | `cut_markers_go_only_from_incomplete_answers`, `numbers_are_not_renumbered`. P01 (Leerzeichen nicht als Markenzeichen) macht ihn rot. |
| I28 | Auswahl des Verlaufs | PASS | `the_newest_whole_turns_within_the_budget_go_in_chronologically`, `if_not_even_the_newest_turn_fits_there_is_no_rewriting` |
| I29 | Umformulierungsaufruf und Ergebnis | PASS | `the_search_uses_the_trimmed_result_or_the_question`, `a_failing_rewriting_call_ends_before_the_sources` |
| I30 | Sehr lange Frage | PASS | `a_very_long_question_is_not_rewritten` (Kontext 5.120, 3.500 und 900 Token) |
| I31 | Abbruch in jeder Phase | PASS | `a_cancel_ends_every_phase_at_once` (Suche A/B, Zählen A/B, Umformulieren, Prompt-Zählen in B, ReadingSources A/B, Writing mit Backend, das das Token übergeht), `a_cancel_while_waiting_leaves_the_queue_at_once`, `a_token_cancelled_before_ask_ends_with_empty_sources`. P07 (Prompt-Zählen ohne Token) und P08 (Warten ohne Token) machen ihn rot. Unter der genannten Last gab es keine Meldung über 100 ms. |
| I32 | Fallenlassen | PASS | `dropping_a_running_answer_starts_the_next_and_drops_the_generation` (`Arc::strong_count`, `num_alive_tasks`), `a_stream_never_read_holds_its_place_until_dropped` |
| I33 | Reihenfolge nach Ausführung der Futures | PASS | `the_order_follows_the_execution_of_the_futures`, `a_new_question_does_not_overtake_a_waiting_one`. Code: `join` läuft im Rumpf des `async fn ask` und nicht im ersten Poll des Stroms. |
| I34 | 20 Fragen nie gleichzeitig | PASS | `twenty_answers_never_overlap` |
| I35 | Gemeinsame Schlange App und MCP | PASS | `app_and_mcp_share_the_queue_through_one_answerer`. Das README (Abschnitt „Warteschlange“) nennt dasselbe Exemplar und den Weg über die laufende App (Paket J). |
| I36 | Zwei Exemplare getrennt | PASS | `two_values_have_separate_queues`. Das README nennt das Warten im Backend ohne `Waiting`. |
| I37 | Fehler von Embedder, Index und Verlaufszählung | PASS | `retrieval_failures_end_with_empty_sources`, `a_failed_search_is_stored_as_a_turn_without_text` |
| I38 | Fehler beim Zählen, Start und im Strom | PASS | `generation_failures_keep_the_text_written_so_far`. P11 macht ihn rot. |
| I39 | Prompt über dem Kontext (K67) | PASS mit Testdouble, echter Teil NICHT TESTBAR | `a_prompt_over_the_context_ends_with_invalid_input` (Grenze 2.048, Startwerte, acht volle Quellen). Eigene Gegenprobe P11 (ein `Err` aus dem Strom endet als `Complete`) macht ihn und sechs weitere Tests rot. Der echte Teil `real_models::i39_…` braucht `llama-server` (ADR 0301, B5/B6). |
| I40 | Keine Inhalte in Meldungen | PASS | `messages_carry_no_content`, `component_messages_pass_unchanged`. Code: `message` ist `error.to_string()` der Komponente oder ein fester Text (`NO_SOURCE_FITS`, Meldungen zu Config und Eingaben ohne Inhalt). |
| I41 | Speichern über die Fassade | PASS | `every_done_is_stored_as_one_turn`, `no_sources_cancelled_and_failed_turns_are_stored_too`, `a_fallback_turn_is_saved_as_complete`. In `src/` kommt kein `Store` vor. |
| I42 | Vergleich mit dem Mock, 9 Abläufe | PASS | Die 7 Tests in `tests/mock_comparison.rs` sind grün und gelesen. Sie decken die Abläufe 1 bis 9 mit den genannten Feldern ab. P09 (Rückfall nie relevant) macht `flow_9` rot. Die Abweichungen in nicht genannten Feldern stehen im README. |
| I43 | Echte Modelle, Folgen, Fall B, Abbruch | NICHT TESTBAR | Braucht echte Modelle und `llama-server` mit Metal (ADR 0301, B5/B6). Messort ist der M6 (ADR 0300). Der Test ist geschrieben und meldet „übersprungen“. |
| I44 | Qualität an den 52 Fragen | NICHT TESTBAR | Echte Modelle, wie I43. Das Messprogramm `examples/measure.rs` ist vorhanden und nicht gelaufen. Im README stehen keine Werte. Der dort verlangte Text zu „in I gemessen, Phase 2 eingestellt, Katalog bei N“ ist vorhanden. |
| I45 | Messprotokoll | NICHT TESTBAR | Wie I44. |
| I45-mac | Messprotokoll auf dem M6 mit Metal | NICHT TESTBAR | `llama-server` mit Metal fehlt (`models.toml` ohne macOS-Archiv, ADR 0301, B5/B6). |
| I46 | CI-Teil ohne Variablen, Prüfsummen, „übersprungen“ | PASS | Im CI-Log stehen die drei Zeilen „…: übersprungen, RAGOXIDE_TEST_APP_MODELS_DIR ist nicht gesetzt“, die Tests bestehen. Eigene Probe mit gesetzten Variablen auf leere bzw. falsche Ordner: Der Test scheitert sofort mit klarer Meldung („… llama-server.exe cannot be read: no file“). Code: SHA-256 gegen `models.toml` vor der Nutzung (`tests/real/mod.rs:169-260`). |
| I47 | Tests für neue Logik, Gegenproben im Bericht | PASS | Der BERICHT führt 34 Gegenproben mit roten Tests auf, dazu begründete Auslassungen. Meine 16 eigenen Gegenproben sind unabhängig davon. Bis auf P04 wird jede rot. |
| I48 | fmt, clippy, test, doc, CI Windows | PASS (Lauf mit Variablen NICHT TESTBAR) | Siehe Prüfbefehle. Die CI auf `windows-latest` ist grün. Den Lauf `cargo test -p kb-rag` mit den Variablen aus F-I12 verhindert die fehlende Metal-Fassung von `llama-server` (ADR 0301). |
| I48-mac | CI zusätzlich auf `macos-latest` grün | NICHT TESTBAR | `.github/workflows/ci.yml` hat auf dem Branch und auf `origin/main` nur `runs-on: windows-latest`. Der Mac-Job ist eine Bauarbeit des Mac-Plans, Paket I darf `.github/` nicht ändern. Lokal auf macOS (M6) sind Workspace und Paket grün, das stützt das Kriterium, ersetzt aber den CI-Lauf nicht. |
| I49 | Robustheit, lineare Zitatprüfung, keine Lecks | PASS | `odd_input_does_not_panic`, `the_citation_check_grows_linearly`, `nothing_is_left_after_many_answers`. Eigene Zeiten in drei Läufen (Debug, unter Last): Fließtext 0,4–0,6 ms / 0,5–0,7 ms; Marken 24–33 ms / 173–177 ms (Faktor 5,3–7,5); nur `[` 7,5–7,8 ms / 72–74 ms (Faktor 9,3–9,8); ungültige Paare 4,2–4,3 ms / 42 ms (Faktor 9,8–9,9). Jeder Faktor liegt unter 20, jedes 1 MB unter 1 s. |
| I50 | README vollständig | PASS (Messwerte NICHT TESTBAR) | Gelesen: alle in I50 genannten Punkte sind vorhanden, auch Sampling aus `models.toml` (ADR 0254), Rückfall unsichtbar, Abweichungen vom Mock und Grenzen. Es fehlen die Länge der Anweisung in Token und das Messprotokoll. Das README benennt die Lücke und schätzt die Länge auf rund 190 bis 200 Token. Hinweis H3: Messort und macOS-Aussagen sind seit ADR 0300 veraltet. |
| I51 | BERICHT vollständig | PASS | Vorhanden sind: Gebautes, Tests je Datei, Abhängigkeiten mit Lizenz, `Cargo.lock`, Zeiten zu I05 und I49, 34 Gegenproben, Kandidaten F-I13 (1) bis (6) plus (7), Widersprüche, Offenes und „nicht geprüft“ mit Zitat-Beleg, Katalog, Referenzgerät, Fremdlast. Die Messwerte zu I22, I43 bis I45 fehlen mit Begründung. |
| I52 | Sprache, Doku, keine Pfade und Hinweise, UTF-8/LF, Temp-Ordner | PASS | `missing_docs` über die Workspace-Lints, `cargo doc -D warnings` grün. Suche nach Werkzeug- oder KI-Hinweisen, Benutzer-, Temp- und Sitzungspfaden in `kb-rag/`: kein Treffer. Keine Datei mit BOM oder CR (alle `git ls-files kb-rag` geprüft). Die Tests legen keine Ordner an. Englische Bezeichner und Kommentare, README und BERICHT deutsch, Prompt englisch (Test `is_ascii`). |
| I53 | Rückfall ohne Reranker | PASS | `a_failing_reranker_falls_back_in_ask_only` (a bis c, Fall A und B, `no_sources`, `search` ergibt `Model`), `a_fallback_turn_is_saved_as_complete`, `a_cancel_while_the_reranker_hangs_is_no_fallback`. P09 und P14 (Rückfall ohne Kürzen auf `max_sources`) machen ihn rot. |

### Festlegungen

- **F-I1 bis F-I11, F-I13:** durch die Kriterien oben abgedeckt, im Code nachgelesen. Ich habe keine Abweichung gefunden. Zur Auslegung im BERICHT, Widerspruch 5 (ohne Reranker zählt ein Treffer mit `rerank_score` nach `min_similarity`): Das entspricht F-I3, der Mock weicht ab, und I42 vergleicht den Fall nicht. Kein Befund.
- **F-I12:** PASS für den CI-Teil. Die Testdoubles sind in `tests/common/mod.rs` vorhanden.
- **F-I12-mac:** NICHT TESTBAR. `models.toml` hat noch kein macOS-arm64-Archiv (ADR 0301, B5/B6). `tests/real/mod.rs` prüft heute die Dateien des Windows-Archivs, darunter `llama-server.exe`, und braucht nach der Nacharbeit eine Anpassung (H2).

### Eigene Gegenproben

Jede Probe: eine Stelle in `kb-rag/src/` per `perl` geändert, `cargo test -p kb-rag --locked --tests --lib --no-fail-fast` (Zeitlimit 400 s), danach `git checkout -- <datei>`. P01 bis P03 liefen mit dem eigenen Differenztest im Baum. Am Ende ist `git status` sauber.

| Nr. | Bruch | Ziel | Ergebnis |
|---|---|---|---|
| P01 | Leerzeichen zählt nicht als Zeichen einer abgeschnittenen Marke | Zitate | rot: `cut_markers_go_only_from_incomplete_answers`, `generation_failures_keep_the_text_written_so_far`, Differenztest |
| P02 | Bei innerem `[` fällt das äußere `[…` weg statt Text zu bleiben | Zitate | rot: Unit `pieces_give_the_same_result_as_one_text`, `fixed_cases…`, `generated_texts…`, `the_citation_check_grows_linearly`, Differenztest |
| P03 | Führende Null ungültig (`[01]` bleibt Text) | Zitate | rot: `fixed_cases…`, `generated_texts…`, Differenztest |
| P04 | Budget: `tokens >= limit` statt `>` | Budget | **grün** (Testlücke, H1) |
| P05 | Gekürzte Quelle ohne „…“ | Kürzung | rot: `the_first_source_is_shortened_if_none_fits`, `a_cancel_while_shortening_ends_at_once`, `odd_input_does_not_panic` |
| P06 | Binärsuche nimmt nicht das längste passende Stück | Kürzung | rot: `the_first_source_is_shortened_if_none_fits` |
| P07 | Prompt-Zählen nicht gegen das Token | Abbruch | rot: `a_cancel_ends_every_phase_at_once`, `a_cancel_while_shortening_ends_at_once` |
| P08 | Warten in der Schlange nicht gegen das Token | Abbruch | rot: `a_cancel_while_waiting_leaves_the_queue_at_once` |
| P09 | Rückfall-Treffer nie relevant (Regel ohne Reranker nur ohne Reranker) | Relevanz | rot: `a_failing_reranker_falls_back_in_ask_only`, `flow_9_fallback_without_reranker` |
| P10 | Treffer ohne `vector_score` relevant | Relevanz | rot: `thresholds_include_the_value_itself`, `without_a_relevant_hit_no_answer_call_and_a_fixed_text`, `a_failing_reranker_falls_back_in_ask_only` |
| P11 | `Err` aus dem Generatorstrom (K67) endet als `Complete` | Prompt-Vertrag | rot: `a_prompt_over_the_context_ends_with_invalid_input`, `generation_failures_keep_the_text_written_so_far`, `flow_5_crash_after_three_words` und 4 weitere |
| P12 | `temperature: Some(0.7)` nur beim Umformulieren | F-I4/I23 | rot: `every_call_uses_the_level_of_the_question`, `the_prompt_has_instruction_numbered_sources_and_question`, `the_search_uses_the_trimmed_result_or_the_question` |
| P13 | `temperature: Some(0.7)` nur beim Antwortaufruf | F-I4/I23 | rot: `every_call_uses_the_level_of_the_question`, `the_prompt_has_instruction_numbered_sources_and_question` |
| P14 | Rückfall ohne Kürzen auf `max_sources` | Rückfall | rot: `a_failing_reranker_falls_back_in_ask_only` |
| P15 | Fragen des Verlaufs im Prompt der Antwort | ADR 0100 | rot: `the_prompt_has_instruction_numbered_sources_and_question` |
| P16 | Reserve 64 statt 128 Token | ADR 0204 | rot: `the_first_source_is_shortened_if_none_fits` |

### Hinweise (kein FAIL)

- **H1 Grenzfall des Budgets nicht getestet:** Mit `>=` statt `>` in `Shared::fit` (`answerer.rs:316`) bleiben alle Tests grün. Kein Test hat einen Prompt, der genau auf der Grenze 3.872 liegt. Das Verhalten im Code entspricht F-I5 („überschreitet“). Vorschlag: einen Fall mit Summe gleich der Grenze in `trailing_sources_are_dropped_leading_ones_kept_none_skipped` aufnehmen.
- **H2 Echte Tests auf dem M6:** (a) `tests/real/mod.rs` prüft heute das Windows-Archiv und `llama-server.exe` und muss nach B5/B6 auf das macOS-Archiv aus `models.toml` umgestellt werden (F-I12-mac). (b) `assert_no_server_left` sucht unter macOS mit `pgrep -x llama-server` jeden Prozess dieses Namens. Auf dem M6 lief während der Prüfung ein fremder `llama-server` aus Homebrew (nicht aus den Tests). Damit würden I43, I22 und I39 sowie das Messprogramm am Ende scheitern. Vorschlag: nur Kindprozesse bzw. Prozesse aus `RAGOXIDE_TEST_LLAMA_SERVER_DIR` zählen.
- **H3 Veraltete Aussagen seit ADR 0300/0301:** README („macOS: nicht im Umfang“, „nur auf dem Windows-Rechner messbar“), BERICHT („Messort: der Windows-Rechner“) und der todo-Eintrag aus `2e729bd` nennen Windows als Messort. Nach ADR 0300 ist es der M6 mit Metal. Bei der Nacharbeit für die Messung nachziehen.
- **H4 Verwaister Testprozess:** Im Worktree läuft seit 2026-12-20 ein Testprozess `target/debug/deps/search-41771b2866cae729 --skip real --quiet` (PID 48754). Er stammt nicht aus dieser Prüfung, vermutlich aus einer hängenden Gegenprobe des Baus („Test hängt, Zeitüberschreitung 300 s“). Ich habe ihn nicht beendet. Er sollte beendet werden.
- **H5 Zum I05-Testaufbau:** Der Test nutzt einen Generator, der zwischen den Stücken freigibt (BERICHT, Widerspruch 3). Meine Probe ohne diese Freigabe bleibt mit 25,6 ms unter der Grenze. Der Aufbau verdeckt also nichts.

### Nicht geprüft

- Alles mit echten Modellen und echtem Server (I22, I43, I44, I45, I45-mac, der echte Teil von I23, I39, I48 und I50, F-I12-mac). Auf macOS fehlt `llama-server` mit Metal bis zur Nacharbeit B5/B6 nach ADR 0301. Nach ADR 0300 werden diese Kriterien auf dem M6 gemessen, nicht unter Windows.
- I48-mac: Es gibt noch keinen CI-Job auf `macos-latest`.
- Windows lokal: nur über den CI-Lauf 51024268140.
- Die Gegenproben 1 bis 34 des BERICHTS habe ich nicht wiederholt. Meine eigenen P01 bis P16 decken die zentralen Regeln unabhängig davon ab.
- Ob ein Zitat die Aussage belegt, und der Fragenkatalog: gehören zu Paket N und Phase 2 (ADR 0202, ADR 0237).

## Mac-Nacharbeit B11 (2026-12-23)

Prüfer unabhängig vom Bau (ADR 0011), nichts korrigiert. Branch `mac-rag` bei `eddfa1d` gegen `origin/main` (`git diff origin/main...origin/mac-rag`). Grundlage: F-I12-mac, I45-mac, I48-mac in `docs/abnahme-kb-rag.md`, ADR 0300, 0301, 0303, 0304, Hinweise H2 und H3 oben.

**Urteil: PASS** für den Code-Teil. Messungen mit echten Modellen gehören zu B17 und sind NICHT TESTBAR.

### Umfang des Diffs

Geändert sind nur `kb-rag/tests/real/mod.rs`, `kb-rag/tests/real_models.rs`, neu `kb-rag/tests/server_processes.rs`, `kb-rag/examples/measure.rs`, README, BERICHT, `kb-rag/Cargo.toml` (`tempfile =3.27.0` unter `[dev-dependencies]`) und `Cargo.lock` (nur die Abhängigkeitsliste von `kb-rag`, kein neues Paket). Unter `kb-rag/src/` und in anderen Paketen keine Änderung: Die Bibliothek ist unverändert. Keine Werkzeug- oder Benutzerpfade im Diff.

### Kriterien

| Nr. | Gegenstand | Urteil | Beleg |
|---|---|---|---|
| F-I12-mac | Archiv der Plattform, Prüfsummen | PASS (Code), Lauf mit echtem Archiv NICHT TESTBAR | Auswahl wie in `kb-llm/tests/common/real.rs`: Laufzeit über `kb_llm::server_runtime_for_target`, Programm über `kb_llm::server_file(runtime, OS)`, kein eigenes Namensmuster. `verify_server` prüft die SHA-256 jeder Datei mit `archive` der gewählten Laufzeit. Eigene Läufe von `measure-rag`: leerer Ordner → „…/llama-b12359/llama-server cannot be read: no file (RAGOXIDE_TEST_LLAMA_SERVER_DIR must name the folder the archive llama-b12359-bin-macos-arm64.tar.gz is unpacked into)“; falsche Datei an der Stelle → „… does not match models.toml: SHA-256 e0d2…, expected 6859…“ mit demselben Hinweis; Ordner im Windows-Aufbau (`llama-server.exe`) → wird nicht akzeptiert, Meldung nennt das macOS-Programm. Das entpackte macOS-Archiv und die Modelle liegen nicht vor. |
| H2 (a) | Windows-Archiv und `llama-server.exe` | erledigt | siehe F-I12-mac. |
| ADR 0303 | Wächter | PASS | `RealEnv::get` sucht außerhalb von Windows `kb-llm-watchdog` neben dem Programm, `generator()` setzt `config.watchdog`. Eigene Probe: `measure-rag` mit gesetzten Variablen ohne gebauten Release-Wächter → klare Meldung mit Baubefehl („kb-llm-watchdog not found next to …/measure-rag; build it first with `cargo build -p kb-llm --bin kb-llm-watchdog` (add --release …)“). |
| H2 (b) | nur eigene Server zählen | PASS | siehe eigene Gegenproben unten. |
| I45-mac | Messprotokoll unter macOS | PASS für die Kopfzeilen und `-ngl`, Messwerte NICHT TESTBAR (B17) | Kopf: Prozessor (`machdep.cpu.brand_string`), Maschine mit RAM (`hw.model`, `hw.memsize`), System, Datum, Last, Zahl fremder `llama-server`. Nach den Antworten `-ngl`/`-ngld` aus der Befehlszeile des laufenden Prozesses (unter macOS der Wächter, der den Server mit seinen Schaltern startet, `kb-llm/src/server.rs:409-420`). `the_machine_line_names_model_and_memory` und `the_switch_value_comes_from_the_command_line` grün. Mit echtem Server nicht gelaufen. |
| I48-mac | CI auf `macos-latest` | NICHT TESTBAR | `.github/workflows/ci.yml` hat nur `windows-latest`; der Job auf `macos-latest` kommt mit B1 (`docs/mac-release-plan.md`). Lokal auf dem M6 alles grün (unten). |
| I48 | lokale Läufe und CI | PASS (ohne Variablen) | siehe „Eigene Läufe“; Lauf mit Variablen NICHT TESTBAR (B17). |
| H3 | Messort | PASS mit Hinweis H6 | README und BERICHT nennen den M6 mit 32 GB und Metal (ADR 0300, 0301) als Messort, macOS nicht mehr „außer Umfang“. |

### Eigene Gegenproben zur Prozessprüfung

Ersatzprozesse: Verweis `llama-server` → `/bin/sleep` in Ordnern mit Leerzeichen im Scratchpad. Für die Proben lag kurz eine eigene Testdatei in `kb-rag/tests/`, die `tests/real/mod.rs` einbindet; danach gelöscht, `git status` sauber. Den LaunchAgent `local.llama-server` habe ich nicht angefasst (lief während der Prüfung nicht, Port 8081 frei).

| Nr. | Aufbau | Erwartung | Ergebnis |
|---|---|---|---|
| Q1 | fremder `llama-server` (über eine beendete Shell gestartet, Eltern-PID 1), keine Variable | nicht eigen, `foreign_servers() = 1`, `assert_no_server_left` besteht sofort | wie erwartet |
| Q2 | zusätzlich eigenes Kind `llama-server` | `server_pids` = [Kind], fremder nicht enthalten; `assert_no_server_left` scheitert nach 10 s | wie erwartet (Panik nach 10,1 s) |
| Q3 | Kind beendet, fremder läuft weiter | `assert_no_server_left` besteht | wie erwartet |
| Q4 | Enkel: `sh` als Kind, darunter `llama-server` | Enkel zählt (Abstammung, wie Server unter dem Wächter) | wie erwartet |
| Q5 | `RAGOXIDE_TEST_LLAMA_SERVER_DIR` auf einen Ordner mit `llama-b12359/llama-server`; daraus ein verwaister Prozess, dazu ein zweiter `llama-server` aus anderem Ordner | nur der aus der Variable zählt | wie erwartet (`server_pids` = [verwaister], `foreign_servers` = 1) |

`ps -o comm=` zeigt unter macOS den Pfad wie beim Start übergeben (auch mit Leerzeichen, auch über einen Verweis), deshalb greift die Schreibweise „wie gegeben“ aus `program_spellings`.

### Eigene Läufe (Mac M6, `TMPDIR=/tmp/p11-6355`)

- `cargo fmt --all --check`: sauber.
- `cargo clippy --workspace --all-targets --locked -- -D warnings` und `cargo clippy -p kb-rag --all-targets --all-features --locked -- -D warnings`: sauber.
- `cargo test --workspace --locked`: 1.084 bestanden, 0 gescheitert, 4 ignoriert; kein zeitabhängiger Fehler. `server_processes`: 10 von 10 grün; `real_models`: drei Mal „übersprungen, RAGOXIDE_TEST_APP_MODELS_DIR ist nicht gesetzt“.
- `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked`: sauber.
- `measure-rag` (Release) ohne Variablen: „measure-rag: übersprungen, RAGOXIDE_TEST_APP_MODELS_DIR ist nicht gesetzt“ und „Die Messung braucht … (F-I12); nichts gemessen.“, Exit 0; nur mit Modellvariable: nennt `RAGOXIDE_TEST_LLAMA_SERVER_DIR`. Falsche Variablen: Meldungen unter F-I12-mac und ADR 0303 oben. Alle Meldungen nennen Pfad, Ursache und Abhilfe.
- CI 51356808413 auf `eddfa1d` (`windows-latest`): beide Jobs grün; `server_processes` 9 von 9 (der Test zum Wächter ist dort ausgeschaltet), auch mit den Ersatzprozessen über `PING.EXE`; `real_models` dreimal „übersprungen“.

### Hinweise (kein FAIL)

- **H6 Restsatz im BERICHT:** `kb-rag/BERICHT.md:252` sagt noch über `b12359` „dieses ist ein Windows-Build“. Seit B5/B6 führt `models.toml` das macOS-Archiv; der Satz sollte lauten, dass das entpackte macOS-Archiv fehlt (wie in Zeile 86).
- **H7 Mindestzahl Serverdateien:** `kb-llm/tests/common/real.rs` verlangt mindestens drei geprüfte Serverdateien (`checked < 3`), `kb-rag/tests/real/mod.rs::verify_server` nicht. Heute ohne Folge, weil `server_program` vorher das Programm verlangt und `models.toml` mehrere Dateien führt.
- **H8 Gleicher Ordner wie der LaunchAgent:** Ein Prozess, dessen Programm der Server aus `RAGOXIDE_TEST_LLAMA_SERVER_DIR` ist, zählt als eigen (gewollt, für verwaiste Server). Zeigt die Variable auf denselben entpackten Ordner, aus dem der LaunchAgent `local.llama-server` startet, scheitern Tests und Messung nach 10 s. Für B17 einen eigenen Ordner nehmen oder den Dienst vorher anhalten.

### Nicht geprüft

- Alles mit echten Modellen und echtem Server (I22, I39 echter Teil, I43, I44, I45, I45-mac, I48 mit Variablen, `-ngl all` am laufenden Server): Modelle und entpacktes macOS-Archiv liegen nicht vor; Messung in B17.
- I48-mac: kein CI-Job auf `macos-latest` vor B1.
- Windows lokal: nur über CI 51356808413.
- Die Gegenproben des BERICHTS zur Prozessprüfung habe ich nicht wiederholt; Q1 bis Q5 decken die Regel unabhängig ab.
