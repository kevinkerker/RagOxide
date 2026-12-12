# 0265: Patch 0007 mit calamine 0.39 wird jetzt übernommen, das Paket für `.xlsb` hebt auf 0.40

- **Datum:** 2026-12-12
- **Status:** angenommen, ergänzt [0255](0255-calamine-luecke-befristet-ausgenommen.md)

## Kontext

Nach ADR 0255 ist RUSTSEC-2026-0628 in `deny.toml` befristet ausgenommen, bis der docling-Fork calamine 0.39 nutzt. Patch 0007 hebt den Fork auf calamine 0.39. Er ist in zwei unabhängigen Durchgängen geprüft, beide PASS; die Ausgaben von Paket A an Testdaten und Korpus sind byte-gleich, und `kb-parse` lief mit den Parser-Modellen grün (`docs/pruefung/fork-patch-0007.md`). Offen blieben nur V3 und V4 zu `.xlsb`, die ADR 0264 entscheidet. Inzwischen gibt es calamine 0.40.

## Betrachtete Optionen

1. **Jetzt übernehmen (gewählt):** Patch 0007 wird committet, die Ausnahme in `deny.toml` entfällt. Das Paket für `.xlsb` hebt gleich auf calamine 0.40.
2. **Erst auf 0.40 umbauen:** 0007 neu bauen und prüfen; die Ausnahme bleibt so lange.
3. **calamine ersetzen:** ein eigenes Crate für Excel im Fork.
4. **Bei 0.39 bleiben:** übernehmen, aber keine weitere Hebung planen.

## Entscheidung

Option 1 (Inhaber, 2026-12-12).

## Folgen

- Ein Commit auf `main`: Patch und `README-0007.md` unter `patches/docling-rs/`, der neue feste Commit des Forks in `Cargo.toml`, `Cargo.lock`, `deny.toml` ohne die Ausnahme und der Prüfbericht `docs/pruefung/fork-patch-0007.md`. Er liegt seit dem 2026-12-12 auf `main` (Fork-Commit f5934c76, Merge „Fork-Update calamine 0.39“).
- Die befristete Ausnahme aus ADR 0255 ist damit erledigt.
- Das Paket „xlsb und calamine 0.40“ (ADR 0264) hebt den Fork auf 0.40, mit neuem Patch, Zellgrenze im `.xlsb`-Weg und neuer Prüfung von Paket A.
