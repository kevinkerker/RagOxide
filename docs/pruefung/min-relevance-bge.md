# Prüfbericht `min_relevance` 0,002 für bge-reranker-v2-m3 (ADR 0332)

## Erster Durchgang (2026-12-27)

- Datum: 2026-12-27
- Commit/Bereich: Branch `min-relevance-bge`, Commit `20d32b4` (`git diff main...min-relevance-bge`: `models.toml`, `docs/adr/0332-min-relevance-bge-0002.md`, `docs/todo.md`, `kb-core/README.md`; 4 Dateien, 43+/5−).
- Maßstab: ADR 0332, ADR 0197, ADR 0283, ADR 0318; Ä1 und K57/K58 in `docs/abnahme-kb-core.md`, F-I3 und I18 in `docs/abnahme-kb-rag.md`; I44-Ausgabe `~/ragoxide-mess/i45-mac.txt`.
- Umgebung: MacBook Pro M6, macOS, rustc/cargo 1.96.0, `TMPDIR=/tmp/prmr`. Modelle aus `~/ragoxide-mess/checkliste/offline-paket`, SHA-256 aller Dateien von `bge-reranker-v2-m3` und `embeddinggemma-2` gegen `models.toml` nachgerechnet: alle gleich.
- Arbeitsweise: Im Worktree wurde nichts geändert außer diesem Bericht. Das Prüfprogramm (Punkt 4) lief in einem zweiten, temporären Worktree (`/tmp/prmr/wt-check`, detached auf `20d32b4`), der wieder entfernt ist. Die App wurde nicht gestartet, `/Applications` und der Datenordner der App wurden nicht angefasst.
- **Gesamtergebnis: PASS mit Hinweisen** (H1 bis H4)

### Gesamturteil

Der Wert wird so gelesen und angewandt, wie ADR 0332 annimmt: Feld am Reranker-Eintrag, Prüfung auf `[0, 1]`, die App übernimmt den Wert des gewählten Rerankers, `kb-rag` vergleicht mit `>=`. Kein Test schreibt 0,1 für bge fest. fmt, clippy und alle Tests sind grün. Die Zahlen aus I44 im ADR stimmen mit der Messausgabe. Mit echten Modellen kommt ein Treffer mit Score um 0,02 bei 0,002 als Quelle durch und bei 0,1 nicht; fremde Themen bleiben bei beiden Werten ohne Quelle.

Die Messwerte aus dem Index der App (0,021 und 0,004 für die richtige Folie) ließen sich nicht nachstellen, weil der Index der App nicht angefasst werden durfte. In einer Nachbildung mit eigenem Zuschnitt der Folien lag die richtige Folie bei der Originalfrage unter 0,002 (H2). Das ist kein Widerspruch zum ADR, zeigt aber, wie knapp der Wert sitzt.

### Ergebnisse je Punkt

| Punkt | Gegenstand | Ergebnis | Nachweis |
|---|---|---|---|
| 1a | Lesen aus `models.toml` | PASS | `models.toml` ist per `include_str!` in die App gebaut (`app/src/wiring.rs:47`). `wire` nimmt `manifest.select(Reranker, tier)` und setzt `pipeline.min_relevance` auf den Wert des Eintrags (`app/src/wiring.rs:407-414`). Auf `Supported` gewinnt bge (`preference = 1`) vor gte (`preference = 2`); das Prüfprogramm meldet „gewählter Reranker bge-reranker-v2-m3 mit min_relevance 0.002“. |
| 1b | Vergleich | PASS | `kb-rag/src/answerer.rs:203`: `score >= self.config.min_relevance`; ebenso Mock (`kb-core/src/mock/pipelines.rs:857`) und `kb-rag/examples/measure.rs:121`. Der Score ist die Sigmoid des Logits (`kb-models/src/format.rs:61-66`), 0,002 entspricht einem Logit von etwa −6,2. |
| 1c | Grenzen und Validierung | PASS | `ModelManifest::validate` (`kb-core/src/config.rs:928-943`): Pflicht bei Rerankern, verboten sonst, `[0, 1]`. 0,002 liegt darin. `RagAnswerer::new` lehnt nur nicht endliche Werte ab (`answerer.rs:74`). |
| 1d | Tests, die den Wert festschreiben | PASS | Keiner. `kb-core/tests/manifest.rs:1202-1217` prüft nur Bereich und Vorhandensein. Die übrigen Tests nutzen eigene Werte (0,0 / 0,1 / 0,2 / 0,25 / 0,4, Testmanifeste) oder `PipelineConfig::default()` (0,1, laut ADR unverändert). |
| 1e | Andere Stellen mit 0,1 | PASS mit Hinweis H3 | Treffer: `kb-core/src/config.rs:281,315` (Standard für Tests und Mocks, laut ADR richtig), `ui/api/mock/data.ts:237` (Mock), `docs/abnahme-kb-core.md:359` (Ä1) und `docs/abnahme-kb-models.md:25` (Stand der Abnahme; ADR 0332 nennt Ä1 ausdrücklich), ADR 0197 Kontext (Geschichte). `kb-rag/README.md`, `kb-models/README.md`, `kb-eval/README.md`, `app/README.md` nennen keinen Zahlenwert. In `ui/` (außer Mock) und `kb-eval` gibt es keinen Text mit dem Wert. |
| 2a | Messwerte im ADR (I44) | PASS | `i45-mac.txt`, Zeile 33: bge, richtige Stelle, 5-%-Quantil 0,024 und 10-%-Quantil 0,056. Wie im ADR. Da das 10-%-Quantil unter 0,1 liegt, verwarf 0,1 mehr als jede zehnte richtige Stelle; auch das stimmt. Minimum der richtigen Stelle 0,003, mit 0,002 kommen also alle 52 richtigen Stellen durch. |
| 2b | Messwerte aus dem Index der App (Tabelle im ADR) | NICHT TESTBAR | Der Index liegt im Datenordner der App, der nicht angefasst werden durfte. Nachbildung siehe Punkt 4 und H2. |
| 2c | Läufe mit E4B (3 von 5, 5 von 5) | NICHT TESTBAR | Brauchen `llama-server` mit E4B und denselben Index. Nicht nachgestellt. |
| 2d | Widerspruch zu ADR 0197, 0283, 0318 und Abnahmen | PASS mit Hinweis H1 | 0197 verlangt den Wert am Eintrag und die Änderung nur mit Zustimmung des Inhabers; beides gegeben. 0283 bleibt unberührt (Wert nur aus dem Eintrag). ADR 0318 („`min_relevance` wird in B17 bestätigt“): In B17 steht keine Bestätigung von 0,1; I44 schlug für bge 0,00 vor (`i45-mac.txt:35`, `kb-rag/BERICHT.md:137`). 0,002 liegt näher an diesem Vorschlag als 0,1. C30 misst nur Zeiten und hängt nicht am Wert. Ä1 sah 0,1 ausdrücklich als vorläufigen Startwert vor. |
| 3a | `cargo fmt --all --check` | PASS | Exit 0, keine Ausgabe. |
| 3b | `cargo clippy --workspace --all-targets` | PASS | Exit 0, keine Warnung. |
| 3c | `cargo test --workspace --no-fail-fast` | PASS | Exit 0: 145 Testbinärdateien, 1.170 bestanden, 0 rot, 4 ignoriert. |
| 3d | CI des Branches | PASS | Lauf 52130652254 auf `20d32b4`: alle vier Jobs grün (UI; fmt, clippy, test, deny; macOS rust und ui; llama-server für macOS). |
| 4 | Schwelle mit echten Modellen, ohne App | PASS | Siehe „Prüfprogramm“. Ein Treffer mit 0,0167 bzw. 0,0198 ist bei 0,002 Quelle und bei 0,1 nicht; fremde Themen (höchster Score 0,00002) ergeben bei beiden Werten `no_sources`. |

### Prüfprogramm (Punkt 4)

Eigenes Beispielprogramm in einem Wegwerf-Worktree, nicht im Repo: `OnnxEmbedder` (`embeddinggemma-2`) und `OnnxReranker` (`bge-reranker-v2-m3`) aus dem Offline-Paket, `MockIndex` (Gewicht 0,5) über die 13 Folien von `Montageanleitung.pptx`, Text je Folie aus der pptx gezogen (alle Textrahmen, auch die Bildnummern), Überschrift die erste Zeile, die keine reine Zahl ist. `RagAnswerer` mit `MockGenerator`, einmal mit dem Wert aus `models.toml` (über `select`), einmal mit 0,1. Ausgegeben: die drei besten Treffer von `search` mit Reranker-Score und die `Sources` von `ask`.

| Frage | beste Treffer (Score) | 0,002: Quellen | 0,1: Quellen |
|---|---|---|---|
| loch position im redzero Gehäuse? | Titelfolie „RedZero“ 0,00225; Titelfolie „RedZero“ 0,00181; „Gehäuse“ 0,00100 | 1 (falsche Folie „RedZero“) | 0, `no_sources` |
| Wo werden die Löcher ins Gehäuse gebohrt? | „Gehäuse“ 0,01670; Folie 3 0,00402 | 2 („Gehäuse“ auf [1]) | 0, `no_sources` |
| Welche Schutzart hat das RedZero Gehäuse? (nicht im Dokument) | „RedZero“ 0,01234; „RedZero“ 0,00226 | 2 | 0, `no_sources` |
| Mit welchem Drehmoment wird die M4-Schraube angezogen? (nicht im Dokument) | „Gehäuse“ 0,01982 | 1 | 0, `no_sources` |
| drei fremde Themen (Apfelkuchen, Fußball-WM, Wetter) | höchstens 0,00002 | 0, `no_sources` | 0, `no_sources` |

Der Zuschnitt ist nicht der der App (Parser, Reihenfolge der Textrahmen, Überschriftenpfad), deshalb weichen die Scores von denen im ADR ab.

### Hinweise

- **H1 Rückverweis in ADR 0197:** ADR 0332 „ergänzt 0197“, aber der Status von 0197 nennt kein „ergänzt durch [0332]“. Im Repo ist der Rückverweis üblich (z. B. 0183 → 0197, 0201). Nur Doku.
- **H2 Wenig Abstand zur Schwelle:** In der Nachbildung erreicht die richtige Folie bei der Originalfrage nur 0,00100 und fällt unter 0,002; durch kommt stattdessen die Titelfolie „RedZero“ mit 0,00225. Irrelevante Folien desselben Dokuments liegen bei 0,0018 bis 0,0023, also genau um die Schwelle. Ob die Folie in der App durchkommt, hängt am Zuschnitt (dort 0,021 bzw. 0,004 laut ADR). Der Wert trennt sicher nur fremde Themen (um 0,00002) ab, nicht schwache von falschen Stellen desselben Dokuments. Das deckt sich mit den Folgen im ADR und mit der Bestätigung in Phase 2, die im ADR und in `docs/todo.md` steht.
- **H3 Wirkung auf falsche Stellen (I44):** Beim Embedding-Test liegt die beste falsche Stelle mit bge im 25-%-Quantil bei 0,003 und im Median bei 0,028 (`i45-mac.txt:34`). Mit 0,002 kommt damit bei mehr als drei Vierteln der Fragen auch die beste falsche Stelle als Quelle durch. Bei 0,1 war es gut ein Viertel (75-%-Quantil 0,112). Das ADR nennt mehr schwache Quellen im Prompt als Folge, aber nicht diese Zahl.
- **H4 Abnahmen nennen weiter 0,1:** `docs/abnahme-kb-core.md:359` (Ä1) und `docs/abnahme-kb-models.md:25`. Abnahmen beschreiben den Stand zur Abnahme, und ADR 0332 nennt Ä1 im Status. Kein Handlungsbedarf, nur zur Kenntnis.

### Nicht geprüft

- Die Messwerte aus dem Index der App und das Verhalten in der App selbst (App nicht gestartet, Datenordner nicht gelesen).
- Die Antwortqualität mit E4B bei 0,002 und 0,01 (kein `llama-server`-Lauf).
- Die Bestätigung am Fragenkatalog, die das ADR auf Phase 2 legt.
- `gte-multilingual-reranker-base`: unverändert 0,1; I44 schlug dort 0,40 vor. Das gehört nicht zu diesem Branch.
