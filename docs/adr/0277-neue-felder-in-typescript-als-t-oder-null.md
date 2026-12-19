# 0277: Neue wahlweise Felder erscheinen in TypeScript als `T | null` mit Pflichtschlüssel

- **Datum:** 2026-12-12
- **Status:** angenommen

## Kontext

Die neuen Felder an `ModelEntry` (K57, K59) sind in Rust `Option`. Alle bisherigen `Option`-Felder erscheinen in `ui/api/bindings.ts` als `feld: T | null` mit Pflichtschlüssel. Frage K13-4 in `docs/abnahme-kb-core.md`.

## Betrachtete Optionen

1. **`T | null` mit Pflichtschlüssel (gewählt, Empfehlung):** wie bisher; der Helfer der Hülle zieht nach (K69), `kb-core/tests/typescript.rs` hält die Form fest (K57 (g)).
2. **Minimal für `ui/`:** `#[ts(optional)]` mit `skip_serializing_if` ergibt `feld?: T`; die Hülle bleibt unverändert, aber ein Typ weicht erstmals vom Muster ab, und das JSON der App lässt Schlüssel weg.

## Entscheidung

Option 1 (Inhaber, 2026-12-12).

## Folgen

- K57 (g), K59 und K69 gelten in dieser Form: `ui/api/mock/data.ts` setzt die neuen Felder auf `null`, die zwei Reranker bekommen `min_relevance: 0.1`.
