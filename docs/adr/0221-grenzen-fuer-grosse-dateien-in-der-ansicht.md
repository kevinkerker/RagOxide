# 0221: Die Dokumentansicht zeigt PDFs bis 200 MB und Bilder bis 100 MB und 200 Megapixel

- **Datum:** 2026-12-05
- **Status:** angenommen

## Kontext

`document_file` liest die ganze Datei in den Speicher und schickt sie in einer Antwort, ohne Grenze (`ui/README.md`, Entwurfsentscheidung 23). Ein PDF von mehreren hundert MB belegt Speicher im Backend, in der IPC und im Webview zugleich; ein Bild mit vielen Megapixeln braucht dekodiert ein Vielfaches seiner Dateigröße. Die Frage stand als M-3 in `docs/abnahme-ui-viewer.md`.

## Betrachtete Optionen

1. **Empfehlung des Projektmanagers:** Grenze nach `size_bytes` in Paket M: PDF bis 200 MB, Bilder bis 100 MB Datei und 200 Megapixel; darüber Lesefassung mit „Datei öffnen“.
2. Keine Grenze.
3. Teilabruf im Backend (`document_file` mit Bereich); Änderung an Schnittstelle und App.
4. Grenze nur für Bilder.

## Entscheidung

Option 1 (Inhaber, 2026-12-05).

## Folgen

- M vergleicht vor dem Aufruf von `document_file` `size_bytes` des Eintrags mit der Grenze (1 MB = 1.000.000 Byte) und ruft darüber `document_file` nicht. Die Pixelgrenze gilt je Seite nach `Page.width × Page.height` aus dem eingelesenen Inhalt; eine Seite darüber wird nicht dekodiert. In beiden Fällen zeigt M die Lesefassung mit dem Grund und „Datei öffnen“.
- Ist `size_bytes` `null`, lädt M ohne Größengrenze. `size_bytes` ist der Stand des letzten Einlesens; eine seitdem gewachsene Datei kann die Grenze überschreiten, das ist hingenommen.
- An `app/` und der Schnittstelle ändert sich nichts.
- Die Werte sind geschätzt, nicht gemessen, und vorläufig. M misst unter der Grenze (M45); in Phase 2 Schritt 4 („sehr große PDFs“) werden sie neu entschieden, mit dem Teilabruf (Option 3) als möglicher Folge.
