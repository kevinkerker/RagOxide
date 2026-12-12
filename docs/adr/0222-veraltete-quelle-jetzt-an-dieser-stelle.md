# 0222: Eine veraltete Quelle zeigt den zitierten Text und darunter „Jetzt an dieser Stelle“ an denselben Ankern

- **Datum:** 2026-12-05
- **Status:** angenommen, ergänzt [0047](0047-zitatmarke-zeigt-geaenderte-quelle.md) und [0038](0038-dokumentansicht-ausschnitt-mit-lageplan.md); ergänzt durch [0267](0267-sprungziel-bei-veralteter-quelle.md) und [0273](0273-zitierter-absatz-als-nachbar-im-block-jetzt.md)

## Kontext

ADR 0047 regelt, dass eine geänderte Quelle erkannt und an der Marke gezeigt wird, nicht aber, was die Dokumentansicht dann zeigt. Es gibt zwei Fälle: (a) Die Datei ist geändert und noch nicht neu eingelesen; der gespeicherte Inhalt passt noch zum Zitat, die Bytes der Datei sind neu. (b) Die Datei ist neu eingelesen; Inhalt und Bytes sind neu, die Anker des Zitats stammen vom alten Stand. Die Designstudie (Variante 2, ADR 0038) zeigt zwei Blöcke untereinander, den zitierten Text und „Jetzt an dieser Stelle“; in ihrem Hinweis 5 erwägt sie, den zitierten Text im neuen Stand zu suchen. Die Frage stand als M-4 in `docs/abnahme-ui-viewer.md`.

## Betrachtete Optionen

1. Wie der Entwurf: der zitierte Text gestrichelt, darunter „Jetzt an dieser Stelle“ mit dem heutigen Stand an denselben Ankern.
2. **Empfehlung des Projektmanagers:** den zitierten Text im neuen Stand suchen und ihn an der gefundenen Stelle markieren oder sagen, dass er nicht mehr vorkommt.
3. Nur der zitierte Text und ein Hinweis, das Dokument ohne Markierung.
4. Beides aus 1 und 2 untereinander.

## Entscheidung

Option 1 (Inhaber, 2026-12-05), nicht die Empfehlung.

## Folgen

- Die Ansicht zeigt im Rahmen „veraltet“ zuerst den zitierten Text gestrichelt und darunter „Jetzt an dieser Stelle“: dieselben Anker, unverändert, auf den heutigen Stand angewandt (bei PDF und Bild die Bytes aus `document_file`, bei den übrigen Formaten der neu eingelesene Inhalt). M sucht den zitierten Text nicht und vergleicht ihn nicht mit dem Text an den Ankern.
- Dass dieselben Anker nach einer Änderung auf anderen Text zeigen können, ist hingenommen; ein Satz unter dem zweiten Block sagt es.
- Den Zusatz der Studie „steht so nicht mehr im Dokument“ übernimmt die Ansicht nicht, weil sie ohne Suche nicht weiß, ob der Text noch dasteht. Der erste Block heißt „Zitiert bei der Antwort“ und sagt nur, dass die Datei seitdem geändert wurde.
- Zeigt ein Anker im heutigen Stand ins Leere (Seite, Element, Blatt oder Folie fehlt), steht an seiner Stelle ein Satz statt eines Fehlers. Ist der neue Inhalt nicht eingelesen, entfällt der zweite Block; ist die Datei nicht lesbar, zeigt er die Lesefassung.
- Die Einzelheiten stehen als F-M23 in den Kriterien von M, geprüft in M36 bis M38 und M42 mit Gegenproben in M61. Fall (a) bleibt bei Textformaten unerkannt, weil M dort `document_file` nicht ruft (M38).
