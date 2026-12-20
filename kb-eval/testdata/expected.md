# Sollwerte des Testkatalogs

Von Hand gerechnet für `questions.toml` und `manifest.toml` in diesem Ordner (F-N13, N21, N23, N24, N26, N30). Die Treffer und Antworten liefert das `Answerer`-Testdouble `catalogue_answerer` in `tests/common/mod.rs`; eingelesen werden die sieben Platzhalterdateien über die Mocks von `kb-core` (Endzustand `indexed`). Der Test `tests/run.rs` vergleicht jede Zahl unten mit dem Ergebnis.

Wilson-Intervall (95 %, z = 1,959964): Mitte `(p + z²/2n) / (1 + z²/n)`, halbe Breite `z · √(p(1−p)/n + z²/4n²) / (1 + z²/n)`; Schwelle `⌈Ziel · n / 100⌉` in ganzen Zahlen.

## Suchdurchgang (Hybrid, mit Reranker, `rerank_candidates` 20)

Ein Aufruf je Frage mit `limit` 20 für k = 1, 5, 8, 10, 20 (N22). Treffer je Frage und Rang:

| Frage | Treffer in Reihenfolge | passend | Rang |
|---|---|---|---|
| de-01 | Seite 1; Seiten 1 und 2 | Rang 2 (Chunk über zwei Seiten, Seite 2) | 2 |
| de-02 | Scan Seite 1 | Rang 1 | 1 |
| de-03 | FAQ-Titel; Notizen; 4 Füller; Folie 2 | Teil 1 Rang 2, Teil 2 Rang 7 | 7 |
| de-04 | Folie 2 (nicht Notizen); 7 Füller; Folie 2 in den Notizen | nur die Notizen (`in_notes`), Rang 9 | 9 |
| en-01 | Blatt Budget B3:D5 | überlappt C4, Rang 1 | 1 |
| en-02 | 11 Füller; FAQ „Opening Hours“ | Alternative (`parallel`), Rang 12 | 12 |
| en-03 | FAQ-Titel ohne „Opening Hours“ | keiner | – |

Beantwortbar: 7. Unbeantwortbare (de-05, en-04, en-05) stehen nicht im Nenner.

| Kennzahl | Zähler/Nenner | Prozent | Wilson 95 % | Schwelle |
|---|---|---|---|---|
| @1 | 2/7 (de-02, en-01) | 28,57 | 8,22 – 64,11 | |
| @5 | 3/7 (+ de-01) | 42,86 | 15,82 – 74,95 | |
| @8 | 4/7 (+ de-03) | 57,14 | 25,05 – 84,18 | |
| @10 | 5/7 (+ de-04) | 71,43 | 35,89 – 91,78 | ⌈0,9 · 7⌉ = 7 |
| @20 | 6/7 (+ en-02) | 85,71 | 48,69 – 97,43 | |

MRR@10 = (1/2 + 1 + 1/7 + 1/9 + 1 + 0 + 0) / 7 = 0,393424.

Je Sprache: de (4) @1 1/4, @5 2/4, @8 3/4, @10 4/4, @20 4/4, MRR (1/2 + 1 + 1/7 + 1/9) / 4 = 0,438492; en (3) @1 1/3, @5 1/3, @8 1/3, @10 1/3, @20 2/3, MRR 1/3.

Je Art: fact (de-01, de-02, de-04, en-02, en-03) @1 1/5, @5 2/5, @10 3/5, @20 4/5, MRR (1/2 + 1 + 1/9) / 5 = 0,322222; multi_part (de-03) @5 0/1, @8 1/1, MRR 1/7; table_value (en-01) @1 1/1, MRR 1.

Je Merkmal: office (de-04, en-01, en-02, en-03) @1 1/4, @5 1/4, @10 2/4, @20 3/4, MRR (1/9 + 1) / 4 = 0,277778; speaker_notes (de-04) @8 0/1, @10 1/1; cross_document (de-03) @10 1/1; scan (de-02) @1 1/1.

## Antwortdurchgang (eine Wiederholung)

| Frage | Ausgang | Quellen | Zitate | auf Belegstelle |
|---|---|---|---|---|
| de-01 | complete | Seiten 1+2, Seite 1 | [1] Seiten 1+2 (Marke zweimal im Text, ein Zitat), [2] Seite 1 | 1 von 2 |
| de-02 | complete | Scan | [1] Scan | 1 von 1 |
| de-03 | complete | Notizen, Folie 2 | [1] Notizen (Teil 1), [2] Folie 2 (Teil 2) | 2 von 2 |
| de-04 | failed (generator) | Folie 2 Notizen | [1] (nicht im Nenner) | – |
| en-01 | cancelled | Budget | [1] (nicht im Nenner) | – |
| en-02 | complete | FAQ, Onboarding, Scan | [1] FAQ (Alternative), [3] Scan (Belegstelle von de-02) | 1 von 2 |
| en-03 | Fehler vor dem Strom (model_missing) | – | – | – |
| de-05 | complete, `no_sources` | – | – | – |
| en-04 | complete ohne Zitat | Notes A1 (Fehlstelle) | – | – |
| en-05 | complete | Folie 3 (Fehlstelle) | [1] Folie 3 (Fehlstelle, unbeantwortbar: im Nenner, passt nie) | 0 von 1 |

- Belege in `Sources` (alle Teile): 6/7 (alle außer en-03); 85,71 %, Wilson 48,69 – 97,43.
- Antworten mit Zitat (beantwortbar, `complete`, mindestens ein Zitat): 4/7 (de-01, de-02, de-03, en-02).
- Zahl der Zitate (vollständige Antworten): 2 + 1 + 2 + 2 + 1 = 8.
- Zitat auf Belegstelle: 5/8 = 62,5 %, Wilson 30,57 – 86,32, Schwelle ⌈0,95 · 8⌉ = 8.
- Ausgänge: complete 7, cancelled 1, failed {generator: 1}, Fehler {model_missing: 1}, `no_sources` 1.
- Unbeantwortbare: richtig 2/3 (de-05, en-04), Fehlstelle in `Sources` 2/3 (en-04, en-05), Fehlstelle zitiert 1/3 (en-05).
- Exit-Code 3 (eine Frage `failed`, eine mit Fehler).

## Drei Wiederholungen (`--repeat 3`)

In der zweiten Wiederholung zitiert de-02 zusätzlich Seite 1 der Prüfordnung (keine Belegstelle): 9 Zitate, 5 auf Belegstellen. Wiederholung 1 und 3 wie oben.

- Je Wiederholung: 5/8, 5/9, 5/8.
- Über alle Zitate mit einem Nenner: 15/25 = 60,0 %, Wilson 40,74 – 76,60, Schwelle ⌈0,95 · 25⌉ = 24.
- Spanne „Zitat auf Belegstelle“ in Prozent: Mittel (62,5 + 55,556 + 62,5) / 3 = 60,185, kleinster 55,556, größter 62,5; Zahl der Zitate: Mittel 8,333, kleinster 8, größter 9.
