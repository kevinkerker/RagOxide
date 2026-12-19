# 0297: Ein abgelehnter Datensatz entfernt auch einen alten `Failed`-Datensatz; H39 fällt unter die Lastregel

- **Datum:** 2026-12-19 (Entscheidung des Inhabers vom 2026-12-12)
- **Status:** angenommen, ergänzt [0295](0295-abgelehnter-erster-datensatz-laesst-alte-fassung-stehen.md), [0258](0258-zeittests-mit-fremdlast-als-parameter.md) und [0294](0294-h38-unter-der-lastregel-von-0258.md)

## Kontext

Der sechste Prüfdurchgang von Paket H (`docs/pruefung/kb-ingest.md`, „Sechster Durchgang“) ergab FAIL mit einem geringen Befund und einer offenen Frage.

**B6-1:** Eine Datei hat einen Datensatz `Failed` (etwa `Failed { Parse }`) und wird geändert. Lehnt der Speicher den ersten Datensatz `Queued` mit `InvalidInput` ab, ist das Ergebnis `Failed { InvalidInput }`, aber der alte Datensatz `Failed` bleibt mit der alten Größe stehen. F2 in `docs/abnahme-kb-ingest.md` verlangt „ohne eigenen Datensatz“; die Ausnahme nach ADR 0295 gilt nur für indexierte Dateien. Ursache: H entfernt nach der Ablehnung nur einen Datensatz `Queued` dieses Auftrags. Praktisch ist der Fall sehr selten, weil `kb-store` nur fremde oder relative Pfade und nicht speicherbare Datensätze ablehnt. Im Prüffall U2 bleibt aus demselben Grund ein Datensatz `Indexed` stehen: eine indexierte Datei, bei der sich nur die Zeit geändert hat, und der Speicher lehnt das Speichern ab.

**H39:** Nach dem Abbruch endet `watch` höchstens 1 s später. Der Bau prüft diese Grenze über die Lastregel nach ADR 0258 und lässt sie über 50 % Fremdlast mit Vermerk entfallen. ADR 0258 nennt für die Tests zu H36 und H39 nur das Zeitlimit von 15 s. Gemessen wurden 0,72 bis 0,85 ms, auch bei 91 % Last. Der Prüfer empfiehlt, die 1 s immer hart zu prüfen.

## Betrachtete Optionen

Zu B6-1:

1. **Bau-Fix (gewählt):** Nach der Ablehnung entfernt H auch einen vorhandenen Datensatz `Failed`. Das ist sicher nach F3, denn ein `Failed` hat keine Chunks und keinen Inhalt.
2. **Ausnahme von ADR 0295 erweitern (Empfehlung des Prüfers):** Jeder vorhandene Datensatz, der nicht der eigene `Queued` des Auftrags ist, bleibt unverändert. Kleinste Änderung, aber eine Datei mit altem Fehler behielte einen Fehler, der nicht mehr zu ihr passt.

Zu H39:

1. **Lastregel (gewählt):** Die Grenze von 1 s fällt wie die übrigen Zeitprüfungen unter ADR 0258 und ADR 0294. Über 50 % Fremdlast gibt es einen Vermerk statt der Prüfung. So ist es gebaut.
2. **1 s immer hart (Empfehlung des Prüfers):** Die Grenze hielt auch bei 91 % Last mit unter 1 ms.

## Entscheidung

Zu B6-1 Option 1, zu H39 Option 1 (Inhaber, 2026-12-12).

## Folgen

- Lehnt der Speicher den ersten Datensatz `Queued` einer geänderten Datei mit `InvalidInput` ab und hat die Datei einen Datensatz `Failed`, entfernt H auch diesen. Ergebnis: Ereignis und Ergebnis `Failed { kind: InvalidInput }` ohne Datensatz, wie F2 verlangt.
- Ergänzt ADR 0295: Die Ausnahme gilt weiter nur für indexierte Dateien. Dazu gehört auch der Fall U2 (indexierte Datei, nur die Zeit geändert, Speichern abgelehnt): Der Datensatz `Indexed` bleibt, das Ergebnis ist `Failed { kind: InvalidInput }`.
- F2 und H22 in `docs/abnahme-kb-ingest.md` nennen den Fall. H braucht einen Bau-Fix und einen Test (Prüffall U1 aus dem sechsten Durchgang), das README wird angepasst.
- Ergänzt ADR 0258 und ADR 0294: Die Lastregel gilt auch für die Grenze von 1 s in H39. Bis 50 % Fremdlast gilt sie hart, darüber prüft der Test nur das Verhalten und schreibt den Vermerk mit dem gemessenen Wert.
