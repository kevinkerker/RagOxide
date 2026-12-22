# 0300: macOS zuerst bis zum Release, Windows danach

- **Datum:** 2026-12-22 (Entscheidung des Inhabers vom selben Tag)
- **Status:** angenommen, ändert die Reihenfolge aus [0002](0002-zielhardware-und-betriebssysteme.md) und [0056](0056-mindestanforderung-16-gb.md); ergänzt [0298](0298-tests-auf-macos-testdaten-in-windows-form.md)

## Kontext

Phase 1 zielte nach ADR 0002 und 0056 auf Windows, macOS sollte in Phase 3 folgen. Entwickelt wird seit Dezember 2026 fast nur noch auf einem MacBook (Apple Silicon, M6, 32 GB). Kriterien, die nur unter Windows prüfbar sind (Installer, WebView2, Pipe-Rechte, Job-Objekt, Messungen auf dem Referenzgerät), blockieren Abnahmen, und Paket O war auf einen Windows-Installer ausgelegt.

## Betrachtete Optionen

1. **macOS zuerst bis zum Release, Windows danach (gewählt).**
2. Weiter Windows zuerst, Mac nur als Entwicklungsrechner.
3. Beide Plattformen gleichzeitig bis zum Release.

Für den Umgang mit den Windows-Kriterien: (a) zurückstellen, CI Windows und Mac (gewählt); (b) zurückstellen, CI nur Mac; (c) vor dem Weiterbau Mac-Fassungen aller Kriterien schreiben.

## Entscheidung

Option 1 mit (a) (Inhaber, 2026-12-22).

- **Referenzgerät** für Messungen und Hardware-Stufen auf dem Mac ist das MacBook Pro M6 mit 32 GB. Die Stufengrenzen (z. B. 16 GB) bleiben.
- **Kriterien, die nur unter Windows prüfbar sind,** bleiben in den Abnahmen stehen und gelten als „Phase Windows“; ein Prüfer vergibt für sie bis dahin „ZURÜCKGESTELLT (Windows, ADR 0300)“ statt FAIL. Wo ein Kriterium eine Plattformeigenschaft schützt, die es auch auf macOS gibt (Rechte des Kanals, Ende von Kindprozessen, Sperren, Pfade, Beenden beim Abmelden), bekommt es vor der Abnahme des betroffenen Pakets eine macOS-Fassung.
- **CI** baut weiter auf `windows-latest` und zusätzlich auf `macos-latest`, damit beide Plattformen nicht auseinanderlaufen.

## Folgen

- Paket O verdrahtet zuerst plattformneutral; die Paketierung wird für macOS festgelegt (ADR 0302), die Windows-Paketierung (WebView2, VC++-Laufzeit, Installer) wartet auf die Phase Windows.
- Das Antwortmodell läuft auf dem Mac mit Metal (ADR 0301).
- Die in ADR 0298 für Phase 3 notierten Lücken werden für das Mac-Release nötig: Ende der Kindprozesse ohne Job-Objekt (`kb-llm`, `kb-parse`), Sperre in `open_exclusive` unter unix, Aufräumen alter Arbeitsordner in `kb-parse`.
- Messkriterien (z. B. J04, Zeiten in I und F) werden auf dem Referenzgerät dieses ADR gemessen; Windows-Werte kommen in der Phase Windows hinzu.
