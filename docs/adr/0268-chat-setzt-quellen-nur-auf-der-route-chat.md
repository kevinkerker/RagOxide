# 0268: Der Chat setzt die Quellen am Ende einer Antwort nur auf der Route `chat`

- **Datum:** 2026-12-12
- **Status:** ersetzt durch [0289](0289-chat-oeffnet-dokument-aus-der-bibliothek-wieder.md); ergänzte [0114](0114-enge-ausnahmen-vom-eigenen-verzeichnis.md)

## Kontext

`evidence.open` setzt in der Hülle nur Ziel und Auswahl und lässt die Quellen der letzten Antwort stehen. Paket K setzt die Quellen neu, sobald sich die der aktiven Antwort ändern (`ui/chat/Chat.svelte`), und `evidence.setSources` leert das Ziel. Ein aus der Bibliothek geöffnetes Dokument schließt sich deshalb, wenn im Chat eine Antwort im Hintergrund fertig wird, oder erscheint gar nicht (W3 in `docs/abnahme-ui-viewer.md`; `docs/pruefung/ui-viewer.md`, zweiter Durchgang, Abschnitt W3; Antrag 6 im Bericht von M). M durfte weder Hülle noch K ändern.

## Betrachtete Optionen

1. **K prüft die Route (gewählt):** K (`ui/chat`) setzt die Quellen am Ende einer Antwort nur, wenn die Route `chat` aktiv ist. Ein aus der Bibliothek geöffnetes Dokument bleibt offen.
2. **Ziel mit Herkunft:** das Ziel trägt, wer es gesetzt hat, und K überschreibt nur eigene Ziele. Ändert die Hülle.
3. **Eigene Ansicht in der Bibliothek:** die Bibliothek zeigt Dokumente nicht in der Belegspalte.
4. **Nur dokumentieren.**

## Entscheidung

Option 1 (Inhaber, 2026-12-12).

## Folgen

- Paket M bekommt eine enge Ausnahme für `ui/chat/`: genau die Bedingung an der Stelle, an der K die Quellen setzt, und einen Test, der W3 nachstellt. Der Prüfer vergleicht den Diff Zeile für Zeile. Die gemeinsamen Tests von K (`ui/chat/e2e/chat.spec.ts`) bleiben unverändert (ADR 0223).
- Hinweis zur Umsetzung: `evidence.open` wechselt heute selbst auf die Route `chat` (`ui/shell/workspace.svelte.ts`, `open`). Nach dem Nachstellen im Bericht von M (Antrag 6, Schritt 3) ist die Route also auch beim Öffnen aus der Bibliothek `chat`. Ob die Bedingung allein W3 behebt, ist vor dem Bau zu klären.
