# 0232: Gemessen wird mit den Einstellungen der App, Antworten in Läufen für Tor 3 dreimal

- **Datum:** 2026-12-05
- **Status:** angenommen

## Kontext

Die App antwortet nach I-1 mit dem Sampling nach Herstellerempfehlung, also mit Zufall; `kb-eval` kann die Temperatur über die Fassade nicht setzen, einen Startwert kennt der Vertrag nicht, und E2B mit Drafter ist auch bei Temperatur 0 nicht wortgleich (`kb-core/README.md:169`). Die Frage stand als N-7 in `docs/abnahme-kb-cli-eval.md` (Widerspruch W5).

## Betrachtete Optionen

1. **Eigene Empfehlung:** gemessen wird mit den Einstellungen der App; der Suchdurchgang einmal (er ist deterministisch); Antwortkennzahlen für Läufe, die zählen, aus drei Wiederholungen mit Mittelwert, Kleinst- und Größtwert, die Zahl für Tor 3 über alle Zitate der drei Wiederholungen zusammen (ein Nenner), dazu der Wert je Wiederholung; beim Einstellen ein Lauf.
2. **State of the Art:** für die Messung Temperatur 0 und fester Startwert; braucht einen Änderungsantrag an `kb-core` und misst nicht die App.
3. **Minimal invasiv:** ein Lauf mit den Einstellungen der App; Unterschiede sind vom Zufall nicht zu trennen.
4. **Disruptiv:** fünf Wiederholungen, Vertrauensbereiche durch Ziehen mit Zurücklegen über die Fragen und gepaarter Vergleich je Frage (nach eigener Kenntnis); fünffache Laufzeit.

## Entscheidung

Option 1 (Inhaber, 2026-12-05). Weil es nach ADR 0227 keine Handbewertung gibt, kostet die Wiederholung nur Rechenzeit.

## Folgen

- Trefferquote@10 für Tor 3 kommt aus einem Suchdurchgang; „Zitat auf Belegstelle“ für Tor 3 (ADR 0237) aus drei Antwortdurchgängen mit einem gemeinsamen Nenner.
- Antworttexte werden nie wortgleich verglichen, nur Kennzahlen, Zitate und Ausgänge.
- Läufe für Tor 3 dauern im Antwortdurchgang dreimal so lange; beim Einstellen genügt ein Lauf.
- Kein Änderungsantrag an `kb-core` für Temperatur oder Startwert.
