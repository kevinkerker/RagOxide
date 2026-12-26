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
