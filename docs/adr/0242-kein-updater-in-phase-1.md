# 0242: Kein Updater in Phase 1

- **Datum:** 2026-12-05
- **Status:** angenommen

## Kontext

Pakettabelle O und Phase 3 verlangen Auto-Update. ADR 0015 lässt außer dem Modell-Download keine Verbindung zu, ADR 0099 und das Kriterium S04 sagen, der Code der App habe keinen Weg zu einem externen Dienst außer dem Modell-Download. Der Updater von Tauri braucht nach der Recherche vom 2026-12-05 eine Signatur der Aktualisierung mit einem privaten Schlüssel und einen Endpunkt über TLS.

## Betrachtete Optionen

1. **Eigene Empfehlung:** kein Updater in Phase 1; Aktualisierung durch einen neuen Installer über die alte Installation, Daten bleiben; Updater mit eigenem ADR in Phase 3.
2. **State of the Art:** Updater von Tauri, prüft beim Start gegen das GitHub-Release.
3. **Minimal invasiv in der Wirkung:** Updater nur auf Klick in den Einstellungen.
4. **Disruptiv:** Updates nur über die Softwareverteilung der IT.

## Entscheidung

Option 1 (Inhaber, 2026-12-05).

## Folgen

- Die App enthält keinen Updater und baut außer dem Modell-Download keine Verbindung auf; ADR 0015 und 0099 bleiben unberührt.
- Aktualisiert wird mit einem neuen MSI über die bestehende Installation (ADR 0239); Chats, Einstellungen, Bibliothek, Index und Modelle bleiben.
- Nutzer erfahren nicht von neuen Versionen. Das betrifft auch Sicherheitsupdates der festen WebView2-Laufzeit (ADR 0240).
- „Auto-Update“ aus Pakettabelle und Phase 3 bleibt offen; ein Updater braucht in Phase 3 ein eigenes ADR zu ADR 0015.
