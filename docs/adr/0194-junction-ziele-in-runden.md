# 0194: Über Junction-Ziele wird in Runden nach der Zahl der Junctions auf dem Pfad entschieden

- **Datum:** 2026-12-05
- **Status:** angenommen, ersetzt teilweise [0175](0175-junctions-folgen-symbolischen-links-nicht.md); ergänzt durch [0259](0259-unbekannte-junction-sperrt-ihr-ziel.md) (Junction unbekannter Art sperrt ihr Ziel)

## Kontext

ADR 0175 entscheidet „über alle gesammelten Junctions des Laufs“ zugleich: Ein Lauf sammelt zuerst alle Junctions mit ihren aufgelösten Zielen, auch die in betretenen Zielen, und entscheidet dann über alle zusammen. Bei Schleifen über mehrere Junctions hat das keine oder mehrere Lösungen (Beispiele K50 (15) und (16)): Ein Verfahren mit festem Punkt pendelt oder hängt von der Reihenfolge ab (`docs/abnahme-kb-core.md`, Fassung 12, K50 und Entscheidung K12-7).

## Betrachtete Optionen

1. **Empfehlung:** Runden nach der Zahl der Junctions auf dem Pfad, frühere Entscheidungen bleiben, früher betretene Ziele werden unter späteren übersprungen, innerhalb einer Runde äußeres Ziel und kleinster `path_key`. Aufwand in H mittel (Junctions je Runde sammeln, Ziele auflösen, vergleichen; nach eigener Schätzung 300 bis 500 Zeilen mit Tests), im Mock nach K12-6 ebenso. Folge: genau ein Ergebnis, Pfad hängt von der Runde ab; Inhalt nur hinter Schleife oder Laufwerksstamm bleibt ungelesen.
2. **Erkennung über die Vorfahren auf dem Pfad:** jeder Junction folgen, außer ihr Ziel ist ein Vorfahr auf dem aktuellen Pfad; Regeln (1), (2) und (5) bleiben. Aufwand gering (rund 50 bis 100 Zeilen). Folge: Ein Ziel, das über zwei Junctions erreichbar ist, steht doppelt in der Bibliothek (zwei Datensätze, zwei Kennungen), gegen ADR 0175.
3. **Junctions nur eine Ebene tief folgen:** nur Junctions der ersten Runde, Junctions in einem Ziel werden übergangen. Aufwand gering bis mittel (gleiche Ziele nach `path_key`, keine Runden). Folge: keine Schleife über mehrere Junctions möglich; was nur über eine zweite Junction erreichbar ist, bleibt ungelesen.
4. **Junctions nicht folgen, zurück zu ADR 0175 Option 1** (ursprüngliche Empfehlung): Junctions werden wie symbolische Links übergangen. Aufwand am geringsten, K50 schrumpft auf wenige Sätze. Folge: Inhalte hinter Junctions fehlen; braucht ein neues ADR, das die Entscheidung des Inhabers vom 2026-11-23 ersetzt.

## Entscheidung

Option 1 (Inhaber, 2026-12-05).

## Folgen

- Runde 1 sind die Junctions, die ohne eine Junction auf dem Pfad erreicht werden, Runde n + 1 die unter einem in Runde n betretenen Ziel. Entscheidungen einer früheren Runde werden nie zurückgenommen; ein Ziel, das in einem früher betretenen Ziel liegt, wird nicht betreten, und unterhalb eines späteren Ziels wird ein früher betretenes übersprungen. Innerhalb einer Runde geht das äußere Ziel vor, bei gleichem Ziel die Junction mit dem kleinsten `path_key` (byteweise).
- Ersetzt in ADR 0175 den Satz in „Schleifen und Reihenfolge“, dass ein Lauf zuerst alle Junctions sammelt und über alle zusammen entscheidet, und in „Doppelte Aufnahme“ die Entscheidung über alle gesammelten Junctions des Laufs: Der kleinste `path_key` entscheidet je Runde. Die übrigen Regeln von ADR 0175 (direkter Weg, Ausschlüsse, Laufwerksstamm, nicht erreichbares Ziel, Überwachung) bleiben.
- Das Ergebnis ist eindeutig und hängt nicht von der Reihenfolge des Durchlaufs ab. Welcher Pfad gilt, hängt von der Runde ab, nicht vom kleinsten `path_key` über alle Runden; Inhalt, der nur hinter einer Schleife (ADR 0188) oder einem Laufwerksstamm liegt, bleibt ungelesen.
- H und der Mock (ADR 0193) bauen das Verfahren je selbst.
- Umgesetzt in `docs/abnahme-kb-core.md` Fassung 12 (K50, Fälle (4), (11), (15) und (16) samt Gegenproben) und in `docs/abnahme-kb-ingest.md` (Änderungsantrag Teil b, H45).
