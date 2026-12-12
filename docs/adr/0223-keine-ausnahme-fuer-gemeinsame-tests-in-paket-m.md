# 0223: Paket M ändert die gemeinsamen Tests nicht und behält `mark` und die Namen des Platzhalters

- **Datum:** 2026-12-05
- **Status:** angenommen, ergänzt [0114](0114-enge-ausnahmen-vom-eigenen-verzeichnis.md) und [0178](0178-ausnahme-fuer-gemeinsame-tests-in-paket-l.md); ergänzt durch [0270](0270-freigaben-ausserhalb-des-umfangs-von-paket-m.md) (Korrektur eines Tests in `ui/e2e/frame.spec.ts`)

## Kontext

`ui/shell/App.test.ts`, `ui/e2e/frame.spec.ts` und `ui/chat/e2e/chat.spec.ts` prüfen Texte, Namen und ein `mark`-Element des Platzhalters der Dokumentansicht. ADR 0178 kündigt in den Folgen an, dass Paket M in Welle 3 dieselben gemeinsamen Testdateien ändert wie Paket L; beschlossen war das nicht. Die Tests von K in `ui/chat/e2e/chat.spec.ts` bleiben in jedem Fall gesperrt. Die Frage stand als M-5 in `docs/abnahme-ui-viewer.md`.

## Betrachtete Optionen

1. **Empfehlung des Projektmanagers:** keine Ausnahme; jede Markierung ist ein `mark`-Element, Texte und Namen des Platzhalters bleiben, in jsdom zeigt M eine Lesefassung mit `mark`.
2. Enge Ausnahme nach dem Muster von ADR 0114 und 0178 für genau die Tests in `ui/shell/App.test.ts` und `ui/e2e/frame.spec.ts`.
3. Ausnahme wie 2 und zusätzlich für `ui/chat/e2e/chat.spec.ts`.

## Entscheidung

Option 1 (Inhaber, 2026-12-05).

## Folgen

- M ändert `ui/shell/App.test.ts`, `ui/e2e/frame.spec.ts` und `ui/chat/e2e/chat.spec.ts` nicht; deren Tests laufen mit M unverändert grün (M65 der Kriterien von M).
- Jede Markierung ist ein `mark`-Element mit dem Text der Stelle, bei Seiten als Fläche über der Box, bei `found` mit der Klasse `found`. Die Texte und Namen, die diese Tests prüfen, bleiben.
- Die Ankündigung in ADR 0178 (Folgen, letzter Punkt) gilt nicht. Eine Reihenfolge beim Zusammenführen dieser Dateien zwischen L und M ist damit nicht mehr nötig; M startet nach dem Zusammenführen von L und hält dessen Fassung der Tests grün.
- Scheitert der Bau an einer Zusicherung dieser Tests, steht das im Bericht, und es folgt eine neue Fragerunde; M ändert die Tests nicht selbst.
