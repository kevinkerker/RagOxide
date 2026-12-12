# 0282: `kb-core` Fassung 13 kommt nach dem Merge der Welle 2 als ein Paket auf `main`

- **Datum:** 2026-12-12
- **Status:** angenommen, ergänzt [0202](0202-echte-modelle-als-entwicklungsabhaengigkeit-in-paket-i.md) und [0153](0153-kb-core-fassung-11-in-einem-paket-mit-a-und-g.md)

## Kontext

Fassung 13 ändert Stellen in C, D, H und L (Tabelle der Folgen in `docs/abnahme-kb-core.md`). Der Entwurf empfahl, Fassung 13 vor dem Merge der Welle 2 auf `main` zu bringen und die Branches danach anzupassen. Mit ADR 0263 kommen C, D, F und L ohne Warten auf `models-1` nach `main`, H nach seiner Nacharbeit. Nach ADR 0153 baut eine Fassung von `kb-core` die Folgen in Paketen auf `main` im selben Paket nach (Muster K45, K70). Frage K13-9.

## Betrachtete Optionen

1. **Vor dem Merge, Branches anpassen (Empfehlung des Entwurfs):** Fassung 13 jetzt auf `main`, die Stellen je Branch durch einen Bau-Agenten mit eigener Prüfung.
2. **State of the Art, Parallel Change:** Fassung 13a ohne neue Typen jetzt, 13b nach dem Merge; zwei Prüfdurchgänge.
3. **Nach dem Merge (gewählt, ohne Warten auf `models-1`):** Fassung 13 als ein Paket auf `main`, nachdem Welle 2 dort ist. Der Bau-Agent von Fassung 13 ändert die Stellen in C, D, H und L direkt auf `main`, ein Prüfer prüft alles.
4. **Zusammen mit Welle 3:** Fassung 13 erst mit I, J, M, N und O.

## Entscheidung

Option 3 (Inhaber, 2026-12-12), abweichend vom Entwurf ohne Warten auf `models-1` (ADR 0263).

## Folgen

- Reihenfolge: Merge der Welle 2 (C, D, F, L erledigt; H nach Nacharbeit und bestandener Prüfung), dann Bau von Fassung 13 auf `main` mit allen Stellen in C, D, G, H und L, eine unabhängige Prüfung, Commit nach Freigabe. Danach die Nacharbeit von F (Ä3) mit Prüfdurchgang, dann Paket I.
- K70 ist die enge Ausnahme nach dem Muster von ADR 0153 und gilt für C, D, G, H und L. Kein Branch wird angepasst, geprüfter Code wird nur auf `main` und nur nach der Liste geändert.
- Ergänzt ADR 0202: I startet erst nach Fassung 13 und der Nacharbeit von F. Die Bedingung aus ADR 0202 (C und F auf `main`) ist dann erfüllt.
- J, N und O bauen gegen Fassung 13, wenn sie danach starten; sonst ziehen sie nach.
