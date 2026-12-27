# 0333: Einlesen großer Dokumente nach einem Abbruch fortsetzen (Zwischenstand je Seite)

- **Datum:** 2026-12-27 (Entscheidung des Inhabers vom selben Tag)
- **Status:** angenommen, Umsetzung nach dem Mac-Release

## Kontext

Beim Test der Checkliste wurde ein PDF mit 22.654 Seiten (219 MB) nach 27 Minuten durch das Beenden der App abgebrochen; beim nächsten Start beginnt das Einlesen von vorn (`docs/todo.md`, „Parser-Worker bei sehr großem PDF“). Hochgerechnet braucht allein das Parsen dieses Dokuments 1 bis 4,5 Stunden.

## Betrachtete Optionen

1. In Blöcken von einigen hundert Seiten einlesen; jeder Block wird gleich zerlegt, eingebettet und gespeichert, Neustart beim nächsten offenen Block, Teile schon durchsuchbar (Zustand „teilweise eingelesen“ in `kb-core`, Blockgrenzen, Speicher kleiner).
2. **Zwischenstand je Seite im Arbeitsordner speichern, nach einem Neustart nur die restlichen Seiten lesen, am Ende das ganze Dokument zusammensetzen, zerlegen und einlesen (gewählt).**
3. Beim Beenden warnen, wenn noch eingelesen wird.
4. So lassen.

## Entscheidung

Option 2 (Inhaber, 2026-12-27), nach dem Mac-Release. Option 3 nicht.

## Folgen

- `kb-parse`: Der Worker arbeitet in Seitenbereichen und legt fertige Seiten im Arbeitsordner ab, gebunden an die Datei (Hash oder Größe und Änderungszeit); ändert sich die Datei, wird der Zwischenstand verworfen. Das Aufräumen alter Arbeitsordner beim Start (B3) verschont gültige Zwischenstände und löscht sie nach erfolgreichem Einlesen, beim Entfernen des Dokuments oder Ordners und nach einer Frist.
- Keine Änderung am Status eines Dokuments in `kb-core`; der Fortschritt nach ADR 0328 zählt die übernommenen Seiten als erledigt.
- Bekannt und hingenommen: Das Dokument ist erst am Ende durchsuchbar, die Speicherspitze beim Zusammensetzen bleibt (rund 7,8 GB bei 22.654 Seiten), der Zwischenstand belegt Platz im Datenordner.
- Abnahmekriterien für `kb-parse`, `kb-ingest` und `app` kommen mit der Umsetzung.
