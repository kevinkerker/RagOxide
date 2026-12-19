# 0289: Der Chat öffnet ein Dokument aus der Bibliothek nach dem Setzen der Quellen wieder

- **Datum:** 2026-12-12
- **Status:** angenommen, ersetzt [0268](0268-chat-setzt-quellen-nur-auf-der-route-chat.md), ergänzt [0114](0114-enge-ausnahmen-vom-eigenen-verzeichnis.md)

## Kontext

ADR 0268 sollte W3 beheben: Ein aus der Bibliothek geöffnetes Dokument verschwindet, wenn im Chat gerade eine Antwort läuft. Die beschlossene Bedingung „K setzt die Quellen nur auf der Route `chat`“ greift nicht, weil `evidence.open` selbst auf die Route `chat` wechselt (`ui/shell/workspace.svelte.ts`, `open`). Der Bau von M hat das belegt: Der Belegtest war unverändert, mit der Bedingung in `finish()` und im Effekt `wanted` sowie mit dem ganzen Block in `finish()` jeweils 4 von 4 rot. Das Dokument fehlt schon, während die Antwort läuft, weil K beim Einhängen über den Effekt `wanted` die Quellen setzt und `evidence.setSources` das Ziel leert. Am Ende leert `finish()` die Ansicht ein zweites Mal (Bericht von M, Antrag 6).

## Betrachtete Optionen

1. **`keepingOpened` in `ui/chat/` (gewählt):** Eine Hilfsfunktion von 11 Zeilen merkt sich ein Ziel ohne Quellennummer, also eines aus der Bibliothek, und öffnet es nach dem Setzen der Quellen wieder. Der probeweise Einbau ergab: Belegtest grün, Tests von K einschließlich KC78 grün, Gegenprobe ohne das Wiederöffnen rot.
2. **Ziel mit Herkunft in der Hülle:** Das Ziel trägt, wer es gesetzt hat, und `setSources` leert nur Ziele aus dem Chat. Das ist sauberer, ändert aber `$shell` sowie die Tests von Hülle, K und L.
3. **Bibliothek ohne Routenwechsel:** `evidence.open` zeigt das Dokument in einem eigenen Bereich der Bibliothek. Damit ist kein Konflikt möglich, aber Layout und L ändern sich.
4. **Bekannter Fehler:** M ohne Behebung übernehmen, der Belegtest bleibt `test.fixme`.

## Entscheidung

Option 1 (Inhaber, 2026-12-12).

## Folgen

- Paket M behält die enge Ausnahme für `ui/chat/` nach ADR 0268, jetzt für `keepingOpened` statt für die Routenbedingung. Der Belegtest in `ui/viewer/e2e/states.spec.ts` läuft wieder als normaler Test, die Gegenprobe steht im README von M. Die gemeinsamen Tests von K bleiben unverändert (ADR 0223).
- Nicht geändert wird der Nebenbefund aus dem Bericht von M: Endet die erste Antwort eines neuen Chats, während der Nutzer in der Bibliothek ist, holt `finish()` ihn in den Chat zurück. Das war schon vor M so und steht als Hinweis in `docs/todo.md`.
