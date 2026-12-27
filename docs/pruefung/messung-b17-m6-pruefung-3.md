# Prüfbericht Messung B17 auf dem M6, dritter Durchgang

- **Datum:** 2026-12-27, 07:09 bis 07:45
- **Gegenstand:** Branch `mac-messung-b17` bei `97d4421`. Gegenüber dem zweiten Durchgang (`docs/pruefung/messung-b17-m6-pruefung-2.md`, Commit `4250df7`) ist neu:
  - `35e0beb`: Merge von `main` bei `3350ad7` (B1 App Nap, ADR 0324 und 0325), ohne Konfliktauflösung (`git show --cc` leer);
  - `97d4421`: Nacharbeit 2 im Protokoll `docs/pruefung/messung-b17-m6.md`, in `app/BERICHT.md` und `kb-rag/BERICHT.md`.
- **Maßstab:**
  - O20-mac und O48-mac mit O20 und O48 (`docs/abnahme-app.md`);
  - ADR 0078, 0186, 0245, 0300, 0324, 0325 und 0326 (diese nur auf `main`, `50160c0`);
  - FAIL-Punkte und Hinweise des zweiten Durchgangs.
- **Prüfer:** unabhängig nach ADR 0011, hat weder gebaut noch gemessen und nichts korrigiert. Ein `CLAUDE.md` gibt es im Repo nicht; maßgeblich waren die Abnahme und die ADRs.
- **Belege:**
  - `~/ragoxide-mess/o3-run.txt` und `o3-run-abgebrochen.txt`, byte-gleich mit den Kopien unter `~/ragoxide-mess/b17-roh-2/` (`cmp`);
  - `~/ragoxide-mess/o3/raw.log` (beide Läufe hintereinander) und das Log der App unter `o3/home/…/logs/ragoxide.log`;
  - das gebaute Bundle `target/release/bundle/macos/RagOxide.app` (23:33, eine Minute nach dem Merge `35e0beb`) und `target/macos-bundle/RagOxide_0.1.0_aarch64.dmg`;
  - eigene Stichprobe mit der echten App (Abschnitt 4).

## 1. FAIL-Punkte und Hinweise des zweiten Durchgangs

| Punkt | Urteil | Beleg |
|---|---|---|
| O48-mac (2): Anteil des Ladens falsch zugeordnet | erledigt | Neu gemessen mit dem Bau nach ADR 0324, ohne Startargument, App mit `open -g` im Hintergrund („Hintergrund: True“, vorderste App PID 411). Anteil des Ladens jetzt 648 ms (Median der Runden 2 bis 11). Die alte Reihe steht getrennt als „Mit Drosselung … nicht gültig für O48“, mit der Erklärung, dass 4,4 s kein Anteil des Ladens sind. |
| O48-mac (2): 9 statt 10 Werte, warm nur einmal | erledigt | Elf Runden: zehn erste Suchen nach dem Entladen (Runden 2 bis 11) und zehn warme Suchen vor einem Entladen (Runden 1 bis 10), Abschnitt 3. |
| O20-mac: „erneutes Laden rund 4,4 s“ | erledigt | Protokoll (Ergebnistabelle und Abschnitt „O20-mac: Zeiten mit Modellen“) und `app/BERICHT.md` nennen 0,65 s, ohne Drosselung; 4,4 s ist als ungültig benannt. Kein Rest von „4,3 s“ oder „4,4 s“ als gültiger Wert (`grep`). |
| B1 neu fassen | erledigt | Protokoll Zeile 53 und `app/BERICHT.md` (Abschnitt B17, letzte Zeile): Ursache App Nap, Fix ADR 0324, Speicher hingenommen nach ADR 0325. Punkt (f) von O19 ist als „gedrosselt durch App Nap“ markiert. |
| H7 Metal bei `llama-server` | erledigt | Protokoll: „Das Log des Servers in der App ist nicht ausgewertet. Für die Belegung durch Metal gilt F38-mac …“. |
| H8 Größen | erledigt | Größen des Baus der Nacharbeit 2 neu angegeben. Nachgemessen am Bundle: `.app` 307.314.619 Byte (300.128 KiB laut `du`), `ragoxide` 239.710.688, `ragoxide-mcp` 916.992, `kb-parse-worker` 44.708.656, `kb-llm-watchdog` 601.296, `llama-server/` 20.237.926 Byte, DMG 115.207.408 Byte. Alle Werte stimmen. Die alten Größen sind als „erster Bau (ohne MCP)“ markiert. |
| H10 `docs/todo.md` | erledigt mit Rest | B1 und der Speicher nach dem Entladen stehen mit dem Merge auf `main` in `docs/todo.md` (Zeile 26: ADR 0324, ADR 0325, 2,1 s und 1,48 s, passend zu B17). Rest: Hinweis H3 unten. |
| H11 `kb-rag/BERICHT.md` | erledigt | Zeilen 8, 143 und 252 führen I44 und I45 als gemessen (B17); offen bleiben nur I22, I39 (echt), I43 und I48 mit Variablen. |
| H2 Ruhe vor F38, H9 Test zu M2 | unverändert, Hinweis | kein Handlungsbedarf für B17 |

## 2. Urteil je Kriterium

| Kriterium | Urteil | Begründung, Reproduktion |
|---|---|---|
| O48-mac (2) Wartezeit | **PASS** | Je zehn Werte warm und als erste Suche nach dem Entladen, dieselbe Suche (8 Treffer, kein Fehler in allen 22 Aufrufen). Anteil des Ladens 0,65 s. Abstand zu 10 s genannt (2,1 s, „bewusst angenommene Folge“ nach ADR 0245). Fremdlast je Runde: 1-Minuten-Last 1,04 bis 3,79, `tart list` ohne VM am Start. Nachgerechnet in Abschnitt 3. Der verworfene erste Versuch bei Last 5,5 ist benannt, seine Rohdaten sind behalten. Hinweis H1 zum Beleg des Entladens. |
| O20-mac, erneutes Laden nach dem Entladen | **PASS** | 0,65 s (Median), aus derselben Reihe wie O48 (2), wie O20 es verlangt („erneutes Laden nach dem Entladen (O48)“). Erstes Laden 0,36 s in dieser Reihe, 0,72 s in Nacharbeit 1; das Protokoll fasst das als 0,4 bis 0,7 s und nennt die langsame warme Suche der Runde 1 (2,04 s) als Grund. |
| O20-mac, übrige Teile | PASS (unverändert) | Fenster, bereit, Beenden, erster Start wie im zweiten Durchgang. Größen jetzt für den Bau der Nacharbeit 2 (H8). |
| O48-mac (1) Freigabe | PASS (unverändert) | Werte unverändert. Neu: Verweis auf ADR 0325. Hinweis H2 zur Zuordnung der kleineren Werte nach dem Neuladen. |
| O19-mac (a) bis (f) | PASS (unverändert) | Werte unverändert. Neu: Punkt (f) als gedrosselt markiert, Leerlauf 874 MB mit Ursache Allokator (ADR 0325). Das verlangt ADR 0325 („O19 und O48 berichten den Abstand zu 500 MB mit dieser Ursache“). |
| F38-mac, I45-mac, C28-mac, F-A3-mac, J04-mac, Summe und 16 GB | PASS (unverändert) | Keine Regression durch den Merge: Der Merge ändert keine Datei dieser Kriterien im Branch (`git diff 4250df7 35e0beb` berührt nur Prüfberichte von `main` und die App). `cargo clippy -p kb-llm -p kb-parse -p kb-rag --all-targets --locked -- -D warnings` sauber, `cargo test -p kb-parse --test office` 36 bestanden (darunter der Test zu M2). |
| Doku nach dem Merge | PASS mit Hinweisen | Keine Widersprüche zu ADR 0324 und 0325, keine doppelten Einträge (Abschnitt 5). Hinweise H3 bis H5. |

Kein Kriterium ist NICHT TESTBAR, MANUELL oder ZURÜCKGESTELLT.

## 3. Rohdaten gegen Protokoll

Aus `o3-run.txt` (Lauf 23:54:44 bis 01:00:04) mit `statistics.median` nachgerechnet:

- 11 erste und 11 warme Suchen, alle „Treffer 8, error None“.
- **Erste Suche nach dem Entladen, Runden 2 bis 11:** 1.875, 2.111, 2.157, 2.120, 2.128, 2.121, 2.104, 2.104, 2.308, 2.182 ms. Median 2.120,5 ms, min 1.875, max 2.308. Protokoll: 2.121 / 1.875 / 2.308 ms. Stimmt.
- **Warm, Runden 1 bis 10:** 2.039, 1.476, 1.469, 1.468, 1.469, 1.481, 1.473, 1.469, 1.472, 1.560 ms. Median 1.472,5 ms, min 1.468, max 2.039. Protokoll: 1.473 / 1.468 / 2.039 ms. Stimmt. Mit Runde 11 wäre der Median 1.472 ms.
- **Anteil des Ladens, Runden 2 bis 11:** Median der Differenzen 647,5 ms, min 399, max 748. Die Differenz der Mediane ist ebenfalls 648 ms. Protokoll: 648 / 399 / 748 ms. Stimmt. Runde 3 steht im Rohlauf mit 643 ms, aus den gerundeten Werten folgt 642 ms; das Skript rechnet offenbar mit ungerundeten Zeiten.
- **Fremdlast:** Die 1-Minuten-Lasten der Tabelle (1,49 / 3,09 / 1,04 / 1,04 / 1,36 / 1,48 / 1,26 / 1,13 / 1,35 / 3,79 / 3,42) stimmen mit den `uptime`-Zeilen vor jeder Runde. Die Kopfzeile 23:59 mit 1,36 2,65 3,49, 77 % frei und 61 min stimmt.
- **Leerlauf:** Die Runden beginnen im Abstand von rund 5,5 min (0:15, 0:21, 0:26 … 0:59), vor Runde 2 rund 10 min (270 s Warten auf die Last). Das passt zu 330 s plus Suchzeit.
- **Abgebrochener Versuch:** 3.992 / 2.583 ms und 3.408 / 2.819 ms, Last 5,54 vor Runde 2. Das Protokoll gibt das richtig wieder.
- **Bau:** Programmdateien von 23:33, Merge `35e0beb` um 23:32; `app/src/activity.rs` liegt im Stand. Die Messung selbst zeigt die Wirkung: keine warme Suche über 2,1 s nach dem Leerlauf, gegen 12 bis 16 s im alten Bau.

## 4. Eigene Stichprobe

- **Bedingungen:** 07:13 bis 07:36, keine laufende Tart-VM (`tart list`: alle gestoppt), 1-Minuten-Last vor dem Start 2,4 bzw. 2,3. Gebautes Bundle des Branches (Stand der Nacharbeit 2) auf einem APFS-Klon von `~/ragoxide-mess/o3` unter `/tmp/rxp3`, eigenes `HOME` und `TMPDIR`, Start mit `open -g -n --env …`, gesteuert und beendet nur über die eigene PID. Suche über `ragoxide-mcp` (je Suche ein neuer Prozess), `search` mit `limit` 8 und der Frage „Wer wählt den Bundespräsidenten?“ (19 Dokumente). Zeit im Client gemessen, Speicher mit `footprint`, Prioritäten mit `ps -M`. Skript und Log: Scratchpad des Prüfers (`stich.py`, `stich2.py`, `stich.log`, `stich2.log`).
- **Lauf 1** (07:13 bis 07:25): Die App war beim Start vorn (vorderste App „ragoxide“), wechselte also erst später in den Hintergrund. Die Auswertung der Prioritäten war in diesem Lauf fehlerhaft und ist nicht verwertbar.
- **Lauf 2** (07:25 bis 07:36): App im Hintergrund (vorn Safari bzw. Orca), nach jeder Suche alle 15 s gemessen, bis der Speicher unter 900 MB fiel.

| Lauf | Zustand | Speicher `ragoxide` | Suche erste / warm (ms) | Differenz |
|---|---|---|---|---|
| 1 | vor dem ersten Laden | 184 MB | – | – |
| 1 | Runde 1 (erstes Laden) | 2.113 MB | 2.023 / 1.065 | 958 |
| 1 | nach 330 s Leerlauf | 613 MB (entladen) | – | – |
| 1 | Runde 2, Last 7,7 (fremd) | 2.305 MB | 2.258 / 1.103 | 1.155 |
| 1 | nach 150 s und 330 s Leerlauf | 1.349 / 1.348 MB (**nicht entladen**) | – | – |
| 1 | Runde 3 | 1.367 MB | 1.156 / 1.125 | 31 |
| 2 | vor dem ersten Laden, Prioritäten 20 bis 46 | 181 MB | – | – |
| 2 | Runde 1 (erstes Laden) | 2.108 MB | 1.989 / 1.261 | 728 |
| 2 | +15 s: alle 46 Threads Priorität 4 (App Nap im Leerlauf) | 2.107 MB | – | – |
| 2 | +289 s: noch geladen; +304 s: entladen, alle Threads 4 | 653 MB | – | – |
| 2 | Runde 2 (nach dem Entladen) | 1.922 MB | 2.024 / 1.109 | 915 |
| 2 | +304 s: entladen | 661 MB | – | – |
| 2 | Runde 3 (nach dem Entladen), danach Prioritäten 20 | 1.602 MB | 1.916 / 1.125 | 791 |

**Ergebnis:**

- Mit dem Fix bleibt die Suche auch dann schnell, wenn die App im Leerlauf schläft (Lauf 2: alle Threads auf Priorität 4, Suche nach dem Entladen 1,9 bis 2,0 s, warm 1,1 s). Das bestätigt die Messung des Messers in der Größenordnung (2,1 / 1,47 s). Meine warmen Werte liegen tiefer; die Frage des Messers ist im Protokoll nicht genannt, die Zahl der Treffer (8) ist gleich.
- Das Neuladen kostete 0,73 bis 0,96 s (ohne die Runde unter Fremdlast). Das ist etwas mehr als die 0,65 s des Messers, bleibt aber weit unter 10 s. Am Urteil zu O20/O48 ändert das nichts; die Stichprobe hat zwei Werte, der Messer zehn.
- Das Entladen nach 300 s ist in drei von vier Leerlaufphasen belegt (Speicher fällt auf 613 bis 661 MB, Lauf 2 zeigt den Zeitpunkt zwischen 289 und 304 s).
- In Lauf 1, Runde 2 auf 3, entlud die App **nicht** innerhalb von 330 s: Speicher 1.348 MB, die folgende erste Suche war warm (1.156 ms). Die Ursache habe ich nicht untersucht (H7).

Nach den Läufen lief keine eigene App, kein `llama-server` und kein `ragoxide-mcp`; der Klon `/tmp/rxp3` ist gelöscht.

## 5. Doku nach dem Merge

- **`docs/pruefung/messung-b17-m6.md`:** Ergebnistabelle, Befund B1, O19 (f), O48 (1) und (2), O20 und „Nicht gemessen“ sagen dasselbe: B1 war App Nap (ADR 0324), Speicher hingenommen (ADR 0325). Die ungültige Reihe ist getrennt und als ungültig markiert.
- **`app/BERICHT.md`, Abschnitt „Messung B17“:** stimmt mit dem Protokoll (0,65 s, 2,12 s, 1,47 s, Größen, ADR 0325). Der Verweis „Nacharbeit B1 oben“ zeigt auf den Abschnitt aus `main` (Zeile 11). Dessen Zahlen (2,09 bis 2,11 s nach dem Entladen, 1,44 s warm, 0,65 s Neuladen) passen zu B17.
- **`kb-rag/BERICHT.md`:** siehe H11.
- **`docs/todo.md`:** im Branch nicht geändert, Stand aus `main` bei `3350ad7`. Eintrag B1 einmal, kein doppelter Eintrag.
- **Abstand zu `main`:** `main` steht bei `50160c0` (ADR 0326, 0327, Einlesen pausiert). `git merge-tree` zwischen Branch und `origin/main` läuft ohne Konflikt. Danach würde `docs/todo.md` den Eintrag „16 GB“ in der Fassung von `main` tragen (umgesetzt nach ADR 0326), das passt zum Protokoll.
- **ADR 0326:** Das Protokoll sagt „Dann reichen 16 GB nicht“ (Summe und 16 GB). Das ist die Grundlage von ADR 0326, kein Widerspruch (H4).

## Hinweise (kein FAIL)

- **H1 Entladen nur mittelbar belegt (O48 (2)):** Die Nacharbeit 2 liest weder `phys_footprint` noch einen Zähler. Das Log der App hat keinen Eintrag zum Entladen. Belegt ist das Entladen also über die Wartezeit (330 s gegen 300 s nach ADR 0245) und das Muster: Jede erste Suche liegt 0,4 bis 0,75 s über der warmen, ohne Entladen wäre sie warm. ERGEBNIS_- **Bedingungen:** 07:13 bis 07:36, keine laufende Tart-VM (`tart list`: alle gestoppt), 1-Minuten-Last vor dem Start 2,4 bzw. 2,3. Gebautes Bundle des Branches (Stand der Nacharbeit 2) auf einem APFS-Klon von `~/ragoxide-mess/o3` unter `/tmp/rxp3`, eigenes `HOME` und `TMPDIR`, Start mit `open -g -n --env …`, gesteuert und beendet nur über die eigene PID. Suche über `ragoxide-mcp` (je Suche ein neuer Prozess), `search` mit `limit` 8 und der Frage „Wer wählt den Bundespräsidenten?“ (19 Dokumente). Zeit im Client gemessen, Speicher mit `footprint`, Prioritäten mit `ps -M`. Skript und Log: Scratchpad des Prüfers (`stich.py`, `stich2.py`, `stich.log`, `stich2.log`).
- **Lauf 1** (07:13 bis 07:25): Die App war beim Start vorn (vorderste App „ragoxide“), wechselte also erst später in den Hintergrund. Die Auswertung der Prioritäten war in diesem Lauf fehlerhaft und ist nicht verwertbar.
- **Lauf 2** (07:25 bis 07:36): App im Hintergrund (vorn Safari bzw. Orca), nach jeder Suche alle 15 s gemessen, bis der Speicher unter 900 MB fiel.

| Lauf | Zustand | Speicher `ragoxide` | Suche erste / warm (ms) | Differenz |
|---|---|---|---|---|
| 1 | vor dem ersten Laden | 184 MB | – | – |
| 1 | Runde 1 (erstes Laden) | 2.113 MB | 2.023 / 1.065 | 958 |
| 1 | nach 330 s Leerlauf | 613 MB (entladen) | – | – |
| 1 | Runde 2, Last 7,7 (fremd) | 2.305 MB | 2.258 / 1.103 | 1.155 |
| 1 | nach 150 s und 330 s Leerlauf | 1.349 / 1.348 MB (**nicht entladen**) | – | – |
| 1 | Runde 3 | 1.367 MB | 1.156 / 1.125 | 31 |
| 2 | vor dem ersten Laden, Prioritäten 20 bis 46 | 181 MB | – | – |
| 2 | Runde 1 (erstes Laden) | 2.108 MB | 1.989 / 1.261 | 728 |
| 2 | +15 s: alle 46 Threads Priorität 4 (App Nap im Leerlauf) | 2.107 MB | – | – |
| 2 | +289 s: noch geladen; +304 s: entladen, alle Threads 4 | 653 MB | – | – |
| 2 | Runde 2 (nach dem Entladen) | 1.922 MB | 2.024 / 1.109 | 915 |
| 2 | +304 s: entladen | 661 MB | – | – |
| 2 | Runde 3 (nach dem Entladen), danach Prioritäten 20 | 1.602 MB | 1.916 / 1.125 | 791 |

**Ergebnis:**

- Mit dem Fix bleibt die Suche auch dann schnell, wenn die App im Leerlauf schläft (Lauf 2: alle Threads auf Priorität 4, Suche nach dem Entladen 1,9 bis 2,0 s, warm 1,1 s). Das bestätigt die Messung des Messers in der Größenordnung (2,1 / 1,47 s). Meine warmen Werte liegen tiefer; die Frage des Messers ist im Protokoll nicht genannt, die Zahl der Treffer (8) ist gleich.
- Das Neuladen kostete 0,73 bis 0,96 s (ohne die Runde unter Fremdlast). Das ist etwas mehr als die 0,65 s des Messers, bleibt aber weit unter 10 s. Am Urteil zu O20/O48 ändert das nichts; die Stichprobe hat zwei Werte, der Messer zehn.
- Das Entladen nach 300 s ist in drei von vier Leerlaufphasen belegt (Speicher fällt auf 613 bis 661 MB, Lauf 2 zeigt den Zeitpunkt zwischen 289 und 304 s).
- In Lauf 1, Runde 2 auf 3, entlud die App **nicht** innerhalb von 330 s: Speicher 1.348 MB, die folgende erste Suche war warm (1.156 ms). Die Ursache habe ich nicht untersucht (H7).

Nach den Läufen lief keine eigene App, kein `llama-server` und kein `ragoxide-mcp`; der Klon `/tmp/rxp3` ist gelöscht.
- **H2 O48 (1), Zuordnung der kleineren Werte nach dem Neuladen:** Das Protokoll schreibt, die 1,1 bis 1,4 GB nach dem erneuten Laden „fielen in die Zeit der Drosselung durch App Nap“. In der Messung nach dem Fix (`app/BERICHT.md`, Nacharbeit B1) liegen sie bei 1,83 bis 1,93 GB, also weiter unter den 2,2 GB des ersten Ladens. App Nap erklärt den Unterschied also höchstens zum Teil. Der Satz behauptet keine Ursache, legt sie aber nahe.
- **H3 `docs/todo.md`, Zeile 11:** „Mac-Release B17 vorbereitet … Offen: die Messungen selbst auf dem M6“ ist überholt. Einen Eintrag zum Stand von B17 (gemessen, Branch `mac-messung-b17`, nicht gemergt) gibt es nicht. Aufgabe der Projektleitung (Definition of Done, Punkt 4).
- **H4 ADR 0326 im Protokoll:** Nach dem nächsten Merge von `main` sollte der Abschnitt „Summe und 16 GB“ auf ADR 0326 verweisen (Einlesen pausiert bei Gründlich auf höchstens 16 GB).
- **H5 Status von ADR 0324 (aus `main`, nicht B17):** Kopf „angenommen (Inhaber, 2026-12-26)“, im Abschnitt „Entscheidung“ steht noch „Option 2 (Vorschlag; umgesetzt, bis der Inhaber entscheidet)“. `app/BERICHT.md` Zeile 13 nennt ADR 0324 „(vorgeschlagen)“.
- **H7 Entladen einmal ausgeblieben (Produktbefund, kein Kriterium von B17):** In meiner Stichprobe, Lauf 1, hielt die App Embedder und Reranker nach 330 s Leerlauf noch (1.348 MB, erste Suche warm). In den drei anderen Phasen entlud sie nach rund 300 s. Der Code (`app/src/lazy.rs`, `unload_when_idle`) schläft bis `last_used + idle` und prüft dann `busy` und die Zeit. Einen Fehler sehe ich beim Lesen nicht. Denkbar sind ein verspäteter Zeitgeber, während App Nap einsetzt (in Lauf 1 war die App anfangs vorn), oder ein Rennen bei Neuladen und Prüfung. Das ist nicht reproduziert. F-O19 legt das Entladen nach 5 Minuten fest; ein später Zeitgeber würde den Leerlauf an O19 (f) erst später erreichen. Vorschlag für die Projektleitung: Zähler `embedder_unloads` und `reranker_unloads` (gibt es schon, `LazyState`) bei einer Messung über mehrere Phasen mit protokollieren und ins Log schreiben.
- **H8 Warme Suche im Hintergrund:** Beim Messer lag die warme Suche nach dem Fix bei 1,47 s, im zweiten Durchgang mit `-NSAppSleepDisabled YES` bei 0,95 s (andere Frage, 1.019 Dokumente). Meine Läufe ergaben 1,1 bis 1,3 s. Ob die Aktivität die Drosselung ganz aufhebt, lässt sich aus diesen Zahlen nicht sagen; die Fragen unterscheiden sich. Für B17 ohne Belang, der Abstand zu 10 s ist groß.
- **H6 Fremdlast nur am Start auf VMs geprüft:** `tart list` steht nur im Kopf des Laufs. Vor Runde 10 war der freie Speicher auf 69 % gefallen (sonst 77 %), die Last bei 3,79. Der Wert der Runde 10 liegt etwas höher (2.308 / 1.560 ms), bleibt aber im Median ohne Wirkung.

## CI

Lauf 52066186148 auf `97d4421`: bei Abschluss des Berichts (07:45) **offen**. Fertig und grün: „fmt, clippy, test, deny“ (Windows), „ui lint, typecheck, test, build, e2e“ und „llama-server for macOS (own build)“. Der Job „macOS rust and ui“ lief noch.

## Gesamturteil

**PASS** für B17 als Ganzes. Die FAIL-Punkte des zweiten Durchgangs (O48-mac (2), erneutes Laden in O20-mac) sind behoben und gegen die Rohdaten nachgerechnet. Die Hinweise H7, H8 und H11 sind erledigt, H10 bis auf einen veralteten Eintrag in `docs/todo.md` (H3). Der Merge von `main` bringt keine Regression in den Kriterien von B17. Die Doku widerspricht ADR 0324 und 0325 nicht.

## Nicht geprüft

- **Ausgewogen und Gründlich mit dem behobenen `gpu_log`:** wie im zweiten Durchgang nicht neu gelaufen.
- **Suche über die Oberfläche statt über MCP, verdecktes oder minimiertes Fenster:** nicht geprüft.
- **Skript des Messers:** Es liegt nicht im Repo. Geprüft sind nur seine Ausgaben.
- **Tests der App nach dem Merge lokal:** nicht gelaufen. Sie gehören zur Prüfung von B1 (`docs/pruefung/app-nap-b1.md`) und zur CI.
