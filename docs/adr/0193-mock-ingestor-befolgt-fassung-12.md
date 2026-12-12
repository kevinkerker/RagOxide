# 0193: Der `MockIngestor` befolgt die Regeln von Fassung 12

- **Datum:** 2026-12-05
- **Status:** angenommen

## Kontext

Der Änderungsantrag in `docs/abnahme-kb-ingest.md` lässt den `MockIngestor` unverändert. Das Muster von K42 und K43 verlangt dagegen, dass Mock und Vertrag sich gleich verhalten; seine Nichtbeachtung führte zu ADR 0185. Heute ist `MockFiles` eine flache Tabelle nach `path_key` mit einer Menge von Verzeichnissen und einer Menge nicht erreichbarer Ordner, ohne Baum, Attribute und Links (`kb-core/src/mock/files.rs:22-32`), und der `MockIngestor` filtert die Liste nur (`kb-core/src/mock/pipelines.rs:342-358`). Die Aufwände unten sind eigene Schätzungen ohne Messung (`docs/abnahme-kb-core.md`, Fassung 12, Entscheidung K12-6).

## Betrachtete Optionen

1. **Empfehlung:** Der Mock befolgt die Teile a bis f. `MockFiles` bekommt Attribute, Links, Junctions und Laufwerksstämme, der `MockIngestor` einen Durchlauf mit dem Verfahren in Runden. Aufwand rund 150 bis 250 Zeilen in `files.rs`, 200 bis 350 in `pipelines.rs` und 600 bis 1.000 Zeilen Tests. Folge: Der Mock bleibt Referenz für H (H49, H50), aber die Regeln für Junctions sind zweimal gebaut.
2. **State of the Art:** Der Mock befolgt die Teile a, c, d, e und f, aber kennt keine Links; dass er Links und Junctions nicht nachbildet, steht als dokumentierte Vereinfachung in seinem Rustdoc, wie bisher die gemeinsame Warteschlange. Aufwand rund 80 bis 120 Zeilen und 250 bis 400 Zeilen Tests. Folge: K50 wird nur am Rustdoc und in H45 geprüft.
3. **Minimal invasiv:** Mock unverändert, wie im Antrag. Aufwand nur Rustdoc. Folge: Der Mock weicht dann auch dort vom Vertrag ab, wo `MockFiles` den Fall schon heute darstellen kann (eine `~$`-Datei ergibt beim Mock `Failed` mit `Parse`, ein Name ohne gültiges Unicode einen Datensatz); das widerspricht dem Muster von K42 und K43, dessen Nichtbeachtung zu ADR 0185 führte.
4. **Disruptiv:** Gemeinsame Vertragstests in `kb-core` (Feature `mock`) über eine kleine Schnittstelle zum Anlegen von Dateien, die der Mock mit `MockFiles` und H mit echten Temp-Ordnern ausführt. Aufwand rund 1.000 bis 1.500 Zeilen und eine neue öffentliche Testschnittstelle. Folge: Mock und H laufen nachweislich nicht auseinander, aber `kb-core` wächst und H muss die Schnittstelle bedienen.

## Entscheidung

Option 1 (Inhaber, 2026-12-05).

## Folgen

- `MockFiles` bekommt Attribute („versteckt“, „System“, „nur online“), symbolische Links und Junctions mit Ziel sowie Laufwerksstämme samt Ordnern mit eingehängtem Laufwerk. Der `MockIngestor` durchläuft Ordner in die Tiefe nach Namen und entscheidet über Junctions mit dem Verfahren in Runden (ADR 0194); er befolgt die Teile a bis f (K49 bis K54).
- Dokumentierte Vereinfachungen bleiben: Sein `watch` gleicht einmal ab und überwacht dann nichts, rechnet also auch keine Meldungen zurück; sein Schema der Kennungen findet immer eine freie, eine Kollision nach K52 kommt bei ihm nicht vor.
- Die Signatur von `MockIngestor::new` und die bestehenden Methoden von `MockFiles` bleiben; für Bäume ohne Attribute und Verknüpfungen verhält sich der Mock wie bisher, seine Nutzer bleiben ohne Änderung grün (K56).
- Der Mock bleibt Referenz für H (H49, H50); die Regeln für Junctions sind zweimal gebaut, in `kb-core` und in `kb-ingest`.
- Weicht von `docs/abnahme-kb-ingest.md` Fassung 3 ab, wo der Mock unverändert bleibt; Fassung 4 ist angeglichen.
