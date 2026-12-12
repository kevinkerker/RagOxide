# 0229: Kommandozeile und Messung arbeiten nur mit eigenem Datenordner und liegen nicht im Installer

- **Datum:** 2026-12-05
- **Status:** angenommen, ergänzt [0122](0122-nur-ein-prozess-oeffnet-die-datenbank.md)

## Kontext

Nur ein Prozess öffnet die Datenbank (ADR 0122); die Kommandozeile arbeitet mit eigenem Datenordner oder bei geschlossener App. `KnowledgeBase` kennt keinen Datenordner, er gehört zur Verdrahtung. Ob `kb-cli` ausgeliefert wird, regelte keine Quelle; die Mocks sind in ausgelieferten Bauten verboten. Die Frage stand als N-4 in `docs/abnahme-kb-cli-eval.md` (Widersprüche W7 und W8).

## Betrachtete Optionen

1. **Eigene Empfehlung:** `--data-dir` ist Pflicht, sobald eine echte Kette verdrahtet ist; kein Standard, der auf den Ordner der App zeigt. `kb-cli` und `kb-eval` sind Werkzeuge für Entwicklung und Messung und nicht Teil des Installers; über eine Auslieferung entscheidet Phase 3.
2. **State of the Art:** Standard ist der Datenordner der App, das Programm liegt dem Installer bei (für Support und Skripte); Änderung in Paket O, eine Messung am Datenordner der App verändert die Bibliothek des Nutzers.
3. **Minimal invasiv:** nichts festlegen, Phase 2 regelt es mit der Verdrahtung.
4. **Disruptiv:** Die Kommandozeile fragt über die laufende App auf demselben Weg wie der MCP-Server (J-1); hängt an J-1, `kb-eval` bliebe beim eigenen Datenordner.

## Entscheidung

Option 1 (Inhaber, 2026-12-05).

## Folgen

- Mit echter Kette bricht ein Aufruf ohne `--data-dir` mit einem Bedienfehler ab; mit den Mocks liegen die Daten nur im Speicher, ein Hinweis auf stderr sagt das.
- Die Bibliothek eines Nutzers wird nie versehentlich berührt; Fehlersuche bei Kunden braucht einen anderen Weg (Protokolle der App).
- Paket O nimmt `kb-cli` und `kb-eval` nicht in den Installer auf (`docs/abnahme-app.md`, „Nicht im Umfang“); keine Änderung in Paket O.
