# 0186: Der Zielwert von C28 gilt ohne Fremdlast und wird in Phase 2 gemessen

- **Datum:** 2026-11-27
- **Status:** angenommen, ergänzt [0165](0165-anfrage-vor-dokumenten-im-embedder.md)

## Kontext

C28 (`docs/abnahme-kb-models.md`) verlangt, dass eine Frage während des Einlesens höchstens 0,5 s auf ihr Embedding wartet; nach ADR 0165 wartet sie nur auf den gerade laufenden Chunk. Der Bau von Paket C hat auf dem Entwicklungsrechner 69 bis 351 ms gemessen, unter 37 bis 76 % Fremdlast aber 500 und 742 ms, weil ein Chunk mit 400 Token dann 0,6 bis 1,1 s dauert.

## Betrachtete Optionen

1. **Eigene Empfehlung:** Die 0,5 s gelten für einen Rechner ohne Fremdlast; unter Fremdlast zählt nur, dass die Frage nach dem laufenden Chunk an die Reihe kommt. Der Zielwert wird in Phase 2 auf dem Referenzgerät gemessen.
2. **State of the Art:** Eine Frage unterbricht den laufenden Lauf in ONNX Runtime, der Chunk wird danach wiederholt; geht über ADR 0165 hinaus.
3. **Minimal invasiv:** die Grenze auf 1,5 s lockern.
4. **Disruptiv:** lange Chunks im Embedder in kürzere Läufe teilen; ändert die Vektoren.

## Entscheidung

Option 1 (Inhaber, 2026-11-27).

## Folgen

- C28 prüft die 0,5 s nur ohne Fremdlast (mit gemessener Last im Bericht); die Reihenfolge prüft es immer.
- Die Messung auf dem Referenzgerät gehört zu Phase 2 (Tempo und Speicher).
