# 0208: MCP fragt in der Stufe aus dem Parameter `level`, Standard schnell

- **Datum:** 2026-12-05
- **Status:** angenommen

## Kontext

Der Vertrag lässt offen, in welcher Stufe eine Frage über MCP läuft, und hält nur fest, dass sie die Wahl des Nutzers nicht verstellt (`kb-core/src/knowledge_base.rs:130-132`). `docs/todo.md` verlangt eine Festlegung, ADR 0170 rechnet mit der schnellen Stufe „auch für den MCP-Server“. Es ist immer nur ein Antwortmodell geladen (ADR 0055); eine höhere Stufe lädt um, „Gründlich“ belegt die Schlange minutenlang (`docs/abnahme-kb-mcp.md`, J-2, W6).

## Betrachtete Optionen

1. **Eigene Empfehlung:** immer `Fast`, ohne Parameter. Kein Umladen durch MCP, kürzeste Belegung der Schlange; ein Client kann keine gründlichere Antwort verlangen.
2. **State of the Art:** wahlfreier Parameter `level` (`fast`, `balanced`, `thorough`), Standard `fast`; das Sprachmodell des Clients wählt nach Bedarf. Höhere Qualität auf Wunsch; ein Client in einer Schleife kann die Schlange minutenlang belegen und das Modell des Nutzers verdrängen.
3. **Minimal invasiv:** die zuletzt gewählte Stufe des Nutzers (`Settings::answer_level` über `effective_level`). Der Server braucht Manifest und Hardware-Stufe; steht der Nutzer auf „Gründlich“, blockiert jede MCP-Frage die App für Minuten.
4. **Disruptiv:** eigene Einstellung „Stufe für MCP“. Änderungsantrag an `Settings` und Arbeit in L bzw. Phase 2.

## Entscheidung

Option 2 (Inhaber, 2026-12-05).

## Folgen

- `ask` hat den wahlfreien Parameter `level` mit den Werten `fast`, `balanced` und `thorough`, ohne Angabe gilt `fast`. Der Server liest `Settings::answer_level` nicht und schreibt es nicht.
- Eine Stufe, deren Modell nicht bereitgestellt ist, ergibt `model_missing`, eine Stufe, die die Hardware-Stufe nicht anbietet, `invalid_input`; beides prüft der `Answerer` vor dem Strom, die Frage wird nicht gestellt (`kb-core/README.md`, „Stufen des Antwortmodells“). Der Server weicht nicht still auf `fast` aus; der Fehlertext nennt `fast` als Ausweg, wenn die Stufe nicht `fast` ist.
- Eine Frage in einer höheren Stufe lädt um und verdrängt das Modell des Nutzers; in „Gründlich“ belegt sie die Schlange minutenlang. Die Begrenzung je Verbindung (ADR 0216) gilt unabhängig von der Stufe: Eine Frage des Nutzers wartet höchstens auf eine MCP-Antwort je verbundenem Client, die aber Minuten dauern kann. Fortschritt nach ADR 0215 meldet dabei den Start des Modells.
- Die Beschreibung des Werkzeugs sagt, dass `fast` der Standard ist und höhere Stufen langsamer sind und nur bei Bedarf gewählt werden sollen; das README nennt die typischen Dauern je Stufe.
- Die Folge aus ADR 0170 („schnelle Stufe auch für den MCP-Server“) gilt für den Standard.
- Kandidat für einen Änderungsantrag an `kb-core`: ein Satz im Rustdoc von `KnowledgeBase`, dass MCP-Fragen ohne Chat und in der Stufe aus dem Parameter laufen, Standard `Fast`.
