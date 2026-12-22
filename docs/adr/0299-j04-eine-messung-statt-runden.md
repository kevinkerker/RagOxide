# 0299: J04 wertet eine Messung, keine Runden mehr

- **Datum:** 2026-12-20 (Entscheidung des Bau-Agenten in einer Nachtsession, Bestätigung durch den Inhaber steht aus)
- **Status:** vorgeschlagen, ergänzt [0293](0293-mcp-zeittest-mit-fremdlast-wie-0258.md)

## Kontext

J04 in `docs/abnahme-kb-mcp.md` verlangt, dass der längste Abstand zweier Ticks höchstens 50 ms beträgt, während der Server drei große Anfragen zugleich beantwortet. Der Test `j04_no_call_blocks_the_executor` wertete bisher die beste von bis zu drei Runden (Auslegung 1 im BERICHT von Paket J). Die Runden kamen vor ADR 0293 hinzu, um die Verdrängung durch Fremdlast vom Blockieren des Executors zu trennen. Seit ADR 0293 entfällt die Zeitprüfung oberhalb von 50 % Fremdlast ohnehin. Die Runden lockern die Prüfung damit nur noch bei geringer Last, wo die Spezifikation eine einzige Grenze ohne Wiederholung nennt. Der Prüfbericht `docs/pruefung/kb-mcp.md` (zweiter Durchgang) fragt in K1, ob die Runden aufgegeben werden.

## Betrachtete Optionen

1. **Runden aufgeben, eine Messung werten (gewählt):** entspricht dem Wortlaut von J04. Fremdlast regelt allein ADR 0293.
2. **Runden behalten:** robuster bei Fremdlast knapp unter 50 %, weicht aber vom Wortlaut ab und verdeckt einen gelegentlich blockierenden Aufruf.

## Entscheidung

Option 1. Messung auf dem MacBook (Apple Silicon, 12 Kerne, Test-Profil) mit einer Messung je Lauf, Fremdlast 11–15 % durch einen parallelen Bau: 10/10 grün, längster Abstand 9,4–19,5 ms. Gegenprobe `blocking_call` (120 ms `std::thread::sleep` in `get_document`): 3/3 rot mit 128–144 ms. Mit 12 Lastprozessen (Fremdlast 97 %) entfiel die Zeitprüfung mit Vermerk, der Test war grün.

## Folgen

- J04 misst „alle drei gleichzeitig“ genau einmal. Die Auslegung 1 des BERICHT entfällt.
- Fremdlast knapp unter 50 % kann den Test häufiger rot machen als bisher. Tritt das in der CI auf, ist die Lastgrenze von ADR 0293 neu zu bewerten, nicht die Runden wieder einzuführen.
- Die Messung der Fremdlast in `kb-mcp/tests/common/load.rs` läuft unter macOS über `top` und `ps` (ADR 0298), unter Windows unverändert über die Leistungszähler.
- Die Nummer 0299 wurde auf dem Branch `paket-j-kb-mcp` vergeben. Beim Merge nach `main` ist zu prüfen, ob sie dort inzwischen belegt ist.
