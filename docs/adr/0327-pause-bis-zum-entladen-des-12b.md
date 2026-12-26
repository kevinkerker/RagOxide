# 0327: Pause des Einlesens bis zum Entladen des Modells von „Gründlich“

- **Datum:** 2026-12-27
- **Status:** vorgeschlagen (in der Nachtsession offen geblieben, Entscheidung des Inhabers steht aus)

## Kontext

ADR 0326 pausiert auf Geräten mit höchstens 16 GB die Parser-Arbeit, solange eine Antwort in „Gründlich“ läuft. Nach dem Ende der Antwort bleibt das Modell von „Gründlich“ aber noch 5 Minuten geladen (ADR 0170). Läuft das Einlesen dann weiter, kommen Modell und Parser-Worker wieder auf etwa 16,6 GB (Messung B17), also genau die Lage, die ADR 0326 vermeiden soll. Aufgefallen bei der Umsetzung im Branch `mac-pause-ingest`.

## Betrachtete Optionen

1. **Pause bis zum Entladen des Modells (empfohlen).** Das Einlesen wartet auf Geräten mit höchstens 16 GB, solange das Modell von „Gründlich“ geladen ist, also bis zu 5 Minuten nach der letzten Antwort in dieser Stufe. Damit gibt es keine Überlagerung, aber nach einer Antwort in „Gründlich“ steht das Einlesen bis zu 5 Minuten still.
2. Nach dem Speicherdruck-Signal von macOS regeln: Das Einlesen läuft weiter, bis macOS Druck meldet, und pausiert erst dann. Das hilft auf jedem Gerät, ist aber mehr Code und schwer zu testen.
3. Das Modell nach einer Antwort in „Gründlich“ auf Geräten mit höchstens 16 GB sofort entladen, wenn Einlesen ansteht. Das Einlesen wartet dann nicht, aber die nächste Frage in „Gründlich“ muss das Modell neu laden (einige Sekunden).
4. So lassen wie in ADR 0326 (Pause nur während der Antwort), die Überlagerung danach hinnehmen.

## Entscheidung

Offen. Empfehlung: Option 1, weil sie die Absicht von ADR 0326 vollständig erfüllt und mit dem vorhandenen Zähler klein umzusetzen ist.

## Folgen

- Bei Option 1 hält das Laden des Modells von „Gründlich“ die Pause statt der einzelnen Antwort; ein Test mit kurzer Entladezeit zeigt, dass das Einlesen nach dem Entladen weiterläuft. Die Oberfläche sollte dann anzeigen, dass das Einlesen wartet (heute zeigt sie die Datei als „wird gelesen“).
- Bis zur Entscheidung gilt ADR 0326 in der umgesetzten Form.
