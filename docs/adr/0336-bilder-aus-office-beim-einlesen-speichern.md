# 0336: Bilder aus DOCX und PPTX beim Einlesen speichern

- **Datum:** 2027-01-01 (Entscheidung des Inhabers vom selben Tag)
- **Status:** angenommen, Umsetzung nach dem Mac-Release

## Kontext

Stufe A aus ADR 0334 zeigt echte Bilder statt „[Bild]“. M03 verbietet dem Viewer `document_file` für Textformate.

## Betrachtete Optionen

1. **Beim Einlesen im Store speichern (gewählt).**
2. Beim Anzeigen aus der Datei lesen: kein Speicher, aber keine Bilder bei verschobener oder geänderter Datei, M03 ändert sich.
3. Nur Vorschaubilder speichern, Original bei Klick aus der Datei.
4. Keine Bilder.

## Entscheidung

Option 1 (Inhaber, 2027-01-01).

## Folgen

- Änderung an `kb-core` (Bild als Teil des Dokumentinhalts) und am Store; braucht die Freigabe des Inhabers bei der Umsetzung, zusammen mit der neuen Fassung der Schnittstelle.
- Der Index wächst um die Bilder; bestehende Dokumente bekommen ihre Bilder erst beim nächsten Einlesen (kein Pflicht-Neueinlesen).
- M03 bleibt für Stufe A unverändert.
