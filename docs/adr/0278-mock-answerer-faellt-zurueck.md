# 0278: Der `MockAnswerer` fällt ohne Reranker zurück wie der Vertrag

- **Datum:** 2026-12-12
- **Status:** angenommen, ergänzt [0201](0201-rueckfall-ohne-reranker-bei-fehler.md)

## Kontext

Nach ADR 0201 fällt eine Antwort auf die Regel ohne Reranker zurück, wenn der Reranker scheitert. Fassung 13 schreibt das in den Rustdoc (K61). Der `MockAnswerer` beendet die Antwort heute in diesem Fall mit `Failed`. Frage K13-5 in `docs/abnahme-kb-core.md`.

## Betrachtete Optionen

1. **Der Mock fällt zurück (gewählt, Empfehlung):** wie der Vertrag (K62); der scheiternde Reranker ist ein Testdouble in `kb-core/tests/`. Muster K42, K43, ADR 0193; I42 kann den Fall vergleichen.
2. **State of the Art:** zusätzlich ein öffentliches `kb_core::mock::FailingReranker`, das I, J und N nutzen können.
3. **Minimal:** der Mock bleibt bei `Failed`, sein Rustdoc nennt die Vereinfachung; Mock und Vertrag weichen voneinander ab.

## Entscheidung

Option 1 (Inhaber, 2026-12-12).

## Folgen

- K62 gilt mit den Tests (a) bis (h). Kein neuer öffentlicher Typ.
- I42 in `docs/abnahme-kb-rag.md` vergleicht auch den Rückfall mit dem Mock.
