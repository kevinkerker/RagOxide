# Prüfbericht Messung B17 auf dem M6, erster Durchgang

- **Datum:** 2026-12-26, 12:09 bis 12:25
- **Gegenstand:** Branch `mac-messung-b17` (Commits `c912ac5`, `e156dc0`, Basis `main` bei `1293101`), Protokoll `docs/pruefung/messung-b17-m6.md`, B17-Zeilen in `app/BERICHT.md`, `kb-llm/BERICHT.md`, `kb-llm/README.md`, `kb-mcp/BERICHT.md`, `kb-models/BERICHT.md`, `kb-parse/BERICHT.md`, `kb-rag/README.md`, dazu die Texte in `c912ac5`.
- **Maßstab:** F38-mac (`docs/abnahme-kb-llm.md`), C28-mac (`docs/abnahme-kb-models.md`), F-A3-mac (`docs/abnahme-kb-parse.md`), J04-mac (`docs/abnahme-kb-mcp.md`), I45-mac (`docs/abnahme-kb-rag.md`), O19/O20/O48-mac (`docs/abnahme-app.md`), Abschnitt „Messungen auf dem Referenzgerät“ in `docs/mac-release-plan.md` (Liste nach T07-mac), Messanleitung `analyse/messanleitung-b17-m6.md` (Projekt-Memory), ADR 0078, 0083, 0186, 0293, 0300, 0301, 0309, 0320.
- **Prüfer:** unabhängig nach ADR 0011, hat weder gebaut noch gemessen und nichts korrigiert.
- **Belege:** Rohausgaben unter `~/ragoxide-mess` (`f38-mac.txt`, `gpu-mac.txt`, `logs/gpu-*.log`, `i45-mac.txt`, `c30-mac.txt`, `c28-mac.txt`, `fa3-mac.txt`, `j04-mac.txt`, `o-mac.txt`, `logs/gate-*.log`, `logs/series*.log`), Skripte des Messers (`gate.sh`, `series.sh`, `gpu.sh`, `fa3.py`, `o-mac.sh`) im Scratchpad der Sitzung.

## Urteil je Kriterium

| Kriterium | Urteil | Begründung, Reproduktion |
|---|---|---|
| F38-mac | **FAIL** (nur Protokoll, Messwerte belegt) | Alle Werte der Tabelle stimmen mit `f38-mac.txt` und `logs/gpu-*.log` überein, auch die Summen der Puffer (MTL0_Mapped 1.486 / 2.963 / 7.205 MiB, KV 42 / 120 / 560 MiB, Rechenpuffer 202 / 245 / 350 MiB, Schichten 36/36, 43/43, 49/49, Drafter 5/5). Zwei Aussagen im Protokoll sind falsch, siehe P1 und P2. Dazu macht das Messprogramm im Paket den Teil „alle Schichten auf der GPU“ nicht wiederholbar (M1), was F38 ausdrücklich prüft. |
| I45-mac | PASS | Werte stimmen mit `i45-mac.txt`. Zielwerte richtig zitiert (10 s ADR 0078, 60 s ADR 0083), 3,18 s und 3,72 s weit darunter. Vergleich mit 4,96 s (−36 %, nachgerechnet) und 6,2 bis 6,8 s mit Ursache. Hinweis H3 zu Lücken in den Berichten. |
| C28-mac | PASS | `c28-mac.txt`: Fremdlast 6 %, `embed_query` max 128 ms ≤ 0,5 s (ADR 0186, Grenze gilt unter 20 % Last), Test grün; `rerank` 20 allein 2,49 s, während `embed_documents` 3,04 s. Eigene Stichprobe bestätigt (unten). |
| F-A3-mac | PASS | `fa3-mac.txt` deckt die Tabelle; Seiten je Sekunde nachgerechnet (z. B. 10,57 s / 60 = 0,18). Keine Zielwerte. Abweichung von der Anleitung (RSS-Abfrage alle 50 ms statt `time -l`) ist offen benannt, ebenso die leeren Felder unter 50 ms. |
| J04-mac | PASS | `j04-mac.txt`: Test-Profil (ADR 0149), Fremdlast 19 % < 50 %, längster Abstand 18,989 ms ≤ 50 ms (ADR 0293). Eigene Stichprobe bestätigt. |
| O19-mac (a) | PASS | `o-mac.txt`: 192,1 + 15,8 + 33,8 + 4,7 = 246,4 MB, nachgerechnet. Zutreffend, dass (a) nicht der Wert für den Vergleich mit 500 MB ist. |
| O19-mac (b) bis (f) | NICHT TESTBAR | Begründung zutreffend, siehe Abschnitt 3. |
| O20-mac | PASS für den gemessenen Teil; Rest NICHT TESTBAR | Mediane aus den zehn Läufen nachgerechnet (242 / 394,5 / 171 / 159,5 ms), Größen stimmen. Der Wert des allerersten Starts (1.721 ms) ist ohne Rohdaten, siehe H4. „Bereit mit 1.000 Dokumenten“, erstes und erneutes Laden der Hüllen: NICHT TESTBAR, Begründung zutreffend. |
| O48-mac | NICHT TESTBAR | Begründung zutreffend, siehe Abschnitt 3. |
| Summe und 16 GB (M8, ADR 0309) | PASS für die Rechnung; Widerspruch P1 | Rechnung im Detailabschnitt nachvollzogen (Abschnitt 5). Die Ergebnistabelle nennt andere Zahlen (P1). |
| T07-mac-Liste (`docs/mac-release-plan.md`) | PASS mit Lücken wie angegeben | Alle sieben Punkte sind gemessen oder als NICHT MESSBAR begründet; die Probe mit abgesenkter GPU-Grenze ist dem Inhaber vorbehalten (ADR 0309) und im Protokoll als nicht gemacht genannt. |
| Texte in `c912ac5` | PASS | `app/bundle/build-llama-server.sh <out folder>` existiert und schreibt `<out folder>/llama-server`; `server_runtime_for_target` liegt in `kb-llm/src/platform.rs`. Nur Meldungs- und Doc-Kommentartext geändert. |

## Befunde am Protokoll

- **P1 Summe widersprüchlich.** Ergebnistabelle, Zeile „Summe und 16 GB“: „Schnell 6,4 GB, Ausgewogen 8,4 GB, Gründlich 12,4 GB“. Der Abschnitt „Summe im gemeinsamen Speicher“ rechnet 3,60 + 2,75 + 0,25 = 6,6, 5,62 + 2,75 + 0,25 = 8,6 (8,62) und 9,67 + 2,75 + 0,25 = 12,7 (12,67) GB. Richtig sind die Werte des Detailabschnitts; die Zeile der Ergebnistabelle ist zu korrigieren.
- **P2 Aussage zu M1 falsch.** Das Protokoll schreibt, der Teil „Log des Servers“ sei „sofort zurück“ gekommen und „die Gesamtzeit enthält keine 300 s“. Tatsächlich wartet `gpu_log` je Stufe die vollen 300 s: Der Server läuft, schreibt „listening on …“ statt „server is listening“, also endet die Schleife erst am Zeitlimit.
  - Beleg 1: F38-mac dauerte 1.054 s für drei Stufen; das passt zu 3 × 300 s plus rund 150 s Messung. Auch die 15-Minuten-Last fällt zwischen den Stufen so, wie es Abständen von rund 6 min entspricht.
  - Beleg 2, Reproduktion: `target/release/examples/measure-llm 8 fast` brauchte 338 s (12:12:56 bis 12:18:34). Um 12:14:27 lief der Server aus `gpu_log` (PID 20956) noch, `measure-llm` wartete. Am Ende stand wieder „(Server nach 300 s nicht bereit oder beendet)“.
  - Folge für die Messwerte: keine. Kein Wert stammt aus der Gesamtzeit. Der Satz im Protokoll ist zu streichen bzw. umzukehren; die B17-Zeilen in `kb-llm/BERICHT.md` und `kb-llm/README.md` enthalten die falsche Aussage nicht.

## Eigene Stichproben

Der Rechner war nicht ruhig: parallel lief `cargo test --workspace` in einem anderen Worktree (zwei Testprozesse mit je rund 100 % CPU). Kein fremder Modellserver lief. Lastwerte direkt vor bzw. aus den Programmen:

| Stichprobe | Zeit | Load (1/5/15) vorher | Fremdlast laut Programm | Ergebnis Prüfer | Wert Protokoll | Deutung |
|---|---|---|---|---|---|---|
| J04, 3 Läufe | 12:12 | 10,09 6,49 4,32 | 18 / 17 / 20 % | längster Abstand 9,5 / 18,2 / 13,4 ms, alle drei Antworten 147 / 147 / 166 ms, grün | 19,0 ms, 134 ms | bestätigt, deutlich unter 50 ms trotz höherer Last |
| C28 (`real_models c28`) | 12:12 | 9,21 6,43 4,32 | 22 % | `embed_query` max 123 ms; `rerank` 20 allein 2,55 s, während `embed_documents` 3,41 s; Test grün, Zeitgrenze wegen Last ≥ 20 % nicht geprüft | 128 ms; 2,49 / 3,04 s | bestätigt; die Abweichung beim Rerank unter Last (+12 %) passt zur höheren Fremdlast |
| C30 `reranker 8` | 12:12 | 8,51 6,45 4,38 | 17,5 % | `rerank` 5 / 10 / 20: 0,69 / 1,31 / 2,88 s | 0,62 / 1,27 / 2,50 s | im Rahmen der Last (+15 % bei 20) |
| F38 Schnell (`measure-llm 8 fast`) | 12:13 | 7,90 6,45 4,42 | 26 % vorher, 39 % vor der Stufe, 45 % während | Laden ohne / mit Drafter 0,53 / 0,85 s (2. Lauf 0,79 s); erster Text bei 881 Token 0,18 s, bei 3.313 Token 0,37 s; 134,1 / 132,4 Token/s; resident 3,53 / 3,60 GB; Metal +1,76 GB; Abbruch Lesen 0,03 s, Schreiben 0,02 s | 0,47 / 0,68 s; 0,72 / 0,44 s; 127,7 / 129,5 Token/s; 3,53 / 3,60 GB; +1,77 GB | bestätigt; Laden unter Last ~15 % langsamer, Erzeugung gleich (GPU). Erster Text bei 881 Token siehe H1 |
| GPU-Schichten Schnell, `-lv 4` | 12:18 | 5,51 5,17 4,44 | – | `offloaded 36/36` und `5/5`, 55 Zeilen „buffer size“, „listening on“ nach 0,67 s | 36/36, 5/5 | bestätigt |
| Gleicher Start ohne `-lv` (wie `gpu_log`, stdout verworfen) | 12:18 | 5,51 5,17 4,44 | – | 25 Zeilen auf stderr, „listening on“ 1, „server is listening“ 0, „offloaded“ 0, „buffer size“ 0; `/health` 200 | – | bestätigt M1 in beiden Teilen |

Nach den Stichproben lief kein `llama-server` und kein `kb-parse-worker` aus diesen Läufen (`pgrep`, Server per PID beendet bzw. vom Programm).

## 3. NICHT MESSBAR (O19 (b) bis (f), O20 teilweise, O48)

Die Begründung trifft zum Messzeitpunkt (11:11 bis 12:06) zu:

- `1293101:models.toml` führt die Parser-Modelle mit `# sha256: UNVERIFIED` ohne Feld `sha256` (23 Treffer). `kb-hub/src/lib.rs:305-309` wertet `None` als nicht bereit, die Datei landet in `missing`. Damit ist die Grundausstattung nicht bereit, also auch die schnelle Stufe in der gebauten App.
- `models-1-release` war nicht in `1293101`. Der Merge auf `main` (`1b50245`) ist von 12:09:57, also nach dem Ende der Messung. `paket-o-mcp` ist weder in `1293101` noch heute in `main`.
- Ein Testmanifest war laut Protokoll vom Projektmanager ausgeschlossen; das ist eine Festlegung, kein Mangel der Messung.
- Diese Punkte misst ein eigener Nachlauf nach `models-1`, nicht diese Prüfung.

## 4. Befunde M1 und M2

- **M1 bestätigt** (`kb-llm/examples/measure.rs`, `gpu_log`, Zeilen 401 bis 467): wartet auf „server is listening“ (Zeile 457), der eigene Bau `b12359` schreibt „srv server_on_li: listening on http://…“. Ohne `-lv 4` fehlen „offloaded“ und „buffer size“ ganz (Reproduktion oben). Folgen: je Stufe 300 s Wartezeit und „unbekannt“, nie ein falsches „ja“. **Schwere: gering**, nur Messprogramm. Es verfehlt aber den Teil von F38, dass das Programm im Paket die Messung wiederholbar macht, und kostet 15 min je Lauf über drei Stufen. Nacharbeit: `-lv 4` setzen und auf „listening on“ (oder `/health`) warten.
- **Kein Produktfehler:** Der produktive Start in `kb-llm/src/server.rs` (`wait_ready`, Zeilen 334 bis 374) erkennt die Bereitschaft über `GET /health` = 200 und danach `POST /tokenize` mit dem Schlüssel des Starts (`answers_with_key`), nicht über Logzeilen. Das Logformat spielt dort keine Rolle; F38-mac maß die Ladezeit ebenfalls über `/health`.
- **M2 bestätigt** (`kb-parse/src/bin/kb-parse-dump.rs:150`, `link_release`): `Command::new("cmd")` mit `/C mklink /J`, ohne `cfg(windows)`. Unter macOS gibt es kein `cmd`, also scheitert jeder Aufruf mit gesetztem `RAGOXIDE_TEST_MODELS_DIR` und ohne `--model-dir`. **Schwere: gering bis mittel**, nur Entwicklerwerkzeug (die App startet nur den Worker, README Zeile 23), aber die Messanleitung Schritt 4 und F-A3-mac sind ohne Umweg nicht ausführbar. Umweg mit `--model-dir` und symbolischen Links ist im Skript `fa3.py` belegt. Nacharbeit: außerhalb von Windows `std::os::unix::fs::symlink` wie die Tests.

## 5. Summe je Stufe und 16 GB (ADR 0309, M8)

- Rechnung nachvollzogen: Server resident am Ende (3,60 / 5,62 / 9,67 GB, `f38-mac.txt`) + `both` mit 8 Threads, Spitze `phys_footprint` 2,75 GB (`c30-mac.txt`) + App mit WebKit an Punkt (a) 0,25 GB = **6,6 / 8,6 / 12,7 GB**. Richtig, nur die Ergebnistabelle weicht ab (P1).
- Methode: Die Anleitung (Schritt 6) nennt die `phys_footprint`-Spitze des Servers. Diese enthält die gemappte Modelldatei nicht (12B: 2,04 GB statt 9,67 GB). Die Abweichung zum residenten Wert ist begründet und die vorsichtigere Wahl.
- Bewertung „Gründlich auf 16 GB knapp“: gerechtfertigt. 16 − 12,7 = 3,3 GB für macOS und alles andere. ADR 0055/0063 rechneten unter Windows 1,2 GB Reserve. Der Metal-Bedarf des 12B (7.205 + 560 + 350 MiB = 7,9 GiB laut Log, +8,42 GB laut `ioreg`) liegt unter der angenommenen Grenze von zwei Dritteln bis drei Vierteln von 16 GB. Diese Grenze ist nur angenommen und nicht gemessen, das Protokoll sagt das. Die Probe nach ADR 0309 (`iogpu.wired_limit_mb`) fehlt und liegt beim Inhaber.
- Nicht eingerechnet ist `kb-parse-worker` (bis 3,9 GB RSS beim Einlesen). F38-mac verlangt nur Antwortmodell, Embedder und Reranker; gleichzeitiges Einlesen und Antworten in Gründlich würde 16 GB überschreiten. Das wäre als Hinweis aufzunehmen (H5).

## Hinweise (kein FAIL)

- **H1 Erster Text E2B bei 881 Token:** Protokoll 0,72 s, Stichprobe 0,18 s. Die Erklärung im Protokoll (gemeinsames Präfix macht 3.313 Token schneller) deckt nur den zweiten Prompt. Der 881-Token-Wert des Messers war wohl ein Einzelausreißer, z. B. erste Metal-Pipelines. Eine Wiederholung wäre nach ADR 0320 („auffällige Werte werden wiederholt“) angebracht gewesen. Ohne Zielwert, deshalb nur Hinweis.
- **H2 Ruhe vor F38:** Die Prüfung von `gate.sh` erkennt nur das Spiel und eine 1-Minuten-Last unter 4, keine parallelen Bau- oder Prüfläufe (ADR 0320, erster Punkt der Folgen). Die Fremdlast, die die Programme selbst gemessen haben (8 bis 13 %), spricht für ausreichende Ruhe.
- **H3 I45-Berichte:** I45 verlangt zusätzlich den Vergleich mit `kb-llm/BERICHT.md` (Branch von F, Zeiten des Antwortmodells). Er fehlt im Protokoll, der Vergleich F38 Windows ↔ Mac deckt ihn nur indirekt. `kb-rag/BERICHT.md` führt I45 weiter als „offen“ (Zeile 138) und nennt die Messwerte in den Zeilen 8 und 252 als fehlend; dort ist keine B17-Zeile ergänzt. Das Messprotokoll steht nicht im README von kb-rag, das README verweist nur auf `docs/pruefung/messung-b17-m6.md`.
- **H4 Erster Start der App (1.721 ms):** Die Rohausgabe ist überschrieben. `series.sh` legt `o-mac.txt` neu an, und `o-work` wird vor jedem Lauf gelöscht. Der Wert ist nicht belegt. Es ist eine Zusatzangabe, O08/O20 gelten für den warmen Start.
- **H5 Summe beim Einlesen:** siehe Abschnitt 5, letzter Punkt.
- **H6 `kb-parse-worker: 1 Prozess(e)`** in `o-mac.txt`: Die Erklärung „Zählfehler“ ist plausibel. `o-mac.sh` zählt mit `pgrep -lf kb-parse-worker` und trifft damit auch fremde Shells, deren Befehlszeile den Namen enthält. Eine solche lief zur Prüfzeit (Testlauf im Worktree `o2mcp` mit `RAGOXIDE_TEST_PARSE_WORKER=…/kb-parse-worker`).

## Gesamturteil

**FAIL**, nur wegen des Protokolls: P1 (Summe in der Ergebnistabelle falsch) und P2 (falsche Aussage, `gpu_log` sei sofort zurückgekehrt). Beides sind Textkorrekturen in `docs/pruefung/messung-b17-m6.md`, keine neue Messung nötig. Alle Messwerte sind durch Rohdaten belegt, die Stichproben bestätigen sie unter höherer Last. I45-mac, C28-mac, F-A3-mac, J04-mac, O19-mac (a) und O20-mac (gemessener Teil) sind PASS. O19-mac (b) bis (f), Teile von O20-mac und O48-mac sind zu Recht NICHT TESTBAR. M1 und M2 sind bestätigt, beide gering und ohne Produktfehler; M1 bleibt Nacharbeit, bevor F38-mac ohne Handstart wiederholbar ist.

## Nicht geprüft

- Keine Nachmessung von I45, F-A3, O19/O20, Ausgewogen und Gründlich (laut Auftrag nur Stichproben; Ausgewogen/Gründlich wegen paralleler Tests ohnehin gestört).
- Prüfsummen der Modelldateien nicht selbst nachgerechnet. Die Programme prüfen sie beim Laden gegen `models.toml`, und `measure-llm` und `measure-models` liefen fehlerfrei.
- O-Messung, Wechselzeiten und Kaltstart nicht wiederholt.
