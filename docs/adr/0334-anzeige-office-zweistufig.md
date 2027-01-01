# 0334: Anzeige der Office-Formate zweistufig (Lesefassung mit Bildern, dann Original)

- **Datum:** 2027-01-01 (Entscheidung des Inhabers vom selben Tag)
- **Status:** angenommen, Umsetzung nach dem Mac-Release

## Kontext

Der Viewer zeigt das Original nur bei PDF und Bildern. DOCX, HTML und Markdown erscheinen als Lesefassung aus `content.elements` (Bilder als „[Bild]“), PPTX als Folientext ohne Folienbild, XLSX als Raster; die Fundstelle ist überall genau markiert. Analyse im Projektgedächtnis `analyse/anzeige-aller-dateitypen-2027-01-01.md` (Messung LibreOffice 26.8: PPTX → PDF 1,8 s, DOCX → PDF 1,3 s, XLSX 1,5 MB → 1.446 Seiten, 52 MB).

## Betrachtete Optionen

1. Quick Look bzw. Explorer-Vorschau als eigenes Fenster (Stand der Technik): kein Bundle, keine Markierung, eingebettet nur mit `unsafe` gegen ADR 0207.
2. Alles beim Einlesen nach PDF wandeln (disruptiv): ein Anzeigeweg, aber rund 800 MB Bundle oder LibreOffice als Pflicht, XLSX unbrauchbar, alles neu einlesen.
3. Nur die Lesefassung verbessern (minimal invasiv).
4. **Zweistufig (gewählt):** Stufe A verbessert die Lesefassung (echte Bilder aus DOCX und PPTX, Folie als Karte, Inline-Formatierung bei Markdown). Stufe B bringt einen Umschalter „Original“ für DOCX und PPTX: PDF bei Bedarf erzeugt, nach Inhalts-Hash zwischengespeichert, über die vorhandene pdf.js-Strecke gezeigt. XLSX bleibt beim Raster.

## Entscheidung

Option 4 (Inhaber, 2027-01-01).

## Folgen

- Stufe A etwa 1,5 bis 2 Wochen, Stufe B etwa 2 bis 3 Wochen (Schätzung der Analyse).
- Stufe B: PPTX springt auf die Folie; DOCX markiert über Textabgleich und verweist bei unsicherem Treffer in die Lesefassung. Der Konverter kommt nach ADR 0335, die Bilder nach ADR 0336.
- Stufe B ändert das Abnahmekriterium M03 (`docs/abnahme-ui-viewer.md`): `document_file` bzw. ein neuer Befehl für das umgewandelte PDF wird für DOCX und PPTX erlaubt. M28 (HTML nie aus den Bytes) bleibt.
- Abnahmekriterien für `ui/viewer`, `app` und `kb-parse` kommen mit der Umsetzung.
