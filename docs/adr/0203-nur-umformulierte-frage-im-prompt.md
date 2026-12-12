# 0203: Im Prompt der Antwort steht nur die umformulierte Frage

- **Datum:** 2026-12-05
- **Status:** angenommen, ergänzt [0100](0100-chatverlauf-nur-zum-umformulieren.md)

## Kontext

Der Vertrag zählt „instruction, sources and question“ (`kb-core/src/traits.rs:523-525`) und sagt nicht, welche Frage. Der Mock setzt die ursprüngliche ein und sucht auch mit ihr; ohne Verlauf im Prompt (ADR 0100) versteht das Modell eine elliptische Folgefrage wie „Und ab wann gilt das?“ sonst nicht. Frage I-8 in `docs/abnahme-kb-rag.md`.

## Betrachtete Optionen

1. **Eigene Empfehlung:** beide: die umformulierte Frage und der ursprüngliche Wortlaut, wenn er abweicht; kostet die Frage zweimal im Budget.
2. **State of the Art:** nur die umformulierte Frage, wie die `ConversationalRetrievalChain` von LangChain mit `rephrase_question=True` und die `CondenseQuestionChatEngine` von LlamaIndex (nach eigener Kenntnis). Am wenigsten Token; geht beim Umformulieren ein Formwunsch verloren, fehlt er.
3. **Minimal invasiv:** die ursprüngliche Frage wie im Mock.
4. **Disruptiv:** den Verlauf doch in den Prompt der Antwort nehmen (Option 2 aus ADR 0100); neues ADR und Vertragstext, weniger Quellen.

## Entscheidung

Option 2 (Inhaber, 2026-12-05).

## Folgen

- Wurde umformuliert, steht im Prompt der Antwort nur das Ergebnis des Umformulierens; wird nicht umformuliert (Verlauf passt nicht, lange Frage nach [0199](0199-lange-frage-nicht-umformulieren.md), leeres Ergebnis), steht dort die ursprüngliche Frage. Gezählt wird, was im Prompt steht.
- Wünsche zur Form („kürzer“, „als Liste“) erreichen das Modell nur, wenn das Umformulieren sie erhält; ein schlechtes Umformulieren wirkt direkt auf die Antwort. Phase 2 misst die Güte.
- Kandidat für einen Änderungsantrag: ein Satz im Rustdoc von `Answerer::ask`, welche Frage im Prompt steht.
