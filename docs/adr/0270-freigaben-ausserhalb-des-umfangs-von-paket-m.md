# 0270: Vier Freigaben außerhalb des Umfangs von Paket M

- **Datum:** 2026-12-12
- **Status:** angenommen, ergänzt [0114](0114-enge-ausnahmen-vom-eigenen-verzeichnis.md) und [0223](0223-keine-ausnahme-fuer-gemeinsame-tests-in-paket-m.md)

## Kontext

Der Bau von Paket M hat Anträge an Teile gestellt, die M nicht ändern darf (Bericht von M, „Anträge und Wünsche“; `docs/pruefung/ui-viewer.md`, erster Durchgang, „Anträge des Baus“): `@napi-rs/canvas` kommt als optionale Abhängigkeit von `pdfjs-dist` mit (rund 38 MB unter `node_modules`, nicht im Bundle); die Testdateien unter `ui/viewer/testdata/` haben keinen Eintrag in `.gitattributes`; für den Rand der Knöpfe auf der Ablage und den Tintenrahmen fehlen Tokens (W5), M nimmt das nächste vorhandene. Dazu wackelt der Test „rendered states for the review“ in `ui/e2e/frame.spec.ts` (Zeile 330) gelegentlich, weil er die Breite direkt nach `goto` misst (`docs/todo.md`). Die Ausnahme für gemeinsame Tests aus ADR 0178 gilt nur für Paket L und deckt das nicht ab; ADR 0223 sperrt die gemeinsamen Tests für M.

## Betrachtete Optionen

1. **Alle vier freigeben (gewählt):** M setzt sie als enge Ausnahmen in seiner Nacharbeit um.
2. **Nur die Abhängigkeit und `.gitattributes`:** Tokens und Test bleiben Anträge an die Hülle.
3. **Über ein eigenes Paket der Hülle:** alle vier später gesammelt.
4. **Keine Freigabe:** alles bleibt im Bericht.

## Entscheidung

Option 1 (Inhaber, 2026-12-12).

## Folgen

Freigegeben sind genau diese vier Punkte, je im Bericht von M und vom Prüfer Zeile für Zeile verglichen:

- **Optionale Abhängigkeit:** `@napi-rs/canvas` wird über eine Einstellung von pnpm ausgeschlossen (`ignoredOptionalDependencies` in `ui/package.json` oder `ui/pnpm-workspace.yaml`). `pnpm install --frozen-lockfile` läuft danach.
- **`.gitattributes`:** ein Eintrag für `ui/viewer/testdata/`, damit Git die Binärdateien nie umschreibt.
- **Zwei Tokens in `ui/shell/tokens.css`:** Rand der Knöpfe auf der Ablage (`#57534B` hell, `#7D776D` dunkel) und Tintenrahmen (`#1F4E8C`). M nutzt sie statt der Ersatztokens.
- **Testkorrektur in `ui/e2e/frame.spec.ts`:** im Test „rendered states for the review“ das zweite `goto` entfernen und die Breite einen Frame nach dem Ändern der Fenstergröße messen. Keine Zusicherung wird abgeschwächt. Ergänzt ADR 0223 um genau diese Änderung; ADR 0178 deckt sie nicht ab.
