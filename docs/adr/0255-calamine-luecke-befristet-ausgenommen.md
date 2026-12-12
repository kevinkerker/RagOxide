# 0255: RUSTSEC-2026-0628 in calamine befristet ausgenommen, Fork wird auf 0.39 gehoben

- **Datum:** 2026-12-05
- **Status:** angenommen, ergänzt [0104](0104-unmaintained-nur-bei-direkten-abhaengigkeiten.md); ergänzt durch [0265](0265-calamine-patch-0007-jetzt-uebernehmen.md)

## Kontext

Seit dem 2026-12-03 meldet `cargo deny` die Lücke RUSTSEC-2026-0628 in `calamine` 0.38.0 (Abstürze und unbegrenzte Speicheranforderung bei präparierten `.xls`-, `.xlsb`- und `.ods`-Dateien, behoben ab 0.39.0). `calamine` kommt nur über den docling-Fork, der `calamine = "0.38"` verlangt; ein Heben auf 0.39 braucht einen Commit im Fork und eine neue Prüfung von Paket A. Gleichzeitig wurde `pin-project-lite` 0.2.17 zurückgezogen. Die CI war dadurch auf `main` und allen Paket-Branches rot, ohne Änderung an unserem Code.

## Betrachtete Optionen

1. **Eigene Empfehlung:** `pin-project-lite` auf 0.2.19; RUSTSEC-2026-0628 befristet in `deny.toml` ausnehmen mit Begründung; den Fork als nächste Aufgabe auf `calamine` 0.39 heben und Paket A erneut prüfen.
2. **Fork sofort heben:** sauber, aber Merge von kb-core Fassung 12 wartet; 0.39 kann Dateien ablehnen, die vorher gelesen wurden.
3. **Nur `pin-project-lite`:** CI bleibt rot, Merge trotzdem.
4. **Warten.**

## Entscheidung

Option 1 (Inhaber, 2026-12-05).

## Folgen

- `deny.toml` nimmt RUSTSEC-2026-0628 mit Begründung aus; die Ausnahme fällt weg, sobald der Fork `calamine` 0.39 nutzt.
- Begründung des Restrisikos: Die App unterstützt nur `.xlsx`; der Parser läuft in einem eigenen Arbeitsprozess, ein Absturz dort endet als `Failed` einer Datei. Ob eine als `.xlsx` benannte BIFF-Datei den `.xls`-Leser erreicht, prüft die Aufgabe zum Fork.
- Aufgabe in `docs/todo.md`: Fork auf `calamine` 0.39, neuer fester Commit in `Cargo.toml`, Prüfung von Paket A mit Parser-Modellen, Ausnahme entfernen.
