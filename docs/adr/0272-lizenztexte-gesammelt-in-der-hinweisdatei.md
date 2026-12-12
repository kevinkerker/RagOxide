# 0272: Lizenztexte mitgelieferter Drittteile stehen gesammelt in der Hinweisdatei des Installers

- **Datum:** 2026-12-12
- **Status:** angenommen, ergänzt [0218](0218-plugin-fuer-ersatzdecoder-in-vite-config.md)

## Kontext

Nach ADR 0218 legt das Plugin von Paket M unter `assets/pdfjs/` die Ersatzdecoder von pdf.js und die Lizenzdateien der Zeichentabellen und Standardschriften ab (F-M26). Die Ersatzdecoder stammen aus PDFium (JBIG2, BSD-3-Clause mit Teilen unter Apache-2.0) und OpenJPEG (BSD-2-Clause), je mit Anpassungen von Mozilla. In der Nacharbeit legte M auch deren vier Lizenzdateien unter `assets/pdfjs/` ab. Das geht über den Wortlaut von M69 und ADR 0218 hinaus (`docs/pruefung/ui-viewer.md`, zweiter Durchgang, Frage 1). Die Hinweisdatei des Installers baut Paket O (F-O12).

## Betrachtete Optionen

1. **Gesammelt in der Hinweisdatei (gewählt):** Die Lizenztexte aller mitgelieferten Drittteile gehören in die Hinweisdatei des Installers (THIRD-PARTY-NOTICES, Paket O), nicht einzeln unter `assets/pdfjs/`.
2. **Nachtrag zu ADR 0218:** die Lizenzdateien der Decoder bleiben unter `assets/`.
3. **Kommentarkopf:** die Lizenz als Kommentar am Anfang jeder Decoder-Datei.
4. **Nur im Prüfbericht vermerken.**

## Entscheidung

Option 1 (Inhaber, 2026-12-12).

## Folgen

- M liefert unter `assets/pdfjs/` nur, was F-M26 verlangt: Ersatzdecoder und die Lizenzdateien der Zeichentabellen und Standardschriften. Die vier Lizenzdateien der Decoder nimmt M wieder heraus; M69 gilt wörtlich.
- Der Bericht von M listet für O alles, was in die Hinweisdatei gehört: `pdfjs-dist`, `utif2`, `pako`, die Lizenzen der Decoder (PDFium-JBIG2, OpenJPEG, die Anpassungen von Mozilla), Zeichentabellen und Standardschriften.
- F-O12 und O33 in `docs/abnahme-app.md` nennen diese Teile.
