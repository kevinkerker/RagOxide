# 0199: Eine Frage über `rewrite_history_tokens` wird nicht umformuliert

- **Datum:** 2026-12-05
- **Status:** angenommen, ergänzt [0100](0100-chatverlauf-nur-zum-umformulieren.md)

## Kontext

Der Umformulierungsaufruf braucht bis 1.000 Token Verlauf, 150 Token festen Anteil und 1.024 Token Antwortreserve; die Frage steckt nur geschätzt im festen Anteil. Ab rund 3.100 Token Frage passt er nicht in 5.120 Token Kontext, und Paket F endet dann mit `Err(InvalidInput)`. Der Vertrag nennt nur den Verlauf als Grund, nicht umzuformulieren (`kb-core/src/answer.rs:189-190`). Frage I-4 in `docs/abnahme-kb-rag.md`.

## Betrachtete Optionen

1. **Eigene Empfehlung:** Ist die Frage länger als `rewrite_history_tokens` (gezählt in der Stufe), wird nicht umformuliert, gesucht wird mit ihr; sonst gilt die Regel des Vertrags. Der Aufruf passt dann immer (1.000 + 1.000 + 150 + 1.024 = 3.174 Token).
2. **State of the Art:** zuerst den Verlauf kürzen, nie die Frage (Budget des Verlaufs = Kontext − Antwortreserve − fester Anteil − Frage, wie LlamaIndex `ChatMemoryBuffer`, nach eigener Kenntnis); weicht von der Auswahl des Vertrags ab, also Änderungsantrag.
3. **Minimal invasiv:** nichts regeln; ab rund 3.100 Token scheitert eine Folgefrage mit `Failed`.
4. **Disruptiv:** die Länge der Frage vor dem Strom begrenzen; Änderungsantrag und Arbeit in Paket K.

## Entscheidung

Option 1 (Inhaber, 2026-12-05).

## Folgen

- In Fall B zählt der `Answerer` die Frage einmal zusätzlich; die Folge der Ereignisse bleibt Fall B, auch wenn nicht umformuliert wird.
- Kein Aufruf an das Antwortmodell überschreitet beim Umformulieren den Kontext.
- Die Regel geht über den im Vertrag genannten Grund hinaus; Kandidat für einen Änderungsantrag (ein Satz im Rustdoc von `Answerer::ask`).
