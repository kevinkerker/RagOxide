# 0204: 128 Token des Prompt-Budgets bleiben für die Chat-Vorlage frei

- **Datum:** 2026-12-05
- **Status:** angenommen, ergänzt [0081](0081-prompt-obergrenze-4000-token.md)

## Kontext

`count_tokens` zählt ohne Chat-Vorlage (`kb-core/src/traits.rs:280-281`), die Rechnung in `kb-core/src/config.rs:239-242` zählt die Vorlage aber in die 4.000 Token. Beim gemessenen Prompt kostete sie 96 Token (`docs/abnahme-kb-llm.md:156`); 4.000 + 96 + 1.024 = 5.120 schöpft den Kontext genau aus. Mit zwei Nachrichten oder einer anderen Stufe kann die Vorlage mehr kosten. Frage I-9 in `docs/abnahme-kb-rag.md`.

## Betrachtete Optionen

1. **Eigene Empfehlung:** Reserve vom Budget abziehen: `kb-rag` zählt gegen `prompt_token_budget` − 128 (mit den Startwerten 3.872 Token); Paket I misst die tatsächliche Vorlage je Stufe, Phase 2 setzt die Reserve danach.
2. **State of the Art:** den echten Prompt mit Vorlage zählen (etwa `/apply-template` und `/tokenize` bei `llama-server`, nach eigener Kenntnis); Änderungsantrag an `count_tokens` und Erweiterung von Paket F.
3. **Minimal invasiv:** gegen 4.000 ohne Reserve zählen.
4. **Disruptiv:** `context_tokens` auf 5.376 erhöhen; Änderung des Startwerts in `kb-core`.

## Entscheidung

Option 1 (Inhaber, 2026-12-05).

## Folgen

- Keine Vertragsänderung: Der Prompt bleibt im Budget, die Reserve ist eine Regel von `kb-rag`.
- 128 Token Spielraum über der Messung; bei vollen Chunks fällt öfter die achte Quelle weg, zusammen mit der längeren Anweisung nach [0195](0195-prompt-nach-zitat-engines-mit-beispiel.md) meist.
- Paket I misst die Vorlage je vorhandener Stufe; liegt sie über 128 Token, geht das als Befund an Phase 2.
- Der Text der Rechnung in `config.rs` bleibt ungenau; Kandidat für einen Änderungsantrag.
