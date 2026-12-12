# 0262: In H38 heißt „innerhalb von 2 s“, dass die Verarbeitung so schnell beginnt

- **Datum:** 2026-12-12
- **Status:** angenommen; ergänzt durch [0285](0285-h38-frist-ab-ende-der-ruhezeit.md) (Frist ab dem Ende der Ruhezeit)

## Kontext

H38 in `docs/abnahme-kb-ingest.md` sagt: „5.000 Dateien, die innerhalb von 2 s in einen überwachten Ordner kopiert werden, sind danach alle eingelesen.“ Der Satz lässt offen, worauf sich die 2 s beziehen. Der Bau las ihn als Zeitrahmen des Kopierens (Bericht H, Auslegung 10). Gemessen: Das Schreiben dauerte 2,0 bis 3,4 s, das Einlesen der 5.000 Dateien unter Last 20 bis 28 s (`docs/pruefung/kb-ingest.md`, vierter Durchgang).

## Betrachtete Optionen

1. **Beginn der Verarbeitung (gewählt):** Innerhalb von 2 s nach dem Ereignis beginnt die Verarbeitung, die erste Datei steht auf `Queued`. Der Durchsatz ist ein eigenes Maß ohne harte Grenze.
2. **Durchsatzziel:** 200 Dateien je Sekunde auf dem Referenzgerät.
3. **Wörtlich:** alle 5.000 Dateien in 2 s eingelesen.
4. **Grenze streichen:** H38 prüft nur Vollständigkeit.

## Entscheidung

Option 1 (Inhaber, 2026-12-12).

## Folgen

- H38 prüft: Alle 5.000 Dateien sind danach eingelesen, keine fehlt, keine ist doppelt. Die Verarbeitung beginnt innerhalb von 2 s nach dem Ereignis.
- Der Bericht nennt den Durchsatz (Dateien je Sekunde) mit Fremdlast, ohne Zielwert (F14, H56).
- Offen: Nach F8 wird ein Ereignis erst verarbeitet, wenn für diesen Pfad 2 s lang kein weiteres kam. Die erste Datei kann damit frühestens 2 s nach ihrem letzten Ereignis `Queued` werden. Ob „nach dem Ereignis“ das Ende dieser Ruhezeit meint, ist vor der Prüfung zu klären.
