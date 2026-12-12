# 0231: Jeder Messlauf schreibt `run.json` und `summary.md` in einen Ordner außerhalb des Repos

- **Datum:** 2026-12-05
- **Status:** angenommen; ergänzt durch [0271](0271-fragetext-in-run-json-und-atomare-ausgabe.md)

## Kontext

Phase 2 stellt mit vielen Läufen ein; Antworten und Chunk-Texte können Text unter CC BY-SA 4.0 und personenbezogene Daten aus dem Korpus wiedergeben (`corpus/README.md`). Läufe müssen nachvollziehbar und vergleichbar sein. Die Frage stand als N-6 in `docs/abnahme-kb-cli-eval.md`.

## Betrachtete Optionen

1. **Eigene Empfehlung:** je Lauf ein Ordner mit `run.json` (`schema_version`, alle Daten, Antworttexte, Kennungen und Anker der Treffer, keine Chunk-Texte) und `summary.md` (nur Kennzahlen und Kennungen); der Ordner wird mit `--out` ausdrücklich angegeben, außerhalb des Repos und nicht unter `target/`; ausgewählte Referenzläufe legt der Projektmanager als `summary.md` unter `kb-eval/results/` ab; `kb-eval compare` vergleicht zwei Läufe ohne festen Grenzwert.
2. **State of the Art:** fortlaufende Historie aller Läufe mit Werkzeug zur Versuchsverwaltung und einer Schranke bei mehr als 2 Prozentpunkten Rückgang; die CI hat keine Modelle, 2 Prozentpunkte sind weniger als eine Frage.
3. **Minimal invasiv:** nur `summary.md`, Vergleich von Hand.
4. **Disruptiv:** verbindlicher Bezugslauf im Repo, jede Änderung einer Stellgröße kommt mit der Ausgabe von `compare` in ihr ADR.

## Entscheidung

Option 1 (Inhaber, 2026-12-05).

## Folgen

- Das Repo bleibt klein und frei von fremden Texten; ins Repo kommen höchstens Kennzahlen und Kennungen.
- Ob eine Einstellung besser oder schlechter ist, entscheidet der Inhaber selbst; `compare` setzt keinen Grenzwert.
- Eine Bewertungsdatei (`--ratings`) aus der Option entfällt, weil es nach ADR 0227 keine Handbewertung gibt.
