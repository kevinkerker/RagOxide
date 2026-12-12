# 0283: `min_relevance` kommt immer aus dem Eintrag des Rerankers, `--config` darf sie nicht setzen

- **Datum:** 2026-12-12
- **Status:** angenommen, ergänzt [0233](0233-varianten-ueber-config-models-und-plan.md)

## Kontext

Nach ADR 0197 steht `min_relevance` je Reranker in `models.toml`; wer die Pipeline baut, übernimmt den Wert (K57). `kb-eval` liest mit `--config` eine ganze `PipelineConfig`, also auch `min_relevance`, und mit `--models` eine abweichende Modelldatei (N31, ADR 0233). Welcher Wert gilt, war nicht festgelegt. Frage K13-10 in `docs/abnahme-kb-core.md`.

## Betrachtete Optionen

1. **Der Eintrag gilt immer (gewählt, Empfehlung):** Eine Datei für `--config` mit dem Schlüssel `min_relevance` endet mit Exit-Code 2 und einem Hinweis auf `--models`.
2. **State of the Art:** Schichten mit Vorrang des ausdrücklich gesetzten Werts; zwei Orte für denselben Wert, die Laufdaten müssen die Quelle nennen.
3. **Minimal:** der Eintrag überschreibt still.

## Entscheidung

Option 1 (Inhaber, 2026-12-12).

## Folgen

- Eine Quelle je Wert. Die Laufdaten bleiben eindeutig, weil die SHA-256 der Modelldatei darin steht.
- N31 in `docs/abnahme-kb-cli-eval.md` bekommt den Fall: `--config` mit `min_relevance` ergibt Exit-Code 2 mit Hinweis auf `--models`. Eine andere Schwelle geht nur über eine Variante der Modelldatei.
- Die gemeinsame Fabrik (ADR 0226) setzt `PipelineConfig::min_relevance` aus dem Eintrag des gewählten Rerankers.
