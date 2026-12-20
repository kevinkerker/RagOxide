# 0258: Zeittests von Paket H messen die Fremdlast und prüfen die Zeit nur bis 50 % CPU

- **Datum:** 2026-12-12
- **Status:** angenommen; ergänzt durch [0293](0293-mcp-zeittest-mit-fremdlast-wie-0258.md) (gilt auch für J04) und durch [0294](0294-h38-unter-der-lastregel-von-0258.md) (gilt auch für H38) und durch [0297](0297-abgelehnter-datensatz-entfernt-alten-failed-h39-unter-lastregel.md) (gilt auch für die 1 s von H39)

## Kontext

H46 in `docs/abnahme-kb-ingest.md` verlangt: Eine zweite Task auf einer Laufzeit mit einem Thread hat keine Lücke über 50 ms, während H auflistet, hasht und die Überwachung einrichtet. Ohne Fremdlast lagen die Lücken bei 24 bis 34 ms. Unter Fremdlast lag schon die Lücke ohne jede Arbeit bei 46 bis 115 ms, mit Arbeit bis 97 ms, und der Test wurde rot (V1).

Die Tests h36 und h39 laufen unter 20 Lastprozessen gelegentlich in ihr Zeitlimit von 15 s nach einem Neustart von `watch` (NB3, 2 von 9 Lastrunden). Ohne Last trat das nie auf. In beiden Fällen ist das Verhalten richtig, nur die Zeitgrenze hält unter Last nicht (`docs/pruefung/kb-ingest.md`, Durchgänge 1 bis 4). Ein Muster dafür ist ADR 0186 (Zielwert von C28 ohne Fremdlast).

## Betrachtete Optionen

1. **Last als Testparameter (gewählt):** Die Zeittests messen die Fremdlast und überspringen die Prüfung der Zeit über 50 % CPU, mit einem Vermerk in der Ausgabe. Die absoluten Werte bleiben (H46: 50 ms).
2. **Relativ zur Leerlauf-Lücke (Empfehlung des Prüfers):** H46 höchstens das Doppelte der Lücke ohne Arbeit, mindestens 50 ms; h36 und h39 mit 30 s.
3. **Zeittests aus der CI nehmen:** nur lokal auf Anforderung.
4. **Minimal:** nur h36 und h39 auf 30 s lockern; H46 bleibt instabil.

## Entscheidung

Option 1 (Inhaber, 2026-12-12).

## Folgen

- Gilt für H46 und die Tests h36 und h39. Jeder misst die Auslastung des Rechners durch andere Prozesse während seiner Messung.
- Bis 50 % gilt die Zeitgrenze wie bisher. Darüber prüft der Test nur das Verhalten (Reihenfolge, Vollständigkeit, kein Doppel) und schreibt in die Ausgabe, dass die Zeitprüfung wegen der gemessenen Last entfiel, mit dem Wert.
- Bei h36 und h39 heißt das: Über 50 % gilt das Zeitlimit von 15 s nicht. Damit der Test nicht hängt, legt der Bau eine Obergrenze fest und nennt sie im README.
- Die Zeitgrenzen gelten damit für einen Rechner ohne nennenswerte Fremdlast, wie bei ADR 0186. Die CI kann eine Zeitprüfung überspringen; der Vermerk zeigt es.
