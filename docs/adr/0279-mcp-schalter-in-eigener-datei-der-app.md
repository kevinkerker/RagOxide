# 0279: Die App speichert den Schalter für MCP in einer eigenen Datei

- **Datum:** 2026-12-12
- **Status:** angenommen, ergänzt [0212](0212-mcp-standardmaessig-aus.md)

## Kontext

Nach ADR 0212 ist MCP standardmäßig aus, und der Nutzer schaltet es in den Einstellungen ein. Wo der Schalter gespeichert wird, als Feld in `Settings` per Änderungsantrag an `kb-core` oder als eigene Einstellung der App, sollte der Änderungsantrag aus dem Bericht von Paket J klären. J ist noch nicht abgenommen. Der Entwurf von Fassung 13 zieht die Frage vor, damit J, N und O gegen den endgültigen Stand bauen (Ä4, K63). Frage K13-6 in `docs/abnahme-kb-core.md`.

## Betrachtete Optionen

1. **Feld in `Settings` (Empfehlung des Entwurfs):** `Settings::mcp_enabled`, Standard aus, gespeichert mit den übrigen Einstellungen über `update_settings` (K63, K70).
2. **Eigene Datei der App (gewählt, State of the Art und minimal für `kb-core`):** die App speichert eigene Schalter selbst, etwa als JSON-Datei im Datenordner. Keine Änderung an `kb-core`, aber ein zweiter Ort für Einstellungen neben G.
3. **Disruptiv:** ein allgemeines Feld `Settings::app` (Schlüssel zu JSON-Wert) für Schalter, die nur die App kennt; ohne Typen in den Bindings.

## Entscheidung

Option 2 (Inhaber, 2026-12-12), nicht die Empfehlung.

## Folgen

- Abweichung vom Wortlaut von ADR 0212: Den Ort klärt nicht der Änderungsantrag aus dem Bericht von J, sondern diese Entscheidung, vor dem Bericht. Es gibt keinen Änderungsantrag an `kb-core` dafür. Die übrigen Folgen von ADR 0212 gelten: standardmäßig aus, Schalter mit Hinweissatz in den Einstellungen, der Kanal nur bei eingeschaltetem MCP.
- In `kb-core` Fassung 13 entfallen K63 und der erste Teil von K70; `Settings` und seine Bindings bleiben unverändert. Ä4 ist kein Antrag an `kb-core` mehr; F-J14 (1) ist damit beantwortet.
- Die App hält den Schalter in einer eigenen Datei in ihrem Datenordner, atomar geschrieben. Fehlt die Datei oder ist sie nicht lesbar, ist MCP aus. Name und Format legt die App fest (Paket O, Stufe 2, bzw. Phase 2).
- Geschrieben wird der Schalter über den Befehl `set_mcp_enabled` ([0284](0284-mcp-schalter-in-phase-2-mit-eigenem-befehl.md)).
