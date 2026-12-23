# 0313: Auf macOS gilt als versteckt: Punkt am Namensanfang oder Finder-Kennzeichen; Pakete werden übersprungen

- **Datum:** 2026-12-23 (Entscheidung des Inhabers vom selben Tag)
- **Status:** angenommen

## Kontext

Offene Frage M4 aus `docs/mac-release-plan.md` zum Mac-Release nach [0300](0300-macos-zuerst-bis-zum-release.md). Unter Windows überspringt das Einlesen Dateien und Ordner mit dem Attribut „Versteckt“. Auf macOS gibt es zwei Arten (Punkt am Namensanfang, Kennzeichen `UF_HIDDEN`) und zusätzlich Pakete: Ordner, die der Finder als eine Datei zeigt (etwa `.photoslibrary`, `.app`).

## Betrachtete Optionen

1. **Punkt am Namensanfang oder `UF_HIDDEN`, wie der Finder (gewählt).**
2. Nur `UF_HIDDEN`.
3. Nur Punkt am Namensanfang.

Zusatz Pakete: **überspringen wie versteckt (gewählt)** oder wie Ordner lesen.

## Entscheidung

Option 1, Pakete werden übersprungen (Inhaber, 2026-12-23). Der Inhaber gibt dafür eine neue Fassung von `kb-core` frei (Vertrag und `MockFiles`: Merkmale „versteckt“ und „nur in der Cloud“/dataless, B7), danach B8 in `kb-ingest`.

## Folgen

- B7: neue Fassung von `kb-core` mit Abnahme, unabhängiger Prüfung und Merge bei PASS; danach B8.
- `.git`, `.DS_Store`, `.venv`, vom Finder versteckte Ordner und Pakete bleiben beim Einlesen draußen; dataless-Dateien (iCloud) werden nicht heruntergeladen (Verhalten nach B7/B8).
