# 0269: „Ganzes Dokument“ bleibt vorerst ohne virtualisierte Liste

- **Datum:** 2026-12-12
- **Status:** angenommen

## Kontext

M27 in `docs/abnahme-ui-viewer.md` verlangt, dass „Ganzes Dokument“ bei 10.000 Elementen die Stelle in höchstens 1 s zeigt und beim Scrollen bedienbar bleibt. Die Stelle erscheint nach 442 bis 542 ms; M27 ist bestanden. Beim schnellen Scrollen dauern einzelne Frames aber 140 bis 390 ms, weil die Ansicht alle Elemente rendert (`docs/pruefung/ui-viewer.md`, erster Durchgang, Messwerte).

## Betrachtete Optionen

1. **Vorerst so lassen (gewählt):** Eintrag für Phase 2 mit dem Ziel „längster Frame höchstens 50 ms“.
2. **Jetzt virtualisieren:** nur sichtbare Elemente rendern; Nacharbeit an M mit neuem Prüfdurchgang.
3. **CSS `content-visibility`:** der Browser überspringt das Rendern verdeckter Teile; kleiner Eingriff, Wirkung zu messen.
4. **Ausschnitt mit „Mehr laden“:** nur ±500 Elemente um die Stelle, Rest auf Anforderung.

## Entscheidung

Option 1 (Inhaber, 2026-12-12).

## Folgen

- M27 bleibt unverändert und bestanden.
- `docs/todo.md` führt den Punkt für Phase 2: längster Frame beim schnellen Scrollen bei 10.000 Elementen höchstens 50 ms, gemessen wie im Prüfbericht.
