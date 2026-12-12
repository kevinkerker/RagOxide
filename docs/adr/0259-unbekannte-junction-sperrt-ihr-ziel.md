# 0259: Eine Junction unbekannter Art sperrt ihr Ziel für andere Einträge

- **Datum:** 2026-12-12
- **Status:** angenommen, ergänzt [0194](0194-junction-ziele-in-runden.md)

## Kontext

Nach ADR 0194 wird von mehreren Junctions auf dasselbe Ziel nur die mit dem kleinsten `path_key` betreten. Lässt sich die Art dieser Junction nicht lesen, gilt sie nach ADR 0256 als `Unknown`. Bisher sperrte sie ihr Ziel dann nicht: Der Lauf folgte der nächsten Junction zum selben Ziel und las die Dateien für diesen Lauf unter einem zweiten Pfad ein. Der nächste Lauf entfernte sie wieder (`docs/pruefung/kb-ingest.md`, dritter Durchgang, N1). Daten gehen nicht verloren, aber Dokumente stehen auf Zeit doppelt in der Bibliothek.

## Betrachtete Optionen

1. **Ziel sperren (gewählt, Empfehlung des Prüfers):** Eine Junction unbekannter Art belegt ihr Ziel wie eine bekannte, bis die Art gelesen ist.
2. **Den ganzen Eintrag pausieren:** Der überwachte Ordner wird nicht abgeglichen, die Bibliothek (Paket L) zeigt einen Hinweis.
3. **`Unknown` als normalen Ordner durchlaufen:** liest durch die Junction, ohne die Art zu kennen; könnte einem symbolischen Link folgen.
4. **So lassen:** Dopplung auf Zeit hinnehmen.

## Entscheidung

Option 1 (Inhaber, 2026-12-12).

## Folgen

- In den Runden nach ADR 0194 zählt eine Junction mit der Art `Unknown` wie eine betretene: Sie belegt ihr Ziel. Andere Junctions auf dasselbe Ziel oder in dieses Ziel werden in diesem Lauf nicht betreten.
- Unter der Junction selbst wird nichts gelesen; ihre Dokumente bleiben nach ADR 0256. Ist die Art beim nächsten Lauf lesbar, gelten die normalen Regeln.
- Wie H das Ziel bestimmt, wenn auch das Ziel nicht lesbar ist, legt der Bau fest und nennt es im README.
- H45 in `docs/abnahme-kb-ingest.md` bekommt dazu einen Testfall.
