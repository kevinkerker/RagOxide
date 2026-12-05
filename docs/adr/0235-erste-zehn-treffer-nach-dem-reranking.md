# 0235: Für Tor 3 zählen die ersten zehn Treffer der Suche nach dem Reranking

- **Datum:** 2026-12-05
- **Status:** angenommen, ergänzt [0007](0007-zielwerte-tor-3.md)

## Kontext

ADR 0007 setzt „richtige Fundstelle unter den ersten 10 Treffern“ bei mindestens 90 % der Katalogfragen, sagt aber nicht, ob die Liste vor oder nach dem Reranking zählt oder die Quellen der Antwort (höchstens acht, ADR 0082, nur relevante). ADR 0132 nimmt für die Fusion die ersten zwanzig als Maßstab, weil der Reranker sie bekommt. Die Frage stand als N-10 in `docs/abnahme-kb-cli-eval.md` (Widerspruch W9).

## Betrachtete Optionen

1. **Eigene Empfehlung:** `KnowledgeBase::search` im Modus Hybrid mit Reranker wie in der App, die ersten zehn nach dem Reranking; zusätzlich berichtet: Trefferquote@`rerank_candidates` (ob die Belegstelle unter den Kandidaten des Rerankers war) und der Anteil mit Belegen in `Sources`.
2. **State of the Art:** zwei Stufen getrennt, Trefferquote@k vor dem Reranking und Rangmaße wie nDCG danach (nach eigener Kenntnis); die erste Stufe ist über die Fassade nur mit einer zweiten Verdrahtung zu messen.
3. **Minimal invasiv:** die `Sources` der Antwort; strenger, braucht je Frage einen Antwortaufruf und hängt an `min_relevance`.
4. **Disruptiv:** Ziel umformulieren auf „Beleg im Prompt der Antwort“; braucht einen Änderungsantrag an `kb-core` und ein neues ADR zu ADR 0007.

## Entscheidung

Option 1 (Inhaber, 2026-12-05).

## Folgen

- Die Zahl für Tor 3 misst die Suche, die der Nutzer bei „Ähnliche Stellen“ und über MCP sieht.
- Trefferquote@`rerank_candidates` und der Anteil mit Belegen in `Sources` stehen daneben, ohne Zielwert.
- Werte für mehrere k kommen aus einer Liste nur, wenn der Vertrag dieselbe Reihung zusagt (mit Reranker und k höchstens `rerank_candidates`), sonst je k ein eigener Aufruf.
