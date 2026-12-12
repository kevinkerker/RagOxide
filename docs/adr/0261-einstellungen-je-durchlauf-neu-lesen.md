# 0261: Paket H liest Ordner und Ausschlüsse zu Beginn jedes Durchlaufs neu

- **Datum:** 2026-12-12
- **Status:** angenommen

## Kontext

Der Vertrag sagt: „A running `watch` keeps the scope it started with; after the user changes folders or exclusions, the caller restarts it“ (Rustdoc `Ingestor` in `kb-core/src/traits.rs`). H hält sich daran (H36). Die Folge zeigt der Befund V5 (`docs/pruefung/kb-ingest.md`, erster Durchgang, P9): `watch` streicht in seinem ersten Abgleich einen veralteten Ausschluss aus den Einstellungen, behält ihn aber im eigenen Umfang. Eine danach an diesem Pfad angelegte Datei liest das laufende `watch` nicht ein, obwohl die Oberfläche keinen Ausschluss mehr zeigt. Dasselbe gilt für spätere Abgleiche innerhalb von `watch` (verlorene Meldungen, stündlicher Abgleich nach ADR 0177, wieder verfügbare Ordner).

## Betrachtete Optionen

1. **Je Durchlauf neu lesen (gewählt, Empfehlung des Prüfers):** H liest die Einstellungen zu Beginn jedes Durchlaufs, nie mitten in einem.
2. **Sofort per Ereignis:** Die App meldet geänderte Einstellungen über einen Kanal an H. Ändert den Vertrag.
3. **Die App startet `watch` neu:** heute schon nach Änderungen durch den Nutzer; deckt das Streichen durch H selbst nicht ab.
4. **Erst nach Neustart der App wirksam.**

## Entscheidung

Option 1 (Inhaber, 2026-12-12).

## Folgen

- Ein Durchlauf ist jeder Abgleich: jedes `sync` und jeder Abgleich, den `watch` startet (der erste, nach verlorenen Meldungen nach F9, der stündliche nach ADR 0177, der eines wieder verfügbaren Ordners). Zu seinem Beginn liest H Ordner und Ausschlüsse aus `Store::settings`. Bis zum nächsten Durchlauf gilt dieser Umfang, auch für einzelne Dateiereignisse.
- Eine Änderung der Einstellungen wirkt damit spätestens beim nächsten Durchlauf von `watch`. Die App startet `watch` nach Änderungen des Nutzers weiterhin neu, damit sie sofort wirken.
- Der Satz im Vertrag „A running `watch` keeps the scope it started with“ passt dann nicht mehr. Er ändert sich mit `kb-core` Fassung 13 zusammen mit dem Rustdoc von `watch` (K66, [0281](0281-watch-wirkt-ab-dem-naechsten-durchlauf.md)).
- H36 in `docs/abnahme-kb-ingest.md` wird angepasst; H braucht dafür Nacharbeit und einen Test.
