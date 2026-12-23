# Bericht Paket D: Modellverwaltung (`kb-hub`)

Stand 2026-11-27, Bau gegen `docs/abnahme-kb-hub.md` Fassung 2 auf `main` `bb7257b` (mit `kb-core` Fassung 11). Nicht committet (ADR 0110).

## Nacharbeit macOS, B2 (2026-12-22)

Auftrag B2 aus `docs/mac-release-plan.md` (ADR 0300), Branch `mac-ci-hub` ab `main` `6917fb7`, gebaut auf dem MacBook Pro M6 (macOS, Rust 1.96.0). Windows-Verhalten unverändert: jede Änderung im Code steht unter `cfg(not(windows))` bzw. `cfg!(windows)`.

- **Sperre der Teil-Datei (F-D16-mac):** `files.rs::open_exclusive` sperrt unter unix nach dem Öffnen mit `std::fs::File::try_lock` (stabil seit Rust 1.89, Workspace 1.96; `flock` mit `LOCK_EX | LOCK_NB`, ohne `unsafe`). Eine gehaltene Sperre wird `io::ErrorKind::WouldBlock`.
- **`is_held` unter unix:** `WouldBlock` gilt als gehalten (`ResourceBusy` nach 2 s Wiederholung wie unter Windows); die Windows-Codes 32 und 33 zählen weiter nur unter Windows.
- **Volle Platte (F-D7-mac):** `ENOSPC` und `EDQUOT` ergeben über die Zuordnung der Standardbibliothek (`StorageFull`, `QuotaExceeded`) `StorageFull`. Die Windows-Codes 112 und 39 zählen jetzt nur noch unter Windows; vorher galten sie auf jeder Plattform (unter Linux ist 39 `ENOTEMPTY`).
- **Verwaiste Teil-Dateien (F-D15 mit F-D16-mac):** unix löscht auch eine Datei, die ein anderer Prozess offen hält; `remove_orphans` prüft deshalb unter unix vorher die Sperre und lässt eine gehaltene Teil-Datei mit ihrer erwarteten Prüfsumme stehen. Unter Windows unverändert (dort scheitert das Löschen).
- **Testnaht:** `WriteFault::raw_os_error` ist ein Fehlercode des Betriebssystems (Rustdoc angepasst).

| Kriterium | Stand | Beleg |
| --- | --- | --- |
| F-D2-mac, D07-mac | erfüllt | `construct.rs::hardware_reports_…` vergleicht unter unix mit `sysctl -n hw.memsize` und `hw.logicalcpu` (lief schon nach ADR 0298, jetzt im Rustdoc als D07-mac benannt); unter 100 ms. |
| F-D3, D08-mac | erfüllt | `construct.rs::storage_names_…` mit `/` am Ende, `//`, `.` und `..` und Leerzeichen; neu `storage_of_a_folder_with_an_umlaut_in_nfd_keeps_its_name` (Name in NFD, auch mit `/` am Ende); `free_bytes` gegen `df -k` ≤ 100 MB. |
| F-D7-mac, D28-mac | erfüllt | `download.rs`: `a_full_disk_112_…` und `a_full_disk_39_…` laufen unter macOS mit `ENOSPC` (28) und `EDQUOT` (69), `after_storage_full_…` mit beiden, anderer Schreibfehler `EIO` (5) ist `Io`; Modultest `enospc_and_edquot_are_storage_full_and_windows_codes_are_not`. Unter Windows dieselben Tests mit 112, 39 und 23. |
| F-D16-mac, D35-mac | erfüllt | `process.rs::a_file_fetched_by_another_process_is_io_…` läuft jetzt auf allen Plattformen: Kindprozess hält die Teil-Datei, `provide` endet mit `ResourceBusy` („another process“), Teil-Datei unverändert, nach `kill` (SIGKILL) gelingt der Aufruf, ebenso nach normalem Ende. Modultests `a_partial_file_is_held_exclusively_…`, `a_held_lock_is_resource_busy_…`; `provide.rs::an_orphaned_partial_file_held_by_another_process_is_not_deleted`. |
| F-D1-mac, D39-mac | erfüllt bis auf echte Firmennetze | Nicht vertrauenswürdiges Zertifikat ergibt `Network` (`download.rs::a_server_with_an_untrusted_certificate_…`, läuft auf macOS). Zertifikate: `reqwest` 0.13.5 mit `rustls-platform-verifier` 0.7.1, unter macOS über `security-framework` 3.7.0 (Schlüsselbund, `cargo tree --target aarch64-apple-darwin`). Proxy: siehe unten. |
| D46-mac | siehe CI | Job „macOS rust and ui“ (B1). |

**Proxy aus den Netzwerkeinstellungen (D39-mac):** nur am Quelltext geprüft, die Netzwerkeinstellungen des Rechners habe ich nicht verändert (`scutil --proxy`: kein Proxy eingetragen). `hyper-util` 0.1.21, `client::proxy::matcher`, `mac::with_system`: liest über `SCDynamicStoreCopyProxies` (Crate `system-configuration` 0.7.0) `HTTPEnable`/`HTTPProxy`/`HTTPPort` und `HTTPSEnable`/`HTTPSProxy`/`HTTPSPort`, nur wenn die Umgebungsvariablen leer sind. Die Ausnahmeliste der Netzwerkeinstellungen (`ExceptionsList`), SOCKS, PAC und automatische Erkennung liest es nicht; anders als unter Windows (`ProxyOverride`) wirken Ausnahmen auf macOS nur über `NO_PROXY`. Weiter geprüft wie unter Windows: Kindprozess mit `HTTPS_PROXY` und `NO_PROXY` (`process.rs`), Proxy mit 407, Download durch Proxy mit geprüftem Zertifikat.

Gegenproben (Mutation, gezielter Lauf, Datei danach aus der Sicherung zurückgeschrieben, `git diff --stat` gleich):

| Regel | Mutation | Test | Ergebnis |
| --- | --- | --- | --- |
| Sperre unter unix | `try_lock` ausgelassen | `process.rs::a_file_fetched_by_another_process_…`, `files::tests::a_partial_file_is_held_exclusively_…` | rot, rot |
| `is_held` unter unix | immer `false` | `process.rs::a_file_fetched_by_another_process_…`, `errors::tests::a_held_lock_…`, `files::tests::…` | rot, rot, rot |
| gehaltene verwaiste Teil-Datei bleibt | Prüfung der Sperre ausgelassen | `provide.rs::an_orphaned_partial_file_held_…` | rot |
| Windows-Codes nur unter Windows | Bedingung `cfg!(windows)` entfernt | `errors::tests::enospc_and_edquot_…` | rot |

Läufe auf macOS (MacBook Pro M6, 2026-12-22, Entwicklungsprofil ohne Debug-Informationen):

| Lauf | Ergebnis |
| --- | --- |
| `cargo fmt --all --check` | ohne Ausgabe |
| `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings` | Exit 0, keine Warnung |
| `cargo test -p kb-hub --locked` | 84 bestanden, 0 fehlgeschlagen (vorher 79; 5 neue Tests unter unix, dazu einer nur unter Windows) |
| `cargo test --workspace --locked --no-fail-fast` | 119 Programme, 954 bestanden, 2 fehlgeschlagen, 4 ignoriert; die zwei roten sind zeitabhängige Tests in `kb-models` (`embedder.rs::c35_unusual_text_does_not_panic`, `reranker.rs::the_cancel_check_between_runs_works_on_its_own`), einzeln je 3 von 3 grün, nicht von B2 berührt |
| `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked` | Exit 0, keine Warnung |

Nicht geprüft: echte volle Platte und echtes Kontingent (nur über `WriteFault`), Proxy aus den Netzwerkeinstellungen (siehe oben), ein eigenes Stammzertifikat im Schlüsselbund (bräuchte eine Änderung des Schlüsselbunds mit Bestätigung des Benutzers), Dateisysteme ohne `flock` (manche Netzlaufwerke; dort scheitert das Öffnen der Teil-Datei mit `Io`).

Vorhandene Lücke, nicht Teil von B2: `real.rs::the_reranker_tokenizer_comes_from_hugging_face_…` (nur mit `RAGOXIDE_TEST_NETWORK=1`) ist auf macOS meist rot, auch auf `main` ohne diese Änderungen (3 von 3 rot, mit ihnen 2 von 3): Der Test liest die Länge der Teil-Datei direkt nach dem Abbruch, während der Ladeauftrag noch bis zu einer Sekunde weiterschreibt; das erste Ereignis des Fortsetzens nennt dann mehr Bytes. In `docs/todo.md` eingetragen.

## Nacharbeit aus der Integrationsprobe (2026-12-05)

`download.rs::a_server_ignoring_the_range_restarts_the_partial_file_without_double_bytes` wackelte (`[0, 0]`, kein Abfall): Brach der Server bei 1,5 MB ab, bevor der Aufruf einen Fortschritt über 0 gemeldet hatte, gab es nichts, wovon `done_bytes` auf 0 fallen konnte. Jetzt hält der Server bei 1.500.000 Byte an, bis der Aufruf diesen Stand gemeldet hat, sendet dann ein Byte und bricht ab (Fortsetzen mit `bytes=1500001-`, Antwort 200). Die Regel ist schärfer geprüft als vorher: genau ein Abfall, und zwar auf 0 (vorher nur „ein Abfall“ und „0 kommt vor“, was schon das erste Ereignis erfüllte). Gegenprobe (Meldung des Neubeginns in `net.rs` entfernt): rot, `[0, 1228800, 1500000, 1500001]`; danach zurückgesetzt und per Prüfsumme bestätigt. Läufe: der Test allein 20/20 grün; `download` 5/5 unter CPU-Last (20 eigene Lastprozesse, 100 %, danach beendet); `cargo test -p kb-hub` 77 bestanden, 0 fehlgeschlagen, drei Zeilen „skipped“ sichtbar.

## Nacharbeit nach dem zweiten Prüfdurchgang (2026-12-05)

Prüfbericht `docs/pruefung/kb-hub.md`, zweiter Durchgang: FAIL wegen D11/F-D13 (Code von vor der ersten Nacharbeit).

1. **D11, F-D13 (Blocker):** `jobs::follow` wählte mit `biased` das Ende des Ladeauftrags vor dem Fortschritt. War eine kleine Datei fertig, bevor der Aufruf wieder an der Reihe war, fehlte ihr `Copying`/`Downloading` (`[Verifying, Ready]`, unter Last, auch `offline.rs` „9 statt 10“). Jetzt gibt `follow` beim Ende des Auftrags den zuletzt veröffentlichten Zustand noch an den Reporter, bevor es zurückkehrt; der Reporter meldet dann das erste Ereignis mit dem Startwert (dem vorhandenen Teil, D22/D24) bzw. einen Neubeginn, und die Grenze von zwanzig Ereignissen je Sekunde bleibt gewahrt (ein Fortschritt innerhalb von 50 ms nach dem letzten Ereignis wird nicht nachgeholt; danach kommt `Ready`). Den Anfangszustand behandelt `follow` jetzt wie jede Änderung (`mark_changed`). Rustdoc von `follow` beschreibt die Regel.
2. **Deterministischer Test:** neues Testmittel `TestOptions::follow_delay` (ein Aufruf liest den Fortschritt erst nach einer Wartezeit, wie bei ausgelastetem Executor). `offline.rs::a_fetch_that_ends_before_its_caller_looks_still_reports_its_transfer`: Wartezeit 200 ms, damit ist jede Datei fertig, bevor der Aufruf hinsieht; für Kopie und Download meldet jede Datei der Grundausstattung `Verifying`, `Copying`/`Downloading` mit 0, `Ready`, und beim Fortsetzen (Teil 200.000 Byte, D22/D24) nennt das erste Ereignis den Teil. Gegenprobe (Zeilen im Zweig des Auftragsendes entfernt): rot, `layout-test/layout.onnx (true): [Verifying, Ready]`.
3. **Neubeginn einer Kopie:** Ist die Teil-Datei länger als die Datei der Quelle, meldet `copy_from` den Neubeginn jetzt mit Kennzeichen wie der Download (Startwert 0). Test `offline.rs::a_part_longer_than_the_package_file_starts_over_and_a_joining_call_starts_at_zero` (200 MiB, Teil 201 MiB mit passender erwarteter Prüfsumme, zweiter Aufruf tritt nach dem Neubeginn bei): Der erste Aufruf fällt genau einmal, der beitretende beginnt bei 0 und steigt. Gegenprobe (ohne Kennzeichen): rot, der Beitretende meldet `[210763776, 61865984, …]`.
4. **Zahl der Tests:** 76 in 9 Testdateien plus ein Modultest (77 in `cargo test -p kb-hub`).

Gegenproben jeweils in einer Sicherung des Quelltexts, danach zurückgesetzt und per `sha256sum -c` bestätigt.

Läufe nach der zweiten Nacharbeit (2026-12-05, `CARGO_BUILD_JOBS=6`): `cargo fmt --all --check` ohne Ausgabe; `cargo clippy --workspace --all-targets --all-features -- -D warnings` Exit 0 ohne Warnung; `cargo doc -p kb-hub --no-deps` mit `-D warnings` ohne Warnung; `cargo test -p kb-hub` ohne Variablen 77 bestanden, 0 fehlgeschlagen, drei Zeilen „skipped“ sichtbar; mit `RAGOXIDE_TEST_NETWORK=1` und `RAGOXIDE_TEST_APP_MODELS_DIR` 77 bestanden (Hugging Face 302 zu `us.aws.cdn.hf.co`, Fortsetzen bei 5.423.104 Byte; gemeinsamer Ordner danach unverändert). Unter CPU-Last (20 eigene Python-Lastprozesse, Last 100 % vor und nach den Läufen, danach beendet): `offline` 5/5 (je 6 bestanden), `provide` 5/5 (je 15), `download` 5/5 (je 32). Kein Testordner im Temp-Ordner. Der Workspace wurde nicht getestet (Integrationsprobe).

## Nacharbeit nach dem ersten Prüfdurchgang (2026-12-05)

Prüfbericht `docs/pruefung/kb-hub.md`, erster Durchgang: FAIL wegen D44 und D50.

1. **D44, F-D11:** „skipped“ war nur mit `--nocapture` zu sehen (`eprintln!` wird vom Testlauf verschluckt). Jetzt schreibt `tests/support::notice` mit `writeln!(std::io::stderr(), …)` an der Umleitung vorbei, wie `kb-parse`; genutzt in `real.rs` (Überspringen und Messwerte) und `provide.rs` (Zweig „skipped“ von D16). Nachweis: `cargo test -p kb-hub` ohne Variablen zeigt die drei Zeilen `skipped: RAGOXIDE_TEST_RELEASE_DOWNLOAD is not set`, `… RAGOXIDE_TEST_NETWORK …`, `… RAGOXIDE_TEST_APP_MODELS_DIR …`.
2. **D50:** Die Fremdlast heißt jetzt „28 Python-Hintergrundprozesse“, der Hinweis auf den Ablageort der Hilfsdateien ist allgemein. Die ganze Datei und das README sind auf Werkzeug- und Ordnernamen durchsucht, ohne Treffer.
3. **F-D13, Beitritt nach Neubeginn:** Antwortete der Server auf `Range` mit 200 und trat danach ein weiterer Aufruf bei, meldete dieser zuerst den verworfenen Teil und dann weniger (`[2097152, 983040, …]`). Ursache: Der Startwert einer Übertragung wurde nur beim Wechsel der Art gesetzt (`jobs.rs`, `Publisher::report`), `Reporter::begin` meldete ihn. Jetzt setzt ein Neubeginn den Startwert auf 0. Test `download.rs::a_call_joining_after_the_file_started_over_reports_zero_first_and_then_rising` (8 MB, Teil 2 MiB, Neubeginn gedrosselt, Beitritt bei 0,4 bis 2 MiB auf der Platte): Der beitretende Aufruf meldet zuerst 0 und dann steigend, der erste fällt genau einmal. Gegenprobe (Zurücksetzen auf 0 entfernt): rot, der Beitretende meldet `[2097152, 524288, 1114112, …]`; danach zurückgesetzt und per Prüfsumme bestätigt.
4. **Zählung der Anfragen unter Plattenlast:** `quick()` in den Tests hat jetzt 10 s Lesepause statt 2 s, damit eine blockierte Platte keine automatische Fortsetzung auslöst (`offline.rs`, `provide.rs`, `process.rs` zählen genau). Die Tests der Lesepause setzen ihre eigene (500 ms); die Laufzeit der Testsuite bleibt gleich, weil kein Test auf diese Grenze wartet.
5. **Abbrechen in `Drop`:** entfernt, mit dem Feld `shutdown`. Begründung: Gegenprobe G11 des Prüfers zeigt, dass es nichts bewirkt. Jeder Aufruf leiht den Hub aus, der Hub kann also nicht freigegeben werden, solange `provide` oder `missing` läuft; und ein Ladeauftrag endet ohnehin innerhalb einer Sekunde, sobald kein Aufruf mehr wartet (Drop-Guard des geteilten Futures). Einen Test, in dem das Abbrechen wirkt, kann es deshalb nicht geben. Rustdoc von `LocalModelHub` und README beschreiben jetzt dieses Verhalten. D36 bleibt grün.
6. **Netz-Test:** prüft zusätzlich, dass `done_bytes` nach dem Fortsetzen nie unter den Teil fällt und steigt (belegt `206` von Hugging Face).
7. **Lock:** die Umstellung von `cssparser-macros` auf `syn` 3.0.10 steht jetzt im Abschnitt zu `Cargo.lock`.

Die Anmerkungen zu D04, D24 und D31 bleiben unverändert, offen zur Bestätigung durch den Inhaber.

Läufe nach der Nacharbeit (2026-12-05, `CARGO_BUILD_JOBS=6`): `cargo fmt --all --check` ohne Ausgabe; `cargo clippy --workspace --all-targets --all-features -- -D warnings` Exit 0 ohne Warnung; `cargo test -p kb-hub` ohne Variablen 75 bestanden, 0 fehlgeschlagen, mit den drei sichtbaren „skipped“-Zeilen; mit `RAGOXIDE_TEST_NETWORK=1` und `RAGOXIDE_TEST_APP_MODELS_DIR` 75 bestanden (Hugging Face 302 zu `us.aws.cdn.hf.co`, Fortsetzen bei 5.308.416 Byte, 6,9 MB/s; `missing` 2,9 / 3,5 / 5,0 s, mit Zwischenspeicher unter 1 ms; gemeinsamer Ordner danach unverändert, 14 Dateien); alle zehn Testprogramme 5-mal hintereinander: je 75 bestanden, 0 fehlgeschlagen. Kein Testordner blieb im Temp-Ordner. Der Workspace wurde nicht erneut getestet (folgt in der Integrationsprobe).

## Was gebaut wurde

`LocalModelHub` implementiert `kb_core::ModelHub`:

- `src/lib.rs`: Konstruktor (`new`, Testmittel `with_test_options`), `hardware`, `storage`, `provide`, `missing`, Vorabprüfung des Platzes (F-D8) und Aufräumen verwaister Teil-Dateien (F-D15) vor dem Holen.
- `src/jobs.rs`: ein Ladeauftrag je Datei als eigene Task, geteilt von allen wartenden Aufrufen (`futures::Shared` schwach im Verzeichnis gehalten); endet, wenn keiner mehr wartet. Jeder Aufruf meldet selbst seine Ereignisse (Takt nach F-D13, erstes Ereignis mit dem vorhandenen Teil, einmal 0 bei Neubeginn).
- `src/net.rs`: `reqwest`-Client (HTTPS nur, bis 10 Weiterleitungen, keine auf `http://`, Zeitgrenzen nach F-D9), Download mit `Range` ab der Länge der Teil-Datei, Prüfung von `206`/`Content-Range`, Neubeginn bei `200`, `416` als möglicherweise vollständige Teil-Datei, Grenze bei überzähligen Bytes, automatisches Fortsetzen nach ADR 0168, Fehlerkategorien nach F-D7, Testnaht (eigene Namensauflösung, zusätzliche Stammzertifikate, Proxy).
- `src/files.rs`: blockierende Dateiarbeit auf dem Thread-Pool: Prüfsumme mit Zwischenspeicher, Teil-Datei exklusiv geöffnet (F-D16) mit fortlaufender SHA-256 (F-D12), Kopie aus der Quelle, Verschieben, Löschen beschädigter Dateien (F-D14), verwaiste Teil-Dateien.
- `src/cache.rs` (F-D5), `src/layout.rs` (Arbeitsordner `partial files`, Pfadlänge F-D6), `src/system.rs` (F-D2, F-D3), `src/errors.rs`, `src/options.rs` (`Timings`, Testmittel).
- Tests: 76 Tests in 9 Testdateien (einer davon ist der Einstieg des Kindprozesses) plus ein Modultest, lokaler HTTPS-Server mit Test-Zertifizierungsstelle in `tests/support/mod.rs`; Messprogramm `examples/measure.rs`; `README.md`.

## Stand je Kriterium

| Kriterium | Stand | Beleg |
|---|---|---|
| D01 | erfüllt | Geändert sind nur `kb-hub/` und `Cargo.lock` (`git diff main --stat -- . ':!kb-hub'` zeigt nur `Cargo.lock`), nichts committet. |
| D02 | erfüllt | `kb-hub/Cargo.toml`: aus dem Workspace nur `kb-core`, `mock` nur unter `[dev-dependencies]`. |
| D03 | erfüllt bis auf CI | feste Versionen (`=`), Zweck und Lizenz in README und unten; alle Lizenzen in `allow` von `deny.toml`. `cargo deny` ist lokal nicht installiert, läuft in der CI. `reqwest` =0.13.5 mit `rustls` und `system-proxy`. |
| D04 | erfüllt mit Anmerkung | Wortsuche in `src`: einziger Treffer `reqwest::dns::Resolve` und seine Methode `resolve` in `src/net.rs` (Name vom Trait vorgegeben, Testnaht, keine Adresse). Keine 40- oder 64-stelligen Hexfolgen. Adresse unverändert aus `ModelFile::url`. Offen zur Bestätigung durch den Inhaber (Projektmanager: Anmerkung berechtigt, nichts ändern). |
| D05 | erfüllt | `concurrency.rs::hashing_copying_and_downloading_1_gb_leave_the_executor_free`: Laufzeit mit einem Thread, Kopie, Hashen und Download je 1 GB, Ticker alle 10 ms, längste Lücke deutlich unter 500 ms. |
| D06 | erfüllt | kein `unsafe` (Workspace-Lint `deny`), keine eigene Laufzeit in Aufrufen (`tokio::spawn`/`spawn_blocking` auf der Laufzeit des Aufrufers). |
| D07 | erfüllt | `construct.rs::hardware_reports_…`: gleich `TotalPhysicalMemory` (CIM) und `NUMBER_OF_PROCESSORS`, unter 100 ms; Stufe nur über `from_total_ram`. |
| D08 | erfüllt | `construct.rs::storage_…`: fünf Schreibweisen ergeben `canonical_path`, `free_bytes` gegen `Get-PSDrive` (≤ 100 MB), fehlender Ordner nutzt den Elternordner und legt nichts an, relativ ist `InvalidInput`. |
| D09 | erfüllt | ungültiges Manifest `Config`; nur `models_for`; Einträge in `on_tier`-Form; `provide.rs::both_tiers_work_whatever_the_hardware`, `below_the_minimum_…` (`InvalidInput`). |
| D10 | erfüllt | `provide.rs::provide_returns_every_model_in_order_…`. |
| D11 | erfüllt | `provide.rs::events_come_file_by_file_…`; `concurrency.rs::progress_comes_every_second_…` (50 MB gedrosselt, ≤ 20 je Sekunde, steigend, Stillstand ohne Ereignis). |
| D12 | erfüllt | `provide.rs::ingestion_can_start_while_the_server_holds_the_reranker`. |
| D13 | erfüllt | `provide.rs::below_the_minimum_neither_reranker_nor_drafter_…`. |
| D14 | erfüllt | `provide.rs::a_matching_file_is_used_as_it_is_without_any_request` (auch ohne laufenden Server). |
| D15 | erfüllt | `provide.rs::a_damaged_file_is_deleted_and_fetched_again`, `…_without_a_source_ends_with_model_…`. |
| D16 | erfüllt | Testmanifest: `a_file_without_checksum_is_model_…`; echtes `models.toml`: `the_real_manifest_ends_at_its_first_open_file_without_a_request` (heute Treffer an der ersten Parser-Datei; meldet „skipped“, sobald keine offene Datei mehr da ist). |
| D17 | erfüllt | `provide.rs::a_missing_file_without_a_source_is_model_and_earlier_files_stay_ready`. |
| D18 | erfüllt | `cache.rs::the_checksum_cache_avoids_hashing_again_and_survives_a_restart` (eigenes Testprogramm) (1,1 GB, 0 gelesene Bytes, < 100 ms, auch neue Instanz; Änderung erkannt; beschädigter Zwischenspeicher ohne Fehler). |
| D19 | erfüllt | `offline.rs::files_of_the_package_are_copied_…` (schreibgeschützte Quelle, vier Schreibweisen, Inhalt, Zeiten, Schreibschutz unverändert, keine Anfrage). |
| D20 | erfüllt | `offline.rs::a_file_missing_in_the_package_is_downloaded`; README nennt ADR 0076/0184. |
| D21 | erfüllt | `offline.rs::a_damaged_file_in_the_package_is_checksum_mismatch_…` (zweimal mit Quelle, keine Anfrage, danach ohne Quelle geladen). |
| D22 | erfüllt | `offline.rs::a_cancelled_copy_resumes_by_download_or_by_copy_from_its_part`. |
| D23 | erfüllt | `download.rs::redirects_to_another_host_…` (Range an Ursprung und CDN, jedes Byte einmal), `ten_redirects_…`, `a_redirect_to_http_is_network`. |
| D24 | erfüllt mit Anmerkung | nach Abbruch und nach `Network`: Range, erstes `Downloading` = n, Server sendet die Datei genau einmal. Nach `StorageFull` sendet der Server ein Byte doppelt: Das Byte, dessen Schreiben scheitert, ist schon übertragen (Test prüft `SIZE + 1`). Offen zur Bestätigung durch den Inhaber (Projektmanager: Anmerkung berechtigt, nichts ändern). |
| D25 | erfüllt | `download.rs::a_server_ignoring_the_range_restarts_…`. |
| D26 | erfüllt | `download.rs::wrong_bytes_are_checksum_mismatch_…`. |
| D27 | erfüllt | `download.rs::a_partial_download_never_lies_under_the_target_name` (Gegenprobe unten). |
| D28 | erfüllt | je ein Test: abgelehnte Verbindung, Namensauflösung (je 4 Versuche gezählt), Abbruch, Lesepause, 500, 503, 429 (je 4 Anfragen), 403, 407 (1), 404, 410 (`Model`, Teil gelöscht), 112, 39 (`StorageFull`), Fehler 23 (`Io`); danach gelingt der nächste Aufruf. |
| D29 | erfüllt | `provide.rs::too_little_free_space_is_storage_full_…`. |
| D30 | erfüllt | `provide.rs::a_path_longer_than_259_characters_…` (259 geht, 260 ist `Model`). |
| D31 | erfüllt mit Anmerkung | `Content-Range` überschritten: `Network`, Teil-Datei genau so lang wie angekündigt. Mehr als `Content-Length` kommt bei HTTP/1.1 nicht an (`hyper` liest genau so viel): Test zeigt, dass nichts davon in der Datei landet, das Ergebnis ist `Ok`, nicht `Network`. Endloser Strom ohne Ankündigung: `StorageFull`, Teil bleibt. Offen zur Bestätigung durch den Inhaber (Projektmanager: Anmerkung berechtigt, nichts ändern). |
| D32 | erfüllt | `concurrency.rs::a_token_cancelled_before_…`, `a_cancel_ends_hashing_copying_and_downloading_of_1_gb_within_a_second`, `a_dropped_future_works_like_a_cancel`. |
| D33 | erfüllt | `concurrency.rs::overlapping_calls_share_every_file_…`, `when_the_last_waiting_call_cancels_…`. |
| D34 | erfüllt | `process.rs::a_hard_kill_during_a_download_…` (Kindprozess, `TerminateProcess`). |
| D35 | erfüllt | `process.rs::a_file_fetched_by_another_process_is_io_…` (nach hartem Abbruch und nach normalem Ende). |
| D36 | erfüllt | `concurrency.rs::dropping_the_hub_ends_its_transfer_within_a_second`. Es wirkt das Ende eines Ladeauftrags ohne wartenden Aufruf; das frühere Abbrechen in `Drop` war wirkungslos und ist entfernt (siehe Nacharbeit). |
| D37 | erfüllt | `provide.rs::missing_lists_absent_damaged_and_unverifiable_files_…`. |
| D38 | erfüllt | `mock_compare.rs::the_package_behaves_like_the_mock` (11 Schritte gleich); Abweichungen im README. |
| D39 | erfüllt bis auf echte Firmennetze | nicht vertrauenswürdiges Zertifikat `Network` ohne Fortsetzung; Proxy 407 `Network` ohne Fortsetzung; Download durch Proxy mit weiter geprüftem Zertifikat; Kindprozess mit `HTTPS_PROXY` nutzt den Proxy, mit `NO_PROXY` nicht. Siehe „Proxy“ unten. |
| D40 | erfüllt | `download.rs::resumes_wait_their_pauses_…`, `the_standard_times_are_…`, Zählung bei 403/404/407/TLS/Proxy. |
| D41 | erfüllt | siehe „Nachweis D41“. |
| D42 | erfüllt | `memory.rs`: 2 GB laden, kopieren, hashen: Zuwachs 4,8 MB (Grenze 100 MB). |
| D43 | erfüllt | `process.rs::a_complete_run_writes_nothing_into_the_temp_folder_…` (Kindprozess mit `TEMP`/`TMP` auf leerem Ordner); Meldungen ohne Adressen nach Weiterleitung und ohne Inhalte. |
| D44 | erfüllt | mit beiden Variablen bestanden; ohne Variablen zeigt `cargo test -p kb-hub` drei Zeilen „skipped: <Variable> is not set“, auch ohne `--nocapture` (siehe Nacharbeit). |
| D45 | erfüllt | Messwerte unten, `examples/measure.rs`. |
| D46 | siehe Schlussläufe | |
| D47 | erfüllt | Gegenproben unten. |
| D48 | erfüllt | `README.md`. |
| D49 | erfüllt | dieser Bericht. |
| D50 | erfüllt | Bezeichner und Kommentare englisch, alle öffentlichen Elemente dokumentiert (`missing_docs`, `cargo doc` mit `-D warnings`), keine Benutzer-, Temp- oder Sitzungspfade und keine Werkzeughinweise (Suche ohne Treffer), UTF-8 ohne BOM, LF; Testordner über `tests/support::TestDir` (entfernt auch nach Panic, wartet bis 5 s auf noch offene Dateien); nach den Läufen kein `kb-hub-test-*` im Temp-Ordner. |
| D51 | NICHT TESTBAR | Release `models-1` fehlt; Test vorhanden (`real.rs::the_base_equipment_comes_from_the_release_and_hugging_face`), nicht ausgeführt. |

## Gegenproben (D47)

Je Kernregel eine kurze Mutation im Quelltext, gezielter Testlauf, sofort zurückgesetzt; nach jeder Probe `sha256sum -c` über `kb-hub/src/*.rs` gegen den Stand vorher: jedes Mal gleich.

| Regel | Mutation | Test | Ergebnis |
|---|---|---|---|
| erstes Ereignis auch bei Auftragsende vor dem ersten Lesen (zweite Nacharbeit) | letzter Zustand beim Ende nicht gemeldet | `a_fetch_that_ends_before_its_caller_looks_…` | rot |
| Neubeginn einer zu langen Kopie (zweite Nacharbeit) | Kopie meldet 0 ohne Kennzeichen | `a_part_longer_than_the_package_file_…` | rot |
| einmal 0 bei Neubeginn, auch für Beitretende (Nacharbeit) | Startwert bei Neubeginn nicht zurückgesetzt | `a_call_joining_after_the_file_started_over_…` | rot |
| nie unter dem Zielnamen | Teil-Datei = Zielpfad | `a_partial_download_never_lies_under_the_target_name` | rot |
| Prüfsumme vor dem Verschieben | Vergleich immer wahr | `wrong_bytes_are_checksum_mismatch_…` | rot |
| Range ab dem Teil | kein `Range`-Kopf | `a_cancelled_download_resumes_with_range_…` | rot |
| erstes Ereignis mit dem Teil | Start mit 0 gemeldet | `a_cancelled_download_resumes_with_range_…` | rot |
| Löschen nach `ChecksumMismatch` | Löschen ausgelassen | `wrong_bytes_are_checksum_mismatch_…` | rot |
| Schlüssel des Zwischenspeichers | Größe/Zeit ignoriert | `the_checksum_cache_avoids_hashing_again_…` | rot |
| gemeinsames Laden | laufenden Auftrag nie wiederverwendet | `overlapping_calls_share_every_file_…` | rot |
| Abbruch nur des eigenen Aufrufs | Abbruch stoppt alle Aufträge | `overlapping_calls_share_every_file_…` | rot |
| Reihenfolge nach `PROVIDE_ORDER` | Modelle umgekehrt | `events_come_file_by_file_…` | rot |

## Nachweis D41

`cargo test -p kb-hub` ohne die Variablen aus F-D11, gleichzeitig wurden die Verbindungen der Testprozesse abgetastet (zweimal: über `Get-NetTCPConnection`, 29 Abtastungen, 7 Testprogramme gesehen; über `tasklist` und `netstat -ano`, 41 Abtastungen, 104 Einträge). Gegenstellen waren nur `127.0.0.1` und `0.0.0.0` (lauschende Sockel), keine andere Adresse. Die Abtastung ist grob (eine bis drei Sekunden je Abtastung unter Last) und kann kurze Verbindungen übersehen; dazu kommt der Aufbau: Jeder Hub in den Tests außer `real.rs` nutzt die Testnaht, deren Namensauflösung nur `127.0.0.1` liefert, und `construct.rs` baut Hubs ohne Naht, ruft dort aber kein `provide` auf. Das Paket hat keine Telemetrie.

## Tests mit Netz und echten Dateien (D44)

Mit `RAGOXIDE_TEST_NETWORK=1` und `RAGOXIDE_TEST_APP_MODELS_DIR` (gemeinsamer Ordner der Pakete C, D, F) am 2026-11-27, 3 Tests bestanden:

- Hugging Face antwortete auf die Adresse aus `models.toml` mit HTTP 302 zum Host `us.aws.cdn.hf.co`. Abbruch bei 5.476.627 Byte, Fortsetzen mit erstem `Downloading` = 5.476.627, Prüfsumme richtig. 17.098.273 Byte in 2,6 s einschließlich Abbruch (6,6 MB/s).
- Gemeinsamer Ordner über Hardlinks in einem eigenen Testordner: `missing(Supported, Fast/Balanced/Thorough)` nennt genau die fehlenden Dateien und die ohne `sha256` (Parser-Modelle); 16,8 GB gehasht, erster Durchlauf 6,4 / 8,0 / 11,4 s, zweiter mit Zwischenspeicher 1,2 / 1,4 / 2,4 ms; keine Namensauflösung. Liste, Größen und Änderungszeiten der 14 Dateien im gemeinsamen Ordner vor und nach dem Test (und nach der Messung) gleich (Vergleich per PowerShell-Auflistung, außerhalb des Repos).
- Ohne Variablen melden die Tests „skipped: <Variable> is not set“. Die Zeile geht an der Ausgabeumleitung des Testlaufs vorbei (`writeln!(std::io::stderr(), …)` wie in `kb-parse`) und ist in jedem Lauf sichtbar.

## D51 für den Prüfer

Nach dem Release `models-1` und dem Eintragen in `models.toml` (`main` in den Branch holen):

`RAGOXIDE_TEST_RELEASE_DOWNLOAD=1 cargo test -p kb-hub --test real the_base_equipment -- --nocapture`

Der Test lädt die Grundausstattung (`provide(Supported, Fast)`, echtes `models.toml`, echte Hosts, ohne Testnaht) in den festen Ordner `%TEMP%\ragoxide-d51-models` (vorher geleert, in der Ausgabe genannt, danach als Modellordner für C40 stehen gelassen; Festlegung des Projektmanagers), bricht einmal mitten in einer Datei ab (sobald eine Datei über 20 MB hat), setzt fort, prüft jede SHA-256, `missing` leer und dass ein zweiter Aufruf nur `Verifying`/`Ready` meldet; er gibt Dauer und Durchsatz aus. Die Hosts der Weiterleitungen zeigt der Netz-Test oben; für alle Dateien misst sie der Test nicht.

## Messwerte (D45)

Rechner: Intel Core Ultra 7 155H (22 logische Prozessoren), Samsung SSD 990 PRO 2 TB (NVMe), Windows 11, 2026-11-27. Fremdlast: 28 Python-Hintergrundprozesse je auf einem vollen Kern, Gesamtlast 100 %; die Werte sind deshalb eher zu niedrig. Release-Bau, `cargo run --release -p kb-hub --example measure-hub -- <Arbeitsordner> <gemeinsamer Ordner>`:

| Messung | Wert |
|---|---|
| Kopieren 1 GB (mit Hashen beim Schreiben) | 407 MB/s (2,64 s) |
| Hashen 1 GB (`missing` ohne Zwischenspeicher) | 646 MB/s (1,66 s) |
| Laden 1 GB vom lokalen Server (TLS, eine Maschine) | 137 MB/s (7,84 s) |
| Laden über das Netz (D44, 17 MB mit Abbruch, Entwicklungsbau) | 6,6 MB/s |
| Hashen Gemma 4 E2B (3.106.738.272 Byte) | 377 MB/s (8,24 s) |
| `missing(Supported, Fast)`, erster Start, 4,14 GB gehasht | 5,48 s |
| `missing(Supported, Fast)`, zweiter Start mit Zwischenspeicher | 0,9 ms |
| Speicherzuwachs Laden + Kopieren + Hashen 2 GB (D42, Entwicklungsbau) | 4,8 MB; im Messprogramm mit 1 GB 7,8 MB |

## Schlussläufe

Alle am 2026-11-27 im Worktree, Entwicklungsprofil (`debug = 0`), `CARGO_BUILD_JOBS=6`, ohne die Variablen aus F-D11:

| Lauf | Ergebnis |
|---|---|
| `cargo fmt --all --check` | ohne Ausgabe |
| `cargo clippy -p kb-hub --all-targets --all-features -- -D warnings` | ohne Warnung |
| `cargo doc -p kb-hub --no-deps` mit `RUSTDOCFLAGS=-D warnings` | ohne Warnung |
| `cargo test -p kb-hub` (Stand 2026-11-27, nach der Nacharbeit 75) | 74 bestanden, 0 fehlgeschlagen, 0 ignoriert (Modultest 1, `concurrency` 8, `construct` 5, `download` 31, `memory` 1, `mock_compare` 1, `offline` 4, `process` 5, `provide` 15, `real` 3 mit „skipped“) |
| `cargo clippy --workspace --all-targets --all-features -- -D warnings` | Exit 0, keine Warnung (7 min 27 s) |
| `cargo test --workspace --no-fail-fast` | Exit 0: 75 Testprogramme, 567 bestanden, 0 fehlgeschlagen, 3 ignoriert (nicht in `kb-hub`) (18 min 25 s) |
| `cargo test -p kb-hub --test real` mit `RAGOXIDE_TEST_NETWORK=1` und `RAGOXIDE_TEST_APP_MODELS_DIR` | 3 bestanden (D51 „skipped“) |

Fremdlast: bei den Workspace-Läufen keine fremden Testläufe (vorher abgewartet, bis die Messung `c28` von Paket C fertig war); die Python-Hintergrundprozesse liefen weiter. Läufe nach der Pause siehe „Endstand“.

## Neue Abhängigkeiten

| Crate | Version | Zweck | Lizenz |
|---|---|---|---|
| `reqwest` | =0.13.5 (wie im Lock) | HTTP-Client; Features `rustls`, `system-proxy`, ohne Voreinstellungen (kein HTTP/2, kein `charset`) | MIT OR Apache-2.0 |
| `rustls` | =0.23.46 (schon im Lock) | TLS-Fehler am Typ erkennen | Apache-2.0 OR ISC OR MIT |
| `aws-lc-rs` | =1.19.0 | SHA-256 | ISC AND (Apache-2.0 OR ISC) |
| `sysinfo` | =0.40.4 | Speicher, logische Prozessoren | MIT |
| `fs4` | =1.1.0 | freier Platz für den Benutzer | MIT OR Apache-2.0 |
| `tokio` | =1.54.1 (wie `kb-store`) | Thread-Pool, Zeitgeber, Kanäle | MIT |
| Workspace: `async-trait`, `futures`, `serde`, `serde_json`, `tokio-util` | Workspace | Trait, geteilte Futures, Zwischenspeicher, Abbruch | MIT OR Apache-2.0 |
| nur Tests: `tempfile` =3.27.0, `tokio-rustls` =0.26.6, `rcgen` =0.14.10, `memory-stats` =1.2.0 | | Testordner, TLS-Server, Test-Zertifikate, privater Speicher | MIT OR Apache-2.0 |

HTTP und TLS: `reqwest` 0.13.5 mit `rustls` 0.23.46 über `hyper-rustls` 0.27.10, Prüfung über `rustls-platform-verifier` 0.7.1 (Windows-Zertifikatspeicher, MIT OR Apache-2.0), Krypto-Bibliothek `aws-lc-rs` 1.19.0 / `aws-lc-sys` 0.47.0 (ISC, Apache-2.0, MIT, BSD-3-Clause, MIT-0). Proxy aus der Registry über `windows-registry` 0.6.1 (MIT OR Apache-2.0). Unter Windows braucht der Bau zusätzlich nur einen C-Compiler (MSVC-Buildtools); NASM und CMake nicht, weil `rustls` `aws-lc-rs/prebuilt-nasm` setzt (Build-Ausgabe: „NASM command not found“, danach vorgebaute Objekte). Indirekt neu u. a. `webpki-root-certs` (CDLA-Permissive-2.0, in `allow`), `ntapi` (Apache-2.0 OR MIT, über `sysinfo`), `jni` (nur Android, über den Verifier). Keine direkte Abhängigkeit ist mir als nicht mehr gepflegt bekannt; `cargo deny check` lief lokal nicht (nicht installiert), die CI führt es aus.

Statt `sha2` (Workspace) hasht das Paket mit `aws-lc-rs`: Im Entwicklungsprofil (ohne Optimierung, `[profile.dev]` darf ich nicht ändern) schafft `sha2` 17 MB/s, `aws-lc-rs` rund 500 MB/s. Mit `sha2` dauerten die Tests mit Dateien von 1 bis 2 GB über 5 Minuten allein in `concurrency.rs`, jetzt rund 25 s.

## Änderungen an `Cargo.lock`

Nur Ergänzungen durch `kb-hub` (405 Zeilen dazu, 14 geändert): neue Pakete `aws-lc-rs`, `aws-lc-sys`, `cmake`, `fs_extra` (Build von `aws-lc-sys`), `rustls-platform-verifier`, `rustls-platform-verifier-android`, `jni-macros`, `simd_cesu8`, `webpki-root-certs`, `core-foundation` 0.9.4, `system-configuration`, `system-configuration-sys`, `objc2-io-kit` (Zielplattformen außer Windows), `windows-registry`, `sysinfo`, `ntapi`, `fs4`, `untrusted` 0.7.1, `jni` 0.22.4, `synstructure` 0.13.2, `memory-stats`, `rcgen`, `x509-parser`, `asn1-rs`, `asn1-rs-derive`, `asn1-rs-impl`, `der-parser`, `oid-registry`, `rusticata-macros`, `pem`, `yasna`, `data-encoding`, `bit-vec`. Der Eintrag `reqwest 0.13.5` bekommt die TLS-Abhängigkeiten, `kb-hub` seine Abhängigkeiten; die übrigen geänderten Zeilen sind Verweise, die jetzt die Version nennen (`"core-foundation 0.10.1"`, `"untrusted 0.9.0"`, `"jni 0.21.1"`, `"synstructure 0.14.0"`), weil von diesen Paketen nun zwei Versionen im Lock stehen. Keine bestehende Version wurde geändert. Eine Auflösung hat sich verschoben: `cssparser-macros` 0.7.1 nutzt jetzt `syn` 3.0.10 statt 2.0.119 (Anforderung `>=2,<4`, beides schon im Lock); ein neu aufgelöstes Lock von `main` mit den neuen Abhängigkeiten ergibt dieselbe Umstellung.

## Kandidaten für Änderungsanträge an `kb-core`

Keiner ist für die Kriterien nötig; `kb-core` ist unverändert.

1. Fortschritt in `Verifying` (F-D18 (1)): 7 GB zu hashen dauert Sekunden ohne Ereignis.
2. Methode zum Löschen der Modelle einer Stufe (F-D18 (2), ADR 0140).
3. Satz im Rustdoc von `provide` zur beschädigten Datei im Offline-Paket (F-D18 (3), ADR 0167).
4. Methode, die für eine Quelle die vollständigen Stufen nennt (F-D18 (4), ADR 0076/0184); zugleich die echte Zusage „nur kopieren“ aus ADR 0184.
5. Wortlaut von `ModelFileStatus::Verifying` („a file found …“) an das Verhalten von Mock und Paket anpassen: `Verifying` kommt für jede Datei (F-D18 (5)).
6. Bedeutung von `free_bytes` (für den Benutzer nutzbar, mit Kontingent) und die Kategorien aus F-D7 im Rustdoc (F-D18 (6)).
7. Neu: Rustdoc von `provide` sagen lassen, wessen Weg (Kopie oder Download) bei gleichzeitigen Aufrufen mit und ohne `source` gilt; heute bestimmt der Aufruf, der die Datei zuerst anfordert.
8. Neu: Rustdoc von `ModelFileStatus::Downloading` zu `total_bytes`: das Paket nennt `size_bytes` aus `models.toml` und ersetzt sie durch die Größe des Servers, sobald dieser sie nennt.

## Abweichungen und Festlegungen im Bau

- `aws-lc-rs` statt `sha2` zum Hashen (siehe oben).
- D24 nach `StorageFull`: ein Byte doppelt übertragen (das abgelehnte).
- D31 bei `Content-Length`: kein `Network`, weil die Bytes nie ankommen.
- Ein zweiter Prozess wird bis zu 2 s abgewartet, bevor `Io` kommt (dieselbe Wartezeit erlaubt einem gerade abgebrochenen Auftrag desselben Prozesses, seine Datei zu schließen).
- Automatisches Fortsetzen zählt je Ladeauftrag höchstens drei Fortsetzungen, auch wenn zwischendurch Bytes ankamen (wörtlich nach ADR 0168).
- „Nicht mehr in `models.toml`“ (F-D15) heißt: in keinem `models_for` einer Stufe; Teil-Dateien von Ausweichmodellen (nie bereitgestellt) werden entfernt.

## Offene Fragen

Zur Bestätigung durch den Inhaber (der Projektmanager hält die Anmerkungen für berechtigt): D04 (Treffer `resolve` als Name aus `reqwest`), D24 (nach `StorageFull` ein Byte doppelt), D31 (Überschuss über `Content-Length` kommt nicht an, Ergebnis `Ok`).

Sonst keine. Die zwei Fragen der ersten Fassung hat der Projektmanager am 2026-12-05 entschieden: D51 lädt in einen eigenen festen Ordner, den der Test nicht löscht und nennt (Modellordner für C40, im README beschrieben); für D41 genügt die Abtastung, ein Mitschnitt mit Administratorrechten ist nicht nötig.

## Nicht geprüft und warum

- Echte Proxys in Firmennetzen, Proxy aus der Windows-Registry, TLS-Prüfung mit eigenem Stammzertifikat eines Firmennetzes: kein solches Netz; die Registry-Einstellung des Rechners habe ich nicht verändert. Geprüft sind Proxy aus `HTTPS_PROXY`/`NO_PROXY` (Kindprozess), feste Proxy-Adresse, 407 und die Zertifikatsprüfung über den Windows-Verifier mit zusätzlichem Test-Stammzertifikat. Dass `reqwest` die Registry liest, belegt nur der Quelltext von `hyper-util` (`client::proxy::matcher`, `win::with_system`: `ProxyEnable`, `ProxyServer`, `ProxyOverride`; Umgebungsvariablen gehen vor).
- Echte volle Platte: nur über das Testmittel `WriteFault` mit den Fehlern 112 und 39.
- D51: Release `models-1` fehlt.
- `cargo deny check`: lokal nicht installiert.
- CI auf `windows-latest`: nicht gelaufen (kein Push).

## Endstand (2026-12-05)

Nach der Pause:

- Das Messprogramm heißt `measure-hub` (`[[example]]` in `kb-hub/Cargo.toml`), weil `kb-index` schon ein Beispiel `measure` hat und die Beispiele aller Crates im selben Ausgabeordner landen (cargo issue 6313, bei Paket F `LNK1104` in der CI). `cargo test --workspace --no-run` meldet keine Kollision (`grep -i collision` leer).
- D51 lädt nach Festlegung des Projektmanagers in den festen Ordner `%TEMP%\ragoxide-d51-models`, leert ihn vorher, nennt ihn in der Ausgabe und lässt ihn danach als Modellordner für C40 stehen (README, Abschnitt „Tests mit Netz und echten Dateien“).
- Die Testordner nutzen `TestDir` (`tests/support/mod.rs`), das beim Freigeben bis zu 5 s nachlöscht, wenn eine Hintergrund-Task eine Datei noch offen hält. Anlass waren zwei Testordner aus den Gegenproben (absichtlich falscher Code), die `tempfile` stillschweigend nicht entfernen konnte.

Läufe nach diesen Änderungen, 2026-12-05: `cargo test -p kb-hub` 74 bestanden, 0 fehlgeschlagen; `cargo fmt --all --check` ohne Ausgabe; `cargo clippy --workspace --all-targets --all-features -- -D warnings` Exit 0 ohne Warnung; `cargo test --workspace --no-run` Exit 0 ohne Kollision. Danach kein `kb-hub-test-*` im Temp-Ordner. Der volle Workspace-Testlauf ist der vom 2026-11-27 (oben); seitdem hat sich außerhalb von `kb-hub/tests`, `kb-hub/Cargo.toml` und der Doku nichts geändert.

Fehlt: D51 (Release `models-1`), `cargo deny` (CI). Nächster Schritt: unabhängige Prüfung.

## Aufräumen

Keine Worktrees, Container oder Builds außer dem `target` des Worktrees angelegt. Temporäre Test- und Messordner sind entfernt. Hilfsdateien liegen außerhalb des Repos.
