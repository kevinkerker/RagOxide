# Bericht Paket N: `kb-cli` und `kb-eval`

Bau nach `docs/abnahme-kb-cli-eval.md` Fassung 2 (ADR 0226 bis 0237), Branch `paket-n-kb-cli-eval` von `main` (3d06d93), Stand 2026-12-12, nachgearbeitet nach dem ersten Prüfdurchgang am selben Tag (Abschnitt „Nacharbeit nach dem ersten Prüfdurchgang“). Phase 1: nur gegen die Mocks und Testdaten aus `kb-core` und eigene Testdoubles (ADR 0228). Nicht committet (ADR 0110).

## Was gebaut wurde

**`kb-cli`** (Bibliothek und Programm): Befehle `ingest`, `search`, `ask`, `status` über `KnowledgeBase`, Text oder JSON-Zeilen (`--json`), `--output`, `--data-dir`. Die Bibliothek nimmt eine `Factory` und eine `Console`, schreibt über einen eigenen Ausgabe-Thread (Rückrufe geben nur in einen Kanal weiter), behandelt eine geschlossene Pipe ohne Panik und gibt den Exit-Code zurück. Das Programm verdrahtet hinter dem Feature `mock` die Mocks nach `app/src/mock.rs` und verbindet Strg+C mit dem Token. Module: `lib.rs` (Kommandozeile, Fabrik, Fehler und Exit-Codes), `commands.rs` (die vier Befehle), `format.rs` (Fundstellen, A1, Auszug), `output.rs` (Ausgabe-Thread, `BrokenPipe`).

**`kb-eval`** (Bibliothek und Programm): `run` (Katalog und Manifest prüfen, Korpus gegen SHA-256 prüfen, Laufdaten, Datenordner mit Fassung, Einlesen, Such- und Antwortdurchgänge, Abgleich F-N8, Kennzahlen F-N9, `run.json` und `summary.md` atomar) und `compare`. Module: `catalog`, `matching`, `passes`, `metrics`, `report`, `compare`, `fsutil`, `system`, `output`. Testkatalog mit Sollwerten unter `kb-eval/testdata/`.

READMEs: `kb-cli/README.md`, `kb-eval/README.md`.

## Nacharbeit nach dem ersten Prüfdurchgang

Erster Prüfdurchgang (`docs/pruefung/kb-cli-eval.md`): PASS für Phase 1 ohne Blocker, mit den Vorschlägen V1 bis V7 und den Fragen F1 bis F3. Umgesetzt:

- **V1:** `kb-eval/README.md` (Suchplan) und N22 in diesem Bericht an den Code angepasst: Bei `rerank_candidates` 10 gibt es einen Aufruf mit 10, ohne @20.
- **V2:** Lizenz von `unicode-normalization` im README: „(MIT OR Apache-2.0) AND Unicode-3.0“.
- **V3 / F1 (Entscheidung der Nacht):** `run.json` enthält je Frage den Fragetext (`questions[].question`), wie F-N10 und das README sagen. Er stammt aus dem Katalog im Repo und ist kein Chunk-Text; `summary.md` bleibt ohne Texte. Test: `run_data_is_complete_and_free_of_personal_data` vergleicht den Text aller zehn Fragen mit dem Katalog.
- **V4 / F3 (Entscheidung der Nacht):** `kb-cli --output` prüft zuerst die Eingaben (leerer Text; Werte der Optionen prüft schon `clap`) und öffnet erst danach die Ausgabe. Geschrieben wird in eine temporäre Datei im selben Ordner, die nur bei Exit 0 oder 3 per `rename` an die Stelle der Zieldatei tritt; bei Bedienfehler, Fehler oder Abbruch wird sie gelöscht, die alte Datei bleibt vollständig. Mit `--output` steht ein Fehler deshalb nur auf stderr. Test: `output_file_is_replaced_only_by_a_result`. Dazu A10: Der Kaltstart der Antworten hängt an der ersten Antwort mit `Delta`; Einheitstest `the_cold_start_is_the_first_answer_with_a_delta`.
- **V5:** Das Lastfenster wartet in Schritten von höchstens 20 ms gegen das Token; `load_window_ms` in den Laufdaten nennt die tatsächlich gemessene Dauer. Ein Abbruch im Fenster oder bei der Prüfung der Korpusdateien schreibt `run.json` und `summary.md` mit `complete: false` und Fehlerart `cancelled` in den Ordner der ersten Variante, ohne Verdrahtung und Durchgänge; der Datenordner wird nicht angefasst. Ein Abbruch beim Lesen von Konfiguration, Katalog und Manifest schreibt nichts, Begründung: Ohne geprüften Katalog gibt es nichts, was das Ergebnis beschreiben könnte (SHA-256 von Katalog und Manifest, Fragen), und das Lesen dauert nur Millisekunden; das Token wird danach sofort abgefragt. Test: `cancel_in_the_load_window_ends_it_and_marks_the_result`.
- **V6:** neue Tests `each_mode_has_a_pass_and_only_the_first_search_is_cold` (G11: `--modes` mit drei Modi, Kaltstart einmal je Variante wie gebaut), `evidence_in_sources_needs_every_part` (G14), `a_closed_pipe_stops_the_work` (G19) und `json_events_equal_the_sent_events` (N13: `AnswerEvent` und `ScopeEvent` aus `--json` gleich den gesendeten). Die Angabe „je Modus ein Durchgang“ bei N22 stützt sich jetzt auf den G11-Test.
- **V7:** `BuildRequest` trägt `ui_language` des Laufs; die Mock-Fabrik setzt sie bei jedem Bau, weil ihr Speicher den Prozess nicht überlebt. Ein dauerhafter Speicher (Phase 2) behält die Sprache aus dem frischen Datenordner, eine andere Sprache verlangt dort `--reingest` (N27). Test im Programm: `every_build_sets_the_language_of_the_run` (läuft nur mit Feature `mock`, also in `cargo test -p kb-eval --all-features`, nicht in `cargo test --workspace`). Nicht geändert: die Meldung „ingest cancelled“ auf stderr bei geschlossener Pipe (kosmetisch; sachlich richtig, die Arbeit endet über das Token).
- **F2:** Wir folgen der Lesart des Prüfers. N13 meint nur Fehler des Aufrufs. `ask` mit Ausgang `Failed` und `ingest` mit `failed`-Dateien stehen im Ereignis bzw. in der Abschlusszeile, mit Exit 3 und ohne `kind: error`. Keine Änderung.

Die Gegenproben zur Nacharbeit stehen im Abschnitt „Gegenproben“ (die letzten 12 Zeilen, alle rot).

## Tests

Alle mit `cargo test -p kb-cli -p kb-eval --all-features` grün:

| Ziel | Tests |
|---|---|
| `kb-cli` Einheitstests (`format`) | 3 |
| `kb-cli/tests/ingest.rs` | 4 |
| `kb-cli/tests/output.rs` | 8 |
| `kb-cli/tests/search_ask.rs` | 8 |
| `kb-eval` Einheitstests (`matching`, `metrics`, `passes`, `fsutil`, `system`, `report`) | 13 |
| `kb-eval` Programm (`main.rs`, Mock-Fabrik) | 1 |
| `kb-eval/tests/catalog.rs` | 4 |
| `kb-eval/tests/matching.rs` | 7 |
| `kb-eval/tests/run.rs` | 17 |
| **zusammen** | **65** |

Workspace-weit: siehe Abschnitt „Prüfläufe“.

## Kriterien

### Aufbau und Regeln der Phase 1

- **N01** Diff gegen `main` nur unter `kb-cli/`, `kb-eval/` und `Cargo.lock`. `git status` zeigt nur diese Pfade. Änderungen am Lock: Abschnitt „Cargo.lock“.
- **N02** `cargo tree -p kb-cli -e normal` und `-p kb-eval -e normal`: aus dem Workspace nur `kb-core`, ohne Feature `mock`; mit `-e dev` außer `kb-core` kein Crate des Workspace. Die Mocks nutzen nur `src/main.rs` (Feature `mock`, nicht Standard) und die Tests; beide Programme mit `required-features = ["mock"]`. `cargo build -p kb-cli -p kb-eval` ohne Feature baut fehlerfrei und überspringt die Programme. Suche nach `kb_core::mock` in den Bibliotheken: kein Treffer.
- **N03** Feste Versionen: `clap =4.6.10`, `sysinfo =0.40.4`, `tokio =1.54.1`, `tempfile =3.27.0`; übrige über `workspace = true` und `Cargo.lock`. Zweck und Lizenz in den READMEs und unten. `cargo deny check licenses sources bans`: „bans ok, licenses ok, sources ok“ ohne Änderung an `deny.toml`; keine Meldung zu den neuen Crates. `cargo deny check advisories` ist rot wie auf `main` (serde_json 1.0.154, dazu als zurückgezogen gemeldet serde, serde_core, serde_derive); keine Meldung betrifft eine neue Abhängigkeit, nicht angefasst.
- **N04** Suche nach `gemma`, `qwen`, `bge`, `gte`, `embeddinggemma`, `gguf`, `onnx`, `b12359` (ganze Wörter) und nach 40- und 64-stelligen Hexfolgen in `kb-cli/src` und `kb-eval/src`: kein Treffer. Modelle nennt nur `Wiring` der Fabrik. Prüfsummen stehen nur in `kb-eval/testdata/manifest.toml` (Testdaten).
- **N05** `git diff main -- kb-core corpus models.toml` leer. Änderungsanträge und Katalog: eigene Abschnitte.
- **N06** `kb-cli`: `callbacks_do_not_wait_for_a_slow_reader` (stdout braucht 200 ms je Schreibvorgang, ein Ingestor-Wrapper misst jeden `ProgressCallback` und `ScopeCallback`; höchstens 5 ms; alle Zeilen in der Reihenfolge der Ereignisse). `kb-eval`: gleichnamiger Test in `run.rs` mit langsamem stderr. Messwerte unten. Kein `block_on`, keine Laufzeit in den Bibliotheken: Suche nach `block_on`, `Runtime` und `tokio::` in `src/` ohne `main.rs` ergibt keinen Treffer; `tokio` nutzen nur die Programme.

### Kommandozeile

- **N07** `ingest_reports_every_file_and_counts`: sieben `indexed` mit Chunks, Exit 0; zweiter Aufruf sieben `unchanged`; `--mode full` erhöht `MockFiles::hash_count` um sieben; Zähler gleich den Zeilen; zwei Ordner ergeben genau einen `sync`; `Ablage` und `.\Weitere` mit aktuellem Verzeichnis `C:\` werden absolut übergeben.
- **N08** `ingest_with_errors_and_status`: `kaputt.pdf` (vom `MockParser` unbekannt) als `failed … parse: …`, übrige eingelesen, `C:\Fehlt` als `folder unavailable … not_found`, Exit 3; `FailingStore` mit `Error::Store` ergibt `error: store: …` auf stderr, Exit 1.
- **N09** `search_output_is_the_facade_result` (JSON-Treffer gleich `KnowledgeBase::search` mit derselben Anfrage; die vom Programm gestellte `SearchRequest` mit `--mode`, `--limit`, `--document` zeichnet ein `Answerer`-Wrapper auf und vergleicht sie), `search_shows_every_anchor_variant` (`page 1, page 2`, `slide 2 (notes)`, `sheet Budget B3:D5`, `paragraph`, `page 1` des Bilds), `usage_errors_never_call_the_factory` (leerer Text, `--limit 0`, `--limit 101` u. a. mit einer Fabrik, die bei Aufruf panikt: Exit 2).
- **N10** `ask_streams_on_stderr_and_prints_the_checked_answer` (Generator „erstes Wort, dann Tor“: Terminal ja/nein; stdout bis `Done` leer; Rohmarke `[1, 3]` auf stderr, `[1][3]` auf stdout, `[9]` ohne Quelle entfernt; Quellen mit Vertragsnummer), `ask_outcomes_and_level` (`no_sources` mit festem Hinweis und 0; `Failed` mit 3 und `generator`; `without_model` mit 1 und `model_missing` vor dem Strom; `--level` an Generator und Fassade unverändert).
- **N11** (a) `cancel_while_writing_prints_the_checked_part` (Abbruch nach dem ersten Delta, Ende nach höchstens 1 s, geprüfter Teiltext und `Outcome: cancelled`, 130); (b) `cancel_while_the_backend_stalls` (`GatedGenerator::stalling`, leerer Text, `cancelled`, 130); (c) `cancel_while_waiting_searching_and_building` (Waiting hinter einer laufenden Frage, Searching mit `GatedEmbedder`, `search`, wartende Fabrik: 130 ohne Ergebnis); (d) `cancel_during_ingest` (`EndlessEmbedder`, 130, letzte JSON-Zeile Fehler `cancelled`, danach keine Zeile mehr); (e) `fsutil::tests::atomic_write_keeps_the_old_file_on_error` (Schreiber bricht mitten in der Datei ab, die alte Datei bleibt vollständig, keine temporäre Datei bleibt) und `cancel_writes_an_incomplete_result`; (f) `cancel_in_the_load_window_ends_it_and_marks_the_result` (Fenster 60 s, Abbruch nach 300 ms: Ende in unter 10 s, 130, `run.json` mit `complete: false`, Fehlerart `cancelled`, ohne Verdrahtung und Durchgänge, Datenordner unberührt); (g) `kb-cli --output`: `output_file_is_replaced_only_by_a_result` (alte Datei bleibt bei Bedienfehler, auch mit `--json`, bei Fehler der Fabrik und nach Abbruch, ohne liegengebliebene temporäre Datei; Exit 0 und 3 ersetzen sie). Strg+C: `main.rs` beider Programme (erstes Strg+C löst das Token, zweites beendet mit 130) und README; **die Prüfung von Hand in einer Konsole steht beim Prüfer aus.**
- **N12** `ingest_with_errors_and_status`: sieben `indexed`, ein `failed` mit Kategorie und Meldung, überwachte Ordner und Ausschlüsse, Zahlen gleich `KnowledgeBase::documents`.
- **N13** `json_lines_carry_the_serde_forms`: jede Zeile JSON (`json_lines` liest jede Zeile mit `serde_json`); `IngestEvent`s aus der Ausgabe gleich den gesendeten in derselben Reihenfolge, `ScopeEvent`, `SearchHit`, `DocumentRecord` gleich den Werten der Fassade, `AnswerEvent`s bestehen `answer_order_violation`; `json_events_equal_the_sent_events` vergleicht `ScopeEvent`s (auch `FolderUnavailable`) und `AnswerEvent`s der Ausgabe auf Gleichheit mit den gesendeten, aufgezeichnet an `Watched` bzw. am Strom des `Answerer`; `search`/`status` je eine Zeile; Abschlusszeilen mit Zählern und Dauer; Fehler als letzte Zeile mit Kategorie.
- **N14** `characters_and_output_file`: Frage mit Umlauten, ß, Emoji und U+202E kommt unverändert im Prompt an; stdout gültiges UTF-8 (`Buffer::text` scheitert sonst); `--output` ohne BOM, nur LF, auch für JSON, atomar (N11 g). Kein stdin: `Environment` hat keinen Eingabestrom, das Programm liest nie von stdin (Code). README nennt `--output` für PowerShell 5.1.
- **N15** `exit_codes` (0, 2, 3 bei `ingest` und `ask` mit `Failed`, 1, 130), `a_closed_pipe_ends_quietly` (`BrokenPipe` nach der ersten Zeile bei `search`, `ingest`, `ask --json`: Exit 0, keine Panik, kein Fehler auf stderr, keine weiteren Schreibversuche), `a_closed_pipe_stops_the_work` (`ingest` mit einem Embedder, der nur über das Token endet, und einer Pipe, die nach der ersten Zeile schließt: endet in unter 10 s mit 0). Tabelle im README. Gegenprobe „`ask` mit `Failed` liefert 0“: rot.
- **N16** `ask_outcomes_and_level` (`MockStore::chats` leer, `Settings` unverändert nach `--level thorough`); `kb-eval`: `ingest_and_data_folder` (Lauf mit `--answers --level thorough`: keine Chats, `answer_level` Fast, nur Ordner und `ui_language` geändert, `color_scheme` auf dem Standard).
- **N17** `data_folder_and_build_errors`: `--data-dir daten` geht als `C:\daten` an die Fabrik; ohne Option `None` und Hinweis „kept in memory only“; `Error::ResourceBusy` ergibt 1 und Hinweis auf laufende App und `--data-dir`, `Error::Store` mit dem alten Text keinen Hinweis (nachgezogen mit `kb-core` Fassung 13, ADR 0280); fehlende Modelle mit Rollen ergeben 1; `Error::Config` ergibt 2. Teil mit echter Kette: Phase 2.

### Messung: Katalog und Abgleich

- **N18** `the_corpus_catalogue_reads_as_in_the_file` (19 Dokumente, 50 Fragen, 44 beantwortbar, 72 Belegstellen, 9 Fehlstellen; je Frage `id`, Sprache, Art, Merkmale, Teile und Anker gegen eine unabhängige Lesung des TOML), `errors_name_file_question_and_field` (veränderte Kopien in temporären Ordnern: `schema_version`, unbekanntes Feld, Dokument nicht im Manifest, Anker passt nicht zum Format, falsche SHA-256 einer Korpusdatei; jeweils Datei, Frage und Feld in der Meldung).
- **N19** `format_rules_table` (feste Fälle für Seite inkl. zwei Seiten und Bild, Folie mit/ohne Notizen inkl. en-19-Fall, Blatt und Bereich mit `B3`, `B3:D5` gegen `D5`, `AA10`, anderem Blatt und angrenzendem Bereich, Überschriftenpfad mit Normalisierung, Zusatzelementen und vertauschter Reihenfolge, anderes Dokument), `only_files_below_the_corpus_folder_belong_to_it`, `tracked_changes_count_like_their_original` (9E wie Nr. 8, gekennzeichnet; anderer Anker passt nicht; kein anderes Dokument statt Nr. 8), Einheitstests `a1_is_zero_based_and_inclusive`, `normalisation_follows_the_catalogue`.
- **N20** `found_needs_every_part_and_the_rank_is_the_worst_part` (Teil 1 auf Rang 2, Teil 2 auf Rang 7: Rang 7, gefunden @10, nicht @5; Alternativen einzeln), `unanswerable_questions_are_not_in_the_hit_rate`.
- **N21** `search_metrics_match_the_hand_computed_values`: Testkatalog über Mock-Einlesen und festen `Answerer` (Auslegung A1); @1 2/7, @5 3/7, @8 4/7, @10 5/7 mit Schwelle 7 und Wilson 35,89 % bis 91,78 %, @20 6/7, MRR@10 0,393424, je Sprache, Art, Merkmal. Feste Zahlen 40/44 und 38/44 in `wilson_matches_the_fixed_numbers`. Sollwerte und Rechnung: `kb-eval/testdata/expected.md`.

### Messung: Durchgänge

- **N22** `search_plan_calls_follow_n22` (aufzeichnender `Answerer`: mit Reranker und `rerank_candidates` 20 ein Aufruf mit 20; mit 10 ein Aufruf mit 10, ohne @20; ohne Reranker je k ein Aufruf), Einheitstest `plan_follows_n22`; je Modus ein Durchgang: `each_mode_has_a_pass_and_only_the_first_search_is_cold` (`--modes hybrid,vector,full-text`: 30 Suchen mit den drei Modi in dieser Reihenfolge, drei Durchgänge). Gegenprobe „@10 aus der 20er-Liste bei `rerank_candidates` 10“: rot.
- **N23** `answer_metrics_match_the_hand_computed_values`: Reihenfolge des Katalogs, je Frage ein `ask` ohne Chat in der Stufe; Ereignisarten, Quellen mit Kennung, Dokument und Anker, `Done.text`, Zitate mit Nummer, Chunk und Abgleich, Ausgang, Zeiten; eine Frage mit `Failed` und eine mit Fehler vor dem Strom stehen mit Kategorie im Ergebnis, Exit 3. „Belege in Sources“ verlangt alle Teile: Einheitstest `evidence_in_sources_needs_every_part`.
- **N24** derselbe Test: Zitate 8, auf Belegstelle 5/8 mit Schwelle 8; Fälle gleicher Teil, anderer Teil (passt), andere Frage und Fehlstelle (passt nicht), Zitat auf unbeantwortbare Frage (im Nenner), doppelte Marke (ein Zitat), `Cancelled`/`Failed` (nicht im Nenner). 95/100 in `wilson_matches_the_fixed_numbers`. Kein Befehl `rate`: `usage_errors` erwartet für `kb-eval rate` Exit 2. Gegenprobe „nur Dokument statt Anker“: rot.
- **N25** `times_with_cold_start_apart`: Embedder wartet je Anfrage 200 ms, `GatedGenerator::loading` öffnet nach 400 ms beim ersten Laden; Suche und Zeit bis `Sources` um 200 ms, erstes Delta kalt um 600 ms und warm um 200 ms, je innerhalb 100 ms (Variable `KB_EVAL_TIME_TOLERANCE_MS` für Fremdlast); Kaltstart getrennt. `each_mode_has_a_pass_and_only_the_first_search_is_cold`: nur die erste Suche der Variante ist kalt, der erste Modus hat 9 übrige Werte, die anderen keinen Kaltstart und 10; `the_cold_start_is_the_first_answer_with_a_delta`: eine Antwort ohne `Delta` vorne verschiebt den Kaltstart auf die erste mit `Delta` (A10). Messwerte unten.
- **N26** `answer_metrics_match_the_hand_computed_values`: drei unbeantwortbare Fragen mit `no_sources`, vollständiger Antwort ohne Zitat und Zitat auf eine Fehlstelle; richtig 2/3, Fehlstelle in Quellen 2/3, zitiert 1/3; kein Zielwert.
- **N27** `ingest_and_data_folder` (Korpusprüfung, `ui_language` im frischen Ordner, Endzustand und Dauer je Datei, andere `ui_language` ohne `--reingest` Exit 2 mit Hinweis, mit `--reingest` neu, Ordner ohne Kennzeichen wird abgelehnt), `questions_whose_evidence_is_not_indexed_are_marked`.
- **N28** `run_data_is_complete_and_free_of_personal_data` (alle Felder aus F-N12, Fragetext aller zehn Fragen gleich dem Katalog, SHA-256 von Katalog und Manifest, keine `:\`, kein `COMPUTERNAME`, kein `USERNAME`), `cancel_writes_an_incomplete_result` (`complete: false` mit den fertigen Fragen, 130).
- **N29** `compare_two_runs` (zwei Läufe mit `max_sources` 8 und 3: beide Werte und Differenz in Prozentpunkten, neu/nicht mehr gefunden, geänderte Zitatzahlen, Unterschiede in `PipelineConfig`; anderer Katalog: Warnung und nur gleiche Fragen; unbekannte `schema_version`: abgelehnt). `run.json` und `summary.md` ohne Chunk-Texte (`summary.md`); `run.json` enthält `Done.text` für die wahlweise Stichprobe (F-N10).
- **N30** `two_search_passes_give_the_same_lists`, `repeats_share_one_denominator` (`--repeat 3`, je Wiederholung 5/8, 5/9, 5/8, zusammen 15/25, Mittel, Kleinst- und Größtwert; kein Textvergleich). Teil mit echter Kette: Phase 2.
- **N31** `config_and_plan` (`--config` mit fehlenden Feldern, ungültige Dateien und `Error::Config` der Fabrik mit 2 und Text, `--models` mit SHA-256 in den Laufdaten, `--plan` mit drei Varianten, eine ändert `chunk_max_tokens`: Modi `fresh`, `reused`, `fresh`, also genau zwei Einlesevorgänge; Bezeichnung des Baus im Ergebnis).
- **N32** `report_over_the_corpus_catalogue`: alle 19 Dateien `failed` mit `parse` („no mock document for …“), 50 Fragen, keine gefunden, `run.json` und `summary.md`, erste Zeile „Built with the mocks of kb-core (Phase 1): the values say nothing about the app.“, Fortschritt „question 50 of 50“ auf stderr, Exit 3, unter 60 s.

### Tests, Doku, Bericht

- **N35** Alle Tests laufen ohne echte Kette; es gibt keine Tests mit echter Kette (ADR 0228).
- **N36** Gegenproben: Abschnitt unten, alle rot.
- **N37** Abschnitt „Prüfläufe“.
- **N38** `ten_thousand_questions_read_in_five_seconds`, `hostile_question_text_does_not_panic` (1 MB, NUL, Steuerzeichen, Zeichen der Schreibrichtung), `large_answers_are_evaluated_in_linear_time` (1 MB, 20.000 Marken, Faktor höchstens 20), `a_heading_path_of_a_thousand_elements_does_not_panic`. Temporäre Ordner über `tempfile` (auch nach Panik entfernt).
- **N39**, **N40** READMEs. **N41** dieser Bericht.
- **N42** Bezeichner, Dateinamen, JSON-Schlüssel und Kommentare englisch, README und Bericht deutsch. `RUSTDOCFLAGS=-D warnings cargo doc -p kb-cli -p kb-eval --no-deps` sauber; `missing_docs` gilt über die Workspace-Lints und ist in `cargo clippy -D warnings` ein Fehler. Suche nach Werkzeug- und Herstellernamen, Benutzer-, Temp- und Sitzungspfaden in `kb-cli/` und `kb-eval/`: kein Treffer. Alle neuen und geänderten Textdateien UTF-8 ohne BOM mit LF (geprüft).

## Messwerte

Rechner: Intel Core Ultra 7 155H, 16 Kerne, 22 Threads, 31,6 GB, Debug-Bau. Fremdlast (ADR 0187): weitere Agenten arbeiteten gleichzeitig. Die Werte stammen aus dem Lauf `cargo test -p kb-cli -p kb-eval --all-features -- --nocapture` der Nacharbeit; die Prozessorlast des ganzen Rechners lag ohne eigene Prozesse unmittelbar davor bei 43 bis 68 % (fünf Proben `Win32_Processor.LoadPercentage`). In Klammern die Werte des Baus unter 20 bis 34 % Last.

| Kriterium | Messung | Wert |
|---|---|---|
| N06 `kb-cli` | längster Rückruf beim Einlesen, stdout 200 ms je Zeile (Grenze 5 ms) | 17,7 µs, Lauf 1,80 s (12,5 µs) |
| N06 `kb-eval` | längster Rückruf, stderr 200 ms je Schreibvorgang (Grenze 5 ms) | 11,6 µs, Lauf 4,96 s (5,1 µs) |
| N25 | Suche Median / Quellen Median / erstes Delta kalt / warm (Soll 200 / 200 / 600 / 200 ms, ± 100 ms) | 209,7 / 209,3 / 620,8 / 209,7 ms (206,4 / 208,1 / 614,8 / 208,7) |
| N32 | Lauf über den Katalog mit Antworten (Grenze 60 s) | 1,86 s (1,29 s) |
| N38 | 10.000 Fragen lesen (Grenze 5 s) | 1,14 s (0,92 s) |
| N38 | Auswertung 100 KB / 1 MB, Faktor (Grenze 20) | 0,052 s / 0,573 s, 11,1 (9,5) |

## Gegenproben (N36)

Je Regel eine Zeile im Code kurz gebrochen, den genannten Test laufen lassen, zurückgesetzt (Skript, jede Änderung einzeln). Alle 43 Gegenproben (31 beim Bau, 12 bei der Nacharbeit) machen den Test rot; die Quellen sind danach unverändert.

| Regel | Bruch | Roter Test |
|---|---|---|
| Seite | Seitenzahl nicht verglichen | `format_rules_table`, `large_answers_are_evaluated_in_linear_time` |
| Folie | Foliennummer ignoriert | `format_rules_table` |
| Folie in Notizen | `in_notes` ignoriert | `format_rules_table` |
| Blatt | Blattname ignoriert | `format_rules_table` |
| Zellbereich | nur Zeilenanfang verglichen | `format_rules_table` |
| angrenzende Bereiche | Überlappung um eins erweitert | `format_rules_table` |
| Überschriften in Reihenfolge | Reihenfolge ignoriert | `format_rules_table`, `a_heading_path_of_a_thousand_elements_does_not_panic` |
| Überschriften nur mit Absatzanker | jeder Anker zugelassen | `format_rules_table` |
| Normalisierung U+00AD | weiches Trennzeichen bleibt | `normalisation_follows_the_catalogue` |
| Normalisierung NFC | ohne NFC | `format_rules_table` |
| A1-Umrechnung | 1-basiert statt 0-basiert | `format_rules_table` |
| nur Korpusordner | Ordnerprüfung entfernt | `only_files_below_the_corpus_folder_belong_to_it` |
| anderes Dokument passt nie | Dokumentvergleich entfernt | `tracked_changes_count_like_their_original`, `format_rules_table` |
| 9E wie Nr. 8 | Zuordnung entfernt | `tracked_changes_count_like_their_original` |
| alle Teile statt eines | Teile ohne Treffer übergangen | `found_needs_every_part_and_the_rank_is_the_worst_part` |
| Rang aus dem schlechtesten Teil | bester statt schlechtester Teil | `found_needs_every_part_and_the_rank_is_the_worst_part` |
| unbeantwortbare nicht im Nenner der Trefferquote | alle Fragen im Nenner | `search_metrics_match_the_hand_computed_values` |
| Werte @k nur nach N22 | @10 aus einer 20er-Liste bei `rerank_candidates` 10 | `search_plan_calls_follow_n22` |
| Zitat mit Anker | nur Dokument verglichen | `answer_metrics_match_the_hand_computed_values` |
| Zitate unbeantwortbarer Fragen im Nenner | nur beantwortbare gezählt | `answer_metrics_match_the_hand_computed_values` |
| ein Nenner über Wiederholungen | Mittel je Wiederholung statt Summe | `repeats_share_one_denominator` |
| Wilson-Intervall | Korrekturglied entfernt | `wilson_matches_the_fixed_numbers` |
| Kaltstart getrennt | erste Antwort in die Statistik | `times_with_cold_start_apart` |
| kein Chat (`kb-eval`) | `ask` mit Chat | `ingest_and_data_folder` |
| atomares Schreiben | direkt in die Zieldatei | `atomic_write_keeps_the_old_file_on_error` |
| nur Geprüftes auf stdout (`kb-cli`) | Deltas auch auf stdout | `ask_streams_on_stderr_and_prints_the_checked_answer` |
| nur JSON auf stdout | Hinweis auf stdout | `json_lines_carry_the_serde_forms` |
| Exit-Codes | `ask` mit `Failed` gibt 0 | `exit_codes` |
| `BrokenPipe` ohne Panik und mit 0 | `BrokenPipe` als Schreibfehler | `a_closed_pipe_ends_quietly` |
| kein Chat (`kb-cli`) | `ask` mit Chat | `ask_outcomes_and_level` |
| Token bei Strg+C | Arbeit nicht am Token des Programms | `cancel_while_writing_prints_the_checked_part` |
| Fragetext in `run.json` (V3) | leerer Fragetext | `run_data_is_complete_and_free_of_personal_data` |
| `--output` über temporäre Datei (V4) | direkt in die Zieldatei | `output_file_is_replaced_only_by_a_result` |
| `--output` nur mit Ergebnis ersetzt (V4) | temporäre Datei auch nach Fehler und Abbruch umbenannt | `output_file_is_replaced_only_by_a_result` |
| Kaltstart erste Antwort mit `Delta` (A10) | erste Antwort überhaupt | `the_cold_start_is_the_first_answer_with_a_delta` |
| Kaltstart einmal je Variante (G11) | jeder Modus mit Kaltstart | `each_mode_has_a_pass_and_only_the_first_search_is_cold` |
| Belege in Sources: alle Teile (G14) | ein Teil genügt | `evidence_in_sources_needs_every_part` |
| geschlossene Pipe löst das Token (G19) | Token bei Verlust von stdout nicht ausgelöst | `a_closed_pipe_stops_the_work` |
| `AnswerEvent` unverändert in `--json` (N13) | Text des `Delta` getrimmt | `json_events_equal_the_sent_events` |
| `ScopeEvent` unverändert in `--json` (N13) | `FolderUnavailable` als `FolderAvailable` | `json_events_equal_the_sent_events` |
| Lastfenster gegen das Token (V5) | Fenster wartet bis zum Ende | `cancel_in_the_load_window_ends_it_and_marks_the_result` |
| Ergebnis vor dem Datenordner (V5) | nach Abbruch nichts geschrieben | `cancel_in_the_load_window_ends_it_and_marks_the_result` |
| `ui_language` bei jedem Bau der Mock-Fabrik (V7) | Sprache nicht gesetzt | `every_build_sets_the_language_of_the_run` |

## Auslegungen

- **A1 (N21, N23, N24, N26):** Die Sollwerte rechnen über das Mock-Einlesen des Testkatalogs und einen festen `Answerer` mit festen Treffern und Antworten (F-N13), nicht über `MockAnswerer`, dessen Treffer nicht von Hand vorhersagbar sind. Die Testdokumente unter `testdata/documents/` sind Platzhalterdateien mit den Namen der sieben Testdokumente; der `MockParser` liest sie über den Namen, das Manifest trägt ihre echte SHA-256.
- **A2 (N07, F-N2):** Mehrere Ordner: `add_folder` je Ordner, dann genau ein `sync`. Ein Ordner wird mit `std::path::absolute` gegen das übergebene aktuelle Verzeichnis absolut gemacht.
- **A3 (N09):** Ohne `rerank_score` steht `rerank -`. Im Text stehen mehrere Anker eines Treffers mit Komma (`page 1, page 2`). Bei einem Chunk steht „1 chunks“ unverändert in der Mehrzahl, damit die Zeile maschinell gleich gebaut bleibt.
- **A4 (N11 b, c):** „Ausgang `cancelled` mit leerem Text“: stdout enthält die leere Antwort und `Outcome: cancelled`. „Ohne Ergebnis“ bei Waiting heißt: kein Antworttext und keine Quellen; endet der Strom mit `Done`/`Cancelled`, steht nach F-N3 nur der Ausgang auf stdout, bei `search` und beim Bauen nichts.
- **A5 (N13):** Bei `ingest` geht jedes `IngestEvent` als Zeile hinaus (auch `queued`, nicht nur Endzustände); im Text nur die Endzustände. Die Abschlusszeile `summary` trägt `counts`, `folders_unavailable` und `duration_ms` (`ingest`) bzw. `outcome`, `no_sources`, `citations`, `duration_ms` (`ask`).
- **A6 (N15, F-N4):** Schließt der Leser stdout, endet das Programm mit 0, auch wenn der Befehl sonst 3 ergeben hätte; die laufende Arbeit endet über das Token. Ein anderer Schreibfehler auf stdout ergibt 1.
- **A7 (N17):** Mit den Mocks und `--data-dir` sagt das Programm, dass der Ordner nicht benutzt wird; Daten bleiben im Speicher. Die Erkennung „Datenbank in Benutzung“ an `ErrorKind::ResourceBusy` (seit `kb-core` Fassung 13, ADR 0280; vorher am Text).
- **A8 (N18, N29):** „Gleicher Inhalt“ einer Frage beim Vergleich ist die SHA-256 einer kanonischen JSON-Form ihrer TOML-Tabelle (Schlüssel sortiert), so dass Formatierung und Kommentare den Vergleich nicht stören.
- **A9 (N23):** „Antworten mit mindestens einem Zitat“ zählt beantwortbare Fragen mit vollständiger Antwort und mindestens einem Zitat, Nenner die beantwortbaren Fragen. Eine durch Strg+C mitten im Durchgang abgebrochene Frage steht nicht im Ergebnis (`complete: false`); Zitate in Antworten mit Ausgang `Cancelled` zählen nicht.
- **A10 (N25, F-N11):** Der Kaltstart gilt je Variante eines `--plan`-Laufs, weil die Fabrik je Variante neu baut; bei mehreren Modi ist nur die erste Suche der Variante kalt. Kaltstart der Antworten ist die erste Antwort mit einem `Delta` (erst sie lädt das Antwortmodell); Antworten davor ohne `Delta` (etwa `no_sources`) zählen zu den übrigen Werten. Gibt keine Antwort ein `Delta`, bleibt der Kaltstart leer. (Nach dem ersten Prüfdurchgang geändert, V4.)
- **A11 (N27, F-N12):** Kennzeichen des Datenordners `kb-eval-data.json` mit Fassung (SHA-256 je Datei, Modelle, SHA-256 der Modelldatei, `chunk_max_tokens`, `ui_language`) und `complete`. Ein nicht leerer Ordner ohne Kennzeichen wird nie angefasst (Exit 2). Ein Ordner, den derselbe `--plan`-Lauf eingelesen hat, wird bei geänderter Fassung ohne `--reingest` geleert.
- **A12 (N28):** Pfade in Meldungen werden ersetzt: Korpus-, Daten- und Ausgabeordner durch Platzhalter, Benutzer- und Rechnername (ab drei Zeichen) durch `<user>`/`<computer>`, jeder übrige Laufwerkspfad durch `<drive>\…`.
- **A13 (N29, F-N3):** `summary.md` und die Ausgabe von `compare` sind englisch wie alle Texte der Programme; stdout von `run` bleibt leer, `compare` schreibt seinen Text auf stdout.
- **A14 (N31):** Plandatei `[[variants]]` mit `name`, Tabelle `config` (überschreibt `--config`) und `models` (relativ zur Plandatei); Ergebnisse unter `--out/<name>/`. Die Bezeichnung eines eigenen Baus kommt zur Bauzeit aus `KB_EVAL_BUILD_LABEL`. Ein Fehler `max_sources = 0` ist kein Fehler von `validate` (der Vertrag lehnt ihn dort nicht ab); er kommt nach F-I1 als `Error::Config` aus der Fabrik und ist so getestet.
- **A15 (N06):** Der langsame Schreiber braucht 200 ms je Schreibvorgang; die Ausgabe schreibt je Zeile einen Vorgang, das ist also 200 ms je Zeile.
- **A16 (F-N4, `kb-eval`):** Exit 3 auch, wenn eine Korpusdatei nicht eingelesen wurde (über die Mocks immer, N32).
- **A17 (N34):** Fortschritt je Frage auf stderr als `question n of N (id), x s`, je Datei beim Einlesen als `ingest n/N: state name`.

## Änderungsanträge an `kb-core`

1. **F-N14 (3) Quellen im Prompt:** Feld an `Answer` oder `AnswerEvent::Sources`, wie viele Quellen tatsächlich im Prompt standen und ob die erste gekürzt wurde. Begründung: Ohne das kann `kb-eval` nicht zeigen, ob ein Zitat auf Text zeigt, den das Modell nicht sah (Stolpersteine „Gekürzte erste Quelle“, „Was das Modell sah“).
2. **F-N14 (4) Eigene `ErrorKind` „Datenbank in Benutzung“:** `kb-cli` erkennt den Fall heute am Text „in use by another process“; eine eigene Art (etwa `ErrorKind::InUse` mit `Error::InUse`) würde die Textsuche ersetzen (ADR 0122). Erledigt mit `kb-core` Fassung 13: `ErrorKind::ResourceBusy` (ADR 0280), `kb-cli` erkennt den Fall daran.
3. **Neu: `content_hash` ohne 64-KiB-Puffer je Aufruf.** `kb_core::content_hash(impl Read)` legt bei jedem Aufruf einen Puffer von 64 KiB an. Für viele kleine Eingaben (10.000 Katalogfragen) kostete das im Debug-Bau über 1 s; `kb-eval` nutzt deshalb für die Fragen `sha2` direkt. Vorschlag: eine Variante für Bytes (`content_hash_bytes(&[u8])`) oder ein kleinerer Puffer bei kleinen Eingaben. Kein Kriterium hängt davon ab.

## Fehler im Katalog

Keine gefunden. `corpus/questions.toml` und `corpus/manifest.toml` lesen sich nach den Regeln aus ihrem Kopf ohne Fehler (50 Fragen, 44 beantwortbar, 72 Belegstellen, 9 Fehlstellen, 19 Dokumente), alle Anker passen zum Format ihres Dokuments, alle `cells` sind gültige A1-Bereiche, und die 19 Dateien unter `corpus/documents` stimmen mit den SHA-256 des Manifests überein.

## Abhängigkeiten

| Crate | Version | Crate von | Zweck | Lizenz |
|---|---|---|---|---|
| `kb-core` | Workspace | beide | Fassade und Vertrag; Feature `mock` nur Programme und Tests | Workspace |
| `clap` | =4.6.10 | beide | Kommandozeile (ohne Farben und Vorschläge) | MIT OR Apache-2.0 |
| `futures` | 0.3.34 (Lock) | beide | Einmal-Kanäle, Ströme | MIT OR Apache-2.0 |
| `serde` | 1.0.229 (Lock) | beide | Serde-Formen, Ergebnisformat | MIT OR Apache-2.0 |
| `serde_json` | 1.0.154 (Lock) | beide | JSON-Zeilen, `run.json` | MIT OR Apache-2.0 |
| `tokio` | =1.54.1 | beide | Laufzeit und Strg+C der Programme | MIT |
| `sha2` | 0.10.9 (Lock) | `kb-eval` | SHA-256 je Frage | MIT OR Apache-2.0 |
| `toml` | 1.2.1 (Lock) | `kb-eval` | Katalog, Manifest, `--config`, `--plan` | MIT OR Apache-2.0 |
| `unicode-normalization` | 0.1.26 (Lock) | `kb-eval` | NFC beim Textvergleich | (MIT OR Apache-2.0) AND Unicode-3.0 |
| `sysinfo` | =0.40.4 | `kb-eval` | Prozessor, Speicher, Fremdlast | MIT |
| `tempfile` | =3.27.0 | beide (Test) | temporäre Ordner | MIT OR Apache-2.0 |

Nicht mehr gepflegt gemeldet ist keine direkte Abhängigkeit (`cargo deny check advisories` meldet nur serde_json und zurückgezogene serde-Fassungen, die schon auf `main` so stehen).

## Cargo.lock

`git diff main -- Cargo.lock`: 93 Zeilen hinzugefügt, keine entfernt. Neue Pakete, alle aus crates.io:

| Paket | Version | wegen | Lizenz |
|---|---|---|---|
| `clap` | 4.6.10 | `clap` | MIT OR Apache-2.0 |
| `clap_builder` | 4.6.10 | `clap` | MIT OR Apache-2.0 |
| `clap_derive` | 4.6.9 | `clap` (nutzt das schon vorhandene `syn` 3.0.10) | MIT OR Apache-2.0 |
| `clap_lex` | 1.1.2 | `clap` | MIT OR Apache-2.0 |
| `anstyle` | 1.0.15 | `clap` | MIT OR Apache-2.0 |
| `sysinfo` | 0.40.4 | `sysinfo` | MIT |
| `ntapi` | 0.4.3 | `sysinfo` (Windows) | Apache-2.0 OR MIT |
| `objc2-io-kit` | 0.3.2 | `sysinfo` (nur macOS, im Lock aufgeführt) | Zlib OR Apache-2.0 OR MIT |

Dazu die Abhängigkeitslisten von `kb-cli` und `kb-eval`. Beim Auflösen hatte Cargo nebenbei `cssparser-macros` von `syn` 2.0.119 auf 3.0.10 umgehängt; das ist zurückgesetzt, damit nur die neuen Abhängigkeiten im Lock stehen (`cargo metadata --locked` bestätigt den Stand).

## Prüfläufe

Stand nach der Nacharbeit, alle ohne Fehler und Warnungen:

- `cargo fmt --all --check`
- `cargo clippy -p kb-cli -p kb-eval --all-targets --all-features -- -D warnings`
- `cargo clippy --workspace --all-targets --all-features -- -D warnings`
- `cargo test -p kb-cli -p kb-eval --all-features`: 65 Tests grün
- `cargo test --workspace`: 597 Tests grün, 0 rot, 3 ignoriert (die ignorierten gehören anderen Crates); der Test der Mock-Fabrik in `kb-eval/src/main.rs` läuft nur mit Feature `mock` und fehlt darin
- `RUSTDOCFLAGS=-D warnings cargo doc -p kb-cli -p kb-eval --no-deps`
- `cargo build -p kb-cli -p kb-eval` ohne Feature (Programme übersprungen)
- `cargo deny check licenses sources bans`: ok beim Bau; die Nacharbeit fügt keine Abhängigkeit hinzu, `Cargo.lock` unverändert; `advisories` rot wie auf `main` (serde_json), nicht angefasst
- `cargo metadata --locked`: Lock passt

Nach jedem Lauf lief kein eigener Prozess mehr.

## Offene Fragen

- **N11 Strg+C von Hand:** Der Prüfer hat es im ersten Durchgang in einer echten Konsole automatisiert ausgelöst (`GenerateConsoleCtrlEvent`), nicht per Tastendruck.
- **`kb-eval/results/`:** Referenzläufe gibt es erst mit echter Kette (Phase 2); der Ordner fehlt deshalb.
- **Fehlermeldung von `clap` in JSON:** Bei Bedienfehlern mit `--json` trägt das Fehlerobjekt die Meldung von `clap` samt Hinweiszeile; Kategorie ist `invalid_input`.

## Nicht geprüft und warum

- **Echte Kette** (N33, Teile von N17, N30, N35): Phase 2 nach ADR 0228; über die Mocks sagen die Werte nichts über die App.
- **Referenzgerät:** gibt es noch nicht (ADR 0017); Zielzeiten nicht bewertet.
- **Fremdlast:** zwei weitere Agenten liefen gleichzeitig (Last 20 bis 34 %); Zeitmessungen (N06, N25, N32, N38) streuen deshalb, die Grenzen hielten mit Abstand. Ein Lauf ohne Fremdlast war nicht möglich.
- **Strg+C in einer echten Konsole:** nur über das Token in den Tests; von Hand durch den Prüfer.
- **CI auf `windows-latest`:** nicht angestoßen (kein Commit, kein Push).

## macOS (B10, 2026-12-23)

Nacharbeit nach `docs/mac-release-plan.md` (B10), ADR 0298 und 0300; nur Test und Doku, kein Produktcode. Unter Windows prüft der Test unverändert.

| Kriterium | Stand | Beleg |
| --- | --- | --- |
| N28-mac | erfüllt | `run_data_is_complete_and_free_of_personal_data` sucht außerhalb von Windows in `run.json` und `summary.md` zusätzlich nach `/Users/`, dem Wert von `HOME`, den absoluten Pfaden des Laufs (Datenordner, Ausgabeordner, Testkatalog im Repo unter `/Users/…`), dem Wert von `USER` (ohne Groß/Klein) und dem Rechnernamen aus `hostname`, ganz und ohne Domäne (ohne Groß/Klein): kein Treffer. |
| N39-mac | erfüllt | `kb-cli/README.md`: zsh-Beispiele neben jedem PowerShell-Beispiel (Bau, `ingest`, `search`, `ask`), Hinweis auf `/Ablage` als Mock-Ordner unter macOS, Abschnitt „zsh unter macOS“ (Kodierung, `jq`, Muster `?`/`*`/`[…]` und `no matches found`, `$?`/`$pipestatus`, Pipe und Strg+C). Alle Beispiele mit dem Mock-Programm in zsh ausgeführt: Ausgaben wie beschrieben, `head -n 1` ergibt `$pipestatus` `0 0`, `ask` ohne Anführungszeichen scheitert in zsh mit `no matches found: geprüft?`. |

- **Gegenproben N28-mac** (je eine Zeile in `src/system.rs` geändert, sodass das Feld `processor` zusätzlich einen Wert trägt; Test laufen lassen, Datei zurückgeschrieben, SHA-256 danach gleich): Rechnername (`sysinfo::System::host_name`) → rot; Wert von `USER` → rot; Wert von `HOME` → rot.
- **Läufe auf macOS (M6):** `cargo test -p kb-eval --all-features` 42 bestanden, `cargo test -p kb-cli --all-features` 23 bestanden, je 0 fehlgeschlagen.
- **Grenze:** Ist `USER` oder der Rechnername ein sehr kurzes Allerweltswort, kann der Test fälschlich anschlagen (gilt unter Windows für `USERNAME` ebenso).

