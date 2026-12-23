# kb-models

Paket C: Embedding und Reranker auf der CPU über ONNX Runtime. `OnnxEmbedder` setzt `kb_core::Embedder` um, `OnnxReranker` setzt `kb_core::Reranker` um, und `OnnxEmbedder::token_counter` liefert den `kb_core::TokenCounter` des Embedding-Modells (Vertrag in `kb-core/src/traits.rs`, Kriterien in `docs/abnahme-kb-models.md`). Lizenz FSL-1.1-ALv2 wie der Workspace.

## Konstruktion

`OnnxEmbedder::new(&resolved_model, threads)` und `OnnxReranker::new(&resolved_model, threads)` bauen aus einem `kb_core::ResolvedModel` (Eintrag aus `models.toml` in der Form für die Hardware-Stufe und absoluter Ordner, Paket D) und der Zahl der Threads je Sitzung (F-C1, F-C7):

- **Rolle:** Der Embedder verlangt die Rolle `embedding`, der Reranker `reranker`; jede andere Rolle ist `Error::InvalidInput`.
- **Ordner:** in jeder absoluten Form (mit `/`, mit Leerzeichen, mit abschließendem Trenner, mit `\\?\`, Laufwerksbuchstabe klein). Ein relativer Ordner ist `Error::InvalidInput`. Die Pfade der Dateien werden Teil für Teil an den Ordner gehängt, sodass auch `\\?\`-Ordner mit `/` im Dateipfad funktionieren.
- **Dateien:** Der Graph ist die eine Datei des Eintrags mit der Endung `.onnx`, der Tokenizer die Datei namens `tokenizer.json`. Externe Gewichte sucht ONNX Runtime neben dem Graphen; deshalb wird der Graph aus seinem Pfad geladen, nie aus einem Puffer. Andere Dateinamen, Revisionen, Prüfsummen oder Quellen kennt der Code nicht.
- **Threads:** `threads` Threads innerhalb eines Operators, ein Thread zwischen Operatoren (`inter_threads` 1). 0 ist `Error::InvalidInput`. Einen Standardwert aus der Hardware leitet das Paket nicht ab; den Wert setzt die App (ADR 0017). Gemessen und getestet mit 4 und 8.
- **Laden:** Tokenizer und Sitzung werden beim Erzeugen geladen, einmal je Embedder und Reranker, nicht je Aufruf (C10). Der Konstruktor blockiert dabei (echte Modelle: rund 1,5 bis 3,5 s, siehe Messprotokoll); aus async-Code ruft man ihn in einem Blocking-Thread auf. Im Prozess wird immer nur eine Sitzung zugleich erzeugt (prozessweite Sperre in `load_session`), weil ONNX Runtime 1.31 die Pfade externer Gewichte zweier gleichzeitiger Ladevorgänge vermischt (siehe „Bekannte Grenzen“); Tokenizer laden weiter parallel. `OnnxEmbedder` und `OnnxReranker` sind `Clone` (geteilter Zustand) und `Send + Sync`, also als `Arc<dyn Embedder>` bzw. `Arc<dyn Reranker>` nutzbar.
- **Prüfungen beim Erzeugen** (`Error::Model` mit `id` und Dateiname im Text): kein oder mehr als ein Graph im Eintrag, kein `tokenizer.json` im Eintrag, fehlende Datei, fehlende Gewichte neben dem Graphen, Graph aus Zufallsbytes, `tokenizer.json` ohne gültiges JSON, Tokenizer ohne die Sondertoken der Formatzeile, Graph ohne genau die Eingaben der Formatzeile oder ohne ihre Ausgabe, Ausgabe des Rerankers in falscher Form, Formatgrenzen ohne Platz für den Text. Beim Embedder außerdem: `dimension` fehlt, ist 0 oder größer als die Ausgabe des Graphen (beide Zahlen im Text, C09). Eine `id` ohne Zeile in der Formattabelle ist `Error::Model` („input format unknown“), auch für die nicht gemessenen Ausweichmodelle des Embeddings.
- **Schreibschutz und Dateien:** Ein schreibgeschützter Modellordner funktioniert. Zur Laufzeit schreibt das Paket keine Datei: ONNX Runtime läuft ohne Profil, ohne gespeichertes optimiertes Modell und ohne Telemetrie (F-C8). Fehler, die ONNX Runtime selbst meldet, schreibt seine Standardprotokollierung zusätzlich auf die Standardfehlerausgabe des Prozesses, nicht in eine Datei.

Eine ONNX-Runtime-Umgebung gilt für den ganzen Prozess (`ort` erlaubt nur eine); das Paket legt sie beim ersten Modell an (Name `kb-models`, Telemetrie aus). Legt in demselben Prozess vorher ein anderes Crate eine eigene Umgebung an (etwa docling.rs in Paket A), scheitert das Erzeugen mit `Error::Model` („ONNX Runtime environment: only one environment is allowed per process“). Paket A rechnet PDF und Bilder in einem eigenen Arbeitsprozess (ADR 0134); siehe „Bekannte Grenzen“.

## Formattabelle (ADR 0163, F-C12)

Das Eingabeformat steht in genau einem Modul, `src/format.rs`, je Modell-`id` eine Zeile mit Merkmalen. Nur dort stehen Modell-`id`s, und nur zusammen mit dem Format; der übrige Code liest nur die Merkmale und hat keinen Zweig je `id`.

| `id` | Merkmale |
| --- | --- |
| `embeddinggemma-2` | Anfrage `task: search result \| query: ` + Anfrage; Dokument `title: {title} \| text: ` + `Chunk::text`, Titel = Überschriftenpfad mit ` / ` verbunden, ohne Pfad `none`; Eingaben `input_ids`, `attention_mask` (int64) und die Pflichteingaben `image_features`, `video_features`, `audio_features` als leere Tensoren `[0, 512]`; Ausgabe `sentence_embedding` (im Graphen gepoolt und L2-normiert); Padding-Id 0 rechts; Sondertoken `<bos>`, `<eos>`; höchstens 2.048 Token, Titel 128 |
| `bge-reranker-v2-m3` | Paar (Anfrage, `{Überschrift}\n{Text}`), Überschrift mit ` / ` verbunden, ohne Überschrift nur der Text; Paar `<s> A </s></s> B </s>` aus dem Tokenizer; Eingaben `input_ids`, `attention_mask`, kein `token_type_ids`; Ausgabe `logits` `[batch, 1]`; Score = Sigmoid; Padding-Id 1 rechts; Sondertoken `<s>`, `</s>`; höchstens 512 Token, Anfrage 128, Überschrift 64 |
| `gte-multilingual-reranker-base` | wie `bge-reranker-v2-m3`, dazu die Eingabe `token_type_ids` (nur Nullen, das Modell hat `type_vocab_size` 1) |

Merkmale einer Zeile beim Embedding: Präfixe für Anfrage und Dokument (mit Platzhalter `{title}` und dem Text für einen leeren Titel), Trenner des Überschriftenpfads, Namen der Ein- und Ausgaben, Pflichteingaben mit Breite, Padding-Id, Sondertoken, Höchstlänge und Grenze des Titels. Beim Reranker: Namen der Ein- und Ausgaben, ob `token_type_ids` gebraucht wird, Form der Ausgabe (`[batch, 1]` oder `[batch]`), Aktivierung (Sigmoid), Padding-Id, Sondertoken, Trenner des Überschriftenpfads und zwischen Überschrift und Text, Höchstlänge und Grenzen für Anfrage und Überschrift. Gerechnet wird immer mit Stapel 1 (Abschnitt „Stapel, Sperre und Vorrang“), deshalb wird in der Praxis nie aufgefüllt; die Padding-Id gilt für den Fall eines größeren Stapels.

**Ein neues Modell** braucht: eine Zeile in `src/format.rs` mit seinen Merkmalen, eine Messung wie im Embedding-Test (Güte und Tempo) und den Eintrag in `models.toml`. Kennt die Tabelle ein Merkmal des Modells nicht (etwa zwei Ausgabeklassen, eine andere Aktivierung oder Pooling außerhalb des Graphen), ist das Modell ungeeignet, bis ein neues ADR das Merkmal aufnimmt; das Erzeugen meldet dann `Error::Model`, etwa für eine Ausgabe der Form `[batch, 2]`.

**Testkonstruktor:** `OnnxEmbedder::with_format` und `OnnxReranker::with_format` nehmen die Formatzeile ausdrücklich entgegen. Sie sind ein Testmittel (die Testmodelle haben keine Zeile); die App nutzt sie nicht, und sie umgehen keine andere Prüfung.

## Ausweich-Reranker (ADR 0161, ADR 0183, C41)

Der Ausweich-Reranker `gte-multilingual-reranker-base` läuft über seine Zeile durch denselben Code wie der Hauptreranker. Er unterscheidet sich in der Eingabe `token_type_ids` (Nullen). Sein `tokenizer.json` stellt selbst „LongestFirst“ mit 512 und festes Auffüllen auf 512 ein; das Paket schaltet beim Laden jedes Tokenizers Kürzung und Auffüllen ab und kürzt selbst (nur der Text, nur am Ende; kein Auffüllen bei Stapel 1). Seine Scores sind nicht mit denen des Hauptrerankers vergleichbar (Median der richtigen Stelle siehe „Güte“); `min_relevance` braucht deshalb einen Wert je Modell (Paket I, ADR 0183). Dass der Weg an keinem bestimmten Modell hängt, zeigt in der CI ein zweites Testmodell mit anderen Merkmalen (Padding-Id 0, `token_type_ids`, Ausgabe `[batch]`, Höchstlänge 128 mit Anfrage 32 und Überschrift 32), das über den Testkonstruktor dieselben Tests besteht.

## Eingabe und Kürzung (F-C3, F-C4, F-C5)

**Embedding.** Anfrage: `task: search result | query: {Anfrage}`. Dokument: `title: {Titel} | text: {Chunk::text}`, Titel = `heading_path` mit ` / ` verbunden; ist der Pfad leer oder ergibt nur Leerraum, steht `none`. Tokenisiert wird der ganze Text in einem Stück mit Sondertoken (`<bos> … <eos>`), so wie die Testvektoren des Embedding-Tests entstanden. `sentence_embedding` ist im Graphen gepoolt und normiert; die Matryoshka-Kürzung nimmt die ersten `dimension` Werte und normiert neu (in `f64` gerechnet, Ausgabe `f32`). Höchstens 2.048 Token je Eingabe einschließlich Präfix, Titel und Sondertoken. Ist die Eingabe länger, wird zuerst der Titel auf 128 Token gekürzt (ein kürzerer Titel bleibt ganz), dann der Text an seinem Ende. Bei einer Anfrage wird nur die Anfrage am Ende gekürzt.

**Reranker.** Paar (Anfrage, `{Überschrift}\n{Text}`), ohne Überschrift nur der Text. Vor dem Paar wird die Anfrage auf 128 Reranker-Token an ihrem Ende gekürzt, die Überschrift samt Trenner `\n` auf 64 Token; die Paarkodierung des Tokenizers setzt die Sondertoken. Ist das Paar länger als 512 Token, wird nur der Text an seinem Ende gekürzt. So bleiben dem Text mindestens 512 − 4 Sondertoken − 128 − 64 = 316 Token (gemessen mit beiden echten Rerankern: 316). Score = Sigmoid des Logits, jeder Chunk in einem eigenen Lauf.

**Wie gekürzt wird.** Gekürzt wird immer im Text, am Ende eines Tokens (nach den Offsets des Tokenizers, auf einer Zeichengrenze), und der gekürzte Text wird neu kodiert; ist er noch zu lang, wird ein weiteres Token entfernt. Der Graph sieht also immer die Kodierung des gekürzten Textes. Deshalb ist ein Chunk oder eine Anfrage über der Grenze bitgleich gleich demselben, schon passend gekürzten Text (C18, C25). Die Kürzung mit der Tokenizer-Bibliothek selbst („nur die zweite Folge“) wird nicht benutzt: Sie scheitert, wenn schon die erste Folge zu lang ist, und kürzt mitten in Wörtern so, dass der gekürzte Text anders kodiert würde.

**Diagnose (nur für Tests und Messung, im Rustdoc verborgen):** `OnnxEmbedder::query_input`, `OnnxEmbedder::document_input` und `OnnxReranker::pair_input` geben die Eingabe des Graphen zurück (Text nach Präfix und Kürzung, Token-Ids, Maske, Token-Typen). Dieselben Funktionen bauen die Eingabe der Aufrufe; die Tests prüfen damit Präfixe, Titel, Paar und Kürzung Zeichen für Zeichen.

## Token zählen (F-C9)

`OnnxEmbedder::token_counter()` gibt einen `EmbeddingTokenCounter` zurück, der den Tokenizer des Embedders teilt (`Arc`): die 32-MB-Datei wird je Embedder einmal geladen, der Zähler liest sie nicht erneut. Gezählt wird `encode(text)` ohne Sondertoken und ohne Präfix; leerer Text ergibt 0. Texte bis 64 KiB zählt der Zähler direkt, längere in einem Blocking-Thread. Das Embedding-Modell sieht je Chunk mehr Token als gezählt (Präfix, Titel und zwei Sondertoken); bei `chunk_max_tokens` 400 und der Grenze von 2.048 ist das ohne Belang.

## Stapel, Sperre und Vorrang (F-C6, ADR 0165)

- Eine Sitzung je Modell. `embed_documents` rechnet einen Chunk je Lauf (Stapel 1), `rerank` ebenso. Der Vertrag des Rerankers verlangt das bei der dynamisch quantisierten Datei: Mit größeren Stapeln hängt der Score vom Stapel ab (gemessen bis 0,24 Unterschied).
- Gerechnet wird in einem Blocking-Thread der tokio-Laufzeit des Aufrufers (`spawn_blocking`), nie auf dem async-Executor. Das Paket startet keine eigene Laufzeit.
- Die Sitzung liegt hinter einer Sperre, die einen Lauf zur Zeit zulässt und nur für diesen Lauf gehalten wird. Tokenisieren und Kürzen laufen außerhalb der Sperre.
- **Vorrang der Anfrage:** Eine wartende `embed_query` kommt vor allen wartenden Dokumentläufen dran, auch vor denen anderer `embed_documents`-Aufrufe; sie wartet höchstens auf den laufenden Chunk. Unter wartenden Läufen derselben Art ist die Reihenfolge nicht festgelegt. Der Reranker hat eine eigene Sitzung und Sperre; gleichzeitige `rerank`-Aufrufe wechseln sich je Chunk ab.
- Weil die Embedding-Sitzung hinter einer Sperre liegt, rechnet der Embedder nie zwei Chunks zugleich, auch wenn der Ingestor zwei Dateien gleichzeitig verarbeitet (ADR 0176).
- **Diagnose (nur für Tests und Messung, mit `#[doc(hidden)]` im Rustdoc verborgen; die App nutzt sie nicht):** `hold_runs()` hält neue Läufe an, solange der zurückgegebene Wächter lebt (für Tests, die wartende Aufrufe ordnen); `runs_started()`, `waiting_runs()` und beim Embedder `run_log()` (Nummer und Art der letzten 1.024 Läufe) zeigen, was die Sperre getan hat; `set_stop_running_runs(false)` schaltet das Stoppen laufender Läufe beim Abbruch ab, damit ein Test die Prüfung zwischen den Läufen allein prüfen kann.
- **Speicher-Arena von ONNX Runtime:** beim Embedder **aus**, beim Reranker **an** (Messung im „Messprotokoll“). Mit Arena behält eine Sitzung den Speicher ihres größten Laufs für immer: Der Embedder stieg nach einer Eingabe mit 2.048 Token von 0,48 auf 1,45 GB. Ohne Arena bleibt er bei 0,34 bis 0,35 GB, bei gleichem Tempo für `embed_query` und `embed_documents` (innerhalb der Streuung). Beim Reranker kostete das Abschalten 16 bis 44 % Tempo bei `rerank` mit 20 Chunks; dort bleibt sie an, sie hält nach Last nur 0,14 GB mehr.

## Abbruch und Fehler

- `embed_documents` und `rerank` prüfen das Token vor jeder Arbeit: ein schon ausgelöstes Token ergibt sofort `Error::Cancelled`, ohne zu rechnen (beim Reranker vor der Prüfung der Anfrage, wie beim `MockReranker`). Danach vor jedem Lauf und beim Warten auf die Sperre (alle 20 ms). Einen laufenden Lauf stoppt ein Abbruch zusätzlich in ONNX Runtime selbst (`RunOptions::terminate`; eine kleine Aufgabe auf der tokio-Laufzeit des Aufrufers beobachtet dafür das Token, solange der Lauf dauert), sodass der Abbruch nicht auf das Ende eines langen Laufs wartet. Ein Abbruch endet also spätestens nach dem laufenden Chunk, meist früher, mit `Error::Cancelled` und ohne Teilergebnis. Der nächste Aufruf gelingt.
- Wird die Future eines Aufrufs fallen gelassen, hört die Arbeit im Blocking-Thread ebenfalls nach dem laufenden Chunk auf.
- `embed_query` und `rerank` mit leerer oder nur aus Leerraum bestehender Anfrage (auch Zeilenumbrüche und U+3000): `Error::InvalidInput`. Ein Chunk mit leerem Text ergibt einen normierten Vektor bzw. einen Score, keinen Fehler. Leere Chunk-Liste: leere Liste.
- Fehler von ONNX Runtime oder Tokenizer während eines Aufrufs: `Error::Model` mit `id`. Die Meldungen enthalten keine Texte aus Anfrage oder Chunk (Test mit beschädigtem Testmodell und eindeutiger Zeichenfolge). Ein Vektor, der sich nicht normieren lässt, oder ein Logit, das keine Zahl ist, ist ebenfalls `Error::Model`.
- Keine Panik bei falscher Eingabe: NUL, einzelne kombinierende Zeichen, Emoji, Steuerzeichen der Schreibrichtung, Sondertoken als Text, 1 MB Text, 10.000 Chunks.

## Vektoren hängen an Datei und Präfix

Die Vektoren gelten nur für genau diese Graphdatei, diese Gewichte und dieses Eingabeformat: q8 mit `accuracy_level` 4 ist nicht bitgleich zu float32 (Kosinus 0,9989 bis 1,0), und andere Präfixe ergeben andere Vektoren. Ein Index muss mit derselben Datei und Formatzeile gebaut und abgefragt werden. `EmbeddingSpace` (`model_id`, `dimension`) erkennt einen Wechsel nur über eine neue `id` oder Dimension; **ein Tausch der Datei hinter einer bestehenden `id` oder eine geänderte Formatzeile bleibt dem Index verborgen**. Jede solche Änderung braucht deshalb eine neue `id` in `models.toml`.

## Laufzeit und Auslieferung (ADR 0164)

- `ort` `=2.0.0-rc.15` mit den Features von docling.rs (`std`, `download-binaries`, `tls-rustls`) bindet ONNX Runtime 1.31.0 **statisch** ein, wie gemessen. Der Bau von `ort-sys` lädt dafür einmal ein vorgebautes Paket von `cdn.pyke.io` in einen Cache im lokalen Anwendungsdatenordner (`ort.pyke.io`), geprüft per SHA-256 im Build-Skript; die Bibliothek hat rund 360 MB. Das ist der einzige Netzzugriff und betrifft nur den Bau; die CI braucht ihn. Zur Laufzeit öffnet das Paket keine Verbindung (C36).
- Für Windows x64 gibt es dort kein Paket nur für die CPU; der Bau nimmt das Paket mit DirectML. Die Programmdatei importiert deshalb zur Laufzeit Bibliotheken des Systems: siehe „Laufzeitbibliotheken“. Gerechnet wird nur auf der CPU; DirectML wird nicht benutzt.
- Ob die App auf `load-dynamic` umstellt, entscheidet Paket O (ADR 0164); für den Code dieses Pakets macht das keinen Unterschied.

## Abhängigkeiten

| Crate | Version | Zweck | Lizenz |
| --- | --- | --- | --- |
| `kb-core` | Workspace | Vertrag, Typen, Fehler | FSL-1.1-ALv2 (eigenes Crate) |
| `ort` | `=2.0.0-rc.15` | ONNX Runtime 1.31.0 (statisch), Sitzungen und Tensoren | MIT OR Apache-2.0 |
| `tokenizers` | `=0.23.2`, ohne Standard-Features, mit `fancy-regex` | `tokenizer.json` lesen, kodieren, Offsets; reines Rust, kein Oniguruma | Apache-2.0 |
| `tokio` | `=1.54.1`, Feature `rt` | `spawn_blocking` für Läufe und lange Zählungen | MIT |
| `futures` (nur Tests) | `=0.3.34` | Abläufe der Mock-Tests unter `futures::executor::block_on`, ohne tokio | MIT OR Apache-2.0 |
| `serde_json` (nur Tests) | `=1.0.154` | Testdaten des Embedding-Tests und Referenz-Ids lesen | MIT OR Apache-2.0 |
| `sha2` (nur Tests) | `=0.10.9` | SHA-256 der echten Modelldateien gegen `models.toml` | MIT OR Apache-2.0 |
| `tempfile` (nur Tests) | `=3.27.0` | eigene temporäre Ordner im Zielordner der Tests | MIT OR Apache-2.0 |

`kb-core` mit dem Feature `mock` steht nur unter `[dev-dependencies]` (Vergleich mit den Mocks, Testdaten). Neu in `Cargo.lock` durch `tokenizers` 0.23.2: `castaway` 0.2.4 (MIT), `compact_str` 0.9.1 (MIT), `daachorse` 3.0.3 (MIT OR Apache-2.0), `dary_heap` 0.3.9 (MIT OR Apache-2.0), `fancy-regex` 0.17.0 (MIT), `rayon-cond` 0.4.0 (Apache-2.0/MIT), `static_assertions` 1.1.0 (MIT OR Apache-2.0); `ort`, `tokio`, `futures`, `serde_json`, `sha2` und `tempfile` lagen schon in `Cargo.lock`. Neben `tokenizers` 0.23.2 bleibt `tokenizers` 0.20.4 aus docling.rs (Feature `onig`) im Baum; `cargo deny` meldet das nur als Warnung (`multiple-versions = "warn"`).

## Laufzeitbibliotheken (für Paket O)

Die Programmdatei lädt zur Laufzeit diese Bibliotheken des Systems (Importtabelle einer gebauten Programmdatei, siehe Bericht): `DirectML.dll`, `d3d12.dll`, `dxgi.dll` (über das DirectML-Paket von ONNX Runtime) und die Visual-C++-Laufzeit (`MSVCP140.dll`, `MSVCP140_1.dll`, `VCRUNTIME140.dll`, `VCRUNTIME140_1.dll`), dazu Bibliotheken von Windows selbst. Der Installer muss die Visual-C++-Laufzeit mitbringen oder voraussetzen. Die Lizenzbedingungen von `DirectML.dll` und der Visual-C++-Laufzeit für die Weitergabe sind offen (`docs/todo.md`, Paket O).

## Testmodelle (F-C2, C31)

Die CI hat keine Modelle. Unter `testdata/models/` liegen vier kleine, selbst erzeugte Modelle mit zusammen rund 215 KB, erzeugt mit `testdata/make_test_models.py` (Python 3.13, `onnx` 1.23.2, `numpy` 2.5.4, `tokenizers` 0.23.3, fester Zufallswert; Aufruf und Versionen im Kopf des Skripts). Die Graphen haben zufällige Gewichte und berechnen nichts Sinnvolles, nur eine feste Funktion ihrer Eingabe; Lizenz wie das Repo (FSL-1.1-ALv2), sie enthalten nichts aus fremden Modellen.

| Ordner | Nachbild von | Merkmale |
| --- | --- | --- |
| `tiny-embedding` | EmbeddingGemma 2 | Eingaben `input_ids`, `attention_mask`, `image_features`, `video_features`, `audio_features` `[n, 512]`; Ausgaben `last_hidden_state`, `sentence_embedding` mit 768 Werten (gepoolt und normiert im Graphen); Gewichte als externe Daten in `model.onnx_data` neben dem Graphen; Tokenizer BPE mit Byte-Fallback und den Sondertoken des Gemma-Tokenizers (`<pad>` 0, `<eos>` 1, `<bos>` 2, `<unk>` 3, `<mask>` 4), Vorlage `<bos> $A <eos>` |
| `tiny-embedding-broken` | – | derselbe Graph mit einer Token-Tabelle von 8 Zeilen: jeder Lauf scheitert in ONNX Runtime (Fehlertests) |
| `tiny-reranker` | bge-reranker-v2-m3 | Eingaben `input_ids`, `attention_mask`; Ausgabe `logits` `[batch, 1]`; die Zwischenwerte laufen durch `DynamicQuantizeLinear`, dessen Maßstab über den ganzen Stapel gilt, sodass der Score wie bei der echten Datei vom Stapel abhängt; Sondertoken von XLM-RoBERTa (`<s>` 0, `<pad>` 1, `</s>` 2, `<unk>` 3), Paar `<s> A </s></s> B </s>` |
| `tiny-reranker-bert` | ein Reranker mit anderen Merkmalen (C41) | Padding-Id 0, Eingabe `token_type_ids`, Ausgabe `logits` `[batch]`, Sondertoken `[PAD]` 0, `[UNK]` 1, `[CLS]` 2, `[SEP]` 3, Paar `[CLS] A [SEP] B [SEP]` |

Dazu `testdata/make_reference_ids.py` und `testdata/gte-pairs.json`: Token-Ids, die Python `tokenizers` 0.23.3 mit abgeschalteter Kürzung und Auffüllung aus dem `tokenizer.json` von `gte-multilingual-reranker-base` erzeugt hat (C41), und die Token-Zahlen der fünf festen deutschen Texte für C19.

Ohne Modellordner laufen in der CI alle Tests außer denen in `tests/real_models.rs`: C05, C07 bis C09, C11 bis C16, C18 bis C29, C35 und C41 mit den Testmodellen. Die Schreibweisen des Modellordners prüft unter Windows `the_folder_may_be_given_in_any_absolute_form` (C07), unter macOS `the_folder_may_be_given_in_the_spellings_of_macos` (C07-mac: `/`, Leerzeichen, abschließendes `/` und `//`, `.` und `..`, Umlaut in NFD; `\\?\` und Laufwerksbuchstabe sind dort relativ und `InvalidInput`).

## Modellordner für Tests mit echten Modellen (C32)

Die Tests in `tests/real_models.rs` lesen den Ordner aus der Umgebungsvariable **`RAGOXIDE_TEST_APP_MODELS_DIR`**. Aufbau wie der Modellordner der App, `<id>/<path>`, mit den Dateien von `embeddinggemma-2`, `bge-reranker-v2-m3` und `gte-multilingual-reranker-base` aus `models.toml`. Bis zum Release `models-1` richtet ihn der Projektmanager aus der Arbeitsablage des Embedding-Tests und der Reranker-Recherche ein; vor der Abnahme entsteht er einmal durch einen echten Download (C40).

- Vor der ersten Nutzung prüfen die Tests die SHA-256 aller Dateien der drei Modelle gegen `models.toml`. Eine falsche oder fehlende Datei lässt jeden Test mit klarer Meldung scheitern statt ihn zu überspringen.
- Fehlt der Ordner von `gte-multilingual-reranker-base` ganz, melden die Tests diesen Teil von C41 als „nicht testbar“ und prüfen den Rest; liegt er da, gelten seine Prüfsummen wie bei den anderen.
- Ist die Variable nicht gesetzt, meldet jeder dieser Tests auf der Standardfehlerausgabe „übersprungen: … braucht die Variable RAGOXIDE_TEST_APP_MODELS_DIR“ und besteht. Ist sie gesetzt, laufen alle. Die Tests teilen sich einen Embedder und zwei Reranker mit 8 Threads und laufen nacheinander, damit sich ihre Zeitmessungen nicht stören; die Messwerte schreiben sie ebenfalls auf die Standardfehlerausgabe.
- Aufruf: `RAGOXIDE_TEST_APP_MODELS_DIR=<Ordner> cargo test -p kb-models`. Im Debug-Bau dauern die Tests mit echten Modellen rund 16 Minuten (Embedding aller 357 Passagen, 3 × 52 Reranking-Läufe mit je 20 Chunks, dazu die SHA-256 von rund 1,3 GB Modelldateien).
- Die Variable `RAGOXIDE_TEST_MODELS_DIR` mit dem flachen Aufbau von `models-v1` gehört zu Paket A und wird hier nicht benutzt.

## Ohne Netz (F-C8, C36)

Telemetrie von ONNX Runtime ist aus, das Paket lädt nichts herunter und öffnet zur Laufzeit keine Verbindung. Tests legen ihre Ordner in eigenen temporären Ordnern unter dem Zielordner der Tests an (`CARGO_TARGET_TMPDIR`), die beim Verlassen und nach einem Panic entfernt werden; in den Temp-Ordner des Systems schreiben sie nichts. Messung im Bericht.

## Abweichungen vom Mock (C29)

`tests/mock_comparison.rs` führt die Abläufe der Mock-Tests aus `kb-core/tests/mocks.rs` (`:452`, `:476`, `:762`, `:1077`, `:1825`) einmal mit den Mocks und einmal mit diesem Paket aus und vergleicht Längen, Reihenfolgen, Normierung, Wertebereich, Fehlerkategorien, Unabhängigkeit vom Aufruf und Einfluss der Überschrift. Abweichungen vom Mock:

1. **Anfrage und Dokument werden verschieden eingebettet** (Präfixe); der `MockEmbedder` bettet beide gleich ein.
2. **Gezählt werden Token des Tokenizers**, nicht Wörter wie beim `MockTokenCounter` (`| Gerät | Prüfdatum |`: Mock 5).
3. **Kürzungen** nach F-C4 (Anfrage 128, Überschrift 64, Paar 512, nur der Text am Ende) und F-C5 (2.048 Token, erst der Titel auf 128, dann der Text); die Mocks kürzen nicht.
4. **Titel:** Der Embedder nimmt den Überschriftenpfad als Titel (`title: … | text: …`); der `MockEmbedder` sieht nur `Chunk::text`.
5. **Überschrift im Reranker:** mit ` / ` verbunden und mit `\n` vor dem Text; der `MockReranker` verbindet die Teile mit einem Leerzeichen. Der Einfluss der Überschrift ist beim echten Modell semantisch (C24), beim Mock der Anteil gefundener Wörter.
6. **Text ohne Wörter:** Der Mock gibt einen festen Einheitsvektor, dieses Paket den Vektor des Modells für den Text mit Präfix; beide sind normiert.
7. **`space().model_id`** ist die `id` des Eintrags statt `mock-embedding`; `dimension` kommt aus dem Eintrag.
8. **`embed_query` und Abbruch:** gleich wie beim Mock: `embed_query` hat kein Token; `embed_documents` und `rerank` prüfen das Token zuerst.
9. **Fehler der Modelle:** Das Paket kann `Error::Model` liefern (fehlende Dateien beim Erzeugen, ONNX Runtime im Aufruf); die Mocks scheitern nie.
10. **Laufzeit:** Die Methoden rechnen in einem Blocking-Thread der tokio-Laufzeit des Aufrufers. Ohne tokio-Laufzeit (etwa unter `futures::executor::block_on` wie in den Mock-Tests) rechnen sie ohne Panik im aufrufenden Thread und blockieren dann diesen Executor; die Mocks rechnen immer im aufrufenden Thread.

## Güte mit den echten Modellen (C17, C24, C41)

Gemessen am 2026-11-27 mit `tests/real_models.rs` (8 Threads) auf den 357 Passagen und 52 Fragen aus `kb-index/testdata/embedding-test/`.

| Messung | Ergebnis | Embedding-Test (`docs/analyse/embedding-test.md`) |
| --- | --- | --- |
| Kosinus zu den gespeicherten Vektoren, Passagen (über `embed_documents`) | mindestens 0,99967 | – |
| Kosinus zu den gespeicherten Vektoren, Fragen (über `embed_query`) | mindestens 1,000000 | – |
| Vektorsuche über die eigenen Passagenvektoren: Top-1 / Top-5 | 37 / 50 von 52 | 38 / 50 |
| bge-reranker-v2-m3, erste 20 der eigenen Vektorsuche, mit Überschrift: Top-1 | 45 von 52 | 45 |
| dasselbe ohne Überschrift: Top-1 | 40 von 52 | 39 |
| gte-multilingual-reranker-base, mit Überschrift: Top-1 | 41 von 52 | 41 (Python, Reranker-Recherche) |
| Score der richtigen Stelle unter den ersten 20, bge mit Überschrift (53 Stellen) | Median 0,817; Q1 0,255; Q3 0,975; min 0,003; max 0,998 | Median 0,82 |
| dasselbe ohne Überschrift | Median 0,772; Q1 0,210; Q3 0,967 | – |
| dasselbe, gte mit Überschrift | Median 0,585; Q1 0,499; Q3 0,668; min 0,280; max 0,870 | Median 0,58 |

**Abweichung Top-1 37 statt 38:** Die gespeicherten Passagenvektoren entstanden im Embedding-Test mit Stapel 8 (Skript `run_embed_all.sh` der Arbeitsablage: `batch=8`), das Paket rechnet mit Stapel 1. q8 mit `accuracy_level` 4 ist nicht stapelfest (Stapel 1 gegen 8 bis Kosinus 0,9993, `embedding-test.md`, „INT8“); deshalb liegen die Passagen bei Kosinus 0,99967 statt 1, die einzeln gerechneten Fragen dagegen bitgleich. Diese kleine Verschiebung kippt eine knappe Frage von Platz 1 auf Platz 2; eine Frage entspricht 1,9 Prozentpunkten und liegt in der Streuung, die der Embedding-Test selbst nennt. Top-5 ist gleich.

## Messprotokoll (C30)

Messprogramm: `examples/measure.rs`, wiederholbar mit

```text
RAGOXIDE_TEST_APP_MODELS_DIR=<Ordner> cargo run --release -p kb-models --example measure-models -- <embedder|reranker|fallback|both> <4|8>
```

Jede Variante läuft in einem eigenen Prozess (Speicher je Prozess). Das Programm nennt Datum, Prozessor, Maschine, freien Speicher, die CPU-Last über 5 s vor der Messung und als Fremdlast andere Modellserver (`llama-server`, Ollama) mit ihrem residenten Speicher, dazu den Speicher des eigenen Prozesses: unter Windows den privaten Speicher (PowerShell), unter macOS `phys_footprint` mit Spitze (`footprint`, ohne Administratorrechte). Ohne die Variable, mit unbekannter Variante oder ohne den Ordner eines nötigen Modells endet es mit Code 2 und nennt, was fehlt. (Die Messung bis zum Datum unten nannte die Last noch als fünf Einzelproben.)

macOS (zsh, Referenzgerät, C28-mac und C30 auf dem M6):

```zsh
export RAGOXIDE_TEST_APP_MODELS_DIR=<Ordner>/app-models
cargo build --release --locked -p kb-models --example measure-models
for t in 8 4; do for v in embedder reranker fallback both; do target/release/examples/measure-models $v $t; done; done | tee messung-c30-mac.txt
cargo test --release --locked -p kb-models --test real_models c28 -- --nocapture
```

Der Test zu C28 misst die Fremdlast unter macOS mit `top` (drei Proben zu einer Sekunde) und prüft die Grenze von 0,5 s nur unter 20 % (ADR 0186). Chunks: 32 bzw. 20 Chunks zu genau 400 Token des Embedding-Modells aus den deutschen Passagen; Fragen: die 52 Testfragen.

- Prozessor: Intel Core Ultra 7 155H (16 Kerne, 22 logische CPUs), 31,6 GB, Windows 11 Pro 10.0.26200, Release-Bau.
- Datum: 2026-11-27, 10:17 bis 10:26 Uhr.
- **Fremdlast vor den Reihen: 5 bis 65 % CPU** (je Reihe fünf Proben, etwa 58/59/53/34/51 vor „embedder 8“; keine fremden Bauprozesse außer einem `cargo` vor einer Wiederholung). Die Messwerte sind deshalb gestört (Absatz „Abweichungen“ unten).

| Messung | 8 Threads | 4 Threads | Embedding-Test (8 / 4 Threads) |
| --- | --- | --- | --- |
| Laden EmbeddingGemma 2: Tokenizer / Sitzung | 1,16 bis 1,31 s / 0,75 bis 2,22 s | 1,00 bis 1,10 s / 0,60 bis 0,68 s | 1,2 s / 0,4 s |
| Laden bge-reranker-v2-m3: Tokenizer / Sitzung | 0,79 bis 1,08 s / 0,43 bis 0,96 s | 0,71 bis 0,82 s / 0,77 bis 0,90 s | 0,9 s / – |
| Laden gte-multilingual-reranker-base: Tokenizer / Sitzung | 0,80 s / 0,61 s | 0,73 s / 0,44 s | – |
| `embed_query`, Median über 52 Fragen | 31,5 bis 47,0 ms | 36,3 bis 42,4 ms | 25 / 29 ms |
| `embed_documents`, Chunks zu 400 Token | 2,13 bis 2,28 Chunks/s | 1,37 bis 1,53 Chunks/s | 3,23 / 2,28 Chunks/s |
| eine Eingabe mit 2.048 Token (C18) | 3,59 bis 3,90 s | 5,33 bis 5,58 s | – |
| `rerank` bge, 5 / 10 / 20 Chunks | 1,33 bis 1,54 / 2,90 bis 3,28 / 6,23 bis 6,77 s | 2,04 bis 2,23 / 4,48 bis 4,88 / 9,50 bis 9,78 s | Stapel 1: – / 2,19 / 4,66 s bzw. – / 3,00 / 5,76 s |
| `rerank` gte, 5 / 10 / 20 Chunks | 0,61 / 1,37 / 2,77 s | 0,97 / 1,91 / 3,98 s | 20: 2,87 s (Python, ADR 0183) |

Privater Speicher (gleich bei 4 und 8 Threads):

| Prozess | nach dem Laden | nach Last mit Chunks zu 400 Token | nach einer Eingabe mit 2.048 Token | Embedding-Test (geladen / nach Last) |
| --- | --- | --- | --- | --- |
| Embedder | 0,34 GB | 0,48 GB | 1,45 bis 1,46 GB | 0,27 / 0,55 GB |
| Reranker bge (mit dem Zähl-Tokenizer des Messprogramms) | 0,93 GB | 1,07 GB (nach 20 Chunks) | – | 0,86 / 1,00 GB |
| Reranker gte (ebenso) | 0,71 GB | 0,84 GB | – | – |
| Embedder und Reranker bge zusammen | 1,18 GB | – | 2,30 GB; 2,43 GB nach dem Reranking | 1,11 / 1,39 GB |

Aus dem Schlusslauf der Tests mit echten Modellen (Debug-Bau, 8 Threads, 11:05 bis 11:20 Uhr, Last vorher 4 bis 25 %, währenddessen liefen Tests von Paket F): `embed_query` während eines laufenden `embed_documents` mit 50 Chunks 69 bis 313 ms (C28); `rerank` mit 20 Chunks allein 5,85 s, während `embed_documents` 8,45 s; Abbruch während `embed_documents` nach 2 ms (C16), während `rerank` nach 8 ms (bge) bzw. 3 ms (gte, C26), weil der laufende Lauf in ONNX Runtime gestoppt wird; Ladezeiten im Test 3,0 bis 5,7 s (Embedder), 2,3 bis 4,3 s (bge), 1,8 bis 3,7 s (gte). **Unter starker Fremdlast** (37 bis 76 % CPU) lag `embed_query` während `embed_documents` in zwei früheren Läufen bei höchstens 742 bzw. 500 ms und damit über 0,5 s: Die Anfrage wartet auf den laufenden Chunk, und der dauert unter Last 0,6 bis 1,1 s statt 0,3 s. Nach ADR 0186 gilt die Grenze von 0,5 s deshalb nur ohne Fremdlast: Der Test misst die CPU-Last vorher und prüft die 0,5 s nur unter 20 %; sonst gibt er den Wert mit der Last aus. Die Reihenfolge (höchstens der laufende Chunk vor der Anfrage) prüft er immer.

**Abweichungen über 25 % zum Embedding-Test und ihre Ursache:** `embed_query` (+30 bis +90 %), `embed_documents` (−30 bis −40 %) und `rerank` (+25 bis +65 %) sind langsamer. Ursache ist die Fremdlast von 30 bis 60 % CPU: Das Messprogramm des Embedding-Tests selbst (`bench-ingest`, dieselbe Datei, 8 Threads, Stapel 1) schaffte unmittelbar danach unter derselben Last 2,37 statt 3,23 Chunks/s, also etwa so viel wie dieses Paket (2,13 bis 2,28). Der Embedder hat nach dem Laden 0,34 statt 0,27 GB (+26 %); nach Last mit Chunks zu 400 Token liegt er mit 0,48 GB im Bereich der Messung. **Neu:** Eine einzige Eingabe mit 2.048 Token (die Grenze aus F-C5) ließ die Arena von ONNX Runtime auf 1,45 GB wachsen, und sie gab den Speicher danach nicht zurück; zusammen mit dem Reranker waren es dann 2,43 statt 1,49 GB. Seit der Nachmessung unten läuft der Embedder ohne Arena und bleibt bei 0,35 GB.

Für diese Werte gibt es in Phase 1 keinen Zielwert (ADR 0017, ADR 0078); eine ruhige Wiederholung und die Messung auf dem Referenzgerät stehen aus.

### Nachmessung: Speicher-Arena an und aus (Release-Bau, 2026-11-27)

Die Werte oben (10:17 bis 10:26 Uhr) entstanden mit Arena bei beiden Modellen. Nachmessung 14:51 bis 15:03 Uhr, 8 Threads, je Variante abwechselnd Arena an und aus in eigenen Prozessen; Fremdlast vor jeder Reihe (fünf Proben) in Klammern.

| Messung | Arena an | Arena aus |
| --- | --- | --- |
| Embedder: privat nach Laden / nach Chunks zu 400 Token / nach 2.048 Token | 0,34 / 0,48 / 1,45 bis 1,46 GB | 0,34 / 0,34 / 0,35 GB |
| Embedder: `embed_documents` (Runde 1, Runde 2, Prozess mit beiden Modellen) | 1,40 (2–43 %), 1,76 (16–62 %), 1,90 (5–34 %) Chunks/s | 1,54 (2–49 %), 1,67 (4–32 %), 1,65 (4–24 %) Chunks/s |
| Embedder: `embed_query` Median | 48,2 / 42,1 / 38,6 ms | 47,8 / 39,6 / 37,2 ms |
| Embedder: Eingabe mit 2.048 Token | 4,08 / 4,34 / 4,06 s | 5,17 / 4,55 / 4,92 s (unter wechselnder Fremdlast; die abwechselnde Messung der unabhängigen Prüfung unten zeigt keinen Unterschied) |
| Reranker bge: privat nach Laden / nach 20 Chunks | 0,93 / 1,07 GB | 0,93 / 0,93 GB |
| Reranker bge: `rerank` mit 20 Chunks (Runde 1, Runde 2, Prozess mit beiden) | 7,40 (0–20 %), 8,29 (11–46 %), 7,13 s (5–34 %) | 10,34 (0–3 %), 9,58 (27–62 %), 10,28 s (4–24 %) |
| beide Modelle in einem Prozess: privat nach Laden / nach Last | 1,18 / 2,43 GB | 1,18 / 1,20 GB |

Bewertung: Beim Embedder liegen `embed_documents` (Mittel 1,69 gegen 1,62 Chunks/s, −4 %) und `embed_query` (−3 %) innerhalb der Streuung. Für die Eingabe mit 2.048 Token zeigte diese Reihe unter wechselnder Fremdlast einen Nachteil ohne Arena; die unabhängige Prüfung hat das im Release-Bau viermal abwechselnd nachgemessen: im Mittel 3.525 ms ohne und 3.650 ms mit Arena (Streuung 3.200 bis 4.090 ms), also kein Unterschied; `embed_documents` und `embed_query` ebenfalls gleich; privat nach 2.048 Token 0,35 statt 1,46 GB. Beim Reranker kostet das Abschalten 16 bis 44 %, auch in der Reihe mit fast keiner Fremdlast (0 bis 3 %). Übernommen ist deshalb: Embedder ohne Arena, Reranker mit Arena.

Endstand (Embedder ohne, Reranker mit Arena), 15:01 bis 15:03 Uhr, Fremdlast 0 bis 14 %: beide Modelle in einem Prozess privat 1,18 GB nach dem Laden, 1,20 GB nach Chunks und nach einer Eingabe mit 2.048 Token, 1,34 GB nach dem Reranking (vorher 2,43 GB); `embed_query` 39,4 ms, `embed_documents` 1,71 Chunks/s, Eingabe mit 2.048 Token 4,55 s, `rerank` bge 5 / 10 / 20 Chunks 2,53 / 5,12 / 9,03 s; gte allein 0,87 / 1,71 / 3,52 s bei 0,71 / 0,84 GB. Die Rerank-Zeiten streuen in dieser Sitzung stark (20 Chunks mit Arena 7,1 bis 9,0 s); eine ruhige Messung steht weiter aus.

## Bekannte Grenzen

- **Eine ONNX-Runtime-Umgebung je Prozess (Punkt für Paket O):** `ort` 2.0.0-rc.15 erlaubt nur eine Umgebung je Prozess und bietet keine öffentliche Funktion, eine schon vorhandene zu holen. kb-models und docling.rs (`docling_onnx::environment()`) bauen jeweils ihre eigene. Laufen beide im selben Prozess, scheitert das zweite, **egal in welcher Reihenfolge**: kb-models zuerst, dann meldet docling-onnx „only one environment is allowed per process“; docling zuerst, dann scheitert das Erzeugen hier mit `Error::Model` („ONNX Runtime environment: only one environment is allowed per process“). Heute tritt das nicht auf, weil Paket A jede Umwandlung mit docling im Arbeitsprozess `kb-parse-worker` macht (ADR 0134). Ruft jemand docling-ML im App-Prozess auf, braucht es eine gemeinsame Umgebung (etwa eine Funktion, die beide nutzen), was den Vertrag oder die Abhängigkeiten ändert.
- **Sitzungen werden nacheinander erzeugt:** Erzeugt ONNX Runtime 1.31 (`ort` 2.0.0-rc.15, `commit_from_file`) zwei Sitzungen mit externen Gewichten (`model.onnx_data`) gleichzeitig im selben Prozess, löst es die Gewichte des einen Ladevorgangs gegen den Ordner des anderen auf. Das Laden scheitert dann zufällig mit `Error::Model`, etwa „Opened external data file escapes model directory. Opened path: `…/m/model.onnx_data` allowed directory: `…/mooo…`“ oder mit einem mitten im Namen abgeschnittenen Pfad (`…/tiny-em/model.onnx_data`). Deshalb hält `load_session` beim Erzeugen der Sitzung eine prozessweite Sperre; `tests/parallel_load.rs` zeigt den Fehler ohne Sperre (8 Ladevorgänge zugleich, 25 Runden: 9 von 40 Läufen rot) und dass er mit Sperre ausbleibt (0 von 40). Folge: Laden Embedder und Reranker gleichzeitig, wartet die zweite Sitzung auf die erste (echte Modelle: höchstens deren Sitzungszeit, 0,4 bis 2,2 s laut Messprotokoll); Tokenizer laden weiter parallel. Die Sperre gilt nur für kb-models: docling.rs erzeugt seine Sitzungen auf der CPU ohne Sperre, heute aber im Arbeitsprozess `kb-parse-worker` (ADR 0134), nicht im Prozess der App.
- **Speicher im Leerlauf:** Embedder und Reranker belegen zusammen nach dem Laden 1,18 GB und nach Last 1,34 GB (Endstand). Ob der Reranker im Leerlauf entladen wird, entscheidet Phase 2.
- **Zielwert von C28 nur ohne Fremdlast** (ADR 0186): Unter Fremdlast wartet eine Anfrage länger als 0,5 s, weil der laufende Chunk länger dauert.
- **Ausgaben von ONNX Runtime:** Fehler beim Rechnen schreibt ONNX Runtime zusätzlich zur Fehlermeldung auf die Standardfehlerausgabe. Ob die App das abschaltet oder in ihr Protokoll leitet, entscheidet Paket O.
