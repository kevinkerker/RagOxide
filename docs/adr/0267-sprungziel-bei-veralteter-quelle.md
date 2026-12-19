# 0267: Bei einer veralteten Quelle springt die Ansicht an die Oberkante des Rahmens „veraltet“

- **Datum:** 2026-12-12
- **Status:** angenommen, ergänzt [0222](0222-veraltete-quelle-jetzt-an-dieser-stelle.md)

## Kontext

M11 in `docs/abnahme-ui-viewer.md` verlangt, dass die Ansicht bei jedem neuen Ziel zur Stelle springt: erster Ausschnitt bzw. erstes markiertes Element oben im sichtbaren Bereich. Bei einer veralteten Quelle zeigt die Ansicht nach ADR 0222 (F-M23) zuerst den Rahmen „veraltet“ mit dem Block „Zitiert bei der Antwort“ und erst darunter den Block „Jetzt an dieser Stelle“ mit dem ersten Ausschnitt. Ein Sprung nach dem Wortlaut von M11 schob Warnung und zitierten Text aus dem Bild (`docs/pruefung/ui-viewer.md`, erster Durchgang, B1 und Frage 1).

## Betrachtete Optionen

1. **Oberkante des Rahmens „veraltet“ (gewählt):** Warnung und Block „Zitiert“ sind sichtbar. Sonst gilt M11 wörtlich.
2. **Erster Ausschnitt im Block „Jetzt“:** M11 wörtlich, Warnung und zitierter Text liegen über dem sichtbaren Bereich.
3. **Warnung als angeheftete Leiste:** der Sprung geht zum ersten Ausschnitt, die Warnung bleibt oben stehen.
4. **Block „Zitiert“ oben:** der zitierte Text als Sprungziel, der Rahmen darüber entfällt.

## Entscheidung

Option 1 (Inhaber, 2026-12-12).

## Folgen

- M11 bekommt eine Ausnahme: Meldet `sourceState` für das Ziel `changed` (F-M23), steht nach dem Sprung die Oberkante des Rahmens „veraltet“ oben im sichtbaren Bereich der Ansicht. In allen anderen Fällen gilt der erste Ausschnitt bzw. das erste markierte Element.
- Der Bau des zweiten Durchgangs verhält sich schon so (`docs/pruefung/ui-viewer.md`, zweiter Durchgang, M11). Die Spezifikation zieht nach.
