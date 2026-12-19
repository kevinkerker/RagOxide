# 0294: Die 2-s-Grenze von H38 fällt unter die Lastregel von ADR 0258

- **Datum:** 2026-12-12
- **Status:** angenommen, ergänzt [0258](0258-zeittests-mit-fremdlast-als-parameter.md); ergänzt durch [0297](0297-abgelehnter-datensatz-entfernt-alten-failed-h39-unter-lastregel.md) (gilt auch für H39)

## Kontext

H38 in `docs/abnahme-kb-ingest.md` verlangt, dass die Verarbeitung von 5.000 auf einmal kopierten Dateien innerhalb von 2 s nach dem Ende der Ruhezeit beginnt (ADR 0262, ADR 0285). ADR 0258 nennt nur H46 und die Tests zu H36 und H39, nicht H38. Unter echter Volllast (Fremdlast 83 bis 87 %) begann die Verarbeitung in einer von zehn Runden erst 2,6 s nach dem Ende der Ruhezeit, und der Test war rot. Ohne die Lastprozesse, bei 60 bis 69 % Fremdlast, begann sie nach 47 ms. Der Bau hat die Lastregel schon selbst auf H38 angewendet und das zur Entscheidung gestellt (`kb-ingest/BERICHT.md`, Abschnitt „Nacharbeit nach Fassung 5“, „Offen“).

Nebenbefund: Die Lastskripte der ersten bis vierten Nacharbeit fragten in jeder Schleife `multiprocessing.Event.is_set()` ab. Das nimmt eine Sperre, die alle Lastprozesse teilen. Sie lasteten deshalb zusammen nur etwa einen Kern aus, die Auslastung lag bei 30 bis 40 % statt wie angegeben bei Volllast. Mit korrigierten Skripten wurden 91 % erreicht. Die Lastnachweise bis zur vierten Nacharbeit liefen also unter deutlich geringerer Last als angegeben.

## Betrachtete Optionen

1. **Lastregel wie ADR 0258 (gewählt):** Bis 50 % Fremdlast gilt die 2-s-Grenze hart, darüber prüft der Test nur das Verhalten und vermerkt das, wie bei H46, H36 und H39.
2. **Grenze lockern, etwa auf 5 s:** gilt immer, sagt aber auf einem ruhigen Rechner weniger.
3. **Hart 2 s mit Nacharbeit:** höhere Priorität oder ein eigener Thread für den Beginn der Verarbeitung. Mehr Code in H für einen Fall, der nur unter Volllast auftritt.

## Entscheidung

Option 1 (Inhaber, 2026-12-12).

## Folgen

- H38 misst während seiner Messung die Fremdlast. Bis 50 % gilt die Grenze von 2 s. Darüber prüft der Test nur das Verhalten (alle 5.000 eingelesen, keine doppelt) und schreibt in die Ausgabe, dass die Zeitprüfung wegen der gemessenen Last entfiel, mit dem Wert.
- Ergänzt ADR 0258: Die Regel gilt auch für H38.
- Lastnachweise brauchen Lastprozesse, die sich nicht gegenseitig sperren. Der Bericht nennt die gemessene Auslastung, nicht nur die Zahl der Lastprozesse.
