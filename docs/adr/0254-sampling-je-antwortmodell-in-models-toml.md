# 0254: Temperatur, `top_p` und `top_k` stehen je Antwortmodell in `models.toml`

- **Datum:** 2026-12-05
- **Status:** angenommen, ergänzt [0196](0196-sampling-als-startschalter-in-paket-f.md); ergänzt durch [0276](0276-sampling-als-drei-flache-felder.md)

## Kontext

Nach [0196](0196-sampling-als-startschalter-in-paket-f.md) setzt Paket F `top_p` und `top_k` als Startschalter von `llama-server`; offen blieb, woher die Werte je Modell kommen. F darf nach F04 (`docs/abnahme-kb-llm.md`) keine Modellnamen im Code haben und nicht nach Modell verzweigen. `ModelEntry` lehnt unbekannte Schlüssel ab (`kb-core/src/config.rs:465`), Werte in `models.toml` brauchen also Felder in `kb-core` (Widerspruch W15 in `docs/abnahme-kb-rag.md`). Die Temperatur setzt bisher `kb-rag` als eine Konstante für alle Stufen je Anfrage (`GenerationRequest::temperature`, `None` heißt Standard des Servers; `kb-core/src/answer.rs:51-52`).

## Betrachtete Optionen

1. **Feld in `models.toml` (Empfehlung):** `ModelEntry` bekommt für Antwortmodelle Felder für Temperatur, `top_p` und `top_k` (Änderungsantrag Ä3 an `kb-core`, gebündelt mit Ä1 nach [0197](0197-min-relevance-je-reranker-in-models-toml.md) in Fassung 13); F liest die Werte beim Start von `llama-server`. Jedes Modell, auch das Ausweichmodell Qwen3.5-4B, bekommt die Werte seiner Modellkarte.
2. **Ein fester Wert für alle Modelle:** keine Änderung an `kb-core`; das Ausweichmodell bekommt die Werte von Gemma 4.
3. **Nur Temperatur:** `top_p` und `top_k` bleiben beim Standard des Servers.
4. **Später mit Phase 2:** bis zur Messung mit `kb-eval` beim Standard des Servers bleiben und erst dann entscheiden.

## Entscheidung

Option 1 (Inhaber, 2026-12-05).

## Folgen

- Ä3 ist nicht mehr bedingt und kommt mit Ä1 in `kb-core` Fassung 13 (Felder, Prüfung in `validate`, Werte je Antwortmodell in `models.toml`; zu klären im Antrag: Pflicht oder wahlweise, `schema_version`, Typen für die Oberfläche, Tests in `kb-core/tests/manifest.rs`).
- Die Nacharbeit von F nach 0196 folgt nach Fassung 13: `llama-server` startet jede Stufe mit den Werten des Eintrags aus `models.toml`; F bleibt ohne Modellnamen (F04). Dazu ein Kriterium in `docs/abnahme-kb-llm.md` und ein weiterer Prüfdurchgang.
- Kommt die Temperatur aus `models.toml`, darf `kb-rag` sie nicht mehr je Anfrage überschreiben (ein Wert in `GenerationRequest::temperature` gilt vor dem Startwert des Servers); die Konstante nach F-I4 in `docs/abnahme-kb-rag.md` ist dann nachzuziehen. Bis Fassung 13 gilt F-I4 unverändert.
- Der Vertrag der Antwort (`GenerationRequest`, `Generator`) bleibt unverändert.
