# 0202: Paket I testet mit echten Modellen über `kb-models` und `kb-llm` als Entwicklungsabhängigkeiten

- **Datum:** 2026-12-05
- **Status:** angenommen, ergänzt [0114](0114-enge-ausnahmen-vom-eigenen-verzeichnis.md); ergänzt durch [0263](0263-welle-2-ohne-warten-auf-models-1.md) (I wartet nicht mehr auf `models-1`) und [0282](0282-fassung-13-nach-dem-merge-der-welle-2.md) (I startet nach `kb-core` Fassung 13 und der Nacharbeit von F)

## Kontext

Der Plan erlaubt in Phase 1 nur `kb-core` als Abhängigkeit eines Fach-Crates und sagt „Kein Paket wartet auf ein anderes“. Echte Modelle hießen für Paket I, `kb-models` und `kb-llm` einzubinden; der Fragenkatalog bräuchte zusätzlich `kb-parse`, `kb-chunk` und `kb-index`. C und F sind nicht auf `main`, C wartet auf das Release `models-1`. Frage I-7 in `docs/abnahme-kb-rag.md`.

## Betrachtete Optionen

1. **Eigene Empfehlung:** enge Ausnahme nach dem Muster von ADR 0114 und 0178: `kb-rag` darf `kb-models` und `kb-llm` nur unter `[dev-dependencies]` einbinden, für Tests und ein Messprogramm, die nur mit `RAGOXIDE_TEST_APP_MODELS_DIR` und `RAGOXIDE_TEST_LLAMA_SERVER_DIR` laufen; Index ist `MockIndex` mit echten Vektoren; gemessen wird an den 52 Fragen des Embedding-Tests. Voraussetzung: C und F sind vor dem Start von I auf `main`.
2. **State of the Art:** Mocks plus aufgezeichnete Antworten echter Modelle als Testdaten (Aufnehmen und Abspielen); keine Trefferquote.
3. **Minimal invasiv:** nur Mocks und eigene Testdoubles; die Messung liegt ganz bei Paket N.
4. **Disruptiv:** alle abgenommenen Crates als Entwicklungsabhängigkeit, Messung am Fragenkatalog über die 19 Dokumente.
5. **Katalog über Belegstellen:** wie Option 1, dazu ein kleiner Index aus den Belegstellen des Fragenkatalogs.

## Entscheidung

Option 1 (Inhaber, 2026-12-05).

## Folgen

- Die Bibliothek `kb-rag` hängt weiter nur von `kb-core` ab; `kb-models` und `kb-llm` stehen nur unter `[dev-dependencies]`. Andere Fach-Crates bleiben ausgeschlossen.
- Tests mit echten Modellen laufen nur lokal mit gesetzten Variablen, nie in der CI, und prüfen die Prüfsummen gegen `models.toml`.
- Paket I startet erst, wenn C und F nach `main` zusammengeführt sind, abweichend von „Kein Paket wartet auf ein anderes“; damit wartet I auf das Release `models-1`.
- Gemessen wird an den 52 Fragen; der Fragenkatalog bleibt bei Paket N in Phase 2. Die Messungen zu [0197](0197-min-relevance-je-reranker-in-models-toml.md) und [0200](0200-zwanzig-kandidaten-mit-messung.md) finden statt.
