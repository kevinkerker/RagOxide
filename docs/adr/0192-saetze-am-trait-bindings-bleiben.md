# 0192: Die Sätze zu Fassung 12 stehen am Trait, an `SyncMode::Full` und an `Settings::in_scope`; die Bindings bleiben gleich

- **Datum:** 2026-12-05
- **Status:** angenommen

## Kontext

Der Änderungsantrag in `docs/abnahme-kb-ingest.md` lässt `DocumentRecord` und `SyncMode` unverändert, damit sich die Bindings nicht ändern. Die Variante `SyncMode::Full` trägt ihren Rustdoc aber gar nicht in die Bindings (`ui/api/bindings.ts:828-832`), und den exportierten Kommentar von `Settings` („a file belongs to the library if [`Settings::in_scope`] holds and its format is supported“, `kb-core/src/config.rs:102-103`, `ui/api/bindings.ts:866-867`) bedenkt der Antrag nicht (`docs/abnahme-kb-core.md`, Fassung 12, Entscheidung K12-5).

## Betrachtete Optionen

1. **Empfehlung:** Sätze am Trait, an der Variante `SyncMode::Full` und an `Settings::in_scope`; die exportierten Kommentare von `DocumentRecord` und `Settings` bleiben, die Sätze aus K49 und K52 am Trait legen fest, dass übergangene Dateien und Dateien ohne Kennung dort nicht zählen. Die Bindings bleiben gleich.
2. **State of the Art:** Die Regel steht auch am Typ: `DocumentRecord` und `Settings` bekommen einen Halbsatz mit Verweis auf den Trait; die Bindings ändern sich nur in Kommentarzeilen und werden neu erzeugt wie bei K37 und K43, für Paket L folgt nichts.
3. **Minimal invasiv:** nur der Trait, wie `docs/abnahme-kb-ingest.md` es sagt; `SyncMode::Full` behält „every file is compared by its content hash“ und widerspricht dem Trait im Wortlaut.
4. **Disruptiv:** Die Regeln für übergangene Einträge und Junctions stehen einmal als öffentliche Hilfe in `kb-core` (etwa eine Prüfung je Verzeichniseintrag), die H und der Mock nutzen; dann können beide nicht auseinanderlaufen, aber `kb-core` bekommt Logik mit Dateizugriff und eine größere Prüffläche.

## Entscheidung

Option 1 (Inhaber, 2026-12-05).

## Folgen

- Fassung 12 ändert den Rustdoc des Traits `Ingestor`, der Variante `SyncMode::Full` und der Methode `Settings::in_scope`. Die Kommentare der exportierten Typen `DocumentRecord`, `Settings`, `DocumentId` und `ScopeEvent` bleiben unverändert; der Trait verweist auf `DocumentRecord`, wie K42 vom Trait `Store` aus.
- `ui/api/bindings.ts` bleibt unverändert, `bindings_are_up_to_date` ist ohne neues Erzeugen grün; für Paket L folgt nichts (K56).
- Umgesetzt in `docs/abnahme-kb-core.md` Fassung 12 (Vorgaben des Abschnitts, K54 bis K56) und in `docs/abnahme-kb-ingest.md` (Änderungsantrag, Absatz zur Prüfung).
