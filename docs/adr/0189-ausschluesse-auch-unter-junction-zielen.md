# 0189: Ausschlüsse gelten auch unterhalb eines betretenen Junction-Ziels

- **Datum:** 2026-12-05
- **Status:** angenommen, ergänzt [0175](0175-junctions-folgen-symbolischen-links-nicht.md)

## Kontext

ADR 0175 betritt kein Ziel einer Junction, das in einem Ausschluss liegt (verglichen mit den aufgelösten Pfaden der Ausschlüsse), sagt aber nichts zu Ausschlüssen unterhalb eines betretenen Ziels. Lücke: Schließt der Nutzer `W\j\geheim` aus und wird dasselbe Ziel über `W\a` betreten (kleinerer `path_key`), steht `W\a\geheim` in der Bibliothek (`docs/abnahme-kb-core.md`, Fassung 12, K50 und Entscheidung K12-2).

## Betrachtete Optionen

1. **Empfehlung:** Unterhalb eines betretenen Ziels wird nichts betreten, dessen aufgelöster Pfad in einem Ausschluss liegt, wie bei überwachten Ordnern.
2. **State of the Art:** Ausschlüsse wirken nur auf den Pfad, wie Ausschlussmuster in Sync-Werkzeugen und Versionsverwaltung; dann entfällt auch die Regel „Ziel liegt in einem Ausschluss“, die Lücke steht im README.
3. **Minimal invasiv:** ADR 0175 wörtlich, Ziel in einem Ausschluss ja, darunter nicht; die Lücke steht im README von `kb-ingest`.
4. **Disruptiv:** Ein Ausschluss speichert zusätzlich seinen aufgelösten Pfad (neues Feld in `Settings`, ändert die Bindings und Paket L), sodass er unabhängig vom Weg wirkt.

## Entscheidung

Option 1 (Inhaber, 2026-12-05).

## Folgen

- Unterhalb eines betretenen Ziels wird keine Datei und kein Ordner betreten, dessen aufgelöster Pfad in einem Ausschluss liegt, verglichen mit den aufgelösten Pfaden der Ausschlüsse; die Regel steht neben der für überwachte Ordner (K50). Ein Ausschluss wirkt damit für denselben Inhalt auch unter einem anderen Pfad durch eine Junction.
- Wird ein Ordner über eine andere Junction auf dasselbe Ziel ausgeschlossen, entfernt der nächste Lauf die Dokumente unter dem betretenen Pfad in diesem Ordner (K53, Fall (6)).
- Kein neues Feld in `Settings`, die Bindings bleiben gleich, für Paket L folgt nichts.
- Umgesetzt in `docs/abnahme-kb-core.md` Fassung 12 (K50, Fall (12); K53, Fall (6)) und in `docs/abnahme-kb-ingest.md` (Änderungsantrag Teile b und e, H45).
