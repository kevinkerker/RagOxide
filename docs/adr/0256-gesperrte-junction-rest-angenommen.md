# 0256: Eine gesperrte Junction gilt nach sechs Versuchen als unbekannt, der Rest ist angenommen

- **Datum:** 2026-12-12
- **Status:** angenommen, ergänzt [0175](0175-junctions-folgen-symbolischen-links-nicht.md)

## Kontext

Paket H unterscheidet Junction und symbolischen Link über die Art des Analysepunkts, ohne `unsafe` (H45 in `docs/abnahme-kb-ingest.md`). Es liest die Art mit `junction::get_target` aus dem Crate `junction`. Die Funktion öffnet den Analysepunkt kurz ohne Freigabe für andere. Das weicht von der Festlegung F13 ab, nach der H nur mit Freigabe für andere Programme liest.

Hält ein anderer Prozess die Junction offen, scheitert das Öffnen mit einer Freigabeverletzung. Im ersten Prüfdurchgang wertete H das als symbolischen Link und entfernte die Dokumente dahinter (B2). Seit der Nacharbeit versucht H das Lesen sechsmal und führt die Junction danach als `Unknown`. Die Dokumente darunter bleiben bis zum nächsten Abgleich.

Es bleibt ein Rest: Ein anderes Programm, das die Junction selbst öffnet oder löscht, scheitert selten an H. Im Test scheiterten 99 von 42.939 fremden Öffnungen (0,23 %). Lesen und Auflisten durch die Junction wurden nie behindert (`docs/pruefung/kb-ingest.md`, zweiter und vierter Durchgang, F13).

## Betrachtete Optionen

1. **Rest annehmen (gewählt, Empfehlung des Prüfers):** wie gebaut. Kurz exklusiv öffnen, sechs Versuche bei einer Freigabeverletzung, danach `Unknown`. Das Crate `junction` bleibt.
2. **State of the Art:** den Analysepunkt über die Windows-API mit allen Freigaben öffnen und die Art mit `FSCTL_GET_REPARSE_POINT` lesen, so wie robocopy und Everything. Braucht eine begründete Ausnahme vom Verbot `unsafe`; `junction` entfiele.
3. **Disruptiv:** Junctions gar nicht folgen. Kippt ADR 0175 und die Folge-ADRs 0188 bis 0194.
4. **Minimal:** 20 statt 6 Versuche. Seltener `Unknown`, aber längere Sperren für andere Programme.

## Entscheidung

Option 1 (Inhaber, 2026-12-12).

## Folgen

- F13 in `docs/abnahme-kb-ingest.md` bekommt eine Ausnahme für das Lesen der Art einer Junction. Der Rest ist damit kein Mangel mehr.
- Eine Junction, deren Art nach sechs Versuchen nicht lesbar ist, gilt als `Unknown`: wie ein nicht lesbares Verzeichnis. Die Dokumente darunter bleiben, der nächste Abgleich versucht es erneut. Ihr Ziel sperrt sie für andere Einträge ([0259](0259-unbekannte-junction-sperrt-ihr-ziel.md)).
- Das Crate `junction` bleibt; der Vorschlag V8 des Prüfers (Crate entfernen) entfällt. Das README von H nennt den Rest als bekannte Grenze.
- Treten Sperren im Betrieb spürbar auf, ist Option 2 der Weg. Dafür braucht es ein neues ADR.
