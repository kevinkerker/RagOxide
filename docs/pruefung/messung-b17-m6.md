# Messprotokoll B17 auf dem Referenzgerät (MacBook Pro M6)

- **Datum:** 2026-12-26, erster Durchgang 11:11 bis 12:06, Nacharbeit 1 14:35 bis 16:55; Nacharbeit 2 (O48 (2) nach dem Fix gegen App Nap) 2026-12-26 23:59 bis 2026-12-27 01:00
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
| Nacharbeit: F38 Schnell | 14:35 | 1,19 3,66 4,96 | 80 % | rund 60 s | 1,20 3,38 4,80 |
| Nacharbeit: erster App-Start (a) | 14:36 | 1,20 3,38 4,80 | 80 % | 7 s | – |
| Nacharbeit: Einlesen Korpus | 14:36 | 1,18 3,34 4,78 | 80 % | 3.153 s | 3,34 5,43 6,87 |
| Nacharbeit: O19 (b) bis (f) | 15:34 | 3,34 5,43 6,87 | 79 % | 13 min | 1,27 1,89 3,89 |
| Nacharbeit: O48 | 15:47 | 1,27 1,89 3,89 | 77 % | 60 min | – |
| Nacharbeit: O20 mit 1.000 Dokumenten | 16:47 | 1,19 1,49 1,66 | 78 % | 7 min | – |
| Nacharbeit 2: O48 (2) ohne Drosselung | 23:59 | 1,36 2,65 3,49 | 77 % | 61 min | 3,42 2,55 2,05 (vor Runde 11) |

Die Programme messen die CPU-Fremdlast jeweils selbst: F38 vor den Stufen 8 bis 13 %, C30 5 bis 13 %, C28 6 %, J04 19 %. Die 15-Minuten-Last vor F38 (10,8) stammt noch vom Spiel. Die Kurzzeitlast lag unter 4, die Stichproben während der Anfragen bei 8 bis 13 %. Auffällig hohe Werte gab es im ersten Durchgang keine. In der Nacharbeit wartete das Skript ab rund 12:30 bis 14:35, bis die 1-Minuten-Last unter 4 lag (D51- und B14-Prüfungen liefen). Vor O19 (b) bis (f) lag die 15-Minuten-Last noch bei 6,9 (Nachwirkung von Einlesen und anderen Läufen), die 1-Minuten-Last bei 3,3. Die Load nach I45 und F-A3 (5,5 bzw. 6,8) kommt von den eigenen Läufen (8 Threads).

## Ergebnisse je Kriterium

| Kriterium | Messwert (Kurzfassung) | Zielwert | Urteil laut Bauer |
|---|---|---|---|
| F38-mac | alle Größen je Stufe gemessen (Tabelle unten), alle Schichten auf der GPU (36/36, 43/43, 49/49, Drafter je 5/5); Nachmessung Schnell: erster Text bei 881 Token 0,17 s (der Wert 0,72 s war ein Ausreißer), Urteil „ja“ aus dem Programm selbst | Messkriterium | erfüllt |
| I45-mac | bis `Sources` 3,18 s (bge, 20 Kandidaten), erstes Wort 3,72 s, `Done` 3,97 s | 10 s / 60 s (ADR 0078, 0083) | erfüllt |
| C28-mac | `embed_query` während `embed_documents` höchstens 128 ms bei 6 % Fremdlast; `rerank` 20 allein 2,49 s, während `embed_documents` 3,04 s | 0,5 s (ADR 0186) | erfüllt |
| F-A3-mac | 0,18 bis 0,70 s je Seite bei PDFs mit Text, 2,6 s je Bildseite, Spitze des Workers bis 3,9 GB RSS, Abbruch 0,03 bis 0,04 s | keine Zielwerte | erfüllt (gemessen); Hinweis M2 |
| J04-mac | längster Abstand der Ticks 19,0 ms, Fremdlast 19 %, Test-Profil | 50 ms bis 50 % Last (ADR 0293) | erfüllt |
| O19-mac | App + WebKit: (a) 253 MB, (b) 274 MB, (c) 2.236 MB, (d) 2.269 MB (+ `llama-server` 308 MB), (e) 769 MB, (f) 874 MB | 500 MB an Punkt (f) | gemessen; **Leerlauf 874 MB, 374 MB über 500 MB** |
| O20-mac | Fenster warm im Median 242 ms (leer) bzw. 264 ms (1.019 Dokumente), bereit 395 ms bzw. 571 ms, Beenden 160 ms bzw. 132 ms; erstes Laden der Hüllen rund 0,4 bis 0,7 s, erneutes Laden nach dem Entladen 0,65 s (Median, ohne Drosselung); Größen gemessen | Messkriterium (O08: 2 s) | gemessen |
| O48-mac | (1) Speicher nach dem Entladen 583 bis 838 MB statt 193 MB vor dem ersten Laden (ADR 0325); (2) ohne Drosselung: Suche warm 1,47 s, erste nach dem Entladen 2,12 s (Median aus zehn), Anteil des Ladens 0,65 s | Messkriterium | gemessen |
| Summe und 16 GB (M8, ADR 0309) | Schnell 6,6 GB, Ausgewogen 8,6 GB, Gründlich 12,7 GB (Rechnung unten); mit dem Parser-Worker beim Einlesen bis 3,9 GB mehr | Stufen, 16 GB | gerechnet; Gründlich auf 16 GB knapp |

**Erster Durchgang:** O19 (b) bis (f), Teile von O20 und O48 waren NICHT MESSBAR (schnelle Stufe erst nach `models-1`, MCP erst nach `paket-o-mcp`). Seit dem Merge von `main` (Release `models-1`, MCP in der App) sind sie in der Nacharbeit gemessen, Abschnitt „Nacharbeit: O19-mac, O20-mac, O48-mac mit Modellen“.

**Befund B1 (app), aus O48-mac, Ursache und Fix:** In der Nacharbeit 1 dauerte nach dem ersten Entladen jede Suche über die App rund zehnmal so lang (warm 12 bis 16 s, erste nach dem Entladen 20,5 s). Die Ursache war nicht das Entladen, sondern **App Nap**: macOS drosselte die untätige App im Hintergrund, weil sie keine Aktivität von `NSProcessInfo` hielt, und MCP-Anfragen heben App Nap nicht auf (Gegenproben im zweiten Prüfdurchgang, `docs/pruefung/messung-b17-m6-pruefung-2.md`, Abschnitt 5). **Fix** auf `main` (`3350ad7`, ADR 0324, Prüfung `docs/pruefung/app-nap-b1.md` PASS): Die App hält während Suche, Antwort, Abgleich und Einlesen eine Aktivität. Nach dem Fix ist die erste Suche nach dem Entladen 2,12 s (Median), warm 1,47 s (Nacharbeit 2, unten). **Speicher nach dem Entladen:** `ragoxide` behält rund 400 bis 650 MB mehr als vor dem ersten Laden. Der Inhaber hat das als Effekt des Allokators hingenommen (ADR 0325). Daher liegt der Leerlauf an O19 (f) bei 874 MB, über 500 MB.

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
- **Hinweis M1 (Messprogramm):** Der Teil „Alle Schichten auf der GPU (Log)“ von `measure-llm` meldete je Stufe „unbekannt“ und „(Server nach 300 s nicht bereit oder beendet)“. Er wartete je Stufe die vollen 300 s, weil die erwartete Zeile nie kam; von den 1.054 s der Reihe entfallen damit 3 × 300 s auf dieses Warten. Ursache in `gpu_log` (`kb-llm/examples/measure.rs:401-467`):
  - Der eigene Bau `b12359` meldet die Bereitschaft als „listening on http://…“, nicht als „server is listening“.
  - Bei der Standard-Ausführlichkeit schreibt er die Zeilen „offloaded N/M layers“ und „buffer size“ nicht.
  - Ersatzweise habe ich den Server je Stufe einmal mit den Argumenten aus `kb-llm/src/server.rs` (`arguments`) und `-lv 4` gestartet. Das Log ist oben ausgewertet. Er wurde per PID beendet, danach lief kein `llama-server` mehr.
  - Behoben in der Nacharbeit (Commit `bb254b1`): `gpu_log` setzt `-lv 4`, erkennt „listening on“ und „server is listening“ und urteilt ohne Bereitschaft „unbekannt (Server nicht bereit)“. Die Nachmessung der Stufe Schnell (unten) zeigt das Urteil aus dem Programm selbst. Damit ist Hinweis H1 aus `messprogramme-macos.md` eingetreten: Das Programm sagt „unbekannt“ statt „ja“, ein falsches „ja“ gab es nicht.

### Nachmessung Stufe Schnell (Nacharbeit, 14:35)

Aufruf: `target/release/examples/measure-llm 8 fast` mit dem behobenen `gpu_log` (Commit `bb254b1`). Fremdlast vorher 3,4 %, während 4,4 %. Rohdaten: `~/ragoxide-mess/b17-roh-2/f38-fast-2.txt`.

| Messgröße | erster Durchgang | Nachmessung |
|---|---|---|
| Laden ohne / mit Drafter | 0,47 / 0,68 s | 0,42 / 0,64 s |
| erster Text bei 881 Token | 0,72 s | **0,17 s** |
| Erzeugung bei 881 Token | 127,7 Token/s | 137,4 Token/s |
| erster Text bei 3.313 Token | 0,44 s | 0,36 s |
| Erzeugung bei 3.313 Token | 129,5 Token/s | 134,8 Token/s |
| Nachlauf nach Abbruch beim Lesen / Schreiben | 0,03 / 0,02 s | 0,04 / 0,02 s |
| resident nach dem Laden / am Ende | 3,53 / 3,60 GB | 3,53 / 3,60 GB |
| Metal-Zuwachs (`ioreg`) | +1,77 GB | +1,80 GB |
| Alle Schichten auf der GPU (Log), Urteil des Programms | unbekannt (M1) | **ja** (36/36, Drafter 5/5) |

Der Wert 0,72 s im ersten Durchgang war ein Ausreißer, wohl die erste Anfrage nach dem Laden (Metal-Pipelines); die Prüfung maß 0,18 s, die Nachmessung 0,17 s. Für das Kriterium gilt 0,17 s. Die übrigen Werte weichen um weniger als 10 % ab.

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
- **Vergleich mit dem Antwortmodell (`kb-llm/BERICHT.md`, F38 unter Windows mit CPU):** Dort kam der erste Text bei 3.313 Token Prompt nach 7,98 s (E2B), bei 881 Token nach 2,51 s. Hier vergehen von `Sources` bis zum ersten `Delta` 0,54 s (3,72 − 3,18 s) bei acht vollen Quellen, davon 0,02 s Zählen. Das passt zu F38-mac (erster Text 0,44 s bei 3.313 Token) und liegt weit über 25 % unter dem Wert unter Windows; Ursache Metal statt CPU (ADR 0301).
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
- **Hinweis M2 (Werkzeug, behoben in `bb254b1`):** `kb-parse-dump` verknüpft den Modellordner aus `RAGOXIDE_TEST_MODELS_DIR` mit `cmd /C mklink /J` (`kb-parse/src/bin/kb-parse-dump.rs:150`). Das gibt es nur unter Windows. Unter macOS scheitert jeder Aufruf mit „kb-parse-dump: No such file or directory (os error 2)“, so auch im ersten Lauf dieser Reihe (11:56, verworfen). Mit `--model-dir` auf einen selbst gebauten Ordner im Aufbau des Vertrags läuft es. Die Tests von kb-parse betrifft das nicht, sie verknüpfen außerhalb von Windows symbolisch. Behoben in der Nacharbeit: außerhalb von Windows legt `kb-parse-dump` symbolische Links an und entfernt sie danach (Test `a16_the_dump_program_links_the_model_release_outside_windows` in `kb-parse/tests/office.rs`, Gegenprobe mit dem alten Code rot). Die Werte oben sind mit `--model-dir` gemessen, also unabhängig davon.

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
- Der allererste Start dieses Baus um 11:56 (frisch gebaut, Dateicache kalt) zeigte das Fenster nach 1.721 ms, bereit nach 1.870 ms; die Rohausgabe ist überschrieben. In der Nacharbeit neu gemessen mit dem neuen Bau, Rohdaten behalten: erster Start nach dem Bau 1.666 ms bis zum Fenster, 1.742 ms bis bereit (Abschnitt Nacharbeit).
- Zehn warme Starts:

| | Median | min | max |
|---|---|---|---|
| Fenster ab `open` | 242 ms | 235 ms | 272 ms |
| bereit (leer) ab `open` | 395 ms | 379 ms | 430 ms |
| „ready after“ laut Protokoll | 171 ms | 170 ms | 183 ms |
| Beenden bis Prozessliste leer | 160 ms | 143 ms | 169 ms |

Das Fenster erscheint in allen Läufen unter 2 s (O08).

**Größen (O20-mac), erster Bau (ohne MCP):**
- `.app`: 305.833.151 Byte (298.680 KiB auf der Platte)
- `Contents/MacOS/ragoxide`: 239.146.448 Byte
- `Contents/MacOS/kb-parse-worker`: 44.708.656 Byte
- `Contents/MacOS/kb-llm-watchdog`: 601.296 Byte
- `Contents/Resources/llama-server/`: 20.237.926 Byte
- DMG: 114.662.620 Byte

**Größen des Baus der Nacharbeit 2** (nach dem Merge von `main`, mit `ragoxide-mcp` und dem Fix gegen App Nap):
- `.app`: 307.314.619 Byte (300.128 KiB auf der Platte)
- `Contents/MacOS/ragoxide`: 239.710.688 Byte
- `Contents/MacOS/ragoxide-mcp`: 916.992 Byte
- `Contents/MacOS/kb-parse-worker`: 44.708.656 Byte
- `Contents/MacOS/kb-llm-watchdog`: 601.296 Byte
- `Contents/Resources/llama-server/`: 20.237.926 Byte
- DMG: 115.207.408 Byte

**Erster Durchgang:** O19 (b) bis (f), O20 „bereit mit 1.000 Dokumenten“, das Laden der Hüllen und O48-mac waren hier NICHT MESSBAR; gemessen in der Nacharbeit (nächster Abschnitt).

## Nacharbeit: O19-mac, O20-mac, O48-mac mit Modellen

- **Bau:** App aus dem Branch nach dem Merge von `main` (`7b27a92`: Release `models-1` in `models.toml`, MCP in der App), `app/bundle/build-macos.sh`, mit `ragoxide-mcp` im Bundle.
- **Umgebung der App:** eigenes `HOME` und `TMPDIR` unter `~/ragoxide-mess/o2`, die Daten des Benutzers blieben unberührt.
- **Modelle:** Die Dateien der Grundausstattung und von Ausgewogen (`embeddinggemma-2`, `bge-reranker-v2-m3`, `gemma-4-e2b` mit Drafter, `gemma-4-e4b` mit Drafter, die vier Parser-Einträge) lagen als APFS-Klon (`cp -c`) unter `<Daten>/models/<id>/<path>`. Ihre Prüfsummen sind die aus `models.toml`: Die Parser-Prüfsummen von `models-1` stimmen mit der geprüften Kopie überein. Die App prüft sie selbst (`missing`), die Stufen waren bereit.
- **Dokumente:** Die Kopie von `corpus/documents` (19 Dateien) ist als überwachter Ordner direkt in die Einstellungen der Datenbank eingetragen (`settings.watched_folders`, wie es `add_folder` speichert, ohne Ordnerdialog). Die App las sie beim nächsten Start selbst ein.
- **MCP:** Schalter `mcp.json` `{"enabled":true}` im Datenordner.
- **Suche und Frage:** über `ragoxide-mcp` (Werkzeuge `search` mit 8 Treffern und `ask` mit `level`). O19 und O48 nennen „eine Suche“ und „eine Frage“, nicht den Weg. Die Oberfläche war dabei offen, aber ungenutzt: Der Speicher der WebKit-Prozesse entspricht deshalb einem Fenster ohne Suchergebnisse.
- **Speicher:** `phys_footprint` je Prozess (`footprint`); WebKit sind die drei WebKit-Prozesse, die mit dem Start der App dazukamen.
- **Skript und Rohdaten:** `o2.py` (Scratchpad); Rohausgabe, Protokoll der App und F38-Nachmessung unter `~/ragoxide-mess/b17-roh-2/`.

### Erster Start nach dem Bau (Rohdaten behalten)

Neuer Datenordner, ohne Modelle, 14:36: Fenster nach 1.666 ms, bereit nach 1.742 ms ab `open` (Protokoll „ready after 187 ms“), Beenden 133 ms. Punkt (a) 5 s danach: `ragoxide` 190,4 MB, WebKit 24,3 + 33,9 + 4,7 MB, Summe 253,3 MB. Kein Worker, kein Server.

### Einlesen

- 19 Korpusdateien: alle `indexed`, nach 3.153 s. Das ist langsam. Die Last stieg während des Einlesens auf eine 15-Minuten-Last von 6,9 (andere Prüfläufe), die Zeit ist kein Messkriterium und nicht wiederholt.
- 1.000 erzeugte Markdown-Dateien (Abschnitte des Grundgesetzes) dazu: alle 1.019 `indexed` nach 371 s.

### O19-mac: Messpunkte

| Punkt | `ragoxide` | WebKit (3 Prozesse) | `kb-parse-worker` | `llama-server` (+ Wächter) | App + WebKit | alle |
|---|---|---|---|---|---|---|
| (a) nach dem Start ohne Modelle | 190,4 MB | 62,9 MB | – | – | 253,3 MB | 253,3 MB |
| (b) mit Grundausstattung nach dem Start | 189,9 MB | 84,4 MB | – | – | 274,2 MB | 274,2 MB |
| (c) nach einer Suche (2,24 s) | 2.160,3 MB | 75,7 MB | – | – | 2.235,9 MB | 2.235,9 MB |
| (d) nach einer Frage in Schnell (8,86 s, 2 Zitate) | 2.198,9 MB | 69,9 MB | – | 307,7 MB (+1,3 MB) | 2.268,8 MB | 2.577,7 MB |
| (e) nach einer Frage in Ausgewogen (7,12 s, 3 Zitate) und 6 min Leerlauf | 698,8 MB | 69,9 MB | – | – | 768,7 MB | 768,7 MB |
| (f) nach einer Suche (20,6 s, gedrosselt durch App Nap, Befund B1) und 6 min Leerlauf | 804,2 MB | 69,9 MB | – | – | 874,1 MB | 874,1 MB |

- **Arbeitsspeicher im Leerlauf ohne geladenes Antwortmodell (ADR 0007), Punkt (f):** 874 MB, also 374 MB über 500 MB.
  - Ursache: `ragoxide` behält nach dem Entladen von Embedder und Reranker rund 600 MB mehr als vor dem ersten Laden (804 statt 190 MB).
  - Dazu der Tokenizer des Chunkers (rund 32 MB laut F-O3) und der Index.
  - Hingenommen nach ADR 0325 (Allokator), siehe Befund B1 und O48.
- **Belegung mit geladenen Modellen, Punkt (c):** 2,24 GB.
- `llama-server` hat ein `phys_footprint` von 308 MB, weil die Modelldatei gemappt ist (siehe F38-mac: resident 3,6 GB mit E2B). Nach 6 min Leerlauf war er beendet (ADR 0170).
- Der Parser-Worker lief an keinem Messpunkt, er arbeitet nur beim Einlesen.
- **Metal bei `llama-server` (Punkt (d)):** Das Log des Servers in der App ist nicht ausgewertet. Für die Belegung durch Metal gilt F38-mac (gleiches Modell, gleiche Argumente aus `kb-llm`): E2B mit Drafter 1.486 MiB Modellpuffer `MTL0_Mapped` plus 42 MiB KV und 202 MiB Rechenpuffer, Zuwachs laut `ioreg` +1,77 GB.

### O48-mac: Entladen

(1) Freigabe, Speicher von `ragoxide` (`phys_footprint`). Nutzung ist eine Suche über MCP (Embedding und Reranking von 20 Kandidaten), dann folgten 330 s Leerlauf.

| Runde | vor dem Laden / nach dem Entladen davor | nach der Nutzung | nach dem Entladen |
|---|---|---|---|
| 1 | 192,7 MB (vor dem ersten Laden) | 2.193,1 MB | 717,1 MB |
| 2 | 717,1 MB | 1.418,1 MB | 837,5 MB |
| 3 | 837,5 MB | 1.108,6 MB | 583,4 MB |

Das Fallenlassen gibt den Speicher nicht ganz frei: Nach dem Entladen bleiben 390 bis 645 MB mehr als vor dem ersten Laden. Über drei Runden wächst er nicht stetig (717, 838, 583 MB). Auffällig: Nach dem erneuten Laden liegt der Bedarf bei 1,1 bis 1,4 GB statt 2,2 GB beim ersten Laden. Der Inhaber hat den Speicher nach dem Entladen als Effekt des Allokators hingenommen (ADR 0325); F-O16 (3) bleibt Kandidat für später. Die geringeren 1,1 bis 1,4 GB nach dem erneuten Laden in den Runden 2 und 3 fielen in die Zeit der Drosselung durch App Nap (Befund B1).

(2) Wartezeit bis zur Quellenliste: Dauer des Werkzeugs `search` (Embedding, hybride Suche, Reranking von 20 Kandidaten, 8 Treffer), immer dieselbe Suche.

**Ohne Drosselung (Nacharbeit 2, gültige Messung).**
- Bau aus dem Branch nach dem Merge von `main` mit dem Fix gegen App Nap (`35e0beb`, ADR 0324), ohne Startargument wie `-NSAppSleepDisabled`.
- Datenordner als APFS-Klon von `o2` (`~/ragoxide-mess/o3`), Bibliothek zurück auf die 19 Korpusdateien wie in Nacharbeit 1.
- App mit eigenem `HOME`, gestartet mit `open -g`, also im Hintergrund. Vorn war eine andere App, so wie Nutzer die App über MCP verwenden. Gesteuert nur über die eigene PID.
- Elf Runden zu je einer ersten und einer warmen Suche, dazwischen 330 s Leerlauf. Vor jeder Runde wartete das Skript, bis die 1-Minuten-Last unter 4 lag (vor Runde 2 waren das 270 s, der Leerlauf war entsprechend länger).
- Kein Tart-VM lief (`tart list`). Ein erster Versuch um 23:50 lief bei einer Last von 5,5 (paralleler Testlauf eines anderen Agenten). Ich habe ihn nach zwei Runden verworfen (Rohdaten `o3-run-abgebrochen.txt`: 3,99 / 2,58 s und 3,41 / 2,82 s).

| Runde | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 |
|---|---|---|---|---|---|---|---|---|---|---|---|
| erste Suche (Runde 1: erstes Laden, sonst nach dem Entladen), ms | 2.402 | 1.875 | 2.111 | 2.157 | 2.120 | 2.128 | 2.121 | 2.104 | 2.104 | 2.308 | 2.182 |
| warme Suche direkt danach, ms | 2.039 | 1.476 | 1.469 | 1.468 | 1.469 | 1.481 | 1.473 | 1.469 | 1.472 | 1.560 | 1.468 |
| Differenz (Anteil des Ladens), ms | 363 | 399 | 643 | 689 | 651 | 647 | 648 | 635 | 632 | 748 | 714 |
| 1-Minuten-Last vor der Runde | 1,49 | 3,09 | 1,04 | 1,04 | 1,36 | 1,48 | 1,26 | 1,13 | 1,35 | 3,79 | 3,42 |

| | Median | min | max |
|---|---|---|---|
| warm vor dem Entladen (Runden 1 bis 10) | 1.473 ms | 1.468 ms | 2.039 ms |
| erste Suche nach dem Entladen (Runden 2 bis 11) | 2.121 ms | 1.875 ms | 2.308 ms |
| Anteil des Ladens von Embedder und Reranker (Runden 2 bis 11) | 648 ms | 399 ms | 748 ms |

- **Abstand zu 10 s (ADR 0078):** Auch die erste Suche nach dem Entladen bleibt mit 2,1 s weit unter 10 s. Das Neuladen kostet rund 0,65 s, das ist die nach ADR 0245 bewusst angenommene Folge.
- Die Fremdlast stand vor jeder Runde unter 4, meist zwischen 1,0 und 1,5. Runde 1 ist warm langsamer (2,04 s), wohl die ersten Läufe der Sitzungen nach dem Start.
- Rohdaten: `~/ragoxide-mess/b17-roh-2/o3-run.txt`.

**Mit Drosselung durch App Nap (Nacharbeit 1, alter Bau vor ADR 0324, getrennt berichtet, nicht gültig für O48).** Rohdaten `o2-run.txt`, dieselbe Suche, zehn Runden, nur je eine warme Suche.

| | Runde 1 (erstes Laden) | Runden 2 bis 10 (nach dem Entladen), Median | min | max |
|---|---|---|---|---|
| erste Suche | 2,19 s | 20,53 s | 20,03 s | 20,70 s |
| warme Suche direkt danach | 1,47 s | 16,17 s | 12,11 s | 16,26 s |
| Anteil des Ladens (erste − warme) | 0,72 s | 4,42 s | 3,83 s | 8,57 s |

Einzelwerte: erste Suche 20.446, 20.703, 20.530, 20.550, 20.034, 20.449, 20.557, 20.513, 20.685 ms; warm 16.256, 16.188, 16.120, 16.235, 16.206, 16.173, 16.141, 16.070, 12.113 ms.

- Diese Werte messen die Drosselung der untätigen App durch App Nap, nicht das Entladen (Befund B1). Gegenprobe des Prüfers: Auch mit noch geladenen Modellen war die Suche nach 150 s Leerlauf langsam. Die Differenz „erste − warme“ (4,4 s) ist deshalb kein Anteil des Ladens.
- Abweichung vom Kriterium: nur neun erste Suchen nach dem Entladen und nur eine warme Suche vor dem Entladen (1,47 s). Beides ist in der Nacharbeit 2 behoben.
- Fremdlast: 1-Minuten-Last vor der Reihe 1,3.

### O20-mac: Zeiten mit Modellen und 1.000 Dokumenten

- Erstes Laden der Hüllen (Embedder und Reranker) bei der ersten Suche nach dem Start: rund 0,72 s Anteil, erste Suche 2,19 s.
- Erneutes Laden nach dem Entladen: rund 0,65 s Anteil (Median der Runden 2 bis 11 der Nacharbeit 2, ohne Drosselung, Fenster im Hintergrund). Erstes Laden in derselben Reihe 0,36 s. Der frühere Wert 4,4 s stand unter der Drosselung durch App Nap und ist ungültig.
- Mit 19 Dokumenten (O19, O48): „ready after“ 373 bis 388 ms, bereit 584 bis 610 ms und Fenster 227 bis 319 ms ab `open`.
- Zehn warme Starts mit 1.019 Dokumenten (16:48):

| | Median | min | max |
|---|---|---|---|
| Fenster ab `open` | 264 ms | 194 ms | 319 ms |
| bereit ab `open` | 571 ms | 524 ms | 594 ms |
| „ready after“ laut Protokoll | 370 ms | 368 ms | 379 ms |
| Beenden bis Prozess weg | 132 ms | 123 ms | 137 ms |

Leer (erster Durchgang, alter Bau) war „bereit“ nach 395 ms, „ready after“ 171 ms. Mit Bibliothek kommen rund 200 ms dazu, unabhängig von 19 oder 1.019 Dokumenten.

## Summe im gemeinsamen Speicher und 16 GB (M8, ADR 0055, 0063, 0301, 0309)

Gerechnet wird mit dem residenten Speicher des Servers am Ende von F38-mac, das deckt Modell, Drafter, KV und Rechenpuffer ab. Dazu kommen Embedder und Reranker als `both` mit 8 Threads (Spitze `phys_footprint` 2,75 GB, C30) und die App mit WebKit an Punkt (a) (0,25 GB).

| Stufe | Server | + Embedder und bge | + App (a) | Summe | Metal-Zuwachs (`ioreg`) |
|---|---|---|---|---|---|
| Schnell (E2B + Drafter) | 3,60 GB | 2,75 GB | 0,25 GB | 6,6 GB | 1,77 GB |
| Ausgewogen (E4B + Drafter) | 5,62 GB | 2,75 GB | 0,25 GB | 8,6 GB | 3,47 GB |
| Gründlich (12B + Drafter) | 9,67 GB | 2,75 GB | 0,25 GB | 12,7 GB | 8,42 GB |

- **Gegenprobe in der App (O19-mac (c) und (d)):** App mit geladenem Embedder und Reranker 2,24 bis 2,27 GB `phys_footprint`, das passt zu 2,75 GB Spitze plus 0,25 GB aus C30 und Punkt (a) als obere Schranke.
- **32 GB (M6):** Alle Stufen passen mit großem Abstand. Der freie Speicher sank nie unter 72 % (`memory_pressure`), die GPU-Grenze meldet 25.558 MiB frei für Metal.
- **16 GB (gerechnet, nicht gemessen):**
  - Schnell und Ausgewogen bleiben mit 6,6 und 8,6 GB deutlich unter 16 GB.
  - Gründlich braucht 12,7 GB. Neben macOS und anderen Programmen bleiben rund 3 GB, das ist knapp.
  - Die Metal-Puffer des 12B (rund 7,9 GiB laut Log, 8,4 GB laut `ioreg`) liegen unter der üblichen Grenze für Metal auf 16 GB (etwa zwei Drittel bis drei Viertel des Speichers, 10,7 bis 12 GB). Diese Grenze ist hier nicht gemessen.
  - Die Probe mit abgesenkter Grenze (`sudo sysctl iogpu.wired_limit_mb=<n>`, ADR 0309) braucht Administratorrechte und ist dem Inhaber vorbehalten. Sie ist nicht gemacht.
- Die Spitze von Embedder und Reranker (2,75 GB) tritt bei einer Eingabe mit 2.048 Token auf. Beim Antworten (Embedding der Frage, Reranking) liegt sie bei rund 1,9 bis 2,4 GB.
- **Nicht eingerechnet: der Parser-Worker.** F38-mac verlangt nur Antwortmodell, Embedder und Reranker. Beim Einlesen von PDFs und Bildern belegt `kb-parse-worker` aber bis 3,9 GB RSS (F-A3-mac). Laufen Einlesen und eine Antwort in Gründlich gleichzeitig, sind es rund 12,7 + 3,9 = 16,6 GB: **Dann reichen 16 GB nicht.** Auch Ausgewogen mit Einlesen (rund 12,5 GB) lässt auf 16 GB kaum Platz für System und andere Programme.

## Nicht gemessen und warum

- O19-mac (b) bis (f), O20-mac und O48-mac sind in der Nacharbeit gemessen. Suche und Frage liefen über MCP, nicht über die Oberfläche; Werte für eine Suche über die Oberfläche (WebKit mit Ergebnissen) sind MANUELL und gehören auf die Checkliste des Inhabers (ADR 0323), falls der Prüfer sie verlangt.
- Befund B1: Die Ursache ist App Nap, behoben auf `main` (ADR 0324). Der Speicher nach dem Entladen ist hingenommen (ADR 0325).
- Probe mit abgesenkter GPU-Grenze (ADR 0309): Administratorrechte, Inhaber.
- E50 und D45 (nebenbei laut Anleitung, nicht B17): nicht gelaufen.
- Kaltstart des Antwortmodells (Dateicache kalt): nicht gemessen. Die Ladezeiten gelten für warmen Cache, wie F38 es verlangt.

## Aufräumen

- Nach jeder Reihe lief kein `llama-server` (`pgrep -l llama-server` leer). Eigene Server wurden per PID bzw. vom Programm beendet.
- Die App ist beendet. Ihre Datenordner liegen unter `~/ragoxide-mess/o-work` und `~/ragoxide-mess/o2` (Messdaten, außerhalb des Repos; die Modelle dort sind APFS-Klone).
- Rohausgaben und Logs liegen in `~/ragoxide-mess/*.txt` und `~/ragoxide-mess/logs/`.
