# 0264: Excel-Binärmappen (`.xlsb`) werden eingelesen

- **Datum:** 2026-12-12
- **Status:** angenommen, ersetzt teilweise [0133](0133-falsche-dateiendung-ist-ein-fehler.md); ergänzt durch [0286](0286-xlsb-als-eigenes-format-in-fassung-13.md) (`DocumentFormat::Xlsb` in Fassung 13)

## Kontext

Die App liest nur `.xlsx` (`DocumentFormat::from_path` in `kb-core`). docling.rs fasst `.xlsx` und `.xlsb` aber unter einem Eingabeformat zusammen und wählt den Leser nach dem Inhalt. Eine Binärmappe mit der Endung `.xlsx` erreicht so den `.xlsb`-Leser von calamine und ergibt heute ein `Document` ohne Elemente statt eines Fehlers. Das widerspricht ADR 0133. Der `.xlsb`-Weg des Forks hat außerdem keine eigene Zellgrenze; eine 8-KB-Datei mit 94 Millionen Zellen lief ungebremst durch (`docs/pruefung/fork-patch-0007.md`, V3 und V4).

## Betrachtete Optionen

1. **`.xlsb` unterstützen (gewählt):** eine Binärmappe, auch mit der Endung `.xlsx`, wird eingelesen. Neues Format mit eigener Zellgrenze, Tests und Dateien im Korpus.
2. **Per Inhalt ablehnen (Empfehlung des Prüfers):** eine ZIP mit `xl/workbook.bin` unter `.xlsx` ergibt `Error::Parse` nach ADR 0133; der `.xlsb`-Leser wird unerreichbar.
3. **Allgemein:** das Format immer aus den ersten Bytes bestimmen statt aus der Endung.
4. **So lassen:** leeres `Document`, als Grenze im README.

## Entscheidung

Option 1 (Inhaber, 2026-12-12).

## Folgen

- Ersetzt ADR 0133 teilweise: `.xlsx` und `.xlsb` meinen beide eine Excel-Mappe. Eine Binärmappe mit der Endung `.xlsx` wird eingelesen wie eine mit `.xlsb`, nicht abgelehnt. Für alle übrigen Formate gilt ADR 0133.
- Die Endung `.xlsb` kommt zu den unterstützten Endungen. Dafür ändert sich `DocumentFormat::from_path` in `kb-core`; ob als eigene Variante oder unter `Xlsx`, klärt der Änderungsantrag. Die Anker sind die von Excel (Blatt, Zellbereich; ADR 0010).
- Der Fork bekommt im `.xlsb`-Weg dieselbe Zellgrenze wie im `.xlsx`-Weg (V3), als eigener Patch auf calamine 0.40 ([0265](0265-calamine-patch-0007-jetzt-uebernehmen.md)).
- Paket A bekommt Tests und Dateien im Korpus (`.xlsb` und `.xlsb` mit der Endung `.xlsx`). Die Liste der Formate in der Oberfläche nennt `.xlsb`; die Dokumentansicht zeigt eine Binärmappe wie eine Excel-Mappe.
- Die Arbeit ist ein eigenes Paket „xlsb und calamine 0.40“ (`docs/todo.md`).
