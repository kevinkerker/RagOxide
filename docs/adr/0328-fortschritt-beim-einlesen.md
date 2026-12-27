# 0328: Fortschritt beim Einlesen je Dokument und gesamt

- **Datum:** 2026-12-27 (Entscheidung des Inhabers vom selben Tag, Fragerunde)
- **Status:** angenommen

## Kontext

Beim Test der Checkliste (Punkt 5) mit einem PDF von 22.654 Seiten (219 MB) zeigte die Bibliothek über Stunden nur „liest ein“, ohne Fortschritt, und nach dem Wechsel der Ansicht sogar „wartet“, obwohl der Parser lief. Ursache der falschen Anzeige: Gespeichert ist je Dokument nur `DocumentStatus::Queued`, die Stufen (`FileStatus::Parsing` usw.) kommen nur als Ereignis; eine neu geladene Ansicht kennt die laufende Stufe nicht. Ursache des fehlenden Fortschritts: `kb-parse-worker` liefert das Ergebnis erst am Ende, `FileStatus` hat keine Mengenangaben.

## Betrachtete Optionen

Je Dokument:
1. **`kb-core` erweitern (gewählt):** Die laufenden Stufen tragen erledigt/gesamt; der Worker meldet Zwischenstände je Seite, kb-ingest reicht sie durch, die Oberfläche zeigt Balken und Zahl.
2. Nur in `app/` und Oberfläche über einen eigenen Kanal neben dem Vertrag.
3. Nur die Stufe mit Laufzeit, ohne Mengen.
4. Eigene Ansicht „Aufgaben“ mit Warteschlange, Pause und Abbruch je Datei.

Gesamt:
1. **Nach Arbeitsmenge (Seiten, bei Formaten ohne Seiten die Dateigröße) mit geschätzter Restzeit (gewählt),** etwa „3 von 5 Dateien · 38 % · noch etwa 2 h“.
2. Nur Dateien zählen.
3. Dateien mit Restzeit.
4. Nur „Indexierung läuft – etwa X verbleibend“ wie Spotlight.

## Entscheidung

Je Dokument Option 1, gesamt Option 1 (Inhaber, 2026-12-27). Die Änderung an `kb-core` ist damit freigegeben, beschränkt auf das, was dieser Fortschritt braucht.

## Folgen

- `kb-core`: `FileStatus::Parsing` und die folgenden laufenden Stufen bekommen Mengenangaben (erledigt, gesamt, Einheit wie Seiten oder Abschnitte); Gesamtgrößen für die Restzeit, soweit vor dem Parsen bekannt. Bezeichner englisch, neue Fassung von `kb-core` mit Abnahme-Nachtrag.
- `kb-parse`: Der Worker meldet Zwischenstände über seinen Kanal (je Seite, gedrosselt), ohne das Ergebnisformat zu ändern.
- `kb-ingest`, `app`: reichen den Fortschritt durch; die App merkt sich je Datei die letzte Stufe samt Menge und gibt sie beim Laden der Bibliothek mit, damit ein Wechsel der Ansicht nichts verliert (behebt die Anzeige „wartet“ während des Lesens). Während der Pause nach ADR 0326/0327 zeigt die Datei „wartet“.
- Oberfläche: Balken und Text je Dokument, Gesamtzeile mit Dateien, Prozent nach Arbeitsmenge und Restzeit (aus dem bisherigen Durchsatz, ruhig geglättet; „wird berechnet“, solange zu wenig Daten).
