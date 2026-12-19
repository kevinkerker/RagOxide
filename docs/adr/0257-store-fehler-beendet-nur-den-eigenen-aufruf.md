# 0257: Ein Fehler von Speicher oder Index beendet nur den eigenen Aufruf

- **Datum:** 2026-12-12
- **Status:** angenommen

## Kontext

Nach der Festlegung F2 in `docs/abnahme-kb-ingest.md` beenden Fehler von `Store` und `Index` den Aufruf. Seit der Nacharbeit zu N5 hält ein solcher Fehler die übrigen Dateien des Laufs an, bevor aufgeräumt wird. Für einen Lauf ist das belegt.

Offen blieb der Fall zweier gleichzeitiger Läufe am selben Auftrag, in der Praxis `watch` und `sync` (H28). Im Test des Prüfers setzte der zweite Lauf in 6 von 6 Runden ein bis zwei kleine Dateien wieder auf `Queued`, ohne Hash, Chunks und Inhalt. Beide Aufrufe endeten mit `Err(Store)`, die Invarianten aus H33 hielten, und der nächste Lauf holt die Dateien nach (`docs/pruefung/kb-ingest.md`, vierter Durchgang, N5). Unklar war, ob F2 den eigenen Aufruf meint oder alle Aufrufe am selben Auftrag.

## Betrachtete Optionen

1. **Nur der eigene Aufruf (gewählt, Empfehlung des Prüfers):** Der Rest bei zwei Läufen ist zulässig.
2. **Halt je Auftrag:** Ein Fehler hält alle Läufe an, die am selben Auftrag hängen. Neuer Bauauftrag für H.
3. **Fehler nur je Datei:** Fehler von Speicher und Index zählen als Fehler der Datei. Ändert F2 und H22; eine volle Platte markierte dann jede Datei als fehlgeschlagen.
4. **Nur ein Vermerk im README:** F2 bleibt ungeklärt.

## Entscheidung

Option 1 (Inhaber, 2026-12-12).

## Folgen

- F2 sagt ausdrücklich: Ein Fehler von Speicher oder Index beendet den Aufruf, in dem er auftritt. Hängt ein zweiter Aufruf am selben Auftrag, endet auch er mit diesem Fehler (H22, Test aus NB1).
- Dass der andere Lauf dabei Dateien, die er schon begonnen hatte, im Zustand nach einem Abbruch hinterlässt (`Queued` ohne Hash, Chunks und Inhalt), ist zulässig. Die Invarianten aus H33 gelten weiter.
- Der Rest von N5 ist damit kein Mangel mehr. Das README von H nennt ihn.
