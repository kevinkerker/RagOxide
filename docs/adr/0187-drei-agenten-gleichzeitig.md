# 0187: In Phase 1 arbeiten höchstens drei Agenten gleichzeitig

- **Datum:** 2026-11-27
- **Status:** angenommen, ersetzt teilweise [0108](0108-hoechstens-zwei-agenten-gleichzeitig.md)

## Kontext

ADR 0108 begrenzte Phase 1 auf zwei Agenten gleichzeitig, weil mit vier das Nutzungslimit mitten in einer Nachtsession erreicht wurde. Ein Rust-Paket braucht rund 5 bis 7 Stunden reine Arbeitszeit der Agenten; die Kalenderzeit ist deutlich länger, weil Bau, Prüfung und Nacharbeit nacheinander laufen und nur zwei Plätze frei sind.

## Betrachtete Optionen

1. Drei Agenten gleichzeitig.
2. Bei zwei bleiben.
3. Vier oder mehr; beim letzten Versuch wurde das Nutzungslimit erreicht.

## Entscheidung

Option 1 (Inhaber, 2026-11-27).

## Folgen

- Bis zu drei Agenten (Bau, Prüfung, Entwurf) laufen gleichzeitig.
- Mehr Last auf dem Rechner: zeitabhängige Tests und Messungen leiden unter Fremdlast; Messwerte nennen die Last, Zielwerte werden in Phase 2 auf dem Referenzgerät gemessen. Der freie Platz wird vor großen Bauläufen geprüft.
- Erreicht die Nutzung das Limit, gilt wieder höchstens zwei.
