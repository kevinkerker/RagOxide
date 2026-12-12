# 0205: Zitatnummern werden nur in der Anzeige fortlaufend gezählt

- **Datum:** 2026-12-05
- **Status:** angenommen, ergänzt [0124](0124-quellen-ausserhalb-des-prompts-wie-im-entwurf.md) und bestätigt die Folge zur Neunummerierung aus [0042](0042-chat-als-faden.md)

## Kontext

Der Auftrag für die Kriterien von Paket I nannte eine „Neunummerierung nach `done`“. Der Vertrag schließt sie im `Answerer` aus: Die Nummer ist die Stelle in `Sources` (`kb-core/src/answer.rs:147-148`), und `Done` enthält nur Text, den ein `Delta` trug (`answer.rs:269-276`). Nach ADR 0124 zeigt die Oberfläche nach der Antwort nur die zitierten Quellen. Nach ADR 0042 zählt die Oberfläche Zitatnummern lückenlos neu; Paket K setzt das als KC19 um (`docs/abnahme-ui-chat.md`, im neunten Prüfdurchgang PASS). Frage I-10 in `docs/abnahme-kb-rag.md`.

## Betrachtete Optionen

1. **Eigene Empfehlung:** bestätigen, dass der Vertrag gilt: keine Neunummerierung, Lücken wie `[2]` und `[5]` bleiben.
2. **State of the Art:** in der Anzeige fortlaufend nummerieren, die gespeicherte Antwort behält die Nummern des Vertrags, wie Antwortdienste mit Quellenangaben ihre Fußnoten zeigen (nach eigener Kenntnis). Arbeit nur in Paket K, kein Änderungsantrag; Marken springen beim Abschluss der Antwort von der Roh- zur Anzeigenummer.
3. **Minimal invasiv:** nichts entscheiden, der Vertrag gilt stillschweigend.
4. **Disruptiv:** Änderungsantrag: Der `Answerer` nummeriert in `Done` neu; ändert `answer_order_violation`, `MockAnswerer` und gesperrten Vertrag.

## Entscheidung

Option 2 (Inhaber, 2026-12-05).

## Folgen

- `kb-rag` nummeriert nicht neu; `Citation::number`, `Done.text` und die gespeicherte Antwort tragen die Nummer des Vertrags.
- Die fortlaufende Anzeige ist Arbeit in Paket K und dort mit KC19 schon umgesetzt; als eigener Punkt nachzuweisen bleibt, dass ein gespeicherter, wieder geöffneter Chat genauso nummeriert angezeigt wird.
- Kein Änderungsantrag an `kb-core`.
