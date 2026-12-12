# Prüfbericht Paket N (kb-cli, kb-eval)

## Erster Durchgang (2026-12-12)

- Spezifikation: `docs/abnahme-kb-cli-eval.md`, Fassung 2 (N01 bis N42, F-N1 bis F-N14, ADR 0226 bis 0237)
- Geprüfter Stand: Worktree `paket-n-kb-cli-eval`. Basis und HEAD sind `main` 3d06d93, die Änderungen sind nicht committet (`kb-cli/`, `kb-eval/`, `Cargo.lock`).
- Vorgehen: Ich habe nichts gebaut und nichts korrigiert. Alles lief auf einer Kopie ohne `target/`, mit `CARGO_BUILD_JOBS=6` und eigenem `CARGO_TARGET_DIR`. Den Arbeitsordner habe ich am Ende gelöscht.
- Behauptungen in `kb-eval/BERICHT.md` und in den READMEs habe ich am Code, an den Tests oder mit eigenen Läufen geprüft.

### Gesamturteil

**PASS für Phase 1, mit Vorschlägen.** Es gibt keinen Blocker.

- **N01 bis N32 und N34 bis N42:** alle PASS. Die Phase-1-Teile von N34 und N35 sind darin enthalten.
- **Ausnahme N37:** PASS lokal. Den Lauf der CI auf `windows-latest` kann ich ohne Push nicht prüfen. Er ist nach dem Commit nachzuholen, wie bei Paket F.
- **N33 und die Teile mit echter Kette:** Das betrifft N17 (Abbruch mit 2 ohne `--data-dir`), N30 (echte Kette), N34 (Messung) und N35 (Tests mit Variablen). Sie gehören zu Phase 2 und sind hier nicht bewertet.
- **Vorschläge:** Es gibt sieben Vorschläge (V1 bis V7) und drei offene Fragen.
  - Zwei Angaben der Dokumentation sind falsch: der Aufruf bei `rerank_candidates` 10 und die Lizenz von `unicode-normalization` im README.
  - `run.json` enthält den Fragetext nicht, obwohl F-N10 und das README das sagen.
  - `kb-cli --output` schreibt nicht atomar.
  - Es gibt drei Testlücken (G11, G14, G19).

### Kriterien

| ID | Kriterium (kurz) | Ergebnis | Nachweis |
|---|---|---|---|
| N01 | Diff nur `kb-cli/`, `kb-eval/`, `Cargo.lock` | PASS | `git status --short` nennt nur diese drei Orte. `Cargo.lock`: 93 Zeilen, nur Zugänge, 8 Pakete (anstyle, clap, clap_builder, clap_derive, clap_lex, ntapi, objc2-io-kit, sysinfo). Alle stammen von `clap` und `sysinfo` und stehen im Bericht. |
| N02 | Bibliotheken nur auf `kb-core` ohne Mock, Mocks nur hinter Feature `mock` | PASS | `cargo tree -e normal`: kb-cli und kb-eval hängen nur von `kb-core` ohne Feature ab; `mock` steht nur in den dev-Abhängigkeiten und im Feature der Programme. `cargo build -p kb-cli -p kb-eval` ohne Feature baut kein Programm (`required-features`). `grep kb_core::mock` in `src/lib.rs` und den Modulen findet nichts. |
| N03 | Feste Versionen, Zweck und Lizenz in README und Bericht | PASS (Hinweis V2) | `Cargo.toml` beider Crates: `=x.y.z` oder `workspace = true`. `cargo deny check licenses sources bans` ist ok. `cargo deny check advisories` ist rot, aber nur wegen serde_json 1.0.154 (RUSTSEC-2026-0649, -0650, -0659) und der zurückgezogenen serde 1.0.229. Beides war schon auf `main` so und geht nicht auf N zurück. Im kb-eval-README ist die Lizenz von `unicode-normalization` unvollständig (V2). |
| N04 | Keine Modellnamen, IDs, Dateien, Revisionen oder Prüfsummen in den Bibliotheken | PASS | `grep` nach den Modell-`id`s und Dateinamen aus `models.toml`, nach Revisionen und 64-stelligen Hex-Werten in `kb-cli/src` und `kb-eval/src`: kein Treffer außerhalb der Mock-Verdrahtung in `main.rs`. Kein Code verzweigt nach einem Modell. |
| N05 | `kb-core`, `corpus/`, `models.toml` unverändert | PASS | `git diff 3d06d93 -- kb-core corpus models.toml deny.toml Cargo.toml .github app` ist leer. Die Änderungsanträge stehen im Bericht. |
| N06 | Rückrufe blockieren nicht, eigene Ausgabe-Aufgabe, kein `block_on` | PASS | Tests `callbacks_do_not_wait_for_a_slow_reader` (kb-cli `ingest.rs` und kb-eval `run.rs`) sind grün. Längster Rückruf unter Last 83–100 %: 26,4 µs bzw. 15,9 µs (kb-cli) und 13,7 µs bzw. 27,2 µs (kb-eval), Grenze 5 ms. `grep block_on\|Runtime::new` in den Bibliotheken: kein Treffer. Gegenprobe G19 siehe unten. |
| N07 | `ingest`: 7 × `indexed` mit Chunks, Exit 0, zweiter Lauf `unchanged`, `--mode full` | PASS | `ingest_reports_every_file_and_counts` ist grün. Gegenprobe G17 (`--mode full` wird `normal`) macht ihn rot. |
| N08 | `ingest` mit Fehlern: `failed` mit Kategorie gibt 3, `not_found` gibt 3, Store-Fehler gibt 1 | PASS | `ingest_with_errors_and_status` ist grün. G18 (nicht verfügbarer Ordner gibt 0) macht `exit_codes` rot. Eigener Lauf des Programms über einen großen Ordner: `failed/parse` mit Meldung, Exit 3. |
| N09 | `search` gleich der Fassade; `--mode`, `--limit`, `--document` unverändert | PASS | `search_output_is_the_facade_result` und `search_shows_every_anchor_variant` sind grün. G20 (A1-Zeile 0-basiert) macht ihn rot. Eigene Läufe: leerer Text gibt 2, `--limit 0` gibt 2, `--limit 101` gibt 2 (G16 macht `usage_errors_never_call_the_factory` rot), unbekannte Option gibt 2. |
| N10 | `ask`: erstes Wort auf stderr vor dem Tor nur bei Terminal; stdout geprüfter Text und Quellen | PASS | `ask_streams_on_stderr_and_prints_the_checked_answer` ist grün. G15 (laufender Text auch ohne Terminal) macht ihn rot. Eigener Lauf des Programms: stdout enthält nur den geprüften Text und `Sources:`, stderr die Phasen. |
| N11 | Abbruch (a) bis (e), Strg+C an Token, zweites Strg+C gibt 130 | PASS | Die Tests `cancel_while_writing_prints_the_checked_part`, `cancel_while_the_backend_stalls`, `cancel_while_waiting_searching_and_building`, `cancel_during_ingest`, `cancel_writes_an_incomplete_result` und `atomic_write_keeps_the_old_file_on_error` sind grün. Echtes Strg+C habe ich mit einem eigenen Hilfsprogramm geprüft (versteckte Konsole, `GenerateConsoleCtrlEvent`, automatisiert statt von Hand): kb-cli `ingest` gibt 130 nach 46 ms. kb-eval beim Einlesen gibt 130 nach 39 ms, mit `run.json` `complete: false` und `summary.md` „Incomplete run“. Zwei Strg+C bei kb-eval geben 130 nach 30 ms ohne weitere Ausgabe. Hinweis V5 (Lastfenster). |
| N12 | `status`: 7 `indexed`, Ordner, Ausschlüsse, fehlgeschlagene Datei | PASS | `ingest_with_errors_and_status` ist grün. Eigene Läufe `status` und `status --json`. |
| N13 | `--json`: jede Zeile JSON, `kind`, Serde-Formen gleich, `answer_order_violation` | PASS (Hinweis V6, Frage F2) | `json_lines_carry_the_serde_forms` ist grün. Eigener Zusatztest auf einer Kopie: `AnswerEvent` und `ScopeEvent` aus der `--json`-Ausgabe sind gleich dem Ergebnis der Fassade. Der Test ist grün, und eine Mutation macht ihn rot. Leerer Text mit `--json` gibt ein Fehlerobjekt als letzte Zeile, Exit 2. |
| N14 | Unicode-Argumente, UTF-8 auf der Pipe, `--output` ohne BOM mit LF, kein stdin, README zu PowerShell 5.1 | PASS | `characters_and_output_file` ist grün. Eigene Läufe mit Umlauten, ß und Emoji: Argumente unverändert, Bytes auf der Pipe gültiges UTF-8, die `--output`-Datei ohne BOM und ohne CR. Das README nennt `--output` für PowerShell 5.1. |
| N15 | Exit-Codes je Code getestet, BrokenPipe gibt 0, Tabelle im README | PASS | `exit_codes` und `a_closed_pipe_ends_quietly` sind grün. Die Gegenprobe des Baus B02 (BrokenPipe als Fehler) ist rot. Eigener Lauf `kb-cli ingest <großer Ordner> | head -1`: Exit 0, keine Panik. In PowerShell 5.1 meldet `Select-Object -First 1` -1; ping zeigt dasselbe, es ist also ein Verhalten von PowerShell. |
| N16 | Ohne Chat, `answer_level` unverändert | PASS | `ask_outcomes_and_level` und `run_data_is_complete_and_free_of_personal_data` sind grün; die Prüfung auf leeren Chat und unveränderte Einstellungen steht im Test. |
| N17 | `--data-dir` an die Fabrik, Hinweis bei Mocks, Fehler „in Benutzung“ | PASS (Phase 1) | `data_folder_and_build_errors` ist grün. Eigene Läufe ohne und mit `--data-dir` zeigen den Hinweis auf stderr. Abbruch mit 2 bei echter Kette: Phase 2. |
| N18 | Katalog: 50 Fragen, 44 beantwortbar, 72 Belegstellen, 9 Fehlstellen; Fehler mit Datei, Frage, Feld | PASS | `the_corpus_catalogue_reads_as_in_the_file` und `errors_name_file_question_and_field` sind grün. Die Zahlen habe ich in `corpus/questions.toml` nachgezählt. |
| N19 | Abgleich je Format nach F-N8 | PASS | `format_rules_table`, `only_files_below_the_corpus_folder_belong_to_it` und `tracked_changes_count_like_their_original` sind grün. Rot werden sie mit G07 (Überlappung streng), G08 (A1-Spalten Basis 25), G09 (Überschrift gleich statt enthalten) und G10 (ohne Kleinschreibung), ebenso mit B01 des Baus. |
| N20 | Alle Teile nötig, Rang = schlechtester Teil, Unbeantwortbare nicht im Nenner | PASS | `found_needs_every_part_and_the_rank_is_the_worst_part` (Teil 1 auf Rang 2, Teil 2 auf Rang 7: Rang 7, @10 ja, @5 nein) und `unanswerable_questions_are_not_in_the_hit_rate` sind grün. B03 des Baus ist rot. |
| N21 | Kennzahlen der Suche gleich der Handrechnung | PASS | `search_metrics_match_the_hand_computed_values` ist grün. Eigene Handrechnung über `kb-eval/testdata`: @1 2/7, @5 3/7, @8 4/7, @10 5/7 (Wilson 35,89–91,78 %, Schwelle ⌈0,9·7⌉ = 7), @20 6/7, MRR@10 0,393424. Alles stimmt mit `expected.md` und dem Test überein. G01 (z), G02 (Schwelle abgerundet) und G03 (MRR bis Rang 20) sind rot. |
| N22 | Hybrid ohne Filter, Reranker wie in der App, @k nur aus gleich gereihten Listen | PASS (Hinweis V1) | `search_plan_calls_follow_n22` und der Einheitstest `plan_follows_n22` sind grün. Mit `rerank_candidates` 20 gibt es einen Aufruf mit 20, mit 10 einen Aufruf mit 10 ohne @20, ohne Reranker je k einen Aufruf. README und Bericht beschreiben den Fall 10 anders (V1). |
| N23 | Antwortdurchgang der Reihe nach, Ereignisarten, Zeiten, Wiederholungen | PASS | `answer_metrics_match_the_hand_computed_values` und `repeats_share_one_denominator` sind grün. Eigene Handrechnung der Wiederholungen: 15/25 (Wilson 40,74–76,60 %, Schwelle 24), Spanne 60,185 / 55,556 / 62,5 %. Sie stimmt. |
| N24 | „Zitat auf Belegstelle“ gleich der Handrechnung | PASS (Hinweis G14) | Test wie bei N23. Eigene Handrechnung: 5/8 Zitate (Wilson 30,57–86,32 %, Schwelle ⌈0,95·8⌉ = 8). Sie stimmt. G04 (Zitate abgebrochener Antworten im Nenner) und B04 (nur Dokument) sind rot. |
| N25 | Zeiten innerhalb 100 ms um die Wartezeiten, Kaltstart getrennt | PASS | `times_with_cold_start_apart` ist grün (Wartezeit 200 ms, Laden 400 ms). Unter Last 83–100 %: Suche 208/207 ms, Quellen 213/205 ms, erstes Delta kalt 626/631 ms und warm 215/207 ms. Die größte Abweichung beträgt 31 ms. Hinweis zu A10 (V4). |
| N26 | Unbeantwortbare getrennt, richtig = `no_sources` oder ohne Zitat, Anteil der Fehlstellen | PASS | Test wie bei N23. G05 (richtig nur mit `no_sources`) und G06 (Fehlstelle nie erkannt) sind rot. |
| N27 | Manifest prüfen, `ui_language` setzen, Einlesen, Kennzeichnung, Abbruch ohne `--reingest` | PASS | `ingest_and_data_folder` und `questions_whose_evidence_is_not_indexed_are_marked` sind grün. G12 (`chunk_max_tokens` nicht in der Fassung) macht `config_and_plan` rot. Eigener Lauf über den echten Katalog: 19 Dateien `failed/parse` über die Mocks, 44 Fragen als nicht eingelesen markiert, Exit 3. |
| N28 | Alle Felder aus F-N12, SHA-256 stimmen, keine Pfade oder Namen | PASS | `run_data_is_complete_and_free_of_personal_data` ist grün. G13 (Laufwerkspfade nicht entfernt) macht `scrubs_folders_and_drives` rot. In `run.json` und `summary.md` meines echten Laufs gab es keine Treffer für Benutzername, Rechnername, Domäne, `:\`, `:/` oder Temp. |
| N29 | `run.json` und `summary.md` ohne Chunk-Texte; `compare` | PASS (Hinweis V3) | `compare_two_runs` ist grün. Eigene Läufe: anderer Katalog gibt eine Warnung, `schema_version` 2 gibt Exit 2 mit Meldung, eine fehlende Datei gibt 1. Der Fragetext fehlt in `run.json` (V3, Frage F1). |
| N30 | Zwei Suchdurchgänge mit gleichen Listen (Mock) | PASS (Phase 1) | `two_search_passes_give_the_same_lists` ist grün. Echte Kette: Phase 2. |
| N31 | `--config` aus TOML mit Startwerten, `validate`, Fabrik; `--plan` | PASS | `config_and_plan` und `usage_errors` sind grün. Eigene Läufe mit `nan` und `max_sources = 0`: Über die Mocks ist der Exit 0, weil `validate` nur die Token-Budgets prüft und die übrige Ablehnung Sache der Fabrik ist (F-N1). Das deckt der Test mit der scheiternden Fabrik. |
| N32 | Bericht über `corpus/questions.toml` mit Mocks | PASS | `report_over_the_corpus_catalogue` ist grün. Eigener Lauf `run --answers --repeat 3 --modes hybrid,vector,full-text`: 2,9 s, Exit 3, drei Durchgänge, Kaltstart nur im ersten. Die erste Zeile von `summary.md` ist der Hinweis auf die Mocks. Unter Last dauert der Lauf 3,35 s bzw. 3,12 s. |
| N33 | Messung mit echter Kette | Phase 2 | Nicht Teil dieser Abnahme. |
| N34 | Laufzeit im README als Schätzung, Fortschritt je Frage | PASS (Phase 1) | Das README nennt die Schätzung als solche gekennzeichnet. Eigener Lauf: stderr zeigt `question n of N (id), x s` und `ingest n/N: …`. Die Messung ist Phase 2. |
| N35 | Ohne echte Kette laufen N06 bis N32 in der CI | PASS (Phase 1) | Alle Tests laufen über Mocks und Testdoubles. Kein Test liest Variablen oder Modelle (`grep env::var` in den Tests findet nichts). Teil mit Variablen: Phase 2. |
| N36 | Neue Logik hat Tests, Gegenproben im Bericht | PASS (Hinweis V6) | Vier Stichproben aus den 31 Gegenproben des Baus sind alle rot, wie behauptet. Von meinen 20 eigenen Gegenproben sind 17 rot; drei zeigen Testlücken (G11, G14, G19). |
| N37 | fmt, clippy, test, doc sauber; CI grün | PASS lokal, CI nachzuholen | Befehle und Zahlen siehe unten. Die CI auf `windows-latest` kann ich ohne Push nicht prüfen. |
| N38 | 10.000 Fragen ≤ 5 s, feindliche Eingaben ohne Panik, linear | PASS | `ten_thousand_questions_read_in_five_seconds`, `hostile_question_text_does_not_panic`, `large_answers_are_evaluated_in_linear_time` und `a_heading_path_of_a_thousand_elements_does_not_panic` sind grün. Unter Last 2,40 s bzw. 2,72 s, Faktor 100 KB zu 1 MB 6,6 bzw. 8,2. Eigener Lauf mit einer Frage von 1 MB (NUL, Steuerzeichen, Schreibrichtungszeichen, Marken) über das Programm: Exit 0, keine Panik. |
| N39 | `kb-cli/README.md` vollständig | PASS | Abschnitt für Abschnitt gegen die Liste in N39 geprüft. Alle Punkte sind vorhanden, auch W10 und die Grenzen. |
| N40 | `kb-eval/README.md` vollständig | PASS (Hinweise V1, V2, V3) | Alle verlangten Abschnitte sind vorhanden. Jede Formel habe ich nachgerechnet (siehe N21, N23, N24). Drei Angaben sind sachlich falsch, siehe V1 bis V3. |
| N41 | `kb-eval/BERICHT.md` vollständig | PASS (Hinweise V1, V6) | Alle verlangten Teile sind vorhanden. Die Messwerte habe ich nachgemessen, sie liegen in derselben Größenordnung. Zwei Behauptungen zu `search_plan_calls_follow_n22` stimmen nicht (V1, V6). |
| N42 | Englische Bezeichner, deutsche Doku, Doku öffentlicher Elemente, keine Werkzeughinweise, Pfade, BOM oder CRLF | PASS | `RUSTDOCFLAGS=-D warnings cargo doc` ist sauber, `missing_docs` ist aktiv. `grep` nach Werkzeug- und Herstellernamen, Benutzer-, Temp- und Sitzungspfaden, BOM und CR in `kb-cli/` und `kb-eval/`: kein Treffer. |

### Festlegungen

| ID | Ergebnis | Bemerkung |
|---|---|---|
| F-N1 | erfüllt | Je Crate eine Bibliothek und ein Programm mit `required-features = ["mock"]`. Die `Factory` läuft gegen das Token. `Console` trennt stdout und stderr. |
| F-N2 | erfüllt | Die Befehle `ingest`, `search`, `ask` und `status` entsprechen der Festlegung (N07 bis N12). |
| F-N3 | erfüllt | Ohne `--json` steht auf stdout nur das geprüfte Ergebnis. Der laufende Text geht nur bei Terminal auf stderr. |
| F-N4 | erfüllt | Die Codes 0, 1, 2, 3 und 130 sind geprüft. Eine geschlossene Pipe gibt 0. A16 ist vertretbar. |
| F-N5 | weitgehend erfüllt | `run.json` und `summary.md` werden atomar geschrieben (Temp-Datei, dann `rename`). Die Ausgabe `kb-cli --output` schreibt nicht atomar (V4, Frage F3). Ein Abbruch vor dem Datenordner schreibt kein Ergebnis, und das Lastfenster verzögert den ersten Abbruch (V5). |
| F-N6 | erfüllt | Kein Chat. Nur Ordner und `ui_language` werden gesetzt. |
| F-N7 | erfüllt | Der Ablauf im Code (`run_command`, `run_variant_steps`) entspricht den Schritten 1 bis n. |
| F-N8 | erfüllt | Die Regeln einzeln mit Gegenproben belegt (G07 bis G10, G20, B01, B04). |
| F-N9 | erfüllt | Wilson mit z = 1,959964 und Schwelle ⌈Ziel·n/100⌉ habe ich von Hand nachgerechnet. Die MRR zählt nur Ränge bis 10. |
| F-N10 | teilweise | Die Antwort mit `Done.text` und die Zitate mit Nummer, Dokument-`id` und Anker stehen in `run.json`. Die Frage steht dort nur als `id` und `content_sha256`, nicht als Text (V3). |
| F-N11 | erfüllt | Monotone Uhr, Kaltstart getrennt. Zu A10 siehe V4. |
| F-N12 | erfüllt | Alle Felder sind vorhanden. Der Marker `kb-eval-data.json` enthält die Fassung samt `chunk_max_tokens`. |
| F-N13 | erfüllt | Die Tests nutzen nur die Mocks aus `kb-core` und eigene Testdoubles. |
| F-N14 | erfüllt | Drei Anträge im Bericht, Bewertung siehe unten. |

### Auslegungen A1 bis A17

Alle 17 Auslegungen sind vertretbar und widersprechen keinem Kriterium. Zwei kommentiere ich:

- **A9:** Für den Anteil der Antworten mit mindestens einem Zitat gilt als Nenner die Zahl der beantwortbaren Fragen. Das ist folgerichtig, weil Unbeantwortbare nach ADR 0234 kein Zitat haben sollen. Die Zahl der vollständigen Antworten wäre als Nenner auch denkbar. Das README nennt den Nenner ausdrücklich, das genügt.
- **A10:** Hat die erste Antwort keinen Wert (kein Delta, etwa bei `no_sources` oder einem Abbruch), bleibt der Kaltstart leer. Die nächste Antwort, die das Modell tatsächlich lädt, landet dann in der warmen Statistik und verzerrt deren Maximum. Siehe V4.

### Änderungsanträge

1. **F-N14 (3), Zahl der Quellen im Prompt und Kürzung der ersten:** Der Antrag entspricht dem Kandidaten der Spezifikation. Die Begründung ist schlüssig, denn über die Fassade ist das nicht zu sehen. Ich empfehle ihn.
2. **F-N14 (4), eigene `ErrorKind` für „Datenbank in Benutzung“:** Der Antrag entspricht dem Kandidaten der Spezifikation. Die heutige Erkennung am Text ist fragil. Ich empfehle ihn.
3. **Neu, `content_hash_bytes`:** Der Antrag ist optional, die Begründung plausibel (64-KiB-Puffer je Aufruf). kb-eval umgeht das Problem mit `sha2`, und kein Kriterium hängt davon ab. Niedrige Priorität.

### Gegenproben

Jede Gegenprobe ist eine Mutation von genau einer Stelle auf einer Kopie. Danach liefen `cargo test -p kb-cli -p kb-eval --all-features`.

| ID | Mutation | Ergebnis | Roter Test |
|---|---|---|---|
| G01 | Wilson mit falschem z | rot | `metrics::tests::wilson_matches_the_fixed_numbers` |
| G02 | Schwelle abgerundet statt aufgerundet | rot | `search_metrics_match_the_hand_computed_values`, `answer_metrics_match_the_hand_computed_values` |
| G03 | MRR bis Rang 20 statt 10 | rot | `search_metrics_match_the_hand_computed_values` |
| G04 | Zitate abgebrochener Antworten im Nenner | rot | `answer_metrics_match_the_hand_computed_values` |
| G05 | Unbeantwortbare nur mit `no_sources` richtig | rot | `answer_metrics_match_the_hand_computed_values` |
| G06 | Fehlstelle nie erkannt | rot | `answer_metrics_match_the_hand_computed_values` |
| G07 | Überlappung streng (berührende Zelle passt nicht) | rot | `format_rules_table` |
| G08 | A1-Spalten mit Basis 25 | rot | `format_rules_table` |
| G09 | Überschrift gleich statt enthalten | rot | `format_rules_table` |
| G10 | Vergleich ohne Kleinschreibung | rot | `format_rules_table` |
| G11 | Kaltstart nur im ersten Modus statt je Modus | **grün** (Lücke) | – |
| G12 | `chunk_max_tokens` nicht in der Fassung des Datenordners | rot | `config_and_plan` |
| G13 | Laufwerkspfade nicht entfernt | rot | `fsutil::tests::scrubs_folders_and_drives` |
| G14 | „Belege in Sources“: ein Teil genügt (any statt all) | **grün** (Lücke) | – |
| G15 | Laufender Text auch ohne Terminal | rot | `ask_streams_on_stderr_and_prints_the_checked_answer` |
| G16 | `--limit 101` erlaubt | rot | `usage_errors_never_call_the_factory` |
| G17 | `--mode full` wird zu `normal` | rot | `ingest_reports_every_file_and_counts` |
| G18 | Nicht verfügbarer Ordner ergibt Exit 0 | rot | `exit_codes` |
| G19 | Geschlossene Pipe bricht die laufende Arbeit nicht ab | **grün** (Lücke) | – |
| G20 | A1-Zeile 0-basiert in der Ausgabe von `kb-cli` | rot | `search_shows_every_anchor_variant` |
| B01 | (Bau) A1 1-basiert | rot | `format_rules_table` |
| B02 | (Bau) BrokenPipe als Schreibfehler | rot | `a_closed_pipe_ends_quietly` |
| B03 | (Bau) Unbeantwortbare im Nenner der Trefferquote | rot | `search_metrics_match_the_hand_computed_values` |
| B04 | (Bau) Zitat passt schon bei gleichem Dokument | rot | `answer_metrics_match_the_hand_computed_values` |

Zu den Lücken:

- **G11:** Mein eigener Zusatztest auf der Kopie (drei Modi ergeben 30 Suchen mit den richtigen Modi, drei Durchgänge, Kaltstart nur im ersten) ist grün. Das Verhalten stimmt also, aber kein Test des Baus nutzt `--modes` mit mehreren Modi.
- **G19:** Im Lauf des Programms bricht die Arbeit über das Token tatsächlich ab: `| head -1` endet sofort mit „ingest cancelled“. Es fehlt nur der Test dafür.

### Prüfbefehle

| Befehl | Ergebnis |
|---|---|
| `cargo fmt --all --check` | sauber |
| `cargo clippy -p kb-cli -p kb-eval --all-targets --all-features -- -D warnings` | sauber |
| `cargo clippy --workspace --all-targets --all-features -- -D warnings` | sauber (6 min 56 s) |
| `RUSTDOCFLAGS=-D warnings cargo doc -p kb-cli -p kb-eval --no-deps` | sauber |
| `cargo test -p kb-cli -p kb-eval --all-features` | 57 grün, 0 rot (kb-cli 3 + 4 + 5 + 8, kb-eval 11 + 4 + 7 + 15), 1 min 7 s |
| `cargo test --workspace` | 31 Testziele, 358 grün, 3 rot, 1 ignoriert (Erklärung im nächsten Absatz) |
| `cargo test -p kb-index --test lifecycle` (Neulauf, Target-Pfad in Windows-Schreibweise) | 15 grün, 0 rot, 1 ignoriert |
| `cargo build -p kb-cli -p kb-eval` (ohne Feature) | baut, kein Programm |
| `cargo deny check licenses sources bans` | ok |
| `cargo deny check advisories` | rot, nur serde_json 1.0.154 und serde 1.0.229. Beides war schon auf `main` so, nicht N. |
| `cargo metadata --locked` | ok |

Die drei roten Tests im Workspace-Lauf liegen in `kb-index/tests/lifecycle.rs`: `verbatim_unc_paths_and_files_are_rejected`, `damaged_or_foreign_files_are_an_index_error` und `a_folder_without_metadata_is_only_reused_when_it_is_an_empty_own_table`. Ursache ist meine Umgebung: Der Target-Pfad in Schrägstrich-Schreibweise ergab ein `CARGO_TARGET_TMPDIR` mit gemischten Trennzeichen, und der Test vergleicht den Pfad als Text. Der Neulauf mit Windows-Schreibweise ist grün. kb-index ist durch N unverändert. Diese Fehler gehen also nicht auf N zurück.

### Messwerte

Die Fremdlast lag in zwei Läufen bei 83–100 %. Dazu kommt ein Lauf parallel zum Clippy-Lauf des Workspace.

| Messung | Grenze | Lauf 1 | Lauf 2 | parallel zu Clippy |
|---|---|---|---|---|
| N06 kb-cli, längster Rückruf | 5 ms | 26,4 µs | 15,9 µs | 13,4 µs |
| N06 kb-eval, längster Rückruf | 5 ms | 13,7 µs | 27,2 µs | 6,1 µs |
| N25 Suche, Median (Soll 200 ms) | ±100 ms | 208 ms | 207 ms | 209,5 ms |
| N25 Quellen, Median (Soll 200 ms) | ±100 ms | 213 ms | 205 ms | 208,8 ms |
| N25 erstes Delta kalt (Soll 600 ms) | ±100 ms | 626 ms | 631 ms | 609,3 ms |
| N25 erstes Delta warm (Soll 200 ms) | ±100 ms | 215 ms | 207 ms | 209,7 ms |
| N32 Lauf über `corpus/questions.toml` | – | 3,35 s | 3,12 s | 1,89 s |
| N38 10.000 Fragen lesen | 5 s | 2,40 s | 2,72 s | 1,38 s |
| N38 Faktor 100 KB zu 1 MB | linear (≈ 10) | 6,6 | 8,2 | 11,5 |
| Strg+C kb-cli `ingest` | – | 46 ms | – | – |
| Strg+C kb-eval beim Einlesen | – | 39 ms | – | – |
| zweites Strg+C kb-eval | sofort | 30 ms | – | – |

### Umfang

- Geändert: `Cargo.lock`, `kb-cli/Cargo.toml`, `kb-cli/src/main.rs`, `kb-eval/Cargo.toml`, `kb-eval/src/main.rs`.
- Neu:
  - kb-cli: `kb-cli/README.md`, `src/{lib,commands,format,output}.rs`, `tests/`.
  - kb-eval: `kb-eval/{README,BERICHT}.md`, `src/{lib,catalog,compare,fsutil,matching,metrics,output,passes,report,system}.rs`, `testdata/`, `tests/`.
- `git diff 3d06d93 -- kb-core corpus models.toml deny.toml Cargo.toml .github app` ist leer.
- Keine unaufgeforderten Extras gefunden. `--plan`, `compare`, `--config`, `--models` und `KB_EVAL_BUILD_LABEL` gehen auf ADR 0231 und 0233 sowie F-N12 zurück.

### Befunde

**Blocker:** keine.

**Vorschläge:**

- **V1 (Doku):** `kb-eval/README.md` Zeile 76 und `BERICHT.md` (N22) behaupten, mit `rerank_candidates` 10 gebe es einen Aufruf mit 10 und einen zusätzlichen mit 20. Code und Test `search_plan_calls_follow_n22` machen richtigerweise nur einen Aufruf mit 10, ohne @20, weil k = 20 über `rerank_candidates` liegt. Die Doku sollte an den Code angepasst werden.
- **V2 (Doku):** Im README von kb-eval steht als Lizenz von `unicode-normalization` „MIT OR Apache-2.0“. Richtig ist „(MIT OR Apache-2.0) AND Unicode-3.0“, so steht es auch im Bericht.
- **V3 (F-N10):** `run.json` führt die Frage nur als `id` und `content_sha256` (`QuestionInfo`). F-N10 und `kb-eval/README.md` Zeile 87 sagen, `run.json` enthalte die Frage für eine Stichprobe. Vorschlag: den Fragetext aufnehmen. Er stammt aus dem Repo und ist kein Chunk-Text. Andernfalls README und Festlegung anpassen. Siehe Frage F1.
- **V4 (F-N5 und F-N11):**
  - `kb-cli --output` öffnet die Datei mit `File::create` direkt und schon vor der Prüfung der Eingaben. Reproduktion: Es gibt eine Datei `out.txt` mit Inhalt. `kb-cli search "" --output out.txt` ergibt Exit 2, und `out.txt` hat danach 0 Byte. Bei einem Abbruch steht ein Teilstrom in der Datei, der alte Inhalt ist weg. Vorschlag: zuerst die Eingaben prüfen, dann atomar schreiben (Frage F3).
  - Zu A10: Den Kaltstart besser an die erste Antwort mit Delta binden statt an die erste Antwort überhaupt.
- **V5 (F-N5):**
  - Ein Strg+C während des Lastfensters wird erst an dessen Ende wirksam. Mit dem Standard von 1000 ms ist das unkritisch, mit `--load-window-ms 30000` dauerte es 29,5 s.
  - Ein Abbruch vor dem Datenordner (Katalog- und Manifestprüfung, Lastfenster) schreibt kein als unvollständig markiertes Ergebnis.
  - Vorschlag: das Lastfenster gegen das Token warten lassen.
- **V6 (Tests):**
  - Drei Testlücken: G11 (mehrere Modi), G14 („Belege in Sources“ verlangt alle Teile) und G19 (geschlossene Pipe bricht die Arbeit über das Token ab).
  - Der Bau-Test zu N13 vergleicht `AnswerEvent` und `ScopeEvent` nicht auf Gleichheit mit dem gesendeten Ereignis. Mein Zusatztest belegt die Gleichheit, er gehört aber nicht zum Paket.
  - Der Bericht behauptet „je Modus ein Durchgang“ als getestet. Kein Test nutzt `--modes` mit mehreren Modi.
- **V7 (Phase 1, Mock-Verdrahtung):** Bei einem zweiten Programmlauf im selben Datenordner hält die Mock-Fabrik den Speicher je Ordner fest. Ein geändertes `--ui-language` wird nicht neu gesetzt. `run.json` sagt dann `en`, der Speicher ist aber deutsch. Das betrifft nur die Mock-Verdrahtung. Kosmetisch: Bei geschlossener Pipe meldet stderr „ingest cancelled“.

### Offene Fragen

- **F1:** Soll `run.json` den Fragetext enthalten (F-N10, README) oder genügen `id` und `content_sha256` mit dem Katalog im Repo?
- **F2:** Gilt nach N13 ein `ask` mit Ausgang `Failed` oder ein `ingest` mit `failed`-Dateien als „Fehler“, der als letzte Zeile ein Fehlerobjekt verlangt? Heute stehen diese Fälle im Ereignis bzw. in der Abschlusszeile, mit Exit 3, aber ohne `kind: error`. Ich lese N13 so, dass nur Fehler des Aufrufs gemeint sind. Dann ist N13 erfüllt.
- **F3:** Gilt F-N5 („Ergebnisse werden atomar geschrieben“) auch für `kb-cli --output` oder nur für die Ergebnisse von `kb-eval`?

### Nicht geprüft

- **N33** sowie die Teile mit echter Kette von N17, N30, N34 und N35: Phase 2. Es gibt keine echte Kette und kein Referenzgerät.
- **CI auf `windows-latest` (N37):** Es gab keinen Push. Nach dem Commit nachholen.
- **Strg+C von Hand:** Ich habe es in einer echten, versteckten Konsole per `GenerateConsoleCtrlEvent` automatisiert ausgelöst, nicht per Tastendruck.
- **Messung ohne Fremdlast:** Der Rechner lag während aller Messungen bei 72–100 % Last. Die Werte sind daher obere Schranken.
- **`cargo deny check advisories` ohne die Fehler von `main`:** Der Fix liegt getrennt vor und war nicht Teil dieses Stands.

---

## Zweiter Durchgang (2026-12-12)

- Gegenstand: die Nacharbeit zu V1 bis V7 aus `kb-eval/BERICHT.md`, Abschnitt „Nacharbeit nach dem ersten Prüfdurchgang“. Worktree `paket-n-kb-cli-eval`, Basis und HEAD `main` 3d06d93, nicht committet.
- Vorgehen: Ich habe nur gelesen. Gearbeitet habe ich auf einer Kopie ohne `target/`, mit `CARGO_BUILD_JOBS=6` und eigenem `CARGO_TARGET_DIR`. Die Kopie war nach allen Gegenproben wieder identisch mit dem Worktree (`diff -r`). Den Arbeitsordner habe ich gelöscht.
- Entscheidungen der Nacht, als gegeben geprüft: F1 (der Fragetext steht in `run.json`) und F3 (`kb-cli --output` schreibt atomar). F2 bleibt nach meiner Lesart.

### Gesamturteil

**PASS für Phase 1. V1 bis V7 sind erledigt, es gibt keinen Blocker und keine Regression.**

- Alle drei Testlücken aus dem ersten Durchgang (G11, G14, G19) fangen die neuen Tests jetzt.
- Alle 10 eigenen neuen Gegenproben an der Nacharbeit sind rot.
- Die Workspace-Suite ist vollständig grün.
- Neu ist ein Hinweis ohne Handlungsbedarf zum Startfenster beim Strg+C (H1).
- N37 bleibt „PASS lokal, CI nachzuholen“, weil es keinen Push gab.

### Stand V1 bis V7 und F1 bis F3

| Punkt | Stand | Nachweis |
|---|---|---|
| V1 Suchplan bei `rerank_candidates` 10 | erledigt | `kb-eval/README.md` Zeile 76 und `BERICHT.md` (N22) sagen jetzt: ein Aufruf mit 10 für k = 1, 5, 8, 10, kein Wert @20. Das deckt sich mit `search_plan_calls_follow_n22`. |
| V2 Lizenz `unicode-normalization` | erledigt | README Zeile 219: „(MIT OR Apache-2.0) AND Unicode-3.0“. |
| V3 / F1 Fragetext in `run.json` | erledigt | Eigener Lauf über `corpus/questions.toml`: `questions[].question` ist für alle 50 Fragen vorhanden, und jeder Text steht wörtlich im Katalog (geprüft per Skript). Umlaute sind korrekt UTF-8 (`K\xf6nnen …`), ohne BOM und ohne CR. G28 ist rot. |
| V4 / F3 `--output` atomar | erledigt | Eigene Fälle siehe unten, G21 bis G24 sind rot. |
| V4 Kaltstart nach A10 | erledigt | `answer_times` nimmt jetzt die erste Antwort mit `Delta`. Der Einheitstest `the_cold_start_is_the_first_answer_with_a_delta` ist grün, G27 (alte Regel „erste Antwort“) ist rot. Eigener Lauf über die Mocks, in dem alle Antworten `no_sources` sind: `first_delta.cold_ms` ist `null` und alle 100 Antworten stehen in `rest`, wie das README beschreibt. |
| V5 Lastfenster und Abbruch vor dem Datenordner | erledigt | Eigene Fälle siehe unten, G25, G26 und G30 sind rot. |
| V6 Testlücken G11, G14, G19 und N13-Gleichheit | erledigt | Siehe Gegenproben. Die neuen Tests heißen `each_mode_has_a_pass_and_only_the_first_search_is_cold`, `evidence_in_sources_needs_every_part`, `a_closed_pipe_stops_the_work` und `json_events_equal_the_sent_events`. |
| V7 `ui_language` je Bau | erledigt | Zwei Programmläufe nacheinander im selben Datenordner mit `--ui-language en`: Beide `run.json` sagen `en`, und auch im zweiten Prozess lautet der feste Hinweis „No relevant sources found.“. Vor der Nacharbeit kam der zweite Prozess mit der Standardsprache. G29 ist rot. Die stderr-Meldung „ingest cancelled“ bei geschlossener Pipe ist unverändert und bewusst belassen (kosmetisch). |
| F2 | bleibt wie gelesen | Keine Änderung, `BERICHT.md` folgt der Lesart. |

### Eigene Fälle zu V4 und V5 (echte Programme, Mock-Verdrahtung)

**`kb-cli --output`**, Ausgangslage jeweils `out.txt` mit dem Inhalt „old content“:

| Fall | Exit | `out.txt` danach | Temp-Datei übrig |
|---|---|---|---|
| `search "" --output out.txt` (Reproduktion aus dem ersten Durchgang) | 2 | unverändert | nein |
| `search " " --json --output …` | 2 | unverändert (Fehler nur auf stderr, wie im README) | nein |
| `ask "" --output …` | 2 | unverändert | nein |
| `search x --limit 0 --output …` und unbekannte Option | 2 | unverändert | nein |
| `search "Prüfung" --output …` | 0 | ersetzt, 28 Zeilen | nein |
| `ingest C:\GibtEsNicht --json --output …` | 3 | ersetzt, mit `scope`- und `summary`-Zeile | nein |
| Zielordner fehlt | 1 | – | nein |
| Ziel ist ein Ordner | 1 | Ordner unberührt | nein |
| Ziel schreibgeschützt | 1 | unverändert | nein |
| echtes Strg+C während `ingest … --output` (versteckte Konsole, `GenerateConsoleCtrlEvent`) | 130 nach 232 ms | unverändert | nein |
| zwei Strg+C kurz nacheinander (vier Läufe) | 130 bzw. einmal 0xC000013A (H1) | unverändert | nein |

**`kb-eval run`:**

- **Strg+C im Lastfenster** mit `--load-window-ms 30000`, Ereignis nach 1,6 s:
  - Exit 130 schon 430 ms nach dem Ereignis; im ersten Durchgang dauerte es 29,5 s.
  - `run.json` enthält `complete: false`, die Fehlerart `cancelled` („cancelled before the data folder was opened“), `wiring: null`, `search: []`, `answers: null`, 50 Fragen mit Text und `load_window_ms` 221, also den tatsächlich gemessenen Wert.
  - `summary.md` beginnt mit „Incomplete run“. Der Datenordner ist leer geblieben, stdout ist leer.
- **Abbruch vor dem Datenordner** bei Standardfenster 1000 ms, Ereignis nach 0,1 bis 0,76 s, sieben Läufe: Exit 130 nach 0,59 bis 1,10 s, das Ergebnis ist als unvollständig markiert, der Datenordner leer.
- **Abbruch beim Lesen von Konfiguration und Katalog:** Laut Code und README wird dann nichts geschrieben. Die Begründung (ohne geprüften Katalog gibt es nichts zu beschreiben, das Lesen dauert Millisekunden) ist vertretbar. Einen eigenen Lauf in genau dieser Phase habe ich nicht getroffen, sie liegt im Startfenster (H1).

### Geänderte Kriterien

- **Kein Kriterium hat sich verschlechtert.** Die Bewertung aus dem ersten Durchgang gilt weiter.
- **Hinweise entfallen** bei:
  - N03 (Lizenz, V2)
  - N22 (Doku, V1)
  - N24 (G14 jetzt getestet)
  - N29 (Fragetext, V3)
  - N40 und N41 (Doku, V1 bis V3 und V6)
  - N13 (Gleichheit von `AnswerEvent` und `ScopeEvent` jetzt im Test des Baus)
  - N36 (keine Testlücke mehr)
- **Festlegungen:** F-N5 ist jetzt erfüllt, `--output` ist atomar und das Lastfenster bricht ab. F-N10 ist jetzt erfüllt, der Fragetext steht in `run.json`.
- **N14 und N15 neu belegt:** `--output` erzeugt weiterhin UTF-8 ohne BOM mit LF, Exit-Codes mit `--output` wie in der Tabelle oben.

### Gegenproben

Jede Gegenprobe ist eine Mutation an genau einer Stelle der Kopie. Danach lief `cargo test -p <crate> --all-features`, anschließend habe ich die Stelle aus dem Worktree zurückkopiert.

| ID | Mutation | Ergebnis | Roter Test |
|---|---|---|---|
| G11 | Kaltstart in jedem Modus | rot (vorher grün) | `each_mode_has_a_pass_and_only_the_first_search_is_cold` |
| G14 | „Belege in Sources“: ein Teil genügt (`any` statt `all`) | rot (vorher grün) | `report::tests::evidence_in_sources_needs_every_part` |
| G19 | Geschlossene Pipe bricht die Arbeit nicht ab | rot (vorher grün) | `a_closed_pipe_stops_the_work` |
| G21 | `--output`: Zieldatei auch bei Fehler oder Abbruch ersetzt | rot | `output_file_is_replaced_only_by_a_result` |
| G22 | `--output`: direkt in die Zieldatei statt in eine Temp-Datei | rot | `output_file_is_replaced_only_by_a_result` |
| G23 | `--output`: Temp-Datei bei Fehler oder Abbruch nicht gelöscht | rot | `output_file_is_replaced_only_by_a_result` |
| G24 | `--output`: Eingabeprüfung erst nach dem Öffnen der Datei | rot | `output_file_is_replaced_only_by_a_result` |
| G25 | Lastfenster ignoriert das Token | rot | `cancel_in_the_load_window_ends_it_and_marks_the_result` |
| G26 | Abbruch vor dem Datenordner schreibt kein Ergebnis | rot | `cancel_in_the_load_window_ends_it_and_marks_the_result` |
| G27 | Kaltstart der Antworten = erste Antwort (alte Regel) | rot | `report::tests::the_cold_start_is_the_first_answer_with_a_delta` |
| G28 | Fragetext fehlt in `run.json` | rot | `run_data_is_complete_and_free_of_personal_data` |
| G29 | Mock-Fabrik setzt `ui_language` nicht | rot | `tests::every_build_sets_the_language_of_the_run` (Programm, nur mit Feature `mock`) |
| G30 | `load_window_ms` = eingestelltes statt gemessenes Fenster | rot | `cancel_in_the_load_window_ends_it_and_marks_the_result` |

Alle 13 Gegenproben sind rot, keine endete mit einem Übersetzungsfehler. Die 12 Gegenproben des Baus zur Nacharbeit habe ich nicht einzeln wiederholt; meine 10 neuen decken dieselben Stellen ab.

### Prüfbefehle

| Befehl | Ergebnis |
|---|---|
| `cargo fmt --all --check` | sauber |
| `cargo test -p kb-cli -p kb-eval --all-features` | 65 grün, 0 rot. Je Ziel: kb-cli 3 + 4 + 8 + 8, kb-eval 13 + 1 (Programm) + 4 + 7 + 17. Das deckt sich mit der Tabelle im Bericht. Dauer 1 min 15 s. |
| `cargo clippy -p kb-cli -p kb-eval --all-targets --all-features -- -D warnings` | sauber (59 s) |
| `RUSTDOCFLAGS=-D warnings cargo doc -p kb-cli -p kb-eval --no-deps` | sauber (13 s) |
| `cargo clippy --workspace --all-targets --all-features -- -D warnings` | sauber (14 min 11 s) |
| `cargo test --workspace` | 75 Testziele, 597 grün, 0 rot, 3 ignoriert (15 min 2 s). Diesmal mit dem Target-Pfad in Windows-Schreibweise; die drei roten kb-index-Tests des ersten Durchgangs sind damit grün, sie waren umgebungsbedingt. |
| `cargo build -p kb-cli -p kb-eval --features kb-cli/mock,kb-eval/mock` | ok, Programme für die eigenen Fälle |

**Umfang:**

- `git status` nennt dieselben Pfade wie im ersten Durchgang.
- `git diff 3d06d93 -- kb-core corpus models.toml deny.toml Cargo.toml .github app` ist leer.
- `Cargo.lock` ist unverändert gegenüber dem ersten Durchgang: 93 Zeilen nur Zugänge, dieselben 8 Pakete.
- Die Prüfung auf Werkzeug- und Herstellernamen, Benutzer-, Temp- und Sitzungspfade, CR und BOM in `kb-cli/` und `kb-eval/` findet nichts.
- `BuildRequest::ui_language` ist ein Typ von kb-eval selbst, `kb-core` bleibt unberührt.

### Messwerte

Die Fremdlast lag zu Beginn bei 88 %, am Ende bei 11 %.

| Messung | Grenze | Wert |
|---|---|---|
| N06 kb-cli, längster Rückruf | 5 ms | 12,6 µs |
| N06 kb-eval, längster Rückruf | 5 ms | 5,5 µs |
| N25 Suche, Quellen und erstes Delta warm, Median (Soll 200 ms) | ±100 ms | 209,5 / 204,9 / 205,7 ms |
| N25 erstes Delta kalt (Soll 600 ms) | ±100 ms | 612,5 ms |
| N32 Lauf über `corpus/questions.toml` | – | 1,15 s |
| N38 10.000 Fragen lesen | 5 s | 1,06 s |
| N38 Auswertung 100 KB zu 1 MB | linear | 0,065 s zu 0,659 s, Faktor 10,1 |
| Strg+C im 30-s-Lastfenster bis Exit | – | 0,43 s |

### Neue Befunde

**Blocker:** keine.

**H1 (Hinweis, kein Handlungsbedarf, nicht aus der Nacharbeit):** Startfenster beim Strg+C. Ich habe das Ereignis per `GenerateConsoleCtrlEvent` sehr früh nach dem Prozessstart gesendet, gemessen an den Debug-Programmen:

- **Bis etwa 35 ms:** Das Ereignis geht verloren, der Lauf endet regulär. Beobachtet bei kb-eval mit Exit 3 in 2 von 2 Läufen und bei kb-cli mit Exit 3 in 1 von 1 Lauf.
- **Bei 38 bis 80 ms:** Windows beendet den Prozess teilweise mit dem Standardhandler (0xC000013A), weil der Handler von tokio noch nicht installiert ist.
- **Ab etwa 100 ms:** In allen Läufen kam 130 mit markiertem Ergebnis.
- **Zwei Strg+C mit nur 1 bis 5 ms Abstand:** In 1 von 11 Läufen kam 0xC000013A statt 130. Die Zieldatei blieb unberührt.

Das ist übliches Verhalten beim Start unter Windows, und von Hand ist dieses Fenster praktisch nicht zu treffen. Ich empfehle keine Änderung und erwähne es nur der Vollständigkeit halber.

**Nicht geprüft:**

- Den Lauf der CI auf `windows-latest` habe ich nicht geprüft, weil es keinen Push gab.
- Ein Abbruch genau während des Lesens von Konfiguration und Katalog liegt im Startfenster (H1); geprüft habe ich ihn nur per Code und README.
- Ein zweites Strg+C, das die Temp-Datei von `--output` liegen lässt (so steht es im README), habe ich nicht erzwungen. Der Abbruch über die Mocks endet so schnell, dass in allen Läufen der reguläre Weg die Temp-Datei entfernte.
- Die Teile mit echter Kette (N17, N30, N33, N34, N35) bleiben Phase 2.
