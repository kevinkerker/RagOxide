# 0195: Die Anweisung der Antwort folgt dem Muster der Zitat-Engines, Sampling nach Herstellerempfehlung

- **Datum:** 2026-12-05
- **Status:** angenommen, ergänzt [0081](0081-prompt-obergrenze-4000-token.md); ergänzt durch [0196](0196-sampling-als-startschalter-in-paket-f.md)

## Kontext

Der Vertrag legt nur fest, dass der `Answerer` den Prompt baut (`kb-core/src/answer.rs:37-38`); einstellbar ist je Anfrage nur `temperature` (`answer.rs:51-52`). Der Mock hat eine englische Anweisung ohne Sprachregel, eine englische Anweisung zum Umformulieren und lässt `temperature` beim Standard des Backends; ADR 0123 lässt Markdown im Prompt zu. Die Rechnung des Budgets geht von rund 100 Token Anweisung aus (`kb-core/src/config.rs:239-242`). Frage I-1 in `docs/abnahme-kb-rag.md`.

## Betrachtete Optionen

1. **Eigene Empfehlung:** Der Projektmanager legt einen Starttext fest, Phase 2 stellt ihn mit `kb-eval` ein. Englisch mit vier Regeln (nur aus den nummerierten Quellen antworten, jede Aussage mit `[n]` belegen, fehlende Antwort in einem Satz ohne Marke sagen, in der Sprache der Frage antworten); `temperature` 0,2 für die Antwort, 0 für das Umformulieren; `top_p` und `top_k` beim Standard des Servers. Rund 80 bis 120 Token.
2. **State of the Art:** Anweisung nach dem Muster der Zitat-Engines mit Beispiel im Prompt, etwa der `CitationQueryEngine` von LlamaIndex, mit zwei kurzen Beispielquellen und einer Beispielantwort; Sampling nach Herstellerempfehlung für Gemma 4 (für Gemma 3 nannte Google `temperature` 1,0, `top_p` 0,95, `top_k` 64, nach eigener Kenntnis; für Gemma 4 nicht nachgeprüft). Rund 200 bis 300 Token; `top_p` und `top_k` lassen sich über den Vertrag nicht setzen.
3. **Minimal invasiv:** die Texte des Mocks unverändert, `temperature` beim Standard von `llama-server`. Ohne Sprachregel ist offen, ob E2B auf eine deutsche Frage deutsch antwortet.
4. **Disruptiv:** Prompt je Modell oder Stufe in `models.toml` oder vom Nutzer änderbar; Änderungsantrag an `ModelEntry` bzw. `Settings`, Prüfung je Modell.
5. **Sprache der Oberfläche:** wie Option 1, aber die Antwort in der Sprache aus dem Parameter `language` von `ask`.

## Entscheidung

Option 2 (Inhaber, 2026-12-05).

## Folgen

- Die Anweisung ist englisch und enthält die Regeln der Zitat-Engines (nur aus den nummerierten Quellen antworten, jede Aussage mit der Nummer ihrer Quelle belegen, sagen, wenn keine Quelle hilft) und ein Beispiel aus zwei kurzen, neutralen Beispielquellen mit einer Beispielantwort mit Marken. Den Starttext entwirft der Bau von Paket I nach diesem Muster; er steht in genau einem Modul und wörtlich im README. Phase 2 stellt ihn mit `kb-eval` ein; jede spätere Änderung kommt mit Messwert in ein ADR.
- Die Option legt keine Sprache fest. Fassung 2 von `docs/abnahme-kb-rag.md` setzt als Festlegung des Projektmanagers die Regel „in der Sprache der Frage antworten“ hinzu; der Inhaber kann widersprechen.
- `temperature` folgt der Herstellerempfehlung für Gemma 4, für die Antwort und das Umformulieren. Den Wert belegt der Bau aus der Modellkarte (Adresse und Stand im README und im Bericht, nicht im Code, weil der Code keine Modellnamen enthalten darf). Es gilt ein Wert für alle Stufen; das Ausweichmodell Qwen3.5-4B bekommt ihn mit.
- `top_p` und `top_k` setzt nicht der `Answerer`, sondern Paket F beim Start von `llama-server` ([0196](0196-sampling-als-startschalter-in-paket-f.md)); der Vertrag bleibt unverändert.
- Die Anweisung kostet rund 200 bis 300 Token statt rund 100 der Rechnung in `config.rs`; zusammen mit der Reserve nach [0204](0204-reserve-fuer-chat-vorlage-128-token.md) passen bei vollen Chunks meist sieben der acht Quellen.
- Eine höhere Temperatur streut Wortlaut und Zitate stärker; Tests mit echten Modellen prüfen Struktur und Zitate, nicht den Wortlaut.
