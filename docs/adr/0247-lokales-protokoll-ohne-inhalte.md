# 0247: Die App schreibt ein lokales Protokoll ohne Inhalte

- **Datum:** 2026-12-05
- **Status:** angenommen

## Kontext

Im Bau ohne Konsole geht stderr verloren, auch die Fehler von ONNX Runtime. Inhalte dürfen den Rechner nicht verlassen (ADR 0015). Der Plan nennt kein Protokoll.

## Betrachtete Optionen

1. **Eigene Empfehlung:** lokale Protokolldatei unter `logs/` im Datenordner, begrenzt, nur Ereignisse, Fehlerkategorien und Dauern, ohne Inhalte und ohne Pfade; ein Panic-Hook schreibt dort einen Absturzbericht; nichts wird übertragen.
2. **State of the Art:** Absturzberichte an einen Dienst mit Zustimmung.
3. **Minimal invasiv:** kein Protokoll.
4. **Disruptiv:** Speicherabbilder über die Windows-Fehlerberichterstattung lokal.

## Entscheidung

Option 1 (Inhaber, 2026-12-05).

## Folgen

- Das Protokoll ist begrenzt (etwa fünf Dateien zu 1 MB) und enthält keine Inhalte aus Dokumenten, Fragen und Antworten und keine Pfade; Meldungen der Komponenten werden vor dem Schreiben gefiltert.
- Nichts wird übertragen; der Nutzer kann die Datei selbst schicken. ADR 0015 bleibt unberührt.
- Abweichung vom Plan: Er nennt kein Protokoll.
