# 0260: Lehnt der Speicher eine einzelne Datei ab oder ist sie nicht lesbar, ist das ein Fehler der Datei

- **Datum:** 2026-12-12
- **Status:** angenommen; ergänzt durch [0295](0295-abgelehnter-erster-datensatz-laesst-alte-fassung-stehen.md) (alte Fassung bleibt, wenn schon der erste Datensatz abgelehnt wird)

## Kontext

Die Festlegung F2 in `docs/abnahme-kb-ingest.md` nimmt `Error::InvalidInput` aus `Store` oder `Index` „zu den Daten genau eines Dokuments“ vom Ende des Aufrufs aus, mit dem Beispiel einer nicht endlichen Box (`save_content`, `Index::add`). Lehnte `upsert_document` einen Datensatz mit `InvalidInput` ab, beendete H dagegen den ganzen Aufruf (`docs/pruefung/kb-ingest.md`, erster Durchgang, O1). Offen war auch, ob ein Lesefehler einer einzelnen Datei während eines Laufs als Fehler der Datei zählt.

## Betrachtete Optionen

1. **Fehler der Datei (gewählt, Empfehlung des Prüfers):** Die Datei endet als `Failed` mit Grund, der Lauf geht weiter. Nur Fehler von Speicher und Index, die keine einzelne Datei betreffen, beenden den Aufruf. F2 wird präzisiert.
2. **Wie ein Fehler des Speichers:** Der Aufruf endet, wie heute bei `upsert_document`.
3. **Abbruch nach zehn Dateifehlern in Folge:** schützt vor einem Speicher, der alles ablehnt; neue Regel ohne Vorbild im Vertrag.
4. **Offen lassen.**

## Entscheidung

Option 1 (Inhaber, 2026-12-12).

## Folgen

- F2 sagt: `Error::InvalidInput` aus `upsert_document`, `save_content` oder `Index::add` zu genau einer Datei und Ein- und Ausgabefehler beim Lesen einer Datei sind Fehler dieser Datei. Sie endet als `Failed` mit der Kategorie und dem Grund; der Lauf geht weiter. Alle übrigen Fehler von Speicher und Index (darunter `Store`, `Index`, `StorageFull`) beenden den Aufruf.
- Lehnt der Speicher schon den Datensatz der Datei ab, kann er auch keinen Datensatz `Failed` halten. Dann bekommt die Datei Ereignis und Ergebnis `Failed { kind: InvalidInput }` ohne eigenen Datensatz, wie bei einer Kollision der Kennung (H14).
- H22 prüft den Fall `upsert_document` mit `InvalidInput` als Fehler der Datei. Die Gegenprobe P10 des Prüfers kehrt sich damit um.
