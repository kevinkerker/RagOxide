# Patch 0007: calamine 0.39 im Fork von docling.rs

Stand 2026-12-12, zweite Fassung nach der unabhängigen Prüfung (`docs/pruefung/fork-patch-0007.md`: V1, V2, K1). Siebter Patch gegen den Fork von docling.rs, Zweig `ragoxide-patches`, Commit `85bca86131779f28297b281f4c36b8e62e9dc571` (v2.84.2 plus 0001 bis 0006), nach [ADR 0255](../../docs/adr/0255-calamine-luecke-befristet-ausgenommen.md). Anlass ist die Sicherheitsmeldung RUSTSEC-2026-0628 zu `calamine` 0.38: Abstürze und unbegrenzte Speicheranforderungen bei präparierten `.xls`-, `.xlsb`- und `.ods`-Dateien, behoben ab 0.39.0.

| Datei | Thema | Dateien im Patch | Umfang |
| --- | --- | --- | --- |
| `0007-deps-calamine-0.39.patch` | `calamine` 0.38.0 → 0.39.0, Anpassung an die geänderte API, zwei neue und zwei angepasste Tests | `crates/docling/Cargo.toml`, `Cargo.lock`, `crates/docling/src/backend/xlsx.rs`, `crates/docling/src/backend/cfb.rs` | +120 / −16 (davon 96 / 12 Zeilen in Tests) |

Die Patch-Datei ist reiner Text mit LF-Zeilenenden, ohne NUL-Byte, und lässt sich auf `85bca861` anwenden (`git apply --check`). Lizenz wie docling.rs (MIT).

## Anwenden und bauen

```powershell
git clone https://github.com/kevinkerker/docling.rs.git
cd docling.rs
git checkout 85bca86131779f28297b281f4c36b8e62e9dc571
git apply ..\RagOxide\patches\docling-rs\0007-deps-calamine-0.39.patch
cargo test -p docling --lib
```

Zu den Zeilenenden gilt dasselbe wie bei 0003 bis 0006. Zusätzlich: Mit `core.autocrlf=true` (Vorgabe von Git für Windows) scheitern drei Tests des Forks unabhängig von diesem Patch, weil sie Referenzdateien bzw. Quelltext mit CRLF lesen (`boxnote::tests::upstream_sample_matches_groundtruth`, `options_inventory::node_option_objects_declare_every_option` und die Vergleiche mit Referenzdateien). Geprüft wurde deshalb mit LF in allen Testdaten.

## Änderung

- `crates/docling/Cargo.toml`: `calamine = { version = "0.39", features = ["dates"] }`. `Cargo.lock`: `calamine` 0.39.0; neu ist `cfb` 0.16.0 (MIT), auf das `calamine` 0.39 sein eigenes Lesen von OLE-Verbunddateien umgestellt hat. Seine Abhängigkeiten (`fnv`, `uuid`, `web-time`) waren schon im Baum. `calamine` 0.39 verlangt Rust 1.89; der Fork verlangt 1.92, RagOxide baut mit 1.96.
- `crates/docling/src/backend/xlsx.rs`, `bounded_worksheet_range`: `Range::from_sparse` gibt seit 0.39 ein `Result` zurück und lehnt Bereiche über 100 Millionen Zellen ab (`CellLimitExceeded`). Die eigene Grenze des Forks (`DOCLING_RS_SHEET_MAX_CELLS`, Vorgabe 10 Millionen) prüft vorher; der Fehler kann nur kommen, wenn diese Grenze über 100 Millionen gesetzt ist. Dann wird das Blatt wie bei der eigenen Grenze mit einer Warnung übersprungen.
- Test `oversized_used_area_skips_the_sheet_instead_of_allocating` (angepasst): Er prüfte bisher nur ein Blatt mit Werten in `A1` und `XFD1048576` (17 Milliarden Zellen). Das lehnt seit 0.39 auch `calamine` selbst ab, die eigene Grenze des Forks war damit nicht mehr getestet. Neu kommt ein Blatt mit `A1` und `J1048576` dazu (10,5 Millionen Zellen, zwischen der Vorgabe des Forks von 10 Millionen und der Grenze von `calamine` von 100 Millionen); es überspringt nur die eigene Grenze.
- Neuer Test `raised_cell_cap_still_skips_the_sheet_at_calamines_limit`: Grenze auf 10^11 gesetzt, Blatt mit `A1` und `XFD1048576`: Die Umwandlung gelingt, das Blatt hat keine Tabelle. Weil der Test `DOCLING_RS_SHEET_MAX_CELLS` für den ganzen Prozess setzt, laufen die beiden Tests über eine gemeinsame Sperre (`SHEET_CAP_ENV`) nacheinander. Kein anderer Test liest die Variable mit einem Blatt, für das die Grenze eine Rolle spielt.
- Neuer Test `quoted_star_in_a_number_format_is_no_time` (calamine PR #828): 0,25 im Format `#,#00"*"" ms"` ergibt `00* ms`, nicht `06:00:00`.
- `crates/docling/src/backend/cfb.rs`, Test `v4_files_read_like_their_v3_source`: Der Test baut aus einer `.xls` eine Verbunddatei der Version 4 nach, einmal mit dem FAT-Sektor im Kopf, einmal nur in einem DIFAT-Sektor bei leeren Kopf-Einträgen. Die zweite Form schreibt kein Programm ([MS-CFB] 2.5 füllt zuerst die 109 Einträge im Kopf), sie dient nur dazu, den DIFAT-Weg des eigenen Lesers zu erreichen. Das `cfb`-Crate in `calamine` 0.39 lehnt sie ab („DIFAT refers to sector 4294967295“). Für `.xls` in dieser Form prüft der Test deshalb die Datenströme über den eigenen Leser und dass die Umwandlung mit genau diesem Fehler scheitert, statt das Markdown zu vergleichen. Ändert `cfb` sein Verhalten, fällt der Test auf. Die Form mit Kopf-Einträgen und alle anderen Formate (`.doc`, `.ppt`, `.qpw`, `.sdw`) bleiben vollständig geprüft.

### Weitere Änderungen von 0.39 und ihre Folgen

Grundlage: Changelog von `calamine` 0.39.0 und die Stellen im Fork, die `calamine` nutzen (`xlsx.rs`, `xls.rs`, `numfmt.rs`).

| Änderung in 0.39 | Stelle im Fork | Folge |
| --- | --- | --- |
| Fehler-Enums (`XlsError` u. a.) `#[non_exhaustive]`, ungenutzte Varianten entfernt | `xls.rs`: `match` auf `XlsError::Password` mit Auffangzweig | keine |
| `CellErrorType` `#[non_exhaustive]`, neue Varianten (`#SPILL!`, `#CALC!` …, `Other`) | `numfmt.rs::raw_text` nutzt `Display` | neue Fehlerwerte erscheinen mit ihrem Text aus der Mappe; vorher scheiterte bei unbekannten Fehlerwerten das ganze Blatt |
| eigenes CFB-Lesen durch das Crate `cfb` ersetzt, `VbaProject` geändert | `VbaProject` wird nicht genutzt | nur der Test oben |
| `zip` 9.1; Einträge, deren lokaler Kopf nicht zum Zentralverzeichnis passt, werden abgelehnt | Lesen von `.xlsx` und `.xlsb` | eine solche Mappe scheitert jetzt; an den geprüften Dateien kommt das nicht vor |
| Härtung des `.xlsx`-Lesers: Zellbezüge über die Rastergrenze (`XFE1`, `A1048577`), sehr großes `uniqueCount` der gemeinsamen Zeichenketten, Tabellenbereiche | Lesen von `.xlsx` | solche Dateien ergeben einen Fehler statt Absturz oder großer Anforderung |
| Zahlenformate mit `_`, `\` oder `*` in Anführungszeichen (PR #828): 0.38 hielt solche Formate für Datum oder Uhrzeit | Werttyp der Zellen in `.xlsx`, `.xlsb` und `.xls` | **ändert die Ausgabe**: solche Zellen erscheinen jetzt als Zahl im Format statt als falsche Uhrzeit, z. B. 0,25 mit `#,#00"*"" ms"` vorher `06:00:00`, jetzt `00* ms` wie in Excel (neuer Test) |
| Mappen mit Excel-4.0-Makroblatt (`.xlsx`, `.xlsb`) öffnen jetzt, vorher Fehler | Öffnen der Mappe | solche Mappen ergeben jetzt ein Ergebnis statt eines Fehlers |
| `.xlsb`-Formelzellen, deren zwischengespeicherter Wert ein Fehler ist (`#N/A`), sind nicht mehr leer | `.xlsb`-Weg | die Zelle zeigt den Fehlerwert statt nichts |
| umgekehrte `dimension`-Bereiche (`C5:A1`) in `.xlsx` lösten einen Unterlauf aus | Lesen von `.xlsx` | werden gelesen |
| ZIP-Namen werden als Bytes verglichen; ein Eintrag mit Namen, der kein gültiges UTF-8 ist, verhindert das Öffnen nicht mehr | Öffnen von `.xlsx` und `.xlsb` | solche Pakete öffnen jetzt |
| geteilte Formeln, Formeln in `.xls`/`.xlsb`, Zusammenführungen in `.xlsb` | nicht genutzt (der Fork liest zwischengespeicherte Werte) | keine |

Diese Änderungen sind dem Changelog und dem Quelltext entnommen; an Dateien nachgefahren ist nur PR #828 (Test). An den geprüften Dateien (unten) wirkt keine von ihnen.

## Wirkung auf Paket A (`kb-parse`)

### Erreicht eine `.xlsx` die betroffenen Leser?

`kb-parse` prüft vor der Umwandlung, ob der Inhalt zur Endung passt (`content_matches` in `kb-parse/src/convert/mod.rs`, ADR 0133). Die Erkennung ist die von docling.rs (`InputFormat::detect`, `sniff.rs`): eine OLE-Verbunddatei mit dem Datenstrom `Workbook` oder `Book` ist `Xls`, ein ZIP mit `mimetype` für Tabellen `Ods`, ein ZIP mit `xl/workbook.xml` **oder `xl/workbook.bin`** `Xlsx`. Danach wählt docling.rs den Leser nach dem Format; das `Xlsx`-Backend schaltet innerhalb nach dem Inhalt um: Hat das Paket `xl/workbook.bin`, liest es `calamine::Xlsb` (`XlsxBackend::convert`, „extensions lie“).

| Datei, Endung `.xlsx` | Ergebnis vorher und nachher | erreichter Leser von `calamine` |
| --- | --- | --- |
| `.xls` (BIFF8, aus Excel) | `Error::Parse`: „the extension .xlsx names Xlsx, but the content is Xls“ | keiner |
| `.xls`, mit Excels Standardkennwort `VelvetSweatshop` verschlüsselt | ebenso (der Datenstrom `Workbook` bleibt sichtbar) | keiner |
| `.ods` (aus Excel) | `Error::Parse`: „… the content is Ods“ | keiner; docling.rs nutzt für ODS ohnehin einen eigenen Leser, nie `calamine::Ods` |
| `.xlsb` (aus Excel) | wird angenommen und umgewandelt; `Document` ohne Elemente (docling.rs gibt den Tabellen aus `.xlsb` keine Herkunft, `kb-parse` braucht sie für `Anchor::Sheet`) | **`Xlsb`** |
| `.xlsb`, mit `VelvetSweatshop` verschlüsselt | docling.rs entschlüsselt mit dem Standardkennwort und wandelt um; danach scheitert `kb-parse` beim Lesen der ausgeblendeten Zeilen: „xlsx: invalid Zip archive“ (`Error::Parse`) | **`Xlsb`** (vor dem Fehler) |

Der `.xls`-Leser ist von `.xlsx` aus nicht erreichbar: Erkennt docling.rs den Inhalt als `Xls`, lehnt `kb-parse` ab. Erkennt es eine Verbunddatei nicht (kein `Workbook`/`Book`), lässt `kb-parse` sie als mögliche verschlüsselte Office-Datei durch; docling.rs entschlüsselt dann nur ein `EncryptedPackage` (Ergebnis ZIP, also `Xlsx`/`Xlsb`), sonst scheitert das `Xlsx`-Backend, und der zweite Versuch mit dem erkannten Format entfällt, weil die Erkennung nichts liefert (`convert_reporting` in `converter.rs`). Der `.ods`-Leser von `calamine` wird von docling.rs nie benutzt.

Der `.xlsb`-Leser dagegen ist erreichbar, mit einer umbenannten `.xlsb` und mit einer verschlüsselten, deren Kennwort das Standardkennwort ist. Die Meldung nennt für `.xlsb` unter anderem ungeprüfte Indizes der gemeinsamen Zeichenketten und der Funktionstabelle und eine unbegrenzte Rekursion in Formeln. Die Annahme in ADR 0255 („die App unterstützt nur `.xlsx`“) deckte das Restrisiko also nicht ganz; mit 0.39 ist es behoben. Ein Absturz hätte wie dort beschrieben nur den Arbeitsprozess getroffen.

Die Dateien wurden mit Excel 16 aus `kb-parse/testdata/tables.xlsx` gespeichert und umbenannt; Ergebnisse mit dem Prüfprogramm `kb-parse-dump` vor und nach dem Patch gleich.

### Ausgaben vorher und nachher

`kb-parse-dump --trace` (Elemente, Anker, Titel, Sprache, docling-JSON, Herkunft je Element), Stand `85bca861` gegen Stand mit 0007. „Byte-gleich“ gilt nur für diese Dateien: Mappen mit den Merkmalen aus der Tabelle oben (etwa Formate nach PR #828) lesen sich mit 0007 anders.

| Datei | Elemente | Tabellenzellen | Ergebnis |
| --- | --- | --- | --- |
| `kb-parse/testdata/formats.xlsx` | 1 | 26 | byte-gleich |
| `kb-parse/testdata/tables.xlsx` | 17 | 103 | byte-gleich |
| `corpus/documents/de-destatis-grunddaten-krankenhaeuser-2120611257005.xlsx` | 392 | 174 186 | byte-gleich (261 MB Ausgabe) |
| `.xlsb` mit Endung `.xlsx` (siehe oben) | 0 | 0 | byte-gleich |

Dazu `kb-parse-dump` ohne `--trace` an allen 22 `.xlsx`/`.xlsm` unter den Testdaten des Forks: Ausgabe, Fehlermeldung und Rückgabewert in allen 22 gleich (19 erfolgreich; zwei verschlüsselte und eine `.xlsm`, die `kb-parse` nicht annimmt, scheitern vorher wie nachher gleich).

## Regression

| | Basis `85bca861` (README-0006) | mit 0007 |
| --- | --- | --- |
| `cargo test -p docling --lib` | 795 | 797 |
| `cargo test -p docling --tests --no-fail-fast` | 1 102 bestanden, 1 gescheitert | 1 104 bestanden, 1 gescheitert |

Der Fehlschlag ist wie zuvor `pandoc::pandoc_output_matches_the_stored_references` (lokale pandoc-Version 3.8.3). `cargo fmt --all --check` und `cargo clippy -p docling --all-targets -- -D warnings` ohne Befund. Gegenproben:

- eigene Grenze des Forks entfernt (Vorgabe `u64::MAX`): `oversized_used_area_skips_the_sheet_instead_of_allocating` scheitert am Blatt `A1`/`J1048576` (Tabelle statt übersprungen);
- `from_sparse(…).unwrap()` statt des neuen Zweigs: `raised_cell_cap_still_skips_the_sheet_at_calamines_limit` scheitert (Panik);
- mit `calamine` 0.38.0: `quoted_star_in_a_number_format_is_no_time` scheitert (`06:00:00`);
- ohne die Ausnahme in `v4_files_read_like_their_v3_source` scheitert dieser Test mit „DIFAT refers to sector 4294967295“ (erste Fassung).

RagOxide mit dem lokalen Fork (vorübergehende `[patch]`-Sektion, `CARGO_BUILD_JOBS=6`). Die zweite Fassung ändert nur Tests; der Produktionscode ist derselbe wie in der ersten, an der Clippy, die Läufe mit Modellen und `cargo deny` liefen. Ohne Modelle lief `kb-parse` auf beiden Fassungen.

| Lauf | Ergebnis |
| --- | --- |
| `cargo clippy --workspace --all-targets -- -D warnings` | ohne Befund |
| `cargo test -p kb-parse` ohne Modelle (beide Fassungen) | 93 bestanden, 0 gescheitert (22 Einheitentests, 35 `office`, 20 `paged`, 13 `process`, 3 `rules`); 23 „übersprungen“-Zeilen für die Tests, die Modelle brauchen |
| `cargo test -p kb-parse` mit Modellen (`RAGOXIDE_TEST_MODELS_DIR` auf die Kopie `models-v1`) | 93 bestanden, 0 gescheitert, kein „übersprungen“; `tests/paged.rs` 2063 s |
| `cargo deny check` mit einer Kopie von `deny.toml` ohne die Ausnahme | RUSTSEC-2026-0628 nicht mehr gemeldet; `licenses`, `bans`, `sources` ok (`sources` warnt nur, weil der Fork lokal eingebunden war). `advisories` scheitert an Meldungen, die mit `calamine` nichts zu tun haben und auf `main` genauso auftreten: `serde_json` 1.0.154 (RUSTSEC-2026-0649, -0650, -0659) und zurückgezogene `serde`/`serde_core`/`serde_derive` 1.0.229 |

## Nach dem Push in den Fork

1. Den Patch als Commit auf `ragoxide-patches` (über `85bca861`) bringen und pushen.
2. `Cargo.toml` im Wurzelverzeichnis: `rev` der Abhängigkeit `docling` auf den neuen Commit; Kommentar darüber auf „seven fixes“ und die ADRs um 0255 ergänzen.
3. `cargo update -p docling` und prüfen, dass sich in `Cargo.lock` nur die Revision der vier Fork-Crates, `calamine` (0.39.0) und das neue `cfb` 0.16.0 ändern.
4. `deny.toml`: den Block `ignore = [ … RUSTSEC-2026-0628 … ]` samt Kommentar entfernen; Kommentar bei `allow-git` auf „seven fixes“.
5. `patches/docling-rs/README.md`, Abschnitt zum Fork: neuer Commit und Verweis auf diese Datei; `docs/todo.md`: Punkt zu ADR 0255 erledigen.
6. `cargo deny check` bleibt rot, solange die `serde`-Meldungen offen sind (eigene Aufgabe).

## Grenzen und offene Punkte

- `calamine` 0.40.0 ist erschienen; der Patch hebt wie beschlossen nur auf 0.39. 0.39 ist laut Changelog der erste Teil einer Reihe von Härtungen.
- Eine `.xlsb` mit Endung `.xlsx` wird angenommen und ergibt ein leeres `Document` statt eines Fehlers nach ADR 0133. Ob `kb-parse` solche Pakete ablehnen soll (Inhalt `xl/workbook.bin` ohne `xl/workbook.xml`), entscheidet der Inhaber (Befund V4 der Prüfung); damit wäre der `.xlsb`-Leser von `calamine` für RagOxide ganz unerreichbar.
- Der `.xlsb`-Weg des Forks (`convert_xlsb`) ruft `worksheet_range` ohne die eigene Grenze `DOCLING_RS_SHEET_MAX_CELLS` auf; begrenzt ist er nur durch die Grenze von `calamine` (100 Millionen Zellen, unter 0.38 unbegrenzt). Die Prüfung maß an einer 8-KB-`.xlsb` mit Endung `.xlsx` (Werte in `A1` und `CL1048576`, 94 Millionen Zellen) etwa 2,9 GB Spitze im Arbeitsprozess und etwa 7 s, vor und nach dem Patch gleich, Ergebnis ein leeres `Document` (Befund V3). Nicht Teil dieses Patches, Entscheidung des Inhabers.
- Eine mit dem Standardkennwort `VelvetSweatshop` verschlüsselte `.xlsx` (auch die Testdatei `velvet_encrypted.xlsx` des Forks) entschlüsselt docling.rs, `kb-parse` scheitert danach mit „invalid Zip archive“ statt die Mappe zu lesen oder „verschlüsselt“ zu melden. Das Ergebnis ist `Error::Parse` wie für verschlüsselte Dateien verlangt (A56), die Meldung führt aber in die Irre.
- Nicht geprüft: präparierte Angriffsdateien aus der Meldung (es liegen keine vor); Linux, macOS und wasm32; die Python- und Node-Anbindung des Forks.
