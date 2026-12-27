# 0331: Platz der Fortschrittszeile in der Bibliothek fest reserviert

- **Datum:** 2026-12-27 (Entscheidung des Inhabers vom selben Tag)
- **Status:** angenommen

## Kontext

Mit ADR 0328 erscheinen in der Bibliothek beim Einlesen Balken und Gesamtzeile. Beginnt oder endet das Einlesen, verschiebt sich alles unter den Ordnerkarten um 66 px (vorher 24 px); ein Klick in diesem Moment trifft ein anderes Element oder geht verloren (`docs/todo.md`, „Bibliothek: Derselbe Sprung …“).

## Betrachtete Optionen

1. **Platz für Gesamtzeile und Balken immer reservieren (gewählt);** ohne Einlesen steht dort ein ruhiger Text (z. B. „Alles eingelesen“).
2. Fortschritt in einer festen Leiste am unteren Rand oder als schwebende Karte.
3. Einblenden animieren und Klicks währenddessen abfangen.
4. Nach dem Release beheben.

## Entscheidung

Option 1 (Inhaber, 2026-12-27), vor dem Mac-Release.

## Folgen

- Die Höhe des Bereichs ist in allen Zuständen gleich (Einlesen, Pause, fertig, Fehler, leere Bibliothek); ein Test misst die Lage der Elemente unter den Ordnerkarten vor, während und nach dem Einlesen.
- Texte über die Übersetzungsdatei; schmales Fenster (700 px) bleibt ohne Umbruch, der die Höhe ändert.
