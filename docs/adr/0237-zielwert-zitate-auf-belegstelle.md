# 0237: Der Zielwert für Zitate gilt für „Zitat auf Belegstelle“

- **Datum:** 2026-12-05
- **Status:** angenommen, ersetzt teilweise [0007](0007-zielwerte-tor-3.md)

## Kontext

ADR 0007 setzt für Tor 3 mindestens 95 % „Zitate, die die Aussage tatsächlich belegen“. Nach ADR 0227 rechnet `kb-eval` nur „Zitat auf Belegstelle“ nach einer Regel; ob ein Zitat die Aussage belegt, beurteilt weder ein Mensch über einen Bewertungsbogen noch ein Modell. Ohne Anpassung hätte der Zielwert kein Messverfahren.

## Betrachtete Optionen

1. Der Zielwert von 95 % gilt für „Zitat auf Belegstelle“ nach der Regel von `kb-eval`; die Prüfung, ob das Zitat die Aussage belegt, ist kein Kriterium für Tor 3 und bleibt wahlweise (etwa als Stichprobe).
2. ADR 0007 unverändert lassen; der Zielwert bliebe ohne Messverfahren.
3. Für Tor 3 doch eine Handbewertung oder einen Richter einführen; widerspricht ADR 0227.

## Entscheidung

Option 1 (Inhaber, 2026-12-05).

## Folgen

- Die Zeile „Zitate, die die Aussage tatsächlich belegen: mindestens 95 %“ aus ADR 0007 lautet jetzt: „Zitate auf einer Belegstelle nach der Regel von `kb-eval` (ADR 0227): mindestens 95 %“. Die übrigen Zielwerte aus ADR 0007 gelten unverändert.
- Gezählt wird über alle Zitate vollständiger Antworten auf die Fragen des Katalogs, in Läufen für Tor 3 über drei Wiederholungen mit einem Nenner (ADR 0232); Zitate in Antworten auf unbeantwortbare Fragen zählen im Nenner und passen nie (ADR 0234).
- Eine Prüfung, ob Zitate die Aussage belegen, kann der Inhaber wahlweise anordnen, etwa als Stichprobe von Hand an `run.json`; sie sperrt Tor 3 nicht.
- Der Plan nennt in der Tabelle der Zielwerte noch den alten Wortlaut; es gilt dieses ADR.
