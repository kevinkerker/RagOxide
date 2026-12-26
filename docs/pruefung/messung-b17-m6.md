# Messprotokoll B17 auf dem Referenzgerät (MacBook Pro M6)

- **Datum:** 2026-12-26, 11:11 bis 12:06
- **Auftrag:** Schritt B17 aus `docs/mac-release-plan.md`, Abschnitt „Messungen auf dem Referenzgerät“, nach ADR 0320. Kriterien: F38-mac, I45-mac, C28-mac (mit C30), F-A3-mac, J04-mac, O19-mac, O20-mac, O48-mac. Messanleitung: `analyse/messanleitung-b17-m6.md` (Projekt-Memory).
- **Stand:** Branch `mac-messung-b17`, Basis `main` bei `1293101`, dazu Commit `c912ac5` (nur Meldungstexte). Release-Bau der Messprogramme mit `--locked`, App-Bundle mit `app/bundle/build-macos.sh` (DMG 114.662.620 Byte).
- **Gerät:** MacBook Pro M6 (`Mac18,1`, 12 Kerne: 2 Super, 4 Performance, 6 Efficiency), 32 GB, macOS 27.2.1. Netzteil an, `caffeinate -i` je Programm. `iogpu.wired_limit_mb` = 0 (Standard des Systems).
- **Server:** eigener Bau `llama-server` nach ADR 0315 (`build 12359, commit b1b770d90`, SHA-256 `37f89f9a…2582dee`), Ordner `~/ragoxide-mess/llama-mac`, unter dem Wächter `kb-llm-watchdog` (ADR 0303).
- **Modelle:** `~/ragoxide-mess/app-models/<id>/<path>`. Jede Datei ist gegen SHA-256 und Größe aus `models.toml` geprüft, auch die neu geladenen GGUF-Dateien der drei Stufen samt Drafter (Hugging Face, Revision gepinnt) und `gte-multilingual-reranker-base`. Die Programme prüfen dasselbe noch einmal.
- **Parser-Modelle (F-A3-mac):** `models.toml` führt sie noch ohne Prüfsumme und mit gerundeter Größe (OPEN bis zum Release `models-1`, ADR 0162). Die Kopie aus dem Release `models-v1` von docling.rs ist deshalb gegen dessen `SHA256SUMS` und gegen Digest und Größe der GitHub-API geprüft, alle 9 Dateien gleich. Der Projektmanager hat die Kopie am 2026-12-26 für die Messung freigegeben.
- **Ruhe auf dem Rechner:** Ollama, Colima und `local.llama-server` waren beendet (Projektmanager). Vor jeder Messreihe wartete ein Skript, bis kein Prozess `Trafficity` (Spiel des Inhabers) lief und die 1-Minuten-Last unter 4 lag (Abfrage alle 5 Minuten). Die erste Reihe wartete deshalb von 10:51 bis 11:11. Fremde Modellserver waren bei jeder Reihe „keine“.
- **Urteile:** Das Urteil steht so, wie der Bauer es sieht. Die unabhängige Prüfung folgt (ADR 0011).

## Lastwerte je Messreihe

Die Werte stammen von `uptime` und `memory_pressure` direkt vor der Reihe. `pgrep -l 'ollama|llama-server'` war jedes Mal leer.

| Reihe | Beginn | Load (1/5/15 min) vorher | freier Speicher vorher | Dauer | Load nachher |
|---|---|---|---|---|---|
| F38-mac | 11:11 | 3,23 4,31 10,83 | 76 % | 1.054 s | 1,89 2,02 4,59 |
| GPU-Log je Stufe (Ergänzung F38-mac) | 12:04 | 1,49 2,29 2,83 | 79 % | 6 s | 1,53 2,29 2,83 |
| I45-mac | 11:36 | 1,79 1,79 3,41 | 75 % | 475 s | 5,48 4,98 4,49 |
| C30 | 11:49 | 2,61 3,06 3,69 | 76 % | rund 120 s | – |
| C28-mac | 11:51 | 2,54 2,90 3,54 | 78 % | 19 s | 4,06 3,20 3,63 |
| F-A3-mac | 11:57 | 1,94 2,03 2,89 | 79 % | 134 s | 6,83 3,76 3,44 |
| J04-mac | 11:56 | 1,47 1,99 2,92 | 79 % | 2 s | 1,68 2,02 2,92 |
| O19/O20-mac | 12:04 | 1,53 2,29 2,83 | 72 % | 65 s | 1,65 2,17 2,74 |

Die Programme messen die CPU-Fremdlast jeweils selbst: F38 vor den Stufen 8 bis 13 %, C30 5 bis 13 %, C28 6 %, J04 19 %. Die 15-Minuten-Last vor F38 (10,8) stammt noch vom Spiel. Die Kurzzeitlast lag unter 4, die Stichproben während der Anfragen bei 8 bis 13 %. Auffällig hohe Werte gab es keine, wiederholt wurde deshalb nichts. Die Load nach I45 und F-A3 (5,5 bzw. 6,8) kommt von den eigenen Läufen (8 Threads).

## Ergebnisse je Kriterium

| Kriterium | Messwert (Kurzfassung) | Zielwert | Urteil laut Bauer |
|---|---|---|---|
| F38-mac | alle Größen je Stufe gemessen (Tabelle unten), alle Schichten auf der GPU (36/36, 43/43, 49/49, Drafter je 5/5) | Messkriterium | erfüllt; Hinweis M1 zum Messprogramm |
| I45-mac | bis `Sources` 3,18 s (bge, 20 Kandidaten), erstes Wort 3,72 s, `Done` 3,97 s | 10 s / 60 s (ADR 0078, 0083) | erfüllt |
| C28-mac | `embed_query` während `embed_documents` höchstens 128 ms bei 6 % Fremdlast; `rerank` 20 allein 2,49 s, während `embed_documents` 3,04 s | 0,5 s (ADR 0186) | erfüllt |
| F-A3-mac | 0,18 bis 0,70 s je Seite bei PDFs mit Text, 2,6 s je Bildseite, Spitze des Workers bis 3,9 GB RSS, Abbruch 0,03 bis 0,04 s | keine Zielwerte | erfüllt (gemessen); Hinweis M2 |
| J04-mac | längster Abstand der Ticks 19,0 ms, Fremdlast 19 %, Test-Profil | 50 ms bis 50 % Last (ADR 0293) | erfüllt |
| O19-mac | Punkt (a) gemessen: App 192 MB, WebKit 54 MB, Summe 246 MB; Punkte (b) bis (f) nicht messbar | 500 MB an Punkt (f) | teilweise; (b) bis (f) NICHT MESSBAR |
| O20-mac | Fenster warm im Median 242 ms nach `open`, bereit (leer) 395 ms, Beenden 160 ms, Größen gemessen; mit 1.000 Dokumenten, erstes Laden und erneutes Laden der Hüllen nicht messbar | Messkriterium (O08: 2 s) | teilweise; Rest NICHT MESSBAR |
| O48-mac | – | Messkriterium | NICHT MESSBAR |
| Summe und 16 GB (M8, ADR 0309) | Schnell 6,4 GB, Ausgewogen 8,4 GB, Gründlich 12,4 GB (Rechnung unten) | Stufen, 16 GB | gerechnet; Gründlich auf 16 GB knapp |

**NICHT MESSBAR (O19 (b) bis (f), O20 teilweise, O48).** Grund: Mit dem echten `models.toml` ist die schnelle Stufe erst nach dem Release `models-1` bereit. Dateien, deren Prüfsumme OPEN ist (die Parser-Modelle), gelten als fehlend (`kb-hub/src/lib.rs:305-309`, ADR 0162). Damit bleiben Fragen und Einlesen mit Modellen in der gebauten App gesperrt. Suche und Frage ließen sich außerdem nur über die Oberfläche auslösen: MCP ist erst nach dem Merge von `paket-o-mcp` in der App. Ein Testmanifest kam nach Festlegung des Projektmanagers nicht in Frage.

## F38-mac: Antwortmodell mit Metal

Aufruf: `target/release/examples/measure-llm 8 fast,balanced,thorough`. 8 Threads, Kontext 5.120, Dateicache warm (Modelle kurz vorher geladen und geprüft). Der Prompt ist derselbe wie in F38 unter Windows. Gemessen ab 11:11.

| Messgröße | Schnell (E2B) | Ausgewogen (E4B) | Gründlich (12B) |
|---|---|---|---|
| Ladezeit bis `/health` 200 ohne Drafter | 0,47 / 0,47 s | 0,53 / 0,53 s | 0,78 / 0,73 s |
| Ladezeit bis `/health` 200 mit Drafter | 0,68 / 0,68 s | 0,79 / 0,80 s | 0,99 / 0,94 s |
| `count_tokens` für 3.313 Token | 0,00 s | 0,00 s | 0,00 s |
| erster Text bei 881 Token | 0,72 s | 0,56 s | 2,00 s |
| Erzeugung bei 881 Token | 127,7 Token/s | 80,0 Token/s | 32,6 Token/s |
| erster Text bei 3.313 Token | 0,44 s | 1,23 s | 6,19 s |
| Erzeugung bei 3.313 Token | 129,5 Token/s | 72,5 Token/s | 27,7 Token/s |
| erster Fortschritt einer kleinen Anfrage, Server frei | 0,00 s | 0,00 s | 0,00 s |
| … nach Abbruch beim Lesen | 0,03 s | 0,07 s | 3,04 s |
| … nach Abbruch beim Schreiben | 0,02 s | 0,03 s | 0,20 s |
| `phys_footprint` nach dem Laden / am Ende (Spitze) | 0,26 / 0,35 GB | 0,35 / 0,51 GB | 0,81 / 2,04 GB |
| resident nach dem Laden / am Ende | 3,53 / 3,60 GB | 5,48 / 5,62 GB | 8,45 / 9,67 GB |
| Metal im ganzen System nach dem Laden (`ioreg`, Zuwachs) | +1,77 GB (2,76 GB in Benutzung) | +3,47 GB (3,55 GB) | +8,42 GB (9,27 GB) |
| Metal-Puffer laut Log: Modell `MTL0_Mapped` + KV + Rechenpuffer | 1.486 + 42 + 202 MiB | 2.963 + 120 + 245 MiB | 7.205 + 560 + 350 MiB |
| auf der CPU laut Log (`CPU_Mapped`) | 1.824 MiB | 2.276 MiB | 812 MiB |
| Schichten auf der GPU (Log), Modell / Drafter | 36/36, 5/5 | 43/43, 5/5 | 49/49, 5/5 |

Wechsel der Stufe (Server beenden, neuen starten bis `/health` 200, mit Drafter): Schnell → Ausgewogen 2,07 s, Ausgewogen → Gründlich 1,09 s, Gründlich → Schnell 0,68 s.

- **Speicherbedarf:** `phys_footprint` enthält die per `mmap` eingeblendete Modelldatei nicht. Die Metal-Puffer des Modells sind `MTL0_Mapped`, also dieselben gemappten Seiten. Der Wert „davon Metal (IOAccelerator)“ im Programm bleibt deshalb bei 0,01 GB. Aussagekräftig für den Bedarf im gemeinsamen Speicher sind der residente Speicher und der Zuwachs von Metal laut `ioreg`. Die Summe unten rechnet mit dem residenten Wert am Ende.
- **`CPU_Mapped` bei E2B und E4B** (1,8 und 2,3 GB): Das sind die Tabellen der Einbettungen je Schicht der Gemma-E-Modelle, die llama.cpp auf der CPU lässt. Alle Schichten liegen trotzdem auf der GPU.
- **Log-Zeile beim Laden:** „failed to initialize the context: Gemma4Assistant requires ctx_other to be set (this warning is normal during memory fitting)“, danach lädt der Drafter normal.
- **Abweichung von Windows** (`kb-llm/README.md`, F38, CPU, Intel Core Ultra 7 155H) und von `docs/analyse/tempomessung.md`, weit über 25 %, Ursache Metal statt CPU (ADR 0301):
  - Erzeugung 4,6- bis 7,2-mal schneller.
  - Erster Text bei 3.313 Token: 7,98 / 32,62 / 179 s gegenüber 0,44 / 1,23 / 6,19 s.
  - Nachlauf nach Abbruch beim Lesen: 12B 3,0 s statt 119 s.
  - Laden 3- bis 10-mal schneller, weil die Modelldatei gemappt wird und der Dateicache warm ist.
  - Ein Prompt-Präfix teilt der Lauf mit 3.313 Token mit dem vorherigen (wie unter Windows). Daher ist der erste Text bei E2B mit 3.313 Token schneller als mit 881.
- **Hinweis M1 (Messprogramm):** Der Teil „Alle Schichten auf der GPU (Log)“ von `measure-llm` meldete je Stufe „unbekannt“ und „(Server nach 300 s nicht bereit oder beendet)“. Er kam sofort zurück, die Gesamtzeit enthält keine 300 s. Ursache in `gpu_log` (`kb-llm/examples/measure.rs:401-467`):
  - Der eigene Bau `b12359` meldet die Bereitschaft als „listening on http://…“, nicht als „server is listening“.
  - Bei der Standard-Ausführlichkeit schreibt er die Zeilen „offloaded N/M layers“ und „buffer size“ nicht.
  - Ersatzweise habe ich den Server je Stufe einmal mit den Argumenten aus `kb-llm/src/server.rs` (`arguments`) und `-lv 4` gestartet. Das Log ist oben ausgewertet. Er wurde per PID beendet, danach lief kein `llama-server` mehr.
  - Für Wiederholbarkeit nach F38 sollte `gpu_log` `-lv 4` setzen und auf „listening on“ warten. Das ist eine Nacharbeit an `kb-llm`, in B17 nicht geändert. Damit ist Hinweis H1 aus `messprogramme-macos.md` eingetreten: Das Programm sagt „unbekannt“ statt „ja“, ein falsches „ja“ gab es nicht.

## I45-mac: Antwort über I

Aufruf: `target/release/examples/measure-rag 8` (52 Fragen, Stufe Schnell, 8 Threads, `MockIndex` über die 357 Passagen des Embedding-Tests).

| Reranker | Kandidaten | Embedding ms | Suche ms | Reranking ms | bis `Sources` ms |
|---|---|---|---|---|---|
| bge-reranker-v2-m3 | 5 | 13 | 1 | 1.336 | 1.349 |
| bge-reranker-v2-m3 | 10 | 13 | 1 | 1.692 | 1.706 |
| bge-reranker-v2-m3 | 20 | 13 | 1 | 3.185 | 3.198 |
| gte-multilingual-reranker-base | 5 | 13 | 1 | 615 | 627 |
| gte-multilingual-reranker-base | 10 | 14 | 1 | 760 | 774 |
| gte-multilingual-reranker-base | 20 | 13 | 1 | 1.470 | 1.485 |

Median über 5 Fragen.

| Reranker | Quellen | bis `Sources` s | Zählaufrufe | Zählen gesamt s | erstes `Delta` s | `Done` s |
|---|---|---|---|---|---|---|
| bge-reranker-v2-m3 | 8 | 3,18 | 8 | 0,02 | 3,72 | 3,97 |
| gte-multilingual-reranker-base | 8 | 1,46 | 8 | 0,02 | 2,00 | 2,28 |

- **Zielwerte auf dem M6:** Quellenliste 3,18 s ≤ 10 s, erstes Wort 3,72 s ≤ 60 s. Erfüllt mit großem Abstand.
- **Vergleich mit den bekannten Werten für 20 Kandidaten mit bge:**
  - 4,96 s in ADR 0183 und 6,2 bis 6,8 s unter Last (`kb-models/BERICHT.md`).
  - Auf dem M6 sind es 3,19 s Reranking, das sind 36 % weniger als 4,96 s.
  - Ursache: schnellerer Prozessor (ONNX Runtime auf der CPU, 8 Threads) und keine Fremdlast.
- **Trefferquote und Zitate (I44, nebenbei):**
  - bge mit 20 Kandidaten: rel unter `Sources` 86,5 %, auf Platz 1 84,6 %.
  - gte mit 20 Kandidaten: 92,3 % bzw. 82,7 %.
  - Zitate auf einer rel-Passage 85,2 %, Antworten mit Zitat 90,4 % (52 Antworten, Stufe Schnell).
  - Server mit `-ngl all`, `-ngld all`.
  - Volle Ausgabe in `~/ragoxide-mess/i45-mac.txt`.

## C28-mac und C30: Embedder und Reranker

C28: `cargo test --release --locked -p kb-models --test real_models c28 -- --nocapture`.

> Ladezeit embeddinggemma-2: 0.33 s; bge-reranker-v2-m3: 0.37 s; gte-multilingual-reranker-base: 0.25 s
> C28: Fremdlast vorher 6 %; embed_query während embed_documents: [95.0, 16.0, 128.0, 21.0, 54.0] ms (max 128 ms); rerank 20 allein 2.49 s, während embed_documents 3.04 s
> test c28_a_query_runs_before_waiting_chunks ... ok

Die Fremdlast lag unter 20 %. Damit galt die Grenze von 0,5 s (ADR 0186), der Test war grün mit höchstens 128 ms.

C30: `measure-models <Variante> <Threads>`. Speicher ist `phys_footprint` mit Spitze.

| Variante | Threads | Laden | `embed_query` Median | `embed_documents` (32 × 400 Token) | 2.048 Token | `rerank` 5 / 10 / 20 | Speicher nach Laden / Spitze |
|---|---|---|---|---|---|---|---|
| embedder | 8 | 0,32 s | 12,0 ms | 8,64 Chunks/s | 868 ms | – | 0,52 / 1,37 GB |
| reranker (bge) | 8 | 0,37 s | – | – | – | 0,62 / 1,27 / 2,50 s | 1,49 / 1,52 GB |
| fallback (gte) | 8 | 0,29 s | – | – | – | 0,31 / 0,62 / 1,22 s | 0,96 / 1,00 GB |
| both (Embedder + bge) | 8 | 0,68 s | 11,9 ms | 8,68 Chunks/s | 940 ms | 0,62 / 1,26 / 2,52 s | 1,90 / 2,75 GB |
| embedder | 4 | 0,33 s | 12,0 ms | 6,25 Chunks/s | 1.169 ms | – | 0,53 / 1,38 GB |
| reranker (bge) | 4 | 0,37 s | – | – | – | 0,76 / 1,55 / 3,09 s | 1,49 / 1,51 GB |
| fallback (gte) | 4 | 0,27 s | – | – | – | 0,32 / 0,65 / 1,29 s | 0,96 / 1,00 GB |
| both (Embedder + bge) | 4 | 0,68 s | 11,7 ms | 6,32 Chunks/s | 1.167 ms | 0,76 / 1,55 / 3,09 s | 1,91 / 2,75 GB |

## F-A3-mac: Parser

Es gibt kein `measure.ps1` für macOS. Ersatz ist ein Skript im Scratchpad nach dem Muster von `kb-parse/tools/measure.ps1`, nicht im Repo:

- je Korpusdatei zwei Aufrufe von `target/release/kb-parse-dump` nacheinander (erster und warmer Lauf, jeder mit eigenem Worker);
- die Dauer aus der Fehlerausgabe, die Seiten aus dem JSON;
- die Spitze des residenten Speichers (RSS) des Worker-Prozesses, alle 50 ms über `ps` abgefragt;
- dazu zwei Abbrüche im Amtsblatt.

Der Modellordner kam per `--model-dir`: je Parser-Eintrag ein symbolischer Link auf die Kopie von `models-v1`. Siehe Hinweis M2.

| Datei | Seiten | erster Lauf s | warmer Lauf s | s/Seite warm | Spitze Worker MB (RSS) |
|---|---|---|---|---|---|
| de-bgbl-1949-nr-02-wahlgesetz.pdf | 4 | 1,80 | 1,19 | 0,30 | 1.746 |
| de-bundestag-drucksache-01-00001.pdf | 17 | 5,17 | 5,17 | 0,30 | 2.295 |
| de-bundestag-plenarprotokoll-01-001.pdf | 8 | 5,58 | 5,59 | 0,70 | 2.957 |
| de-bundestag-plenarprotokoll-21-001.pdf | 44 | 7,57 | 7,91 | 0,18 | 3.793 |
| de-destatis-grunddaten-krankenhaeuser-2120611257005.xlsx | – | 0,80 | 0,80 | – | 418 |
| de-eu-amtsblatt-l-141-2013.pdf | 60 | 10,43 | 10,57 | 0,18 | 3.008 |
| de-grundgesetz-bundestag-gesetze-77abca2.md | – | 0,02 | 0,02 | – | – |
| de-gvbl-berlin-1954-s0293.jpg | 1 | 2,65 | 2,60 | 2,60 | 3.595 |
| de-gvbl-berlin-1954-s0295.jpg | 1 | 2,74 | 2,63 | 2,63 | 2.760 |
| de-wikipedia-bundestagswahl-2025-rev-271660576.html | – | 0,07 | 0,07 | – | – |
| de-zenodo-10409864-mustervertrag-datennutzung-v3-tracked-changes.docx | – | 0,04 | 0,04 | – | – |
| de-zenodo-10409864-mustervertrag-datennutzung-v3.docx | – | 0,04 | 0,04 | – | – |
| en-arxiv-2203-01017v2-tableformer.pdf | 16 | 3,53 | 3,55 | 0,22 | 2.580 |
| en-doclaynet-nasdaq-sanm-2004-p9.pdf | 1 | 1,68 | 1,64 | 1,64 | 1.637 |
| en-doclaynet-nyse-hni-2003-p48.pdf | 1 | 1,30 | 1,28 | 1,28 | 1.854 |
| en-docling-powerpoint-sample.pptx | – | 0,01 | 0,01 | – | – |
| en-docling-word-sample.docx | – | 0,01 | 0,01 | – | – |
| en-eu-esde-quarterly-review-ke0125067enn.pdf | 25 | 4,90 | 4,62 | 0,18 | 3.891 |
| en-eu-official-journal-l-141-2013.pdf | 60 | 11,05 | 11,06 | 0,18 | 3.079 |

Abbruch im Amtsblatt (60 Seiten): nach 3.000 ms Rückkehr nach 0,030 s, nach 10.000 ms nach 0,040 s. Beide Aufrufe endeten mit Code 1 (abgebrochen), wie erwartet.

- **Leere Felder bei md, html, docx und pptx:** Diese Aufrufe dauern unter 50 ms. Die Abfrage alle 50 ms erwischt den Worker dann nicht, die Spitze ist also nicht gemessen. Bei diesen Formaten ist sie klein; xlsx lag bei 418 MB.
- **RSS statt Speicherbedarf:** Die Spitze ist RSS. Darin stecken die per `mmap` geladenen ONNX-Modelle, ein Vergleich mit `PeakWorkingSet64` unter Windows ist nur grob möglich.
- **Hinweis M2 (Werkzeug):** `kb-parse-dump` verknüpft den Modellordner aus `RAGOXIDE_TEST_MODELS_DIR` mit `cmd /C mklink /J` (`kb-parse/src/bin/kb-parse-dump.rs:150`). Das gibt es nur unter Windows. Unter macOS scheitert jeder Aufruf mit „kb-parse-dump: No such file or directory (os error 2)“, so auch im ersten Lauf dieser Reihe (11:56, verworfen). Mit `--model-dir` auf einen selbst gebauten Ordner im Aufbau des Vertrags läuft es. Die Tests von kb-parse betrifft das nicht, sie verknüpfen außerhalb von Windows symbolisch. Nacharbeit an `kb-parse`, in B17 nicht geändert. Die Anleitung (Schritt 4) setzt die Variable voraus und muss entsprechend angepasst werden.

## J04-mac: MCP unter Last

Aufruf: `cargo test --locked -p kb-mcp --test load -- --nocapture`, Test-Profil (ADR 0149, 0293).

> J04 ask alone: 124.0 ms, longest gap 17.0 ms
> J04 get_document alone: 11.2 ms, longest gap 1.6 ms
> J04 list_documents alone: 20.4 ms, longest gap 3.9 ms
> J04: three requests answered in 133.9 ms, longest gap between ticks 19.0 ms
> J04: time check, load of other processes 19 %: … 18.989ms (limit 50ms)

Die gemessene Fremdlast war 19 %, unter 50 %. Damit galt die Zeitprüfung, der längste Abstand war 19,0 ms ≤ 50 ms.

## O19-mac, O20-mac: App ohne Modelle

Gemessen wurde die gebaute App (`target/release/bundle/macos/RagOxide.app`, ad hoc signiert) mit eigenem `HOME` und `TMPDIR` unter `~/ragoxide-mess/o-work`. Die Daten des Benutzers blieben unberührt.

- Start mit `open`, Beenden über `NSRunningApplication.terminate` (wie ⌘Q).
- „Fenster“: ab `open`, bis ein Fenster des Prozesses auf dem Bildschirm liegt (`CGWindowListCopyWindowInfo`, Ebene 0). Die Abfrage dauert selbst rund 0,1 s.
- „bereit“: bis die Zeile „ready after“ im Protokoll der App steht.
- „Beenden“: bis die Prozessliste leer ist.
- Speicher: `footprint` (`phys_footprint`).

**Punkt (a), 5 s nach dem ersten Start ohne Modelle:**

| Prozess | `phys_footprint` (Spitze) |
|---|---|
| `ragoxide` | 192,1 MB (194,5 MB) |
| `com.apple.WebKit.WebContent` | 33,8 MB (63,3 MB) |
| `com.apple.WebKit.GPU` | 15,8 MB (54,1 MB) |
| `com.apple.WebKit.Networking` | 4,7 MB (5,0 MB) |
| `kb-parse-worker`, `llama-server` | laufen nicht |
| **Summe** | **246,4 MB** |

Die Prozesse der WKWebView sind die drei WebKit-Prozesse, die mit dem Start neu dazukamen. In einem eigenen Start um 12:06 lief 6 s nach dem Start kein `kb-parse-worker`. Die Zeile „1 Prozess(e)“ in der Rohausgabe war ein Zählfehler des Skripts.

Der Wert an Punkt (a) ist nicht der Leerlaufwert nach O19 (Punkt (f), nach Laden und Entladen der Modelle). Der Vergleich mit 500 MB bleibt offen.

**Zeiten (O08, O20):**
- Erster Start mit neuem Datenordner und neuen Daten der Web-Ansicht: Fenster nach 372 ms, bereit nach 469 ms (Protokoll „ready after 186 ms“), Beenden 127 ms.
- Der allererste Start dieses Baus um 11:56 (frisch gebaut, Dateicache kalt) zeigte das Fenster nach 1.721 ms, bereit nach 1.870 ms. Dieser Lauf brach danach an einem Fehler im Messskript ab, die App habe ich per PID beendet.
- Zehn warme Starts:

| | Median | min | max |
|---|---|---|---|
| Fenster ab `open` | 242 ms | 235 ms | 272 ms |
| bereit (leer) ab `open` | 395 ms | 379 ms | 430 ms |
| „ready after“ laut Protokoll | 171 ms | 170 ms | 183 ms |
| Beenden bis Prozessliste leer | 160 ms | 143 ms | 169 ms |

Das Fenster erscheint in allen Läufen unter 2 s (O08).

**Größen (O20-mac):**
- `.app`: 305.833.151 Byte (298.680 KiB auf der Platte)
- `Contents/MacOS/ragoxide`: 239.146.448 Byte
- `Contents/MacOS/kb-parse-worker`: 44.708.656 Byte
- `Contents/MacOS/kb-llm-watchdog`: 601.296 Byte
- `Contents/Resources/llama-server/`: 20.237.926 Byte
- DMG: 114.662.620 Byte

**NICHT MESSBAR:** O19 (b) bis (f), O20 „bereit mit 1.000 Dokumenten“, erstes Laden der Hüllen und erneutes Laden nach dem Entladen, O48-mac ganz. Grund siehe oben: schnelle Stufe erst nach `models-1`, MCP erst nach `paket-o-mcp`.

## Summe im gemeinsamen Speicher und 16 GB (M8, ADR 0055, 0063, 0301, 0309)

Gerechnet wird mit dem residenten Speicher des Servers am Ende von F38-mac, das deckt Modell, Drafter, KV und Rechenpuffer ab. Dazu kommen Embedder und Reranker als `both` mit 8 Threads (Spitze `phys_footprint` 2,75 GB, C30) und die App mit WebKit an Punkt (a) (0,25 GB).

| Stufe | Server | + Embedder und bge | + App (a) | Summe | Metal-Zuwachs (`ioreg`) |
|---|---|---|---|---|---|
| Schnell (E2B + Drafter) | 3,60 GB | 2,75 GB | 0,25 GB | 6,6 GB | 1,77 GB |
| Ausgewogen (E4B + Drafter) | 5,62 GB | 2,75 GB | 0,25 GB | 8,6 GB | 3,47 GB |
| Gründlich (12B + Drafter) | 9,67 GB | 2,75 GB | 0,25 GB | 12,7 GB | 8,42 GB |

- **32 GB (M6):** Alle Stufen passen mit großem Abstand. Der freie Speicher sank nie unter 72 % (`memory_pressure`), die GPU-Grenze meldet 25.558 MiB frei für Metal.
- **16 GB (gerechnet, nicht gemessen):**
  - Schnell und Ausgewogen bleiben mit 6,6 und 8,6 GB deutlich unter 16 GB.
  - Gründlich braucht 12,7 GB. Neben macOS und anderen Programmen bleiben rund 3 GB, das ist knapp.
  - Die Metal-Puffer des 12B (rund 7,9 GiB laut Log, 8,4 GB laut `ioreg`) liegen unter der üblichen Grenze für Metal auf 16 GB (etwa zwei Drittel bis drei Viertel des Speichers, 10,7 bis 12 GB). Diese Grenze ist hier nicht gemessen.
  - Die Probe mit abgesenkter Grenze (`sudo sysctl iogpu.wired_limit_mb=<n>`, ADR 0309) braucht Administratorrechte und ist dem Inhaber vorbehalten. Sie ist nicht gemacht.
- Die Spitze von Embedder und Reranker (2,75 GB) tritt bei einer Eingabe mit 2.048 Token auf. Beim Antworten (Embedding der Frage, Reranking) liegt sie bei rund 1,9 bis 2,4 GB.

## Nicht gemessen und warum

- O19-mac (b) bis (f), O20-mac teilweise, O48-mac: NICHT MESSBAR (Grund oben).
- Probe mit abgesenkter GPU-Grenze (ADR 0309): Administratorrechte, Inhaber.
- E50 und D45 (nebenbei laut Anleitung, nicht B17): nicht gelaufen.
- Kaltstart des Antwortmodells (Dateicache kalt): nicht gemessen. Die Ladezeiten gelten für warmen Cache, wie F38 es verlangt.

## Aufräumen

- Nach jeder Reihe lief kein `llama-server` (`pgrep -l llama-server` leer). Eigene Server wurden per PID bzw. vom Programm beendet.
- Die App ist beendet. Ihr Datenordner liegt unter `~/ragoxide-mess/o-work` (Messdaten, außerhalb des Repos).
- Rohausgaben und Logs liegen in `~/ragoxide-mess/*.txt` und `~/ragoxide-mess/logs/`.
