# 0201: Scheitert der Reranker in einer Frage, gilt für sie die Reihenfolge der Suche

- **Datum:** 2026-12-05
- **Status:** angenommen, ergänzt [0183](0183-ausweich-reranker-gte-multilingual.md); ergänzt durch [0278](0278-mock-answerer-faellt-zurueck.md)

## Kontext

`ModelManifest::select` nimmt den Eintrag mit der kleinsten `preference`, also immer `bge-reranker-v2-m3`; `gte-multilingual-reranker-base` wird nicht geladen, solange bge in `models.toml` steht. Der `Answerer` bekommt einen fertigen Reranker und kann nicht selbst wechseln. Nach dem Vertrag endet jeder Fehler im Strom von `ask` in einem `Done` mit `Failed` (`kb-core/src/traits.rs:534-537`), ein Fehler des Rerankers also auch. Frage I-6 in `docs/abnahme-kb-rag.md`.

## Betrachtete Optionen

1. **Eigene Empfehlung:** kein Wechsel zur Laufzeit; das Verhalten gehört zur App in Phase 2. Fehlt oder scheitert der Hauptreranker beim Laden, gilt das wie ein fehlendes Modell der Grundausstattung (ADR 0036); scheitert `rerank` in einer Frage, endet sie mit `Failed(Model)`.
2. **State of the Art:** bei einem Fehler des Rerankers für diese Frage auf die Reihenfolge der Suche und `min_similarity` zurückfallen, wie Azure AI Search mit `semanticErrorHandling: partial` die Grundergebnisse liefert (nach eigener Kenntnis). Die Antwort kommt, aber schlechter (Platz 1 bei 37 statt 45 von 52 Fragen, ADR 0078); `no_sources` ist dann praktisch unmöglich, und der Vertrag hat kein Feld, das der Oberfläche den Rückfall zeigt.
3. **Minimal invasiv:** nichts festlegen; das Verhalten ergibt sich beim Verdrahten in Phase 2.
4. **Disruptiv:** Der `Answerer` bekommt beide Reranker und wechselt selbst; Änderungsantrag, mehr Speicher, Download von rund 358 MB.

## Entscheidung

Option 2 (Inhaber, 2026-12-05).

## Folgen

- Scheitert der Reranker in `ask`, nimmt die Frage die Treffer des Index in dessen Reihenfolge, ohne `rerank_score`, relevant ab `vector_score >= min_similarity`, und läuft ohne `Failed` weiter. Fehler von Embedder und Index enden weiter mit `Failed`. `search` fällt nicht zurück. Einzelheiten in `docs/abnahme-kb-rag.md` (F-I3, I53).
- Weil `min_similarity` 0,3 mit EmbeddingGemma 2 nichts filtert, gibt es im Rückfall praktisch kein `no_sources`.
- Die Oberfläche sieht den Rückfall nicht. Kandidat für einen Änderungsantrag: ein Feld oder Ereignis, das ihn zeigt.
- Der Satz „every failure there ends in a Done with Failed“ im Rustdoc von `Answerer::ask` gilt für den Reranker nicht mehr; das braucht einen Änderungsantrag am Rustdoc. `kb-rag` setzt den Rückfall schon vorher um.
- Laden des Rerankers, ein fehlender Reranker und ein Wechsel auf den Ausweich-Reranker bleiben Sache der App in Phase 2; der Ausweich-Reranker gilt erst, wenn eine neue Fassung von `models.toml` ihn zur ersten Wahl macht, mit seiner Schwelle nach [0197](0197-min-relevance-je-reranker-in-models-toml.md).
