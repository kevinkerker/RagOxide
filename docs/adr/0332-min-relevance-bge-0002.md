# 0332: `min_relevance` für bge-reranker-v2-m3 auf 0,002 gesenkt

- **Datum:** 2026-12-27 (Entscheidung des Inhabers vom selben Tag)
- **Status:** angenommen, ergänzt [0197](0197-min-relevance-je-reranker-in-models-toml.md); der Startwert 0,1 in `docs/abnahme-kb-core.md` (Ä1) gilt für bge nicht mehr

## Kontext

Im Test der Mac-App antwortete RagOxide auf „loch position im redzero Gehäuse?“ mit „Keine passenden Quellen gefunden.“, obwohl die Antwort auf einer eingelesenen Folie steht („Jeweils 35mm vom Rand entfernt.“). Die Suche liefert die Folie auf Platz 1, der Reranker gibt ihr 0,021, die Schwelle 0,1 verwirft sie.

Messung am 2026-12-27 mit dem Index der App (ein Dokument, 12 Abschnitte):

| Frage | bester Score der richtigen Folie | höchster Score überhaupt |
|---|---|---|
| Position des Lochs, zwei Formulierungen mit Antwort auf der Folie | 0,004 und 0,021 | gleich |
| nicht im Dokument, aber gleiches Thema (Schutzart, Drehmoment) | – | 0,003 und 0,008 |
| fremdes Thema (drei Fragen) | – | 0,00003 |

An den 52 Fragen des Embedding-Tests (I44, 2026-12-26) lag die richtige Stelle beim 5-%-Quantil bei 0,024 und beim 10-%-Quantil bei 0,056; 0,1 verwarf dort mehr als jede zehnte richtige Stelle.

## Betrachtete Optionen

1. **0,002 (gewählt):** findet auch die knappe Folie bei 0,004; fremde Themen bleiben draußen, themennahe Fragen ohne Antwort gehen an das Modell.
2. 0,01: weniger schwache Quellen, die Folie fällt bei einer der zwei Formulierungen weiter heraus.
3. 0,1 behalten und die Folien anders aufbereiten: Ohne Bildnummern und mit Folientitel blieb der Score unter 0,03.
4. Vor der Änderung am Fragenkatalog messen.

## Entscheidung

Option 1 (Inhaber, 2026-12-27).

## Folgen

- Geändert ist nur der Eintrag `bge-reranker-v2-m3` in `models.toml`. `gte-multilingual-reranker-base` und der Standard in `PipelineConfig` (Tests, Mocks) bleiben bei 0,1.
- „Keine passenden Quellen gefunden.“ kommt seltener. Bei themennahen Fragen ohne Antwort sagt nun das Antwortmodell, dass die Quellen nichts dazu enthalten, und zitiert dabei teils trotzdem (E4B, je fünf Läufe).
- Mehr schwache Quellen im Prompt: Bei „loch position …“ antwortete E4B mit 0,002 in 3 von 5 Läufen richtig, mit 0,01 in 5 von 5.
- Nicht gelöst: Was nur im Bild steht („Erdungsloch“), findet auch die niedrigere Schwelle nicht.
- Phase 2 bestätigt den Wert am Fragenkatalog.
