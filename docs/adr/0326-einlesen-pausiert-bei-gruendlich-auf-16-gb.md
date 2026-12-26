# 0326: Einlesen pausiert während einer Antwort in „Gründlich“ auf Geräten mit höchstens 16 GB

- **Datum:** 2026-12-26 (Entscheidung des Inhabers vom selben Tag)
- **Status:** angenommen

## Kontext

Die Messung B17 (`docs/pruefung/messung-b17-m6.md`) ergibt für eine Antwort in „Gründlich“ rechnerisch 12,7 GB. Läuft gleichzeitig der Parser-Worker beim Einlesen (bis 3,9 GB), sind es etwa 16,6 GB; auf einem Gerät mit 16 GB lagert macOS dann aus, die Antwort wird deutlich langsamer.

## Betrachtete Optionen

1. **Einlesen pausiert, solange eine Antwort in „Gründlich“ läuft, nur auf Geräten mit höchstens 16 GB (gewählt).**
2. Nach dem Speicherdruck-Signal von macOS regeln: Parser pausieren oder „Gründlich“ ablehnen, sobald es eng wird.
3. „Gründlich“ erst ab 24 GB anbieten.
4. Hinnehmen, Hinweis im Handbuch.

## Entscheidung

Option 1 (Inhaber, 2026-12-26).

## Folgen

- Auf Geräten mit höchstens 16 GB physischem Speicher startet während einer Antwort in „Gründlich“ keine neue Parser-Arbeit; laufende Arbeit endet regulär oder wartet an der nächsten Datei. Nach dem Ende der Antwort (auch bei Abbruch oder Fehler) geht das Einlesen weiter. Über 16 GB ändert sich nichts.
- Die Grenze ist eine Konstante mit Parameter für Tests (Name englisch). Umsetzung, Test und Prüfung im Branch `mac-pause-ingest`.
- Handbuch und `app/README.md` nennen das Verhalten.
