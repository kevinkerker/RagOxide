# 0227: Ein Zitat gilt als belegend, wenn sein Chunk zu einer Belegstelle der Frage passt

- **Datum:** 2026-12-05
- **Status:** angenommen

## Kontext

ADR 0007 setzt mindestens 95 % „Zitate, die die Aussage tatsächlich belegen“, ohne das Urteil zu regeln. Der Fragenkatalog liefert Fundstellen, keine Aussagen. Ein Lauf ergibt rund 44 Antworten mit je ein bis drei Zitaten, also rund 50 bis 150 Zitate. Die Frage stand als N-2 in `docs/abnahme-kb-cli-eval.md` (Widerspruch W4).

## Betrachtete Optionen

1. **Eigene Empfehlung:** zwei Zahlen: „Zitat auf Belegstelle“ rechnet `kb-eval` in jedem Lauf nach einer Regel; „Zitat belegt die Aussage“ als Zahl für Tor 3 beurteilt ein Mensch über einen Bewertungsbogen je Paar aus Satz und Zitat. Geschätzt 30 bis 60 s je Paar, rund 1 bis 2,5 Stunden bei 100 bis 150 Paaren, mit Wiederholungen das Mehrfache.
2. **State of the Art:** ein lokales Modell als Richter, wie Verfahren zur RAG-Bewertung (RAGAS „faithfulness“, nach eigener Kenntnis; ALCE misst Zitat-Präzision und -Vollständigkeit mit einem NLI-Modell und erreicht gegen menschliche Urteile 85,1 % bzw. 77,6 % Übereinstimmung, Gao u. a., EMNLP 2023, arXiv 2305.14627). Rund 1,7 Stunden Rechenzeit je Lauf; ein Richter mit dieser Übereinstimmung kann 95 % nicht bestätigen.
3. **Minimal invasiv:** nur die Regel: Ein Zitat gilt als belegend, wenn sein Chunk zu einer Belegstelle derselben Frage passt.
4. **Disruptiv:** Regel, Richter und Mensch kombiniert, der Mensch prüft Abweichungen und eine Stichprobe.

## Entscheidung

Option 3 (Inhaber, 2026-12-05). `kb-eval` rechnet „Zitat auf Belegstelle“ nach den Abgleichsregeln des Katalogs (`corpus/questions.toml`, „Matching rules for a measurement“) in jedem Lauf; es gibt keinen Bewertungsbogen, keine Handbewertung und keinen Richter.

## Folgen

- Kein Befehl zum Bewerten, keine Satztrennung, keine Bewertungsdatei in `kb-eval`; kein Aufwand je Lauf außer der Rechenzeit.
- Ein richtig verortetes Zitat für eine falsche Aussage zählt als belegend, ein Zitat auf eine gleichwertige, nicht katalogisierte Stelle als nicht belegend. Das README von `kb-eval` nennt diese Grenze.
- Der Zielwert aus ADR 0007 gilt für diese Zahl (ADR 0237).
- Zitate in Antworten auf unbeantwortbare Fragen passen nie und zählen im Nenner (ADR 0234).
