# Prüfbericht Nachprüfung macOS, Gruppe A (B18, ADR 0311)

- **Datum:** 2026-12-26
- **Bereich:** `main` bei `283cc46`, Worktree auf Branch `mac-nachpruefung-a`. Pakete: kb-core, schnittstelle, tor-1, kb-parse, kb-chunk, kb-models, kb-index, kb-store.
- **Grundlagen:** `docs/mac-release-plan.md` (B18, M10), ADR 0298 bis 0318, `docs/abnahme-<paket>.md`, bisherige Berichte in `docs/pruefung/` (`macos-tests.md`, `messprogramme-macos.md`, Paketberichte).
- **Umgebung:** MacBook Pro Apple M6, macOS 27.2 (Darwin 27.2.0), Rust 1.96.0, `protoc` aus Homebrew, `TMPDIR=/tmp/b18a`, eigener Bauordner im Worktree. Der Rechner war mit zwei weiteren Prüfern und Bau-Agenten geteilt (Last 2 bis 4).
- **Arbeitsweise:** Am Code nichts geändert. Gegenproben jeweils mit `sed`, Test ausgeführt, danach `git checkout` der Datei; `git status` am Ende sauber, außer diesem Bericht. Kein `kb-parse-worker` blieb übrig (`pgrep`).
- **Urteile:** PASS, FAIL mit Reproduktion, NICHT TESTBAR mit Grund, ZURÜCKGESTELLT (Windows, ADR 0300).

## Gemeinsame Läufe

| Lauf | Ergebnis |
| --- | --- |
| `cargo fmt --all --check` | Exit 0 |
| `cargo clippy -p kb-core -p kb-chunk -p kb-models -p kb-index -p kb-store -p kb-parse --all-targets --all-features --locked -- -D warnings` | Exit 0, keine Warnung |
| `cargo test -p <crate> --locked --no-fail-fast`, je Crate einzeln | alle grün, Zahlen je Paket unten; kein Flake, keine Wiederholung nötig |
| CI-Lauf 51422503466 (`29b9af4`, letzter Code-Stand vor `283cc46`; `283cc46` ändert nur `docs/abnahme-kb-hub.md` und `docs/todo.md`) | alle vier Jobs grün, im Job „macOS rust and ui“ jeder Schritt `success`: fmt, clippy (beide), `cargo test --workspace --locked --no-fail-fast`, Bindings, UI lint/check/test/build, App mit eingebetteter Oberfläche, E2E in Chromium und WebKit |
| CI-Lauf 51910112568 (`283cc46`) | bei Abschluss dieses Berichts: Windows-Job, UI-Job und llama-server-Job grün, macOS-Job lief noch |

## kb-core

Testlauf: 13 Testprogramme, 219 bestanden, 0 gescheitert, 0 ignoriert.

| Kriterium | Urteil | Beleg |
| --- | --- | --- |
| K03-mac CI zusätzlich auf `macos-latest` mit fmt, clippy, Tests; `cargo-deny` auf einer Plattform | PASS | `.github/workflows/ci.yml`, Job `macos` (`runs-on: macos-latest`) mit `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`, `cargo test --workspace --locked --no-fail-fast`; `cargo deny check` nur im Windows-Job. CI-Lauf 51422503466 grün. |
| K49-mac (Fassung 14) versteckt auf macOS: Punkt am Namensanfang oder `UF_HIDDEN`, Pakete; überwachter Ordner nie; `MockFiles` kennt das Merkmal, Tests wie K49 (1)–(3) | PASS | Rustdoc `Ingestor` (`kb-core/src/traits.rs:413-430`) nennt beide Plattformen, Pakete und den überwachten Ordner („a package or a folder such as `~/.notizen` on macOS“). `MockFiles`: `set_package`, `set_dot_names_hidden`, Vorgabe `cfg!(not(windows))` (`mock/files.rs:102-103, 428-442, 574-580`). Tests `k49_mac_1` bis `k49_mac_6` in `tests/scope_walk.rs` ohne `cfg`, auf macOS gelaufen und grün. Gegenprobe G1 (Paket nicht als versteckt): rot `k49_mac_1`, `_3`, `_4`. Gegenprobe G2 (Punktregel aus): rot `k49_mac_1`, `_4`, `_5`. |
| K54-mac „nur online“ nennt `SF_DATALESS`; Rustdoc von `MockFiles`/`set_online_only`; K54 (1)–(4) auf beiden Plattformen | PASS | `traits.rs:555-560` („on macOS the flag `SF_DATALESS`, such as a file in iCloud Drive“), `mock/files.rs:189-191, 416-421`, `README.md:129`. `k54_1` bis `k54_4` ohne `cfg`, grün. Gegenprobe G3 (`online_only` immer `false`): rot `k54_1`. |
| K50 (Junctions), K51 (halbes UTF-16-Surrogatpaar) | ZURÜCKGESTELLT (Windows, ADR 0300) | Laut Kopf der Abnahme ohne Mac-Gegenstück. Die `cfg(windows)`-Tests `scope_walk.rs:581-612` laufen auf macOS nicht. Die plattformneutralen `k50_*`-Tests über den Mock sind grün. |

Gesamturteil kb-core: **PASS**.

## schnittstelle

Kein eigenes Crate. Die Tests liegen bei `app/` und `ui/` und laufen im macOS-Job der CI. Einen eigenen Lauf von `app/` und `ui/` habe ich nicht gemacht, das gehört zu den Paketen der anderen Gruppen.

| Kriterium | Urteil | Beleg |
| --- | --- | --- |
| S04-mac S04 mit WKWebView statt WebView2; Verbindungen der WKWebView ausgenommen und in O35-mac mitgeschnitten | NICHT TESTBAR (Mitschnitt gehört zu O35-mac, Paket app, braucht die gebaute App mit Einrichtung und 10 Minuten Leerlauf) | Die Festlegung steht in `docs/abnahme-schnittstelle.md:18`, das Gegenstück in `docs/abnahme-app.md:157` (O35-mac) nennt die Prozesse der WKWebView je Ziel. Der statische Teil von S04 (kein Weg zu externen Diensten außer Download, Fähigkeiten des Fensters) ist plattformneutral und nicht Teil der `-mac`-Fassung. |
| S14-mac CI führt die Schritte von S14 zusätzlich auf macOS aus | PASS | Der macOS-Job hat fmt, clippy (Workspace mit `--all-features`, eine Obermenge von S14, dazu die echte App), `cargo test --workspace`, UI lint, check, test, build und E2E. `pnpm e2e --project=webkit` ergibt mit dem Skript `playwright test --project=chromium` beide Projekte (`ui/package.json:19`, `ui/playwright.config.ts:20-29`). Lauf 51422503466: alle Schritte `success`. |

Gesamturteil schnittstelle: **PASS**, S04-mac bleibt bis O35-mac offen.

## tor-1

Kein Crate, kein Testlauf.

| Kriterium | Urteil | Beleg |
| --- | --- | --- |
| T07-mac steht fest, was auf dem Referenzgerät mit Metal zu messen ist (`docs/mac-release-plan.md`, „Messungen auf dem Referenzgerät“) | PASS | Der Abschnitt nennt `llama-server` je Stufe (F38-mac), Embedder und Reranker (C28-mac), Antwort über I (I45-mac), Parser (F-A3-mac), MCP (J04-mac), App (O19-, O20-, O48-mac) sowie die Summe im gemeinsamen Speicher gegen die Stufen und gegen 16 GB (M8). Gegen alle `-mac`-Kriterien der Abnahmen geprüft (grep „Referenzgerät“): jedes Messkriterium auf dem Referenzgerät steht in der Liste. Die Messungen selbst sind B17. |

Gesamturteil tor-1: **PASS**.

## kb-parse

Testlauf: 8 Testprogramme, 98 bestanden, 0 gescheitert, 0 ignoriert. 24 Meldungen „übersprungen, RAGOXIDE_TEST_MODELS_DIR ist nicht gesetzt“. Auf dem Rechner liegen keine Parser-Modelle (`mdfind layout_heron_int8.onnx` ohne Treffer).

| Kriterium | Urteil | Beleg |
| --- | --- | --- |
| A06-mac Worker endet nach `kill -9` des Aufrufers in ≤ 5 s, zehnmal hintereinander, ohne `unsafe`, Gegenprobe rot | PASS ohne Modelle | Weg nach ADR 0303: Wächter-Thread an stdin (`kb-parse/src/worker.rs:89-111`), der Parser hält das Schreibende (`parser.rs:295`). `a06_mac_the_worker_ends_when_its_caller_is_killed`: je Lauf 10 Runden mit `SIGKILL`. Im Gesamtlauf längstens 0,059 s, in drei Einzelläufen 0,387, 0,399 und 0,390 s, also 40 Runden, alle unter 5 s. Gegenprobe G6 (Aufruf `end_with_caller()` entfernt): rot `a06_mac_…_killed` („still running 5 s after its caller was killed“, `process.rs:766`) und `the_worker_ends_with_its_own_code…`. |
| A06-mac, Teil „mitten in einer großen PDF“ | NICHT TESTBAR (keine Parser-Modelle auf dem Rechner) | `a06_mac_…_during_a_large_pdf` meldet „übersprungen“. Offen bleibt wie im Bericht `kb-parse.md` (Mac-Nacharbeit), ob `exit` neben laufenden ONNX-Threads ohne Hänger endet. |
| A61-mac CI auf `macos-latest` grün, Formate ohne Modelle | PASS | Der macOS-Job führt `cargo test --workspace` mit `RAGOXIDE_TEST_PARSE_WORKER` und ohne Modellvariable aus, Lauf 51422503466 grün. Eigener Lauf ohne Modelle ebenso grün. |
| A70-mac Aufräumen alter Arbeitsordner auf macOS, Sperre über `File::try_lock`, ohne `unsafe`; Tests mit Kindprozess; Gegenprobe ohne Sperre rot | PASS | `open_exclusive` mit `file.try_lock()` außerhalb von Windows (`parser.rs:465-477`), `sweep` plattformneutral (`:491-503`). `a70_mac_the_folder_of_a_killed_caller_goes_and_that_of_a_living_one_stays` grün. Gegenprobe G7 (`try_lock` entfernt): rot, `process.rs:834` („folder of a living caller touched“). |
| F-A3-mac Messung auf dem Referenzgerät | NICHT TESTBAR (B17) | Messung auf dem Referenzgerät mit Modellen. |

Gesamturteil kb-parse: **PASS** für das ohne Modelle Prüfbare.

## kb-chunk

Keine Kriterien mit `-mac` (grep in `docs/abnahme-kb-chunk.md` ohne Treffer). Testlauf: 7 Testprogramme, 63 bestanden, 0 gescheitert, 0 ignoriert. clippy und fmt sauber.

Gesamturteil kb-chunk: **PASS** (Testlauf).

## kb-models

Testlauf ohne Modelle: 10 Testprogramme, 57 bestanden, 0 gescheitert, 0 ignoriert. Die Modelltests (c05, c09, c11 bis c24 usw.) melden „übersprungen“.

| Kriterium | Urteil | Beleg |
| --- | --- | --- |
| C07-mac Ordner mit `/`, Leerzeichen, abschließendem `/`, `.` und `..`, Umlaut in NFD; `\\?\` und Laufwerksbuchstabe sind Windows | PASS | `tests/construction.rs:59-99` (`#[cfg(target_os = "macos")]`) prüft den Ordner, `/`, `//`, `/./`, `/../…/.` und NFD gegen NFC (`Pru\u{308}f`), jede Form gibt denselben Vektor; `\\?\…` und `C:\Modelle` ergeben `InvalidInput`. Grün. Gegenprobe G5a (abschließenden `/` abweisen, `runtime.rs:49`): rot. G5b (NFD-Schreibweise abweisen): rot. |
| C28-mac Zielwert `embed_query` unter Fremdlast auf dem Referenzgerät | NICHT TESTBAR (B17) | Messung auf dem Referenzgerät. |
| C33-mac CI auf `macos-latest` grün | PASS | Lauf 51422503466, macOS-Job grün, darin `cargo test --workspace`. |

Versuch mit echten Modellen: Lauf mit `RAGOXIDE_TEST_APP_MODELS_DIR=/Users/kerker/ragoxide-mess/app-models`, 15 Tests rot mit „bge-reranker-v2-m3/tokenizer.json: No such file or directory“. Der Ordner auf dem Rechner ist unvollständig: Im Reranker-Ordner liegt nur `model_int8.onnx`. Das ist ein Mangel der Umgebung, kein Befund am Paket. Den gemeinsam genutzten Ordner habe ich nicht verändert. Damit ist der Lauf mit Modellen (Teil von C33) hier NICHT TESTBAR.

Gesamturteil kb-models: **PASS**.

## kb-index

Testlauf: 11 Testprogramme, 68 bestanden, 0 gescheitert, 1 ignoriert (`child_process_snapshot`, läuft nur als Kindprozess eines anderen Tests).

| Kriterium | Urteil | Beleg |
| --- | --- | --- |
| E60-mac Verbindungen mit Bordmitteln von macOS gemessen; sonst wie E60 (Test und Messprogramm aus E50 ohne Verbindung außer zur eigenen Maschine) | PASS | Eigene Messung mit `kb-index/tools/netzprobe.sh` (`lsof -nP -i -a -p <pids>` für den Prozess und alle Nachfahren). `netzprobe.sh cargo test -p kb-index --locked --offline`: 190 Abfragen in 39 s, keine Verbindung gesehen, Tests grün, Exit 0. Messprogramm im Release-Bau `netzprobe.sh target/release/examples/measure 5000,100000`: 114 Abfragen in 18 s, keine Verbindung, Exit 0, exakte Kosinus-Reihenfolge „yes“. Kontrolle der Probe: eine Python-TCP-Verbindung zu `1.1.1.1:80` wurde gesehen (`ESTABLISHED`), „Verbindung nach außen“. Methode und Grenze (Verbindungen kürzer als ein Abfrageschritt) stehen in `kb-index/README.md:152` und `BERICHT.md:91-92`. |
| E51-mac CI auf `macos-latest` grün, mit `protoc` | PASS | Der macOS-Job hat den Schritt „Install protoc“ (`taiki-e/install-action`), Lauf 51422503466 grün. |

Gesamturteil kb-index: **PASS**.

## kb-store

Testlauf: 9 Testprogramme, 70 bestanden, 0 gescheitert, 2 ignoriert (`measure` und `tests::crash::measure_opening_after_a_cut_off_write`, beide Messungen für den Bericht, keine Prüfung).

| Kriterium | Urteil | Beleg |
| --- | --- | --- |
| G09-mac `document_by_path` mit anderer Groß- und Kleinschreibung, doppeltem und abschließendem `/`, `.` und `..`, NFD statt NFC; `\\?\`, Laufwerk und UNC sind Windows | PASS | `tests/contract.rs:209-265` (`records_are_found_by_path_in_the_spellings_of_macos`): alle genannten Schreibweisen finden den Datensatz, auch unter `/Volumes/…`. Andere Pfade finden nichts, die Windows-Schreibweisen sind `InvalidInput`. Grün. Gegenprobe G4 (`.nfc()` in `kb_core::path_key` entfernt): rot an `contract.rs:233`. |

Gesamturteil kb-store: **PASS**.

## Gegenproben

| | Mutation | Ergebnis |
| --- | --- | --- |
| G1 | `mock/files.rs`: `entry.hidden = attributes.hidden` (ohne `package`) | rot: `k49_mac_1`, `k49_mac_3`, `k49_mac_4` |
| G2 | `mock/files.rs`: Punktregel mit `false &&` abgeschaltet | rot: `k49_mac_1`, `k49_mac_4`, `k49_mac_5` |
| G3 | `mock/files.rs`: `online_only` immer `false` | rot: `k54_1` |
| G4 | `kb-core/src/document.rs`: `path_key` ohne `.nfc()` | rot: `records_are_found_by_path_in_the_spellings_of_macos` |
| G5a | `kb-models/src/runtime.rs`: Ordner mit abschließendem `/` abweisen | rot: `the_folder_may_be_given_in_the_spellings_of_macos` |
| G5b | `kb-models/src/runtime.rs`: Ordner mit `u\u{308}` abweisen | rot: derselbe Test |
| G6 | `kb-parse/src/worker.rs`: Aufruf `end_with_caller()` entfernt | rot: `a06_mac_…_killed`, `the_worker_ends_with_its_own_code…` |
| G7 | `kb-parse/src/parser.rs`: `file.try_lock()?` entfernt | rot: `a70_mac_…` |

Nach jeder Gegenprobe kam `git checkout` der Datei. Danach war `git status` sauber und kein Worker übrig.

## Hinweise (kein Befund)

- C07-mac prüft die Mac-Schreibweisen nur am Embedder. Der Reranker nutzt dieselbe Funktion `runtime::locate`, die Prüfung ist also mittelbar abgedeckt. Die Windows-Fassung C07 ist genauso aufgebaut.
- `RAGOXIDE_TEST_APP_MODELS_DIR` auf diesem Rechner (`~/ragoxide-mess/app-models`) ist für Läufe mit Modellen unbrauchbar, weil `tokenizer.json` des Rerankers fehlt. Für B17 vorher ergänzen.
- Timing: kein Flake in diesem Durchgang. Die Nachlaufzeiten von A06-mac lagen unter Last bei höchstens 0,4 s, die Grenze ist 5 s.

## Nicht geprüft

- Alles mit Modellen: A06-mac mit großer PDF, übrige Modelltests von kb-parse, Lauf von kb-models mit echten Modellen (C33 zweiter Lauf). Grund: Keine Parser-Modelle auf dem Rechner, der Ordner der App-Modelle ist unvollständig.
- Messungen auf dem Referenzgerät (F-A3-mac, C28-mac): B17.
- S04-mac: Mitschnitt der Verbindungen der App und der WKWebView gehört zu O35-mac (Paket app).
- Eigene Läufe von `app/` und `ui/` für S14-mac: nur über die CI belegt.
- Ausgang des CI-Laufs 51910112568 auf `283cc46` im macOS-Job (lief noch). Der letzte abgeschlossene Lauf auf demselben Code (`29b9af4`) ist grün.
- Windows-Teile (K50 Junctions, K51): ZURÜCKGESTELLT nach ADR 0300.
- `cargo deny`: nur in der CI.

## Gesamturteil

**PASS** für alle acht Pakete: kb-core, schnittstelle, tor-1, kb-parse, kb-chunk, kb-models, kb-index und kb-store. Kein FAIL. NICHT TESTBAR bleiben F-A3-mac und C28-mac (B17), S04-mac (O35-mac), A06-mac mit großer PDF und die Modellläufe (keine vollständigen Modelle auf dem Rechner). ZURÜCKGESTELLT nach ADR 0300 sind K50 (Junctions) und K51.
