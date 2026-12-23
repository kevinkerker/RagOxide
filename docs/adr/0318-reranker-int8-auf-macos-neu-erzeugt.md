# 0318: Reranker int8 auf macOS neu erzeugt, neue Prüfsumme

- **Datum:** 2026-12-23 (Entscheidung des Inhabers vom selben Tag)
- **Status:** angenommen

## Kontext

Die eigene Datei `model_int8.onnx` von `bge-reranker-v2-m3` (ADR 0077, 0079) sollte im Release `models-1` liegen, das es noch nicht gibt. Nach dem Rezept aus der Analyse `embedding-test` auf dem M6 neu erzeugt, ist sie gleich groß, die Gewichte sind byte-gleich, nur der 93-KB-Graph, den der Optimierer von ONNX Runtime schreibt, weicht ab (vermutlich Reihenfolge; Windows gegen macOS). Kurzprobe gegen PyTorch float32: Spearman 0,965, Top-1 je Frage gleich. Der Embedding-Graph `model_q8_acc4.onnx` kam byte-gleich heraus. Protokoll im Projektgedächtnis `analyse/modelle-neu-erzeugt-2026-12-23.md`.

## Betrachtete Optionen

1. **Die auf dem Mac erzeugte Datei mit neuer Prüfsumme (gewählt).**
2. Die Datei vom Windows-Rechner (alte Prüfsumme).
3. Die fertige Datei von onnx-community (anders quantisiert).

## Entscheidung

Option 1 (Inhaber, 2026-12-23).

## Folgen

- `models.toml` und der Erwartungswert in `kb-core/tests/manifest.rs` tragen die SHA-256 `71b1e8e8106af620fe34c5c88d8c9d951de7ab74813d1482ae3958ba4f6f1950` (Änderung an `kb-core` als direkte Folge dieser Entscheidung).
- C23, C24 und C30 werden in B17 auf dem M6 mit dieser Datei gemessen; `min_relevance` wird dort bestätigt.
- Das Release `models-1` enthält diese Datei; veröffentlicht wird es vom Inhaber.
