# 0191: In `Full` bleibt eine Datei „nur online“ nur bei gleicher Größe und Änderungszeit ungehasht

- **Datum:** 2026-12-05
- **Status:** angenommen, ergänzt [0174](0174-nur-online-liegende-dateien-als-fehler.md)

## Kontext

Nach ADR 0174 bleibt in `SyncMode::Full` eine `Indexed`-Datei, deren Inhalt nur online liegt, ohne Hash `Unchanged`. Teil f des Änderungsantrags an `kb-core` nennt dafür nur „Datensatz `Indexed`“, H44 dagegen die Abkürzung über gleiche Größe und Zeit. Offen war, was gilt, wenn sich Größe oder Änderungszeit einer solchen Datei geändert haben (`docs/abnahme-kb-core.md`, Fassung 12, K54 und Entscheidung K12-4).

## Betrachtete Optionen

1. **Empfehlung:** Die Ausnahme gilt nur bei gleicher Größe und Zeit; sonst gilt die Regel wie in einem normalen Lauf (bei H nach ADR 0174 nicht lesen, `Failed` mit `Io`). Eine geänderte Datei bleibt so nicht mit altem Inhalt durchsuchbar.
2. **State of the Art:** wie die Windows-Suche Inhalte, die nur online liegen, nie lesen; in `Full` bleibt jede solche `Indexed`-Datei `Unchanged`, auch geändert, und ihr alter Inhalt bleibt ohne Hinweis durchsuchbar (Teil f wörtlich).
3. **Minimal invasiv:** keine Ausnahme im Vertrag; `Full` führt eine solche Datei nach ADR 0174, Kontext, als `Failed` mit `Io`, sie verschwindet nach „Integrität prüfen“ aus der Suche. Widerspricht der Entscheidung in ADR 0174.
4. **Disruptiv:** `Full` lädt solche Dateien nach einer Rückfrage mit der Menge herunter und hasht sie; braucht eine Zustimmung im Vertrag und eine Anzeige in Paket L.

## Entscheidung

Option 1 (Inhaber, 2026-12-05).

## Folgen

- Die Ausnahme in `SyncMode::Full` gilt nur für eine Datei, deren Inhalt nur online liegt, deren Datensatz `Indexed` ist und deren Größe und Änderungszeit gleich `size_bytes` und `modified_at` sind. Sonst gilt die Regel wie in einem normalen Lauf: H liest die Datei nach ADR 0174 nicht und führt sie als `Failed { kind: Io }`, der Mock hasht sie.
- Eine Datei „nur online“ mit Datensatz `Failed` oder `Queued` fällt nie unter die Ausnahme.
- Umgesetzt in `docs/abnahme-kb-core.md` Fassung 12 (K54, Fälle (3) und (4)) und in `docs/abnahme-kb-ingest.md` (Änderungsantrag Teil f, H17, H44).
