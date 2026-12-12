# 0228: Paket N prüft in Phase 1 nur über Mocks, gemessen wird in Phase 2

- **Datum:** 2026-12-05
- **Status:** angenommen

## Kontext

Die Pakettabelle verlangt für Paket N „Messlauf erzeugt einen Bericht aus dem Fragenkatalog“; der Katalog braucht die ganze Kette aus Parser, Chunker, Embedding, Index, Reranker und Antwortmodell, Phase 1 erlaubt nur Mocks. C ist nicht abgenommen, H und I sind nicht gebaut. Für Paket I ist eine Ausnahme mit Entwicklungsabhängigkeiten entschieden (I-7), der Katalog bleibt bei N. Die Frage stand als N-3 in `docs/abnahme-kb-cli-eval.md` (Widerspruch W1).

## Betrachtete Optionen

1. **Eigene Empfehlung:** in Phase 1 nur Mocks; die Logik wird an einem eigenen Testkatalog mit Sollwerten geprüft, der Lauf über `corpus/questions.toml` erzeugt den Bericht der Form nach; gemessen wird in Phase 2 nach dem Verdrahten.
2. **State of the Art:** früh an der echten Kette messen: enge Ausnahme nach dem Muster von ADR 0114 und 0178, nur der Suchdurchgang über eine eigene kleine Kette; doppelte Verdrahtung, schwerer Bau, wartet auf C und das Zusammenführen der Welle 2.
3. **Minimal invasiv:** nur Tests der Bausteine, kein Lauf über die Mock-Wissensbasis; die Abnahme der Pakettabelle wäre nicht einmal der Form nach erfüllt.
4. **Disruptiv:** Paket N startet erst, wenn A bis I auf `main` sind, und baut die echte Kette selbst; verlässt die Regel „Kein Paket wartet auf ein anderes“.

## Entscheidung

Option 1 (Inhaber, 2026-12-05).

## Folgen

- Paket N startet sofort und wartet auf kein anderes Paket; es bindet kein Fach-Crate und kein Modell ein, auch nicht als Entwicklungsabhängigkeit.
- Der Bericht aus dem Fragenkatalog hat in Phase 1 nur die Form (alle Korpusdateien scheitern am Mock-Parser) und sagt das in seiner ersten Zeile.
- Die erste echte Messung am Katalog entsteht in Phase 2 mit der Verdrahtung aus ADR 0226; sie ist nicht Teil der Abnahme von Paket N in Phase 1.
