# 0337: Alle Formate einlesen, die docling.rs kann

- **Datum:** 2027-01-01 (Entscheidung des Inhabers vom selben Tag)
- **Status:** angenommen, Umsetzung nach dem Mac-Release

## Kontext

Die Analyse zu ADR 0334 fand Formate, die docling.rs schon kann und RagOxide nicht einliest (u. a. TXT, ODT, DOC, EPUB, E-Mail). XLSB lehnt der Worker noch ab.

## Betrachtete Optionen

1. Später als eigenes Paket.
2. Nur TXT und ODT.
3. **Alle Formate, die docling.rs kann (gewählt).**
4. Keine weiteren.

## Entscheidung

Option 3 (Inhaber, 2027-01-01).

## Folgen

- Vor der Umsetzung wird die genaue Liste aus der verwendeten docling.rs-Version erhoben; je Format Korpusdatei, Anzeige (Lesefassung, bei ODT/ODP/DOC auch Original über ADR 0335) und Abnahmekriterien.
- Mehr Prüfaufwand; Formate mit schwacher Qualität können nach Messung per eigenem ADR zurückgestellt werden.
