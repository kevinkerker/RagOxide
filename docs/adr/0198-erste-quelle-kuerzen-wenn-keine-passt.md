# 0198: Passt keine relevante Quelle ins Budget, wird die erste am Ende gekürzt

- **Datum:** 2026-12-05
- **Status:** angenommen, ergänzt [0081](0081-prompt-obergrenze-4000-token.md)

## Kontext

Der Vertrag regelt nur „keine relevante Quelle“; `Sources` ist schon gesendet, wenn der Prompt gezählt wird (`kb-core/src/answer.rs:249-252`), und ein `no_sources` mit nicht leerem `Sources` verwirft der Prüfer der Folge. Der Mock ruft das Modell dann ohne Quelle auf, die Pakettabelle verlangt „ohne Treffer keine erfundene Antwort“. Eintreten wird der Fall erst bei sehr langen Fragen oder Köpfen. Frage I-3 in `docs/abnahme-kb-rag.md`.

## Betrachtete Optionen

1. **Eigene Empfehlung:** kein Antwortaufruf; `Done` mit `Failed { kind: InvalidInput }` und leerem Text.
2. **State of the Art:** die erste Quelle am Ende kürzen, bis sie passt, wie Frameworks Chunks auf den freien Kontext zuschneiden (LlamaIndex `PromptHelper`, nach eigener Kenntnis). Das Modell sieht einen Teil der Quelle, das Zitat zeigt auf den ganzen Chunk.
3. **Minimal invasiv:** wie der Mock das Modell ohne Quelle aufrufen; eine unbelegte Antwort.
4. **Disruptiv:** die Länge der Frage vor dem Strom begrenzen; Änderungsantrag und Arbeit in Paket K.

## Entscheidung

Option 2 (Inhaber, 2026-12-05). „Nur die vorderen Treffer“ (`answer.rs:250-251`) wird so ausgelegt, dass der vorderste Treffer gekürzt im Prompt stehen darf.

## Folgen

- Gekürzt wird nur, wenn schon die erste Quelle die Grenze überschreitet; sonst gilt weiter, dass die erste Quelle, die nicht passt, und alle späteren wegfallen.
- `Sources` und `Citation::chunk` tragen den ganzen Chunk; das Modell sah nur sein Anfangsstück.
- Wie gekürzt wird und was gilt, wenn nicht einmal ein Anfangsstück passt (die Frage füllt die Grenze allein), legt `docs/abnahme-kb-rag.md` fest (F-I5, I21).
- Kandidat für einen Änderungsantrag: ein Satz im Rustdoc von `Answerer::ask` zu diesem Fall.
