# 0335: LibreOffice als optionale, selbst installierte Voraussetzung der Originalansicht

- **Datum:** 2027-01-01 (Entscheidung des Inhabers vom selben Tag)
- **Status:** angenommen, Umsetzung nach dem Mac-Release

## Kontext

Stufe B aus ADR 0334 braucht einen Konverter DOCX/PPTX → PDF. LibreOffice 26.8 belegt installiert rund 808 MB; das DMG hat heute 116 MB.

## Betrachtete Optionen

1. **Optional, vom Nutzer selbst installiert (gewählt):** Ist LibreOffice da, erscheint der Umschalter „Original“, sonst ein Hinweis.
2. Im Bundle mitliefern: keine Zusatzinstallation, DMG rund 800 MB größer, Lizenzprüfung MPL/LGPL.
3. Eigener OOXML-Renderer: Monate Aufwand, nie originalgetreu.
4. Kein Konverter.

## Entscheidung

Option 1 (Inhaber, 2027-01-01).

## Folgen

- Bundle, `deny.toml` und Lizenzliste bleiben unverändert; die App ruft `soffice --headless --convert-to pdf` als eigenen Prozess mit Zeitlimit in einem Arbeitsordner auf (kein `unsafe`).
- Die App sucht LibreOffice an den üblichen Orten (macOS `/Applications/LibreOffice.app`, später Windows `Program Files`), weil Apps aus dem Dock den PATH nicht sehen.
- Ohne LibreOffice bleibt die Lesefassung nach Stufe A; der Hinweis nennt, was fehlt.
