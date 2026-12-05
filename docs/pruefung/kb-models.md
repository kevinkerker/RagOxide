---
feature: kb-models
datum: 2026-11-27
commit: Branch paket-c-kb-models, Basis bb7257b, Arbeit des Pakets uncommittet
spec: docs/abnahme-kb-models.md
ergebnis: offen (erster Durchgang 2026-11-27: kein FAIL, 39 Kriterien PASS, C40 NICHT TESTBAR bis zum Release models-1, C03 teils und C33 ohne CI)
---

Hinweis zur Übernahme: Die Berichte sind unverändert übernommen. Weggelassen ist je Durchgang nur der Anhang des Prüfers zum Aufräumen (Pfade seines Arbeitsordners), den er selbst als nicht zum Bericht gehörig gekennzeichnet hat.

# Prüfbericht Paket C (kb-models)

## Erster Durchgang (2026-11-27)

- Gegenstand: Worktree `paket-c-kb-models`, Basis `main` `bb7257b`, Arbeit noch nicht committet (`git diff` und ungetrackte Dateien unter `kb-models/`)
- Spezifikation: `docs/abnahme-kb-models.md`, Fassung 3, C28 nach ADR 0186

### Gesamtergebnis

**NICHT PRÜFBAR**, weil C40 fehlt. Das Release `models-1` gibt es noch nicht, deshalb ist das Paket nach der Spezifikation nicht abnahmefähig.

Kein Kriterium ist FAIL. 39 Kriterien sind PASS. C03 ist nur teilweise geprüft, weil `cargo deny` lokal fehlt. C33 ist ohne den CI-Lauf geprüft.

Kein Blocker im Code. Es gibt zwei Risiken mit messbaren Folgen:
- Zwei zeitabhängige Tests mit Testmodellen können in der CI unter Last kippen.
- Der Speicher des Embedders nach langen Eingaben (Risiko b). Eine einfache Abhilfe ist gemessen.

Unterbrechung: Mein Lauf wurde vom Nutzungslimit unterbrochen. Danach habe ich zuerst geprüft:
- **Modellordner:** Namen, Größen und Zeitstempel aller 14 Dateien sind gleich dem Stand vor der Prüfung.
- **Worktree:** Meine Prüfsummenliste lag im gemeinsam genutzten Scratchpad und war danach nicht mehr da. Ersatzweise habe ich den Worktree Datei für Datei mit meiner Kopie vom Beginn der Prüfung verglichen (`diff -r`, ohne `target/`). Der einzige Unterschied sind meine eigenen Änderungen in der Kopie: Arena-Schalter, docling-onnx als Testabhängigkeit, zwei Testdateien. `git status` zeigt dieselben 4 geänderten und 11 neuen Einträge wie zu Beginn.
- Am Ende der Prüfung habe ich beides wiederholt, mit demselben Ergebnis. Der Worktree ist unverändert.

### Tabelle je Kriterium

| ID | Ergebnis | Nachweis |
|---|---|---|
| C01 | PASS | `git status`: geändert sind `Cargo.lock`, `kb-models/Cargo.toml`, `kb-models/src/lib.rs`; neu ist nur `kb-models/…`. Die Änderungen an `Cargo.lock` kommen nur von den Abhängigkeiten von kb-models (siehe „Diff und Umfang“). Hinweis: `docs/abnahme-kb-models.md` ist im Worktree auch geändert. Das ist die Anpassung von C28 nach ADR 0186 durch den Projektmanager, byte-gleich zur Arbeitskopie auf `main`. Sie darf nicht mit dem Paket-Commit gehen. |
| C02 | PASS | In `kb-models/Cargo.toml` steht aus dem Workspace nur `kb-core`. `mock` steht nur unter `[dev-dependencies]`. |
| C03 | teils PASS, teils NICHT TESTBAR | Alle Abhängigkeiten sind fest gepinnt (`=x.y.z`), `ort =2.0.0-rc.15` und `tokenizers =0.23.2` nach F-C10. Die Lizenzen der neuen Crates habe ich in deren `Cargo.toml` nachgelesen: MIT, MIT OR Apache-2.0, Apache-2.0 und „Apache-2.0/MIT“. Diesen Text hat `rayon-cond 0.3.0` schon heute im Baum, und die CI ist damit grün. Die Laufzeitbibliotheken stehen in README und Bericht. `cargo deny`: „no such command“, also lokal nicht prüfbar, erst in der CI. |
| C04 | PASS | `grep -rniwE "model_q8_acc4\|model_int8\|onnx_data\|huggingface\|github\|models-1\|resolve" src`: kein Treffer. Hexfolgen ab 40 Zeichen: keine. `embeddinggemma`, `bge`, `gte` kommen nur in `src/format.rs` vor (Zeilen 120, 158, 159, 161). |
| C05 | PASS | Testmodelle: 138 Ticks in 1328 ms (`embed_documents` 20), 50 in 474 ms (`rerank` 20), 94 in 1119 ms (1 MB zählen). Echte Modelle: 770 in 13,3 s, 417 in 7,4 s, 228 in 4,1 s. Gegenprobe (`blocking` rechnet immer im aufrufenden Thread): `concurrency c05` rot. |
| C06 | PASS | Workspace-Lint `unsafe_code = "deny"`, Clippy grün. In `src` gibt es kein `Runtime::new` und keinen Laufzeit-Builder, nur `Handle::try_current`. |
| C07, C08, C09 | PASS | `construction.rs`: 11 Tests grün, mit allen Pfadformen, allen Datei- und Graphfehlern, dem schreibgeschützten Ordner und Matryoshka. Mit echtem Modell: `c09` grün. |
| C10 | PASS | Test `files_are_loaded_once_when_built` grün. Ladezeiten in meinem Lauf: EmbeddingGemma 2 4,54 s, bge 2,47 s, gte 1,94 s (Debug-Bau, unter Last). |
| C11–C15 | PASS | `embedder.rs`: c11 bis c15 grün. Echte Modelle: `c11_c14_c15` und `c12_c13` grün, Kosinus Anfrage gegen Dokument 0,970352, mit gegen ohne Titel 0,892746. Gegenprobe `query_prefix: ""`: `embedder c12` rot. |
| C16 | PASS | Echte Modelle: Abbruch nach 4 ms in Ruhe; unter Volllast 1 bis 17 ms in 4 Läufen. Mit Testmodellen grün. |
| C17 | PASS | Kosinus mindestens 0,999671 (Passagen) und 1,000000 (Fragen), Top-1 37, Top-5 50. Die Begründung habe ich belegt: Das Skript der Ablage rechnet mit `batch=8` (`run_embed_all.sh`, Zeile 8). |
| C18 | PASS | Mit Test- und echten Modellen grün. Anfrage mit 2.048 Token: 4.783 ms (Debug-Bau). Messprogramm (Release): 5.695 ms, danach 1,46 GB privat. |
| C19 | PASS | Die Zahlen 11, 12, 13, 24, 12 habe ich mit Python `tokenizers` 0.23.3 neu erzeugt; sie stimmen. Echt und mit Testmodell grün. |
| C20 | PASS | `token_counter c20` grün: `tokenizer.json` ist vor dem Erzeugen des Zählers gelöscht. |
| C21 | PASS (Test unter Last instabil, siehe unten) | Echt: Faktor 9,4 (Text) und 11,0 (ohne Leerraum). Mit Testmodell in Ruhe Faktor 10 bis 15. |
| C22–C25 | PASS | `reranker.rs` 5 Tests grün, echt `c22_c23`, `c24_pair` und `c25` grün. Top-1 bge mit Überschrift 45, ohne 40. C25: 512 Token, davon 316 Text, bei bge und gte. Gegenprobe `PAIR_BATCH = 8`: `reranker c23` rot. |
| C26 | PASS | Echte Modelle: Abbruch nach 1 ms bei bge und gte in Ruhe; unter Volllast 0 bis 11 ms. |
| C27 | PASS | Testmodelle: 240 Aufrufe; echte Modelle: 200 Aufrufe; beide grün. |
| C28 | PASS | Ohne Fremdlast (Last vorher 6 %): 171, 91, 86, 91, 118 ms. `rerank` mit 20 Chunks: allein 5,61 s, während des Einlesens 7,60 s. Bei 80 % Fremdlast: höchstens 475 ms. Unter Volllast: 648 ms und zweimal über 0,5 s. Die Reihenfolge hielt in allen Läufen; der Test brach erst an der Zeitprüfung (Zeile 910) ab, nicht an der Reihenfolge (Zeile 885). Der Test mit zwei wartenden Aufrufen: Lauf 0 ist die Anfrage. Gegenprobe mit fairer Sperre in Eintreffreihenfolge (Ticket) in der Kopie: `c28_a_query_overtakes_two_waiting_calls` rot (Zeile 254). |
| C29 | PASS | `mock_comparison.rs`: 4 Tests grün, die 10 Abweichungen stehen im README. |
| C30 | PASS | Das Protokoll ist vollständig. Ich habe das Messprogramm wiederholt (`measure embedder 8`, Release, 57 % Fremdlast): Laden 2,09 s, `embed_query` Median 51,2 ms, 1,36 Chunks/s, Speicher 0,34 / 0,48 / 1,46 GB. |
| C31 | PASS | Testmodelle zusammen 215.295 Byte. Mit den genannten Versionen (onnx 1.23.2, numpy 2.5.4, tokenizers 0.23.3) habe ich sie in der Kopie neu erzeugt: alle 8 Dateien byte-gleich. Ohne Variable laufen 38 Tests. |
| C32 | PASS | Ohne Variable meldet jeder der 15 Tests „übersprungen … RAGOXIDE_TEST_APP_MODELS_DIR“ und besteht. Gegenprobe mit leerem Ordner: der Test scheitert mit klarer Meldung (`…: embeddinggemma-2/onnx/model_q8_acc4.onnx: … (os error 3)`). |
| C33 | PASS (ohne CI) | Siehe „Prüfbefehle“. Die CI auf `windows-latest` habe ich nicht geprüft. |
| C34 | PASS | Die Tabelle der Zusagen im Bericht stimmt mit den Tests überein. Meine 5 Gegenproben in der Kopie: 4 rot, 1 grün (siehe „Gegenproben“). |
| C35 | PASS | `c35` grün. 1.000 Chunks 321 ms, 10.000 Chunks 2.991 ms (Faktor 9,3). Die Meldungsliste enthält die Markierung nicht. |
| C36 | PASS (mit Grenze der Methode) | Ich habe die Netzverbindungen per Abfrage alle 200 ms beobachtet: 315 Abfragen mit laufendem Prozess, keine Verbindung nach außen. 4 Einträge nur auf 127.0.0.1 während des Workspace-Tests. Welches Programm sie öffnete, ließ sich nicht zuordnen. `target/tmp` enthält nach den Läufen nichts von kb-models. |
| C37, C38 | PASS | README und Bericht enthalten alle verlangten Abschnitte. |
| C39 | PASS | Suche nach Werkzeug- und Assistentennamen sowie Benutzer- und Temp-Pfaden: kein Treffer. Keine Datei hat ein BOM oder CRLF. Clippy mit `missing_docs` ist grün. |
| C40 | NICHT TESTBAR | Das Release `models-1` fehlt (ADR 0162). |
| C41 | PASS | Das BERT-Testmodell besteht C22, C23, C25 und C26. gte: `c24_pair` vergleicht die Token-Ids mit `gte-pairs.json`; die Datei habe ich in der Kopie mit Python neu erzeugt, sie ist byte-gleich. Top-1 41, Scores der richtigen Stelle: min 0,280, Q1 0,499, Median 0,585, Q3 0,668, max 0,870. |

### Diff und Umfang

- **Umfang:** nur `kb-models/` (7 Dateien in `src`, 7 Testdateien plus `common`, 1 Beispiel, `testdata`, README, Bericht) und `Cargo.lock`.
- **`Cargo.lock`:**
  - 8 neue Pakete: `tokenizers 0.23.2` und 7 transitive.
  - `ahash` bekommt `serde`.
  - Bei bestehenden Nutzern werden Namen um die Version ergänzt (`tokenizers 0.20.4`, `daachorse 2.1.1`, `rayon-cond 0.3.0`).
  - Keine fremde Änderung; die Zeile zu `cssparser-macros` ist nicht enthalten.
- **Modell-ids:** nur in `src/format.rs`. In Tests und im Messprogramm stehen ids als Testmittel; C04 betrifft nur `src`.
- **Kein Netz, keine Telemetrie:**
  - `with_telemetry(false)`, keine Profil- oder Protokolldatei.
  - `measure.rs` startet nur PowerShell, um Prozessor und Last abzufragen.
- **Keine Werkzeug- oder Assistentenhinweise**, keine Benutzerpfade.
- **Testmodelle:** 215 KB, mit Skript, reproduzierbar.
- **Code beim Lesen:**
  - Kein Zweig je id.
  - Kürzung im Text am Tokenende mit erneuter Kodierung; die Schleifen enden sicher.
  - Die Sperre der Sitzung gilt nur für einen Lauf.

### Bewertung der Abweichungen

1. **Abbruch stoppt auch den laufenden Lauf:** annehmbar. Der Vertrag sagt „stops as soon as possible“; F-C6 verlangt nur das Minimum. Dadurch sind C16 und C26 auch unter Volllast bei höchstens 17 ms. Kosten: eine kleine beobachtende Aufgabe je Lauf, und zwar nur, wenn es ein Abbruch-Token gibt. Ohne tokio entfällt das Stoppen.
2. **Diagnose-Funktionen öffentlich:** annehmbar für Phase 1, aber nicht von F-C12 gedeckt. F-C12 erlaubt nur den Testkonstruktor. Mit `hold_runs` kann ein App-Aufrufer den Embedder ganz anhalten. Vorschlag siehe unten.
3. **Ohne tokio wird im aufrufenden Thread gerechnet:** annehmbar und dokumentiert. Die App nutzt tokio. Unter einem anderen Executor blockiert der Aufruf, das widerspricht der Executor-Regel des Vertrags. Das ist Änderungsantrag 6 im Bericht.
4. **64 Token einschließlich Trenner:** annehmbar. Bei beiden echten Rerankern ergibt `\n` 0 Token, praktisch gibt es also keine Abweichung. Die Grenze von 316 Text-Token ist gemessen.
5. **C17 Top-1 37 statt 38:** innerhalb der Grenze (mindestens 37). Die Ursache (Stapel 8 bei den gespeicherten Vektoren) ist belegt, Top-5 ist gleich.

### Risiko (a): eine ONNX-Runtime-Umgebung je Prozess

Belegt in der Kopie, mit `docling_onnx::environment()` aus derselben fest gepinnten Revision:
- docling zuerst, dann kb-models: das Erzeugen von kb-models liefert `Err(Model("ONNX Runtime environment: only one environment is allowed per process"))`.
- kb-models zuerst, dann docling: `environment()` und `session_builder()` liefern dieselbe Meldung.

In ort rc.15 gibt es keine öffentliche Funktion, um eine schon vorhandene Umgebung zu holen (`Environment::current` ist nur intern). Beide Crates bauen ihre Umgebung mit `ort::init().build()`. Im Workspace nutzen nur kb-models und docling `ort`.

Heute läuft das im Betrieb, weil kb-parse jede Umwandlung im Arbeitsprozess `kb-parse-worker` macht. Der App-Prozess ruft docling-onnx dort nie auf. Wer docling-ML im App-Prozess aufruft, legt aber eines der beiden Pakete lahm, egal in welcher Reihenfolge.

Für Paket O festhalten. Möglich wäre etwa eine gemeinsame Umgebung über eine Funktion, die beide nutzen, oder dass `kb-models` die Umgebung von docling-onnx annimmt. Beides heißt den Vertrag oder die Abhängigkeiten zu ändern. Das README beschreibt den Fall richtig.

### Risiko (b): Speicher und Zielwert „Leerlauf höchstens 500 MB“

- Der Zielwert ist schon ohne lange Eingaben nicht erreichbar, solange beide Modelle geladen bleiben. Embedder und Reranker zusammen belegen geladen 1,18 GB (README; der Embedder allein 0,27 bis 0,34 GB).
- Eine Eingabe mit 2.048 Token hebt den Embedder dauerhaft auf 1,38 bis 1,46 GB, beide zusammen auf 2,43 GB.
- Für Tor 3 heißt das: Der Reranker, eventuell auch der Embedder, muss im Leerlauf entladen werden, oder der Zielwert wird anders ausgelegt. Das ist eine Entscheidung für Phase 2.

Einfache Abhilfe für die Arena, gemessen in der Kopie (Debug-Bau, 8 Threads, Fremdlast 37 bis 57 %, Chunks mit 469 Token):

| Variante | privat nach Laden | nach Chunks | nach 2.048 Token | Chunks/s | 2.048 Token |
|---|---|---|---|---|---|
| Standard (Arena an) | 0,27 GB | 0,55 GB | 1,38 GB | 1,03 bis 1,26 | 5,57 bis 6,12 s |
| CPU-Arena aus (`ep::CPU::default().with_arena_allocator(false)`) | 0,27 GB | 0,27 GB | 0,28 GB | 1,06 bis 1,08 | 6,17 s |
| Arena verkleinern je Lauf (`RunOptions::set("memory.enable_memory_arena_shrinkage","cpu:0")`) | 0,27 GB | 0,28 GB | 0,42 GB, danach 0,28 GB | 1,07 bis 1,08 | 6,40 s |

Eine Zeile beim Erzeugen der Sitzung schaltet die Arena ab. In diesem Lauf war das ohne messbaren Tempoverlust und spart rund 1,1 GB nach langen Eingaben. Vor der Übernahme im Release-Bau und auf dem Referenzgerät nachmessen; der Reranker dürfte ebenso profitieren.

### Gegenproben

- **Wo:** nur in einer Kopie außerhalb des Worktrees, mit eigenem Zielordner. Nach jeder Gegenprobe wurde die Datei zurückgeschrieben; am Ende ist `src` der Kopie gleich dem Worktree (`diff -r` ohne Befund).
- **Ergebnisse:**
  - Faire Sperre in Eintreffreihenfolge (Ticket): `concurrency c28_a_query_overtakes_two_waiting_calls` rot.
  - `PAIR_BATCH = 8`: `reranker c23` rot.
  - `query_prefix: ""`: `embedder c12` rot.
  - `blocking` rechnet immer im aufrufenden Thread: `concurrency c05` rot.
  - Abbruchprüfung in der Schleife und beim Warten entfernt, das Stoppen in ONNX Runtime belassen: `embedder c16` **grün**. Das Stoppen fängt den Abbruch ab. Der Bericht entfernt für seine Gegenprobe alle drei Wege zugleich. Kein Test prüft die Prüfung zwischen den Läufen für sich allein; die drei Wege sichern sich gegenseitig. Kleinigkeit.
  - Kontrolle ohne Änderung: `c28` grün.
- **Weitere Nachproben:**
  - Testmodelle neu erzeugt: byte-gleich.
  - `gte-pairs.json` und die C19-Zahlen neu erzeugt: gleich.
  - C32 mit leerem Ordner: scheitert mit Meldung.
  - Risiko (a) und (b) wie oben.

### Prüfbefehle mit Zahlen

Alle mit `CARGO_BUILD_JOBS=6`.

| Befehl | Ergebnis |
|---|---|
| `cargo fmt --all --check` | Exit 0 |
| `cargo clippy -p kb-models --all-targets --all-features -- -D warnings` | Exit 0 |
| `RUSTDOCFLAGS=-D warnings cargo doc -p kb-models --no-deps` | Exit 0 |
| `cargo test -p kb-models` ohne Variable | 53 grün (concurrency 5, construction 11, embedder 10, mock_comparison 4, real_models 15 mit „übersprungen“, reranker 5, token_counter 3), 0 rot, 15,9 s |
| `cargo test -p kb-models` mit Variable | 53 grün, 0 rot; `real_models` 15 Tests in 709 s, gesamt 12 min 09 s (12:57 bis 13:09) |
| `cargo clippy --workspace --all-targets --all-features -- -D warnings` | Exit 0 |
| `cargo test --workspace --no-fail-fast` | 73 Testprogramme, 546 bestanden, 0 fehlgeschlagen, 3 ignoriert (14:25 bis 14:30) |

- **Regressionen:** keine. Vorher rote Tests: keine bekannt.
- **Last:** Vor dem Lauf mit echten Modellen 6 %. Währenddessen im Mittel 54 %, höchstens 100 %; darin sind die eigenen Tests mit 8 Threads enthalten. Parallel liefen Prozesse anderer Agenten (Prüfung von Paket F, einzelne `cargo`/`rustc`); vor dem letzten C28-Lauf lag die Last bei 80 %.

### Zeitabhängige Tests

| Test | Ruhe | Unter Last | Bewertung |
|---|---|---|---|
| C16, C26 echt | 1 bis 4 ms | 0 bis 17 ms (Volllast mit 22 Rechenprozessen, 4 Läufe) | stabil |
| C28 echt (Zeit) | 86 bis 171 ms | 475 ms bei 80 %; 648 ms und 2-mal über 0,5 s unter Volllast | Reihenfolge immer gehalten. Der Test prüft die 0,5 s ohne Bedingung und wird deshalb unter Fremdlast rot, gegen den Sinn von ADR 0186. Nicht in der CI. |
| `token_counter c21` (Testmodell, CI) | 0 rot in 35 Läufen | 3 rot in 12 Läufen unter Volllast, 1 rot in 20 Läufen während eines Baus mit 6 Jobs | **kann in der CI kippen** |
| `concurrency queries_interleave_with_a_running_call` (CI) | 0 rot | 1 rot in 12 Läufen unter Volllast (Zeile 280) | kann kippen |
| übrige Tests mit Testmodellen (c05, c16, c26, c28, c35, construction, mock_comparison) | 0 rot | 0 rot in rund 170 Läufen | stabil |

Ursachen der beiden instabilen Tests:
- **C21:** Einzelmessung mit kleiner Basis (50 bis 100 ms für 100 KB) und Faktorgrenze 20. Gemessen unter Last: 486 ms gegen 10.294 ms, 60 ms gegen 1.439 ms, 442 ms gegen 8.882 ms. In der CI läuft c21 zudem gleichzeitig mit c19 und c20.
- **`queries_interleave`:** Der Test misst ab dem Aufruf, nicht ab dem Warten an der Sperre. Unter Last starten Blocking-Thread und Tokenisierung der Anfrage später als ein weiterer Dokumentlauf. Das ist kein Fehler der Vorrangregel.

### Blocker, Vorschläge, Kleinigkeiten

- **Blocker:** keine im Code. Für die Abnahme fehlt C40.
- **Vorschläge:**
  1. C21 robuster machen: Bestwert aus 3 Messungen je Größe, eine größere Basis (z. B. 200 KB gegen 2 MB), oder c21 nicht gleichzeitig mit c19 und c20 laufen lassen.
  2. `queries_interleave_with_a_running_call`: die Lücke von der Anfrage bis zum Warten an der Sperre zulassen, wie die deterministischen Tests mit `hold_runs`, oder den Test streichen; C28 ist schon deterministisch belegt.
  3. C28 echt nach ADR 0186: die Reihenfolge immer prüfen, die 0,5 s nur ohne gemessene Fremdlast oder nur berichten.
  4. Die CPU-Arena abschalten, wie gemessen (Risiko b); Entscheidung durch den Projektmanager, Nachmessung im Release-Bau.
  5. Diagnose-API (`hold_runs`, `run_log`, `runs_started`, `waiting_runs`, `query_input`, `document_input`, `pair_input`) hinter `#[doc(hidden)]` oder ein Feature legen, damit die App sie nicht versehentlich nutzt.
  6. Die gemeinsame ONNX-Runtime-Umgebung als offenen Punkt für Paket O führen (Risiko a).
- **Kleinigkeiten:**
  - `gate.rs:200–204`: Bei einem Abbruch beim Warten wird immer `waiting_documents` verringert, auch für `RunKind::Query`. Heute nicht erreichbar, weil Anfragen kein Token haben; fehleranfällig bei späterer Änderung.
  - `reranker.rs:102–105`: Die Zahl der Sondertoken wird als `usize`-Differenz ohne Schutz berechnet. Bei einem ungewöhnlichen Tokenizer würde das im Debug-Bau eine Panik geben; die echten Tokenizer sind unauffällig.
  - Die Gegenprobe „Abbruch zwischen den Läufen“ wird nur rot, wenn auch das Stoppen in ONNX Runtime entfernt ist (siehe „Gegenproben“).
  - ADR 0186 liegt nur ungetrackt in der Hauptarbeitskopie, nicht im Worktree; die Spezifikation im Worktree verweist darauf.

### Was nicht geprüft wurde

- **C40:** Release `models-1` fehlt.
- **`cargo deny check`:** lokal nicht installiert.
- **CI auf `windows-latest`:** kein Push.
- **Ruhige Messung ohne jede Fremdlast:** nicht möglich, weil parallel andere Agenten liefen. Die Ruhewerte von C28 stammen aus einem Lauf mit 6 % Last vorher.
- **Arena-Abhilfe:** nur im Debug-Bau und nur für den Embedder gemessen, nicht für den Reranker und nicht im Release-Bau.
- **Netznachweis:** nur durch Abfrage alle 200 ms, ohne Firewall-Sperre. Die 4 lokalen Einträge ließen sich keinem Programm zuordnen.
- **Gegenproben des Bau-Agenten:** nicht alle wiederholt, nur die 5 oben.
- **Temp-Ordner des Systems vor und nach den Tests:** nicht verglichen, nur `target/tmp`.

## Zweiter Durchgang (2026-11-27)

Die Arbeit an diesem Durchgang lief am 2026-11-27 von 16:23 bis 16:45 und, nach einer Pause, am 2026-12-05 von 09:10 bis 10:25.

### Gesamtergebnis

**NICHT PRÜFBAR**, weil C40 weiter fehlt. Das Release `models-1` gibt es nicht; ohne C40 ist das Paket nach der Spezifikation nicht abnahmefähig.

Die Nacharbeit bringt keine Regression, und kein Kriterium ist FAIL. Die Vorschläge 1 bis 6 aus dem ersten Durchgang und die drei Kleinigkeiten sind umgesetzt und belegt.

Die Arena-Regel ist nicht verletzt: Im Release-Bau ist der Embedder ohne Arena in keiner Messung messbar langsamer, auch nicht bei der Eingabe mit 2.048 Token.

**Vor der Prüfung kontrolliert** (nach dem Neustart des Rechners):
- **Worktree:** byte-gleich zur Prüfsummenliste vom Beginn des Durchgangs (32 Dateien). `git status` zeigt dieselben 15 Einträge.
- **Kopie:** `diff -rq` gegen den Worktree ist leer.
- **Modellordner:** unverändert.

**Überschriebene Kopie:** Der Prüfer von Paket D hat meine Kopie überschrieben. Laut Zeitstempel geschah das um etwa 10:13 (`copy/Cargo.lock` 10:13:16). Meine einzige Probe mit geänderten Dateien in der Kopie war der Release-Bau mit Arena an, von 09:11 bis 09:13, also davor. Das Verhalten bestätigt, dass sie wirksam war: mit Arena 1,46 GB nach der Eingabe mit 2.048 Token, ohne Arena 0,35 GB. Die Gegenproben im Debug-Bau liefen am 2026-11-27 von 16:39 bis 16:42. Deshalb habe ich keine Probe wiederholen müssen. Alle Läufe unter Last liefen im Worktree, nicht in der Kopie.

### Tabelle je geprüftem Punkt

| Punkt | Ergebnis | Nachweis |
|---|---|---|
| `token_counter c21` neu (200 KB gegen 2 MB, Bestwert aus 5) | PASS | Unter Last (CPU im Mittel 97 %): `c21` allein 10-mal und das ganze Testprogramm 10-mal, 20 von 20 grün. Faktor höchstens 11,7, Grenze 20. Gegenprobe quadratischer Zähler (`(Länge/32)²` Schleifen im Zähler): rot, Faktor 44,9. |
| `queries_interleave_with_a_running_call` neu | PASS | Unter Last: 10-mal allein und 10-mal im ganzen Testprogramm, 20 von 20 grün. Gegenprobe faire Sperre (Ticket): rot (Zeile 290). Ebenfalls rot: `c28_a_query_overtakes_two_waiting_calls` (Zeile 254). |
| C28 mit echten Modellen nach ADR 0186 | PASS | 10 Läufe bei 67 bis 100 % Last: 10 von 10 grün, die Reihenfolge hielt immer. Die Zeitgrenze wurde jeweils als „nicht geprüft“ ausgegeben. Antwortzeiten 103 bis 1.410 ms; bei 100 % Last bis 3.112 ms. Ein Lauf bei 11 % Last hat die Zeitgrenze geprüft: höchstens 386 ms, grün. Damit ist der Zweig mit Zeitgrenze einmal erreicht. |
| Neue Tests `the_cancel_check_between_runs_works_on_its_own` (embedder, reranker) | PASS | Unter Last je 10 von 10 grün. Gegenprobe: nur die Abbruchprüfung in der Schleife entfernt, Abbruch beim Warten und Stoppen des laufenden Laufs belassen. Beide rot (`embedder.rs:486`, `reranker.rs:342`). Damit ist die Lücke aus dem ersten Durchgang geschlossen. |
| Embedder ohne Arena, Korrektheit | PASS | `cargo test -p kb-models` mit Variable: 15 von 15 echte Tests grün, darunter C11 bis C19. C17: Top-1 37, Top-5 50, Kosinus 0,999671 und 1,000000. C12/C13: 0,970352 und 0,892746. C18: 3,7 s. |
| Arena-Regel „mehr als 10 % Tempoverlust, nicht übernehmen“ | nicht verletzt | Siehe „Arena im Release-Bau“. |
| `#[doc(hidden)]` an der Diagnose-API | PASS | Alle 10 Diagnose-Elemente sind markiert. Keines erscheint in `target/doc/kb_models`; `grep` findet keinen Treffer. |
| `gate.rs`: Zähler bei Abbruch | PASS | Der Zähler wird jetzt je Art verringert (Abfrage oder Dokument). Diff gelesen. |
| `reranker.rs`: Sondertoken | PASS | Die Berechnung nutzt jetzt `saturating_sub`. Diff gelesen. |
| Name des Beispiels | PASS | Das Beispiel heißt jetzt `measure-models` (`[[example]]` in `kb-models/Cargo.toml`). `cargo test --workspace --no-run`: Exit 0, „collision“ kommt 0-mal vor. `cargo metadata` findet keine doppelten Namen von Beispielen oder Programmen; kb-index hat `measure`, kb-models `measure-models`. |
| Zählung 548 gegen 549 | geklärt | Der Workspace-Lauf ergibt 73 Testprogramme, 548 bestanden, 0 fehlgeschlagen, 3 ignoriert. Gegen meinen Lauf aus dem ersten Durchgang (546) unterscheiden sich nur zwei Zeilen: `tests\embedder.rs` 10 → 11 und `tests\reranker.rs` 5 → 6. Das sind genau die zwei neuen Abbruchtests. Kein Test fehlt, 548 ist richtig. Die Erwartung von 549 im Bericht des Bau-Agenten ist um eins zu hoch. |
| C40 | NICHT TESTBAR | Das Release `models-1` fehlt. |

### Arena im Release-Bau

Gemessen mit `measure-models embedder 8` aus derselben Kopie, gebaut einmal mit `CPU_ARENA = false` (Stand des Worktrees) und einmal mit `CPU_ARENA = true`. Gemessen um 09:13 bis 09:19, jede Variante in eigenen Prozessen, viermal abwechselnd. Die Fremdlast ist der Mittelwert der fünf Proben vor jeder Reihe. Paket D baute parallel; die Last im Mittel lag bei 47 %.

| Reihe | Fremdlast | `embed_documents` (400 Token) | `embed_query` Median | Eingabe 2.048 Token | privat nach 2.048 Token |
|---|---|---|---|---|---|
| aus 1 | 46 % | 2,12 Chunks/s | 33,1 ms | 3.606 ms | 0,34 GB |
| an 1 | 48 % | 2,17 | 33,6 | 3.584 | 1,46 GB |
| aus 2 | 5 % | 1,86 | 29,3 | 3.600 | 0,35 GB |
| an 2 | 22 % | 2,05 | 36,2 | 4.090 | 1,46 GB |
| aus 3 | 28 % | 2,15 | 36,7 | 3.397 | 0,35 GB |
| an 3 | 24 % | 2,27 | 31,0 | 3.200 | 1,46 GB |
| aus 4 | 4 % | 2,21 | 30,1 | 3.495 | 0,35 GB |
| an 4 | 24 % | 1,92 | 28,8 | 3.726 | 1,46 GB |
| **Mittel aus / an** | | **2,09 / 2,10 (−0,8 %)** | **32,3 / 32,4 ms (gleich)** | **3.525 / 3.650 ms (aus 3,4 % schneller)** | **0,35 / 1,46 GB** |

Nach Chunks mit 400 Token: 0,34 GB ohne Arena, 0,48 GB mit Arena.

**Bewertung:** Die Regel ist nicht verletzt. Im Alltagsfall (`embed_documents`, `embed_query`) liegt der Unterschied innerhalb der Streuung. Die Eingabe mit 2.048 Token war in meiner Messung ohne Arena nicht langsamer. Die rund 16 % im Bericht des Bau-Agenten liegen in der Streuung dieser Einzelmessung; bei mir reichen die Werte von 3.200 bis 4.090 ms. Ohne Arena spart der Embedder nach einer langen Eingabe 1,1 GB. Die Entscheidung „Embedder ohne, Reranker mit Arena“ ist damit gedeckt. Den Reranker habe ich nicht nachgemessen.

### Diff seit dem ersten Durchgang

Verglichen gegen meine Kopie vom Anfang des ersten Durchgangs. Geändert sind `src/embedder.rs`, `reranker.rs`, `runtime.rs`, `gate.rs` und `lib.rs`, `kb-models/Cargo.toml`, `examples/measure.rs` (nur der Aufruf im Kommentar), die Tests `common`, `token_counter`, `concurrency`, `embedder`, `reranker` und `real_models` sowie README und Bericht. Keine Regression.

- **`RunControl::new`:** trennt jetzt das beobachtete Token (Stoppen in ONNX Runtime, abschaltbar) vom Token, das über `Cancelled` entscheidet. Standard ist an, wie zuvor.
- **`load_session`:** bekommt `arena` und setzt `ep::CPU::default().with_arena_allocator(arena)`.
- **C28 echt:** misst die Last über PowerShell (drei Proben). Die Reihenfolge prüft er immer, die 0,5 s nur unter 20 %.
- `Cargo.lock` ist gegenüber dem ersten Durchgang unverändert. Der Umfang ist weiter nur `kb-models/` und `Cargo.lock`. `docs/abnahme-kb-models.md` (Änderung des Projektmanagers nach ADR 0186) ist unverändert.

### Prüfbefehle mit Zahlen

Alle mit `CARGO_BUILD_JOBS=6`.

| Befehl | Ergebnis |
|---|---|
| `cargo fmt --all --check` | Exit 0 |
| `cargo clippy --workspace --all-targets --all-features -- -D warnings` | Exit 0 |
| `cargo clippy -p kb-models --all-targets --all-features -- -D warnings` | Exit 0 |
| `RUSTDOCFLAGS=-D warnings cargo doc -p kb-models --no-deps` | Exit 0 |
| `cargo test -p kb-models` ohne Variable | 55 grün (5 + 11 + 11 + 4 + 15 + 6 + 3), 0 rot |
| `cargo test -p kb-models` mit Variable (2026-11-27, 16:25 bis 16:38, Last vorher 79 %) | 55 grün, 0 rot; `real_models` 752 s |
| `cargo test --workspace --no-fail-fast` (2026-12-05, 09:19 bis 09:22, Last im Mittel 38 %) | 73 Testprogramme, 548 bestanden, 0 fehlgeschlagen, 3 ignoriert |

Regressionen: keine. Vorher rote Tests: keine.

### Zeitabhängige Tests unter Last

| Test | Läufe | Last | Ergebnis |
|---|---|---|---|
| `token_counter c21` allein und das ganze Testprogramm | 10 + 10 | Mittel 97 % | 20 von 20 grün, Faktor 9,8 bis 11,7 |
| `concurrency queries_interleave…` allein und das ganze Testprogramm | 10 + 10 | Mittel 97 % | 20 von 20 grün |
| `embedder` und `reranker the_cancel_check…` | je 10 | Mittel 97 % | 20 von 20 grün |
| C28 echt | 10 | 67 bis 100 %, Mittel 95 % | 10 von 10 grün, Reihenfolge immer gehalten |
| C28 echt bei 11 % | 1 | 11 % | grün mit Zeitgrenze, höchstens 386 ms |

Bewertung: Die beiden im ersten Durchgang instabilen Tests sind jetzt robust. Kein anderer zeitabhängiger Test ist unter Last gekippt.

### Blocker, Vorschläge, Kleinigkeiten

- **Blocker:** keine im Code. Für die Abnahme fehlt C40.
- **Vorschläge:**
  - Die Angabe „Eingabe mit 2.048 Token rund 16 % langsamer“ in README und Bericht durch die abwechselnde Messung ersetzen oder als Streuung kennzeichnen.
  - Im Bericht 548 statt 549 Tests nennen.
- **Kleinigkeiten:**
  - `token_counter c21` dauert jetzt 25 bis 34 s statt 3 s, unter Volllast bis rund 80 s. Das kostet Zeit in der CI, ist aber annehmbar.
  - Einzelne Doc-Kommentare der Diagnose-API sind länger als 100 Zeichen. `rustfmt` lässt das durch.

### Was nicht geprüft wurde

- **C40:** Release `models-1` fehlt.
- **`cargo deny`:** lokal nicht installiert.
- **CI auf `windows-latest`:** kein Push.
- **Arena beim Reranker:** nicht nachgemessen; die Werte des Bau-Agenten (16 bis 44 % langsamer ohne Arena) habe ich übernommen.
- **Netzbeobachtung:** in diesem Durchgang nicht wiederholt. Am Code für Netz und Telemetrie hat sich nichts geändert.
