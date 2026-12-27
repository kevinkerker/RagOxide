# kb-rag

Paket I der Phase 1: Frage zu Antwort mit Zitaten. `RagAnswerer` setzt `kb_core::Answerer` um. Er formuliert eine Folgefrage um, sucht, bewertet die Treffer mit dem Reranker und baut den Prompt mit nummerierten Quellen im Budget. Danach lässt er das Antwortmodell der gewählten Stufe schreiben und liefert Phasen, Text und eine Antwort, deren Zitate alle auf gelieferte Quellen zeigen. Ohne passende Quelle ruft er das Antwortmodell nicht auf, und Antworten laufen nacheinander in einer Warteschlange. Er speichert nie; das tut die Fassade `KnowledgeBase`.

Verbindlich sind `docs/abnahme-kb-rag.md` (Fassung 2, ergänzt am 2026-12-12) und der Vertrag in `kb-core` (Fassung 13). Der Bericht steht in `BERICHT.md`.

## Konstruktion (F-I1)

```rust
let answerer = RagAnswerer::new(embedder, index, reranker /* Option */, generator, config)?;
```

- Gebaut aus `Arc<dyn Embedder>`, `Arc<dyn Index>`, `Option<Arc<dyn Reranker>>`, `Arc<dyn Generator>` und `PipelineConfig`. Es gibt keinen `Store`, keinen `TokenCounter` und keinen Modellnamen.
- `Error::Config` beim Erzeugen, wenn `PipelineConfig::validate` scheitert, wenn `max_sources` 0 ist oder wenn `min_relevance` oder `min_similarity` nicht endlich ist (NaN, unendlich).
- Ein Exemplar hat genau eine Warteschlange. Klone und jedes `Arc` darauf teilen sie, zwei mit `new` gebaute Exemplare nicht.

## Suche und Relevanz (F-I2, F-I3, ADR 0197, ADR 0201)

- **`search`** reicht `mode` und `documents` unverändert an den Index weiter und ändert nur `limit`.
  - Mit Reranker holt sie `max(limit, rerank_candidates)` Treffer, lässt alle bewerten, sortiert absteigend nach `rerank_score` und kürzt auf `limit`. Die Sortierung ist stabil: Gleiche Scores behalten die Reihenfolge des Index. Das gilt auch im Modus `FullText`.
  - Ohne Reranker kommen die Treffer des Index unverändert.
  - `search` wendet keine Schwelle an.
  - Eine falsche Zahl von Scores oder ein Score, der nicht endlich ist oder außerhalb `[0, 1]` liegt, ist `Error::Model`. `search` fällt nie zurück.
  - Leerer Text und `limit` 0 ergeben `InvalidInput`, ohne dass eine Komponente aufgerufen wird.
  - `search` reiht sich nicht in die Warteschlange ein.
- **`ask`** sucht auf demselben Weg mit `SearchRequest::new(frage, max_sources)` (Hybrid, ohne Filter).
- **Relevanz:** Mit Reranker ist ein Treffer relevant ab `rerank_score >= min_relevance`. Ohne Reranker gilt `vector_score >= min_similarity`; ein Treffer ohne `vector_score` ist dann nicht relevant.
- **Schwelle je Modell:** Die Werte kommen allein aus der übergebenen `PipelineConfig`. `min_relevance` steht je Reranker in `models.toml` (ADR 0197), und die App setzt den Wert des gewählten Rerankers beim Bau der `PipelineConfig` ein. Das Paket kennt keinen Wert je Modell.
- **Rückfall ohne Reranker (ADR 0201):** Scheitert der Reranker in `ask`, gilt für diese Frage die Regel ohne Reranker. Scheitern heißt: ein Fehler außer `Cancelled`, eine andere Zahl von Scores als Chunks, oder ein Score, der nicht endlich ist oder außerhalb `[0, 1]` liegt.
  - Es zählen die ersten `max_sources` geholten Treffer in der Reihenfolge des Index, mit `rerank_score: None` und relevant ab `min_similarity`.
  - Die Antwort läuft ohne `Failed` weiter.
  - Die Oberfläche sieht den Rückfall nicht: kein Ereignis, kein Feld.
  - Ein Abbruch während des Rerankings ergibt `Cancelled`, ohne Rückfall.

## Prompt (F-I4, ADR 0195, ADR 0203)

Der Prompt besteht aus zwei Nachrichten: `System` mit der Anweisung, dann `User` mit dem Quellenblock und der Frage. Jede Quelle beginnt mit dem Kopf `[n] <Dateiname> | <Überschriften mit " > ">`. Darunter steht `Chunk::text` unverändert. `n` läuft lückenlos ab 1 in der Reihenfolge von `Sources`. Der Chatverlauf steht nicht im Prompt der Antwort (ADR 0100).

```text
Sources:

[1] pruefordnung.pdf | Prüfordnung für Kühl- und Gefriergeräte > § 2 Prüffristen
<Text des Chunks>

[2] …

Question: <Frage>
```

**Frage im Prompt (ADR 0203):** Wurde umformuliert, steht nur das Ergebnis des Umformulierens im Prompt. Sonst steht dort die ursprüngliche Frage. Das gilt für Fall A, für einen Verlauf, der nicht passt, für eine lange Frage und für ein leeres Ergebnis.

Die Texte stehen nur in `src/prompt.rs`. Phase 2 stellt sie mit `kb-eval` ein; jede spätere Änderung kommt mit Messwert in ein ADR.

**Anweisung der Antwort** (`ANSWER_INSTRUCTION`, 846 Zeichen, 148 Wörter). Ihre Länge in Token des Antwortmodells (Stufe Schnell) ist noch nicht gemessen, weil der Mac keine echten Modelle hat (siehe `BERICHT.md`, I22). Nach der Faustregel von rund 1,3 Token je englischem Wort sind es etwa 190 bis 200 Token.

```text
You answer questions using only the numbered sources in the user's message.

Rules:
1. Use only information from the sources, not your own knowledge.
2. Support every statement with the number of its source in square brackets, for example [1]. If a statement draws on several sources, write each number in its own brackets, for example [1][3].
3. If none of the sources helps to answer the question, say so in one sentence and write no number in brackets.
4. Answer in the language of the question.

Example (for illustration only, not part of the sources):
Example source 1: The lighthouse on the island is 42 metres tall.
Example source 2: The lighthouse was built in 1872 and still works today.
Example question: How tall is the lighthouse, and when was it built?
Example answer: The lighthouse is 42 metres tall [1] and was built in 1872 [2].
```

Muster und Teile:
- Die Regeln folgen den Zitat-Engines (`CitationQueryEngine` von LlamaIndex).
- Die Sprachregel ist eine Festlegung des Projektmanagers.
- Das Beispiel steht in der `System`-Nachricht und ist als Beispiel gekennzeichnet. Seine Quellen tragen keinen Kopf der echten Form, und es hat nichts mit `corpus/` oder den Testdaten zu tun.

**Anweisung zum Umformulieren** (`REWRITE_INSTRUCTION`, 319 Zeichen, 49 Wörter, ohne Beispiel, nach dem Muster von `CondenseQuestionChatEngine`):

```text
Rewrite the last user message as a standalone question that can be understood without the conversation before it. Use the conversation only to resolve references such as pronouns or omitted subjects. Keep the language of the last user message. Output only the rewritten question, without introduction, quotes or answer.
```

**Sampling (ADR 0196, ADR 0254, ADR 0276):** Das Paket setzt kein Sampling. `temperature` bleibt in jeder `GenerationRequest` `None`, beim Antwortaufruf wie beim Umformulieren. Temperatur, `top_p` und `top_k` stehen je Antwortmodell in `models.toml`, und Paket F setzt sie beim Start von `llama-server`. Jede Anfrage setzt `max_tokens` auf `max_answer_tokens`.

## Budget (F-I5, ADR 0198, ADR 0204)

- **Zählen:** `Generator::count_tokens` in der Stufe der Frage zählt den Text aus Anweisung und User-Nachricht, für die vorderen Quellen mit wachsender Zahl. Gezählt wird erst nach `Sources` und gegen das Abbruch-Token.
- **Grenze:** `prompt_token_budget − 128`, nicht unter 0; mit den Startwerten 3.872. Die 128 Token (`TEMPLATE_RESERVE_TOKENS`) bleiben für die Chat-Vorlage frei, weil `count_tokens` ohne Vorlage zählt (ADR 0204).
- **Wegwerfregel:** Die erste Quelle, mit der der Text die Grenze überschreitet, fällt weg, und alle späteren mit ihr, auch wenn eine spätere allein passen würde. `Sources` enthält trotzdem alle relevanten Treffer; Marken auf weggefallene Quellen entfernt die Zitatprüfung.
- **Kürzen der ersten Quelle (ADR 0198):** Überschreitet schon die erste Quelle die Grenze, wird ihr Text am Ende gekürzt.
  - Eine Binärsuche über die Grenzen der Unicode-Skalarwerte sucht das längste echte Anfangsstück, mit dem der Text samt „…“ die Grenze nicht überschreitet. Sie braucht höchstens 20 Zählaufrufe.
  - Kopf und `[1]` bleiben, alle späteren Quellen fallen weg.
  - `Sources` bleibt unverändert, und ein Zitat `[1]` zeigt auf den ganzen Chunk.
- **Kein Stück passt:** Füllen Anweisung, Kopf und Frage die Grenze allein, folgt kein Antwortaufruf. Stattdessen kommt `Done` mit `Failed { kind: InvalidInput, message: "no source fits the prompt budget" }` und leerem Text, direkt nach dem letzten gesendeten Ereignis. Das Modell wird nie ohne Quelle aufgerufen.

## Zitatprüfung (F-I6, ADR 0205)

Die Prüfung folgt genau den Regeln von `verify_citations` des Mocks, weil `answer_order_violation` `Done` danach nachrechnet. Sie läuft inkrementell je `Delta` und in linearer Zeit; offen bleibt nur der Text ab dem letzten `[` ohne `]`.

| Rohtext (7 Quellen im Prompt) | Ergebnis | Zitate |
| --- | --- | --- |
| `[1, 2]`, `[1-3]`, `[2–4]` | `[1][2]`, `[1][2][3]`, `[2][3][4]` | 1, 2 / 1–3 / 2–4 |
| `[ 1 ]`, `[01]`, `[1,1]` | `[1]` | 1 |
| `[0]`, `[8]`, `[9]` | entfällt | – |
| `[1][3]` | `[1][3]` | 1, 3 |
| `[1 2]`, `[]`, `[1,]`, `[abc]`, `[^1]`, `[Text](url)`, `[3-1]`, `[4294967296]` | unverändert Text | – |
| `[[1]]` | `[[1]]` | 1 |
| `[1-4294967295]` | `[1]` bis `[7]` | 1–7 |

Weitere Regeln:
- Eine am Ende abgeschnittene Marke (`[`, gefolgt nur von Ziffern, `,`, `-`, `–` und Leerzeichen) fällt nur bei `Cancelled` und `Failed` weg.
- `citations` hat je verwendeter Zahl einen Eintrag, aufsteigend, mit dem Chunk aus `Sources[n-1]`.
- Die Nummern bleiben Stellen in `Sources`; `kb-rag` nummeriert nicht neu. Die fortlaufende Anzeige macht die Oberfläche (Paket K, KC19), gespeichert bleibt die Nummer des Vertrags (ADR 0205).

## Umformulieren (F-I7, ADR 0199)

- **Verlauf:** die neuesten ganzen Turns, gezählt als Frage, Zeilenumbruch, Antworttext, solange die Summe in `rewrite_history_tokens` passt. Der erste Turn, der nicht passt, und alle älteren fallen weg. Passt nicht einmal der neueste, wird nicht umformuliert; die Folge bleibt Fall B.
- **Lange Frage (ADR 0199):** Ist die Frage selbst länger als `rewrite_history_tokens` (gezählt in der Stufe der Frage), wird nicht umformuliert, und gesucht wird mit ihr.
- **Aufruf:** `System` mit `REWRITE_INSTRUCTION`, dann die gewählten Turns chronologisch als `User` und `Assistant`, zuletzt die Frage als `User`. Stufe der Frage, `max_tokens` = `max_answer_tokens`, `temperature` `None`.
- **Ergebnis:** der Text des Stroms nach `str::trim`; ist er leer, gilt die ursprüngliche Frage. Gesucht wird mit dem Ergebnis, anders als der Mock.
- Phasen und Text des Aufrufs gehen nicht an den Aufrufer. Scheitert der Aufruf, endet die Antwort mit leerem `Sources` und `Failed`.

## Warteschlange, App und MCP-Server (F-I8, ADR 0062)

- **Reihenfolge:** Antworten laufen nacheinander, first in, first out. Eine Frage reiht sich ein, wenn der Future von `ask` nach den Prüfungen läuft, nicht beim Erzeugen des Futures und nicht beim ersten Poll ihres Stroms. Eine neue Frage überholt keine wartende.
- **Warten:** Ist die Frage beim ersten Poll nicht an der Reihe, beginnt sie mit `Status(Waiting)`.
- **Freigabe:** Die Reihe geht erst bei `Done` oder beim Fallenlassen des laufenden Stroms weiter. Ein wartender Strom, der abgebrochen oder fallen gelassen wird, verlässt die Schlange, ohne dass eine andere Antwort deshalb startet.
- **Gehaltene Ströme:** Ein Strom, der nie gelesen, aber gehalten wird, hält seinen Platz und, sobald er an der Reihe ist, die Reihe.
- **Ein Exemplar für alle:** App und MCP-Server müssen dasselbe Exemplar nutzen (Klon oder `Arc`), sonst gilt die Schlange nicht gemeinsam. Ein MCP-Server, der als eigener Prozess läuft, hat ein eigenes Exemplar und damit eine eigene Schlange. Er fragt deshalb über die laufende App; wie, regelt Paket J.
- **Zwei Exemplare:** Zwei Exemplare haben getrennte Schlangen. Teilen sie sich ein `llama-server`, wartet die zweite Antwort im Backend, ohne `Waiting` zu zeigen.

## Abbruch (F-I9)

Warten, Suche, jedes Zählen, Umformulieren, der Start des Antwortaufrufs und dessen Strom laufen gegen das Abbruch-Token. Nach dem Auslösen folgt `Done` mit `Cancelled` sofort, auch wenn eine Komponente nicht reagiert. Vor dem Ende der Suche kommt dabei ein leeres `Sources`; danach kommt `Done` direkt nach dem letzten Ereignis, mit dem bis dahin geschriebenen, geprüften Text. Fallen gelassene Ströme geben den Strom des Generators frei.

## Fehlerabbildung (F-I10)

- **Vor dem Strom:** Nur eine leere Frage (`InvalidInput`) und `Generator::check_level` (`InvalidInput` für eine nicht angebotene Stufe, `ModelMissing` für eine ohne Modell) sind Fehler von `ask` selbst. Dabei wird keine andere Komponente aufgerufen und kein Platz in der Schlange belegt.
- **Im Strom:** Jeder spätere Fehler ergibt `Done` mit `Failed { kind: error.kind(), message: error.to_string() }`, `Cancelled` ergibt `Cancelled`. Ein `Err(InvalidInput)` am Ende des Generatorstroms (Prompt über dem Kontext, K67) wird `Failed` mit `InvalidInput`.
- Der Strom von `ask` enthält nie ein `Err`-Element.
- `message` ist die Meldung der Komponente oder ein fester Text des Pakets. Das Paket fügt keine Inhalte aus Frage, Verlauf oder Quellen hinzu.

## Feste Texte (F-I11)

Ohne relevante Quelle antwortet das Paket mit „Keine passenden Quellen gefunden.“ (Deutsch) bzw. „No relevant sources found.“ (Englisch), wie der Mock (`NO_SOURCES_DE`, `NO_SOURCES_EN`). Dazu gehören `no_sources: true`, leere `citations` und `Complete`.

## Abweichungen vom Mock (I42)

Der Vergleichstest `tests/mock_comparison.rs` prüft die neun Abläufe aus I42 Feld für Feld. Nicht verglichen und bewusst anders sind:

- **Wortlaut:** Prompt, Anweisung zum Umformulieren und deren Länge unterscheiden sich (ADR 0195). `temperature` bleibt wie beim Mock `None`.
- **Suche nach dem Umformulieren:** Gesucht wird mit der umformulierten Frage, der Mock sucht mit der ursprünglichen.
- **Frage im Prompt:** Bei Fall B mit Umformulieren steht nur die umformulierte Frage im Prompt (ADR 0203).
- **Scores des Rerankers:** In `search` werden sie wie beim Mock geprüft. Bei leerer Trefferliste ruft das Paket den Reranker nicht auf.
- **Rückfall ohne Reranker:** wie der Mock seit Fassung 13 (K62); verglichen in Ablauf 9.
- **Prüfung der `PipelineConfig`** beim Erzeugen (F-I1); der Mock prüft nicht.
- **Kürzen der ersten Quelle**, wenn keine ins Budget passt (ADR 0198). Der Mock ruft dann das Modell ohne Quelle auf.
- **Lange Frage:** Sie wird nicht umformuliert (ADR 0199); der Mock kennt die Regel nicht.
- **Reserve für die Vorlage:** Gezählt wird gegen `prompt_token_budget − 128` (ADR 0204), der Mock zählt gegen das volle Budget.
- **Zählen beim Umformulieren:** In Fall B zählt das Paket nach dem Verlauf zusätzlich die Frage, wenn ein Turn passt.

## Testmittel (F-I12, ADR 0202)

- **In der CI:** nur die Mocks aus `kb-core` mit `Gate`, `GatedEmbedder` und `GatedGenerator` und eigene Testdoubles in `tests/common/mod.rs`. `ScriptedGenerator` bietet: Tokenzahl je Text, Kontextgrenze mit `Err(InvalidInput)` wie F, Zählen gleichzeitiger Aufrufe, wählbaren Fortschritt beim Lesen, Echo oder festen Text beim Umformulieren, Fehler an jeder Stelle und einen Strom, der hängt und den Abbruch übergeht. Dazu kommen ein aufzeichnender, ein hängender und ein scheiternder Index, ein scheiternder Embedder und Reranker mit falscher Zahl, ungültigen Scores, Fehler oder Hängen.
- **Mit echten Modellen** (nur lokal, nie in der CI): `kb-models` und `kb-llm` stehen nur unter `[dev-dependencies]`. Die Tests in `tests/real_models.rs` und das Messprogramm `examples/measure.rs` lesen zwei Variablen:
  - `RAGOXIDE_TEST_APP_MODELS_DIR`: Aufbau `<id>/<path>` mit `embeddinggemma-2`, `bge-reranker-v2-m3`, `gemma-4-e2b` samt Drafter. Wahlweise kommen `gte-multilingual-reranker-base`, `gemma-4-e4b` und `gemma-4-12b` dazu.
  - `RAGOXIDE_TEST_LLAMA_SERVER_DIR`: der Ordner mit `llama-server` für die Plattform (F-I12-mac). Welcher Eintrag gilt, wählt `kb_llm::server_runtime_for_target` aus `models.toml` (ADR 0304): unter macOS (Apple Silicon) der eigene Bau mit Metal und ohne Weboberfläche (ADR 0315), also der Ausgabeordner von `app/bundle/build-llama-server.sh <Ordner>` mit `llama-server` (ohne `.exe`) direkt darin; unter Windows der Ordner, in den `llama-b12359-bin-win-cpu-x64.zip` entpackt ist, mit `llama-server.exe`.

  Vor der Nutzung prüfen sie den Server (Windows: SHA-256 der Dateien, die `models.toml` im Archiv führt; macOS: `llama-server` vorhanden und `--version` nennt Build und Commit aus `models.toml`, der eigene Bau hat keine Prüfsumme) und die SHA-256 der Modelle (`shasum` unter macOS, `certutil` unter Windows) und scheitern bei einer falschen oder fehlenden Datei mit ihrem Pfad und dem Hinweis, welchen Ordner die Variable nennen muss. Fehlt eine Variable, melden sie „übersprungen“ mit ihrem Namen und bestehen. Fehlt ein wahlweises Modell, fällt nur dessen Teil weg.

  Außerhalb von Windows läuft der Server wie in der App unter dem Wächter `kb-llm-watchdog` (ADR 0303). Testhilfe und Messprogramm suchen ihn neben sich im Build-Ordner (`target/debug` bzw. `target/release`); fehlt er, scheitern sie mit dem Befehl, der ihn baut. `cargo test --workspace` baut ihn mit.

  Nach jedem Lauf läuft kein `llama-server` dieses Laufs mehr. Gezählt werden nur eigene: `llama-server` und `kb-llm-watchdog` unterhalb des Test- bzw. Messprozesses und jeder Prozess, dessen Programm der Server aus `RAGOXIDE_TEST_LLAMA_SERVER_DIR` ist (auch wenn sein Wächter weg ist). Ein anderer `llama-server` auf dem Rechner, etwa aus Homebrew oder als Dienst des Benutzers, zählt nicht und wird nicht angefasst. Die Prozessliste kommt aus `ps` (macOS) bzw. `Win32_Process` (Windows). `tests/server_processes.rs` belegt die Regel, auch mit echten Ersatzprozessen namens `llama-server` als Kind und als fremder Prozess (macOS, Windows).

macOS (zsh), Messort nach ADR 0300 (MacBook Pro M6, 32 GB):

```text
export RAGOXIDE_TEST_APP_MODELS_DIR=<Ordner>/app-models
app/bundle/build-llama-server.sh <Ordner>/llama-mac          # eigener Bau, ADR 0315
export RAGOXIDE_TEST_LLAMA_SERVER_DIR=<Ordner>/llama-mac     # darin direkt llama-server
cargo test -p kb-rag                                          # CI-Teil
cargo build -p kb-llm --bin kb-llm-watchdog
cargo test -p kb-rag --test real_models -- --nocapture
cargo build --release -p kb-llm --bin kb-llm-watchdog
cargo run -p kb-rag --release --example measure-rag -- [threads=8] [fragen=52]
```

Windows (cmd), ohne Wächter:

```text
set RAGOXIDE_TEST_APP_MODELS_DIR=<Ordner>\app-models
set RAGOXIDE_TEST_LLAMA_SERVER_DIR=<Ordner>\llama-bin
cargo test -p kb-rag --test real_models -- --nocapture
cargo run -p kb-rag --release --example measure-rag -- [threads=8] [fragen=52]
```

## Messung (I44, I45)

In I wird der Stand mit den Startwerten aus `PipelineConfig` gemessen, an einem kleinen Index aus drei Dokumenten: den 52 Fragen und 357 Passagen des Embedding-Tests aus `kb-index/testdata/embedding-test/`. Der Index ist `MockIndex` mit `vector_weight` 0,5 und den gespeicherten Vektoren. Der Mock fusioniert mit k = 60 und ohne Stammformen, die App mit k = 5 und deutscher Analyse; die Zahlen sind deshalb nicht die der App.

- **Messprogramm:** `examples/measure.rs` gibt Markdown aus. Der Kopf nennt Prozessor (unter macOS `sysctl -n machdep.cpu.brand_string`), Maschine mit Arbeitsspeicher (`hw.model`, `hw.memsize`), System, Datum, Last und die Zahl anderer `llama-server` auf dem Rechner (Fremdlast). Nach den Antworten steht, mit welchen Schichten auf der GPU der laufende Server gestartet ist, gelesen aus seiner Befehlszeile (`-ngl`, `-ngld`; unter macOS `all`, alle Schichten über Metal, ADR 0301; unter Windows `0`, nur CPU).
  - Trefferquote (Belegstelle unter `Sources`, auf Platz 1, unter den ersten fünf) je 5, 10 und 20 Kandidaten (ADR 0200), je für `bge-reranker-v2-m3`, `gte-multilingual-reranker-base` und ohne Reranker.
  - Verteilung der Scores der richtigen und der besten falschen Stelle, mit Vorschlägen für `min_relevance` und `min_similarity`.
  - Zitatgenauigkeit und Zeiten nach I45.
- **Nicht in I gemessen:** der Anteil der Zitate auf einer Belegstelle (Zielwert 95 %, ADR 0237) und der Fragenkatalog `corpus/questions.toml`, der Parser, Chunker und Index braucht. Den Katalog misst Paket N in Phase 2 mit `kb-eval` über die ganze Kette gegen die Zielwerte (richtige Fundstelle unter den ersten zehn bei mindestens 90 %, Zitate auf einer Belegstelle mindestens 95 %; ADR 0007, ADR 0237).
- **Einstellen in Phase 2:** Chunk-Größe, Gewicht und Konstante der Fusion, `rerank_candidates`, `max_sources`, `prompt_token_budget`, `min_relevance` je Modell, `min_similarity`, den Prompt, die Temperatur und die Reserve von 128 Token (ADR 0081 bis 0083, ADR 0132, ADR 0183, ADR 0195, ADR 0197, ADR 0204).
- **Stand (I45-mac, B17, 2026-12-26):** gemessen auf dem MacBook Pro M6 mit Metal, Protokoll `docs/pruefung/messung-b17-m6.md`. Bei 8 vollen Quellen, Stufe Schnell, 20 Kandidaten mit `bge-reranker-v2-m3`: bis `Sources` 3,18 s (Reranking 3,19 s), erstes `Delta` 3,72 s, `Done` 3,97 s; mit `gte-multilingual-reranker-base` 1,46 / 2,00 / 2,28 s.
- **Zielwerte für Tor 3:** Quellenliste nach höchstens 10 s, erstes Wort nach höchstens 60 s (ADR 0078, ADR 0083). Für das Mac-Release gelten sie auf dem M6 (I45-mac).

## Abhängigkeiten

| Crate | Art | Zweck | Lizenz |
| --- | --- | --- | --- |
| `kb-core` | normal | Vertrag | FSL-1.1-ALv2 (Workspace) |
| `futures` (Workspace, 0.3) | normal | Strom-Kombinatoren, `select` gegen das Abbruch-Token, `poll_fn` der Warteschlange | MIT OR Apache-2.0 |
| `kb-core` mit `mock` | dev | Mocks, `Gate`, Prüfer der Folgen, Testdaten | FSL-1.1-ALv2 |
| `tokio` `=1.54.1` | dev | Laufzeiten der Tests, Zeitgeber, `RuntimeMetrics` | MIT |
| `kb-models`, `kb-llm` | dev | echte Modelle (ADR 0202) | FSL-1.1-ALv2 (Workspace) |
| `serde_json` (Workspace) | dev | Fragen und Passagen des Embedding-Tests | MIT OR Apache-2.0 |
| `tempfile` `=3.27.0` | dev | eigene temporäre Ordner für die Ersatzprozesse der Prozessprüfung | MIT OR Apache-2.0 |

Die Bibliothek startet keine eigene Laufzeit und keinen Task, hält keine Sperre über ein `await` und enthält kein `unsafe`.

## Bekannte Grenzen

- **Länge der Anweisung:** Sie ist nur geschätzt (I22 offen). Mit vollen Chunks passen nach ADR 0195 und ADR 0204 meist sieben der acht Quellen.
- **Kein Wortlautvergleich:** Ein kleines Antwortmodell schreibt beim Umformulieren womöglich einen Vorspann oder Anführungszeichen. Das Paket übernimmt das Ergebnis bis auf Leerraum unverändert, und weil nur die umformulierte Frage im Prompt steht, wirkt es direkt auf die Antwort. Phase 2 misst die Güte.
- **Zählaufrufe:** Bis zu acht Aufrufe von `count_tokens` für das Budget, beim Kürzen bis zu 20 weitere, in Fall B einer je Turn und einer für die Frage. Jeder ist ein Weg zum Server.
- **Nachlauf nach einem Abbruch:** Die nächste Frage wartet im Backend unter `ReadingSources`, nicht in `Waiting` (ADR 0171).
- **Ein Chat, eine Frage:** Zwei gleichzeitige Fragen im selben Chat verlieren in der Fassade einen Turn; das sichert die Oberfläche.
- **Plattformen:** macOS zuerst bis zum Release, Windows danach (ADR 0300). Die Bibliothek hat nichts Plattformabhängiges; nur die Testhilfe mit echten Modellen wählt Archiv, Wächter und Prozessliste je Plattform.
