# 0225: Im schmalen Fenster bleibt die Dokumentansicht ganz in der Belegspalte

- **Datum:** 2026-12-05
- **Status:** angenommen, ergänzt [0034](0034-rahmen-antwort-und-beleg.md) und [0038](0038-dokumentansicht-ausschnitt-mit-lageplan.md)

## Kontext

Die Belegspalte kann 320 px schmal sein; im schmalen Fenster (unter 700 px) stehen Antwort und Belege untereinander, und die Seite scrollt als Ganzes (ADR 0034). Der Ausschnitt ist für diese Breiten gemacht, „Ganze Seite“ hat dort sehr kleine Schrift. Eine eigene Route oder ein zweites Fenster für Dokumente ist verworfen (ADR 0034, ADR 0038). Die Frage stand als M-7 in `docs/abnahme-ui-viewer.md`.

## Betrachtete Optionen

1. **Empfehlung des Projektmanagers:** alles in der Spalte: Lageplan und Ausschnitt untereinander, „Ganze Seite“ in einem eigenen scrollbaren Kasten mit Zoom, „Zur Antwort“ wie heute.
2. Vollfläche über dem Rahmen, von M als feste Ebene gelegt.
3. Eigene Route `viewer` im schmalen Fenster.
4. „Ganze Seite“ im schmalen Fenster ersetzen durch „Datei öffnen“.

## Entscheidung

Option 1 (Inhaber, 2026-12-05).

## Folgen

- Unter 440 px Breite der Ansicht steht der Lageplan als Zeile über den Ausschnitten. „Ganze Seite“ steht in einem eigenen Kasten mit den Zoomstufen der Seitenansicht; waagrecht gescrollt wird nur darin (zweidimensionaler Inhalt nach WCAG 1.4.10). „Zur Antwort“ bleibt wie heute.
- Keine Ebene über dem Rahmen, keine eigene Route, keine Änderung an der Hülle.
- „Ganze Seite“ bleibt bei 320 bis 560 px mühsam; für lange Seiten steht „Datei öffnen“ im Kopf.
- Die Einzelheiten stehen als F-M25 in den Kriterien von M, geprüft in M57.
