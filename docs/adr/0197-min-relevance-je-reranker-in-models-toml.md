# 0197: `min_relevance` steht am Reranker-Eintrag in `models.toml`

- **Datum:** 2026-12-05
- **Ergänzt durch:** ADR 0332 (bge 0,002)
- **Status:** angenommen, ergänzt [0183](0183-ausweich-reranker-gte-multilingual.md) und beantwortet die dort offene Frage, wo der Wert je Modell steht

## Kontext

Nach ADR 0183 gilt `min_relevance` 0,1 nicht modellübergreifend: Die richtige Stelle hat im Median 0,82 bei `bge-reranker-v2-m3` und 0,585 bei `gte-multilingual-reranker-base` (Minimum 0,280). Der Vertrag hat einen Wert in `PipelineConfig` (`kb-core/src/config.rs:273-275`), der `Reranker` nennt sein Modell nicht, und der `Answerer` bekommt nur ein fertiges `Arc<dyn Reranker>`; `kb-rag` kann den Wert je Modell nicht selbst wählen. Frage I-2 in `docs/abnahme-kb-rag.md`.

## Betrachtete Optionen

1. **Eigene Empfehlung:** `kb-rag` bleibt modellneutral und nimmt die Schwellen aus der übergebenen `PipelineConfig`; Paket I misst die Verteilung der Scores und schlägt Werte je Modell vor, wo sie stehen, bleibt für Phase 2.
2. **State of the Art:** Schwelle je Modell aus eigenen Daten kalibrieren und am Modell führen, als Feld `min_relevance` am Reranker-Eintrag in `models.toml` (Cohere Rerank überlässt die Schwelle dem Anwender, LlamaIndex filtert je Pipeline mit `SimilarityPostprocessor`, nach eigener Kenntnis). Änderungsantrag an `ModelEntry` und `validate`; die App reicht den Wert des gewählten Rerankers durch.
3. **Minimal invasiv:** 0,1 und 0,3 für alle Modelle, keine Messung in Paket I.
4. **Disruptiv:** relative Schwelle (mindestens 50 % des besten Scores der Frage, Boden 0,05); Änderungsantrag, weil der Vertrag die feste Schwelle vorschreibt.

## Entscheidung

Option 2 (Inhaber, 2026-12-05).

## Folgen

- Änderungsantrag an `kb-core`: `ModelEntry` bekommt `min_relevance`, Pflicht bei der Rolle `reranker` und sonst verboten (wie `dimension` bei Embedding-Modellen); `validate` prüft, dass der Wert endlich ist und in `[0, 1]` liegt. `models.toml` bekommt je Reranker einen Wert. Ob dafür `schema_version` steigt, klärt der Antrag; die Typen für die Oberfläche (`ts-rs`) ändern sich mit.
- Die App setzt beim Bau der `PipelineConfig` den Wert des gewählten Rerankers als `min_relevance` ein (Verdrahtung in Phase 2). `kb-rag` bleibt modellneutral, liest weiter `PipelineConfig` und hängt nicht vom Antrag ab.
- Paket I misst trotzdem an den 52 Fragen die Verteilung der Scores der richtigen und der besten falschen Stelle für bge und gte und schlägt die Werte für `models.toml` vor; Phase 2 stellt sie am Fragenkatalog ein.
- Ein Modellwechsel bringt seine Schwelle mit; `min_similarity` (ohne Reranker) bleibt in `PipelineConfig`.
