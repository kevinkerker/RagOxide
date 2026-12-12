# Prüfbericht Fork-Patch 0007 (calamine 0.39)

## Erster Durchgang (2026-12-12)

- Commit/Bereich: Fork `kevinkerker/docling.rs`, Zweig `ragoxide-patches`, Basis `85bca86131779f28297b281f4c36b8e62e9dc571`, darauf `0007-deps-calamine-0.39.patch` (im Fork-Worktree `calamine-0.39` noch nicht committet). RagOxide `main` auf `3d06d93`.
- Grundlagen: ADR 0255, `deny.toml`, `docs/abnahme-kb-parse.md` (A37, A40, A56, A66), ADR 0133, Vorbild `docs/pruefung/fork-patch-0006.md`.
- **Gesamturteil: PASS, kein Blocker.** Der Patch erfüllt das Ziel von ADR 0255: RUSTSEC-2026-0628 wird nicht mehr gemeldet. Kein Test kippt, und die Ausgaben von Paket A an Testdaten und Korpus sind byte-gleich. Es gibt vier Vorschläge:
  - V1: README unvollständig, eine übersehene Änderung im Changelog ändert die Ausgabe.
  - V2: Testlücke an der eigenen Zellgrenze des Forks.
  - V3: Der `.xlsb`-Weg hat keine eigene Grenze.
  - V4: `.xlsb` mit Endung `.xlsx` widerspricht ADR 0133. Das war schon vor dem Patch so.

### Geprüfter Stand

| Datei | SHA-256 | Zeilen |
|---|---|---|
| `0007-deps-calamine-0.39.patch` | `ddd145adbfa9770db4cfe855edaea0208ad239b87cb693f6e6d3c897f5c1f8fa` | 117 |
| `README-0007.md` | `7c657928f8216e1b55bee522d24b58c21b9177c55666f7a49e331ac84489abea` | 108 |

Ein Prüfprotokoll `pruefprotokoll-0007.md` gehört nicht zur Lieferung.

Arbeitsweise:
- Alles lief in eigenen Kopien: zwei Fork-Klone mit LF (Basis und gepatcht) und zwei Kopien von RagOxide `main` (Basis und mit vorübergehender `[patch]`-Sektion für alle vier Fork-Crates).
- Jede Kopie hatte ihr eigenes `CARGO_TARGET_DIR`, mit `CARGO_BUILD_JOBS=6`, Rust 1.96.0, Windows 11.
- Eigene Testmappen kamen aus Excel 16 (unsichtbare eigene Instanz, danach beendet).
- Am Repo und an den Worktrees wurde nichts geändert.

## Prüfpunkte

| Nr. | Prüfpunkt | Urteil | Beleg |
|---|---|---|---|
| 1 | Patch = Fork-Diff, minimaler Umfang, Lock nur calamine/cfb | PASS | Siehe 1 unten. |
| 2 | API-Anpassung `from_sparse`, Test in `cfb.rs`, Changelog | PASS mit Vorschlägen V1, V2 | Siehe 2 unten. |
| 3 | Fork-Tests | PASS | Siehe 3 unten. |
| 4 | RagOxide gegen den lokalen Fork | PASS | Siehe 4 unten. |
| 5 | BIFF-Frage | beantwortet, Befund V4 | Siehe 5 unten. |

**1. Patch = Fork-Diff, Umfang, Lock**
- `git apply --check` gegen `85bca861`: rc=0.
- Die Patch-Datei ist gleich `git diff` des Fork-Worktrees (nach Entfernen von CR byte-gleich).
- 0 CR, 0 NUL, `git diff --check` ohne Befund.
- `4 files changed, 51 insertions(+), 4 deletions(-)`; davon 27 Zeilen Testcode (8 in `cfb.rs`, 19 in `xlsx.rs`).
- Fork-`Cargo.lock`: nur `calamine` 0.38.0 → 0.39.0 und das neue `cfb` 0.16.0. Dessen Abhängigkeiten `fnv`, `uuid` und `web-time` waren schon im Baum.
- RagOxide-`Cargo.lock` mit `[patch]` ändert nur:
  - `calamine` 0.39.0,
  - `cfb` 0.16.0 neu (MIT),
  - den Verweis `cfb` → `cfb 0.14.0` beim vorhandenen Nutzer (`infer`/`tauri-utils`),
  - die Quelle der vier Fork-Crates.
- `zip` bleibt bei 9.8.1.

**2. API-Anpassung, Test in `cfb.rs`, Changelog**
- `Range::from_sparse` gibt seit 0.39 `Result` zurück.
- Der neue Zweig überspringt das Blatt mit Warnung, wie es die eigene Grenze schon tut. Keine neue Panik.
- `from_sparse` berechnet die Fläche aus derselben Bounding Box wie der Fork (`sparse_bounds`, Zeilen × Spalten > 100 000 000). Der Zweig wird also nur erreicht, wenn `DOCLING_RS_SHEET_MAX_CELLS` über 10^8 gesetzt ist, wie die README sagt.
- Die Ausnahme im Test `v4_files_read_like_their_v3_source` gilt nur für `.xls` und nur für die Form mit DIFAT-Sektor. Die Ströme dieser Form bleiben über den eigenen Leser geprüft.
- Die Ursache ist im Quelltext von `cfb` 0.16 nachgelesen:
  - Die 109 Kopf-Einträge (`FREESECT`) kommen vor den DIFAT-Sektor.
  - Nur nachfolgende `FREESECT` werden abgeschnitten.
  - Danach kommt „DIFAT refers to sector 4294967295“.
- Die Ausnahme ist also nicht weiter als nötig.
- Changelog-Befund siehe V1.

**3. Fork-Tests**
- `cargo test -p docling --lib`: 796 bestanden, 0 gescheitert, 2 ignoriert. Basis: 795 / 0 / 2.
- `cargo test -p docling --tests --no-fail-fast`: 1 103 bestanden, 1 gescheitert. Basis im selben Lauf: 1 102 / 1.
- Auf beiden Ständen scheitert nur `pandoc::pandoc_output_matches_the_stored_references`; das ist die bekannte Ausnahme.
- Der Vergleich der Testnamen zeigt genau eine Abweichung: `raised_cell_cap_still_skips_the_sheet_at_calamines_limit` ist neu. Kein Test wechselt von grün auf rot.
- `options_inventory` besteht im LF-Klon.
- `cargo fmt --all --check` rc=0.
- `cargo clippy -p docling --all-targets -- -D warnings` rc=0 mit 0 Meldungen.

**4. RagOxide gegen den lokalen Fork**
- `cargo clippy --workspace --all-targets -- -D warnings`: rc=0, 0 Warnungen.
- `cargo test -p kb-parse` ohne Modelle: 93 bestanden, 0 gescheitert (22 Einheitentests, 35 `office`, 20 `paged`, 13 `process`, 3 `rules`); 23 Zeilen „übersprungen“.
- Mit `RAGOXIDE_TEST_MODELS_DIR` auf `models-v1`: 93 bestanden, 0 gescheitert, 0 „übersprungen“; `paged` 1 494,6 s, gesamt 1 564 s.
  - `tests/common/mod.rs` erwartet die Release-Kopie selbst, also den Ordner mit `layout_heron.onnx` usw., und legt je Modell-Eintrag eine Junction an. Der angegebene Ordner passt.
- Vergleich der Ausgaben: siehe den Abschnitt „Vergleich der xlsx-Ausgaben“.
- `cargo deny check`: siehe den Abschnitt „cargo deny“.

**5. BIFF-Frage**
- Der `.xls`-Leser und der `.ods`-Leser von calamine sind mit Endung `.xlsx` nicht erreichbar, der `.xlsb`-Leser schon.
- Einzelheiten unten im Abschnitt „BIFF-Frage“.

## Gegenproben

Die Mutanten liefen in meiner Kopie. Nach jedem Mutanten ist der Diff wieder byte-gleich zum Patch.

| Mutant | erwartet | Ergebnis |
|---|---|---|
| M1: `Some(Range::from_sparse(cells).unwrap())` statt `match` | neuer Test rot | rot: Panik in `xlsx.rs:85`. Zusätzlich scheitert der alte Test `oversized_used_area_skips_the_sheet_instead_of_allocating` im Parallellauf (siehe V2). |
| M2: Ausnahme `if difat && name.ends_with(".xls") { continue; }` entfernt | Test in `cfb.rs` rot | rot: „xlsx_05_table_with_title.xls: parse error: xls: Cfb error: DIFAT refers to sector 4294967295, but sector count is only 6“ |
| M3: eigene Grenze des Forks abgeschaltet (`if false && area > sheet_max_cells()`) | ein Test rot | **grün**, parallel 19/19 und als Einzellauf. Siehe V2. |
| `cargo deny` mit `deny.toml` ohne Ausnahme auf der Basis | RUSTSEC-2026-0628 gemeldet | gemeldet |
| Excel-Anzeige der beiden geänderten Zellen (V1) | zeigt, welche Ausgabe richtig ist | Excel zeigt `00* ms` und `SKU_01 pcs`, genau wie die neue Ausgabe |

## Vergleich der xlsx-Ausgaben

Gemessen mit `kb-parse-dump` (Debug-Build) an 41 Eingaben, Basis gegen gepatcht.

Die Eingaben:
- `kb-parse/testdata/formats.xlsx` und `tables.xlsx`
- `corpus/documents/de-destatis-grunddaten-krankenhaeuser-2120611257005.xlsx`
- alle 22 `.xlsx`/`.xlsm` aus den Testdaten des Forks
- 16 eigene Dateien, davon 13 umbenannte Fremdformate (siehe BIFF-Frage)

Für Testdaten, Korpus und die eigenen Mappen zusätzlich mit `--trace`. Ausgabe, Fehlermeldung und Rückgabewert wurden je Datei verglichen, insgesamt 177 Dateien.

| Datei | Elemente / Zellen | Ergebnis |
|---|---|---|
| `formats.xlsx` | 1 / 26 | byte-gleich, auch mit `--trace` |
| `tables.xlsx` | 17 / 103 | byte-gleich, auch mit `--trace` |
| Destatis-Mappe | 392 / 174 186 | byte-gleich, auch mit `--trace` (261 MB) |
| 22 Dateien des Forks | 19 erfolgreich, 3 scheitern gleich: `min_encrypted.xlsx` „encrypted“, `velvet_encrypted.xlsx` „invalid Zip archive“, `.xlsm` `UnsupportedFormat` | alle byte-gleich |
| eigene `own.xlsx` (Zahlenformate `"SKU_"#,#00" pcs"` und `#,#00"*"" ms"`) | 1 / 9 | **2 Zellen anders**: `06:00:00` → `00* ms`, `12:00:00` → `SKU_01 pcs`. Neu ist richtig (Excel-Anzeige), vorher ein falsch erkanntes Datum (V1). |
| `.xlsb` als `.xlsx` (eigene und `xlsb-tables` des Forks) | 0 / 0 | `Document` gleich; das docling-JSON bei `own_xlsb` ändert sich ebenso (`06:00:00` → `0.25`) |
| `far96_xlsb.xlsx` (Werte in A1 und CR1048576, 100,7 Mio. Zellen) | 0 / 0 | `Document` gleich; docling-JSON: vorher 2 Tabellen, jetzt keine (Grenze von calamine) |
| `far90.xlsx`, `far96.xlsx` | 0 / 0 | byte-gleich (eigene Grenze von 10 Mio.) |

Die Aussage der README „byte-gleich“ stimmt für die dort genannten Dateien. Sie gilt aber nicht allgemein (V1).

## cargo deny

Gelaufen mit einer Kopie von `deny.toml` ohne den `ignore`-Block.

| Stand | advisories | bans / licenses / sources |
|---|---|---|
| gepatcht | FAILED nur durch `serde_json` (RUSTSEC-2026-0649, -0650, -0659) und zurückgezogene `serde`, `serde_core`, `serde_derive`; **RUSTSEC-2026-0628 nicht gemeldet** | ok / ok / ok |
| Basis, gleiche Konfiguration | dieselben plus RUSTSEC-2026-0628 | ok / ok / ok |
| Basis, Original-`deny.toml` | dieselben `serde`-Meldungen, ohne 0628 | ok / ok / ok |

Die `serde`-Meldungen treten auf `main` genauso auf, haben mit dem Patch nichts zu tun und werden getrennt behoben.

Gegenüber der Basis kommen zwei Warnungen dazu:
- `duplicate` für `cfb` (0.14 und 0.16); `multiple-versions = "warn"`.
- `unmatched-source`, nur weil der Fork lokal eingebunden war.

## BIFF-Frage: welcher Leser ist mit Endung `.xlsx` erreichbar?

**Weg im Code:**
- `kb-parse` prüft vorher mit `content_matches` und `InputFormat::detect` = `sniff::detect_any`.
- docling.rs nimmt das Format aus der Endung (`from_named_bytes` → `Xlsx`).
- Die Wiederholung bei einem Fehler nutzt `sniff::detect`. Das ist eine Teilmenge von `detect_any`, kann also kein Format liefern, das `kb-parse` nicht schon abgelehnt hätte.
- `offcrypto::unlock` entschlüsselt für `Xlsx` nur ein `EncryptedPackage`.
- Das `Xlsx`-Backend nutzt nur `calamine::Xlsx` und, bei `xl/workbook.bin`, `calamine::Xlsb`.
- `calamine::Ods` kommt im Fork nirgends vor.

**Gemessen** an eigenen Dateien aus Excel 16, umbenannt auf `.xlsx`, auf Basis und gepatcht jeweils gleich:

| Inhalt | Ergebnis | erreichter Leser |
|---|---|---|
| `.xls` BIFF8, BIFF5 (`Book`), BIFF8 mit `VelvetSweatshop`, `min_encrypted.xls` des Forks | `Error::Parse` „the extension .xlsx names Xlsx, but the content is Xls“ | keiner |
| `.xls` mit umbenanntem Strom (`WORKBOOK`, `Wxrkbook`, per Byte-Änderung) | nicht erkannt; als mögliche verschlüsselte Datei durchgelassen; `Error::Parse` „xlsx: Unexpected end of xml, expecting '</workbook>'“ | keiner (Fehler aus dem `xlsx`-Weg) |
| `.ods` | `Error::Parse` „… the content is Ods“ | keiner |
| `.xlsb` | angenommen, `Document` ohne Elemente | **`Xlsb`** |
| `.xlsb` mit `VelvetSweatshop` | `Error::Parse` „xlsx: invalid Zip archive: Could not find EOCD“ | **`Xlsb`** (vor dem Fehler) |
| `.xlsb` mit eigenem Kennwort | `Error::Parse` „xlsx: document is encrypted …“ | keiner |

Die Tabelle der README stimmt damit überein. Die Annahme in ADR 0255 („die App unterstützt nur `.xlsx`“) deckte den `.xlsb`-Leser nicht. Mit 0.39 ist die Lücke dort geschlossen.

**Bewertung von „`.xlsb` mit Endung `.xlsx` → leeres Document statt Fehler“:**
- Das widerspricht der Entscheidung von ADR 0133: Passt der erkannte Inhalt nicht zu dem Format, das die Endung nennt, endet `parse` mit `Error::Parse`, und es entsteht kein Dokument.
- ADR 0133 nennt im Kontext genau dieses Fehlerbild als Anlass: „eine Word-Datei mit der Endung `.xlsx` ein Dokument ohne Elemente“.
- Die Ursache: docling.rs fasst `.xlsx` und `.xlsb` unter `InputFormat::Xlsx` zusammen, so dass `content_matches` sie nicht unterscheiden kann.
- Formal scheitert kein A-Kriterium:
  - A66 verlangt die Prüfung nur an den aufgezählten Fällen.
  - A56 betrifft defekte und verschlüsselte Dateien.
- Der Befund besteht vor und nach dem Patch gleich und blockiert 0007 nicht.

## Befunde

### Blocker

Keine.

### Vorschläge

**V1: README übersieht eine Änderung im Changelog, die die Ausgabe ändert.**
- calamine 0.39 behebt die Erkennung von Zahlenformaten, in denen `_`, `\` oder `*` in Anführungszeichen stehen (PR #828, `formats.rs`). 0.38 hielt solche Formate für Datum/Uhrzeit.
- Folge für den `.xlsx`-Weg:
  - Zellen mit solchen Formaten erscheinen jetzt als Zahl im Format statt als falsche Uhrzeit.
  - Beispiel: 0,25 mit `#,#00"*"" ms"`, vorher `06:00:00`, jetzt `00* ms`, wie Excel es anzeigt.
- Die Änderung ist eine Verbesserung. Die Tabelle „Weitere API-Änderungen“ sollte sie aber nennen und die Aussage zu den Ausgaben auf die geprüften Dateien beschränken.
- Ebenfalls nicht genannt, an den geprüften Dateien ohne Wirkung:
  - Mappen mit Excel-4.0-Makroblatt öffnen jetzt (vorher Fehler),
  - `.xlsb`-Formelzellen mit Fehlerwert sind nicht mehr leer,
  - umgekehrte `dimension`-Bereiche,
  - ZIP-Namen werden als Bytes verglichen.

**V2: Die eigene Zellgrenze des Forks ist nicht mehr getestet, und der neue Test verändert die Umgebung für parallele Tests.**
- Der alte Test `oversized_used_area_skips_the_sheet_instead_of_allocating` nutzt 17 Mrd. Zellen. Seit 0.39 lehnt calamine das selbst ab.
- Ohne die eigene Grenze (M3) bleiben alle Tests grün. Eine Regression der Vorgabe von 10 Mio. Zellen fiele nicht auf.
- Zusätzlich setzt der neue Test `DOCLING_RS_SHEET_MAX_CELLS` prozessweit auf 10^11. Im Parallellauf lief der alte Test dadurch über die erhöhte Grenze: Bei M1 scheiterte er in `from_sparse`, was nur bei erhöhter Grenze erreichbar ist.
- Vorschlag:
  - Der alte Test bekommt eine Fläche zwischen 10^7 und 10^8 Zellen, z. B. Werte in `A1` und `J1048576` (10,5 Mio.).
  - Der neue Test läuft ohne Wirkung auf andere Tests (serialisiert oder ohne Umgebungsvariable).

**V3: Der `.xlsb`-Weg hat keine eigene Grenze.** Das liegt nicht am Patch, wird durch ihn aber kleiner.
- `convert_xlsb` ruft `worksheet_range` ohne `DOCLING_RS_SHEET_MAX_CELLS` auf.
- Mit 0.39 ist das nur noch durch die Grenze von calamine (10^8 Zellen) beschränkt. Unter 0.38 war es unbegrenzt.
- Gemessen an einer 8-KB-`.xlsb` mit Endung `.xlsx` (Werte in A1 und CL1048576, 94 Mio. Zellen):
  - Spitze des Arbeitsprozesses etwa 2,9 GB, etwa 7 s;
  - gleich auf Basis und gepatcht;
  - Ergebnis ein leeres `Document`.
- Für RagOxide entfiele das mit V4. Für den Fork wäre die eigene Grenze auch im `.xlsb`-Weg folgerichtig.

**V4: `.xlsb` mit Endung `.xlsx` ablehnen (Entscheidung, `kb-parse`).**
- `content_matches` könnte ein Paket mit `xl/workbook.bin` ohne `xl/workbook.xml` als „content is Xlsb“ ablehnen.
- Das würde ADR 0133 erfüllen und den `.xlsb`-Leser von calamine für RagOxide ganz unerreichbar machen, samt V3.

### Kleinigkeiten

- **K1:** Die Ausnahme in `v4_files_read_like_their_v3_source` überspringt den Vergleich nur (`continue`). Prüfte sie stattdessen, dass die Umwandlung mit dem bekannten Fehler scheitert, fiele eine spätere Änderung von `cfb` auf.
- **K2:** Mit `VelvetSweatshop` verschlüsselte Mappen (`.xlsx` und `.xlsb`) scheitern in `kb-parse` mit der irreführenden Meldung „invalid Zip archive“. `hidden_rows_and_cols` liest die verschlüsselte Originaldatei. Die README nennt das als Grenze. Das Verhalten ist vor und nach dem Patch gleich.

## Sicherheit

- Der Patch schließt RUSTSEC-2026-0628 für den erreichbaren `.xlsb`-Leser. `.xls` und `.ods` sind von `.xlsx` aus nicht erreichbar.
- Kein `unsafe`, kein Netz- oder Schreibzugriff.
- Neue Abhängigkeit `cfb` 0.16.0: MIT, aus crates.io, `licenses` ok.
- README und Patch enthalten keine Benutzer- oder Temp-Pfade, keine Geheimnisse und keine Mailadressen.

## Offene Fragen

1. Soll `kb-parse` eine `.xlsb` mit Endung `.xlsx` nach ADR 0133 ablehnen (V4)? Oder bleibt das leere `Document` als beschriebene Grenze?
2. Sollen V2 und V3 als Nachtrag in 0007 kommen oder als eigener Patch (V3 betrifft Code, den 0007 nicht ändert)?

## Nicht geprüft

- Präparierte Angriffsdateien aus RUSTSEC-2026-0628: Es liegen keine vor. Geprüft sind die Erreichbarkeit der Leser und die Grenzen an eigenen Dateien.
- Linux, macOS, wasm32; Python- und Node-Anbindung des Forks.
- Klon mit `core.autocrlf=true`; geprüft wurde nur mit LF.
- `cargo deny` mit dem Fork aus Git (neuer Commit): Er existiert noch nicht. Geprüft wurde mit lokaler Einbindung, daher `unmatched-source`.
- Excel-Dateien mit Makroblatt, `.xlsb` mit Formelfehlern und ZIPs mit abweichendem lokalem Kopf. Diese calamine-Änderungen wurden nur im Changelog und im Quelltext gelesen, nicht an Dateien nachgefahren.
- Laufzeit- und Speichervergleich der Destatis-Mappe; verglichen wurde nur die Ausgabe.

---

## Zweiter Durchgang (2026-12-12)

- Commit/Bereich: Fork `kevinkerker/docling.rs`, Basis `85bca86131779f28297b281f4c36b8e62e9dc571`, darauf die zweite Fassung von `0007-deps-calamine-0.39.patch`. Umfang: nur die Nacharbeit zu V1, V2 und K1. V3 und V4 bleiben offen, dort entscheidet der Inhaber.
- **Gesamturteil: PASS, kein Blocker.**
  - V1, V2 und K1 sind behoben.
  - Der Produktionscode ist gegenüber dem ersten Durchgang unverändert.
  - Alle eigenen Gegenproben werden rot.
  - Die Serialisierung hält unter Last.

### Geprüfter Stand

| Datei | SHA-256 | Zeilen |
|---|---|---|
| `0007-deps-calamine-0.39.patch` | `c91c5bfb900b7594233ef7678d345709f64850ab32dfa3a63976691e070eee50` | 209 |
| `README-0007.md` | `de3ee76873fae9ea286a4cfbe35b9c54d429084f000c8b7f0e7965d86d1618b6` | 123 |

Geprüft in einem neuen Klon mit LF und eigenem Build-Ordner, Rust 1.96.0, Windows 11. Worktrees und Repo blieben unverändert.

### Prüfpunkte

| Nr. | Prüfpunkt | Urteil | Beleg |
|---|---|---|---|
| 1 | Patch-Datei = Fork-Diff, anwendbar | PASS | `git apply --check` gegen `85bca861` rc=0. Die Patch-Datei ist byte-gleich zu `git diff` des Fork-Worktrees (nach Entfernen von CR). 0 CR, `git diff --check` leer. `4 files changed, 120 insertions(+), 16 deletions(-)`. |
| 2 | Produktionscode unverändert gegenüber Durchgang 1 | PASS | Siehe unten. |
| 3 | Gegenproben | PASS | Alle rot, siehe Tabelle. |
| 4 | Fork-Tests, auch mehrfach parallel | PASS | Siehe unten und Abschnitt Zahlen. |
| 5 | README vollständig | PASS | Siehe unten. |

**2. Produktionscode unverändert**
- Dateivergleich der gepatchten Bäume aus Durchgang 1 und 2: `Cargo.lock` und `crates/docling/Cargo.toml` sind gleich.
- `xlsx.rs` und `cfb.rs` unterscheiden sich nur innerhalb von `mod tests` (ab `xlsx.rs:1287` bzw. `cfb.rs:485`).
- Auszählung des Diffs gegen die Basis: außerhalb der Tests +9/−1 (der `match`-Zweig, wie in Durchgang 1), in Tests +96/−12. Das entspricht der Angabe der README.

**4. Fork-Tests**
- `fmt` rc=0. `clippy -p docling --all-targets -- -D warnings` rc=0, 0 Meldungen.
- `--lib`: 797 bestanden, 0 gescheitert, 2 ignoriert.
- `--tests --no-fail-fast`: 1 104 bestanden, 1 gescheitert (`pandoc`, wie auf der Basis).
- Belastung:
  - 18 vollständige Lib-Läufe, je 6 gleichzeitig: 18 von 18 mit 797/0.
  - 300 Läufe der `backend::xlsx`-Tests mit `--test-threads=32`: 0 Fehlschläge.
  - 2 gleichzeitige `--tests`-Gesamtläufe: je 1 104 bestanden, 1 gescheitert (`pandoc`).

**5. README**
- V1: Die Tabelle nennt jetzt PR #828 mit Ausgabeänderung und Beispiel. Dazu kommen Makroblatt, `.xlsb`-Fehlerwerte, umgekehrte `dimension` und ZIP-Namen als Bytes.
- Die Aussage „byte-gleich“ ist auf die geprüften Dateien beschränkt.
- V2 und K1 sind beschrieben.
- Die Testzahlen (797; 1 104 + 1) und der Umfang (+120/−16, Tests +96/−12) stimmen nachgemessen.
- V3 und V4 stehen unter „Grenzen und offene Punkte“ als Entscheidung des Inhabers.
- Keine Benutzer-, Temp- oder Sitzungspfade, keine Werkzeugnamen, keine Mailadressen.

### Stand der Befunde

| Befund | Stand | Nachweis |
|---|---|---|
| V1 README übersieht PR #828 | behoben | Die README-Tabelle ist ergänzt. Neuer Test `quoted_star_in_a_number_format_is_no_time` (0,25 im Format `#,#00"*"" ms"` ergibt `00* ms`, nicht `06:00`). Mit calamine 0.38 rot, siehe G2. |
| V2 eigene Grenze ungetestet, Umgebung leckt | behoben | `oversized_used_area_…` prüft zusätzlich `A1`/`J1048576` (10,5 Mio. Zellen). Ohne eigene Grenze rot (G1). Beide Tests, die von der Grenze abhängen, laufen über die Sperre `SHEET_CAP_ENV` (`unwrap_or_else(into_inner)`, übersteht eine vergiftete Sperre). Ohne Sperre 291 von 300 Läufen rot (G3), mit Sperre 0 von 300. |
| K1 Ausnahme nur `continue` | behoben | Der Test verlangt jetzt, dass die Umwandlung mit „DIFAT refers to sector“ scheitert. Mit calamine 0.38, das die Form liest, rot (G2). |
| V3 `.xlsb`-Weg ohne eigene Grenze | offen, Entscheidung des Inhabers | in der README als Grenze beschrieben |
| V4 `.xlsb` mit Endung `.xlsx` gegen ADR 0133 | offen, Entscheidung des Inhabers | in der README als Grenze beschrieben |

### Gegenproben

Alle Mutanten liefen in meiner Kopie. Nach jeder Gegenprobe ist der Diff wieder byte-gleich zur Patch-Datei.

| Mutant | Ergebnis |
|---|---|
| G1: eigene Grenze abgeschaltet (`if false && area > sheet_max_cells()`) | rot: `oversized_used_area_skips_the_sheet_instead_of_allocating` scheitert an `J1048576` (zwei Tabellen statt übersprungen); 19 bestanden, 1 gescheitert. Im ersten Durchgang blieb derselbe Mutant grün. |
| G2: calamine `=0.38.0` (Lock per `cargo update --precise`, `from_sparse` an die alte API angepasst) | rot: `quoted_star_in_a_number_format_is_no_time` (Ausgabe `06:00:00`). Ebenfalls rot: `v4_files_read_like_their_v3_source` mit „xlsx_05_table_with_title.xls v4 (difat): calamine read it“. Grün bleibt `oversized_…`, weil dort die eigene Grenze greift. Hinweis: `cargo update --precise` hob in der Kopie nebenbei weitere Abhängigkeiten. Das ändert nichts an der Aussage, weil die Ausgabe `06:00:00` aus calamine stammt. |
| G3: beide `SHEET_CAP_ENV.lock()` entfernt | 300 Läufe `backend::xlsx --test-threads=32`: **291 rot**. Es scheitert jeweils `oversized_…`, weil der parallele Test die Grenze auf 10^11 hebt. Mit Sperre 0 von 300. Clippy meldet beim Mutanten „static `SHEET_CAP_ENV` is never used“. |
| `from_sparse(…).unwrap()` | nicht wiederholt; im ersten Durchgang rot, Code unverändert |

### Zahlen

| Lauf | Durchgang 2 | Durchgang 1 | Basis |
|---|---|---|---|
| `cargo test -p docling --lib` | 797 / 0 / 2 ignoriert | 796 / 0 / 2 | 795 / 0 / 2 |
| `cargo test -p docling --tests --no-fail-fast` | 1 104 / 1 (`pandoc`) | 1 103 / 1 | 1 102 / 1 |
| Lib, 18 Läufe, je 6 gleichzeitig | 18 von 18 grün | – | – |
| `backend::xlsx`, 300 Läufe, 32 Threads | 300 von 300 grün | – | – |
| `--tests`, 2 Läufe gleichzeitig | je 1 104 / 1 (`pandoc`) | – | – |

### Nicht geprüft

- RagOxide nicht erneut gegen die zweite Fassung gebaut (clippy, `kb-parse` mit und ohne Modelle, `cargo deny`, Ausgabevergleich). Der Grund: Der Produktionscode und das `Cargo.lock` des Forks sind nachweislich gleich wie im ersten Durchgang. Geändert sind nur Tests im Fork, die RagOxide nicht kompiliert.
- Klon mit `core.autocrlf=true`; Linux, macOS, wasm32.
- V3 und V4, wie beauftragt.
