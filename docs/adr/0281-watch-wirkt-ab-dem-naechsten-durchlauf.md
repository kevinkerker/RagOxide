# 0281: Der Rustdoc von `watch` verweist auf den nächsten Durchlauf

- **Datum:** 2026-12-12
- **Status:** angenommen

## Kontext

Der Rustdoc von `Ingestor::watch` sagt „new, changed, deleted, excluded and re-included files are handled as they appear“. Daneben sagt der Rustdoc des Traits: „A running `watch` keeps the scope it started with; after the user changes folders or exclusions, the caller restarts it.“ Die beiden Sätze widersprechen sich (Bericht H, Kandidat 2; Stolperstein in `docs/abnahme-kb-ingest.md`). Mit ADR 0261 liest H Ordner und Ausschlüsse zu Beginn jedes Durchlaufs neu. Frage K13-8 in `docs/abnahme-kb-core.md` (Ä7).

## Betrachtete Optionen

1. **Verweis auf den Durchlauf (gewählt, Empfehlung):** `watch` behandelt neue, geänderte und gelöschte Dateien, sobald sie auftauchen; geänderte Ordner oder Ausschlüsse wirken ab dem nächsten Durchlauf.
2. **Minimal:** nur „excluded and re-included“ streichen.
3. **Erweitert:** zusätzlich „files that become skipped or are no longer skipped are handled as they appear“; neue Pflicht für H.

## Entscheidung

Option 1 (Inhaber, 2026-12-12), in der Form nach ADR 0261.

## Folgen

- K66 ändert beide Sätze: Am Trait liest ein Lauf den Umfang zu Beginn jedes Durchlaufs; ein laufendes `watch` nutzt ihn bis zum nächsten. Bei `watch` wirken geänderte Ordner oder Ausschlüsse ab dem nächsten Durchlauf; der Aufrufer startet `watch` neu, damit sie sofort wirken.
- Die Fassade (`kb-core/src/knowledge_base.rs`, „Restart it after changing folders or exclusions“) und `restart_watcher` in der App bleiben richtig.
- Der `MockIngestor` gleicht in `watch` einmal ab und bleibt unverändert; das ist eine dokumentierte Vereinfachung.
