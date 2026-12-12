# 0224: Die Markierung wird an echten Dateien mit eingefrorener Parser-Ausgabe geprüft

- **Datum:** 2026-12-05
- **Status:** angenommen, ergänzt [0038](0038-dokumentansicht-ausschnitt-mit-lageplan.md)

## Kontext

Der Plan verlangt für Paket M: „Markierung liegt auf den Testdokumenten über dem richtigen Text“. Das Mock-Backend erzeugt ein PDF, das den Text genau an die Box setzt, und für Bilder ein weißes PNG; eine Prüfung daran wäre zirkulär. Die Tests der Oberfläche laufen nach dem Plan nur gegen Mocks und binden keine Fach-Crates ein. Die Frage stand als M-6 in `docs/abnahme-ui-viewer.md`.

## Betrachtete Optionen

1. Nur das Mock-Backend.
2. **Empfehlung des Projektmanagers:** echte Dateien aus `corpus/documents/` und `kb-parse/testdata/`, zur Testzeit gelesen, mit der Ausgabe von `kb-parse-dump` für eine Auswahl als JSON unter `ui/viewer/testdata/`.
3. Den Parser in den Tests aufrufen.
4. Nur Bildschirmfotos, vom Prüfer per Auge bewertet.

## Entscheidung

Option 2 (Inhaber, 2026-12-05).

## Folgen

- M legt die Parser-Ausgabe für die Auswahl aus den Kriterien als JSON unter `ui/viewer/testdata/` ab; die Dateien aus `corpus/` und `kb-parse/testdata/` liest der Test zur Laufzeit und gibt die Bytes über einen Stub an die Ansicht, ohne sie zu kopieren. Selbst erzeugte Dateien (CCITT-G4-PDF und -TIFF, PDF mit Skript und Formular, PDF mit 300 Seiten) liegen mit ihrem Erzeugungsweg dort.
- `ui/viewer/README.md` nennt Befehl, Revision des Forks und Datum der Erzeugung. Das Erzeugen braucht die Parser-Modelle einmalig (`RAGOXIDE_TEST_MODELS_DIR`); die Tests und die CI lesen nur die JSON.
- Die JSON veralten, wenn sich die Ausgabe des Parsers ändert. Dann sind sie neu zu erzeugen; der Projektmanager vermerkt das bei künftigen Änderungen an `kb-parse`.
- Binärdateien unter `ui/viewer/testdata/` brauchen einen Eintrag in `.gitattributes`; die Datei gehört nicht zu M, fehlt er, steht er als Wunsch im Bericht.
- Bildschirmfotos (Option 4) ergänzen die Prüfung und sind für Seiten ohne Textschicht die Prüfung selbst (M24).
