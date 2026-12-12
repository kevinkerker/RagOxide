# 0273: Der zitierte Absatz darf im Block „Jetzt an dieser Stelle“ unmarkiert als Nachbar stehen

- **Datum:** 2026-12-12
- **Status:** angenommen, ergänzt [0222](0222-veraltete-quelle-jetzt-an-dieser-stelle.md)

## Kontext

M38 (1) in `docs/abnahme-ui-viewer.md` prüft eine Word-Datei, in deren neuem Stand vor der zitierten Stelle ein Absatz eingefügt ist. Markiert ist der Absatz am Index des Ankers, und „der zitierte Text erscheint nur im ersten Block“. Nach F-M5 zeigt ein Text-Ausschnitt aber ein Element davor und danach. Der zitierte Absatz steht nach der Einfügung direkt hinter der markierten Stelle und erscheint damit im zweiten Block als unmarkierter Nachbar (`docs/pruefung/ui-viewer.md`, zweiter Durchgang, Auslegungen und Frage 2).

## Betrachtete Optionen

1. **Unmarkierter Nachbar erlaubt (gewählt):** Die Spezifikation sagt statt „erscheint nur im ersten Block“: „ist im zweiten Block nicht markiert“.
2. **Keine Nachbarn im Block „Jetzt“:** der zweite Block zeigt nur die Elemente der Anker.
3. **Verschiebung anzeigen:** der zitierte Text wird im neuen Stand gesucht. Widerspricht ADR 0222.
4. **Nachbarn ausgrauen.**

## Entscheidung

Option 1 (Inhaber, 2026-12-12).

## Folgen

- M38 (1) prüft: Markiert ist das Element mit dem Index des Ankers; der zitierte Text ist im zweiten Block nicht markiert. Er darf dort als Nachbar nach F-M5 stehen.
- Der Bau des zweiten Durchgangs erfüllt das schon. ADR 0222 gilt unverändert: M sucht den zitierten Text nicht.
