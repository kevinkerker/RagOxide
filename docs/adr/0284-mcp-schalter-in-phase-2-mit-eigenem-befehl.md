# 0284: Der Schalter für MCP kommt in Phase 2 mit dem eigenen Befehl `set_mcp_enabled`

- **Datum:** 2026-12-12
- **Status:** angenommen, ergänzt [0212](0212-mcp-standardmaessig-aus.md) und [0248](0248-mcp-naht-in-stufe-1-kanal-in-stufe-2.md)

## Kontext

Die App hat keinen Befehl, um MCP zu schalten: `SettingsChange` (`app/src/api.rs`) kennt nur Sprache und Farbschema. Paket L ist gebaut und geprüft. Nach ADR 0212 und 0248 gehört der Schalter in der Oberfläche zu L oder Phase 2, den Kanal bindet Paket O in Stufe 2 ein. Offen war, wann und wo der Schalter in die Oberfläche kommt und über welchen Befehl die App ihn speichert und den Kanal öffnet oder schließt. Frage K13-11 in `docs/abnahme-kb-core.md`.

## Betrachtete Optionen

1. **Phase 2, eigener Befehl (gewählt, Empfehlung):** Der Schalter kommt zusammen mit dem Kanal in O Stufe 2; ein Befehl `set_mcp_enabled` nach dem Muster von `set_answer_level`.
2. **Früh sichtbar:** Nacharbeit an L jetzt mit eigenem Befehl, der vorerst nur speichert; ein Schalter ohne Wirkung bis Stufe 2.
3. **Minimal für die App:** `SettingsChange` um `mcp_enabled` erweitern; das Öffnen des Kanals hängt dann an einem allgemeinen Befehl für Einstellungen.

## Entscheidung

Option 1 (Inhaber, 2026-12-12).

## Folgen

- Der Schalter erscheint erst, wenn er wirkt. L bleibt unverändert.
- `set_mcp_enabled` schreibt den Schalter in die eigene Datei der App (ADR 0279), öffnet oder schließt den Kanal und meldet einen Fehler beim Öffnen selbst. MCP bleibt ab Werk aus (ADR 0212).
- Befehl, Bindings der App und Schalter in den Einstellungen gehören zu O Stufe 2 bzw. Phase 2.
