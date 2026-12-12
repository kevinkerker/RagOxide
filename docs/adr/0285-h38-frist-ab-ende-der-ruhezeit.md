# 0285: Die Frist von 2 s in H38 zählt ab dem Ende der Ruhezeit

- **Datum:** 2026-12-12
- **Status:** angenommen, ergänzt [0262](0262-h38-beginn-der-verarbeitung-in-2-sekunden.md)

## Kontext

Nach ADR 0262 beginnt in H38 die Verarbeitung innerhalb von 2 s nach dem Ereignis. Nach F8 in `docs/abnahme-kb-ingest.md` verarbeitet H ein Dateiereignis aber erst, wenn für diesen Pfad 2 s lang kein weiteres kam. Die erste Datei kann also frühestens 2 s nach ihrem letzten Ereignis `Queued` werden. Offen war, ob „nach dem Ereignis“ das Ende dieser Ruhezeit meint (ADR 0262, Folgen).

## Betrachtete Optionen

1. **Frist ab dem Ende der Ruhezeit (gewählt):** Beide Regeln bleiben. Die Verarbeitung beginnt spätestens 2 s nach dem Ende der Ruhezeit, also etwa 4 s nach dem letzten Schreiben.
2. **Frist ab dem Ereignis, Ruhezeit 1 s:** F8 wird verkürzt, damit 2 s ab dem Ereignis reichen. Office-Programme speichern in mehreren Schritten; eine kürzere Ruhezeit liest eher halbe Dateien.
3. **Keine Ruhezeit bei neuen Dateien:** Neue Dateien sofort, geänderte nach F8. Eine neue Datei, die noch geschrieben wird, würde halb gelesen und gleich wieder verarbeitet.
4. **Nur die Spezifikation:** H38 sagt „spätestens 4 s nach dem Ereignis“. Gleiche Wirkung wie Option 1, aber die Zahl verdeckt, woraus sie entsteht.

## Entscheidung

Option 1 (Inhaber, 2026-12-12).

## Folgen

- H38 in `docs/abnahme-kb-ingest.md` prüft: Die erste Datei steht spätestens 2 s nach dem Ende ihrer Ruhezeit nach F8 auf `Queued`, also etwa 4 s nach ihrem letzten Ereignis. Der offene Vermerk aus ADR 0262 entfällt.
- F8 bleibt bei 2 s. Am Bau von H ändert sich nichts, wenn er die Frist schon so misst; sonst passt H den Test an.
