# 0317: H46 auf macOS relativ zur Leerlauf-Lücke

- **Datum:** 2026-12-23 (Entscheidung des Inhabers vom selben Tag)
- **Status:** angenommen, ergänzt [0258](0258-zeittests-mit-fremdlast-als-parameter.md) für macOS

## Kontext

H46 verlangt, dass eine Task, die alle 10 ms tickt, während der Arbeit von H keine Lücke über 50 ms hat. Auf dem Runner `macos-latest` liegt schon die Lücke ohne jede Arbeit bei 55 bis 109 ms (Zeitgeber der VM, gemessen bei der Härtung der Zeittests am 2026-12-23). ADR 0258 hatte dafür als Option 2 eine Grenze relativ zur Leerlauf-Lücke betrachtet und Option 1 (Lastregel) gewählt.

## Betrachtete Optionen

Wie in ADR 0258. Für macOS gewählt: **Option 2**, H46 höchstens das Doppelte der gemessenen Lücke ohne Arbeit, mindestens 50 ms.

## Entscheidung

Option 2 für H46 auf macOS (Inhaber, 2026-12-23). Unter Windows bleibt H46 nach ADR 0258 (Option 1).

## Folgen

- H46-mac in `docs/abnahme-kb-ingest.md`: Der Test misst zuerst die Leerlauf-Lücke derselben Laufzeit (gleiche Tickfrequenz, ohne H) und verlangt dann höchstens `max(50 ms, 2 × Leerlauf-Lücke)`; die Lastregel aus ADR 0258 gilt zusätzlich.
- Der Ausschluss von H46 im macOS-Job der CI entfällt, sobald der Test so gebaut ist.
