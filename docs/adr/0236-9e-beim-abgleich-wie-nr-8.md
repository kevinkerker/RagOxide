# 0236: `kb-eval` wertet Treffer in 9E beim Abgleich wie Treffer in Nr. 8

- **Datum:** 2026-12-05
- **Status:** angenommen

## Kontext

Das Korpusdokument 9E (`de-zenodo-10409864-mustervertrag-datennutzung-v3-tracked-changes`) wiederholt den Vertrag von Nr. 8 (`de-zenodo-10409864-mustervertrag-datennutzung-v3`) mit 21 Einfügungen und 11 Löschungen und trägt keine Belege, wird aber eingelesen (`corpus/README.md`, „Bekannte Zweifel“). Findet die Suche bei de-14, de-15 oder de-16 die Stelle in 9E, zählt das nach den Abgleichsregeln des Katalogs als nicht gefunden. Die Frage stand als N-11 in `docs/abnahme-kb-cli-eval.md` (Widerspruch W11).

## Betrachtete Optionen

1. **Eigene Empfehlung:** `kb-eval` behandelt 9E beim Abgleich als gleichwertig zu Nr. 8 nach denselben Ankerregeln; feste Zuordnung im Code, im README und im Ergebnis genannt, Treffer in 9E im Ergebnis gekennzeichnet; der Katalog bleibt unverändert.
2. **State of the Art:** Der Katalog führt die Stellen in 9E als weitere Belegstellen derselben `part`, nach Prüfung am Original; Änderung am abgenommenen Katalog (ADR 0005).
3. **Minimal invasiv:** nichts tun; bis zu drei Fragen (6,8 Prozentpunkte) gelten als nicht gefunden, obwohl die Stelle stimmt.
4. **Disruptiv:** 9E nicht einlesen; die Messung prüft nicht mehr den Umgang mit fast gleichen Dokumenten.

## Entscheidung

Option 1 (Inhaber, 2026-12-05).

## Folgen

- Die Regel gilt für Treffer der Suche und für Zitate („Zitat auf Belegstelle“, ADR 0227).
- Eine Sonderregel im Code von `kb-eval`; eine Stelle, die gerade in 9E geändert ist, zählt als Fund, obwohl ihr Text abweichen kann.
- `corpus/` bleibt unverändert.
