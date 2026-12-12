# 0276: Das Sampling steht als drei flache, wahlweise Felder an `ModelEntry`

- **Datum:** 2026-12-12
- **Status:** angenommen, ergänzt [0254](0254-sampling-je-antwortmodell-in-models-toml.md)

## Kontext

Nach ADR 0254 stehen Temperatur, `top_p` und `top_k` je Antwortmodell in `models.toml`. Offen war die Form in `ModelEntry` (Ä3). Modellkarten nennen teils weitere Werte wie `min_p` oder `presence_penalty`, und `llama-server` setzt ohne Schalter eigene Standardwerte (nach eigener Kenntnis). Frage K13-3 in `docs/abnahme-kb-core.md`.

## Betrachtete Optionen

1. **Drei flache Felder (gewählt, Empfehlung):** `temperature`, `top_p`, `top_k`, je wahlweise, nur an Antwortmodellen; `None` heißt Standard des Servers. Weitere Werte der Karte stehen nur im Kommentar `OPEN` (K59).
2. **State of the Art:** eine eigene Tabelle je Modell (`[models.sampling]`, Typ `Sampling`), mit `min_p` und `presence_penalty`; F setzt zwei Schalter mehr.
3. **Minimal für F:** alle drei Pflicht an jedem Antwortmodell; nicht belegte Werte müssten erfunden werden (gegen K16).

## Entscheidung

Option 1 (Inhaber, 2026-12-12).

## Folgen

- K59 gilt in dieser Form, mit den Grenzen aus der Festlegung dort.
- Wo die Karte weitere Werte nennt oder ein Standard von `llama-server` von ihr abweicht, kann das Sampling dort von der Karte abweichen; der Kommentar `OPEN` am Eintrag sagt es.
- Die Nacharbeit von F setzt `--temp`, `--top-p` und `--top-k` aus dem Eintrag, soweit gesetzt.
