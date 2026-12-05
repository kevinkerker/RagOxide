# 0234: Eine unbeantwortbare Frage gilt als richtig behandelt bei `no_sources` oder einer Antwort ohne Zitat

- **Datum:** 2026-12-05
- **Status:** angenommen

## Kontext

Sechs Fragen des Katalogs beantwortet der Korpus nicht; erwartet ist „keine Antwort“ (`corpus/questions.toml`, Kopf). Ob `no_sources` eintritt, hängt an `min_relevance` (I-2); das Modell kann auch mit Quellen schreiben, dass die Antwort nicht in den Quellen steht. Die Frage stand als N-9 in `docs/abnahme-kb-cli-eval.md`.

## Betrachtete Optionen

1. **Eigene Empfehlung:** richtig ist eine Antwort mit `no_sources` oder eine vollständige Antwort ohne Zitat; gezählt wird, wie oft eine Fehlstelle (`near_miss`) in `Sources` stand und zitiert wurde; Zitate in diesen Antworten gehen in die Zitatkennzahl ein; kein Zielwert.
2. **State of the Art:** Urteil durch Mensch oder Richter, ob die Antwort das Fehlen sagt oder etwas erfindet.
3. **Minimal invasiv:** nur der Anteil `no_sources`; unterschätzt richtige Enthaltungen des Modells.
4. **Disruptiv:** eigener Zielwert für Tor 3, etwa mindestens 5 von 6, per neuem ADR.

## Entscheidung

Option 1 (Inhaber, 2026-12-05).

## Folgen

- Die Kennzahl ist automatisch; eine erfundene Antwort ohne Zitat gälte als richtig.
- Zitate in Antworten auf unbeantwortbare Fragen zählen im Nenner von „Zitat auf Belegstelle“ (ADR 0227, ADR 0237) und passen nie, weil diese Fragen keine Belegstelle haben.
- Für unbeantwortbare Fragen gibt es keinen Zielwert für Tor 3.
