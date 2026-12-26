# 0322: Zustand des MCP-Kanals über `get_mcp_state` und Ereignis `mcp_state_changed`

- **Datum:** 2026-12-26 (Entscheidung des Inhabers vom selben Tag, Frage-Antwort-Spiel)
- **Status:** angenommen

## Kontext

Mit Stufe 2 (O52, ADR 0248, 0284) schaltet `set_mcp_enabled` den Kanal. Die Oberfläche kann den gespeicherten Schalter und einen Fehler beim Öffnen am Start nicht lesen (Antrag in `app/BERICHT.md`, Prüfung `docs/pruefung/app-mcp.md`); das README von J verlangt die Anzeige von `AddrInUse`, `PermissionDenied` und `InvalidInput`.

## Betrachtete Optionen

1. Feld `mcp` in `SetupState`.
2. **Befehl `get_mcp_state` und Ereignis `mcp_state_changed`, wie Einstellungsseiten von Desktop-Apps den Live-Zustand zeigen (gewählt).**
3. Auf Phase 2 verschieben.
4. Schalter weglassen, MCP immer an (gegen ADR 0248).

## Entscheidung

Option 2 (Inhaber, 2026-12-26).

## Folgen

- Die Schnittstelle der App wächst auf 31 Befehle und 7 Ereignisse; Bindings, UI-Mock und `ui/README.md` folgen.
- `get_mcp_state` liefert `{ enabled, open, error? }` (Fehlerart und Grund des letzten Öffnens); `mcp_state_changed` trägt dasselbe nach jedem Wechsel, auch nach einem Fehler beim Start.
- Die Einstellungsseite mit dem Schalter bleibt Phase 2.
