# 0286: `kb-core` Fassung 13 bekommt das Format `DocumentFormat::Xlsb`

- **Datum:** 2026-12-12
- **Status:** angenommen, ergänzt [0264](0264-xlsb-wird-unterstuetzt.md) und [0274](0274-kb-core-fassung-13-umfang.md)

## Kontext

Nach ADR 0264 werden Excel-Binärmappen eingelesen. Dafür ändert sich `DocumentFormat::from_path` in `kb-core`; ob als eigene Variante oder unter `Xlsx`, ließ ADR 0264 dem Änderungsantrag. Fassung 13 umfasst nach ADR 0274 nur Ä1 bis Ä8. Die Arbeit selbst ist das eigene Paket „xlsb und calamine 0.40“.

## Betrachtete Optionen

1. **Ä9 in Fassung 13 (gewählt):** `DocumentFormat::Xlsb` mit der Endung `.xlsb`, in den Bindings ein neuer Name `"xlsb"`. Das Paket für `.xlsb` baut danach gegen den fertigen Vertrag.
2. **Eigene Fassung 14 mit dem Paket für `.xlsb`:** Vertrag und Umsetzung zusammen; ein Bau- und Prüfdurchgang an `kb-core` mehr.
3. **Intern als `Xlsx`:** `.xlsb` ergibt `Xlsx`, der Parser erkennt die Binärmappe am Inhalt. Kein neuer Name in den Bindings, aber das Format sagt nicht mehr, was die Datei ist.
4. **Format allgemein aus dem Inhalt:** Bestimmung über die ersten Bytes statt über die Endung. Breiter Umbau des Vertrags, der heute die Endung als einzige Zuordnung festlegt.

## Entscheidung

Option 1 (Inhaber, 2026-12-12).

## Folgen

- Ergänzt ADR 0274: Fassung 13 umfasst zusätzlich Ä9, Kriterium K71 in `docs/abnahme-kb-core.md`. Die Variante trägt den Anker von Excel (`Anchor::Sheet`, ADR 0010).
- Ergänzt ADR 0264: Die Frage „eigene Variante oder unter `Xlsx`“ ist beantwortet. Das Paket „xlsb und calamine 0.40“ braucht keinen eigenen Änderungsantrag an `kb-core` mehr.
- Folgen nach der Tabelle in Fassung 13: Parser (A) und Chunker (B) brauchen die Variante in ihren Zuordnungen, die Bibliothek (L) in ihrer Liste der Formate, die Hülle in ihrer Zuordnung der Endungen. Festlegung des Projektmanagers (der Inhaber kann widersprechen): Bis das Paket für `.xlsb` gebaut ist, lehnt A eine Datei mit `Xlsb` mit `Error::Parse` ab, weil der `.xlsb`-Weg des Forks noch keine Zellgrenze hat (`docs/pruefung/fork-patch-0007.md`, V3).
