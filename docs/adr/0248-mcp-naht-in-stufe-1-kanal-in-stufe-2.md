# 0248: Paket O baut in Stufe 1 nur die Naht für MCP, den Kanal bindet Stufe 2 ein

- **Datum:** 2026-12-05
- **Status:** angenommen; ergänzt durch [0284](0284-mcp-schalter-in-phase-2-mit-eigenem-befehl.md)

## Kontext

Nach ADR 0206 läuft der MCP-Server in der App, Clients erreichen ihn über `ragoxide-mcp` und eine Named Pipe; MCP ist standardmäßig aus (ADR 0212). Paket J baut parallel in Welle 3. Paket O baut in zwei Stufen (ADR 0238).

## Betrachtete Optionen

1. **Eigene Empfehlung:** In Stufe 1 nur die Naht im Lebenszyklus (Start nach dem Backend, Ende beim Beenden); in Stufe 2 bindet die App den Kanal ein, standardmäßig aus, und der Installer liefert `ragoxide-mcp.exe` mit.
2. **State of the Art:** Ist J vor dem Ende von Stufe 1 abgenommen, bindet O schon dort ein, über den Branch von J.
3. **Minimal invasiv:** nichts in O, alles in Phase 2 oder 3.
4. **Disruptiv:** die App selbst als MCP-Server über `ragoxide.exe --mcp`.

## Entscheidung

Option 1 (Inhaber, 2026-12-05).

## Folgen

- O wartet nicht auf J und hängt nicht an einem nicht zusammengeführten Branch (ADR 0110).
- In Stufe 2 kommen `ragoxide-mcp.exe` in Installer, Signatur und Lizenzhinweise und `kb-mcp` in den Bauaufruf des Installers.
- Der Schalter in den Einstellungen gehört zu Paket L oder Phase 2 (ADR 0212).
