# 0291: Die Patches an `rmcp` liegen im eigenen Fork, ohne Meldung an das Original

- **Datum:** 2026-12-12
- **Status:** angenommen, ergänzt [0032](0032-gepatchtes-docling-rs-im-eigenen-fork.md) und [0033](0033-keine-meldung-an-docling-rs.md)

## Kontext

ADR 0290 verlangt drei Patches an `rmcp` 3.12.0. Für docling.rs gilt schon ein Muster: eigener Fork mit dem Zweig `ragoxide-patches` und festem Commit (ADR 0032), keine Meldung an das Original (ADR 0033), Patch-Dateien mit README im Repo und eine unabhängige Prüfung je Patch (etwa `docs/pruefung/fork-patch-0007.md`). Ein Fork des Rust-SDK besteht: `https://github.com/kevinkerker/rust-sdk`, Standardzweig `main`.

## Betrachtete Optionen

1. **Fork mit Pull Requests an das Original (Empfehlung):** wie Option 2, dazu je Patch ein Pull Request an `modelcontextprotocol/rust-sdk`. Übernimmt das Original die Fehlerbehebungen, kann der Fork entfallen.
2. **Fork ohne Meldung an das Original (gewählt):** wie bei docling.rs.
3. **`rmcp` im Repo mitgeführt, eingebunden mit `[patch.crates-io]`:** keine zweite Git-Quelle, aber der Quelltext von `rmcp` liegt im Repo und muss bei jeder Version ersetzt werden.
4. **Nur Pull Requests an das Original, bis dahin der eigene Kern:** kein Fork, aber J hängt an der Zeit des Originals.

## Entscheidung

Option 2 (Inhaber, 2026-12-12).

## Folgen

- Fork `https://github.com/kevinkerker/rust-sdk`, Zweig `ragoxide-patches`, Basis ist der Stand von `rmcp` 3.12.0. Tag oder Commit der Basis stehen im README der Patches.
- `kb-mcp` bindet `rmcp` als Git-Abhängigkeit mit festem `rev` ein, normal und in den Tests aus derselben Quelle. Der Inhaber ließ offen, ob das in `kb-mcp/Cargo.toml` oder im Wurzel-`Cargo.toml` steht. Die Spezifikation von J legt `kb-mcp/Cargo.toml` fest, damit das Wurzel-`Cargo.toml` unverändert bleibt (`docs/abnahme-kb-mcp.md`, J03).
- `deny.toml` lässt den Fork in `[sources] allow-git` zu, neben dem Fork von docling.rs. Das ist eine ausdrückliche Ausnahme vom Verzeichnis von J.
- Patch-Dateien und ein README liegen unter `patches/rmcp/`. Das README nennt je Patch den Fehler, die Änderung, die Tests, die Basis und wie der Patch auf eine neue Version übertragen wird.
- Jeder Patch wird unabhängig geprüft, wie `docs/pruefung/fork-patch-0007.md`. Der Bericht liegt je Patch in `docs/pruefung/`.
- Commit und Push in den Fork macht nur der Inhaber (ADR 0032). Der Fork ist öffentlich.
- Ergänzt ADR 0032 und ADR 0033: Ihre Regeln gelten auch für den Fork von `rmcp`. Bei jeder Anhebung von `rmcp` werden die Patches übertragen und die Tests wiederholt. Dabei wird geprüft, ob das Original die Fehler behoben hat; dann entfällt der Patch (`docs/todo.md`).
