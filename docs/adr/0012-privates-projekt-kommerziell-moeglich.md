# 0012: Privates Projekt, kommerzielle Nutzung möglich

- **Datum:** 2026-11-15
- **Status:** angenommen; ergänzt durch [0104](0104-unmaintained-nur-bei-direkten-abhaengigkeiten.md) und [0219](0219-zeichentabellen-und-standardschriften-mitliefern.md)

## Kontext

Das Repo liegt bei den privaten Projekten auf GitHub. Der Plan spricht von Kunden und Pilotbetrieb. Davon hängt ab, welche Lizenzen für Modelle, Bibliotheken und Testdaten in Frage kommen und welche Daten ins Projekt dürfen.

## Betrachtete Optionen

1. Privates Projekt, das später verkauft werden kann.
2. Produkt von msquare, mit Umzug des Repos.
3. Rein privates Projekt ohne Verkaufsabsicht.

## Entscheidung

Option 1: RagOxide ist ein privates Projekt, das später kommerziell genutzt werden kann.

## Folgen

- Es kommen nur Modelle, Bibliotheken und Testdaten in Frage, deren Lizenz kommerzielle Nutzung und Weitergabe erlaubt. Nur-Forschung- und Nicht-kommerziell-Lizenzen sind ausgeschlossen.
- Keine msquare-Daten und keine Kundendokumente im Projekt.
- Die Lizenzprüfung in der CI ist Pflicht und bleibt grün.
