# Prüfbericht: Fortschritt beim Einlesen je Dokument und gesamt (ADR 0328)

- **Datum:** 2026-12-27
- **Gegenstand:** Branch `ingest-progress` bei `7d55d2e` (Commits `db13118`, `53d226d`, `7d55d2e`), Worktree `RagOxide-wt/progress`: `kb-core` Fassung 15, Worker-Protokoll in `kb-parse`, Durchreichen in `kb-ingest`, `IngestTracker` und `get_ingest_progress` in `app`, Zeile je Dokument und Gesamtzeile in `ui/library` und `ui/shell`.
- **Maßstab:** ADR 0328. Dazu die vorgeschlagenen Kriterien K74 bis K79 (`docs/abnahme-kb-core.md`, Fassung 15), A71 bis A73 (`-kb-parse.md`), H57 und H58 (`-kb-ingest.md`), O54 bis O56 (`-app.md`) und L58 bis L64 (`-ui-library.md`).
- **Prüfer:** unabhängig nach ADR 0011, hat nicht gebaut und nichts korrigiert. Gegenproben und eigene Proben liefen im Wegwerf-Worktree `RagOxide-wt/pruef-progress`. Den Worktree habe ich danach entfernt. Der Worktree `progress` ist bis auf diesen Bericht unverändert. Die App habe ich nicht gestartet. `/Applications` und den Datenordner der App habe ich nicht angefasst.

## Gesamturteil

**FAIL**, ausgelöst durch einen einzigen Befund: **F1**. Die drei Einheitentests in `app/src/ingest_state.rs` sind unter Windows rot. Deshalb ist die CI rot (K78, O54). Das Verhalten der App unter Windows ist davon nicht betroffen, der Fehler liegt nur in den Testpfaden. Die Behebung ist klein.

Alles andere besteht. Der ursprüngliche Fehler („wartet“ nach einem Wechsel der Ansicht) ist behoben und durch Tests abgedeckt, die mit dem alten Code rot werden. Das haben Gegenproben und eigene Proben in Chromium und WebKit bestätigt. Die Drosselung belegt ein echter Lauf mit Modellen. Dazu kommen die Hinweise N1 bis N8.

## Urteil je Kriterium

### kb-core Fassung 15

| Kriterium | Urteil | Begründung, Reproduktion |
|---|---|---|
| K74 Mengen an den laufenden Stufen | **PASS** | Die Struct-Varianten tragen `progress: Option<StageProgress>` mit `#[serde(default)]`. `StageProgress::new` begrenzt `done` und gibt bei `total == 0` `None`. Die Rustdoc-Texte entsprechen dem Kriterium. `k74_*` deckt das alte JSON `{"type":"parsing"}` und die neue JSON-Form ab. Gegenprobe K76 (unten) zeigt, dass die Tests die Weitergabe erfassen. Hinweis N6 (Deserialisierung prüft die Invarianten nicht). |
| K75 `Parser::parse_with_progress` mit Vorgabe | **PASS** | Die Vorgabe ruft `parse` und meldet nichts. Die Signatur von `StageProgressCallback` und der Rustdoc stimmen mit dem Kriterium überein. Der Test ist grün. |
| K76 `IngestEvent::size_bytes`, MockIngestor | **PASS** | Gegenprobe: Der Mock ruft `parse` statt `parse_with_progress` → `k76_the_mock_ingestor_forwards_pages_and_sizes` ist **rot**. |
| K77 Bindings | **PASS** | `bindings.ts` enthält `StageProgress`, `ProgressUnit`, `FileStatus` mit `progress: StageProgress \| null`, `size_bytes: number \| null` (keine `bigint`), `IngestWait` und `get_ingest_progress`. `bindings_are_up_to_date` ist grün. |
| K78 Umfang und Prüfläufe | **FAIL** (F1) | Der Umfang ist **eingehalten**. In `kb-core` geändert sind genau die acht genannten Dateien und das Abnahmedokument, alles im Dienst von ADR 0328. `Cargo.lock` ist unverändert. `kb-mcp` ist nicht berührt, ebenso `DocumentStatus` und damit der gespeicherte Datenbestand. Lokal ist alles grün: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets [--all-features -- -D warnings]` mit 0 Warnungen, `cargo test --workspace --no-fail-fast` mit 1.169 bestanden, 0 fehlgeschlagen und 4 ignoriert, `cargo doc -p kb-core --no-deps --all-features` mit `-D warnings`, in `ui/` `pnpm lint`, `check` und `test` (484 grün). Die CI ist aber **rot**: Lauf 52097708763, Job „fmt, clippy, test, deny“ (Windows), siehe F1. Der Job „macOS rust and ui“ lief bei Abschluss des Berichts noch. |
| K79 Begleittexte | **PASS** | `kb-core/README.md`: Tabelle der Datentypen, `Parser`, Absatz „Fortschritt je Datei (Fassung 15)“ und `MockIngestor` sind vorhanden. Hinweis N2 betrifft `kb-cli/README.md`. |

Die Festlegungen der Fassung 15 halte ich für sinnvoll. Mengen an allen vier Stufen, `u32`, eine eigene Einheit, eine Trait-Methode mit Vorgabe statt Bruch der bestehenden Parser, Dateigröße als einzige vorab bekannte Größe: Das ist minimal und rückwärtsverträglich. Alte JSON-Ereignisse lesen sich weiter. Neue Felder sind additiv, nur die Rust-Muster der Stufen ändern sich (`Parsing` → `Parsing { .. }`). Die Kriterien sind prüfbar. Die Folgen-Tabelle übersieht `kb-cli` (N2).

### kb-parse

| Kriterium | Urteil | Begründung, Reproduktion |
|---|---|---|
| A71 Fortschrittszeilen des Workers, gedrosselt | **PASS** | Die Einheitentests sind grün. Gegenprobe: Ohne Zeitgrenze und ohne den Vergleich mit der letzten Zahl (`admit` lässt alles mit `done <= total` durch) werden `the_throttle_passes_first_and_last_and_one_report_per_interval` und `the_throttle_never_goes_back` **rot**. Echter Lauf, siehe unten: Abstände ≥ 254 ms, letzte Seite immer gemeldet. Die Antwortdatei ist unverändert, das Ergebnis gleicht `parse`. |
| A72 Lesen der Standardausgabe im Parser | **PASS** | Gegenprobe: Ohne `report.done > last` liefert `a_progress_reaches_the_caller_in_order_without_other_output` `[1,1,2,1,3]` statt `[1,2,3]` und ist **rot**. Fremde, fehlerhafte und rückläufige Zeilen werden verworfen. `formats_without_pages_report_nothing` ist grün. Ein Abbruch mitten in einer Zeile lässt eine unvollständige Zeile zurück, die nicht parst und still verworfen wird. Der Kanal verstopft nicht: Der Parser liest die Standardausgabe fortlaufend, der Worker schreibt höchstens etwa vier Zeilen je Sekunde. |
| A73 Mit Modellen bis zur letzten Seite | **PASS** (lokal), in der CI **NICHT TESTBAR** | `a_pdf_reports_its_pages_up_to_the_last` mit `RAGOXIDE_TEST_MODELS_DIR=~/ragoxide-mess/parser-models` (Release-Build) ist grün. |

**Echter Lauf (Punkt 6), ohne App:** Ein eigener Test im Wegwerf-Worktree rief `DoclingParser::parse_with_progress` mit Modellen im Release-Build auf und protokollierte die Zeitpunkte:

- `de-bundestag-plenarprotokoll-01-001.pdf`: 8 Seiten in 8,9 s, 6 Meldungen (1, 2, 4, 5, 7, 8 von 8), kleinster Abstand 254 ms.
- `en-eu-official-journal-l-141-2013.pdf`: 60 Seiten in 9,5 s, 23 Meldungen, kleinster Abstand 254 ms, letzte Meldung 60 von 60. Das Ergebnis ist jeweils gleich dem von `parse`.

Hochgerechnet auf 22.654 Seiten ergibt die Drosselung höchstens vier Ereignisse je Sekunde, unabhängig vom Seitentempo. Eine Ereignisflut gibt es also nicht.

### kb-ingest

| Kriterium | Urteil | Begründung, Reproduktion |
|---|---|---|
| H57 Seiten und Größen in den Ereignissen | **PASS** | Gegenprobe: `parse` statt `parse_with_progress` in `process.rs` → `h57_pages_and_sizes_reach_the_events` ist **rot**. Die Reihenfolge der Stufen bleibt wie im Vertrag. `check_progress` lässt eine Stufe nur mit wachsender Menge wiederkommen. Ein entferntes Dokument hat `size_bytes: None`. |
| H58 Einbetten in Scheiben mit Abschnitten | **PASS** | Der Test ist grün. Durch Lesen geprüft: Scheiben zu 16, die erste Meldung „0 von allen“, danach höchstens alle 250 ms, die letzte immer. Die Behauptung „der Embedder rechnet ohnehin einzeln“ stimmt (`kb-models/src/embedder.rs:22`, `DOCUMENT_BATCH = 1`). Die Scheiben kosten also keine Leistung. Die Gegenprobe des Entwicklers habe ich nicht wiederholt. Hinweis N3 (Wiederholung nach F4). |

### app

| Kriterium | Urteil | Begründung, Reproduktion |
|---|---|---|
| O54 `IngestTracker`, `get_ingest_progress` | **FAIL** (F1) | Das Verhalten ist richtig. Der Tracker merkt sich je `path_key` das letzte Ereignis und vergisst es beim Endzustand und bei `end_run` (auch beim Neustart des Ordnerwächters und nach `watch_failed`). Die Snapshots sind nach Pfad geordnet. Gegenprobe: Speichert `record` nichts, werden die drei Einheitentests und `tests/backend.rs::the_last_stage_of_a_file_is_kept_until_it_ends` **rot**. Die genannten Einheitentests sind aber unter Windows rot, siehe F1. |
| O55 Wartegrund der Pause | **PASS** | `PausingParser` und `IngestionParser` reichen `parse_with_progress` weiter. `wait_noticed` meldet `true` vor dem Warten und `false` danach, auch beim Abbruch. Mit abgeschaltetem Tracker (Gegenprobe oben) wird `on_16_gb_a_waiting_file_is_reported_as_waiting` **rot**. Zwischen Warten und Seiten gibt es keinen Wettlauf, weil Seiten erst nach dem Ende des Wartens kommen. |
| O56 Bindings und Texte | **PASS** | `bindings.ts`, `app/README.md` (Abschnitt „Fortschritt beim Einlesen“, 32 Befehle und 7 Ereignisse) und `ui/README.md` (Befehl, Ereignis, Szenarien) sind vorhanden. Hinweis N1 (Testnamen). |

### Oberfläche

| Kriterium | Urteil | Begründung, Reproduktion |
|---|---|---|
| L58 Zeile mit Menge und Balken | **PASS** | Test grün. Der Balken hat `role="progressbar"`, Name, `aria-valuemin`, `aria-valuemax`, `aria-valuenow` und `aria-valuetext`. Zahlen erscheinen in der Schreibweise der Sprache. Im Browser selbst nachgesehen (unten). |
| L59 Stufe über den Wechsel der Ansicht | **PASS** | Gegenprobe 1: der L59-Test mit `Library.svelte`, `DocumentList.svelte` und `DocumentRow.svelte` von `main` → **rot**. Eigene Gegenprobe 2, die genau den alten Fehler trifft: eine Stufe ohne Menge (`parsing`, `progress: null`), dann Bibliothek schließen und wieder öffnen. Mit dem Branch-Code grün. Mit den Komponenten von `main` **rot an der Zusicherung nach dem Wiederöffnen**: Die Zeile zeigt den gespeicherten Zustand statt „wird gelesen“. Im Mock ist das „Eingelesen“, in der App mit `Queued` wäre es „Wartet“. Eigene Probe P1 in Chromium und WebKit: Bibliothek → Neuer Chat → Einstellungen → Bibliothek, danach zeigt die Zeile weiter „Liest Seite … von 22.654“, der Balken hat `aria-valuemax=22654`, die Gesamtzeile steht. |
| L60 Stand beim Start aus `get_ingest_progress` | **PASS** mit Hinweis | Gegenprobe: Ohne `loadIngestProgress` in `startStatus` zeigt die Zeile nur „Wartet“ → **rot**. Hinweis: Der Test prüft den Fall „wartet mit Grund“. Den Fall „liest, nicht wartet“ nach dem Neuladen prüft er nicht. Der Mechanismus ist derselbe, eine zweite Zusicherung mit `ingest-progress` wäre klarer (N1). |
| L61 Wartet auf „Gründlich“ | **PASS** | Unit-Test und e2e grün. Der Grund steht in der Zeile ohne Balken, die Gesamtzeile lautet „… · 0 % · wartet, bis „Gründlich“ fertig ist“. Eine Minute Pause bringt keine Restzeit. Im Browser angesehen. |
| L62 Gesamtzeile | **PASS** mit Hinweisen | Tests grün. Eigene Probe P2 (150 s Lesen mit der Uhr von Playwright): Prozent monoton (2 → 9 %). Die Restzeit wechselt nur in Fünf-Minuten-Stufen und ohne Springen hin und her (15 → 20 → 25 → 30 min), in Chromium und WebKit gleich. Sie steigt aber, siehe N5. „Restzeit wird berechnet“ ist im Bild `progress-embedding` zu sehen. Hinweis N4 (Dateizahl gegen Prozent). |
| L63 Neuladen für eine unbekannte Datei in Arbeit | **PASS** | Test grün. Durch Lesen: Neuladen höchstens einmal je Datei und Stufe. Die Gegenprobe des Entwicklers habe ich nicht wiederholt. |
| L64 Browser gegen das Mock | **PASS** | Die ganze e2e-Suite lief in Chromium und WebKit: 388 bestanden, 10 übersprungen, 0 fehlgeschlagen. `progress.spec.ts` lief je Browser mit eigenen Bildern. Verglichen mit `docs/pruefung/bilder/ingest-progress/`: 7 von 10 Bildern sind byteweise gleich, die drei übrigen in Chromium (`embedding`, `overall-with-time`, `reading-pages`) sind beim Ansehen gleich. 700 px ohne waagerechtes Scrollen, Kontrastprüfung ohne Befund. Zusätzlich eigenes Bild im dunklen Schema (P3): Balken und Texte sind lesbar. |

**Texte:** Alle neuen Texte stehen in `library/i18n/de.json` und `en.json` (Zeile, Grund, Gesamtzeile mit Ein- und Mehrzahl, Restzeit). In den Komponenten gibt es keine festen Texte. Englisch habe ich nur über die Einheitentests geprüft (L58, L62), nicht im Browser.

## Befunde

### F1 Einheitentests von `ingest_state` sind unter Windows rot (K78, O54)

CI-Lauf 52097708763, Job „fmt, clippy, test, deny“ (Image `windows-2025-vs2026`), Schritt `cargo test --workspace`:

```
test ingest_state::tests::the_last_stage_stays_until_the_file_ends ... FAILED   (ingest_state.rs:120, left: 0, right: 2)
test ingest_state::tests::a_run_that_ends_takes_only_its_own_files ... FAILED   (ingest_state.rs:149, left: 0, right: 1)
test ingest_state::tests::waiting_is_kept_over_later_stages_until_it_ends ... FAILED   (ingest_state.rs:168, unwrap on None)
```

Ursache: Die Tests nehmen Pfade wie `/Ablage/a.pdf`. Unter Windows ist das kein absoluter Pfad, `path_key` (`kb-core/src/document.rs:86`, über `canonical_path`) liefert `Err`. `IngestTracker::record` gibt das Ereignis dann ohne Speichern zurück (`ingest_state.rs:39-45`), und der Snapshot bleibt leer. Im Betrieb sind die Pfade immer absolut (`C:\…`), die App ist also nicht betroffen. Ein Fehler der Tests ist es trotzdem, und die CI ist dadurch rot. Weil der Schritt ohne `--no-fail-fast` läuft, hat er nach `ragoxide-app --lib` abgebrochen. Die übrigen Testprogramme danach sind in diesem Lauf unter Windows nicht gelaufen (N8). Reproduktion: den Job in der CI neu starten oder `cargo test -p ragoxide-app --lib ingest_state` unter Windows. Lokal auf macOS sind die Tests grün.

## Hinweise

- **N1 Testnamen und Testlücke.** Die Doc-Kommentare der neuen App-Tests nennen „O47 (ADR 0328)“ (`app/tests/backend.rs`) und „O48“ (`app/tests/ingest_pause.rs`). In `docs/abnahme-app.md` sind O47 und O48 aber die Kriterien zum Entladen. Gemeint sind O54 und O55. Bei L60 fehlt eine Zusicherung für eine lesende (nicht wartende) Datei nach dem Neuladen.
- **N2 `kb-cli` nicht in den Folgen.** `kb-cli ingest --json` gibt `IngestEvent` in Serde-Form aus. Seit Fassung 15 stehen dort `progress` und `size_bytes`, und `parsing` und `embedding` kommen mehrmals je Datei (höchstens etwa viermal je Sekunde). N13 bleibt erfüllt, das Lesen hin und zurück funktioniert. Das JSON-Beispiel in `kb-cli/README.md:140` zeigt aber die alte Form ohne `size_bytes` (N39). Die Folgen-Tabelle der Fassung 15 sagt dazu „N: keine Änderung nötig“.
- **N3 Wiederholung nach F4.** Ändert sich eine Datei während des Lesens, verarbeitet `kb-ingest` sie erneut (`process.rs`, `MAX_REPEATS`). Dann kommen nach `Indexing` wieder `Parsing` und die Seiten ab 1. Wörtlich widerspricht das K74 („innerhalb einer Stufe einer Datei nie kleiner“). Die Rückkehr zu `Parsing` gab es schon vor dem Branch. Die Oberfläche kommt damit zurecht (`sample` beginnt neu, der Tracker überschreibt). Vorschlag: im Rustdoc als Ausnahme nennen oder bei der Wiederholung kein zweites `Parsing` senden.
- **N4 Dateizahl gegen Prozent.** Die Gesamtzeile zählt bei „n von m Dateien“ auch unverändert gemeldete Dateien mit, bei den Prozenten nicht (so festgelegt in L62). Im Mock ergibt das „11 von 13 Dateien · 2 %“. Das ist richtig nach der Regel, kann aber irritieren. Das entscheidet der Inhaber, ein Fehler ist es nicht.
- **N5 Restzeit nach Bytes.** Die Glättung wirkt, die Anzeige springt nicht. Weil der Durchsatz in Bytes je Sekunde gemessen wird, steigt die Restzeit aber stetig, wenn auf kleine, schnell gelesene Dateien eine große, langsame folgt (Mock: 15 → 30 min in 150 s). Bei echten Mischungen aus Text- und Scan-PDF ist Ähnliches zu erwarten. Wie genau die Restzeit in der App ist, ließ sich hier nicht prüfen.
- **N6 Deserialisierung ohne Prüfung.** `StageProgress` hat öffentliche Felder, `Deserialize` lässt `total == 0` und `done > total` zu. `fractionOf` fängt das ab. Die Balkenbreite in `DocumentRow` (`done / total`) wäre bei `total == 0` `NaN`. Das tritt nur bei ungültigen Daten auf, nicht aus dem Backend.
- **N7 Umfang von `get_ingest_progress`.** Der Tracker hält jede Datei eines Laufs ab `Queued`. Bei einem Lauf über 10.000 Dateien liefert der Aufruf beim Start 10.000 Einträge. Einmalig ist das tragbar, sollte aber bekannt sein.
- **N8 Windows-CI unvollständig.** Wegen F1 und ohne `--no-fail-fast` sind die Testprogramme nach `ragoxide-app --lib` in diesem Lauf unter Windows nicht gelaufen (unter anderem `app/tests/backend.rs` und `ingest_pause.rs`). Nach der Behebung muss der Windows-Job vollständig grün werden.

## Nicht geprüft

- Die installierte App und das echte WKWebView/Tauri (Vorgabe: der Inhaber testet von Hand). Ein Ansichtswechsel mit echtem Backend ist nur über die Tests (`tests/backend.rs`, `tests/ingest_pause.rs`) und das Mock abgedeckt.
- Das PDF mit 22.654 Seiten selbst. Die Drosselung ist an 8 und 60 Seiten gemessen und folgt aus dem Code, nicht aus einem Lauf über Stunden.
- Windows lokal. Dort zählt nur die CI, und die ist rot (F1).
- Der CI-Job „macOS rust and ui“ des Laufs 52097708763 lief bei Abschluss noch. Die Jobs „ui lint, typecheck, test, build, e2e“ und „llama-server for macOS“ sind grün.
- Die Genauigkeit der Restzeit mit echten Dateien (N5) und Englisch im Browser.
