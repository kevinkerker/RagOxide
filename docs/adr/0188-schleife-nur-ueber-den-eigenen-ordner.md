# 0188: Als Schleife gilt nur ein Junction-Ziel, das den Ordner der Junction selbst ist oder enthält

- **Datum:** 2026-12-05
- **Status:** angenommen, ersetzt teilweise [0175](0175-junctions-folgen-symbolischen-links-nicht.md)

## Kontext

ADR 0175 betritt eine Junction nicht, deren Ziel „einen besuchten Ordner enthält oder in einem liegt“. Im Verfahren in Runden (ADR 0194) hieße das: Enthält ein Ziel ein früher betretenes Ziel, fiele das ganze Ziel weg, etwa im Beispiel K50 (15) alles aus `D:\X` außer `D:\X\Y`. Ebenso fiele ein Ziel weg, das einen schon gelesenen überwachten Ordner enthält, obwohl ADR 0175 dort nur den Unterordner überspringt (`docs/abnahme-kb-core.md`, Fassung 12, K50 und Entscheidung K12-1).

## Betrachtete Optionen

1. **Empfehlung:** Schleife heißt nur, das Ziel ist oder enthält den Ordner der Junction selbst; ein Ziel, das ein früher betretenes Ziel oder einen überwachten Ordner enthält, wird betreten, nur dieser Teil wird darunter übersprungen. Nichts geht verloren, was über einen anderen Weg erreichbar ist. Aufwand gering, eine Prüfung mehr je Ordner im Ziel.
2. **State of the Art:** Erkennung nur über die Vorfahren auf dem Pfad, wie verbreitete Bibliotheken für Verzeichnisdurchläufe (etwa `walkdir` mit `follow_links`); Inhalte, die über zwei Wege erreichbar sind, stehen doppelt in der Bibliothek, gegen „nichts doppelt“ aus ADR 0175.
3. **Minimal invasiv:** ADR 0175 wörtlich (enthält einen betretenen Ordner, dann nicht betreten); der Verlust im Beispiel steht im README von `kb-ingest`.
4. **Disruptiv:** Doppelte auf Ebene der Dateien statt der Ordner erkennen, über die Kennung des Dateisystems je Datei; genau, aber eine Abfrage je Datei und verwickeltere Regeln zum Entfernen.

## Entscheidung

Option 1 (Inhaber, 2026-12-05).

## Folgen

- Eine Junction wird wegen einer Schleife nur übergangen, wenn ihr aufgelöstes Ziel der aufgelöste Pfad des Ordners ist, der die Junction enthält, oder ihn enthält (K50, Regel 3). Ein Ziel, das ein früher betretenes Ziel oder einen überwachten Ordner enthält, wird betreten; unterhalb davon wird nur dieser Teil übersprungen.
- Ersetzt in ADR 0175, Abschnitt „Schleifen und Reihenfolge“, den Halbsatz „eine Junction, deren Ziel einen besuchten Ordner enthält […], wird nicht betreten“. Ein Ziel, das in einem früher betretenen Ziel liegt, wird weiter nicht betreten (K50, Regel 4; ADR 0194). Eine Junction auf den eigenen Elternordner endet wie bisher sofort.
- Inhalt, der nur hinter einer Schleife liegt, bleibt ungelesen; was über einen anderen Weg erreichbar ist, steht genau einmal in der Bibliothek.
- Umgesetzt in `docs/abnahme-kb-core.md` Fassung 12 (K50, Fälle (2) und (15)) und in `docs/abnahme-kb-ingest.md` (Änderungsantrag Teil b, H45).
