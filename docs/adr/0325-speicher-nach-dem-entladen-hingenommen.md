# 0325: Speicher nach dem Entladen hingenommen

- **Datum:** 2026-12-26 (Entscheidung des Inhabers vom selben Tag)
- **Status:** angenommen

## Kontext

Nach dem Entladen von Embedder und Reranker (F-O19, ADR 0245) behält die App auf macOS rund 550 bis 680 MB statt 194 MB vor dem ersten Laden; der Leerlauf nach O19 (f) liegt damit über dem Ziel von 500 MB (ADR 0007). Ursache ist der Allokator, kein Fehler im Code: Ein Programm ohne App zeigt nach dem Fallenlassen 440 bis 460 MB statt 4 MB, `vmmap` meldet in der malloc-Zone 622 MB resident bei 9,8 MB belegt, `malloc_zone_pressure_relief` gibt nichts zurück. Über mehrere Runden wächst der Wert nicht. Nachweis: Branch `mac-reload-speed`, Abschnitt „Nacharbeit B1“ in `app/BERICHT.md`, Rohdaten `~/ragoxide-mess/b1/`.

## Betrachtete Optionen

1. Arena von ONNX Runtime aus und mimalloc kurz messen, das Bessere umsetzen, sonst hinnehmen.
2. mimalloc als globalen Allokator fest einbauen.
3. Embedder und Reranker in einem eigenen Prozess, Entladen beendet ihn.
4. **Hinnehmen und dokumentieren (gewählt).**

## Entscheidung

Option 4 (Inhaber, 2026-12-26).

## Folgen

- Der Leerlauf von rund 600 MB nach dem Entladen wird im Handbuch und in `app/README.md` (Speicher und Entladen, O43) genannt; O19 und O48 berichten den Abstand zu 500 MB mit dieser Ursache.
- F-O16 (3) bleibt Kandidat für später, mit den Wegen aus den Optionen 1 bis 3.
