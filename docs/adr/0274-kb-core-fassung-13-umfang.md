# 0274: `kb-core` Fassung 13 umfasst die Änderungsanträge Ä1 bis Ä8

- **Datum:** 2026-12-12
- **Status:** angenommen; ergänzt durch [0286](0286-xlsb-als-eigenes-format-in-fassung-13.md) (Ä9)

## Kontext

Für `kb-core` Fassung 13 sind acht Änderungsanträge gesammelt (`docs/abnahme-kb-core.md`, Fassung 13, „Übersicht der Anträge“): `min_relevance` am Reranker-Eintrag (Ä1, ADR 0197), Rückfall ohne Reranker (Ä2, ADR 0201), Sampling je Antwortmodell (Ä3, ADR 0254), Schalter für MCP (Ä4, ADR 0212), eigene Fehlerart für „Datenbank in Benutzung“ (Ä5), Index im `MockStore` (Ä6), Rustdoc von `watch` (Ä7) und ein Prompt über dem Kontext (Ä8). Daneben stehen weitere Kandidaten aus Abnahmen und Berichten. Frage K13-1.

## Betrachtete Optionen

1. **Ä1 bis Ä8 (gewählt, Empfehlung):** K57 bis K70; die übrigen Kandidaten bleiben in der Liste.
2. **State of the Art:** zusätzlich Klarstellungen zu schon entschiedenen ADRs (F-I13, F-J14, F-C11, F-D18), rund 10 bis 15 Sätze mehr.
3. **Minimal:** nur Ä1 bis Ä3; J, N, O, H, I und F bleiben bei ihren Notlösungen.
4. **Disruptiv:** zusätzlich die Kandidaten mit neuen Methoden; jeder braucht vorher ein eigenes ADR.

## Entscheidung

Option 1 (Inhaber, 2026-12-12).

## Folgen

- Fassung 13 umfasst Ä1 bis Ä8 in der Form der übrigen Entscheidungen dieser Runde. Mit ADR 0279 wird Ä4 nicht in `kb-core` umgesetzt, sondern in der App; K63 entfällt.
- Die Kandidaten in „Weitere Kandidaten“ bleiben in Abnahmen und Berichten stehen. Die Unterstützung von `.xlsb` (ADR 0264) braucht eine Änderung an `DocumentFormat` und ist nicht Teil von Ä1 bis Ä8.
