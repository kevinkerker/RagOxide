# 0214: Der MCP-Server spricht die Fassung mit `initialize` und die Fassung 2026-07-28

- **Datum:** 2026-12-05
- **Status:** angenommen

## Kontext

Die Fassung 2026-07-28 der MCP-Spezifikation ist zustandslos und ersetzt `initialize` durch Angaben je Anfrage und `server/discover`; ältere Clients sprechen weiter die Fassung mit `initialize` (2025-11-25). `rmcp` 3.12 bedient laut Gegenprüfung beide (`docs/abnahme-kb-mcp.md`, J-8).

## Betrachtete Optionen

1. **Eigene Empfehlung:** beide Fassungen, direkt über stdio und über das Programm `ragoxide-mcp`; das Programm spielt für die Fassung mit `initialize` den Verbindungsaufbau nach.
2. **State of the Art:** nur 2026-07-28. Clients mit `initialize` verbinden sich nicht.
3. **Disruptiv, gemischt:** direkt beide Fassungen, über das Programm nur 2026-07-28. Das Programm bliebe fast rein durchreichend, Clients mit `initialize` erreichen die echte App nicht.

## Entscheidung

Option 1 (Inhaber, 2026-12-05).

## Folgen

- Verbreitete und neue Clients funktionieren, direkt und über das Programm.
- Beide Abläufe werden mit rohen JSON-Zeilen getestet; eine nicht unterstützte Version ergibt den Fehler der Spezifikation statt eines Abbruchs der Verbindung.
- Das Programm braucht die Logik zum Nachspielen des Verbindungsaufbaus (ADR 0209); mit 2026-07-28 beantwortet es `server/discover` ohne Verbindung selbst.
- Wo sich die Fassungen unterscheiden (etwa der Fehlercode für eine unbekannte Ressource), folgt die Antwort der Fassung der Anfrage.
