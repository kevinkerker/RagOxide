# 0245: Embedder und Reranker werden nach fünf Minuten ohne Aufruf entladen

- **Datum:** 2026-12-05
- **Status:** angenommen, ergänzt [0078](0078-reranker-bewertet-20-kandidaten.md) und [0170](0170-grosse-antwortmodelle-nach-fuenf-minuten-entladen.md)

## Kontext

Der Zielwert „Arbeitsspeicher im Leerlauf, ohne geladenes Antwortmodell, höchstens 500 MB“ (ADR 0007) ist mit geladenen Modellen nicht erreichbar: Embedder und Reranker belegen zusammen rund 1,2 GB (`docs/pruefung/kb-models.md`, Risiko b). Paket O lädt sie erst bei der ersten Nutzung (`docs/abnahme-app.md`, F-O3). Neu laden kostet im Test von C beim Embedder 1,5 bis 3,5 s und beim Reranker 2,3 bis 4,3 s; 20 Kandidaten zu reranken dauert 6 bis 9 s, und die Quellenliste soll nach höchstens 10 s stehen (ADR 0078). Für die großen Antwortmodelle gilt schon ein Entladen nach fünf Minuten (ADR 0170).

## Betrachtete Optionen

1. **Eigene Empfehlung:** in O nichts entladen, nur messen; Phase 2 entscheidet auf dem Referenzgerät.
2. **State of the Art:** Embedder und Reranker nach 5 Minuten ohne Aufruf fallen lassen, wie ADR 0170 für das Antwortmodell.
3. **Minimal invasiv in der Wirkung:** nur den Reranker entladen.
4. **Disruptiv:** den Zielwert neu fassen oder Embedder und Reranker in einen eigenen Arbeitsprozess legen.

## Entscheidung

Option 2 (Inhaber, 2026-12-05).

## Folgen

- Die Hüllen der App lassen Embedder und Reranker je für sich fallen, wenn sie 5 Minuten lang nicht aufgerufen wurden. Ein laufender Aufruf und ein laufendes Einlesen zählen nicht als Leerlauf. Der nächste Aufruf lädt neu, bei gleichzeitigen Aufrufen einmal. Die Zeit ist ein Parameter mit dem Standard 5 Minuten; Phase 2 stellt sie ein.
- Der Tokenizer, den der Chunker über den Zähler hält, bleibt geladen (rund 32 MB).
- Die erste Suche nach einer Pause wartet zusätzlich 3,8 bis 7,8 s auf das Laden. Die 10 s aus ADR 0078 sind nach einer Pause nicht zu halten; das ist eine bewusst angenommene Folge. Der Zielwert aus ADR 0078 gilt damit für eine Suche mit geladenen Modellen; die Messung auf dem Referenzgerät nennt beide Fälle.
- Ob das Fallenlassen den Speicher von ONNX Runtime ganz freigibt, misst Paket O. Gibt es ihn nicht frei, steht das im Bericht, mit einem Antrag an C oder als Aufgabe für Phase 2.
- Der Leerlauf nach einer Pause liegt nahe am Zielwert aus ADR 0007; verglichen wird der Wert nach dem Entladen.
