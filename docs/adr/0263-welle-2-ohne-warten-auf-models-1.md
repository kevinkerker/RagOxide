# 0263: Welle 2 kommt ohne Warten auf das Release `models-1` nach `main`

- **Datum:** 2026-12-12
- **Status:** angenommen, ersetzt teilweise [0162](0162-release-models-1-vor-abnahme-von-c-und-d.md), ergänzt [0110](0110-branch-je-paket-merge-je-welle.md) und [0202](0202-echte-modelle-als-entwicklungsabhaengigkeit-in-paket-i.md)

## Kontext

Nach ADR 0162 kommt das Release `models-1` vor der Abnahme der Pakete C und D; C40 und D51 prüfen den echten Download daraus. Nach ADR 0110 wird eine Welle nach bestandener Prüfung und dem OK des Inhabers zusammengeführt. Das Release hängt am Inhaber (Projekt-Repo öffentlich, Dateien hochladen) und ist noch nicht angelegt. C, D, F und L sind geprüft, C und D bis auf C40 und D51. H ist in der Prüfung und braucht nach der Fragerunde vom 2026-12-12 Nacharbeit.

An den Merge hängen weitere Schritte: `kb-core` Fassung 13 ändert Stellen in C, D, H und L, die Nacharbeit von F folgt auf Fassung 13, und Paket I startet erst, wenn C und F auf `main` sind (ADR 0202). Dazu kamen am 2026-12-12 neue Meldungen von `cargo deny` zu `serde_json` und `serde` (RUSTSEC-2026-0649, -0650, -0659 und eine zurückgezogene Version von `serde`), die die CI auf allen Branches rot machten.

## Betrachtete Optionen

1. **Jetzt zusammenführen (gewählt):** in der Reihenfolge C (mit festem `serde_json` 1.0.157), Korrektur von `serde`, D, F, L; H zuletzt nach seiner Nacharbeit und einer bestandenen Prüfung. C40 und D51 bleiben auf `main` offen.
2. **Wie bisher:** nur das Geprüfte auf den Branches committen, zusammenführen nach `models-1`.
3. **Welle 2 und 3 zusammen:** ein großer Merge am Ende von Welle 3.
4. **Minimal:** nur die Korrektur von `serde` auf `main`, sonst warten.

## Entscheidung

Option 1 (Inhaber, 2026-12-12).

## Folgen

- Ersetzt ADR 0162 teilweise: C und D kommen vor dem Release nach `main`. C40 und D51 bleiben Abnahmebedingungen; der Prüfer führt sie nach `models-1` auf `main` aus statt auf den Branches. Bis dahin bleiben C und D im Status `pruefung`.
- Ergänzt ADR 0110: Welle 2 kommt in Schritten nach `main`, H getrennt nach seiner bestandenen Prüfung und dem OK des Inhabers.
- Ergänzt ADR 0202: Mit C und F auf `main` wartet Paket I nicht mehr auf `models-1`, sondern auf `kb-core` Fassung 13 und die Nacharbeit von F ([0282](0282-fassung-13-nach-dem-merge-der-welle-2.md)). Die Messungen von I mit echten Modellen brauchen weiter die Modelldateien, nicht das Release.
- Die Merges von C, D, F und L und die Korrektur von `serde` liegen seit dem 2026-12-12 auf `main`.
