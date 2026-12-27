# Prüfbericht Messung B17 auf dem M6, zweiter Durchgang

- **Datum:** 2026-12-26, 19:55 bis 20:40
- **Gegenstand:** Branch `mac-messung-b17` bei `900bc0b`. Gegenüber dem ersten Durchgang (`docs/pruefung/messung-b17-m6-pruefung.md`, Commit `9860fae`) ist neu:
  - der Merge von `main` (`7b27a92`);
  - `bb254b1`: M1 in `kb-llm/examples/measure.rs`, M2 in `kb-parse/src/bin/kb-parse-dump.rs` mit Test in `kb-parse/tests/office.rs`;
  - `900bc0b`: Protokoll `docs/pruefung/messung-b17-m6.md` nachgearbeitet, B17-Zeilen in `app/BERICHT.md`, `kb-llm/BERICHT.md` und `kb-rag/BERICHT.md`.
- **Maßstab:**
  - F38-mac (`docs/abnahme-kb-llm.md`);
  - O19-mac, O20-mac und O48-mac mit O19, O20, O48, F-O3, F-O16 und F-O19 (`docs/abnahme-app.md`);
  - ADR 0007, 0078, 0186, 0245, 0300, 0320 und 0323;
  - die Befunde des ersten Durchgangs.
- **Prüfer:** unabhängig nach ADR 0011, hat weder gebaut noch gemessen und nichts korrigiert.
- **Belege:**
  - `~/ragoxide-mess/b17-roh-2/`: `o2-run.txt` (byte-gleich mit `raw.log` und `~/ragoxide-mess/o2/raw.log`), `app-ragoxide.log`, `f38-fast-2.txt`;
  - `~/ragoxide-mess/i45-mac.txt`;
  - Datenordner `~/ragoxide-mess/o2/home`.
  - Das Skript `o2.py` des Messers liegt in dessen Scratchpad und war für die Prüfung nicht zugänglich.

## 1. Befunde des ersten Durchgangs

| Punkt | Urteil | Beleg |
|---|---|---|
| P1 Summe | erledigt | Ergebnistabelle, Zeile „Summe und 16 GB“: 6,6 / 8,6 / 12,7 GB, gleich dem Abschnitt „Summe im gemeinsamen Speicher“. |
| P2 `gpu_log` wartet 300 s | erledigt | Hinweis M1 im Protokoll sagt jetzt richtig: je Stufe volle 300 s, 3 × 300 s der 1.054 s. |
| M1 | erledigt | Siehe Abschnitt 4. Die Nachmessung meldet „Alle Schichten auf der GPU (Log): ja“ aus dem Programm selbst; die Reihe dauerte rund 60 s, ohne Wartezeit von 300 s (`f38-fast-2.txt`, 14:35:49 bis 14:36). |
| M2 | erledigt | Siehe Abschnitt 4. |
| H1 erster Text bei 881 Token | erledigt | wiederholt: 0,17 s (`f38-fast-2.txt`), gleich der Stichprobe des ersten Durchgangs (0,18 s). Der Wert 0,72 s ist als Ausreißer benannt. |
| H2 Ruhe vor F38 | unverändert, Hinweis | Das Tor prüft weiter nur das Spiel und die 1-Minuten-Last. Das Einlesen lief bei einer 15-Minuten-Last bis 6,9; das Protokoll sagt das. |
| H3 I45-Berichte | weitgehend erledigt | Der Vergleich mit `kb-llm/BERICHT.md` steht im Protokoll (Zeile 137). In `kb-rag/BERICHT.md` sind I44 und I45 als gemessen eingetragen; die Werte dort (71,2 % ohne Reranker, `min_relevance` 0,00 / 0,40, `min_similarity` 0,65) stimmen mit `i45-mac.txt`. Rest: Zeile 143 (I50, „Messprotokoll fehlt (I22, I44, I45)“) und Zeile 252 führen I44 und I45 weiter als fehlend. |
| H4 erster Start ohne Rohdaten | erledigt | neu gemessen, Rohdaten behalten: 1.666 / 1.742 ms (`o2-run.txt`). |
| H5 Parser-Worker in der Summe | erledigt | Protokoll Zeile 368: 12,7 + 3,9 = 16,6 GB, „dann reichen 16 GB nicht“. |
| H6 Zählfehler `kb-parse-worker` | erledigt | In der Nacharbeit meldet das Skript an jedem Punkt „läuft nicht“. |

## 2. Urteil je Kriterium

| Kriterium | Urteil | Begründung, Reproduktion |
|---|---|---|
| F38-mac | **PASS** | Protokoll vollständig, Summe richtig (P1). Das Messprogramm im Paket macht den Teil „alle Schichten auf der GPU“ jetzt wiederholbar (M1), belegt für Schnell mit Urteil „ja“, 36/36 und 5/5. Ausgewogen und Gründlich sind mit dem behobenen Programm nicht neu gelaufen. Ihre Schichtenzahl kommt aus dem Handstart mit `-lv 4`, den der erste Durchgang bestätigt hat. Der Codepfad ist für alle Stufen derselbe. |
| O19-mac (a) bis (f) | **PASS** (Messkriterium) | Alle sechs Punkte gemessen, je Prozess und als Summe nachgerechnet (Abschnitt 3). Punkt (f): App + WebKit 874 MB, mit 500 MB verglichen (374 MB darüber), Ursache genannt (`ragoxide` behält nach dem Entladen rund 600 MB). Punkt (c) mit 2,24 GB als Belegung mit geladenen Modellen. Die Speicheraussage bestätigt meine Stichprobe (586 bzw. 607 MB nach dem Entladen, Abschnitt 5). Hinweis H7 zu Metal laut Log. |
| O20-mac | **FAIL** (nur der Teil „erneutes Laden nach dem Entladen“) | Fenster, bereit (leer und mit 1.019 Dokumenten), Beenden und erstes Laden der Hüllen sind gemessen und nachgerechnet, Größen siehe H8. Der Wert „erneutes Laden rund 4,4 s“ misst aber nicht das Laden: Er ist erste minus warme Suche, und beide stehen unter der Drosselung aus B1. Ohne Drosselung kostet das erneute Laden rund 0,7 s (Abschnitt 5, Gegenprobe B: 1.615 gegen 950 ms). Der Wert steht auch in `app/BERICHT.md`. |
| O48-mac (1) Freigabe | **PASS** | Drei Runden, die Werte stimmen mit `o2-run.txt` (192,7 / 2.193,1 / 717,1; 717,1 / 1.418,1 / 837,5; 837,5 / 1.108,6 / 583,4 MB). Der Bericht sagt, dass das Fallenlassen nicht ganz freigibt (390 bis 645 MB mehr) und dass der Speicher nicht stetig wächst. Er nennt F-O16 (3) als Kandidaten. |
| O48-mac (2) Wartezeit | **FAIL** | Die Zahlen sind richtig aus den Rohdaten übernommen, Aussage und Zuordnung im Bericht aber nicht. B1 ist keine Folge des Entladens: In meiner Gegenprobe A war die Suche mit noch geladenen Modellen nach 150 s Leerlauf ebenso langsam (9,5 / 7,7 / 4,2 s statt 0,95 s). Mit abgeschaltetem App Nap war sie auch nach dem Entladen schnell (Gegenprobe B: 1,62 s erste, 0,95 s warm). Damit sind falsch: der Anteil des Ladens (4,4 s), die Aussage „Nach jedem Entladen dauert die erste Suche 20,5 s“ als Folge des Entladens und „mehr als die nach ADR 0245 bewusst angenommene Ladezeit“. Dazu kommt eine Abweichung, die nicht benannt ist: erste Suche nach dem Entladen 9-mal statt 10-mal, warme Suche vor dem Entladen nur einmal (1,47 s). Die Fremdlast ist genannt (1-Minuten-Last 1,3). Nacharbeit: Teil (2) ohne Drosselung messen (App vorn oder App Nap aus) und den Fall mit Drosselung getrennt berichten. Abschnitt 5 beschreibt die Reproduktion. |
| Summe und 16 GB (M8) | PASS | unverändert gegenüber dem ersten Durchgang, P1 behoben. |
| B1 gegen Kriterien | kein FAIL eines B17-Kriteriums, **neuer Produktbefund** | Siehe Abschnitt 6. |

Kein Kriterium dieses Durchgangs ist MANUELL oder ZURÜCKGESTELLT. Werte für eine Suche über die Oberfläche statt über MCP verlangt O19/O48 nicht ausdrücklich („eine Suche“). Sie sind deshalb kein Punkt für die Checkliste des Inhabers (ADR 0323).

## 3. Rohdaten gegen Protokoll (Stichprobe)

Alle Angaben aus `~/ragoxide-mess/b17-roh-2/o2-run.txt` nachgerechnet:

- **O19 (a) bis (f):** App + WebKit
  - (a) 190,4 + 24,3 + 33,9 + 4,7 = 253,3 MB
  - (b) 274,2 MB
  - (c) 2.235,9 MB
  - (d) 2.268,8 MB; alle Prozesse 2.577,7 MB, mit 307,7 + 1,3 MB für Server und Wächter
  - (e) 768,7 MB
  - (f) 804,2 + 69,9 = 874,1 MB

  Die WebKit-Summen 62,9 / 84,4 / 75,7 / 69,9 MB stimmen. Ebenso die Dauern 2.240 / 8,86 s / 7,12 s / 20.606 ms und die Zitate 2 und 3.
- **O48 (2):**
  - erste Suche in den Runden 2 bis 10, sortiert: 20.034 … 20.703 ms, Median 20.530 ms;
  - warm: 12.113 … 16.256 ms, Median 16.173 ms;
  - Min und Max stimmen.
  - Anteil des Ladens: Der Median der Differenzen ist 4.410 ms, das Protokoll nennt 4,42 s; die Differenz der Mediane wäre 4.357 ms. Die Abweichung ist geringfügig, der Wert ist ohnehin verzerrt (oben).
- **O20 mit 1.019 Dokumenten:**
  - Fenster: Median (221 + 307) / 2 = 264 ms, 194 bis 319 ms;
  - bereit: Median 570,5 ms (Protokoll 571 ms);
  - „ready after“: 370,5 ms (Protokoll 370 ms);
  - Beenden: 131,5 ms (Protokoll 132 ms).
  - Mit 19 Dokumenten: „ready after“ 373 bis 388 ms, bereit 584 bis 610 ms, Fenster 227 bis 319 ms.

  Alle Werte stimmen. `app-ragoxide.log` stimmt mit den „ready after“-Werten überein.
- **Index während O48:** `watched_folders` bekam `docs1000` erst nach O48 (Phase `o20k`). O48 lief mit 19 Dokumenten, die Indexgröße erklärt B1 also nicht.
- **F38 Schnell:** `f38-fast-2.txt` deckt die Tabelle der Nachmessung. Das Programm maß Fremdlast 3,4 % vorher und 4,4 % während der Läufe.

## 4. M1 und M2

- **M1 (`kb-llm/examples/measure.rs`, `gpu_log`):**
  - Der Code setzt `-lv 4`, außer die Befehlszeile hat schon `-lv`/`--verbosity`.
  - Er endet bei „server is listening“ oder „listening on“ und gibt mit dem Log zurück, ob der Server bereit war. Ohne Bereitschaft urteilt `main` „unbekannt (Server nicht bereit)“; ohne Zeile „offloaded“ urteilt `all_layers_on_gpu` „unbekannt“. Ein falsches „ja“ ist also nicht möglich.
  - In `f38-fast-2.txt` kommen „offloaded“ und alle Pufferzeilen vor der Bereitschaftszeile.
  - `cargo build -p kb-llm --examples` ist sauber, `cargo clippy -p kb-parse -p kb-llm --all-targets` ohne Warnung.
  - Hinweis: Ältere Fassungen von `llama-server` schreiben „HTTP server is listening“ vor dem Laden. Dort würde die Schleife zu früh enden und „unbekannt“ melden, kein falsches „ja“. Für den eigenen Bau `b12359` ist das ohne Belang.
- **M2 (`kb-parse/src/bin/kb-parse-dump.rs`):**
  - Außerhalb von Windows legt das Programm mit `std::os::unix::fs::symlink` auf den absoluten Pfad an und entfernt mit `remove_file`.
  - `cmd /C mklink /J` und `system_path` stehen nur noch unter `cfg(windows)`.
  - `cargo test -p kb-parse --test office`: 36 bestanden; `a16_the_dump_program_links_the_model_release_outside_windows` ist grün.
  - **Gegenprobe:** In einem Wegwerf-Worktree unter `RagOxide-wt/` lief `kb-parse-dump.rs` im Stand von `bb254b1^` mit dem neuen Test. Ergebnis: Test rot mit „kb-parse-dump: No such file or directory (os error 2)“, also genau der Fehler aus dem Protokoll. Worktree und Zielordner sind danach entfernt.
  - Hinweis H9: Der Test prüft, dass das Programm läuft, die Links danach weg sind und die Kopie unberührt bleibt. Ob die Links während des Laufs auf die richtige Kopie zeigen, prüft er nicht, denn `structure.md` braucht keine Modelle. Das ist für den Befund M2 ausreichend.

## 5. Eigene Stichprobe: B1 nachgestellt

- **Bedingungen:**
  - 20:06 bis 20:24, keine Tart-VM. Die VM eines anderen Agenten endete um 20:04, danach habe ich gewartet, bis die 1-Minuten-Last unter 4 lag.
  - Last vor den Läufen 2,94 bzw. 3,77; die höheren Werte während der Läufe kommen von den eigenen Suchen.
  - Die gebaute App aus dem Branch (`target/release/bundle/macos/RagOxide.app`) lief auf einem APFS-Klon von `~/ragoxide-mess/o2/home` unter `/tmp/rxp` (kurzer Pfad wegen der Socketlänge), mit eigenem `HOME` und `TMPDIR`.
  - Die Suche lief über `ragoxide-mcp`, Werkzeug `search` mit `limit` 8 und der Frage „Wer wählt den Bundespräsidenten?“ (1.019 Dokumente im Index).
  - Die Prioritäten der Threads stammen aus `ps -M -o pri`, der Speicher aus `footprint`.
  - Das Fenster lag offen auf dem Bildschirm und war unbenutzt, wie beim Messer.

| Lauf | Zustand | Prioritäten der Threads von `ragoxide` | Speicher | Suchen (ms) |
|---|---|---|---|---|
| 1 | direkt nach dem Start | 20 bis 46 (1 × 4) | 183 → 2.098 MB | 1.791, 945, 949, 940 |
| 1 | 120 s und 240 s Leerlauf, Modelle noch geladen | alle 36/37 Threads 4 | 1.659 MB | – |
| 1 | nach 340 s, Modelle entladen | alle 4 | 586 MB | 13.723, 9.405, 9.598, 9.503 |
| 1 | nach `activate` per AppleScript | alle 4 | 1.232 MB | 9.522, 9.489, 9.566 |
| 2 A | Standard, 150 s Leerlauf, **Modelle noch geladen** | alle 37 Threads 4 | 2.126 MB | 9.549, 7.707, 4.166 (vorher 1.648, 947, 950) |
| 2 B | Start mit `-NSAppSleepDisabled YES`, 150 s Leerlauf | 31/46 (1 × 4) | 2.090 MB | – (vorher 1.642, 948, 951) |
| 2 B | dasselbe nach 340 s, Modelle entladen | 20 bis 46 (1 × 4) | 607 MB | **1.615, 950, 953, 948** |

**Ergebnis:**

- B1 ist reproduziert: Nach Leerlauf wird jede Suche rund zehnmal langsamer, auch die warme.
- Die Ursache ist nicht das Entladen. macOS drosselt den untätigen Prozess (App Nap): Schon nach 120 s, mit noch geladenen Modellen, laufen alle Threads mit Priorität 4. Damit wird auch die Suche mit geladenen Modellen langsam (Lauf A).
- Ist App Nap für den Prozess abgeschaltet, bleibt die Priorität normal. Dann dauert die erste Suche nach dem Entladen 1,6 s und die warme 0,95 s: Das erneute Laden kostet rund 0,7 s, wie das erste Laden.
- Anfragen über MCP heben die Drosselung nicht auf. Ein `activate` per AppleScript hob sie in Lauf 1 ebenfalls nicht auf.
- Die Speicheraussage von B1 bleibt bestehen und ist von App Nap unabhängig: nach dem Entladen 586 bzw. 607 MB statt 183 MB.
- Es gibt keinen Hinweis auf App Nap im Code oder im Bundle: kein `NSAppSleepDisabled` in `Info.plist`, kein `beginActivity`.
- **Wahrscheinlich gleiche Ursache, nicht geprüft:** das langsame Einlesen in der Nacharbeit. 19 Dateien brauchten 3.153 s, während F-A3-mac für alle Dateien zusammen rund 70 s Parsen maß. Das Protokoll schreibt das allein der Fremdlast zu.

Nach den Läufen lief keine eigene App, kein `llama-server` und kein Worker. Der Klon `/tmp/rxp` ist gelöscht.

## 6. Bewertung von B1

- **Verletzt B1 ein Kriterium von B17?**
  - Nein. O19, O20 und O48 sind Messkriterien. F-O3 und F-O19 legen das Verhalten fest (laden bei Bedarf, nach 5 Minuten fallen lassen, beim nächsten Aufruf neu laden), aber keine Zeit. Dieses Verhalten zeigt die App, auch in meinen Läufen.
  - O47 (Testdoubles, gleiches Ergebnis nach dem Neuladen) ist nicht Gegenstand von B17.
- **Verletzt B1 einen Zielwert?** Ja, nach der Fassung von ADR 0245: „Der Zielwert aus ADR 0078 gilt damit für eine Suche mit geladenen Modellen.“
  - Mit geladenen Modellen dauert die Suche unter App Nap 4 bis 16 s (Messer bis 16,3 s, Lauf A bis 9,5 s). Damit verfehlt sie die 10 s aus ADR 0078.
  - Der Zielwert gilt für Tor 3 auf dem Referenzgerät. Er ist kein Kriterium von B17, aber ein Befund vor dem Release und für B18 bzw. die Abnahme nach O46-mac.
- **Folge für Nutzer:**
  - Wer über MCP fragt (Claude Desktop o. Ä.), während das Fenster der App im Hintergrund liegt, wartet zehnmal so lange.
  - Wahrscheinlich gilt dasselbe für das Einlesen im Hintergrund.
- **Bewertung:** Der Befund ist ernst. Er gehört als eigener Punkt in `docs/todo.md` bzw. vor die Abnahme des App-Pakets. Er ist weder ein Fehler der Hüllen noch von ONNX Runtime.
- **Mögliche Wege, die der Inhaber entscheidet:**
  - App Nap für die App abschalten (`NSAppSleepDisabled` in `Info.plist`);
  - während laufender MCP-Anfragen, Einlesen und Abgleich eine Aktivität anmelden (`NSProcessInfo.beginActivity`, Option `UserInitiated`);
  - nur die Threads der Inferenz mit fester QoS starten.
- **Offen:** ob Lauf B unter echten Bedingungen dasselbe zeigt wie ein Eintrag in `Info.plist`, und ob die Drosselung auch bei verdecktem bzw. sichtbarem Fenster gleich greift. Ich habe nur den Zustand „offen, unbenutzt, nicht im Vordergrund“ geprüft.
- **Speicher (Teil von B1):** Er bleibt als eigener Punkt stehen: nach dem Entladen 390 bis 645 MB über dem Startwert, Leerlauf 874 MB gegen 500 MB (ADR 0007). ADR 0245 verlangt dafür einen Antrag an C oder eine Aufgabe für Phase 2. Das Protokoll nennt F-O16 (3) als Kandidaten; ein Eintrag in `docs/todo.md` fehlt (H10).

## Hinweise (kein FAIL)

- **H7 Metal laut Log bei `llama-server` (O19-mac):** An Punkt (d) steht nur `phys_footprint` (308 MB). Für die Belegung durch Metal verweist das Protokoll auf F38-mac (gleiches Modell, gleiche Argumente aus `kb-llm`), nicht auf das Log des Servers in der App. Das ist vertretbar, sollte aber so benannt sein.
- **H8 Größen (O20-mac):** Die Größen stammen vom ersten Bau. Der Bau der Nacharbeit (mit MCP) ist anders: `ragoxide` 239.710.048 statt 239.146.448 Byte, dazu `ragoxide-mcp` mit 916.992 Byte, `.app` 300.124 KiB auf der Platte. `app/BERICHT.md` sagt „(erster Bau)“, das Protokoll nicht.
- **H9 Test zu M2:** siehe Abschnitt 4.
- **H10 `docs/todo.md`:** B1 (Drosselung) und die Lücke zu 500 MB sind nicht eingetragen (Definition of Done, Punkt 4). Das ist Aufgabe der Projektleitung.
- **H11 `kb-rag/BERICHT.md`:** Die Zeilen 143 und 252 sind noch nicht an I44/I45 angepasst.

## Gesamturteil

**FAIL**, nur wegen O48-mac (2) und des Teils „erneutes Laden“ von O20-mac. Die Rohwerte stimmen. Sie messen aber die Drosselung der untätigen App durch macOS (App Nap) und nicht das Neuladen, und das Protokoll schreibt B1 dem Entladen zu.

**Nacharbeit:**

1. O48-mac (2) und das erneute Laden in O20-mac ohne Drosselung messen (z. B. Start mit `-NSAppSleepDisabled YES` oder App im Vordergrund), zehnmal je Fall, mit zehn warmen Werten vor dem Entladen. Den Fall mit Drosselung getrennt berichten.
2. B1 im Protokoll und in `app/BERICHT.md` neu fassen: Ursache App Nap, Speicherteil bleibt.
3. B1 als Produktbefund an die Projektleitung (Entscheidung durch den Inhaber, Abschnitt 6).

Alle anderen Punkte des ersten Durchgangs sind erledigt (P1, P2, M1, M2, H1, H4, H5, H6). F38-mac, O19-mac und O48-mac (1) sind PASS.

## Nicht geprüft

- **Ausgewogen und Gründlich mit dem behobenen `gpu_log`:** nicht neu gelaufen.
- **Abschalten von App Nap über `Info.plist`:** nur über das Startargument geprüft (Argumentdomäne von `NSUserDefaults`), nicht im gebauten Bundle.
- **Verdecktes oder minimiertes Fenster und Suche über die Oberfläche:** nicht geprüft.
- **Einlesen unter App Nap:** nicht gemessen (Vermutung in Abschnitt 5).
- **Werte des Messers für Punkt (e):** nicht wiederholt, ebenso wenig O20 mit 1.000 Dokumenten und O19 (b) bis (d). Nachgerechnet sind nur die Rohdaten.
- **Systemprotokoll zur Zeit der Messung:** Es enthält keine Einträge zur App (Aufbewahrung), App Nap ist für die Läufe des Messers deshalb nur mittelbar belegt (gleiches Muster, gleiche Bedingungen).
