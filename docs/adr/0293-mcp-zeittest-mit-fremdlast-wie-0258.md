# 0293: Der Zeittest J04 misst die Fremdlast und prüft die Zeit nur bis 50 % CPU

- **Datum:** 2026-12-12
- **Status:** angenommen, ergänzt [0258](0258-zeittests-mit-fremdlast-als-parameter.md)

## Kontext

J04 in `docs/abnahme-kb-mcp.md` verlangt: Während J große Anfragen beantwortet, liegen zwischen zwei Ticks einer Task auf derselben Laufzeit höchstens 50 ms. Die Prüfung maß bei Fremdlast von 5 bis 85 % höchstens 22,5 ms mit allen drei Anfragen zugleich. Unter Volllast war der Test 5 von 5 Mal rot (61 bis 142 ms). Schon die Leerlauf-Grundlinie ohne Anfrage lag dort bei 63 bis 116 ms, ohne Last bei 20 bis 25 ms (`docs/pruefung/kb-mcp.md`). Der Bau fragt, ob J04 gegen eine Grundlinie oder nur auf ruhigem Rechner gilt (offene Frage 1) und ob zusätzlich im Release-Profil gemessen wird (offene Frage 3).

## Betrachtete Optionen

1. **Fremdlast messen wie ADR 0258 (gewählt):** Bis 50 % CPU gilt die Grenze, darüber nur das Verhalten mit Vermerk.
2. **Gegen eine gemessene Leerlauf-Grundlinie:** Grenze ist die Grundlinie plus ein Zuschlag. Hängt an einer zweiten Messung, die ebenso schwankt.
3. **Nur auf ruhigem Rechner (`#[ignore]`):** In der CI und unter Last wird nie geprüft.
4. **Zusätzlich im Release-Profil mit 20 ms:** strengere Aussage, aber ein zweiter Bau in Release mit mehr Platz und Zeit.

## Entscheidung

Option 1 (Inhaber, 2026-12-12). Option 4 nicht: Ein Lauf im Release-Profil ist in Phase 1 nicht verlangt. Das beantwortet die offene Frage 3 des Baus.

## Folgen

- J04 misst während seiner Messung die Auslastung des Rechners durch andere Prozesse. Bis 50 % gilt die Grenze von 50 ms. Darüber prüft der Test nur das Verhalten (alle Antworten vollständig und richtig) und schreibt in die Ausgabe, dass die Zeitprüfung wegen der gemessenen Last entfiel, mit dem Wert.
- Ergänzt ADR 0258: Die Regel gilt auch für J04.
- Gemessen wird im Test-Profil ohne Debug-Informationen (ADR 0149). Der Bericht nennt Zeiten und gemessene Last.
