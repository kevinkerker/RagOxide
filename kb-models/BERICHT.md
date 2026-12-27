# Bericht Paket C (`kb-models`)

Stand 2026-11-27. Gebaut gegen `docs/abnahme-kb-models.md` Fassung 3 auf dem Branch `paket-c-kb-models` (von `main` `bb7257b`, mit `kb-core` Fassung 11). Nicht committet; das tut nach der Prüfung die Hauptsitzung (ADR 0110). Messwerte und Beschreibung stehen ausführlich im README; hier die Nachweise.

## Was gebaut wurde

- `src/format.rs`: die Formattabelle (ADR 0163, F-C12) mit den Zeilen `embeddinggemma-2`, `bge-reranker-v2-m3` und `gte-multilingual-reranker-base`; der einzige Ort mit Modell-`id`s.
- `src/runtime.rs`: Rolle und Ordner prüfen, Graph (`.onnx`) und `tokenizer.json` finden (F-C1), ONNX-Runtime-Umgebung ohne Telemetrie, Sitzung mit `threads` und `inter_threads` 1 (F-C7), Prüfung von Ein- und Ausgaben, Sondertoken.
- `src/text.rs`: Kürzen am Ende eines Tokens mit erneuter Kodierung (F-C4, F-C5).
- `src/gate.rs`: Sperre der Sitzung, ein Lauf zur Zeit, wartende Anfragen vor wartenden Dokumentläufen (ADR 0165), Abbruch beim Warten, Diagnose (`hold_runs`, Laufprotokoll).
- `src/embedder.rs`: `OnnxEmbedder` (`Embedder`) und `EmbeddingTokenCounter` (`TokenCounter`, teilt den Tokenizer).
- `src/reranker.rs`: `OnnxReranker` (`Reranker`), Stapel 1, Sigmoid.
- `testdata/`: vier Testmodelle (215 KB) mit Erzeugungsskript, Referenz-Ids von Python `tokenizers` für C41 und Skript dazu.
- `tests/`: 55 Tests in 7 Dateien (davon 15 mit echten Modellen in `real_models.rs`), `examples/measure.rs` (Messprogramm C30, Beispielname `measure-models`), `README.md`, dieser Bericht.

## Nacharbeit nach dem ersten Prüfdurchgang (2026-11-27)

Grundlage: `docs/pruefung/kb-models.md` (erster Durchgang ohne FAIL) und die Festlegungen des Projektmanagers. Die Tabelle „Kriterien“ weiter unten gibt den Stand vor der Nacharbeit wieder; Änderungen stehen hier.

1. **`token_counter c21` robust:** Basis 200 KB gegen 2 MB (die Größen des Kriteriums, 100 KB und 1 MB, werden weiter ohne Panik gezählt), je Größe Bestwert aus fünf abwechselnden Messungen, Grenze weiter Faktor 20. Unter Volllast (22 Rechenprozesse, CPU 100 %): 20 von 20 Läufen grün, Faktor höchstens 13,7 (Text) bzw. 14,9 (ohne Leerraum), meist 6 bis 11. Mit Bestwert aus drei lag der Faktor einmal bei 18,3; deshalb fünf. Gegenprobe quadratischer Zähler (zusätzliche Schleife über (Länge/64)² im Zähler): rot (Faktor 19,8 und 28,5).
2. **`queries_interleave_with_a_running_call` deterministisch:** Drei Runden während eines laufenden `embed_documents` mit 40 Chunks; je Runde wird mit `hold_runs` gewartet, bis ein Chunk des Aufrufs an der Sperre wartet, dann die Anfrage gestellt, bis auch sie wartet; danach muss sie der nächste Lauf sein. Gemessen wird also ab dem Warten an der Sperre. Unter Volllast 20 von 20 grün. Gegenprobe faire Sperre (Ticket): rot.
3. **C28 mit echten Modellen nach ADR 0186:** Der Test misst vor dem Einlesen die CPU-Last (drei Proben über PowerShell). Die Reihenfolge (höchstens der laufende Chunk vor der Anfrage) prüft er immer; die 0,5 s nur bei einer Last unter 20 %, sonst gibt er Zeiten und Last aus. Schlusslauf (16:00 bis 16:15): Fremdlast vorher 67 %, Zeitgrenze deshalb nicht geprüft und so ausgegeben; Reihenfolge eingehalten, Zeiten 40 bis 354 ms. Wiederholung um 16:20 bei 35 %: 293 bis 441 ms, ebenfalls nicht geprüft. Den Zweig mit Zeitgrenze (Last unter 20 %) hat in dieser Sitzung kein Lauf erreicht; die Last lag die ganze Zeit darüber.
4. **CPU-Arena:** Nachmessung im Release-Bau, abwechselnd an und aus (README, „Nachmessung: Speicher-Arena an und aus“). Embedder: Speicher nach 2.048 Token 0,35 statt 1,45 GB, nach Chunks 0,34 statt 0,48 GB; `embed_documents` 1,62 gegen 1,69 Chunks/s (−4 %), `embed_query` 37 bis 48 gegen 39 bis 48 ms (gleich). Eingabe mit 2.048 Token nach der abwechselnden Messung der unabhängigen Prüfung (Release-Bau, viermal abwechselnd): 3.525 ms ohne gegen 3.650 ms mit Arena, Streuung 3.200 bis 4.090 ms, kein Unterschied; `embed_documents` und `embed_query` dort ebenfalls gleich; privat nach 2.048 Token 0,35 statt 1,46 GB. Reranker: `rerank` mit 20 Chunks 16 bis 44 % langsamer (auch bei 0 bis 3 % Fremdlast), Speicher nach Last 0,93 statt 1,07 GB. Nach der Regel „mehr als 10 % Tempo, nicht übernehmen“: **Embedder ohne Arena übernommen, Reranker behält die Arena.** Beide Modelle in einem Prozess nach Last 1,34 statt 2,43 GB. Fremdlast je Reihe im README (0 bis 62 %).
5. **Diagnose-API** (`hold_runs`, `run_log`, `runs_started`, `waiting_runs`, `query_input`, `document_input`, `pair_input`, dazu die Typen `ModelInput`, `RunHold`, `RunKind` und das neue `set_stop_running_runs`) mit `#[doc(hidden)]` und dem Satz „Only for tests and measurement.“ im Rustdoc.
6. **Kleinigkeiten:** `gate.rs` verringert beim Abbruch nur den Wartezähler der eigenen Art; `reranker.rs` rechnet die Zahl der Sondertoken mit `saturating_sub`. Neuer Test je Embedder und Reranker (`the_cancel_check_between_runs_works_on_its_own`): Stoppen in ONNX Runtime per `set_stop_running_runs(false)` aus, die Prüfung zwischen den Läufen allein beendet den Aufruf mit `Cancelled`; Gegenprobe Prüfung in der Schleife und beim Warten entfernt: beide rot.
7. **Eine ONNX-Runtime-Umgebung je Prozess:** README-Abschnitt jetzt „Bekannte Grenzen“, als Punkt für Paket O, mit beiden Reihenfolgen (kb-models zuerst oder docling zuerst, beides scheitert) wie im Prüfbericht belegt.
8. **Name des Beispiels:** `[[example]] name = "measure-models"` in `kb-models/Cargo.toml` (mit Kommentar), weil `kb-index` schon ein Beispiel `measure` hat und beide im selben Ausgabeordner landen (cargo issue 6313). Aufrufe in README und im Kopf des Beispiels angepasst. `cargo test --workspace --no-run 2>&1 | grep -i collision`: keine Ausgabe.

Gegenproben der Nacharbeit (je mit Zurücksetzen und `sha256sum -c` über `src/*.rs`, alle OK): quadratischer Zähler → `token_counter c21` rot; faire Sperre → `concurrency queries_interleave` rot; Prüfung zwischen den Läufen entfernt → `embedder` und `reranker the_cancel_check_between_runs_works_on_its_own` rot. Nachgeprüft am neuen Stand: Stapel 8 → `reranker c23` rot; alle drei Abbruchwege entfernt → `embedder c16` und `reranker c26` rot; faire Sperre → `concurrency c28_a_query_overtakes_two_waiting_calls` rot.

Schlussläufe der Nacharbeit (`CARGO_BUILD_JOBS=6`):

| Lauf | Ergebnis |
| --- | --- |
| `cargo fmt --all --check` | ohne Befund |
| `cargo clippy --workspace --all-targets --all-features -- -D warnings` | ohne Warnung |
| `RUSTDOCFLAGS=-D warnings cargo doc -p kb-models --no-deps` | ohne Warnung |
| `cargo test -p kb-models` ohne Variable | grün: 55 Tests (concurrency 5, construction 11, embedder 11, mock_comparison 4, real_models 15 „übersprungen“, reranker 6, token_counter 3) |
| `cargo test -p kb-models` mit Variable (16:00 bis 16:15, Last vorher 51 bis 62 %) | grün: 55 Tests; `real_models` 15 in 850 s; C17 37/50, C24 45 (ohne Überschrift 40), C41 41, C16 1 ms, C26 4/1 ms |
| `cargo test --workspace --no-fail-fast` (16:16 bis 16:19, parallel fremde Bauprozesse) | grün: 73 Testprogramme, 548 bestanden, 0 fehlgeschlagen, 3 ignoriert. Herkunft: 546 im ersten Schlusslauf plus die 2 neuen Abbruchtests (`the_cancel_check_between_runs_works_on_its_own` in `embedder.rs` und `reranker.rs`); `c21` und `queries_interleave` sind geändert, nicht neu. In `kb-models` sind es 55 statt 53 Tests (eine frühere Angabe von 56 in diesem Bericht war falsch). |
| Belastung: `concurrency queries_interleave` und `token_counter` je 20-mal unter Volllast (CPU 100 %) | 20/20 und 20/20 grün |

## Kriterien

| Kriterium | Stand | Beleg |
| --- | --- | --- |
| C01 | erfüllt | `git status`: geändert nur `Cargo.lock`, `kb-models/Cargo.toml`, `kb-models/src/lib.rs`; neu nur unter `kb-models/`. `Cargo.lock` siehe unten. |
| C02 | erfüllt | `kb-models/Cargo.toml`: aus dem Workspace nur `kb-core`; `features = ["mock"]` nur unter `[dev-dependencies]`. Kein Fach-Crate; Tests lesen nur Dateien aus `kb-index/testdata/embedding-test/`. |
| C03 | erfüllt bis auf `cargo deny` lokal | Alle Abhängigkeiten mit `=x.y.z`, `ort` und `tokenizers` nach F-C10; Lizenzen (Abschnitt unten) alle in `allow` von `deny.toml`. `cargo deny` ist lokal nicht installiert, **nicht lokal geprüft**, nur in der CI. Laufzeitbibliotheken unten. |
| C04 | erfüllt | Suche in `kb-models/src` (ganze Wörter, ohne Groß/Klein) nach `model_q8_acc4`, `model_int8`, `onnx_data`, `huggingface`, `github`, `models-1`, `resolve` und nach 40-stelligen Hexfolgen: kein Treffer. `embeddinggemma`, `bge`, `gte-multilingual-reranker-base`: nur `src/format.rs`. Kein Vergleich einer `id` mit festem Text außerhalb. |
| C05 | erfüllt | `concurrency.rs::c05_calls_do_not_block_the_executor` (Testmodelle, Laufzeit mit einem Thread, Ticker alle 2 ms): `embed_documents` 20 Chunks 150 Ticks in 1,52 s, `rerank` 20 64 Ticks in 0,60 s, `count_tokens` 1 MB 118 Ticks in 1,38 s. Echt (`real_models.rs::c05…`, Ticker alle 10 ms): 967 Ticks in 16,4 s, 718 in 12,2 s, 391 in 6,8 s. Gegenprobe rot. |
| C06 | erfüllt | Kein `unsafe` (Workspace-Lint, Clippy grün); keine eigene Laufzeit, nur `Handle::spawn_blocking` der Laufzeit des Aufrufers. |
| C07 | erfüllt | `construction.rs`: alle Pfadformen (mit `/`, Leerzeichen, abschließendem Trenner, `\\?\`, kleiner Laufwerksbuchstabe) ergeben bitgleiche Vektoren; relative Ordner (auch `\x`) `InvalidInput`; `space()` = `id` und `dimension`, unverändert über Aufrufe; falsche Rolle `InvalidInput` (Embedder und Reranker, `new` und `with_format`). |
| C07-mac | erfüllt (macOS, 2026-12-23) | `construction.rs::the_folder_may_be_given_in_the_spellings_of_macos` (nur macOS): Ordner `…/Prüf Ordner/Modell Ordner` mit `/`, Leerzeichen, abschließendem `/` und `//`, `.` und `..`, Umlaut in NFD (Ordner in NFC angelegt) ergeben bitgleiche Vektoren; `\\?\…` und `C:\…` sind dort relativ und `InvalidInput`. Abschnitt „macOS (B10)“. |
| C08 | erfüllt | `construction.rs`: fehlender Graph, fehlende Gewichte (`model.onnx_data`), fehlender Tokenizer, zwei `.onnx`, kein Graph im Eintrag, Zufallsbytes, ungültiges JSON, falsche Ein-/Ausgaben, falsche Ausgabeform, fehlende Sondertoken: `Error::Model` mit `id` und Dateiname. Schreibgeschützter Ordner funktioniert; Modellordner, Zielordner und Arbeitsordner unverändert (Namen, Größen, Zeitstempel). |
| C09 | erfüllt | Testmodell und echt: `dimension` 0, 769, 1024 ergeben `Error::Model` mit beiden Zahlen; 768/512/256 haben genau diese Länge; Abweichung zu den neu normierten ersten Werten höchstens 1e-6. Gegenprobe rot. |
| C10 | erfüllt | Laden beim Erzeugen: `construction.rs::files_are_loaded_once_when_built` benennt die Ordner nach dem Erzeugen um, alle Aufrufe gelingen weiter. Ladezeiten unten. |
| C11 | erfüllt | Leere, Leerraum-, Zeilenumbruch- und U+3000-Anfragen `InvalidInput`; Länge = `dimension`, endlich, Norm 1 ± 1e-5 (Test und echt). |
| C12 | erfüllt | Eingabe Zeichen für Zeichen (`query_input`, Ids = Kodierung des Textes, Dekodierung `<bos>task: search result \| query: …<eos>`). Echt: Kosinus Anfrage/Dokument desselben Textes 0,970352 (< 0,9999). Gegenproben rot. |
| C13 | erfüllt | `title: I. - Die Grundrechte / Art 1 \| text: …` und `title: none \| text: …` Zeichen für Zeichen; echt Kosinus mit/ohne Titel 0,892746. Gegenprobe rot. |
| C14 | erfüllt | Ein Vektor je Chunk in Reihenfolge, leere Liste → leere Liste, leerer und Leerraum-Text → normierter Vektor (Test und echt). |
| C15 | erfüllt | Bitgleich über Aufrufe, Reihenfolge, Nachbarn und Instanzen (Test und echt). |
| C16 | erfüllt | Vor dem Aufruf: sofort `Cancelled`, kein Lauf gestartet. Während 50 Chunks: `Cancelled` ohne Teilergebnis, kein Lauf nach dem Abbruch, nächster Aufruf gelingt. Echt, 8 Threads, Schlusslauf: **2 ms** (≤ 1 s), weil ein Abbruch den laufenden Lauf in ONNX Runtime stoppt (`RunOptions::terminate`). Vorher, nur zwischen den Läufen geprüft: 560 ms und unter starker Fremdlast 1.130 ms (über 1 s); deshalb ergänzt. Fallenlassen der Future stoppt die Arbeit ebenfalls. Gegenprobe rot. |
| C17 | erfüllt | Kosinus Passagen mindestens **0,99967**, Fragen mindestens **1,000000** (≥ 0,999); Top-1 **37**, Top-5 **50** von 52 (Grenzen 37 und 49; gemessen 38 und 50). Abweichung erklärt: gespeicherte Passagenvektoren mit Stapel 8 gerechnet (Skript der Arbeitsablage `batch=8`), das Paket mit Stapel 1. |
| C18 | erfüllt | 20.000-Token-Anfrage und -Chunk: ≤ 2.048 Token, bitgleich zur gekürzten Eingabe (Test und echt); 1.000 Überschriftenteile: Titel ≤ 128 Token, Vektor normiert. Eingabe mit 2.048 Token: 3,6 bis 3,9 s (8 Threads, Release), 5,3 bis 5,6 s (4 Threads); privater Speicher danach 1,45 GB. |
| C19 | erfüllt | Zählung = unabhängige Kodierung mit der Tokenizer-Bibliothek (40 Passagen, echt); leer 0; deterministisch; fünf feste Texte mit Zahlen aus Python `tokenizers` 0.23.3: 11, 12, 13, 24, 12 (echt) bzw. 28, 40, 36, 55, 36 (Testtokenizer). |
| C20 | erfüllt | Code: `token_counter()` klont den `Arc<Tokenizer>`. Test `c20…`: `tokenizer.json` gelöscht, danach Zähler erzeugt, zählt richtig. |
| C21 | erfüllt | Echt (Debug-Bau): Text 100 KB 417 ms, 1 MB 5.133 ms (Faktor 12,3); ohne Leerraum 192 ms und 1.736 ms (Faktor 9,0). Testtokenizer ebenso unter Faktor 20. |
| C22 | erfüllt | Je Chunk ein Score in Reihenfolge, endlich, in `[0, 1]`; Token ausgelöst → `Cancelled` vor allem (auch bei leerer Anfrage); leere Anfrage → `InvalidInput`; leere Liste → leere Liste. Testmodelle (beide), bge und gte. |
| C23 | erfüllt | Allein, unter 19 anderen und umgekehrt bitgleich: beide Testmodelle (die durch `DynamicQuantizeLinear` stapelabhängig sind), bge, gte. Gegenprobe Stapel 8: rot mit Testmodell und mit bge. |
| C24 | erfüllt | Paar `I. - Die Grundrechte / Art 1\n(1) Die Würde …` Zeichen für Zeichen, Ids = Paarkodierung; ohne Überschrift nur der Text. Echt: Top-1 **45** von 52 mit Überschrift (Grenze 44, gemessen 45), **40** ohne Überschrift. Gegenprobe rot. |
| C25 | erfüllt | Chunk 2.000, Anfrage 1.000, Überschrift 500 Token: Score ohne Fehler, ≤ 512 Token, Anfrage ≤ 128, Text **316** Token (bge und gte), Score bitgleich zum passend gekürzten Chunk. Testmodelle ebenso (BERT-Format mit seiner Grenze 128). Gegenprobe rot. |
| C26 | erfüllt | Vor dem Aufruf sofort `Cancelled`; während 20 Chunks `Cancelled` ohne Teilergebnis, kein Lauf nach dem Abbruch. Echt, 8 Threads, Schlusslauf: bge **8 ms**, gte **3 ms** (≤ 0,5 s; vor dem Stoppen in ONNX Runtime 352 und 94 ms); nächster Aufruf gelingt. Gegenprobe rot. |
| C27 | erfüllt | Testmodelle: 6 Tasks, 240 gemischte Aufrufe, Laufzeit mit 4 Threads, bitgleich zu nacheinander. Echt: 5 Tasks, 200 Aufrufe, ebenso. |
| C28 | erfüllt | Testmodelle: Anfrage läuft als nächster Lauf nach dem laufenden Chunk; zwei wartende `embed_documents` plus Anfrage → Anfrage als erster Lauf (Laufprotokoll `[(0, Query), (1, Document), …]`). Gegenprobe FIFO-Sperre: rot. Echt, Schlusslauf: `embed_query` während 50 Chunks 69 bis **313 ms** (≤ 0,5 s), höchstens der laufende Chunk dazwischen; erster Gesamtlauf 103 bis 324 ms; ruhige Wiederholung 195 bis 351 ms. **Unter starker Fremdlast (37 bis 76 % CPU) zweimal rot: 742 ms und 500 ms**, weil der laufende Chunk dann 0,6 bis 1,1 s dauert (offene Frage unten). `rerank` 20 allein 5,85 s, während `embed_documents` 8,45 s (Schlusslauf, Debug-Bau). README beschreibt die Regel. |
| C29 | erfüllt | `mock_comparison.rs`: Abläufe von `:452`, `:476`, `:762`, `:1077`, `:1825` mit Mocks und Paket, Vertragsmerkmale gleich; zehn Abweichungen im README; zusätzlich unter `futures::executor::block_on`. |
| C30 | erfüllt | Protokoll im README mit Prozessor, Datum, Fremdlast, Lade-, Anfrage-, Durchsatz-, Rerank- und Speicherwerten bei 4 und 8 Threads; Messprogramm `examples/measure.rs` (`--example measure-models`). Abweichungen über 25 % mit Ursache (Fremdlast, Gegenprobe mit dem Messprogramm des Embedding-Tests). |
| C31 | erfüllt | Testmodelle 215 KB unter `testdata/models/`, Ein-/Ausgaben wie die echten Graphen, Tokenizer mit den Sondertoken; Skript und Versionen im README. Ohne Modellordner laufen 38 Tests (alle außer `real_models.rs`). |
| C32 | erfüllt | SHA-256 aller Dateien gegen `models.toml` vor der Nutzung, falsche Datei → klares Scheitern; ohne Variable 15 × „übersprungen: … braucht die Variable RAGOXIDE_TEST_APP_MODELS_DIR“ auf der Standardfehlerausgabe (am Test-Capture vorbei), Tests bestehen. Fehlt nur der Ordner des Ausweich-Rerankers: „nicht testbar … (C41)“, übrige Tests laufen (geprüft mit einem Ordner ohne gte). |
| C33 | erfüllt bis auf CI | Schlussläufe unten. CI auf `windows-latest` **nicht geprüft** (kein Push). |
| C34 | erfüllt | Jede Zusage im Rustdoc von `Embedder`, `Reranker`, `TokenCounter`, `EmbeddingSpace` hat einen Test (Tabelle unten). Gegenproben unten, alle über die öffentlichen Methoden. |
| C35 | erfüllt | NUL, kombinierende Zeichen allein, Emoji, Bidi-Steuerzeichen, BOM, Sondertoken als Text, 1 MB, 10.000 Ein-Wort-Chunks: keine Panik; 1.000 Chunks 255 ms, 10.000 Chunks 2.717 ms (Faktor 10,6, linear). Fehlermeldungen (beschädigtes Testmodell bei Anfrage und Chunk, Abbruch, leere Anfrage) ohne die Zeichenfolge. |
| C36 | erfüllt | Netz: siehe Nachweis unten (keine Verbindung nach außen, nur 127.0.0.1). Tests in eigenen Ordnern unter `CARGO_TARGET_TMPDIR`, `target/tmp` nach dem Lauf leer; Temp-Ordner des Systems vor und nach `cargo test -p kb-models` ohne Neubau gleich. README nennt den Download von ONNX Runtime beim Bau. |
| C37 | erfüllt | `README.md` mit allen verlangten Abschnitten. |
| C38 | erfüllt | Dieser Bericht. |
| C39 | erfüllt | Bezeichner, Dateinamen, Kommentare englisch; README, Bericht deutsch; `missing_docs` ohne Warnung und `cargo doc` mit `-D warnings` grün; Suche nach Werkzeug-, Assistenten-, Benutzer- und Temp-Pfaden ohne Treffer; alle Textdateien UTF-8 ohne BOM mit LF. |
| C40 | NICHT TESTBAR | Release `models-1` fehlt (ADR 0162); führt der Prüfer aus, siehe unten. |
| C41 | erfüllt | Zweites Testmodell (Padding-Id 0, `token_type_ids`, `[batch]`, Höchstlänge 128) über `with_format` besteht C22, C23, C25, C26 ohne weiteren Code. gte über seine Zeile: C22, C23, C25, C26 grün; Ids Token für Token gleich den Python-Ids (`testdata/gte-pairs.json`: vier Paare, ein Paar über 512 Token → erste 511 Ids plus `</s>`), `token_type_ids` nur Nullen, kein Auffüllen. Top-1 **41** von 52 (Recherche 41); Scores der richtigen Stelle: min 0,280, Q1 0,499, Median 0,585, Q3 0,668, max 0,870. |

### Zusagen des Rustdoc und ihre Tests (C34)

| Zusage | Test |
| --- | --- |
| `TokenCounter`: ohne Sondertoken und Präfix, deterministisch, leer 0 | `token_counter.rs::c19…`, `real_models.rs::c19_c21…` |
| `Embedder`: Präfixe für Anfrage und Dokument | `embedder.rs::c12…`, `real_models.rs::c12_c13…` |
| `Embedder`: Matryoshka vor dem Normieren, Ausgabe `f32` | `construction.rs::matryoshka…`, `real_models.rs::c09…` |
| `space()`: Modell und Dimension aus dem Eintrag | `construction.rs::space_is_id_and_dimension…`, `mock_comparison.rs` |
| `embed_query`: leer/Leerraum `InvalidInput` | `embedder.rs::c11…`, `real_models.rs::c11_c14_c15…` |
| `embed_documents`: Titel aus Überschriftenpfad, ein Vektor je Chunk in Reihenfolge, kleine Stapel, `cancel` zwischen Stapeln | `embedder.rs::c13…`, `c14…`, `c16…`, `dropping_the_call…`, `real_models.rs::c16…` |
| `Reranker`: ein Score je Chunk in `[0, 1]`, Reihenfolge, über Aufrufe vergleichbar, `cancel`, leere Anfrage | `reranker.rs::c22…`, `c26…`, `real_models.rs::c22_c23…`, `c26…` |
| `Reranker`: Überschrift vor dem Text | `reranker.rs::c24…`, `real_models.rs::c24_c41…` |
| `Reranker`: Score unabhängig von den anderen Chunks | `reranker.rs::c23…`, `real_models.rs::c22_c23…` |
| `Reranker`: eigener Tokenizer und Grenze, Kürzung am Ende | `reranker.rs::c25…`, `real_models.rs::c25…` |
| `EmbeddingSpace`: Länge = `dimension` | `embedder.rs::c11…`, `construction.rs::matryoshka…` |
| Allgemein: `Send + Sync`, `Arc<dyn …>` | `concurrency.rs::c27…`, `real_models.rs::c27…`, `mock_comparison.rs` |
| Allgemein: nicht auf dem Executor | `concurrency.rs::c05…`, `real_models.rs::c05…` |
| Allgemein: Abbruch ohne Teilergebnis mit `Cancelled` | `embedder.rs::c16…`, `reranker.rs::c26…` |
| Allgemein: keine Panik bei falscher Eingabe | `embedder.rs::c35…` |
| Allgemein: Pfade in jeder absoluten Form | `construction.rs::the_folder_may_be_given…` |

## Gegenproben (C34)

Je eine Regel verändert, Test laufen lassen, Datei aus der Sicherung zurückgeschrieben und per SHA-256 verglichen (alle sieben Quelldateien danach gleich der Prüfsumme vor den Gegenproben, `sha256sum -c` OK). Ausgeführt am Stand des Schlusslaufs (nach dem Einbau des Stoppens in ONNX Runtime noch einmal vollständig).

| Regel | Veränderung | Test | Ergebnis |
| --- | --- | --- | --- |
| Präfix der Anfrage | `query_prefix: ""` | `embedder c12` | rot |
| Präfix des Dokuments | `document_prefix: "{title} "` | `embedder c12` | rot |
| Titel aus dem Überschriftenpfad | Titel immer `none` | `embedder c13` | rot |
| Neunormierung nach der Kürzung | Division durch die Norm entfernt | `construction matryoshka` | rot |
| Stapel 1 beim Reranker | `PAIR_BATCH = 8` | `reranker c23` (Testmodell) | rot |
| Stapel 1 beim Reranker, echtes Modell | `PAIR_BATCH = 8` | `real_models c22_c23` (bge) | rot |
| Überschrift im Paar | Überschrift nie verwendet | `reranker c24` | rot |
| Kürzung nur der zweiten Folge | Kürzung nach den Token der ersten Folge | `reranker c25` | rot |
| Abbruch zwischen den Läufen (Embedder) | Prüfung in der Schleife, beim Warten und das Stoppen des laufenden Laufs entfernt | `embedder c16` | rot |
| Abbruch zwischen den Läufen (Reranker) | ebenso | `reranker c26` | rot |
| Auslagerung in den Blocking-Thread | immer im aufrufenden Thread | `concurrency c05` | rot |
| Vorrang der Anfrage (Option 3 aus ADR 0165) | faire Sperre in Reihenfolge des Eintreffens (Ticket) | `concurrency c28_a_query_overtakes_two_waiting_calls` | rot |

## Schlussläufe

Alle am Endstand, 2026-11-27, `CARGO_BUILD_JOBS=6`, Debug-Profil mit `debug = 0`.

| Lauf | Ergebnis |
| --- | --- |
| `cargo fmt --all --check` | ohne Befund |
| `cargo clippy -p kb-models --all-targets --all-features -- -D warnings` | ohne Warnung |
| `RUSTDOCFLAGS=-D warnings cargo doc -p kb-models --no-deps` | ohne Warnung |
| `cargo test -p kb-models` ohne `RAGOXIDE_TEST_APP_MODELS_DIR` | grün: 53 Tests (concurrency 5, construction 11, embedder 10, mock_comparison 4, real_models 15 mit „übersprungen“, reranker 5, token_counter 3), 0 fehlgeschlagen |
| `cargo test -p kb-models` mit `RAGOXIDE_TEST_APP_MODELS_DIR` (11:05 bis 11:20) | grün: 53 Tests, 0 fehlgeschlagen; `real_models` 15 Tests in 865 s |
| `cargo clippy --workspace --all-targets --all-features -- -D warnings` (11:21 bis 11:27) | ohne Warnung |
| `cargo test --workspace` (11:27 bis 11:39) | grün: 73 Testprogramme, 546 bestanden, 0 fehlgeschlagen, 3 ignoriert (in anderen Paketen) |

Frühere Läufe mit echten Modellen am selben Tag: der erste Gesamtlauf hatte einen Fehler im Test C25 selbst (Zeilenumbruch im erzeugten Überschriftentext, Test korrigiert); ein Lauf unter starker Fremdlast scheiterte an den Zeitgrenzen von C16 (1.130 ms) und C28 (742 ms), danach kam das Stoppen laufender Läufe beim Abbruch hinzu, und eine Wiederholung von C28 scheiterte mit 500 ms knapp unter Last; in ruhigeren Läufen lag C28 bei 324, 351 und 313 ms. Platz auf C: vor dem Bau 97 GB frei, am Ende 70 GB.

## Messwerte mit Fremdlast

Release-Bau, `examples/measure.rs`, 2026-11-27 10:17 bis 10:26, Intel Core Ultra 7 155H. Fremdlast vor den Reihen 5 bis 65 % CPU (keine fremden Bauprozesse). Vollständige Tabelle im README.

- **Ladezeiten (C10):** EmbeddingGemma 2 Tokenizer 1,00 bis 1,31 s, Sitzung 0,60 bis 2,22 s; bge Tokenizer 0,71 bis 1,08 s, Sitzung 0,43 bis 0,96 s; gte Tokenizer 0,73 bis 0,80 s, Sitzung 0,44 bis 0,61 s.
- **Embedding (8 / 4 Threads):** `embed_query` Median 31,5 bis 47,0 / 36,3 bis 42,4 ms; `embed_documents` 2,13 bis 2,28 / 1,37 bis 1,53 Chunks/s (400 Token); Eingabe mit 2.048 Token 3,6 bis 3,9 / 5,3 bis 5,6 s.
- **Reranking bge (8 / 4 Threads):** 5 Chunks 1,33 bis 1,54 / 2,04 bis 2,23 s; 10 Chunks 2,90 bis 3,28 / 4,48 bis 4,88 s; 20 Chunks 6,23 bis 6,77 / 9,50 bis 9,78 s. gte: 0,61 / 1,37 / 2,77 s (8) und 0,97 / 1,91 / 3,98 s (4).
- **Speicher privat:** Embedder 0,34 GB geladen, 0,48 GB nach 400-Token-Chunks, 1,45 GB nach einer Eingabe mit 2.048 Token; bge 0,93 / 1,07 GB; gte 0,71 / 0,84 GB; beide zusammen 1,18 GB geladen, 2,43 GB nach Last mit 2.048 Token.
- **Abweichungen über 25 % (C30):** Tempo 25 bis 90 % schlechter als im Embedding-Test. Ursache Fremdlast: Das Messprogramm des Embedding-Tests selbst (`bench-ingest`, gleiche Datei, 8 Threads, Stapel 1) kam unmittelbar danach auf 2,37 statt 3,23 Chunks/s, so viel wie dieses Paket. Speicher nach dem Laden +26 % beim Embedder (0,34 statt 0,27 GB). Neu: 2.048-Token-Eingaben lassen die Arena dauerhaft auf 1,45 GB wachsen.
- **Tests mit echten Modellen, Schlusslauf (Debug-Bau, 8 Threads, 11:05 bis 11:20, Last vorher 4 bis 25 %, parallel Tests von Paket F):** C16 2 ms, C26 8 / 3 ms, C28 69 bis 313 ms, `rerank` 20 allein 5,85 s, während `embed_documents` 8,45 s, `embed_documents` mit 357 Passagen 132 s, Eingabe mit 2.048 Token 3,1 s.
- Eine ruhige Wiederholung des Messprogramms war nicht möglich: Die Last lag während der Messreihen bei 30 bis 70 %.

## Nachweis ohne Netz (C36)

Gemessen mit einem PowerShell-Wächter, der alle 200 ms `Get-NetTCPConnection` und `Get-NetUDPEndpoint` nach Einträgen der Testprogramme von `kb-models` (`real_models-*`, `construction-*`, `embedder-*`, `reranker-*`, `concurrency-*`, `token_counter-*`, `mock_comparison-*`) und des Messprogramms `measure` abfragt und jeden Eintrag protokolliert. Ergebnis über den ersten Lauf mit echten Modellen, alle Messreihen und die Gegenproben: **0 Einträge** bei 1.363 Abfragen mit laufendem Prozess (10 verschiedene Programme). Im Schlusslauf (alle Testprogramme mit echten Modellen, 2.281 Abfragen) sah der Wächter 7 Einträge, **alle auf 127.0.0.1** (je ein gebundener Port und eine Verbindung zum Nachbarport auf derselben Maschine, bei Start der Testprogramme); das ist die erlaubte Verbindung zur eigenen Maschine. Welches Testprogramm sie öffnete, ließ sich nicht zuordnen. Keine Verbindung nach außen. Grenze der Methode: Eine Verbindung, die zwischen zwei Abfragen auf- und abgebaut wird, sähe der Wächter nicht. Der Download von ONNX Runtime beim Bau von `ort-sys` ist davon nicht berührt (README).

## Abhängigkeiten

| Crate | Version | Zweck | Lizenz |
| --- | --- | --- | --- |
| `ort` | `=2.0.0-rc.15` (Features `std`, `download-binaries`, `tls-rustls` wie docling.rs) | ONNX Runtime 1.31.0 statisch | MIT OR Apache-2.0 |
| `tokenizers` | `=0.23.2` (`default-features = false`, `fancy-regex`) | `tokenizer.json` | Apache-2.0 |
| `tokio` | `=1.54.1` (`rt`) | `spawn_blocking` | MIT |
| `futures` (Tests) | `=0.3.34` | Mock-Abläufe unter `block_on` | MIT OR Apache-2.0 |
| `serde_json` (Tests) | `=1.0.154` | Testdaten lesen | MIT OR Apache-2.0 |
| `sha2` (Tests) | `=0.10.9` | Prüfsummen der echten Modelle | MIT OR Apache-2.0 |
| `tempfile` (Tests) | `=3.27.0` | temporäre Ordner | MIT OR Apache-2.0 |

Neue transitive Crates (über `tokenizers` 0.23.2): `castaway` 0.2.4 (MIT), `compact_str` 0.9.1 (MIT), `daachorse` 3.0.3 (MIT OR Apache-2.0), `dary_heap` 0.3.9 (MIT OR Apache-2.0), `fancy-regex` 0.17.0 (MIT), `rayon-cond` 0.4.0 (Apache-2.0/MIT), `static_assertions` 1.1.0 (MIT OR Apache-2.0). Lizenzen aus den `Cargo.toml` der Crates gelesen. Keine direkte Abhängigkeit ist mir als nicht mehr gepflegt bekannt; `cargo deny check` lief nur nicht lokal.

**Laufzeitbibliotheken für Paket O** (Importtabelle von `measure.exe` und der Testprogramme, ohne verzögertes Laden): `DirectML.dll`, `d3d12.dll`, `dxgi.dll`, `MSVCP140.dll`, `MSVCP140_1.dll`, `VCRUNTIME140.dll`, `VCRUNTIME140_1.dll`, dazu Windows-Bibliotheken (`KERNEL32`, `ADVAPI32`, `ntdll`, `SETUPAPI`, `dbghelp`, `bcryptprimitives`, `api-ms-win-crt-*`, `api-ms-win-core-*`). Eine `DirectML.dll` wird nicht neben das Programm kopiert (kein Feature `copy-dylibs`), sie kommt aus `System32`. Die Lizenzbedingungen von `DirectML.dll` und der Visual-C++-Laufzeit für die Weitergabe sind offen (`docs/todo.md`).

## Änderungen an `Cargo.lock`

Alle durch die neuen Abhängigkeiten von `kb-models`:

- neue Pakete: `castaway` 0.2.4, `compact_str` 0.9.1, `daachorse` 3.0.3, `dary_heap` 0.3.9, `fancy-regex` 0.17.0, `rayon-cond` 0.4.0, `static_assertions` 1.1.0, `tokenizers` 0.23.2;
- Eintrag `kb-models`: neue Abhängigkeiten `futures`, `ort`, `serde_json`, `sha2 0.10.9`, `tempfile`, `tokenizers 0.23.2`, `tokio`;
- `ahash` bekommt die Abhängigkeit `serde` (Feature, das `tokenizers` 0.23 verlangt);
- Namensauflösung wegen zweier Versionen: `"tokenizers"` → `"tokenizers 0.20.4"`, `"daachorse"` → `"daachorse 2.1.1"` (zweimal), `"rayon-cond"` → `"rayon-cond 0.3.0"` in den Einträgen der bestehenden Nutzer.

Beim ersten Bau hatte Cargo zusätzlich `cssparser-macros` von `syn 2.0.119` auf `syn 3.0.10` umgestellt (die Anforderung `>=2,<4` lässt beides zu). Das gehört nicht zu `kb-models`; ich habe die Zeile auf `syn 2.0.119` zurückgesetzt, Cargo behält sie seitdem bei. Beim Zusammenführen der Welle wird `Cargo.lock` ohnehin neu aufgelöst (ADR 0114).

## Änderungsanträge an `kb-core`

Keiner ist nötig; der Vertrag ließ sich ohne Änderung erfüllen. Kandidaten nach F-C11 und weitere:

1. **Felder für das Eingabeformat in `ModelEntry`** (F-C11 Punkt 1): weiter nur Kandidat; die Tabelle in `kb-models` reicht.
2. **Rustdoc `Embedder`, Längengrenze** (F-C11 Punkt 2): Satz wie „Inputs are cut to a model-specific limit (2,048 tokens for the current model, title first, then the text at its end)“. Begründung: Der Nutzer des Vertrags sieht sonst nicht, dass sehr lange Anfragen gekürzt werden.
3. **Rustdoc `Reranker`, Kürzung von Anfrage und Überschrift** (F-C11 Punkt 3): „The query is cut to 128 and the heading to 64 tokens of the reranker before the text is cut.“
4. **Obergrenze der Stapel** (F-C11 Punkt 4): „keeps batches small“ konkret machen, etwa „at most 4 chunks per batch“; das Paket nutzt 1.
5. **Neu: `EmbeddingSpace` erkennt keinen Tausch der Datei oder des Formats** hinter einer `id`. Vorschlag: ein Feld mit einem Fingerabdruck (SHA-256 des Graphen und der Formatzeile) oder die Regel im Rustdoc von `EmbeddingSpace`, dass jede solche Änderung eine neue `id` braucht. Heute nur im README.
6. **Neu: Laufzeit.** Die Regeln in `traits.rs` sagen „move the work to a blocking thread pool“, nennen aber nicht tokio. Vorschlag: festhalten, dass die Methoden aus einer tokio-Laufzeit aufgerufen werden (wie Stolperstein „Async-Laufzeit“). Das Paket rechnet ohne tokio-Laufzeit im aufrufenden Thread, ohne Panik.
7. **Neu: Speicher nach langen Eingaben.** Eine Anfrage mit 2.048 Token hebt den Speicher des Embedders dauerhaft auf 1,45 GB. Ein Satz im Rustdoc von `Embedder::embed_query` oder eine kleinere Grenze für Anfragen wäre zu entscheiden (Paket I, Phase 2).

## Abweichungen und Auslegungen

- **Überschrift samt Trenner:** Die Grenze von 64 Token gilt für Überschrift und Trenner `\n` zusammen, damit dem Text sicher 316 Token bleiben. Bei beiden echten Rerankern ergibt `\n` allein 0 Token, die Überschrift darf also 64 Token haben; beim Testtokenizer kostet `\n` ein Token.
- **Leerer Titel:** `none` steht nicht nur bei leerem Pfad, sondern auch, wenn der verbundene Pfad nur Leerraum ist (`[""]`, `["  "]`).
- **Kürzung im Text statt mit der Tokenizer-Bibliothek:** Statt `OnlySecond` kürzt das Paket den Text am Ende eines Tokens und kodiert neu (README). So ist der Score eines Chunks über der Grenze bitgleich zum gekürzten Chunk (C25), und eine lange erste Folge kann die Kürzung nicht scheitern lassen.
- **Diagnose-API:** `query_input`, `document_input`, `pair_input`, `hold_runs`, `runs_started`, `waiting_runs`, `run_log` sind öffentlich und dokumentiert; die Tests brauchen sie, um Eingaben Zeichen für Zeichen und die Reihenfolge der Läufe deterministisch zu prüfen.
- **Ohne tokio-Laufzeit** rechnet das Paket im aufrufenden Thread statt zu paniken (README, Abweichung 10).
- **Fallenlassen der Future** stoppt die Arbeit nach dem laufenden Chunk (über ein Kind-Token), zusätzlich zum Vertrag.
- **Abbruch auch im laufenden Lauf:** Ein ausgelöstes Token stoppt einen laufenden Lauf in ONNX Runtime (`RunOptions::terminate`, beobachtet von einer kleinen Aufgabe auf der tokio-Laufzeit des Aufrufers). F-C6 verlangt nur „vor jedem Lauf“; das Stoppen kam hinzu, weil unter Fremdlast ein Chunk über 1 s dauerte und C16 sonst rot war. Ohne tokio-Laufzeit gilt nur die Prüfung zwischen den Läufen.
- **C17:** 37 statt gemessen 38 Fragen auf Platz 1, erklärt oben.
- **ONNX Runtime schreibt Laufzeitfehler zusätzlich auf die Standardfehlerausgabe** (keine Datei); README, „Bekannte Grenzen“.

## Wie der Prüfer C40 ausführt

1. Nach dem Anlegen von `models-1` und dem Eintrag von Tag, Quellen und Prüfsummen in `models.toml` auf `main`: `main` in `paket-c-kb-models` holen.
2. Einen neuen, leeren Ordner anlegen und darin im Aufbau `<id>/<path>` die Dateien von `embeddinggemma-2` und `bge-reranker-v2-m3` aus `models.toml` herunterladen (mit `kb-hub`, sobald Paket D bereitsteht, sonst über die Adressen aus `models.toml`). Für den Teil C41 zusätzlich `gte-multilingual-reranker-base` (beide Dateien von Hugging Face); ohne diesen Ordner meldet der Test diesen Teil „nicht testbar“.
3. `RAGOXIDE_TEST_APP_MODELS_DIR=<Ordner> cargo test -p kb-models --test real_models -- --test-threads=1`. Die Tests prüfen zuerst die SHA-256 aller Dateien gegen `models.toml` und scheitern bei einer Abweichung.
4. Erwartet: alle 15 Tests grün; Ausgabe „C17: … Top-1 37, Top-5 50“ und „C24/C41: bge-reranker-v2-m3, Überschrift true: Top-1 45“ wie mit dem lokalen Ordner. Dauer im Debug-Bau rund 16 Minuten.

## Offene Fragen und was nicht geprüft wurde

- **C40** nicht testbar (Release `models-1` fehlt).
- **`cargo deny check`** lokal nicht ausgeführt (Werkzeug nicht installiert); erst die CI zeigt es.
- **CI auf `windows-latest`** nicht geprüft (kein Push). Die zeitabhängigen Tests mit Testmodellen (C05: Ticks über einer Schranke, die auf die 16-ms-Taktung von Windows ausgelegt ist) könnten auf einem sehr langsamen Runner knapp werden.
- **Ruhige Messung** nicht möglich (Fremdlast 30 bis 70 % in der ganzen Sitzung); die Werte sind als gestört markiert, die Ursache durch die Gegenmessung mit dem Messprogramm des Embedding-Tests belegt.
- **Referenzgerät** fehlt (ADR 0017).
- **Eine ONNX-Runtime-Umgebung je Prozess:** Mit docling.rs im selben Prozess nicht geprüft (Paket A rechnet heute im Arbeitsprozess).
- **Speicher nach 2.048-Token-Eingaben** (1,45 GB, bleibt in der Arena): zur Entscheidung für Paket I bzw. Phase 2.
- **C28 unter Fremdlast:** Die 0,5 s gelten nur, solange ein Chunk etwa 0,3 s dauert. Unter 37 bis 76 % Fremdlast war die Antwort zweimal langsamer (742 und 500 ms). Abhilfe wäre, den laufenden Dokumentlauf für eine Anfrage zu stoppen und danach zu wiederholen (verworfene Arbeit höchstens ein Chunk); das ginge über ADR 0165 hinaus und ist nicht gebaut. Entscheidung beim Inhaber.
- **Netznachweis** nur durch Abfrage alle 200 ms, nicht durch eine Firewall-Sperre (dafür fehlen Administratorrechte).

## macOS (B10, 2026-12-23)

Nacharbeit nach `docs/mac-release-plan.md` (B10), ADR 0298 und 0300; nur Test und Doku, kein Produktcode.

- **C07-mac:** neuer Test `the_folder_may_be_given_in_the_spellings_of_macos` (`#[cfg(target_os = "macos")]`, weil die Gleichheit von NFC und NFD eine Eigenschaft von APFS ist, nicht von unix). Der Test C07 für Windows bleibt unverändert.
- **Gegenproben** (je eine Zeile in `src/runtime.rs` geändert, Test laufen lassen, Datei zurückgeschrieben, SHA-256 danach gleich): Ordner mit abschließendem `/` abgelehnt → rot; Ordner mit `..` abgelehnt → rot; Ordner mit U+0308 (NFD) abgelehnt → rot.
- **Läufe auf macOS (M6):** `cargo test -p kb-models --all-features` 56 bestanden, 0 fehlgeschlagen. Ein erster Lauf parallel zu anderen Agenten hatte einen Fehlschlag (Test im gefilterten Protokoll nicht festgehalten); vier Wiederholungen grün.
- **Befund, nicht von B10 verursacht:** Im Lauf `cargo test --workspace` scheiterte einmal `token_counter::c20_the_counter_shares_the_tokenizer_of_the_embedder` mit `cannot load model.onnx: Deserialize tensor proj failed.open file "…/kb-models/testdata/models/tiny-em/model.onnx_data" failed: No such file or directory`. Der Test lädt aus einem eigenen temporären Ordner; der Pfad in der Meldung zeigt auf den Quellordner und ist mitten im Namen abgeschnitten (`tiny-em`). Drei Wiederholungen von `token_counter` grün. Vermutlich ein Wettlauf beim Auflösen der externen Gewichte in ONNX Runtime unter Last.
- **Vorschlag für `docs/todo.md`:** den Fehlschlag von C20 unter macOS beobachten und klären (externe Gewichte `model.onnx_data`, Pfad abgeschnitten); bis dahin als bekannter Ausreißer führen.

## Sitzungen nacheinander erzeugen (2026-12-23)

Produktbefund aus der Härtung der zeitabhängigen Tests (`matryoshka_cuts_and_normalises_again`, `token_counter::c20_the_counter_shares_the_tokenizer_of_the_embedder` und Nachbarn, oben unter „macOS“).

- **Ursache:** ONNX Runtime 1.31 (`ort` 2.0.0-rc.15, `commit_from_file`) löst beim gleichzeitigen Erzeugen zweier Sitzungen mit externen Gewichten (`model.onnx_data`) die Gewichte des einen Ladevorgangs gegen den Ordner des anderen auf. Belegt durch die Meldungen der Reproduktion, z. B. „Opened external data file escapes model directory. Opened path: `…/kb-models-tvqX2z/m/model.onnx_data` allowed directory: `…/kb-models-tvqX2z/mooo…o`“ (Datei des einen, Ordner eines anderen Ladevorgangs) und „OpenRandomAccessFile Random-access reads require a regular file: `…/moooooooooooooooooooooo`“ (ein Ordnername, den es nicht gibt: Längen der Testordner sind 0, 7, 14, … `o`). Den Pfad übergibt `ort` als eigene, nullterminierte Kopie; der vermischte Zustand liegt in ONNX Runtime. Die Pfade sind schon absolut, das Arbeitsverzeichnis spielt keine Rolle.
- **Reproduktion:** `tests/parallel_load.rs::models_with_external_weights_load_in_parallel`: 8 Kopien des Testembedders in Ordnern verschiedener Namenslänge, je Runde 8 Threads hinter einer Schranke, 25 Runden. Vor der Änderung rot: 10 von 40 Läufen unter Last (6 × `yes`), 9 von 40 bei der Fremdlast anderer Agenten (Load 28 bis 34 auf 12 Kernen), 9 von 40 unter zusätzlicher Last (12 × `yes`).
- **Lösung:** `runtime::load_session` hält beim `commit_from_file` eine prozessweite Sperre (`static SESSION_CREATION: Mutex<()>`, vergiftete Sperre wird übernommen, weil sie keinen Zustand schützt). Kein `unsafe`. Den Pfad anders zu übergeben ist nicht belegbar besser: `ort` übergibt schon einen absoluten Pfad als eigene Kopie, der Fehler liegt im Auflösen der Gewichte in ONNX Runtime selbst, und Laden aus einem Puffer schließt „Graph und Gewichte“ in `docs/abnahme-kb-models.md` aus (ONNX Runtime fände die Gewichte nicht). Die Sperre umfasst nur das Erzeugen der Sitzung, nicht Tokenizer und Prüfungen.
- **Nach der Änderung:** derselbe Test 0 von 40 rot bei Fremdlast anderer Agenten, 0 von 40 rot unter zusätzlicher Last (12 × `yes`). **Gegenprobe:** Sperre sofort wieder freigegeben (`drop(SESSION_CREATION.lock()…)`), sonst gleicher Code: 9 von 40 rot (Fremdlast) und 9 von 40 rot (Zusatzlast).
- **Ladezeit:** Testmodell (Debug-Bau, 8 Ladevorgänge je Runde, 40 Läufe zu 25 Runden): Runde im Median 4,3 ms ohne und 9,0 ms mit Sperre (Fremdlast), 4,3 / 9,9 ms unter Zusatzlast; längste Runde 25,9 / 40,6 ms bzw. 17,9 / 46,1 ms. Ein einzelner Ladevorgang wartet nicht (freie Sperre). Mit echten Modellen wartet die zweite Sitzung höchstens die Sitzungszeit der ersten ab (0,4 bis 2,2 s, „Messwerte mit Fremdlast“); Tokenizer (0,7 bis 1,3 s) laden weiter parallel. Für die Ladezeit gibt es keinen Grenzwert (C10 und C30 verlangen nur die Angabe); mit echten Modellen nicht nachgemessen, weil auf dem Mac kein Ordner der echten Modelle liegt (`RAGOXIDE_TEST_APP_MODELS_DIR` nicht gesetzt).
- **Grenze:** Die Sperre gilt nur für Sitzungen von kb-models. docling.rs erzeugt CPU-Sitzungen ohne Sperre, heute aber im Arbeitsprozess `kb-parse-worker` (ADR 0134), nicht im Prozess der App.
- **Läufe (M6, Fremdlast anderer Agenten):** `cargo fmt --check`, `cargo clippy --workspace --all-targets -D warnings`, `cargo doc --workspace --no-deps` mit `-D warnings` sauber; `cargo test --workspace --locked --no-fail-fast` (kurzes `TMPDIR`) 1071 bestanden, 0 fehlgeschlagen.
- Der Vorschlag unter „macOS“, C20 als bekannten Ausreißer zu führen, ist damit erledigt.

## Messung B17 auf dem M6 (2026-12-26)

C28-mac gemessen, Protokoll: `docs/pruefung/messung-b17-m6.md`. Fremdlast 6 %, `embed_query` während `embed_documents` höchstens 128 ms (Grenze 0,5 s, ADR 0186), Test grün; `rerank` mit 20 Chunks allein 2,49 s, während `embed_documents` 3,04 s. C30 mit 8 und 4 Threads im Protokoll; `both` mit 8 Threads 1,90 GB nach dem Laden, Spitze 2,75 GB (`phys_footprint`).
