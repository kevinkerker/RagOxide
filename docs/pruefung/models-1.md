---
feature: models-1
datum: 2026-12-26
commit: models-1-release @ 8da488c (Diff main...models-1-release), Assets ~/ragoxide-mess/release-models-1
spec: ADR 0077, 0079, 0090, 0162, 0263, 0318
ergebnis: PASS, freigabefähig als Entwurf (erster Durchgang 2026-12-26; manifest.rs nur statisch beurteilt, Ausführung steht aus; Draft-Befehl NICHT TESTBAR)
---

# Prüfbericht Release `models-1` (Vorbereitung)

- Datum: 2026-12-26
- Gegenstand: Branch `models-1-release`, Commit `8da488c` (`models.toml`, `kb-core/tests/manifest.rs`, `docs/todo.md`), Asset-Ordner `~/ragoxide-mess/release-models-1` (nur gelesen)
- Rahmen: Während der Referenzmessung B17 nichts Rechenintensives. Kein `cargo build/test`, kein pnpm. Geprüft wurde nur durch Lesen, mit `shasum`, TOML-Parsing (`uv run --with tomli`), `onnx.load` ohne externe Daten bei den drei kleinen Graphen, GitHub- und HF-API sowie kleinen Textdownloads.
- Prüfer: unabhängig (ADR 0011), hat nichts gebaut und nichts korrigiert.

## Ergebnis je Punkt

| # | Punkt | Ergebnis |
|---|---|---|
| 1 | Assets, Prüfsummen, Größen, Namen, Pfade | **PASS** |
| 2 | Herkunft der Parser-Modelle gegen docling.rs `models-v1` | **PASS** |
| 3 | Lizenzen und NOTICE | **PASS** (mit Hinweis H1) |
| 4 | `models.toml`: Einträge, Kommentare, offene Einträge, Befund Qwen-Pfad | **PASS**. Der Befund zum Qwen-Pfad stimmt, der Fehler ist echt, liegt aber außerhalb von `models-1` (H3). |
| 5 | `manifest.rs`, andere Tests | **PASS** (statisch, **Ausführung steht aus**) |
| 6 | `RELEASE_NOTES.md` / Draft-Befehl | Release-Text **PASS**, Draft-Befehl **NICHT TESTBAR** |

**Gesamturteil: freigabefähig als Entwurf: ja.** Kein Blocker. Was vor dem Veröffentlichen zu entscheiden ist, steht in H1 und H5, denn ein veröffentlichtes Release ändert sich nicht mehr (ADR 0090).

## 1. Assets: PASS

- `shasum -a 256 -c SHA256SUMS` im Asset-Ordner: alle 14 Zeilen `OK` (11 Modell-Assets, `LICENSE`, `LICENSE-CDLA-Permissive-2.0.txt`, `NOTICE`).
- `models.toml` mit tomli gelesen: Es gibt genau 11 Dateien mit `github_release` aus `kevinkerker/RagOxide`. Bei jeder stimmt `size_bytes` mit der Dateigröße des Assets überein und `sha256` mit `SHA256SUMS`. Ihre Asset-Namen sind eindeutig (0 Duplikate) und ohne `/`. In `SHA256SUMS` stehen außer diesen 11 nur die drei Textdateien.
- Die Namen bestehen `is_name` in `kb-core/src/config.rs:723`, also höchstens 100 Zeichen, kein `..`, kein reservierter Stamm und keine verbotenen Zeichen. Das gilt auch für den Tag `models-1`.
- Externe Daten, mit `onnx.load(load_external_data=False)` gelesen:
  - `tableformer-bbox.onnx` verweist auf `{'bbox.onnx.data'}`.
  - `tableformer-decoder_kv_layers.onnx` verweist auf `{'decoder_kv.onnx.data'}`.
  - `model_q8_acc4.onnx` verweist auf `{'model_quantized.onnx_data'}`.
  - `tableformer-encoder.onnx`, `layout_heron_int8.onnx`, `ocr_det.onnx`, `ocr_rec_v6.onnx` und `model_int8.onnx` enthalten keinen `.onnx.data`-Verweis (grep).

  Die Pfade in `models.toml` (`tableformer/bbox.onnx` neben `tableformer/bbox.onnx.data` usw., `onnx/model_q8_acc4.onnx` neben `onnx/model_quantized.onnx_data`) legen die Dateien so ab, wie die Graphen es verlangen.
- Code-Pfad:
  - `kb-parse/src/parser.rs:161` (`model_files`) erwartet `<model_dir>/<id>/<path>`.
  - `stage()` (`parser.rs:373`) verlinkt nach `<call>/models/<path>` und setzt `DOCLING_RS_MODELS_DIR`.
  - docling.rs (Fork `f5934c7`, `docling-core/src/assets.rs:20`) löst `.models/<x>` zu `$DOCLING_RS_MODELS_DIR/<x>` auf. Gesucht werden `.models/layout_heron_int8.onnx`, `.models/tableformer/{encoder,decoder_kv_layers,bbox}.onnx` (`docling-pdf/src/tableformer.rs:53`), `.models/ocr_det.onnx` und `.models/ocr_rec_v6.onnx` mit `ocr_rec_v6_dict.txt` (`docling-pdf/src/ocr.rs:335`).

  Das passt zu den `path`-Werten. `decoder_kv_layers.onnx` steht in der Decoder-Kette vor `decoder_kv.onnx`. Dass `decoder_kv.onnx` (350 KB, in `models-v1` vorhanden) im Release fehlt, ist deshalb kein Fehler.

## 2. Herkunft der Parser-Modelle: PASS

Mit `gh api repos/docling-project/docling.rs/releases/tags/models-v1` geprüft. Bei allen 9 Parser-Assets stimmen Größe und `digest` (`sha256:…`) mit den Werten im Asset-Ordner und in `models.toml` überein: `layout_heron_int8.onnx`, `encoder.onnx`, `decoder_kv_layers.onnx`, `decoder_kv.onnx.data`, `bbox.onnx`, `bbox.onnx.data`, `ocr_det.onnx`, `ocr_rec_v6.onnx` und `ocr_rec_v6_dict.txt`; die TableFormer-Dateien tragen im eigenen Release das Präfix `tableformer-`. Die Assets stammen vom 2026-11-01. Zusätzlich habe ich `SHA256SUMS` von `models-v1` geladen und Zeile für Zeile verglichen: alle 9 sowie `LICENSE-CDLA-Permissive-2.0.txt` sind `OK`.

Die Hashes der Begleitdateien in NOTICE (`MODELS_NOTICE.md` `2b334a85…`, `models.json` `dd0cf4f1…`, `export_record.json` `903740ec…`) stimmen mit den Digests von GitHub und den lokal berechneten Werten überein. Revisionen und Upstream-Pfade in NOTICE entsprechen `models.json`:

- heron `8f39ad3c…`
- docling-models `21993208…` (`model_artifacts/tableformer/accurate`)
- RapidOCR `v3.9.2` mit `PP-OCRv6_det_small.onnx`, `PP-OCRv6_rec_small.onnx` und `ppocrv6_dict.txt`

## 3. Lizenzen und NOTICE: PASS (Hinweis H1)

- `LICENSE` (11.358 Byte, `cfc7749b…`) ist byte-gleich mit `https://www.apache.org/licenses/LICENSE-2.0.txt`, so wie es NOTICE angibt.
- `LICENSE-CDLA-Permissive-2.0.txt` (2.354 Byte, `4531a67d…`) ist byte-gleich mit SPDX license-list-data `v3.29.0` und `main` (`text/CDLA-Permissive-2.0.txt`) und mit dem Asset von docling.rs.
- NOTICE nennt alle 11 Assets mit Herkunft, Revision, Lizenz und Änderung. Die beiden eigenen Dateien sind als geändert gekennzeichnet (Apache-2.0 §4 b). Dazu kommt die Tabelle Asset → Pfad. Stichproben gegen Upstream:
  - Embedding-Graph: `onnx/model_quantized.onnx` @ `daa72c51…` hat laut HF-API die SHA-256 `d06edd60…`, die Gewichte haben `278a7ff1…` und 313.724.928 Byte. Das Original (495 KB) habe ich geladen und mit `model_q8_acc4.onnx` verglichen: Beide Graphen haben 1.068 Knoten, 146 `MatMulNBits` (Original ohne `accuracy_level`, neu überall `4`). Ohne dieses Attribut sind die Graphen byte-gleich serialisiert, Opset, IR und Producer sind gleich. Die Änderungsangabe in NOTICE stimmt.
  - Reranker: `BAAI/bge-reranker-v2-m3` @ `953dc6f6…`, `model.safetensors` hat laut HF-API `d9e3e081…`, wie in NOTICE. Den Export selbst habe ich nicht nachvollzogen (ADR 0318).
- Lizenzbedarf laut `models.toml` ist durch die beiden Texte gedeckt:
  - Apache-2.0: Embedding, Reranker, Layout, PP-OCR
  - CDLA-Permissive-2.0 AND Apache-2.0: TableFormer
- Kein Upstream-Repo hat eine NOTICE-Datei, die nach Apache §4 d weiterzugeben wäre. Geprüft per HF-API an den gepinnten Revisionen von embeddinggemma-2-ONNX, google/embeddinggemma-2, bge-reranker-v2-m3, docling-layout-heron und docling-models; PaddleOCR und RapidOCR haben auf GitHub nur `LICENSE`.
- Gemma: `google/embeddinggemma-2` und die ONNX-Fassung sind `license: apache-2.0` und nicht gesperrt. Der Link „License“ auf der Karte zeigt auf `gemma_4_license` (Apache 2.0). Gemma Terms of Use gelten also nicht, ein eigener Lizenztext ist nicht nötig. Die Karte sagt aber „Deployments must adhere to the Gemma Prohibited Use Policy“ (Zeile 284 bzw. 421 der README). NOTICE verweist dafür nur allgemein auf die Modellkarten → H1.

## 4. `models.toml`: PASS

- Alle 11 Dateien des Release haben `tag = "models-1"`. Keine trägt mehr `OPEN` oder `UNVERIFIED`. Die Einträge zu Tag, sha256 und Größe sind ersetzt.
- Die Kopfkommentare passen. Die Quellen der Lizenzangaben der Parser-Modelle (MODELS_NOTICE.md und models.json) stimmen, der Satz „not checked against the model cards of their makers“ ist ehrlich. Der Abschnittskopf „parser“ erklärt Präfix und Ordner richtig.
- Noch offene Einträge, alle als Ausweich-Embedding außerhalb der Grundausstattung:
  - `qwen3-embedding-0.6b`: `model_quantized.onnx` (revision OPEN, sha256 UNVERIFIED, Größe UNVERIFIED gerundet) und `tokenizer.json` (revision OPEN, sha256 UNVERIFIED, Größe OPEN)
  - `bge-m3`: `onnx/model.onnx`, `onnx/model.onnx_data` und `tokenizer.json`, je revision OPEN und sha256 UNVERIFIED, Größen OPEN bzw. UNVERIFIED gerundet

  Daneben gibt es inhaltliche OPEN-Kommentare zu Sampling-Werten der Antwortmodelle (`min_p` u. a.), die mit dem Release nichts zu tun haben.
- Befund des Bauers zum Qwen-Pfad: **Er stimmt, der Fehler ist echt.** Laut HF-API (`/api/models/Qdrant/Qwen3-Embedding-0.6B-onnx`, sha `af95f2c4…`) liegt die Datei unter `onnx/model_quantized.onnx`, eine Datei `model_quantized.onnx` im Wurzelverzeichnis gibt es nicht. Bei Hugging Face ist `path` zugleich der Repo-Pfad (`FileSource::url`), der Download würde also mit 404 scheitern. Heute wirkt sich das nicht aus, weil die Revision offen ist und es deshalb keine Adresse gibt. Der Fehler stand schon auf `main` und gehört nicht zu `models-1` → H3.

## 5. `manifest.rs`: PASS (statisch, Ausführung steht aus)

Die drei Änderungen folgen nur aus den Werten:

- `the_answer_models_are_pinned_from_the_measurement`: `entry("pp-ocrv6-rec").files[0]` ist `ocr_rec_v6.onnx`. Erwartet wird `https://github.com/kevinkerker/RagOxide/releases/download/models-1/ocr_rec_v6.onnx`, und genau das liefert `FileSource::url` (`config.rs:612`) mit repo, tag und asset aus `models.toml`.
- `each_file_has_one_source_with_a_unique_address`: Die URL von `onnx/model_q8_acc4.onnx` passt.
- `every_pinned_file_keeps_its_measured_values`: Die Quellstrings `gh:kevinkerker/RagOxide@models-1/<asset>` passen zum Format der Testfunktion. Der Test filtert nach den Ids in `PINNED`, die Parser-Ids kommen dort nicht vor, also bleiben die 16 Zeilen unverändert gültig.

Die Validierung besteht nach dem Lesen: Tag und Assets sind gültige Namen, sha256 hat 64 Kleinbuchstaben-Hex-Zeichen, die Adressen sind eindeutig, keine Datei liegt als Ordner unter einer anderen. Voraussichtlich grün; **die Ausführung steht aus**.

Andere Tests, die `models.toml` einlesen (`grep` nach `OPEN|models-1|UNVERIFIED` und nach `include_str!(…models.toml)`):

- `kb-hub/tests/provide.rs:491`, `the_real_manifest_ends_at_its_first_open_file_without_a_request` (D16): In der Grundausstattung bleibt keine offene Datei. Der Test endet deshalb über seinen vorgesehenen Zweig mit `notice("skipped …")` und `return`. Er bricht nicht, prüft aber nichts mehr → H4.
- `kb-hub/tests/real.rs:237` (`expected = !present || sha256.is_none()`): Mit gesetzter sha256 wird eine vorhandene Parser-Datei im gemeinsamen Ordner nur noch gemeldet, wenn ihre Bytes abweichen. Eine Kopie von `models-v1` ist byte-gleich, eine fehlende Datei bleibt gemeldet. Kein Bruch.
- `app/tests/backend.rs:375` und `:812`, `kb-core/tests/serde_roundtrip.rs`, `kb-core/tests/mocks.rs`, `kb-models/tests/common`, `kb-parse/tests/common`: Diese Tests hängen nicht von fehlender Quelle oder sha ab, sondern rechnen die Größen aus der Datei selbst. Kein Bruch zu erwarten.
- UI: Kein TS-Test liest `models.toml`. `ui/api/mock/data.ts` spiegelt die Datei bewusst nur gerundet, mit `tag: null` und Parser ohne Quelle. Die UI-Tests rechnen gegen diese Mock-Daten, ein Bruch ist nicht zu erwarten (H4).

## 6. Release-Text und Draft-Befehl

- `RELEASE_NOTES.md`: **PASS.** Die Tabelle enthält alle 11 Assets, Größen und Pfade stimmen mit Assets und `models.toml` überein. Die Zusatzdateien (`LICENSE`, `LICENSE-CDLA-Permissive-2.0.txt`, `NOTICE`, `SHA256SUMS`) werden genannt, ebenso der Hinweis auf den Ordner `tableformer/` und das Umbenennen beim Laden von Hand. Herkunft, Lizenzen und Prüfanleitung sind enthalten, Überflüssiges nicht. Formulierung siehe H6.
- Draft-Befehl: **NICHT TESTBAR.** Er steht nur im Bericht des Bau-Agenten, der mir nicht vorliegt (weder im Worktree noch im Asset-Ordner). Vollständig wäre er mit 15 Dateien: `gh release create models-1 -R kevinkerker/RagOxide --draft --title models-1 --notes-file RELEASE_NOTES.md` plus die 11 Assets aus `SHA256SUMS`, `LICENSE`, `LICENSE-CDLA-Permissive-2.0.txt`, `NOTICE` und `SHA256SUMS`. `RELEASE_NOTES.md` gehört nicht dazu, er ist der Text des Release.
- Stand bei GitHub: `kevinkerker/RagOxide` ist öffentlich (`isPrivate: false`), ein Release `models-1` gibt es noch nicht (`release not found`). Das passt zur Reihenfolge in `docs/todo.md`: erst veröffentlichen, dann mergen.

## Hinweise

- **H1 (vor dem Veröffentlichen entscheiden):** NOTICE und `RELEASE_NOTES.md` nennen die Gemma Prohibited Use Policy nicht ausdrücklich, obwohl die Modellkarte von EmbeddingGemma 2 sie für Deployments verlangt. Rechtlich nötig ist das unter Apache-2.0 nicht. Weil das Release danach unveränderlich ist, kostet ein Satz beim Embedding-Graphen jetzt aber nur eine neue Zeile `NOTICE` in `SHA256SUMS`; NOTICE steht nicht in `models.toml`. Die Lizenzfrage selbst steht schon in `docs/todo.md`.
- **H2:** Die Änderung an `kb-core/tests/manifest.rs` betrifft das abgenommene `kb-core`. Sie folgt direkt aus den Werten, so wie bei ADR 0318, braucht nach der Regel in `docs/todo.md` aber die Freigabe des Inhabers.
- **H3:** Qwen-Pfad in `models.toml` auf `onnx/model_quantized.onnx` ändern, wenn Revision und Prüfsummen der Ausweichmodelle eingetragen werden (steht in `docs/todo.md`). Nicht geprüft: Das bge-m3-Repo hat neben `onnx/model.onnx` und `onnx/model.onnx_data` die Datei `onnx/Constant_7_attr__value`. Falls der Graph sie als externe Daten liest, fehlt sie in `models.toml`.
- **H4:** Nach dem Merge prüft D16 mit dem echten Manifest nichts mehr. Der Test meldet nur noch „skipped“, und sein Doc-Kommentar „(the parser models until the release `models-1`)“ ist überholt. Die Kommentare in `ui/api/mock/data.ts` („the tag is still open, as in models.toml“, „the parser models have no source yet“) sind ebenfalls überholt. Das ist kein Testbruch, nur Text.
- **H5:** Im selben Repo kommen später App-Releases (ADR 0079). Beim Veröffentlichen besser `--latest=false` setzen, sonst markiert GitHub `models-1` als „Latest release“.
- **H6:** `RELEASE_NOTES.md`, Abschnitt Herkunft: „PP-OCRv6 Erkennung und Erkennung der Textzeilen“ ist missverständlich. Gemeint sind Texterkennung (`ocr_rec_v6`) und Erkennung der Textzeilen (`ocr_det`). NOTICE nennt als Hub von RapidOCR „RapidAI/RapidOCR“ ohne ModelScope (`models.json`: `modelscope.cn/models/RapidAI/RapidOCR`). Beides ist kosmetisch.

## Nicht geprüft

- `cargo test` und alle anderen Testläufe, wegen B17 nicht ausgeführt. `manifest.rs` und die übrigen Tests sind nur statisch beurteilt.
- Download-Probe gegen das echte Release, C40 und D51: Das Release gibt es noch nicht. Sie laufen nach ADR 0263 auf `main`.
- Den Export des Rerankers `model_int8.onnx` habe ich nicht nachvollzogen. Grundlage sind ADR 0318 und die Prüfsumme.
- Den Inhalt der großen Graphen habe ich nicht über die Verweise auf externe Daten hinaus geprüft.
- Der Draft-Befehl lag nicht vor.

## Nachprüfung Ausweich-Embeddings (7b9a000)

- Datum: 2026-12-26
- Gegenstand: Commit `7b9a000` (Diff `9a01531..7b9a000`: `models.toml`, `docs/todo.md`), Einträge `qwen3-embedding-0.6b` und `bge-m3`. Folgt aus H3.
- Rahmen wie oben (B17 läuft): kein cargo, kein pnpm. Geprüft mit der HF-API, mit HTTP-Range-Anfragen und mit `onnx` 1.24.0 (`load_external_data=False`) am kleinen Graphen von bge-m3. Insgesamt habe ich etwa 16 MB geladen, keine Datei über 5 MB am Stück.
- Prüfer: unabhängig (ADR 0011), hat nichts gebaut und nichts korrigiert.

| # | Punkt | Ergebnis |
|---|---|---|
| N1 | Revisionen, Pfade, Größen, SHA-256 gegen die HF-API | **PASS** |
| N2 | Vollständigkeit (externe Daten) | **PASS** für beide |
| N3 | Tokenizer bge-m3: Wurzel oder `onnx/` | **PASS** (inhaltlich gleichwertig, Stichprobe) |
| N4 | Pfade im Code, Tests | **PASS** (statisch, Ausführung steht aus) |
| N5 | Restliche UNVERIFIED/OPEN | **PASS** |

**Gesamturteil: PASS.** Kein Blocker. H3 ist erledigt. Offen bleiben die Hinweise N-H1 bis N-H3.

### N1. Revisionen und Prüfsummen: PASS

Beide Revisionen gibt es (`/api/models/<repo>/revision/<sha>`). Sie sind zugleich der heutige Stand von `main`:

- `af95f2c4…`: 2026-08-18
- `5617a9f6…`: 2024-07-03

Abgefragt mit `GET /api/models/<repo>/tree/<rev>?recursive=true`. Alle fünf Dateien sind LFS-Dateien, `lfs.oid` und `size` sind gleich den Werten in `models.toml`:

| Datei | Größe | SHA-256 (LFS) |
|---|---|---|
| Qwen `onnx/model_quantized.onnx` | 1.120.604.114 | `b39d0623…86b9` |
| Qwen `tokenizer.json` | 11.423.705 | `def76fb0…b50a` |
| bge-m3 `onnx/model.onnx` | 724.923 | `f8425123…435b` |
| bge-m3 `onnx/model.onnx_data` | 2.266.820.608 | `1eebfb28…16b4` |
| bge-m3 `tokenizer.json` | 17.098.108 | `21106b6d…dd08` |

Weitere Belege:

- Der Resolve-Header von Qwen INT8 meldet `x-linked-etag` gleich der SHA-256 und `x-linked-size` gleich der Größe.
- `onnx/model.onnx` von bge-m3 habe ich geladen und nachgerechnet: `shasum -a 256` ergibt `f8425123…`, gleich.
- Die großen Dateien sind nicht nachgerechnet. Dafür gilt nur die LFS-Angabe der API, das sagt `models.toml` selbst so.

### N2. Externe Daten: PASS

**bge-m3** (`onnx/model.onnx` vollständig ausgewertet):

- Ich habe alle Tensoren geprüft: Initializer, Sparse-Initializer, Attribut-Tensoren inklusive `tensors`, Untergraphen und Funktionen.
- 389 Initializer verweisen extern, alle mit `location = "model.onnx_data"`. Es gibt keinen anderen Ort.
- 572 Attribut-Tensoren sind eingebettet.
- Der größte Wert von `offset + length` ist 2.266.820.608 und damit genau die Größe von `model.onnx_data`.
- `onnx/Constant_7_attr__value` (65.552 Byte) im Repo wird nicht referenziert. Der Knoten `Constant_7` trägt den Wert selbst (int64 `[1, 8194]`, Positions-Ids, `data_location = DEFAULT`). Die Rohdaten sind byte-gleich mit der Datei, sie ist also ein Rest des Exports.
- `Constant_7_attr__value` fehlt in `models.toml` zu Recht.
- Eingänge: `input_ids` und `attention_mask`. Ausgänge: `token_embeddings` und `sentence_embedding`. Der Graph hat opset 11, IR 6.

**Qwen3 INT8**: ohne den ganzen Download vollständig belegt, nicht nur Kopf und Ende.

- Ein eigener Protobuf-Walker liest über HTTP-Range-Anfragen in 16-KB-Blöcken nur die Feldköpfe. Die Rohdaten (`raw_data`) überspringt er.
- Er geht alle Felder von ModelProto durch, ebenso GraphProto, alle 2.123 Knoten mit allen Attributen (Feld `t`, `tensors`, `g`, `graphs`, sparse) und die Funktionen.
- Je Tensor wertet er `data_location` (Feld 14) und `external_data` (Feld 13) aus.
- Ergebnis: 526 Initializer, alle eingebettet, kein einziger externer Verweis. Die Summe aller `raw_data` beträgt 1.116.950.920 Byte, das sind 99,7 % der Datei. Es gibt keine Attribut-Tensoren und keine Untergraphen.
- Die Feldgrenzen gehen genau bis zum Dateiende auf (Assert).
- Dafür waren 10,3 MB in 632 Anfragen nötig.
- Gegenprobe des Walkers:
  - bge-m3 `onnx/model.onnx`: 389 extern auf `model.onnx_data` und 572 eingebettete Attribut-Tensoren, gleich wie mit `onnx.load`.
  - Qwen `onnx/model.onnx` (fp32, 4 MB): 310 Initializer extern auf `model.onnx_data`, 20 eingebettet. Die Angabe im Kommentar, `model.onnx_data` gehöre zum fp32-Graphen, stimmt also.
- Grenze: Der Walker nimmt an, dass alle Teilnachrichten gültiges Protobuf sind. Bei einem kaputten Graphen würde der Assert an den Feldgrenzen auslösen, das ist nicht passiert.
- Der Kommentar in `models.toml` („first and last 8 MB“) belegt weniger, als jetzt geprüft ist. Die Aussage stimmt.

### N3. Tokenizer bge-m3: PASS (Stichprobe)

Die beiden Dateien sind nicht byte-gleich:

- `tokenizer.json` (Wurzel): 17.098.108 Byte, `21106b6d…`
- `onnx/tokenizer.json`: 17.082.821 Byte, `6710678b…`

Verglichen habe ich per Range Kopf (6 KB), Mitte (160 KB ab Byte 280.000), Ende (2 KB) und vier Ausschnitte der Vocab zu je 64 KB bei 3, 7, 11 und 15 MB. Dazu kamen beide `tokenizer_config.json`. Ergebnis:

- Byte-gleich sind:
  - `version`, `truncation`/`padding` (null), `added_tokens` (Ids 0 bis 3 und 250001)
  - `normalizer` mit Precompiled-Charsmap (gleiche Länge, `pre_tokenizer` beginnt in beiden bei Byte 317.978)
  - `post_processor` (`<s> A </s>` bzw. `<s> A </s></s> B </s>`), Modell `Unigram` mit `unk_id` 3, `byte_fallback` false
- Unterschied 1: In `onnx/` tragen `pre_tokenizer` und `decoder` (Metaspace) zusätzlich `"prepend_scheme": "always"`. Das ist die neuere Serialisierung von `add_prefix_space: true`, die die Wurzeldatei hat. tokenizers 0.20/0.23 (Cargo.lock) liest das alte Feld als `always`, damit wirkt beides gleich.
- Unterschied 2: Bei der Formatierung der Scores druckt die Wurzeldatei die f32-Werte länger (`-20.364553451538086` statt `-20.36455345153809`). Das erklärt den Größenunterschied. In allen Stichproben sind die Token-Folgen gleich (3.396 Tokens), und alle Scores sind als f32 gleich.
- Der ONNX-Graph enthält keinen Tokenizer, er braucht nur dieselben Ids. Die Vocab-Größe ist bei beiden 250.002, `<mask>` = 250001 steht am Ende. Das passt zu `vocab_size` 250002 in `onnx/config.json`.
- Grenze: nicht die ganze Vocab verglichen, sondern etwa 1,4 % der Einträge plus Anfang und Ende. Restrisiko gering: Eine abweichende Id mitten in der Vocab würde nur ein vollständiger Vergleich zeigen (2 × 17 MB, nach B17).
- Bewertung: Der eingetragene Wurzel-Tokenizer passt. Auch die Wurzeldatei des Rerankers `bge-reranker-v2-m3` hat dieselbe Form (17.098.273 Byte). `onnx/tokenizer.json` wäre gleichwertig, ein Wechsel ist nicht nötig.

### N4. Pfade im Code und Tests: PASS (statisch)

- kb-hub: `layout::relative` setzt `path` aus seinen `/`-Teilen zusammen. Ziel ist also `<Modellordner>/<id>/onnx/model_quantized.onnx` bzw. `…/bge-m3/onnx/model.onnx` und `…/onnx/model.onnx_data`. `FileSource::url` hängt `path` an `resolve/<revision>/` an, damit entstehen die HF-Pfade aus N1.
- kb-core: Die Validierung erlaubt Unterordner (Embedding-Gemma nutzt schon `onnx/…`). Keine Datei liegt als Ordner unter einer anderen. Die Revisionen haben 40 Hex-Zeichen, sha256 hat 64 Hex-Zeichen in Kleinbuchstaben. Die URLs sind eindeutig, Qwen- und bge-Tokenizer liegen in verschiedenen Repos.
- kb-models `runtime::locate`:
  - Graph ist die eine Datei mit der Endung `.onnx`. Bei bge-m3 zählt `model.onnx_data` nicht dazu, weil die Endung `onnx_data` ist. Es bleibt also genau ein Graph.
  - Tokenizer ist die Datei, deren letzter Teil `tokenizer.json` ist, hier die Wurzeldatei.
  - `join` geht Teil für Teil.
  - ONNX Runtime lädt vom Pfad und findet `model.onnx_data` neben dem Graphen in `onnx/`. Das passt.
- Aber: `embedding_format` hat für beide Ids keine Zeile. `OnnxEmbedder::new` endet deshalb mit `Model("input format unknown")`, das ist gewollt und durch `kb-models/tests/construction.rs:172` abgesichert. Das steht so in `docs/todo.md` und ist kein Fehler dieses Commits (N-H2).
- Tests, die brechen könnten: keine gefunden.
  - `kb-core/tests/manifest.rs`: `lists_fallbacks…` prüft nur die Ids. `PINNED` enthält keine Ausweich-Ids. Kein Test erwartet bei diesen Einträgen offene Quellen oder alte Größen (grep nach `1120000000`, `2270000000`, `UNVERIFIED`, `sha256.is_none` ohne Treffer, die sich auf diese Einträge beziehen).
  - `kb-hub/tests/real.rs` und `provide.rs` (D16) iterieren über `models_for(…)`, also nur über `preference = 1`.
  - Die UI-Mock-Daten kennen die Ausweichmodelle nicht.
- Ausführung steht aus (B17).

### N5. Restliche UNVERIFIED/OPEN: PASS

- `UNVERIFIED` kommt in `models.toml` nicht mehr vor.
- `OPEN` steht nur noch in den vier Sampling-Kommentaren der Antwortmodelle (Zeilen 342, 375, 408 und 443, `min_p` u. a.). Das ist inhaltlich und hat mit Quellen nichts zu tun.
- Der TOML-Check, jede Datei mit `sha256`, `size_bytes` und vollständiger Quelle, findet nur `llama-server-macos-arm64`:
  - Tarball ohne `source`
  - `llama-server` ohne sha und Größe

  Das ist der eigene Bau aus dem Quellstand, nicht ladbar, unverändert seit `main` (Mac-Paketierung) und nicht Gegenstand hier.
- Lizenzen laut HF-API: Qwen `apache-2.0`, bge-m3 `mit`, gleich den `license`-Feldern. Der Kopfkommentar „for the fallback entries it is not verified“ ist damit zu vorsichtig, aber nicht falsch.

### Hinweise

- **N-H1 (Text):** Der Kopfkommentar sagt zu den Ausweich-Embeddings „not downloaded“. Der Kommentar beim Eintrag bge-m3 sagt richtig, dass `onnx/model.onnx` geladen und verglichen wurde. Dazu ist der Qwen-Kommentar („first and last 8 MB“) schwächer als der jetzige Beleg (N2). Beides ist kosmetisch.
- **N-H2:** Die Ausweich-Embeddings sind ladbar, aber nicht nutzbar, solange die Formattabelle (ADR 0163) keine Zeilen für sie hat. Für eine Zeile braucht bge-m3: Ausgang `sentence_embedding`, pad 1, Spezialtokens `<s>`/`</s>`, max 8192. Bei Qwen3 sind Pooling, EOS und Ausgang des INT8-Graphen noch nicht angesehen. Das gehört zur Messung, nicht zu diesem Commit.
- **N-H3:** `docs/todo.md` nennt die Tokenizer-Frage bei bge-m3 als „nicht geprüft“. Mit N3 ist sie bis auf den vollständigen Vergleich beantwortet. Den kann jemand nach B17 mit 2 × 17 MB nachholen.

### Nicht geprüft

- `cargo test`, wegen B17.
- Die SHA-256 der großen Dateien (1,1 GB und 2,3 GB) habe ich nicht selbst gerechnet, es gilt nur die LFS-Angabe der API.
- Die Tokenizer von bge-m3 habe ich nicht vollständig verglichen (N3).
- Die Ausweichmodelle habe ich nicht in ONNX Runtime geladen und nicht laufen lassen.
