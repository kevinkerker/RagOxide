# Bericht Paket H, kb-ingest

Stand 2026-12-12, nach der Nacharbeit zum ersten bis vierten Prüfdurchgang (Abschnitte „Nacharbeit nach dem … Prüfdurchgang“; Bau 2026-12-11). Zahlen in „Ergebnis der Prüfläufe“ gelten für den Stand nach der Nacharbeit zum vierten Prüfdurchgang (nur Tests). Gebaut nach `docs/abnahme-kb-ingest.md` Fassung 4 mit `docs/abnahme-kb-core.md` Fassung 12. Fassung 12 von `kb-core` (K49 bis K56, ADR 0188 bis 0194) ist auf `main` (f868d7f). Der Satz der Spezifikation, sie sei „noch nicht umgesetzt“, ist damit überholt. Worktree auf dem Branch `paket-h-kb-ingest`, ohne Commit.

## Was gebaut wurde

`FileIngestor` ist die Umsetzung von `kb_core::Ingestor` über das echte Dateisystem, mit `sync` und `watch`. Aufbau von `src/`:

| Datei | Inhalt |
|---|---|
| `lib.rs` | öffentlicher Typ, Konstruktor, Zeitwerte, Testhilfen |
| `pass.rs` | die fünf Schritte eines Abgleichs, Zähler und Ereignisse |
| `survey.rs` | Durchlauf mit übergangenen Einträgen und Junctions in Runden |
| `process.rs` | Verarbeiten und Entfernen in der Reihenfolge F3, Fehler nach F2 |
| `queue.rs` | gemeinsame Warteschlange als geteilte Futures ohne eigene Tasks |
| `watch.rs` | Überwachung, Ruhezeit, Prüfabstände |
| `fs.rs` | nur lesender Dateizugriff: Attribute, Junctions, Hashen |
| `util.rs` | Wettlauf mit dem Token, Blocking-Pool |

Umfang: 2.800 Zeilen in `src/` mit 6 Einheitentests und 6.340 Zeilen in `tests/` mit 114 Integrationstests, einer davon `#[ignore]` (Messwerte). Die Beschreibung, alle Zuordnungen und die Abweichungen vom Mock stehen im `README.md`.

## Ergebnis der Prüfläufe

Alle Läufe vom 2026-12-12 im Worktree, nach der dritten Nacharbeit, mit `CARGO_BUILD_JOBS=6`:

| Prüfung | Ergebnis |
|---|---|
| `cargo fmt --all --check` | sauber |
| `cargo clippy --workspace --all-targets --all-features -- -D warnings` | sauber |
| `cargo test --workspace` | Exit 0; 652 bestanden, 0 fehlgeschlagen, 4 ignoriert (darunter `h56_measurements`); nach der dritten Nacharbeit zweimal mit je 651 |
| `cargo test -p kb-ingest` | 119 bestanden, 0 fehlgeschlagen, 1 ignoriert, siehe Aufschlüsselung |
| `cargo clippy -p kb-ingest -- -D warnings` (ohne `test-support`) | sauber |
| `RUSTDOCFLAGS=-D warnings cargo doc -p kb-ingest --no-deps` | ohne Warnung |
| `cargo check --workspace --all-targets --locked` | sauber, `Cargo.lock` passt |

Aufschlüsselung von `cargo test -p kb-ingest`:

| Testdatei | Bestanden | Ignoriert |
|---|---|---|
| Einheitentests | 6 | 0 |
| `cancel` | 11 | 0 |
| `contract` | 2 | 0 |
| `executor` | 4 | 1 (`h56_measurements`) |
| `mock_parity` | 1 | 0 |
| `process` | 23 | 0 |
| `progress` | 7 | 0 |
| `scope` | 16 | 0 |
| `special` | 37 | 0 |
| `watch` | 11 | 0 |
| `watch_pieces` | 1 | 0 |

Ein Doc-Test ist nicht vorhanden.

**Dauer je Test (H05):** Jeder der 112 Integrationstests lief nach der zweiten Nacharbeit (2026-12-12) einzeln und ohne Zusatzlast, Debug-Bau, zusammen 112,7 s und alle grün.

- **Über 10 s:** `h47_hashing_512_mb_does_not_load_the_file_slow` (21,5 s), `h32_dropping_sync_…_slow` (13,0 s) und `h38_five_thousand_files_at_once_are_all_read_slow` (10,8 s). Alle drei tragen `_slow`.
- **Vorsorglich gekennzeichnet:** `h31_…listing_ten_thousand_files…_slow`.
- **Tests der Nacharbeiten:** höchstens 6,8 s (`h33_a_cut_while_cleaning_up_…`). Die beiden Tests zu B3 brauchen je etwa 5,2 s, denn sie hashen zwei Dateien von 100 MB. Alle übrigen brauchen unter 4 s.
- **Dritte Nacharbeit:** Die beiden geänderten bzw. neuen Tests liefen danach einzeln ohne Last: `h45_a_junction_held_open_for_a_moment_…` 0,4 s, `h22_a_store_or_index_error_leaves_files_that_only_waited_…` 3,4 s. Die übrigen Tests sind unverändert; ihre Zeiten oben gelten weiter.

## Kriterien

Die Zuordnung Kriterium zu Test steht im README, Abschnitt „Zuordnung Kriterium zu Test“. Hier stehen je Kriterium Umsetzung und Stand. Alle genannten Tests sind grün.

| Kriterium | Umsetzung | Stand |
|---|---|---|
| H01 | `FileIngestor: Ingestor + Send + Sync`; `contract.rs` prüft `Arc<dyn Ingestor>` in `KnowledgeBase::new` mit `MockAnswerer` und dass die Futures `Send` sind. Kein fester Pfad und kein `env::var` in `src/` (grep). | Test grün |
| H02 | Nur `kb-core` aus dem Workspace; `mock` nur in `[dev-dependencies]`; feste Versionen; Lizenzen siehe unten; kein HTTP, TLS oder Netz im Baum. | Nachweis unten |
| H03 | Gegenüber der Basis f868d7f sind nur `kb-ingest/` und `Cargo.lock` geändert (`git status`; `git diff --stat f868d7f -- . ':!kb-ingest'` zeigt nur `Cargo.lock`, 84 Zeilen hinzugefügt). `git diff --quiet main -- kb-core` meldet keinen Unterschied. | Nachweis unten |
| H04 | fmt, clippy, test, doc grün; `missing_docs` und `unsafe_code = "deny"` über die Workspace-Lints, kein `unsafe` in `src/` und `tests/`. | grün |
| H05 | Nur Mock-Kette und eigene Hüllen; jeder Test nutzt `tempfile`-Ordner, `Lib::drop` stellt entzogene Rechte wieder her. Nach allen Läufen liegt kein `kb-ingest-test-*`-Ordner im Temp. Tests über 10 s tragen die Endung `_slow`. | Messung unten |
| H06–H13 | `pass.rs` (`check_folders`, `drop_stale_exclusions`, Entfernen), `survey.rs` (`gone`) | Tests grün; `Io` in H07 echt über `icacls /deny` getestet, also TESTBAR |
| H14–H19 | `process.rs` (`run`, `ingest`), `pass.rs` (`shortcut`, `document_id`) | Tests grün |
| H20–H24 | `process.rs` (`fail`, `component`, `unreadable`), `pass.rs` (`keep_failure`) | Tests grün |
| H25–H29 | `pass.rs` (`RunCtx`), `queue.rs`, Semaphore mit `MAX_PARALLEL_FILES` | Tests grün |
| H30–H33 | `lib.rs` (Prüfung vor dem Start), `util.rs` (`race`, `blocking`), `process.rs` (`after_cancel`, zuerst Datensatz `Queued`), `queue.rs` (Interesse je Lauf) | Tests grün; H33 mit 44 Schnitten und den Reproduktionen A und B |
| H34–H41 | `watch.rs` | Tests grün |
| H42 | `fs.rs` (`verbatim` für lange Pfade), `canonical_path` überall | Test grün |
| H43 | `survey.rs` (`skip`); Attribute echt über `attrib +H`/`+S` gesetzt, auch „System“ | Tests grün, alles TESTBAR |
| H44 | `fs::only_online`, `process.rs` (`online_only`); Attribut `+O` (Offline) echt über `attrib` gesetzt | Tests grün; echter Platzhalter NICHT TESTBAR, siehe „Nicht geprüft“ |
| H45 | `survey.rs` (Runden, `decide`, `covered`), `fs.rs` (`resolve`, `junction_target`, `is_volume_root`, `link_kind`); Junctions und symbolische Links echt angelegt (Entwicklermodus an). Fall (5) echt: Junction auf `C:\` und Junction auf den Volume-GUID-Pfad von `C:` (`mountvol C: /L`), so wie ein eingehängtes Laufwerk verknüpft ist. | Tests grün, alle 18 Fälle TESTBAR; Reproduktionen C und D grün, Restpunkt offen (siehe Nacharbeit, B2) |
| H46–H48 | `util::blocking` (Blocking-Pool), `fs::hash` (strömend, `CancelReader`), keine Schreibaufrufe in `src/` | Tests grün; Messwerte unten |
| H49 | `mock_parity.rs`: Folge wie gefordert, Vergleich nach Abgleich von Kennung, Ordnerpfad, Hash, Größe und Zeit | grün, ohne zugelassene Abweichung |
| H50, H51 | README, Abschnitte „Zuordnung Regel zu Test“ und „Gegenproben“ | Gegenproben unten |
| H52 | `README.md` | liegt vor |
| H53 | Bezeichner und Kommentare englisch, README und Bericht deutsch; grep ohne Treffer auf Werkzeug- oder Herstellernamen; feste Pfade nur als Testwerte in Einheitentests (`C:\`, `c:\ablage\…`); alle Textdateien UTF-8 ohne BOM mit LF (geprüft) | erfüllt |
| H54 | dieser Bericht | liegt vor |
| H55 | `kb-core` unverändert; keine weitere Abweichung vom Vertrag nötig | siehe Änderungsantrag |
| H56 | `executor::h56_measurements` | Werte unten |
| F1 | Konstruktor mit fünf `Arc`, drei Zeitwerte als Konstanten, `with_*` zum Verkürzen; `contract::f1_…` prüft die Standardwerte | grün |
| F2–F13 | siehe README; Tests wie dort zugeordnet | grün |
| F14 | Messwerte ohne Zielwert | unten |

## Gegenproben (H51)

Ausgeführt mit einem Skript außerhalb des Repos. Es ersetzt eine Stelle in `src/`, führt den genannten Test aus und stellt die Datei danach wieder her. Nach allen Gegenproben ist `src/` byteweise gleich der Sicherung von vorher (`diff -r`). Alle 15 wurden rot. Die Gegenproben 16 bis 21 der Nacharbeit stehen im Abschnitt „Nacharbeit nach dem ersten Prüfdurchgang“; Nr. 8 und 9 liefen dort erneut gegen den geänderten Code.

| Nr. | Regel | Bruch | Ergebnis |
|---|---|---|---|
| 1 | Abkürzung nur bei gleicher Größe und Zeit | `record.size_bytes == Some(meta.size)` aus `shortcut` entfernt | rot: `h15_unchanged_size_and_time_…` |
| 2 | `Unchanged` nur bei `Indexed` | `shortcut` und `run` lassen jeden nicht `Failed`-Datensatz zu | rot: `h15_unchanged_requires_an_indexed_record` |
| 3 | Fehlen nur wenn gesehen | in `gone` hält `Seen::Unreadable` nicht mehr auf | rot: `h12_…` |
| 4 | Nicht verfügbarer Ordner behält seine Dokumente | Bedingung „Wurzel gelistet“ in `gone` entfernt | rot: drei `h07_…` |
| 5 | Ausschluss entfernt | `let gone = false || …` statt `!settings.in_scope(..) || …` | rot: `h11_out_of_scope_…` |
| 6 | Verschachtelter Ordner behält seine Dateien | `check_folders` lässt Ordner aus, die in einem anderen liegen | rot: `h08_a_deregistered_…` |
| 7 | Regel für erneute Versuche | `keep_failure` auch für `Io` | rot: `h21_…` |
| 8 | Zustand nach Abbruch | `after_cancel` ohne `index.delete_document` (nach der Nacharbeit: der Aufruf zwischen den beiden `upsert(Queued)` entfernt) | rot: `h31_a_cancel_inside_…` |
| 9 | Reihenfolge der Schreibvorgänge (F3) | `upsert(Queued)` vor dem Parser entfernt | rot: `h33_…` |
| 10 | Jede Datei einmal je Lauf | `dedup_by` gleicher `path_key` in `survey.rs` entfernt | rot: `f7_…` |
| 11 | Gemeinsame Warteschlange | `jobs.get("")` statt `jobs.get(key)`: kein laufender Auftrag wird gefunden | rot: `h28_two_runs_at_once_share_the_queue` |
| 12 | Fehlerzuordnung (F2) | Fehler von `Index::add` als Fehler der Datei | rot: `h22_errors_of_index_and_store_end_the_call` |
| 13 | H45 (2) Schleife | Regel „Ziel enthält den Ordner der Junction“ entfernt | rot: `h45_02_…` |
| 14 | H45 (4) kleinster `path_key` | Sortierung nur nach Runde und Tiefe („erster Fund gewinnt“) | rot: `h45_04_…` |
| 15 | H45 (17) frühere Entscheidungen bleiben | `covered` ohne `self.targets.contains(&key)` | rot: `h45_17_…` |

Vier erste Fassungen von Gegenproben blieben grün, weil eine zweite Stelle dieselbe Regel absichert. Sie wurden ersetzt bzw. der Test geschärft:

- **Nr. 5:** Erst blieb der Test grün, weil das Dokument im ausgeschlossenen Ordner auch über „nachweislich fehlend“ entfernt wurde. Der Test liegt jetzt unter einem nicht lesbaren Ordner (`W\Sub` entzogen, `W\Sub\Tief` ausgeschlossen), sodass nur die Regel zum Umfang entscheidet.
- **Nr. 10:** Erst wurde die Prüfung „verschachtelter überwachter Ordner“ im Durchlauf entfernt. Das blieb grün, weil das `dedup_by` gleicher Schlüssel dieselbe Datei auch dann nur einmal führt. Jetzt bricht die Gegenprobe das `dedup_by`.
- **Nr. 11:** Erst blieb der Test grün, weil die Abkürzung über `queue.busy` greift und ein Auftrag ohne `Full` ohnehin nicht für `Full` gilt. Jetzt findet die Gegenprobe gar keinen laufenden Auftrag.
- **Nr. 15:** Erst wurde `entered.contains` in `skip` entfernt. Das blieb grün, weil `covered` über `targets` dasselbe leistet. Jetzt bricht die Gegenprobe `covered`.

Die Gegenprobe des Prüfers zu H33 („Reihenfolge aus F3 an einer Stelle vertauscht“) entspricht Nr. 9.

## Abweichungen vom Mock

Vollständig im README, Abschnitt „Abweichungen vom `MockIngestor`“, 14 Punkte. Der Vergleichstest H49 braucht keine davon: Für die Folge aus H49 sind beide nach dem Abgleich der echten Werte gleich.

## Auslegungen

Wo die Spezifikation offen ist, habe ich die Variante gewählt, die mir am besten vertretbar scheint:

1. **H23, Schritt 1:** Ein relativer oder leerer Eintrag unter den überwachten Ordnern wird ohne Ereignis ausgelassen. Ein solcher Eintrag unter den Ausschlüssen wird in Schritt 2 gestrichen und als `ExclusionRemoved` mit seinem Pfad, wie er war, gemeldet. Er liegt in keinem überwachten Ordner, und `canonical_path` lehnt ihn ab.
2. **H36, Schritt 2 in `watch`:** Veraltete Ausschlüsse streicht `watch` nur im ersten Abgleich, nicht in späteren Durchgängen. Der Umfang von `watch` steht fest, bis es neu startet.
3. **H34:** In Durchgängen nach dem ersten meldet `watch` Dateien, die über die Abkürzung unverändert sind, nicht. Sonst erschiene bei jeder Meldung zu einem Ordner jede Datei darin als `Unchanged`. Der erste Abgleich und `sync` melden sie.
4. **H25:** `Queued` kommt nur für Dateien, die einen Auftrag bekommen. Für Entfernte und Dateien über die Abkürzung kommt nur der Endzustand (Stufen dürfen fehlen).
5. **H24, F2:** Fehler der Bausteine übernimmt H mit `Error::to_string()`. Das sind die Texte der Bausteine, nicht die von H. Der Test prüft, dass auch diese bei den Mocks keinen Inhalt tragen. Ein Panic-Text nennt den Baustein und den Pfad, nicht den Inhalt des Panics, denn der könnte Dateiinhalt sein.
6. **F5:** Eine Datei, die zwischen Auflisten und Lesen verschwindet, bekommt einen Datensatz `Failed { NotFound }`, wenn sie vorher keinen hatte. So hat der Endzustand eine Entsprechung in der Bibliothek, und der nächste Lauf entfernt sie nach Regel 3.
7. **H19:** Eine Umbenennung nur in Groß- und Kleinschreibung behält Datensatz, Kennung und die alte Schreibweise des Pfads. Der Pfad gilt nach `path_key` als derselbe, und ein neuer `upsert` würde nur die Anzeige ändern. Einen Grund dafür gibt der Vertrag nicht.
8. **H06:** Von mehreren Schreibweisen eines Ordners nimmt H die erste, die sich auflisten lässt, sonst die erste. So meldet ein Eintrag in einer nicht erreichbaren Schreibweise den Ordner nicht als nicht verfügbar, wenn eine andere Schreibweise geht.
9. **H38:** Der Test mit 5.000 Dateien läuft über eine eigene Testhilfe `FastStore`. Sie hält die Datensätze nach Kennung und Pfad, lehnt eine zweite Kennung für einen Pfad ab wie der echte Speicher und reicht alles Übrige an `MockStore` weiter. Grund: `MockStore::upsert_document` rechnet für jeden vorhandenen Datensatz den `path_key` neu aus. Bei 5.000 Dateien sind das etwa 12,5 Millionen Aufrufe, und der Test lief damit über mehrere Minuten. Dasselbe gilt für den Messlauf über 10.000 unveränderte Dateien (H56).
10. **H38, Zeitrahmen:** „innerhalb von 2 s kopiert“: Der Test schreibt die 5.000 Dateien so schnell wie möglich. Das dauerte 2,0 bis 2,4 s, also etwa den geforderten Rahmen, nicht weniger.
11. **H45 (5):** Ein Laufwerk lässt sich im Test nicht ohne Adminrechte einhängen. Getestet wird deshalb eine Junction auf den Volume-GUID-Pfad von `C:`; ein Einhängepunkt ist genau das. Die Erkennung (`is_volume_root`) hat zusätzlich einen Einheitentest.
12. **K49 (2), Teil „Laufwerksstamm“:** Ein Laufwerksstamm wie `E:\` als überwachter Ordner lässt sich im Test nicht verwenden, denn dort darf kein Test lesen oder schreiben. Belegt ist der Fall über einen versteckten und einen System-Ordner als überwachte Ordner. `C:\` trägt diese Attribute ebenfalls.
13. **H02, `futures`:** `futures` steht in `kb-ingest/Cargo.toml` mit fester Version `=0.3.34` statt über `workspace = true`. Grund: H02 verlangt eine feste Version für jede fremde Abhängigkeit, und der Eintrag im Workspace (`0.3.32`) ist nicht fest. `0.3.34` ist die Version, die `Cargo.lock` schon führt. Das Lock ändert sich dadurch nicht.

## Änderungsantrag an `kb-core`

**Stand Teile a bis f:** Teile a bis f sind als Fassung 12 umgesetzt, geprüft und auf `main`. H stützt sich darauf und braucht keine weitere Änderung am Vertrag. `kb-core` ist unverändert.

**Weitere Kandidaten:** keiner, der H bindet. Zur Abwägung, ohne dass H darauf wartet:

1. **`MockStore::upsert_document` ist O(n):** Das Ablehnen einer zweiten Kennung für einen Pfad (K42) rechnet bei jedem Aufruf `path_key` für jeden Datensatz aus. Bei Tests mit tausenden Dateien dominiert das die Laufzeit. Für H38 und H56 brauchte H deshalb eine eigene Hülle (Auslegung 9). Vorschlag: `MockStore` hält einen Index nach `path_key`. Das ist eine Änderung nur am Mock, nicht am Vertrag.
2. **Rustdoc von `Ingestor::watch`, Satz „new, changed, deleted, excluded and re-included files are handled as they appear“:** Er steht neben „A running `watch` keeps the scope it started with“ (Stolperstein der Spezifikation). Vorschlag: „excluded and re-included“ streichen oder auf den Neustart verweisen. Das ist nur Rustdoc; H folgt schon dem zweiten Satz (H36).

## Abhängigkeiten und Lizenzen

`cargo-deny` ist lokal nicht installiert. Die Lizenzen stammen deshalb aus `cargo metadata`, über alle Pakete im Baum von `kb-ingest` (normal und dev, alle Ziele). Alle stehen in der Liste `allow` von `deny.toml`. Die Workspace-Crates tragen die Lizenz des Workspaces.

| Crate | Version | Zweck | Lizenz |
|---|---|---|---|
| `tokio` | `=1.54.1` | Blocking-Pool, Zeitgeber, Semaphore (F10, gleich `kb-store`) | MIT |
| `futures` | `=0.3.34` | geteilte Futures, Kanäle, `select` | MIT OR Apache-2.0 |
| `notify` | `=9.0.0` | Dateiüberwachung | CC0-1.0 |
| `junction` | `=2.1.0` (Windows) | Junction oder Link, Ziel lesen | MIT |
| `tempfile` | `=3.27.0` (dev) | Testordner | MIT OR Apache-2.0 |

Der Baum bringt außerdem mit:

- **neu im Lock:** `notify-types` 2.3.1 (MIT OR Apache-2.0); unter Linux `inotify` 0.11.5 und `inotify-sys` 0.1.8 (ISC); unter BSD `kqueue` 1.2.1 und `kqueue-sys` 1.1.2 (MIT);
- **schon vorher im Lock:** `walkdir` (Unlicense/MIT), `xxhash-rust` (BSL-1.0), `mio` (MIT), `libc`, `log`, `bitflags`, `windows-sys`, `scopeguard`, `pin-project-lite` (MIT OR Apache-2.0) und weitere.

`cargo tree -p kb-ingest -e normal --target all` enthält keine Bibliothek für HTTP, TLS oder Netzverbindungen (geprüft auf hyper, reqwest, rustls, native-tls, openssl, ureq, h2, curl).

## Änderungen an `Cargo.lock`

Gegenüber `main` sind nur Zeilen hinzugekommen, keine geändert oder entfernt (84 Zeilen):

- **neue Pakete:** `notify` 9.0.0, `notify-types` 2.3.1, `junction` 2.1.0, `inotify` 0.11.5, `inotify-sys` 0.1.8, `kqueue` 1.2.1, `kqueue-sys` 1.1.2;
- **im Eintrag `kb-ingest`:** die Abhängigkeiten `futures`, `junction`, `kb-ingest` (Selbstbezug der Dev-Abhängigkeit mit Feature `test-support`), `notify`, `tempfile` und `tokio`;
- **im Eintrag `mio`:** die neue Abhängigkeit `log`. `notify` schaltet unter Linux und BSD bei `mio` das Feature `log` ein; `log` selbst lag schon im Lock.

Die Nacharbeit hat das Lock nicht geändert: `junction` bleibt Abhängigkeit (siehe B2).

Beim ersten Auflösen hatte Cargo nebenbei die `syn`-Abhängigkeit von `cssparser-macros` von `syn 2.0.119` auf `syn 3.0.10` umgestellt. Das gehört nicht zu diesem Paket, deshalb habe ich die Zeile zurückgesetzt. Danach läuft `cargo check --workspace --all-targets --locked` ohne Änderung durch.

## Messwerte (H56)

Entwicklungsrechner: Intel Core Ultra 7 155H (16 Kerne, 22 logische Prozessoren), 32 GB RAM, Samsung SSD 990 PRO, Windows 11 Pro. Datum 2026-12-11. Gemessen mit `cargo test [--release] -p kb-ingest --test executor h56_measurements -- --ignored --nocapture`, ohne weitere Last. Es gibt keine Zielwerte (F14).

| Messung | Debug | Release |
|---|---|---|
| Erster Lauf über 1.000 kleine Dateien, Mock-Kette mit `MockStore` | 17,55 s, 57 Dateien/s | 2,93 s, 341 Dateien/s |
| Zweiter Lauf über 10.000 unveränderte Dateien (`FastStore`, Auslegung 9) | 1,23 s, 0 Dateien gehasht | 0,34 s, 0 Dateien gehasht |
| Hashen einer Datei von 512 MB | 10,55 s, 49 MB/s | 0,58 s, 883 MB/s |
| Arbeitsspeicher beim Hashen (Zuwachs des Working Set, H47) | +0,0 MB | +0,0 MB |
| `watch`: Änderung bis Endzustand, Ruhezeit 2 s, drei Messungen | 2,221 s, 2,222 s, 2,220 s | 2,268 s, 2,218 s, 2,218 s |

Anmerkungen:

- **1.000 Dateien:** Im Debug-Bau kostet `MockStore::upsert_document` einen großen Teil, weil es bei jedem Aufruf jeden Datensatz durchgeht (siehe Änderungsantrag, Kandidat 1).
- **Testdatei für das Hashen:** Die Datei von 512 MB ist über `set_len` angelegt, also mit Nullen gefüllt und unter NTFS dünn besetzt. Der Wert zeigt den Durchsatz von Lesen und `content_hash`, nicht den der Platte.
- **Hashen:** Gemessen ist ein Lauf mit `Full` über die eingelesene Datei. Er hasht sie ganz, und weil der Hash gleich bleibt, folgt kein Parser.
- **Arbeitsspeicher:** Der Zuwachs ist der höchste Working Set des Prozesses während des Hashens (über `tasklist` alle 100 ms) minus dem Wert davor. Im Test zu H47 lag er in allen Läufen, auch unter Last, bei höchstens +0,1 MB.
- **`watch`:** Die Verzögerung ist die Ruhezeit von 2 s plus die Bündelung von 200 ms plus die Verarbeitung.

## Zeitabhängige Tests unter Last

Die vier Testdateien mit zeitabhängigen Tests (`watch`, `progress`, `cancel`, `executor`) liefen sechsmal hintereinander im Debug-Bau. Dabei hielten 22 Prozesse in Dauerschleife alle 22 logischen Prozessoren voll ausgelastet. Die Tests liefen wie üblich parallel. Ohne Last liefen sie in allen Läufen des Tages grün.

| Messwert | Grenze | ohne Last | unter Last, 6 Runden |
|---|---|---|---|
| H31 Abbruch bis Rückkehr (Parser, Chunker, Embedder) | 500 ms | 0,26–0,33 ms | 0,13–0,32 ms |
| H31 Abbruch beim Hashen von 512 MB | 500 ms | 0,2 ms | 0,10–0,18 ms |
| H31 Abbruch beim Auflisten von 10.000 Dateien | 500 ms | 0,03 ms | 0,016–0,027 ms |
| H33 Schnitte | alle | 44 | 44, alle grün |
| H46 längste Lücke: Auflisten / Hashen / `watch` | 50 ms | 35 / 26 / 27 ms | höchstens 45,9 / **51,3** / 46,7 ms |
| H46 dieselbe Lücke ohne Arbeit auf der Laufzeit (Vergleich) | – | – | 26,6–38,9 ms |
| H47 Zuwachs Working Set | < 64 MB | 0,0 MB | 0,0–0,1 MB |
| H34 neue Datei eingelesen (Ruhezeit 200 ms) | Ruhezeit + 5 s | 403 ms | 404–408 ms |
| H37 Ordner wieder verfügbar und gelesen (Prüfabstand 500 ms) | – | 504 ms | 503–506 ms |
| H38 5.000 Dateien geschrieben / eingelesen | alle, keine doppelt | 2,0–2,4 s / 15,2 s | 2,4–3,3 s / 11,5–19,0 s |
| H39 `watch` nach dem Abbruch beendet | 1 s | 0,28 ms | 0,30–0,46 ms |
| H41 Änderung ohne Meldung gefunden (Abgleich alle 3 s) | – | 2,97 s | 2,97–3,04 s |

Unter Last waren 5 von 6 Runden ganz grün. In Runde 1 scheiterte `h46_the_executor_is_never_blocked` einmal mit 51,3 ms im Abschnitt „Hashen“. Wegen des Abbruchs von `cargo test` liefen `watch` und `progress` in dieser Runde nicht; in den fünf übrigen Runden waren sie grün.

Bewertung des Fehlschlags in Runde 1:

- **Laufzeit-Thread wartet nur:** Beim Hashen arbeitet der Thread der Laufzeit nicht. Das Hashen läuft auf dem Blocking-Pool, und die Laufzeit wartet nur auf den Zeitgeber.
- **Grundlinie durch den Zeitgeber:** Die Lücke von etwa 27 ms ohne Last kommt von der Auflösung des Zeitgebers unter Windows (15,6 ms). Der Ticker wacht nach 10 ms frühestens beim zweiten Takt auf.
- **Vergleichsmessung:** Ich habe sie danach in den Test aufgenommen. Derselbe Ticker allein auf der Laufzeit, ohne jede Arbeit, kam unter Last schon auf 38,9 ms.
- **Folgerung:** Die Überschreitung um 1,3 ms ist der Planung des Betriebssystems bei voll ausgelasteter Maschine zuzuschreiben, nicht dem Paket.
- **Grenze unverändert:** Die Grenze von 50 ms habe ich nicht gelockert. Das Risiko, dass der Test auf einer stark belasteten Maschine scheitert, steht unter „Offen“.

## Nacharbeit nach dem ersten Prüfdurchgang

Grundlage: Prüfbericht `docs/pruefung/kb-ingest.md`, erster Durchgang, FAIL mit B1 und B2. Geändert sind nur Dateien in `kb-ingest/`; `Cargo.lock` und `kb-core` sind gegenüber dem Bau unverändert.

### B1 (F3, H33): Aufräumen nach Abbruch

**Ursache:** `Work::after_cancel` löschte zuerst Chunks und Inhalt und setzte erst danach den Datensatz auf `Queued`. Es läuft auch bei einem Datensatz, der noch `Indexed` mit Hash ist: bei einem Abbruch während Stat oder Hash einer eingelesenen Datei und im Fehlerzweig von `process()`. Ein Schnitt oder ein Fehler des letzten `upsert` hinterließ deshalb einen `Indexed`-Datensatz ohne Chunks. Die Abkürzung hielt diesen Zustand danach fest.

**Behebung:** `after_cancel` setzt jetzt zuerst `upsert(Queued, ohne Hash)`, dann folgen `Index::delete_document` und `Store::delete_document`, zuletzt wieder `upsert(Queued, ohne Hash)`. Scheitert der erste Schreibvorgang, bleiben Index und Inhalt unberührt. `fail()` und `remove()` hatten schon die richtige Reihenfolge; einen weiteren Weg zum Aufräumen gibt es nicht.

**Tests:**

- `cancel::h33_a_cut_while_cleaning_up_after_a_cancel_leaves_no_indexed_record_without_chunks` stellt Reproduktion A nach. Eine eingelesene Datei von 200 MB wird bei einem Lauf mit `Full` während des Hashens abgebrochen. Der Lauf wird direkt nach `Index::delete_document` im Aufräumen fallen gelassen. Geprüft wird: I1 und I2 gelten, der Datensatz ist `Queued` ohne Hash, und ein neuer Ingestor über derselben Bibliothek stellt Datensatz und Chunks wieder her.
- `cancel::h33_a_full_disk_while_updating_size_and_time_keeps_the_chunks_of_the_indexed_record` stellt Reproduktion B nach. Die Änderungszeit wird um 120 s verschoben, und jedes `upsert_document` und `Store::delete_document` scheitert mit `StorageFull`. Der Aufruf endet mit `StorageFull`, Datensatz und Chunks bleiben, und I1 und I2 gelten. Nach dem Ende der Störung ergeben ein neuer Ingestor mit `Normal` und mit `Full` `Unchanged`, und die Chunks bleiben.
- **Gegenprobe 16:** alte Reihenfolge, das erste `upsert(Queued)` entfernt. Beide Tests werden rot. Gegenprobe 9 („`upsert(Queued)` vor dem Parser entfernt“) macht weiter `h33_a_hard_cut_…` rot.

### B2 (H45, F13): Junction, die gleichzeitig offen ist

**Ursache:** `junction::get_target` öffnet den Analysepunkt mit `share_mode(0)`. Hält ein anderer Lauf oder ein anderes Programm ihn offen, scheitert das mit Fehler 32 (Freigabeverletzung). Der Bau wertete jeden Fehler als „kein Mount Point“, also als symbolischen Link, und entfernte die Dokumente dahinter.

**Suche nach einem Weg ohne exklusives Öffnen:** Ich habe in einem Wegwerf-Crate außerhalb des Repos geprüft, welche Wege ohne `unsafe` bleiben:

- `std::fs::symlink_metadata`, `read_link` und `FileType` (auch `FileTypeExt`) unterscheiden Junction und symbolischen Link nicht; selbst die Hashes der `FileType` sind gleich.
- `read_link` liefert für beide ein Ziel.
- Der Tag des Analysepunkts steht in `WIN32_FIND_DATA.dwReserved0`. In den sicheren Hüllen, die im Lock liegen oder die ich angesehen habe (etwa `winsafe`), ist dieses Feld privat.
- Mit `windows-sys` ginge es über `FindFirstFileW` oder `GetFileInformationByHandleEx` mit Freigabe für alle, aber nur mit `unsafe`. Das ist im Workspace verboten (`unsafe_code = "deny"`).

Einen Weg ohne exklusives Öffnen und ohne `unsafe` habe ich damit nicht gefunden. Nach dem Auftrag bleibt dieser Teil offen; siehe unten.

**Umgesetzte Milderung** in `fs::link_kind`. Die Prüfung entscheidet nach der Antwort von `get_target`:

| Antwort | Art des Eintrags | Folge |
|---|---|---|
| Ziel gelesen | `Junction` | wie bisher |
| genau „not a reparse tag mount point“ | `Symlink` | wird übergangen, wie bisher |
| Freigabeverletzung (Fehler 32) | – | bis zu sechs Versuche, mit Pausen von 1, 2, 4, 8, 16 und 32 ms |
| jeder andere Fehler, oder Fehler 32 nach dem letzten Versuch | neue Art `EntryKind::Unknown` | zählt in `survey.rs` wie ein nicht lesbarer Ordner (`Seen::Unreadable`); die Dokumente darunter bleiben |

Im Wegwerf-Crate zeigte sich außerdem: Ein exklusiv gehaltener Analysepunkt hindert weder das Lesen noch das Auflisten durch die Junction, noch `symlink_metadata` oder `read_link`. Gesperrt ist nur das Öffnen des Analysepunkts selbst. `junction` bleibt deshalb Abhängigkeit; das Lock ändert sich nicht.

**Tests:**

- `special::h45_a_junction_held_open_by_another_handle_keeps_its_documents` stellt Reproduktion C nach. Ein eigener Handle hält den Analysepunkt einer Junction ohne Freigabe offen (`FILE_FLAG_OPEN_REPARSE_POINT`). Läufe mit `Normal` und `Full` entfernen dabei nichts; Datensätze, Chunks und Inhalte bleiben. Nach dem Freigeben entfernt auch der nächste Lauf nichts.
- `special::h45_two_runs_at_once_over_twenty_junctions_remove_nothing` stellt Reproduktion D nach: 20 Junctions und 40 Runden mit je zwei Läufen zugleich (`Normal` mit `Normal` bzw. `Full` im Wechsel). Kein `Removed`, und die Bibliothek bleibt bei 20 Dokumenten.
- **Gegenprobe 17:** Jeder Fehler der Prüfung gilt wieder als Link. `h45_a_junction_held_…` wird rot.
- **Gegenprobe 18:** derselbe Bruch, `h45_two_runs_…` wird rot.

### V2 bis V4, V6, V7

- **V2:** Der Test `h38_a_file_written_in_pieces_is_processed_once` nutzt jetzt eine Ruhezeit von 1 s statt 300 ms und wartet danach 1,5 s.
- **V3:** Der Teil „Hashen“ von `h31_…` bricht erst ab, wenn ein Hashvorgang nachweislich begonnen hat. Dafür gibt es die neue Testhilfe `hashes_started` (Feature `test-support`); sie zählt in `process.rs`, bevor `fs::hash` auf dem Blocking-Pool beginnt.
- **V4, M15:** `watch::h34_the_first_pass_of_watch_drops_stale_exclusions` prüft, dass der erste Abgleich von `watch` einen veralteten Ausschluss streicht und `ExclusionRemoved` meldet; ein vorhandener Ausschluss bleibt. Gegenprobe 19 (`drop_exclusions: false` im ersten Abgleich): rot.
- **V4, M12:** `progress::h28_a_full_run_does_not_take_the_outcome_of_a_job_without_full` behandelt einen Lauf mit `Full`, der auf eine Datei trifft, die ein Lauf mit `Normal` gerade verarbeitet. Der Lauf mit `Full` wartet und vergleicht die Datei danach selbst. Erwartet werden: `Normal` ergibt `Indexed`, `Full` ergibt `Unchanged`, die Datei wird zweimal gehasht und je Änderung einmal geparst. Gegenprobe 20 (ein laufender Auftrag gilt immer): rot.
- **V6 (P8):** `watch` merkt sich beim Einrichten die Erstellungszeit jedes überwachten Pfads. In jedem Schritt der Schleife vergleicht es sie neu, also spätestens bei jeder Ordnerprüfung, und meist schon nach dem Durchgang, den die Meldungen des Löschens auslösen. Weicht die Zeit ab, wird die Überwachung neu eingerichtet und der Ordner sofort abgeglichen. NTFS überträgt die Erstellungszeit bei Ordnern nicht auf einen neu angelegten mit gleichem Namen; das habe ich im Wegwerf-Crate geprüft. Bei Dateien tut NTFS das über einige Sekunden. Test: `watch::h37_a_folder_deleted_and_created_anew_is_watched_again`.
  - Der Test wartet, bis der Durchgang nach dem Löschen den neuen, leeren Ordner gesehen hat. Erst danach schreibt er die neue Datei.
  - Die erste Fassung schrieb die Datei nach festen 300 ms. Sie blieb bei der Gegenprobe grün, weil der Durchgang zum Löschen die Datei mitnahm.
  - Gegenprobe 21 (Erstellungszeit nicht verglichen): rot, die Datei wird bis zum Ende der Wartezeit von 15 s nicht eingelesen.
- **V7:**
  - README, Abschnitt F3: der Weg „Aufräumen nach Abbruch“ und die Zusage „vor jedem Eingriff erst `Queued`“ sind neu.
  - README, F12: der Satz zu H33 nennt jetzt genau, was nach einem Schnitt bleibt.
  - README, „`watch`“ und „Bekannte Grenzen“: die neue Überwachung nach dem Neuanlegen eines Ordners.
  - README, „Junctions“: die Prüfung der Art mit ihrer Grenze.
  - README, Zuordnungstabellen und Gegenproben: ergänzt.
  - Bericht und README nennen jetzt `log` im Eintrag `mio` des Lock.

### Gegenproben der Nacharbeit

Gleiches Verfahren wie oben, am 2026-12-12 gegen den Stand nach der Nacharbeit. Nach jeder Gegenprobe wurde die Quelle wieder hergestellt; `git status` und der folgende volle Testlauf zeigen den sauberen Stand.

| Nr. | Regel | Bruch | Ergebnis |
|---|---|---|---|
| 8 (neu) | Zustand nach Abbruch | `index.delete_document` zwischen den beiden `upsert(Queued)` entfernt | rot: `h31_a_cancel_inside_…` |
| 9 (erneut) | F3 beim Verarbeiten | `upsert(Queued)` vor dem Parser entfernt | rot: `h33_a_hard_cut_…` |
| 16 | B1 | erstes `upsert(Queued)` in `after_cancel` entfernt | rot: `h33_a_cut_while_cleaning_up_…`, `h33_a_full_disk_…` |
| 17 | B2 | jeder Fehler der Prüfung gilt als Link | rot: `h45_a_junction_held_open_…` |
| 18 | B2 | wie 17 | rot: `h45_two_runs_at_once_…` |
| 19 | M15 | erster Abgleich von `watch` ohne Schritt 2 | rot: `h34_the_first_pass_…` |
| 20 | M12 | `(Process { full }, Process { full: wanted }) => true` | rot: `h28_a_full_run_does_not_…` |
| 21 | V6 | Erstellungszeit nicht verglichen | rot: `h37_a_folder_deleted_…` (nach Schärfung des Tests, siehe V6) |

### Offen gelassen, mit Empfehlung

Diese Punkte brauchen eine Entscheidung des Inhabers. Ich habe sie nicht umgesetzt.

- **V1 (H46, Robustheit in der CI):**
  - Stand: Die Grenze von 50 ms bleibt. Der Test gibt die Vergleichszeile „idle runtime“ schon aus, sie geht aber nicht in die Bewertung ein.
  - Empfehlung: H46 so fassen, dass die längste Lücke mit Arbeit höchstens so groß sein darf wie die Lücke ohne Arbeit plus ein fester Rand, etwa 25 ms. Eine Alternative ist das Beste aus drei Messungen gegen die feste Grenze.
  - Beides lockert die Grenze nicht bei ruhiger Maschine. Es trennt aber die Planung des Betriebssystems vom Verhalten des Pakets. Das wäre ein Änderungsantrag an die Spezifikation.
- **V5 (Umfang von `watch` nach einem gestrichenen Ausschluss):**
  - Stand: `watch` streicht im ersten Abgleich einen veralteten Ausschluss, behält ihn aber in seinem eigenen Umfang bis zum Neustart (Auslegung 2). Das ist vertragsgemäß.
  - Empfehlung: Nach dem ersten Abgleich mit den aktualisierten Einstellungen weiterarbeiten. Die Oberfläche zeigt den Ausschluss dann nicht mehr, und `watch` verhält sich passend dazu.
  - Das ist eine kleine Änderung in `watch.rs` (Einstellungen nach dem ersten Abgleich neu lesen). Sie widerspricht „keeps the scope it started with“ nicht, denn der Umfang selbst ändert sich durch das Streichen nicht: Ein fehlender Pfad liegt in keinem Umfang. Trotzdem ist es eine Auslegung des Vertrags und bleibt deshalb offen.
- **O1 (`InvalidInput` aus `Store::upsert_document`):**
  - Stand: Der Fehler beendet den Aufruf.
  - Empfehlung: Ihn als Fehler der Datei führen, wie bei `Index::add` und `Store::save_content`. F2 nimmt `InvalidInput` „zu den Daten genau eines Dokuments“ aus, und ein abgelehnter Datensatz betrifft genau ein Dokument.
  - Vorbehalt: Bei `upsert_document` scheitert gerade der Schreibvorgang, der den Zustand der Datei festhält. Die Datei hätte dann keinen Datensatz `Failed`, und nach Regel 5 käme sie bei jedem Lauf wieder dran. Das sollte die Entscheidung mit festlegen, gegebenenfalls als Klarstellung in F2.
- **B2, Restpunkt (exklusives Öffnen des Analysepunkts):**
  - Stand: Die Prüfung der Art öffnet den Analysepunkt weiter kurz ohne Freigabe für andere. Die eigenen Läufe stören sich dadurch nicht mehr, und kein Dokument geht mehr verloren.
  - Ein anderes Programm, das genau in diesem Moment die Junction selbst öffnet (etwa um sie zu löschen oder umzubenennen), bekommt aber eine Freigabeverletzung. Das widerspricht dem Sinn von F13 im Kleinen. Lesen und Auflisten durch die Junction sind nicht betroffen.
  - Empfehlung: eine kleine Funktion mit `unsafe`, als begründete Ausnahme nur für diese Stelle. Sie öffnet mit `FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE` und liest den Tag über `GetFileInformationByHandleEx(FileAttributeTagInfo)`, oder sie nimmt `FindFirstFileW` ohne Öffnen.
  - Die Alternative ist ein gepflegtes Crate mit sicherer Hülle für den Tag des Analysepunkts. Das wäre eine neue Abhängigkeit nach ADR-Prüfung.
  - Beides braucht eine Entscheidung (Ausnahme von `unsafe_code = "deny"` bzw. neue Abhängigkeit).
- **V8 (Hinweis):** `junction` versucht bei `PermissionDenied`, im Token des Prozesses `SeCreateSymbolicLinkPrivilege` zu aktivieren. Das wirkt auf den ganzen Prozess. Mit der Empfehlung zu B2 fiele `junction` für die Prüfung der Art weg. Zum Lesen des Ziels ließe sich `std::fs::read_link` nehmen, und das Crate könnte ganz entfallen.

### Zeitabhängige Tests unter Last nach der Nacharbeit

Am 2026-12-12 liefen die vier Testdateien `watch`, `progress`, `cancel` und `executor` im Debug-Bau, je mit `--no-fail-fast`. Es gab zwei Reihen zu je drei Runden. In der ersten Reihe liefen 22 Prozesse in Dauerschleife, in der zweiten 44, auf 22 logischen Prozessoren. Bei 22 Prozessen zeigte `Win32_Processor` eine Auslastung von etwa 64 %. Ohne Last waren vorher alle 106 Integrationstests einzeln grün.

| Messwert | Grenze | 22 Prozesse, 3 Runden | 44 Prozesse, 3 Runden |
|---|---|---|---|
| Dauer der Runde | – | 45,8–51,8 s | 46,6 / 83,4 / 121,9 s |
| Runden ganz grün | – | 3 von 3 | 2 von 3 (Runde 3: H46 rot, siehe unten) |
| H31 Abbruch bis Rückkehr: Parser / Chunker / Embedder | 500 ms | 0,28–0,31 / 0,35–0,39 / 0,29–0,45 ms | 0,38–0,60 / 0,33–0,51 / 0,35–0,53 ms |
| H31 Abbruch beim Hashen (Abbruch erst, wenn das Hashen läuft, V3) | 500 ms | 0,17–0,22 ms | 0,14–0,24 ms |
| H31 Abbruch beim Auflisten | 500 ms | 0,017–0,023 ms | 0,013–0,026 ms |
| H33 Schnitte und Reproduktionen A, B | alle | 44, A und B grün | 44, A und B grün |
| H46 längste Lücke: Auflisten / Hashen / `watch` | 50 ms | 23,5–31,9 / 25,6–28,7 / 24,2–32,5 ms | 24,1–**52,6** / 24,4–**71,5** / 25,9–**54,4** ms |
| H46 Vergleich ohne Arbeit („idle runtime“) | – | 24,3–28,7 ms | 28,9–42,3 ms |
| H34 neue Datei eingelesen (Ruhezeit 200 ms) | Ruhezeit + 5 s | 404–405 ms | 406–411 ms |
| H37 Ordner wieder verfügbar und gelesen | – | 503–505 ms | 496–507 ms |
| H37 Datei im neu angelegten Ordner gelesen (V6) | – | 453–454 ms | 418–458 ms |
| H38 Teilstücke (Ruhezeit 1 s, V2) | ein Parser-Aufruf | 3 von 3 grün | 3 von 3 grün |
| H38 5.000 Dateien geschrieben / eingelesen | alle, keine doppelt | 2,2–3,8 s / 9,4–10,5 s | 2,5–11,1 s / 10,4–23,5 s |
| H39 `watch` nach dem Abbruch beendet | 1 s | 0,44–0,51 ms | 0,38–1,23 ms |
| H41 Änderung ohne Meldung gefunden (Abgleich alle 3 s) | – | 2,97 s | 2,98–3,03 s |
| H47 Zuwachs Working Set | < 64 MB | 0,0–0,1 MB | 0,0 MB |

Bewertung:

- **V2 und V3** sind behoben. `h38_a_file_written_in_pieces_…` und der Teil „Hashen“ von `h31_…` waren in allen sechs Runden grün. Im ersten Prüfdurchgang waren sie unter Last in drei bzw. zwei von drei Runden rot.
- **H46 in Runde 3 mit 44 Prozessen:**
  - Die Maschine war in dieser Runde deutlich stärker belastet als in den Runden davor. Die Runde dauerte 121,9 s, die Abbrüche bis zu 0,6 ms. Das Hashen lief mit 25 MB/s, und die 5.000 Dateien waren erst nach 21,6 s eingelesen.
  - Schon die Vergleichslücke ohne Arbeit lag bei 42,3 ms. Die Lücke beim Hashen lag mit 71,5 ms deutlich darüber.
  - Das Hashen läuft auf dem Blocking-Pool; der Laufzeit-Thread wartet in diesem Abschnitt nur auf den Zeitgeber. Ich deute den Wert deshalb als Wettbewerb um Rechenzeit zwischen den Threads des Blocking-Pools, den 44 Prozessen und dem Laufzeit-Thread, nicht als Blockieren durch das Paket.
  - Mit diesem Test allein lässt sich das nicht belegen. Die Grenze ist unverändert (V1, offen).
- **Testordner:** Nach allen Läufen liegt kein `kb-ingest-test-*` im Temp-Ordner.

## Nacharbeit nach dem zweiten Prüfdurchgang

Grundlage: Prüfbericht `docs/pruefung/kb-ingest.md`, Abschnitt „Zweiter Durchgang“, FAIL mit B3. B1 ist dort behoben, B2 im Paket behoben. Geändert sind nur Dateien in `kb-ingest/`. `Cargo.lock` und `kb-core` sind unverändert.

### B3 (H31, F12): Abbruch setzt nicht begonnene Dateien zurück

**Nachgestellt:** Der neue Test `h31_a_cancel_leaves_files_not_yet_begun_as_they_were` folgt R17 des Prüfers. Er war vor der Behebung in 3 von 3 Läufen rot: `z0.md` stand danach auf `Queued` ohne Hash, mit 0 Chunks statt 2.

**Ursache:** wie vom Prüfer beschrieben, in zwei Schritten.

1. `queue::drive` fragte in `select(&mut future, waiting)` zuerst den Auftrag ab, erst dann den Abbruch des Laufs. Gibt der abgebrochene Auftrag einer großen Datei seinen Platz frei, wird der wartende Auftrag geweckt. Er nimmt den Platz, bevor sein Lauf den Abbruch sieht, und setzt `touched`.
2. Danach gibt der Lauf auf, das Job-Token wird abgebrochen, und `after_cancel` räumt die Datei auf, als wäre sie in Arbeit gewesen.

**Behebung an der Wurzel, an zwei Stellen:**

- **`queue::drive`:** Der Lauf sieht bei jedem Aufwachen zuerst auf seinen Abbruch, dann auf Auftrag und Stufen; ebenso in der Schleife ohne Stufen. Ein abgebrochener Lauf gibt auf, bevor sein wartender Auftrag einen Platz nehmen kann. Ist er der letzte Interessent, wird das Job-Token abgebrochen, bevor der Auftrag wieder läuft.
- **`process.rs`:** Nach dem Platz prüft der Auftrag sein Token, und erst danach setzt er `touched`. Das fängt den Fall, dass der Platz in derselben Abfrage frei wird, in der das Token schon abgebrochen ist. `util::race` fragt die Arbeit vor dem Token ab.
- Eine Umstellung von `race` auf „Token zuerst“ habe ich ausprobiert und wieder verworfen. Mit den beiden Änderungen oben ist sie wirkungslos (die Gegenprobe dazu blieb grün), und sie wäre eine Änderung ohne Test.

**`watch` und neue Dateien:**

- Die Durchgänge von `watch` laufen über denselben Code (`pass`, `queue`, `process`), mit eigenem Test, siehe unten.
- Einen Datensatz `Queued` für eine nie begonnene Datei legt nur `after_cancel` an, und das nur bei `touched`. `pass.rs` schreibt vor der Verarbeitung keinen Datensatz.
- Eine neue Datei, die nur auf einen Platz wartet, bekommt deshalb keinen Datensatz.

**Tests:**

- **`cancel::h31_a_cancel_leaves_files_not_yet_begun_as_they_were`:** Aufbau wie R17, aber mit zwei Dateien zu 100 MB, `FormatParser` und einem Lauf mit `Full`.
  - Neben den großen Dateien sind unter den vier offenen Aufträgen `c0.md` (eingelesen) und `b0.md` (neu, ohne Datensatz).
  - Abgebrochen wird 50 ms nach Beginn des zweiten Hashens.
  - Geprüft wird: Genau zwei Hashvorgänge haben begonnen. `c0` und `z1` bis `z3` sind unverändert, mit Datensatz, Chunks und Inhalt. `b0` hat keinen Datensatz, `a1` und `a2` sind `Queued` ohne Hash. I1 und I2 gelten, und der nächste Lauf liest drei Dateien ein.
- **`cancel::h31_cancelling_watch_leaves_files_not_yet_begun_as_they_were`:** dasselbe für den ersten Durchgang von `watch`.
  - Die Änderungszeit der großen Dateien ist verschoben, `c0.md` geändert und `b0.md` neu.
  - `watch` wird 50 ms nach Beginn des zweiten Hashens abgebrochen.
  - Die geänderte Datei behält ihre eingelesene Fassung, die neue bekommt keinen Datensatz.
- **Gegenprobe 22:** `drive` fragt wieder zuerst den Auftrag. Beide Tests rot.
- **Gegenprobe 23:** keine Prüfung des Tokens vor `touched`. Beide Tests rot.
- **Gegenprobe 24 (= N11):** `after_cancel` ohne die Bedingung `touched`. Beide Tests rot.
- Unter Last siehe unten.

### N3: Testlücken der Gegenproben N01, N02, N05, N09, N11

| Gegenprobe des Prüfers | Neuer Test | Vorlage | eigene Gegenprobe |
|---|---|---|---|
| N01 keine Wiederholung bei Freigabeverletzung | `special::h45_a_junction_held_open_for_a_moment_is_read_after_a_retry`: zehn Runden. Je Runde eine neue Datei hinter der Junction; ein anderer Handle hält den Analysepunkt ab Beginn des Laufs 15 ms offen. Die neue Datei muss im selben Lauf gefunden werden. | R8, kurz gehalten | 25: rot |
| N02 jeder andere Fehler als Link | `special::h45_a_junction_that_cannot_be_opened_keeps_its_documents`: Die Junction selbst verbietet das Lesen (`icacls /deny … /L`). `Normal` und `Full` entfernen nichts. | R16 | 26: rot |
| N05 `Unknown` vor den Übergeh-Regeln | `special::h45_a_hidden_junction_held_open_is_passed_over_first`: Die Junction ist versteckt und offen gehalten. Ihre Dokumente werden entfernt (K53, Übergehen geht vor). | R5 | 27: rot |
| N09 neu eingerichtete Überwachung ohne Abgleich | `watch::h37_a_folder_created_anew_with_a_file_is_compared_when_watched_again`, siehe unten | R12, R15 | 28: rot |
| N11 `after_cancel` auch ohne `touched` | die beiden Tests zu B3 | R17 | 24: rot |

Der Test zu N09 im Einzelnen:

- Überwacht sind `W` und `V`, mit Ordnerprüfung im Standardabstand von 60 s; sie läuft im Test also nie.
- `W` wird gelöscht und nach 1,5 s mit einer Datei darin neu angelegt. Danach kommt eine Datei in `V`.
- Deren Meldung bringt `watch` dazu, seine Überwachung neu einzurichten. Die Datei in `W` muss danach gelesen werden.

Grenze des Tests zu N01: Er erkennt die Gegenprobe nur, wenn der Lauf die Junction innerhalb der 15 ms erreicht. Ohne Last braucht der Lauf dafür wenige Millisekunden. Unter starker Last kann eine Runde die Gegenprobe verfehlen; über zehn Runden ist das unwahrscheinlich. Der richtige Code bleibt in jedem Fall grün, denn die Wiederholungen reichen bis etwa 63 ms.

### N4: Test mit Teilstücken in eigener Testdatei

`h38_a_file_written_in_pieces_is_processed_once` liegt jetzt in `tests/watch_pieces.rs`, also in einem eigenen Prozess. Der Test mit 5.000 Dateien läuft nie mehr gleichzeitig mit ihm. Der Inhalt des Tests ist unverändert, mit 1 s Ruhezeit.

### N2 und N1: README

- **N2:** Der Abschnitt „`watch`“ nennt jetzt die Obergrenze. Ein gelöschter und neu angelegter Ordner wird spätestens bei der nächsten Ordnerprüfung erkannt, mit dem Standardwert nach bis zu 60 s; meist schon nach dem Durchgang, den das Löschen auslöst. Genannt ist auch die Grenze bei gleicher Erstellungszeit.
- **N1:** Unter „Bekannte Grenzen“ beschrieben, das Verhalten ist unverändert.
  - Ist die Junction mit dem kleinsten `path_key` gesperrt, nimmt der Lauf die nächste Junction zum selben Ziel. Das ergibt eine Dopplung bis zum nächsten Lauf.
  - Empfehlung zur Entscheidung: Eine Junction unbekannter Art sperrt ihr Ziel für die anderen Junctions der Runde. Dann bleiben die Dokumente unter dem bisherigen Pfad, wie bei einem nicht lesbaren Ordner, und es entsteht keine Dopplung. Neue Dateien im Ziel kämen dann erst nach der Freigabe.

### Gegenproben der zweiten Nacharbeit

Gleiches Verfahren wie oben. Nach der zweiten Nacharbeit liefen alle 28 Gegenproben des README noch einmal in einem Durchgang gegen den neuen Stand, alle rot. Die Quelle ist danach wieder hergestellt, und der volle Testlauf ist grün.

| Nr. | Regel | Bruch | Ergebnis |
|---|---|---|---|
| 22 | B3 | `queue::drive` fragt wieder zuerst den Auftrag, dann den Abbruch | rot: beide Tests zu B3 |
| 23 | B3 | keine Prüfung des Job-Tokens nach dem Platz, bevor `touched` gesetzt wird | rot: beide Tests zu B3 |
| 24 | N11 | `after_cancel` ohne die Bedingung `touched` | rot: beide Tests zu B3 |
| 25 | N01 | keine Wiederholung bei Freigabeverletzung | rot: `h45_a_junction_held_open_for_a_moment_…` |
| 26 | N02 | jeder andere Fehler der Prüfung gilt als Link | rot: `h45_a_junction_that_cannot_be_opened_…` |
| 27 | N05 | `Unknown` vor den Übergeh-Regeln | rot: `h45_a_hidden_junction_held_open_…` |
| 28 | N09 | kein Abgleich nach dem Neueinrichten der Überwachung | rot: `h37_a_folder_created_anew_with_a_file_…` (Datei nach 15 s nicht gelesen) |

### Offen, zur Entscheidung des Inhabers

Unverändert offen: F13-Restpunkt, V1, V5, O1 (Empfehlungen im Abschnitt zur ersten Nacharbeit), dazu N1 (Empfehlung oben).

### Zeitabhängige Tests unter Last nach der zweiten Nacharbeit

Ablauf am 2026-12-12, Debug-Bau, mit Prozessen in Dauerschleife auf 22 logischen Prozessoren:

- **Einzeltests:** Die beiden Tests zu B3 liefen je zehnmal mit 22 und mit 44 Prozessen Last. Der Test mit Teilstücken (`watch_pieces`) lief fünfmal mit 44 Prozessen.
- **Lastrunden:** Je drei Runden mit 22 und mit 44 Prozessen über `watch`, `watch_pieces`, `progress`, `cancel`, `executor` und `special`, jeweils mit `--no-fail-fast`.

| Messwert | Grenze | 22 Prozesse | 44 Prozesse |
|---|---|---|---|
| B3-Tests einzeln wiederholt (beide zusammen) | grün | 10 von 10 | 10 von 10 |
| B3 `sync`: Abbruch bis Rückkehr | 500 ms | 0,46–0,80 ms | 0,44–0,85 ms |
| B3 `watch`: Ende nach dem Abbruch | 1 s | 0,53–0,88 ms | 0,48–1,19 ms |
| `watch_pieces` einzeln wiederholt | ein Parser-Aufruf | – | 5 von 5 |
| Lastrunden ganz grün | – | 3 von 3 | 3 von 3 |
| H31 Abbruch bis Rückkehr: Parser / Chunker / Embedder | 500 ms | 0,34–0,39 / 0,29–0,37 / 0,35–0,42 ms | 0,33–0,35 / 0,35–0,48 / 0,32–0,39 ms |
| H31 Abbruch beim Hashen / beim Auflisten | 500 ms | 0,16–0,27 / 0,020–0,030 ms | 0,14–0,19 / 0,020–0,031 ms |
| H46 längste Lücke: Auflisten / Hashen / `watch` | 50 ms | 23,9–24,1 / 24,3–25,9 / 24,0–25,5 ms | 23,7–33,0 / 24,3–29,1 / 24,5–28,1 ms |
| H46 Vergleich ohne Arbeit | – | 24,3–25,7 ms | 24,3–24,5 ms |
| H37 Datei im neu angelegten Ordner (sofort / nach Pause, ab der Meldung aus `V`) | – | 453 ms / 0,05–0,08 ms | 453–454 ms / 0,05–0,13 ms |
| H38 5.000 Dateien geschrieben / eingelesen | alle | 2,2–2,4 s / 10,7–11,3 s | 2,3–2,4 s / 11,0–11,5 s |
| H39 `watch` nach dem Abbruch beendet | 1 s | 0,37–0,48 ms | 0,36–0,45 ms |
| H47 Zuwachs Working Set | < 64 MB | 0,0–0,1 MB | 0,0 MB |

Bewertung:

- B3 ist in allen 40 Einzelläufen und in allen sechs Lastrunden behoben.
- Der Test mit Teilstücken war in jeder Runde grün, jetzt im eigenen Prozess (N4).
- Die Last war in diesen Runden geringer als im zweiten Prüfdurchgang. Dort arbeiteten zwei weitere Agenten auf der Maschine, und schon die Lücke ohne Arbeit lag bei 46 bis 115 ms. Hier lag sie auch mit 44 Prozessen bei etwa 24 ms; H46 war deshalb grün. An V1 ändert das nichts.
- Nach allen Läufen liegt kein `kb-ingest-test-*` im Temp-Ordner (`Get-ChildItem`: 0).

## Nacharbeit nach dem dritten Prüfdurchgang

Grundlage: Prüfbericht `docs/pruefung/kb-ingest.md`, Abschnitt „Dritter Durchgang“, FAIL mit B4, dazu N5. B3 ist dort an der Wurzel behoben und bestätigt. Geändert sind nur Dateien in `kb-ingest/`. `Cargo.lock` und `kb-core` sind unverändert.

### B4 (H04): Test zu N01 hing von der Last ab

**Ursache:** wie vom Prüfer beschrieben (S10). Im Test gab ein eigener Thread den Handle nach `sleep(15 ms)` frei. Unter Last kam er erst nach 65 bis 73 ms dran. Dann waren die sechs Versuche von zusammen etwa 63 ms erschöpft, und die Junction galt als unbekannt. Der Code verhielt sich dabei richtig, nur der Test hing an der Planung des Betriebssystems.

**Behebung, Testnaht statt Wartezeit:**

- **Neue Testhilfe `kb_ingest::on_sharing_violation(path, hook)`** (Feature `test-support`, nur Windows). `fs::link_kind` ruft den Haken bei jedem gescheiterten Versuch mit Freigabeverletzung, vor der Pause, mit der Nummer des Versuchs. Gibt der Haken `true` zurück, wird er entfernt. Zugeordnet wird über den `path_key` des Analysepunkts. Ohne das Feature gibt es weder den Haken noch den Aufruf; der ausgelieferte Code ist unverändert.
- **Test `special::h45_a_junction_held_open_for_a_moment_is_read_after_a_retry`:** zehn Runden wie bisher. Den Handle hält jetzt der Haken selbst. Er gibt ihn beim fünften gescheiterten Versuch frei, also kann erst der sechste und letzte Versuch gelingen. Geprüft wird zusätzlich, dass der Haken genau fünfmal gerufen wurde. Die Freigabe hängt damit an einem Punkt im Lauf, nicht an einer Zeit, und das Ergebnis nicht mehr an der Last.
- **Gegenprobe 25 (N01, keine Wiederholung):** rot. Der Haken wird nie gerufen, die Junction gilt nach dem ersten Versuch als unbekannt.
- **Gegenprobe 29 (N17, 2 statt 6 Versuche):** rot. Der Haken wird nur zweimal gerufen, der Handle bleibt gehalten, die neue Datei wird nicht gefunden. Das erfasst das Testprinzip jetzt genau: Jede Senkung unter sechs Versuche wird rot. Eine Erhöhung bleibt grün, sie ist auch kein Fehler.
- Die „Grenze des Tests zu N01“ aus der zweiten Nacharbeit entfällt damit. Unter Last war `special` zehnmal hintereinander und in drei Lastrunden grün (siehe unten).

### N5 (F2, H22): Nach einem Fehler des Speichers begann noch eine wartende Datei

**Entscheidung der Nacht:** Ich habe die sicherere Lesart umgesetzt. Endet ein Aufruf mit einem Fehler von Speicher oder Index, beginnt danach keine Datei mehr, die bis dahin nur auf einen Platz wartete. Das ändert kein Abnahmekriterium. Die Frage des Prüfers an den Inhaber zu F2 bleibt offen (siehe „Offen“).

**Nachgestellt:** Der neue Test (unten) war mit der alten Reihenfolge rot: Ein dritter Hashvorgang begann, also lief `z0.md` nach dem Fehler von `e0.md` noch an.

**Ursache:** wie vom Prüfer beschrieben. Der scheiternde Auftrag gab seinen Platz frei, als `run()` zurückkehrte, und räumte danach noch auf. `stop.cancel()` in `pass.rs` kam erst mit seinem Ergebnis. Gibt der Speicher beim Aufräumen die Kontrolle ab, nimmt ein wartender Auftrag den Platz, solange sein Token noch gilt.

**Behebung:** Der Lauf hält an, bevor der scheiternde Auftrag aufräumt.

- `pass.rs` gibt jedem Auftrag, den der Lauf anlegt, ein `Halt` mit. Es enthält das Token `stop` dieses Durchgangs und einen Platz für den ersten Fehler.
- `process()` ruft im Fehlerzweig zuerst `halt.fail(kind, message)` und erst dann `after_cancel`. `fail` merkt sich den Fehler und bricht `stop` ab. Bis der Auftrag seinen Platz freigibt, sind damit alle wartenden Aufträge des Laufs abgebrochen. Nach der Behebung von B3 sieht `queue::drive` den Abbruch vor dem Auftrag, und der Auftrag prüft sein Token, bevor die Datei als in Arbeit gilt.
- Die Dateien, die gerade einen Platz haben, kommen wie bisher in den Zustand nach einem Abbruch. Der Aufruf endet mit dem Fehler, nicht mit `Cancelled`.
- **Zweiter Lauf am selben Auftrag:** Hängt ein zweiter Lauf am scheiternden Auftrag, gibt der erste Lauf beim eigenen Abbruch nur sein Interesse auf und bekommt `Cancelled`. Den Fehler nimmt er dann aus `Halt`, sodass auch er mit dem Fehler endet. Der zweite Lauf bekommt den Fehler wie bisher erst mit dem Ende des Auftrags; seine eigenen wartenden Dateien hält er erst dann an. Für diesen seltenen Fall bleibt N5 im Kleinen bestehen. Ihn zu schließen hieße, dass ein Lauf die Aufträge eines anderen anhält; das habe ich nicht getan.
- Eine erste Fassung hielt stattdessen den Platz bis zum Ende des Auftrags. Das schließt nur den Platz des scheiternden Auftrags, nicht den eines anderen Auftrags, der während des Aufräumens regulär fertig wird. Ich habe sie verworfen.

**Test `process::h22_a_store_or_index_error_leaves_files_that_only_waited_as_they_were`** nach S9:

- `W` mit `a1.pdf` (100 MB), `e0.md` und `z0.md` bis `z3.md`, alles eingelesen, mit `FormatParser`.
- Jeder Schreibvorgang von Speicher und Index wartet 30 ms und gibt dabei die Kontrolle ab (neues Feld `Hooks::write_delay`, `tokio::time::sleep`). `upsert_document` für `e0.md` liefert `Error::Store`.
- Drei Runden, je mit allen Dateien geändert und `sync(Normal)`.
- Geprüft wird je Runde: Der Aufruf endet mit `Store`. Genau zwei Hashvorgänge haben begonnen (`a1` und `e0`). Für `z0` bis `z3` gibt es keinen einzigen `upsert`. Datensatz, Zahl der Chunks und gespeicherter Inhalt von `z0` bis `z3` sind gleich wie vorher.
- Die Datei von 100 MB statt 300 MB hält die Laufzeit unter 4 s (H05). Sie reicht, denn `e0` scheitert nach etwa 30 ms, das Hashen von 100 MB dauert im Debug-Bau ein Vielfaches davon.
- **Gegenprobe 30 (alte Reihenfolge, `halt.fail` entfernt):** rot, in Runde 0 begannen drei Hashvorgänge statt zwei.

**Wiederholt und unter Last:** Der Test lief je zehnmal hintereinander mit 22 und mit 44 Prozessen in Dauerschleife, alle 20 Läufe grün (3,9 bis 11,3 s je Lauf samt Bau-Prüfung). Ohne Last braucht er 3,4 s. Nicht nachgestellt ist N5 mit dem echten `kb-store`, nur mit dem verzögernden Speicher der Tests.

### Gegenproben der dritten Nacharbeit

Gleiches Verfahren wie oben. Nach der dritten Nacharbeit liefen alle 30 Gegenproben des README noch einmal gegen den neuen Stand, alle rot. Die Muster von 17 und 18 (B2) mussten dafür an den neuen Aufruf des Hakens in `link_kind` angepasst werden; der Bruch selbst ist gleich. Die Quelle ist danach wieder hergestellt, und der volle Testlauf ist grün.

| Nr. | Regel | Bruch | Ergebnis |
|---|---|---|---|
| 25 | N01 | keine Wiederholung bei Freigabeverletzung | rot: `h45_a_junction_held_open_for_a_moment_…` (Haken nie gerufen) |
| 29 | N17 | `LINK_ATTEMPTS` 2 statt 6 | rot: derselbe Test (Haken nur zweimal gerufen, Datei nicht gefunden) |
| 30 | N5 | `halt.fail` entfernt, also erst aufräumen, dann anhalten | rot: `h22_a_store_or_index_error_leaves_files_that_only_waited_…` (drei statt zwei Hashvorgänge) |
| 1 bis 24, 26 bis 28 | wie in den Tabellen oben | unverändert | alle rot |

### Zeitabhängige Tests unter Last nach der dritten Nacharbeit

Ablauf am 2026-12-12, Debug-Bau, mit 22 Prozessen in Dauerschleife auf 22 logischen Prozessoren:

- **`special` ganz:** zehnmal hintereinander, alle grün (1,5 bis 4,1 s je Lauf). Darin der Test zu N01 mit je zehn Runden.
- **Lastrunden:** drei Runden über `watch`, `watch_pieces`, `progress`, `cancel`, `executor` und `special`, jeweils mit `--no-fail-fast`. Alle drei Runden ganz grün (60,8 bis 83,9 s).
- **Test zu N5:** siehe oben, zehnmal mit 22 und zehnmal mit 44 Prozessen.

| Messwert | Grenze | 22 Prozesse, 3 Runden |
|---|---|---|
| H31 Abbruch bis Rückkehr: Parser / Chunker / Embedder | 500 ms | 0,35–0,55 / 0,33–0,41 / 0,34–0,44 ms |
| H31 Abbruch beim Hashen / beim Auflisten | 500 ms | 0,15–0,98 / 0,027–0,052 ms |
| B3 `sync`: Abbruch bis Rückkehr / `watch`: Ende nach dem Abbruch | 500 ms / 1 s | 0,65–1,29 / 0,92–1,15 ms |
| H33 Schnitte | alle | 44, alle grün |
| H46 längste Lücke: Auflisten / Hashen / `watch` | 50 ms | 25,3–28,1 / 26,2–32,2 / 26,2–32,2 ms |
| H46 Vergleich ohne Arbeit | – | 24,5–26,5 ms |
| H34 neue Datei eingelesen (Ruhezeit 200 ms) | Ruhezeit + 5 s | 404–405 ms |
| H37 Ordner wieder verfügbar und gelesen / Datei im neu angelegten Ordner | – | 504–505 ms / 452–454 ms |
| H38 5.000 Dateien geschrieben / eingelesen | alle | 2,3–2,9 s / 11,1–14,7 s |
| H39 `watch` nach dem Abbruch beendet | 1 s | 0,32–0,45 ms |
| H41 Änderung ohne Meldung gefunden (Abgleich alle 3 s) | – | 2,97–2,98 s |
| H47 Zuwachs Working Set | < 64 MB | 0,0–0,1 MB |

Nach allen Läufen liegt kein `kb-ingest-test-*` im Temp-Ordner (0).

## Nacharbeit nach dem vierten Prüfdurchgang

Grundlage: Prüfbericht `docs/pruefung/kb-ingest.md`, Abschnitt „Vierter Durchgang“. B4 und N5 sind dort für einen Lauf bestätigt. Nachgezogen sind die beiden Testlücken NB1 und NB2; die Logik in `src/` ist unverändert. Neu in `src/` ist nur die Testhilfe `jobs_joined` (Feature `test-support`, ein Zähler in `queue.rs`). In den Tests ist `Hooks` um ein Tor ergänzt (`set_gate`): Ein passender Schreibvorgang wartet, ohne zu blockieren, bis eine Bedingung gilt.

- **NB1, neuer Test `process::h22_two_runs_on_one_failing_job_both_end_with_the_error`:** Zwei `sync(Normal)` laufen gleichzeitig, mit `write_delay` von 30 ms, und `upsert` für `e0.md` liefert `Error::Store`.
  - Der zweite Lauf startet, sobald der erste nachweislich hasht.
  - Das Tor hält den scheiternden Schreibvorgang, bis sich ein Lauf an den Auftrag des anderen angehängt hat (`jobs_joined`). Die beiden Läufe treffen sich damit immer am selben Auftrag; die Zeit spielt keine Rolle.
  - Geprüft wird in drei Runden: Die Läufe haben sich getroffen, `e0.md` wurde genau einmal gehasht, und beide Aufrufe enden mit `Err(Store)`.
  - Nicht geprüft ist der Rest von N5 (eine kleine Datei des zweiten Laufs wieder `Queued`). Das entscheidet der Inhaber.
- **NB2:** Der Test zu N5 heißt jetzt `process::h22_a_store_or_index_error_leaves_files_that_only_waited_as_they_were`. Er prüft dieselben Punkte zusätzlich mit einem Fehler bei `Index::add` (`Error::Index`), je drei Runden. Aufbau, Laufzeit und die Prüfungen sind sonst gleich.

**Gegenproben**, gleiches Verfahren wie oben, Quelle danach wieder hergestellt:

| Nr. | Bruch | Ergebnis |
|---|---|---|
| 30 (erneut) | `halt.fail` entfernt | rot: `h22_a_store_or_index_error_…`, Fall `Store` (drei statt zwei Hashvorgänge) |
| 31 (NB1) | Übernahme des Fehlers aus `Halt` in `pass.rs` entfernt (`if let Some(error) = error`) | rot: `h22_two_runs_on_one_failing_job_…`, der erste Lauf endet mit `Cancelled` |
| 32 (NB2) | `halt.fail` nur bei `Store` und `StorageFull` | rot: `h22_a_store_or_index_error_…`, Fall `Index` (drei statt zwei Hashvorgänge) |

**Unter Last:** Jeder der beiden Tests lief 20-mal hintereinander, während 22 Prozesse in Dauerschleife alle 22 logischen Prozessoren auslasteten. Beide waren 20 von 20 grün, NB1 in 0,8 bis 2,6 s je Lauf, NB2 in 3,8 bis 5,6 s (samt Prüfung des Baus).

**Prüfläufe danach** (`CARGO_BUILD_JOBS=4`, bestehendes Target): `cargo fmt --all --check`, `clippy --workspace --all-targets --all-features -D warnings`, `clippy -p kb-ingest -D warnings` ohne Feature, `doc` mit `-D warnings` und `check --locked` sind sauber. `cargo test --workspace` endet mit Exit 0: 652 bestanden, 0 fehlgeschlagen, 4 ignoriert. `kb-ingest` allein: 119 bestanden, 1 ignoriert. Im Temp-Ordner liegt kein `kb-ingest-test-*`.

## Nicht geprüft und warum

- **H44, echter Platzhalter eines Cloud-Speichers:** NICHT TESTBAR im Rahmen des Pakets, der Test lief nicht. Ein Platzhalter entsteht nur im synchronisierten Ordner eines Cloud-Dienstes, und die Tests dürfen nichts außerhalb ihrer Testordner berühren (H05). In einem Temp-Ordner lässt sich ohne den Cloud-Dienst keiner anlegen. Belegt ist der Fall über das Attribut „Offline“ (`attrib +O`), das `only_online` gleich behandelt, und über den Einheitentest für alle drei Attribute.
- **Laufwerksstamm als überwachter Ordner:** siehe Auslegung 12.
- **Eingehängtes Laufwerk:** nicht echt eingehängt (Adminrechte), sondern über die Junction auf den Volume-GUID-Pfad (Auslegung 11).
- **Netzlaufwerke, FAT-Laufwerke, Ruhezustand:** nicht getestet, kein solches Laufwerk im Test. Steht unter „Bekannte Grenzen“ im README.
- **Überlauf der Windows-Überwachung:** Er lässt sich nicht gezielt auslösen. Der Pfad „Meldungen verloren“ ist über `pause_reports` (H41) und den Test mit 5.000 Dateien belegt, nicht über eine echte Überlaufmeldung.
- **macOS und Linux:** nicht gebaut und nicht getestet (ADR 0056). Die Integrationstests sind `#[cfg(windows)]`, außer `contract.rs`.
- **`cargo deny check`:** lokal nicht installiert, Lizenzen aus `cargo metadata` (oben). Läuft in der CI.

## Offen

Zur Entscheidung des Inhabers; die Empfehlungen stehen in den Abschnitten „Nacharbeit nach dem ersten Prüfdurchgang“ (Teil „Offen gelassen“), „… zweiten …“ und „… dritten Prüfdurchgang“:

- **V1, H46 auf belasteter Maschine:** Wortlaut von H46 und Robustheit in der CI. Die Grenze von 50 ms bleibt.
- **V5, Umfang von `watch` nach einem gestrichenen Ausschluss.**
- **O1, `InvalidInput` aus `Store::upsert_document`.**
- **F13, Restpunkt von B2:** Die Prüfung der Art einer Junction öffnet den Analysepunkt weiter kurz ohne Freigabe für andere (Prüfer: 0,23 % gescheiterte Öffnungen anderer Programme).
- **N1, gesperrte Junction mit Geschwistern auf dasselbe Ziel:** Dopplung auf Zeit, im README als Grenze beschrieben, Verhalten unverändert.
- **V8, Hinweis:** `junction` aktiviert bei `PermissionDenied` ein Recht im Token des Prozesses.
- **N5, Frage zu F2:** Gilt eine Datei, die nach dem Fehler einer anderen Datei, aber vor dem Ende des Aufrufs beginnt, als „Datei in Arbeit“? Umgesetzt ist als Entscheidung der Nacht die sicherere Lesart: Nach dem Fehler beginnt keine wartende Datei mehr. Empfehlung: so in F2 klarstellen. Bleibt die Frage mit „ja“ beantwortet, kann `Halt` entfallen; kein Kriterium hängt daran.

Außerdem:

- **H38 „innerhalb von 2 s“:** Das Schreiben der 5.000 Dateien dauert auf diesem Rechner 2,0 bis 2,4 s, unter Last bis 3,3 s (Auslegung 10).
- **Kandidaten an `kb-core`:** siehe Abschnitt „Änderungsantrag an `kb-core`“, beide zur Entscheidung des Inhabers, keiner bindet H.
- **Unabhängige Prüfung:** Der erste Durchgang ergab FAIL (B1, B2), der zweite FAIL (B3), der dritte FAIL (B4, dazu N5). Der vierte bestätigte B4 und N5 für einen Lauf und fand die Testlücken NB1 und NB2, nachgezogen nach dem vierten Durchgang. Eine erneute Prüfung steht aus (ADR 0006).
- **Basis des Branches:** `main` ist seit dem Start um einen Doku-Commit weiter (3d06d93, Prüfbericht Paket L). Gegenüber der Basis f868d7f sind nur `kb-ingest/` und `Cargo.lock` geändert. `git diff main` ohne drei Punkte zeigt deshalb zusätzlich `docs/pruefung/ui-library.md`; das gehört nicht zu diesem Paket.

## Aufgeräumt

Testordner: nach allen Läufen liegt kein `kb-ingest-test-*`-Ordner im Temp-Ordner. Die Hilfsskripte der Gegenproben, der Einzelzeiten und der Lastläufe liegen samt Protokollen außerhalb des Repos, im Arbeitsordner des Bau-Agenten, und gehören nicht zum Paket. Das Wegwerf-Crate der Nacharbeit (Prüfung von Junction und Erstellungszeit) ist gelöscht. Der Release-Bau für H56 liegt in `target/release` des Worktrees (175 MB, von Git ignoriert) und kann gelöscht werden.
