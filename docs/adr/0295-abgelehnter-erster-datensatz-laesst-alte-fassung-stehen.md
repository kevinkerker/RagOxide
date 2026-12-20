# 0295: Lehnt der Speicher schon den ersten Datensatz einer neuen Fassung ab, bleibt die alte Fassung

- **Datum:** 2026-12-12
- **Status:** angenommen, ergänzt [0260](0260-abgelehnte-oder-unlesbare-datei-ist-dateifehler.md); ergänzt durch [0297](0297-abgelehnter-datensatz-entfernt-alten-failed-h39-unter-lastregel.md) (alter `Failed`-Datensatz wird entfernt, Ausnahme nur für indexierte Dateien)

## Kontext

Nach ADR 0260 ist `Error::InvalidInput` aus `Store::upsert_document` ein Fehler der Datei. Lehnt der Speicher schon den Datensatz ab, endet die Datei laut F2 in `docs/abnahme-kb-ingest.md` „ohne eigenen Datensatz“. Bei einer indexierten Datei, die sich ändert, gibt es einen Grenzfall: Der Speicher lehnt schon den ersten Datensatz `Queued` der neuen Fassung ab. Die alte Fassung steht dann noch als `Indexed` mit Chunks und Inhalt da. Sie ohne den Zwischenschritt `Queued` zu entfernen, verletzt die Reihenfolge der Schreibvorgänge nach F3: Ein Abbruch an dieser Stelle hinterließe Chunks ohne Datensatz oder einen Datensatz `Indexed` ohne Chunks. Der Bau lässt die alte Fassung deshalb stehen und hat das zur Entscheidung gestellt (`kb-ingest/BERICHT.md`, Abschnitt „Nacharbeit nach Fassung 5“, „Offen“). Laut Bericht lehnt `kb-store` einen Datensatz nur ab, wenn ein anderer Datensatz den Pfad schon hat, der Pfad relativ ist oder sich nicht speichern lässt. Bei einer eingelesenen Datei mit demselben Pfad und derselben Kennung tritt das praktisch nicht auf.

## Betrachtete Optionen

1. **Ausnahme in F2 (gewählt):** Die alte Fassung bleibt `Indexed` und suchbar, bis eine neue Fassung durchläuft. Das Ergebnis ist `Failed { InvalidInput }`.
2. **Alte Fassung entfernen:** wie F2 bisher verlangt. Braucht Nacharbeit an H, damit F3 auch bei einem Abbruch an dieser Stelle hält, eventuell eine Änderung am Vertrag in `kb-core`.

## Entscheidung

Option 1 (Inhaber, 2026-12-12).

## Folgen

- F2 nimmt die Ausnahme auf: Lehnt der Speicher schon den ersten Datensatz `Queued` der neuen Fassung einer indexierten Datei mit `InvalidInput` ab, bleibt der alte Datensatz `Indexed` mit Chunks und Inhalt stehen und bleibt suchbar. Ereignis und Ergebnis sind `Failed { kind: InvalidInput }`.
- In allen anderen Fällen gilt ADR 0260 weiter: Lehnt der Speicher den Datensatz ab, endet die Datei ohne eigenen Datensatz.
- H22 prüft den Grenzfall; der vorhandene Test `h22_a_rejected_first_record_of_an_indexed_file_keeps_its_old_version` belegt ihn.
