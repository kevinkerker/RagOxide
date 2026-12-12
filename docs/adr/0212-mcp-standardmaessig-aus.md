# 0212: MCP ist standardmäßig aus und wird vom Nutzer eingeschaltet

- **Datum:** 2026-12-05
- **Status:** angenommen, ergänzt [0015](0015-kein-externer-endpunkt.md); ergänzt durch [0279](0279-mcp-schalter-in-eigener-datei-der-app.md) (Ort des Schalters, abweichend vom Weg über den Bericht von J) und [0284](0284-mcp-schalter-in-phase-2-mit-eigenem-befehl.md)

## Kontext

ADR 0015 sagt in den Folgen, dass „nichts verlässt den Rechner“ ohne Einschränkung gilt; ADR 0099 bezieht die Zusage auf die Inhalte der Dokumente, Fragen und Antworten. Über MCP gehen Auszüge, Antworten und Dateinamen an ein fremdes Programm und von dort an dessen Sprachmodell, das oft außerhalb des Rechners läuft. Kein ADR regelte das (`docs/abnahme-kb-mcp.md`, J-6, W4).

## Betrachtete Optionen

1. **Eigene Empfehlung:** MCP ist standardmäßig aus; die App öffnet den Kanal erst, wenn der Nutzer es in den Einstellungen einschaltet, mit einem Satz, dass verbundene Werkzeuge die Inhalte an ihr Sprachmodell weitergeben können. In Paket J nur Doku, kein Selbststart.
2. **State of the Art:** Schalter wie Option 1 und zusätzlich eine Bestätigung je neuem Client nach dessen Angaben. Die Angaben sind nicht überprüfbar, mehr Arbeit in App und L.
3. **Minimal invasiv:** immer an, Hinweis nur im Handbuch. Die Zusage aus ADR 0015 stimmt dann nicht mehr.
4. **Disruptiv:** Freigabe je überwachtem Ordner. Änderungsantrag an `Settings`, `ask` hat keinen Dokumentfilter im Vertrag.

## Entscheidung

Option 1 (Inhaber, 2026-12-05).

## Folgen

- Ergänzung zu ADR 0015: Die Zusage „nichts verlässt den Rechner“ gilt für die Grundeinstellung. Schaltet der Nutzer MCP ein, gibt die App Inhalte an lokale MCP-Clients; was diese damit tun, liegt außerhalb der Zusage. Der Code der App baut weiterhin keine Verbindung nach außen auf.
- Die App öffnet den Kanal (ADR 0206) nur bei eingeschaltetem MCP und schließt ihn beim Ausschalten. Der Schalter steht mit dem Hinweissatz in den Einstellungen.
- Paket J baut keinen Weg, sich selbst einzuschalten; es dokumentiert den Datenschutz im README und nennt im Fehlertext ohne Kanal beide Ursachen (ADR 0209).
- Wo der Schalter gespeichert wird (Feld in `Settings` per Änderungsantrag an `kb-core` oder eigene Einstellung der App), klärt der Änderungsantrag aus dem Bericht von Paket J. Die Einstellung in der Oberfläche gehört zu Paket L bzw. Phase 2, das Öffnen und Schließen des Kanals in der App zu Phase 2.
