# 0324: Aktivität gegen App Nap, solange die App rechnet

- **Datum:** 2026-12-26
- **Status:** vorgeschlagen (umgesetzt im Branch `mac-reload-speed`, Entscheidung des Inhabers steht aus)

## Kontext

Befund B1 aus der B17-Messung (`docs/pruefung/messung-b17-m6.md`): Nach dem ersten Entladen von Embedder und Reranker dauerte jede Suche über MCP rund zehnmal so lang (warm 12 bis 16 s statt 1,5 s). Die Ursache ist nicht das Entladen, sondern App Nap: Ist das Fenster verdeckt, ausgeblendet oder der Bildschirm aus, laufen nach ein bis zwei Minuten alle Threads der App mit Priorität 4 (`ps -M`), auch mit geladenen Modellen (Suche dann 9,5 s). MCP-Anfragen und `activate` per AppleScript heben das nicht auf. Mit `-NSAppSleepDisabled YES` beim Start blieb die Suche nach dem Entladen bei 1,6 s, warm 0,95 s (Prüfbericht `docs/pruefung/messung-b17-m6-pruefung-2.md` im Branch `mac-messung-b17`). Ein Programm ohne Fenster (`kb-models`, Beispiel im Prüflauf) lädt dieselben Modelle neu ohne Verlust: 1,95 s für Embedding und Reranking von 20 Kandidaten vor und nach dem Neuladen.

## Betrachtete Optionen

1. **`NSAppSleepDisabled` in der Info.plist bzw. in den Voreinstellungen:** App Nap für die App ganz aus. Einfach, aber die App schläft auch im Leerlauf nie, und ob AppKit den Schlüssel aus der Info.plist liest, ist nicht dokumentiert.
2. **Aktivität von `NSProcessInfo`, solange gerechnet wird (empfohlen, umgesetzt):** Suche, Antwort (bis ihr Strom endet), Abgleich sowie Laden und Nutzung von Embedder und Reranker (auch beim Einlesen aus der Ordnerüberwachung) halten eine Aktivität „vom Benutzer ausgelöst“, Ruhezustand des Systems erlaubt. Überlappende Arbeit teilt sich eine Aktivität (Zähler, RAII-Wächter); im Leerlauf darf die App weiter schlafen. Das ist der von Apple vorgesehene Weg.
3. **Feste QoS der Rechen-Threads** (`pthread_set_qos_class_self_np` in den Threads von ONNX Runtime und tokio): greift nicht in die Threads von ONNX Runtime ein, die die App nicht startet, und App Nap drosselt den Prozess als Ganzes.
4. **Nichts tun und dokumentieren:** Die Suche verfehlt bei verdecktem Fenster und über MCP die 10 s aus ADR 0078 deutlich.

## Entscheidung

Option 2 (Vorschlag; umgesetzt, bis der Inhaber entscheidet).

Abweichung im Mittel: Statt `beginActivityWithOptions:reason:` und `endActivity:` läuft ein eigener Thread in `performActivityWithOptions:reason:usingBlock:`, bis der Zähler auf 0 fällt. `endActivity:` ist in `objc2-foundation` als `unsafe` markiert, und `unsafe` ist im Workspace außer in `kb-mcp/src/pipe_security.rs` verboten (ADR 0207). Die Wirkung ist dieselbe: Die Aktivität beginnt mit der ersten Arbeit und endet kurz nach der letzten.

## Folgen

- `app/src/activity.rs` (`Activity`, `AwakeAnswerer`, `AwakeIngestor`), Haken in `lazy.rs` (`Slot::hold`), Verdrahtung in `wiring.rs`. Neue Abhängigkeiten nur für macOS: `objc2-foundation` 0.3.2 und `block2` 0.6.2 (beide schon über Tauri im Lockfile, MIT).
- Test `app/tests/app_nap.rs` (nur macOS): Zähler und Wächter, Suche, Antwort, Abgleich und Modelle halten die Aktivität, die Systemaktivität beginnt und endet.
- Das Antwortmodell (`llama-server`) ist ein eigener Prozess. Ob App Nap ihn mit drosselt, ist nicht gemessen; während einer Antwort hält die App ohnehin die Aktivität.
- Unabhängig davon bleibt der Speicher nach dem Entladen höher als vor dem ersten Laden (Kandidat F-O16 (3), siehe `app/BERICHT.md`, Nacharbeit B1).
- Unter Windows gibt es kein App Nap; `Activity` tut dort nichts.
