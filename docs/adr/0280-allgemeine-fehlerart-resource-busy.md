# 0280: Eine belegte Datenbank oder Datei ist die allgemeine Fehlerart `ResourceBusy`

- **Datum:** 2026-12-12
- **Status:** angenommen, ersetzt teilweise [0122](0122-nur-ein-prozess-oeffnet-die-datenbank.md); ergänzt durch [0287](0287-resource-busy-nur-bei-sperrverletzungen.md) (Codes in D) und [0288](0288-mcp-bildet-resource-busy-wie-jede-art-ab.md) (Abbildung in J)

## Kontext

Nach ADR 0122 öffnet nur ein Prozess die Datenbank; Paket G meldet einen zweiten Zugriff als `Error::Store` mit einem Text, der sagt, dass die Datenbank in Benutzung ist. Dasselbe meldet G beim zweiten Öffnen im selben Prozess. Die Kommandozeile (Paket N) erkennt den Fall am Text, als Notlösung (N17, F-N14 (4)); die App nennt ihn unter den Startfehlern (F-O5). Paket D erkennt schon, wenn ein anderes Programm eine Modelldatei hält (`kb-hub/src/errors.rs`, `is_in_use`), und meldet das als `Io`. Frage K13-7 in `docs/abnahme-kb-core.md` (Ä5).

## Betrachtete Optionen

1. **Eigene Variante `StoreInUse` (Empfehlung des Entwurfs):** nur für die Datenbank, beim Öffnen durch einen anderen Prozess oder einen zweiten Store im selben Prozess.
2. **Allgemeine Art `ResourceBusy` (gewählt, State of the Art):** wie `std::io::ErrorKind::ResourceBusy` (stabil seit Rust 1.83) und `SQLITE_BUSY`; für die Datenbank und künftig für andere belegte Dateien, etwa eine Modelldatei. Dieselben Folgen wie 1, dazu eine Änderung in D.
3. **Minimal:** keine Variante; der Rustdoc von `Error::Store` legt den Text „in use by another process“ fest.
4. **Wie heute:** Erkennung am Text ohne Zusage.

## Entscheidung

Option 2 (Inhaber, 2026-12-12).

## Folgen

- `kb-core` Fassung 13 bekommt `Error::ResourceBusy(String)` und `ErrorKind::ResourceBusy` (Serde `resource_busy`), die erste neue Variante seit Tor 1. Der Rustdoc sagt: Eine Ressource, die der Aufruf braucht, hält gerade ein anderer; der Halter arbeitet ungestört weiter, und nach seinem Ende geht es wieder. Die Meldung nennt die Ressource.
- Ersetzt in ADR 0122 die Folge, dass G den zweiten Zugriff als `Error::Store` meldet: G meldet `ResourceBusy`, beim anderen Prozess wie beim zweiten Store im selben Prozess, mit unverändertem Text.
- Paket D meldet eine Modelldatei, die ein anderes Programm hält, als `ResourceBusy` statt `Io` (`kb-hub/src/errors.rs`).
- Folgen in den Paketen nach der Tabelle in `docs/abnahme-kb-core.md`, Fassung 13: vollständige `match` in D und H, die Zahl der Kategorien und J28 in J, Liste und Texte der Arten in L, N17 in N, F-O5 in O, G33 in G. N erkennt den Fall an der Art statt am Text, sobald Fassung 13 gilt.
