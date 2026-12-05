# 0200: Der Reranker bewertet weiter 20 Kandidaten, Paket I misst 5, 10 und 20

- **Datum:** 2026-12-05
- **Status:** angenommen, ergänzt [0078](0078-reranker-bewertet-20-kandidaten.md)

## Kontext

ADR 0078 hat 20 Kandidaten entschieden, der Vertrag holt `max(limit, rerank_candidates)` aus dem Index. Für 20 Kandidaten mit `bge-reranker-v2-m3` gibt es zwei Messwerte: 4,96 s (ADR 0183) und 6,2 bis 6,8 s unter Last im Bau von Paket C; auf dem Referenzgerät ergäben sich gerechnet 7,4 bis 17 s gegen den Zielwert von 10 s. Frage I-5 in `docs/abnahme-kb-rag.md`.

## Betrachtete Optionen

1. **Eigene Empfehlung:** 20 aus `PipelineConfig`, keine eigene Logik; Paket I misst Treffer und Zeit mit 5, 10 und 20 Kandidaten für beide Reranker.
2. **State of the Art:** 50 Kandidaten wie verbreitete Beispiele (meist mit GPU); rund 12 bis 17 s mit bge auf dem Entwicklungsrechner, Zielwert verfehlt.
3. **Minimal invasiv:** 20, ohne Messung in Paket I.
4. **Disruptiv:** Zeitbudget statt fester Zahl oder `Sources` vor und nach dem Reranking; Änderungsantrag und Arbeit in Paket K.

## Entscheidung

Option 1 (Inhaber, 2026-12-05).

## Folgen

- `kb-rag` nimmt `rerank_candidates` aus `PipelineConfig` und hat keine eigene Regel zur Zahl der Kandidaten.
- Paket I liefert Trefferquote und Zeit mit 5, 10 und 20 Kandidaten für `bge-reranker-v2-m3` und `gte-multilingual-reranker-base`; Phase 2 hat damit Messwerte für die Regel aus ADR 0083 (erst weniger Quellen, dann weniger Kandidaten).
- Der Zielwert von 10 s gilt auf dem Referenzgerät in Phase 2 und droht dort mit bge zu reißen.
