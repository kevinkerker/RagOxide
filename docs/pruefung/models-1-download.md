---
feature: models-1-download
datum: 2026-12-26
commit: main @ 1b50245 (Worktree d51, Branch pruefung-models1-download)
ergebnis: PASS (D51 und C40 PASS; C41 im Lauf aus D51 nicht enthalten, weil nicht Teil der Grundausstattung)
---

# Prüfbericht echter Download der Grundausstattung aus `models-1` (D51, C40)

- Gegenstand: Release `models-1` (https://github.com/kevinkerker/RagOxide/releases/tag/models-1), `models.toml` auf `main` @ 1b50245 (Merge, Prüfbericht `docs/pruefung/models-1.md`). Prüfung nach ADR 0162.
- Prüfer: unabhängig (ADR 0011). Ich habe nichts gebaut und nichts korrigiert. Für die Gegenprobe gegen die API von `kb-hub` lag kurz ein eigenes Prüfprogramm unter `kb-hub/examples/` (nicht committet, danach gelöscht); `git status` war danach sauber.
- Rechner: MacBook Pro M6, macOS, Debug-Bau. Auf dem Rechner liefen parallel andere Prüfer (Messung B17, MCP-Tests), Lastwerte je Lauf unten.
- Zielordner: `/var/folders/16/hqq244s549951jwc8qqfzlrh0000gn/T/ragoxide-d51-models`, 17 Dateien, 4.500.302.469 Byte Modelldateien (4,2 GB laut `du`). Bleibt stehen.

## Ergebnis

| Kriterium | Urteil | Beleg |
|---|---|---|
| D51 (`docs/abnahme-kb-hub.md`) | **PASS** | Test grün, 4.500.302.469 Byte in 336,3 s (13,4 MB/s), alle 16 Dateien mit SHA-256 und Größe wie `models.toml` (eigene Nachrechnung), zweiter Aufruf lädt nichts. Hinweis H1 zum Fortsetzen. |
| C40 (`docs/abnahme-kb-models.md`) | **PASS** | `real_models` gegen den Ordner aus D51: 15 von 15 grün. C17 Top-1 38, Top-5 50, C24 Top-1 45 (ohne Überschrift 40): gleiche Zahlen wie mit dem lokalen Ordner auf demselben Rechner. |
| Gegenprobe veränderte Datei | **PASS** | `kb-hub` (`missing`), der Test aus F-D11 und `kb-models` (C32) erkennen 1 geändertes Byte. |
| Zusatz: Parser-Modelle aus `models-1` | **PASS** (Rauchtest) | Byte-gleich mit `~/ragoxide-mess/parser-models`; `kb-parse-dump --model-dir <D51-Ordner>` wandelt PDF und Bild um, mit Layout, OCR und Tabellen. |

## D51

Befehl (Worktree d51, Test vorher gebaut):

```
RAGOXIDE_TEST_RELEASE_DOWNLOAD=1 cargo test -p kb-hub --test real \
  the_base_equipment_comes_from_the_release_and_hugging_face -- --nocapture
```

- Last: 12:15:45 Start, Lastmittel 5,15 / 5,80 / 4,51; 12:21:23 Ende, 4,99 / 4,86 / 4,43.
- Ausgabe: `4500302469 bytes in 336.307055875s: 13.4 MB/s; the models stay in …/ragoxide-d51-models`, `test result: ok. 1 passed`, Exit 0. Gesamtlaufzeit 338 s, Spitzenspeicher des Prozesses 144 MB.
- Der Test lädt mit dem echten `models.toml` über die echten Hosts, ohne Testnaht, `provide(Supported, Fast, …)`. Er bricht ab, sobald eine Datei mehr als 20 MB hat, ruft `provide` erneut auf, prüft danach jede Datei mit SHA-256, verlangt, dass `missing(Supported, Fast)` leer ist, und dass ein dritter Aufruf nur `Verifying`/`Ready` meldet. Der Test bestand.
- Datenmenge und Dateien (eigene Nachrechnung von SHA-256 und Größe mit einem Python-Skript gegen `models.toml`, alle **OK**):

| Datei | Byte | Quelle |
|---|---:|---|
| embeddinggemma-2/onnx/model_q8_acc4.onnx | 498.523 | Release models-1 |
| embeddinggemma-2/onnx/model_quantized.onnx_data | 313.724.928 | Hugging Face |
| embeddinggemma-2/tokenizer.json | 32.170.510 | Hugging Face |
| bge-reranker-v2-m3/model_int8.onnx | 568.992.063 | Release models-1 |
| bge-reranker-v2-m3/tokenizer.json | 17.098.273 | Hugging Face |
| gemma-4-e2b/gemma-4-E2B-it-Q4_K_M.gguf | 3.106.738.272 | Hugging Face |
| gemma-4-e2b/mtp-gemma-4-E2B-it.gguf | 97.817.664 | Hugging Face |
| docling-layout-heron/layout_heron_int8.onnx | 68.695.321 | Release models-1 |
| docling-tableformer/tableformer/encoder.onnx | 107.827.334 | Release models-1 |
| docling-tableformer/tableformer/decoder_kv_layers.onnx | 248.935 | Release models-1 |
| docling-tableformer/tableformer/decoder_kv.onnx.data | 115.580.928 | Release models-1 |
| docling-tableformer/tableformer/bbox.onnx | 52.234 | Release models-1 |
| docling-tableformer/tableformer/bbox.onnx.data | 39.618.560 | Release models-1 |
| pp-ocrv6-det/ocr_det.onnx | 9.929.594 | Release models-1 |
| pp-ocrv6-rec/ocr_rec_v6.onnx | 21.234.383 | Release models-1 |
| pp-ocrv6-rec/ocr_rec_v6_dict.txt | 74.947 | Release models-1 |

  Summe 4.500.302.469 Byte, davon 932.753.322 Byte aus dem Release und 3.567.549.647 Byte von Hugging Face. Dazu liegt der Zwischenspeicher der Prüfsummen `partial files/checksums.json` (3.311 Byte) im Arbeitsordner nach F-D4/F-D5, keine Teil-Datei ist übrig.
- Hosts der Weiterleitungen: Der Test schreibt sie nicht aus. Nachgeprüft mit `curl -sIL` über dieselben Adressen: Release-Assets `github.com/…/releases/download/models-1/…` → `release-assets.githubusercontent.com` (1 Weiterleitung), Hugging Face `huggingface.co/<repo>/resolve/<revision>/…` → `us.aws.cdn.hf.co` (1 Weiterleitung). Ein Range-Abruf am Release-Asset nach der Weiterleitung liefert 206.
- Zweiter Aufruf über den gefüllten Ordner: im Test nur `Verifying`/`Ready`. Zusätzlich `missing(Supported, Fast)` über einen Klon des Ordners: 0,4 ms, 0 gehashte Byte (Zwischenspeicher greift).

**H1 (Hinweis, kein FAIL):** Die Bedingung „ein Abbruch mitten in einer Datei mit anschließendem Fortsetzen gelingt“ ist erfüllt: Nach dem Abbruch endet der zweite Aufruf mit allen Dateien richtig. Dass dabei per Range ab dem Teil fortgesetzt und nicht neu begonnen wurde, belegt der Test nicht: Er verlangt im zweiten Lauf nur ein `Downloading` mit mehr als 20 MB, das jede große neue Datei auch erfüllt. Nach den Änderungszeiten traf der Abbruch wohl `layout_heron_int8.onnx` (Release-Asset, 68,7 MB). Das Fortsetzen mit Range gegen den echten Host belegt der Test aus F-D11 (`RAGOXIDE_TEST_NETWORK=1`, heute grün: 17.098.273 Byte, Fortsetzen ab 5.292.032 Byte, 7,7 MB/s), allerdings gegen Hugging Face und nicht gegen GitHub. Vorschlag für den Bau: im zweiten Lauf das erste Ereignis der abgebrochenen Datei mit `done_bytes` gleich dem Teil prüfen, wie im F-D11-Test.

## C40

Befehl laut `kb-models/BERICHT.md`, „Wie der Prüfer C40 ausführt“:

```
RAGOXIDE_TEST_APP_MODELS_DIR=/var/folders/16/hqq244s549951jwc8qqfzlrh0000gn/T/ragoxide-d51-models \
  cargo test -p kb-models --test real_models -- --test-threads=1 --nocapture
```

- Last: 12:22:11 Start, 5,26 / 4,88 / 4,45; 12:27:12 Ende, 11,43 / 8,92 / 6,38 (Fremdlast stieg während des Laufs). Dauer 299,7 s.
- Ergebnis: 15 passed, 0 failed. Die Tests prüfen vorher die SHA-256 aller benutzten Dateien gegen `models.toml`.
- Werte aus dem Ordner von D51 und zum Vergleich aus dem lokalen Ordner `~/ragoxide-mess/app-models` auf demselben Rechner (Lauf 12:27 bis 12:31, Filter `c12_ c17_ c24_c41_reranking`, 3 passed):

| Wert | D51-Ordner | lokaler Ordner |
|---|---|---|
| C17 Kosinus min Passagen / Fragen | 0,999683 / 0,999807 | 0,999683 / 0,999807 |
| C17 Top-1 / Top-5 von 52 | 38 / 50 | 38 / 50 |
| C24 bge, mit Überschrift Top-1 | 45 | 45 |
| C24 bge, ohne Überschrift Top-1 | 40 | 40 |
| C12 / C13 | 0,969821 / 0,893213 | 0,969821 / 0,893213 |

  Die Dateien von `embeddinggemma-2` und `bge-reranker-v2-m3` im lokalen Ordner haben dieselben SHA-256 wie die aus dem Download (eigene Nachrechnung).
- Abweichung zu älteren Berichten: `docs/pruefung/kb-models.md` und `kb-models/BERICHT.md` nennen C17 Top-1 37, Fragen-Kosinus 1,000000 und C12/C13 0,970352/0,892746. Diese Läufe waren auf dem Windows-Rechner (x86). Auf dem M6 ergeben dieselben Dateien Top-1 38 (= gemessener Wert der Spezifikation) und leicht andere Kosinuswerte. Das kommt vom Rechner, nicht von den Dateien, und liegt in den Grenzen von C17 (≥ 37 / ≥ 49, Kosinus ≥ 0,999).
- C41 (Ausweich-Reranker `gte-multilingual-reranker-base`) ist nicht in der Grundausstattung (Vorzug 2) und deshalb nicht im Ordner von D51. Die Tests melden diesen Teil sichtbar „nicht testbar … (C41)“ und laufen für `bge-reranker-v2-m3` weiter (C22/C23, C25, C26 mit bge-Werten). C41 gehört nicht zu C40. Im Vergleichslauf mit dem lokalen Ordner: gte Top-1 43 von 52.

## Gegenprobe veränderte Datei

Auf einem APFS-Klon des Ordners (`cp -cpR`, das Original bleibt unberührt):

| Änderung | Ergebnis |
|---|---|
| keine | `missing(Supported, Fast)`: leer, 0 gehashte Byte |
| 1 Byte in `embeddinggemma-2/tokenizer.json` (Änderungszeit neu) | `missing` meldet genau diese Datei, 32.170.510 Byte neu gehasht |
| 1 Byte in `gemma-4-e2b/mtp-gemma-4-E2B-it.gguf`, Größe und Änderungszeit mit `touch -r` zurückgesetzt | nicht erkannt (Zwischenspeicher gilt). So vom Vertrag gewollt (F-D5, D18: Schlüssel aus Größe und Änderungszeit), kein Befund. |
| danach `partial files/checksums.json` gelöscht | beide Dateien erkannt, 4.500.302.469 Byte neu gehasht, ohne Fehler |
| Test aus F-D11 (`the_shared_model_folder_works_as_a_pre_filled_folder`) mit dem Klon | rot: `assertion left == right failed: embeddinggemma-2/tokenizer.json` (mit dem Original grün, `missing` 1,59 s erstmals, 0,18 ms mit Zwischenspeicher, gemeinsamer Ordner danach unverändert) |
| `kb-models` `c09_…` mit dem Klon | rot mit klarer Meldung: `embeddinggemma-2/tokenizer.json: SHA-256 31020014… does not match models.toml (4d777ef5…)` |

Ein `provide` über die veränderte Datei (erneuter Download nach `ChecksumMismatch`) habe ich nicht über das Netz geprüft; das decken die Tests von `kb-hub` mit lokalem Server ab.

## Weitere Kriterien, die auf `models-1` warteten

`grep -n "models-1" docs/pruefung/*.md`:

- `docs/pruefung/kb-hub.md`: nur D51 (oben PASS).
- `docs/pruefung/kb-models.md`: nur C40 (oben PASS).
- `docs/pruefung/app.md`: kein Kriterium hängt an `models-1`; der Treffer (O16-mac) betrifft das Fortsetzen des Downloads in `kb-hub`. O39 und die Messkriterien warten auf B17, nicht auf das Release.
- `docs/pruefung/kb-core.md`: nur das Tag-Schema (Kl7, längst behoben).

Zusätzlich, ohne Kriterium: Die Parser-Modelle aus dem Release sind byte-gleich mit `~/ragoxide-mess/parser-models` (`cmp`, alle 9 Dateien). Rauchtest mit `kb-parse-dump --model-dir <D51-Ordner>` (Debug, 12:32): `en-doclaynet-nasdaq-sanm-2004-p9.pdf` in 5,2 s (18 Elemente, Überschriften, Bilder, Bildunterschriften), `de-gvbl-berlin-1954-s0293.jpg` in 9,5 s (42 Elemente, davon 3 Tabellen, Seite aus OCR). Den vollen `cargo test -p kb-parse` mit Modellen (rund 19 min Debug) habe ich wegen der parallelen Messung B17 nicht laufen lassen; bei byte-gleichen Dateien bringt er gegenüber dem Lauf mit der lokalen Kopie nichts Neues.

Der Ordner von D51 war nach C40, dem F-D11-Test und dem Rauchtest unverändert (Liste, Größen, Änderungszeiten wie vor C40).

## Nicht geprüft

- Fortsetzen per Range nach Abbruch gegen ein Release-Asset von GitHub innerhalb von `kb-hub` (H1); belegt sind nur der Range-Abruf mit `curl` (206) und das Fortsetzen gegen Hugging Face.
- Hosts der Weiterleitungen nur mit `curl` statt aus `kb-hub` heraus, weil der Test sie nicht ausgibt.
- C41 mit einem frisch geladenen Ausweich-Reranker (nicht in der Grundausstattung).
- Antwortmodell `gemma-4-e2b` aus dem Download nur über die Prüfsumme, nicht in einem Lauf mit `llama-server` (kb-llm/kb-rag mit echten Modellen gehören zu B17).
- `cargo test -p kb-parse` mit Modellen (siehe oben).
- Durchsatz unter Fremdlast: andere Prüfer liefen parallel, 13,4 MB/s ist kein Wert für ein freies Netz.
- Windows: alle Läufe auf dem M6.

## Gesamturteil

**PASS.** D51 und C40 sind erfüllt, das Release `models-1` liefert die Grundausstattung vollständig und mit passenden Prüfsummen, und C17/C24 ergeben mit dem Download dieselben Zahlen wie mit dem lokalen Ordner. Hinweis H1 betrifft nur die Schärfe des Tests, nicht das Verhalten.
