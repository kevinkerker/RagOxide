# 0196: `top_p` und `top_k` setzt Paket F beim Start von `llama-server`

- **Datum:** 2026-12-05
- **Status:** angenommen, ergänzt [0195](0195-prompt-nach-zitat-engines-mit-beispiel.md), ergänzt durch [0254](0254-sampling-je-antwortmodell-in-models-toml.md)

## Kontext

Nach [0195](0195-prompt-nach-zitat-engines-mit-beispiel.md) folgt das Sampling der Herstellerempfehlung für Gemma 4. `GenerationRequest` kennt außer `max_tokens` nur `temperature` (`kb-core/src/answer.rs:47-52`); `top_p` und `top_k` lassen sich je Anfrage nicht setzen und bleiben sonst beim Standard des Servers. Paket F (`kb-llm`) ist gebaut und geprüft (Branch `paket-f-kb-llm`, zweiter Prüfdurchgang PASS) und startet `llama-server` je Stufe.

## Betrachtete Optionen

1. Startschalter von `llama-server` in Paket F (`--top-p`, `--top-k`), Werte je Modell aus `models.toml` bzw. fest je Modell; keine Änderung an `GenerationRequest`.
2. Änderungsantrag an `GenerationRequest`: `top_p` und `top_k` je Anfrage, gesetzt vom `Answerer`.
3. Beim Standard des Servers lassen; nur `temperature` folgt der Empfehlung.

## Entscheidung

Option 1 (Inhaber, 2026-12-05).

## Folgen

- Der Vertrag der Antwort (`GenerationRequest`, `Generator`) bleibt unverändert; `kb-rag` setzt weiter nur `max_tokens` und `temperature`.
- Paket F bekommt eine Nacharbeit als eigenen Punkt: `llama-server` startet jede Stufe mit `--top-p` und `--top-k`; die Werte belegt der Bau aus der Modellkarte. Dazu ein Kriterium in `docs/abnahme-kb-llm.md` und ein weiterer Prüfdurchgang.
- Offen für die Nacharbeit: F darf nach F04 keine Modellnamen im Code haben und nicht nach Modell verzweigen. Werte je Modell aus `models.toml` brauchen Felder am `ModelEntry`, das unbekannte Schlüssel ablehnt (`deny_unknown_fields`), also eine Änderung an `kb-core`, wenn auch nicht am Vertrag der Antwort; sie ließe sich mit dem Änderungsantrag nach [0197](0197-min-relevance-je-reranker-in-models-toml.md) bündeln. Ohne diese Änderung bleibt ein fester Wert für alle Modelle; das Ausweichmodell Qwen3.5-4B bekäme dann die Werte von Gemma 4.
- Bis zur Nacharbeit gilt der Standard des Servers; Kriterien von Paket I hängen davon nicht ab.
