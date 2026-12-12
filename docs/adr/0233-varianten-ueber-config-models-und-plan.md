# 0233: Varianten laufen über `--config`, `--models` und `--plan`, alles andere als eigener Bau

- **Datum:** 2026-12-05
- **Status:** angenommen; ergänzt durch [0283](0283-min-relevance-nur-aus-dem-reranker-eintrag.md)

## Kontext

Phase 2 stellt mit `kb-eval` mehrere Größen ein (Plan, Phase 2, Schritt 2; ADR 0132). Nur ein Teil steht in `PipelineConfig`; `min_relevance` steht nach I-2 je Reranker in `models.toml`, die Fusionskonstante im Code von `kb-index`, Prompt und Sampling im Code von `kb-rag`. Die Frage stand als N-8 in `docs/abnahme-kb-cli-eval.md` (Widerspruch W3).

## Betrachtete Optionen

1. **Eigene Empfehlung:** eine Variante je Aufruf über `--config` und wahlweise `--models`, mehrere über `--plan` nacheinander mit gemeinsamem Einlesen, solange `chunk_max_tokens` und Modelle gleich sind; Größen außerhalb von Konfiguration und Modelldatei (Fusionskonstante, Prompt, Sampling, Denkmodus, Matryoshka-Dimension) als eigener Bau mit Bezeichnung im Ergebnis.
2. **State of the Art:** automatische Suche über die Stellgrößen (Raster oder Bayes-Optimierung, nach eigener Kenntnis); bei 44 Fragen hohe Gefahr der Überanpassung.
3. **Minimal invasiv:** nur `--config`, Reihen über eigene Skripte.
4. **Disruptiv:** Änderungsantrag an `kb-core`, Fusionskonstante, Prompt und Sampling werden Felder von `PipelineConfig`; läuft I-1 entgegen.

## Entscheidung

Option 1 (Inhaber, 2026-12-05).

## Folgen

- Jede Variante außerhalb der Dateien kostet einen eigenen Bau; ihre Bezeichnung steht im Ergebnis.
- Ab welchem Unterschied eine Variante gewinnt, entscheidet der Inhaber.
- Kein Änderungsantrag an `kb-core` für Fusionskonstante, Prompt oder Sampling.
