# Prüfbericht macOS-Tests (ADR 0298)

## Erster Durchgang (2026-12-19)

- Bereich: uncommittete Änderungen auf `main` (Basis `e33b4d3`), 40 Dateien laut `git diff --stat` plus neue Datei `docs/adr/0298-tests-auf-macos-testdaten-in-windows-form.md`.
- Grundlagen: ADR 0298, ADR 0002, Auftrag mit den Kriterien M1 bis M10.
- Umgebung: MacBook (Apple Silicon), macOS, Rust 1.96.0. Target `x86_64-pc-windows-msvc` installiert. Parallel lief ein vollständiger E2E-Lauf (`pnpm e2e`), die Maschine war also zeitweise stark ausgelastet.
- Arbeitsweise: Am Repo wurde nichts geändert außer diesem Bericht. Für M6 lief ein eigenes Prüfprogramm im Scratchpad (eigenes `CARGO_TARGET_DIR`, `kb-core` als Pfadabhängigkeit mit Feature `mock`). Die Playwright-Ausgabe ging mit `--output` in den Scratchpad, damit der parallele E2E-Lauf seine `test-results` behält.

## Prüfpunkte

| Nr. | Kriterium | Urteil |
|---|---|---|
| M1 | `cargo fmt --all --check` | PASS |
| M2 | Clippy auf macOS, `-D warnings` | PASS |
| M3 | `cargo test --workspace` auf macOS, zwei Läufe, keine verwaisten Prozesse | PASS mit Befund B3 (ein Flake unter Last) |
| M4 | Windows-Verhalten unverändert, Clippy gegen das Windows-Target | **FAIL** (B1, B2) |
| M5 | Beschränkungen auf Windows begründet und nötig | PASS mit Hinweis H1 |
| M6 | `fixture_path`, Laden der Fixtures, Hashes, Rohkonstanten, Oberfläche | PASS |
| M7 | Produktänderung in kb-parse | PASS |
| M8 | Oberfläche: lint, check, test, KC78, Playwright-Konfiguration | PASS |
| M9 | ADR 0298 und `docs/todo.md` stimmen mit dem Diff | **FAIL** (B4) |
| M10 | Englische Bezeichner und Kommentare, nichts Totes | PASS mit Befund B5 (gering) |

## Befunde

**B1 (FAIL, Blocker für die Windows-CI): `kb-core/tests/mocks.rs` kompiliert unter Windows nicht.**
Der Diff entfernt `PathBuf` aus `use std::path::{Path, PathBuf};` (Zeile 5). Der Test `canonical_path_and_key_on_windows` (Zeile 990, `#[cfg(windows)]`) nutzt `PathBuf` aber weiter, an fünf Stellen (Zeilen 996, 1000, 1004, 1006, 1018). Auf macOS fällt das nicht auf, weil der Test dort nicht kompiliert wird.

Reproduktion:
```
cargo clippy -p kb-core --all-targets --all-features --target x86_64-pc-windows-msvc --keep-going -- -D warnings
error[E0433]: cannot find type `PathBuf` in this scope
   --> kb-core/tests/mocks.rs:996:9
... (5 mal)
error: could not compile `kb-core` (test "mocks") due to 5 previous errors
```
Mit `--keep-going` sind alle anderen Ziele von kb-core sauber, der Fehler liegt nur in diesem Test.

**B2 (FAIL, nur durch Lesen, Blocker für die Windows-CI): `kb-store/tests/contract.rs` kompiliert unter Windows sehr wahrscheinlich nicht.**
Gleiches Muster: Der Diff ändert `use std::path::{Path, PathBuf};` zu `use std::path::Path;` (Zeile 6). Der Test `documents_are_sorted_by_path_key_like_the_mock` (Zeile 209, `#[cfg(windows)]`) schreibt in Zeile 236 `let ours: Vec<PathBuf>` und in Zeile 243 `let theirs: Vec<PathBuf>`. Andere Quellen für `PathBuf` gibt es nicht: `common/mod.rs` importiert `PathBuf` nur privat, und `kb_core::*` exportiert es nicht. Bauen lässt sich das auf dem Mac nicht (siehe „Nicht geprüft“).
Reproduktion: `git diff -- kb-store/tests/contract.rs | head -12` und `sed -n 209,245p kb-store/tests/contract.rs`.

**B3 (geringer Befund, Flake): `kb-llm` `lifecycle::idle_models_of_the_large_levels_are_unloaded` scheiterte einmal.**
Das geschah in Lauf 2, während parallel der E2E-Lauf ging:
```
thread 'idle_models_of_the_large_levels_are_unloaded' panicked at kb-llm/tests/lifecycle.rs:719:9:
assertion `left == right` failed
  left: 3
 right: 2
```
Danach war der Test grün: 8 Einzelläufe hintereinander (`cargo test -p kb-llm --test lifecycle idle_models_of_the_large_levels_are_unloaded`), dazu ein dritter Gesamtlauf. Der Test steht nicht im Diff, er wird aber erst durch den Diff auf macOS ausgeführt. Er arbeitet mit festen Wartezeiten von 600 ms und 1000 ms. Vermutete Ursache, nicht nachgewiesen: Unter Last wird ein zusätzlicher Start des Fake-Servers gezählt, etwa weil ein Port noch belegt ist und `bind` scheitert. Unter Windows bindet `llama-server` auch einen belegten Port, macOS lehnt das ab. Ob der Test auch unter Windows wackelt, ist unbekannt.

**B4 (FAIL, Doku): `docs/todo.md` beschreibt den Prüfstand falsch.**
Der neue Eintrag sagt: „Gegen das Windows-Target geprüft sind nur kb-core, kb-chunk, kb-llm, kb-eval, kb-cli und kb-models“. Gemeint ist offensichtlich „sauber“. kb-core ist es nicht (B1). Außerdem steht im selben Eintrag „UI-Tests grün“ neben „KC63/KC65 auf dem Mac rot“. Für die Unit-Tests stimmt das, für die E2E-Tests nicht. Das sollte klarer formuliert werden. ADR 0298 selbst enthält keine falsche Aussage (siehe M9).

**B5 (gering, Stil): Doc-Kommentar in `kb-cli/tests/common/mod.rs` verrutscht.**
Die neue Funktion `w` steht zwischen dem Doc-Kommentar von `json_lines` und `json_lines` selbst:
```rust
/// Every stdout line as JSON; panics on a line that is not a JSON object.
/// A test path, written for Windows, as text of the current platform.
pub fn w(path: &str) -> String {
```
Dadurch trägt `w` beide Sätze, und `json_lines` hat keinen Doc-Kommentar mehr. Reproduktion: `sed -n 140,155p kb-cli/tests/common/mod.rs`.

## Einzelheiten

**M1 `cargo fmt --all --check`:** Exit 0, keine Ausgabe.

**M2 Clippy macOS:** `CARGO_PROFILE_DEV_DEBUG=0 cargo clippy --workspace --all-targets --all-features -- -D warnings`: Exit 0, keine Warnung.

**M3 Tests macOS** (`CARGO_PROFILE_DEV_DEBUG=0 cargo test --workspace`):

| Lauf | Testbinaries | bestanden | gescheitert | ignoriert |
|---|---|---|---|---|
| 1 | 96 | 776 | 0 | 3 |
| 2 (ohne `--no-fail-fast`, bricht beim ersten roten Binary ab) | 48 | 494 | 1 (B3) | 1 |
| 3 (`--no-fail-fast`, Ersatz für Lauf 2) | 96 | 776 | 0 | 3 |
| B3 einzeln, 8 Läufe | – | 8 von 8 | 0 | – |

Nach Lauf 1, 2 und 3 ergab `ps -axo pid,ppid,etime,command` keinen Prozess `kb-llm-fake-server`, `fake-worker`, `kb-parse-*`, `lifecycle-*` oder `start_and_requests-*`. Es blieben keine verwaisten Prozesse übrig.

**M4 Windows-Verhalten.** Clippy gegen `x86_64-pc-windows-msvc` (`-D warnings`, `--all-targets --all-features`):

| Crate | Ergebnis |
|---|---|
| kb-core | **FAIL** (B1), Rest mit `--keep-going` sauber |
| kb-chunk | sauber |
| kb-llm | sauber |
| kb-eval | sauber |
| kb-cli | sauber |
| kb-models | sauber |
| kb-store, kb-parse, kb-hub, ragoxide-app | NICHT TESTBAR (C-Abhängigkeiten), nur gelesen, darunter B2 |

Gelesen, Änderung für Änderung (unter `cfg(windows)` gleiches Verhalten wie vorher, außer bei B1 und B2):
- `kb-core/src/mock/files.rs`: `FIXTURE_FOLDER` ist unter Windows weiter `C:\Ablage`. `is_volume_root`: Ohne `Normal`-Komponente kommt weiter `true`. Den Zweig `[Volumes, _]` schaltet `cfg!(not(windows))` unter Windows ab, alles andere gibt `false`. Das ist dieselbe Wahrheitstabelle wie vorher.
- `kb-core/src/mock/fixtures.rs`: `platform_form` gibt unter Windows den Text unverändert zurück. `load` überspringt unter Windows das Umschreiben, und `from_str` → `Value` → `from_value` ergibt dieselben Typen. `mod.rs`: `hash_of_key` ist ein reines Herauslösen, die Formel ist unverändert.
- `kb-llm/src/server.rs`: nur `cfg_attr(not(windows), allow(unused_mut))`, unter Windows ohne Wirkung. `fake-server/main.rs`: Unter Windows bleibt `share_mode(0)`, `try_lock` steht unter `cfg(not(windows))`.
- `kb-parse/src/parser.rs`: siehe M7.
- Tests: Die Windows-Zweige (`tasklist`, `certutil`, PowerShell, `NUMBER_OF_PROCESSORS`, `.cmd`-Worker, die Schreibweisen mit `\` am Ende und `\\?\`) sind inhaltlich unverändert, teils nur in Funktionen ausgelagert. In `kb-hub/tests/offline.rs`, `construct.rs` und `kb-models/tests/construction.rs` ändert sich nur die Reihenfolge der Schreibweisen. Die Tests prüfen jede Schreibweise einzeln in einer Schleife, die Reihenfolge spielt also keine Rolle. `kb-hub/tests/provide.rs`: `split('/')` mit `join` ergibt unter Windows denselben Pfad wie `replace('/', "\\")`. `fixture_path` ist unter Windows die Identität. Alle umgestellten Literale bleiben dort also gleich.

**M5 Beschränkungen auf Windows** (neu im Diff; schon vorhandene wie `scope_walk.rs` k51, `mocks.rs` 990, `contract.rs` 159/209/623 und `server.rs` Job-Objekt sind nicht aufgeführt):

| Stelle | Art | Windows-Eigenheit | Kommentar |
|---|---|---|---|
| `kb-core/src/mock/files.rs` `FIXTURE_FOLDER` | `cfg(windows)` / `cfg(not(windows))` | Laufwerksform | ja (Doc) |
| `kb-core/src/mock/files.rs` `is_volume_root` | `cfg!(not(windows))` | `/Volumes/<Name>` als Laufwerkswurzel | ja (Doc) |
| `kb-core/src/mock/fixtures.rs` `platform_form`, `load` | `cfg!(windows)` | Abbildung der Windows-Pfade | ja (Doc) |
| `kb-core/tests/settings.rs` | `#![cfg(windows)]` (vorher je Test) | Laufwerke, `\`, Groß- und Kleinschreibung | ja; siehe H1 |
| `kb-hub/tests/process.rs` erster Teil | `cfg(windows)`-Block | `share_mode` | ja |
| `kb-hub/tests/construct.rs` `powershell`, `total_memory`, `logical_processors`, `free_space` | Paare | WMI/PowerShell gegen `sysctl`/`df` | ja (Doc) |
| `kb-hub/tests/construct.rs`, `offline.rs`, `kb-models/tests/construction.rs` | `cfg!(windows)` | `\` am Ende, `\\?\` | ja |
| `kb-llm/tests/common/mod.rs` `running_pids` | Paar | `tasklist` gegen `ps` | ja (Doc) |
| `kb-llm/tests/common/real.rs` `sha256_by_tool` | Paar | `certutil` gegen `shasum` | ja (Doc) |
| `kb-llm/tests/lifecycle.rs` `process_times`, `MAX_LATE_SIGNALS`, `the_old_server_ends_before_the_new_one_starts` | `cfg(windows)` | Prozesszeiten aus Windows-Prozessobjekten; die Reihenfolge prüft plattformneutral `overlaps` (Zeilen 231, 250, 288, 320, 863) | ja |
| `kb-llm/tests/lifecycle.rs` `a_hard_kill_of_the_app_ends_the_server`, `child_holds_a_server` | `cfg(windows)` | Job-Objekt | ja |
| `kb-llm/tests/lifecycle.rs` `handles_and_threads` | Paar | Handles gegen `/dev/fd` und `ps -M` | ja (Doc) |
| `kb-llm/tests/start_and_requests.rs` Zeile 479 | `cfg(not(windows))` `kill` | ohne Job-Objekt endet der Enkelprozess nicht; die Prüfung „endet mit dem Job“ ist außerhalb von Windows damit trivial, was richtig ist | ja |
| `kb-llm/fake-server/main.rs` `open_exclusive` | `cfg(not(windows))` `try_lock` | `share_mode` | ja |
| `kb-llm/src/server.rs` `let mut child` | `cfg_attr(not(windows), allow(unused_mut))` | `start_kill` nur im Job-Zweig | nein, aber selbsterklärend (H2) |
| `kb-parse/tests/office.rs` `a16_…_any_spelling` | `cfg(windows)` | `mklink /J`, Windows-Schreibweisen | ja |
| `kb-parse/tests/process.rs` `folders_left_by_earlier_runs_…` | `cfg(windows)` | Aufräumen nur unter Windows (`sweep` mit `if !cfg!(windows) return`, schon vorher so), Marker ohne Freigabe | ja |
| `kb-parse/tests/process.rs` `fake_worker` | Paar | `.cmd` gegen Shell-Skript | ja (Doc) |
| `ui/chat/e2e/chat.spec.ts` zwei KC78-Tests (drei Instanzen) | `test.skip(process.platform !== "win32")` | macOS hat Overlay-Scrollbars ohne Breite | ja |
| `ui/chat/e2e/chat.spec.ts` (2×), `ui/playwright.config.ts` | `channel` nur unter win32 `msedge` | Edge gibt es nur unter Windows | ja (Config) |

Unnötig abgeschaltete plattformneutrale Logik fand ich nicht.

**M6 Fixtures:**
- Die Abbildung entspricht ADR 0298. Das Prüfprogramm ergab: `C:\Ablage\notizen.md` → `/Ablage/notizen.md`, `C:\` und `C:` → `/`, `D:\Projekte` → `/Volumes/D/Projekte`, `d:\projekte\.` → `/Volumes/D/projekte/.`, `.\Weitere` → `./Weitere`, `C:/a/b` → `/a/b`, `\\nas\x` → `//nas/x`. Die UNC-Form steht nicht in der ADR. Die Tests reichen UNC-Pfade auch nicht durch `fixture_path`.
- Die Hashes stimmen. Für alle 7 Dokumente, 20 Chunks und 4 Treffer (31 Quellen) gilt `content_hash == placeholder_hash(source.path)` auf macOS. Jeder dieser Hashes weicht vom Rohwert im JSON ab, wurde also wirklich umgerechnet und nicht nur zufällig gleich gelassen. Dazu ist der bestehende Test `kb-core/tests/fixtures.rs` (Zeile 147) auf macOS grün.
- `kb-core/testdata/` ist unverändert (`git diff --quiet HEAD -- kb-core/testdata`). `DOCUMENTS_JSON`, `CHUNKS_JSON` und `HITS_JSON` sind weiter `include_str!` derselben Dateien und enthalten `C:\\Ablage\\`.
- Die Oberfläche liest weiter die Windows-Form: `ui/api/mock/data.ts` importiert die drei JSON-Dateien direkt, `FIXTURE_FOLDER = String.raw\`C:\Ablage\``. `ui/api` ist nicht im Diff.

**M7 kb-parse:** Nach `File::open` folgt `metadata().is_dir()`, das in `Error::Io(ErrorKind::IsADirectory)` mündet. Unter Windows scheitert schon `File::open` an einem Ordner, weil std ihn ohne `FILE_FLAG_BACKUP_SEMANTICS` öffnet. Dort bleibt es also bei `Io` aus dem Öffnen, die neue Prüfung wird nie wahr. Der einzige Unterschied unter Windows ist ein zusätzlicher `metadata`-Aufruf je Datei. Den Test gibt es schon: `a57_unreadable_files_are_io_errors_and_missing_models_model_errors` (`kb-parse/tests/process.rs`, Zeile 146: Ordner `ordner.pdf` → `Err(Error::Io(_))`). Er ist auf macOS in Lauf 1 und 3 grün. Ob er ohne die Änderung auf macOS rot wäre, habe ich nicht nachgestellt (Repo nicht ändern). Nach dem Code ist das aber zwingend, weil der Ordner dann bis zum Worker käme.

**M8 Oberfläche** (in `ui/`):
- `pnpm lint`: Exit 0, Prettier meldet „All matched files use Prettier code style!“.
- `pnpm check`: 530 Dateien, 0 Fehler, 0 Warnungen.
- `pnpm test`: 26 Dateien, 465 Tests bestanden.
- `pnpm exec playwright test chat/e2e/chat.spec.ts -g "KC78"` (Chromium von Playwright, vorhandener Dev-Server über `reuseExistingServer`): 18 bestanden, 3 übersprungen. Übersprungen sind „thumb held still…“ (960 px und 560 px) und „very short click on the scroll bar track“, wie vorgesehen.
- `playwright.config.ts`: `channel: process.platform === "win32" ? "msedge" : undefined`, unter Windows also weiter Edge. Dasselbe gilt für die beiden `chromium.launch` in `chat.spec.ts`.

**M9 Doku:**
- ADR 0298 stimmt mit dem Diff. Die Windows-only-Liste und die plattformneutralen Ersetzungen passen zu M5, ebenso die Produktänderung und der `try_lock`. Gezählt sind 776 + 3 ignorierte Tests, das passt zu „rund 780“. Kleinigkeiten (H1, H2): `kb-core/tests/settings.rs` war schon vor dem Diff vollständig Windows-only. Die `cfg_attr`-Zeile in `kb-llm/src/server.rs` ist eine weitere, wirkungslose Änderung an Produktcode, die die ADR nicht nennt.
- `docs/todo.md`: FAIL wegen B4. Die übrigen Aussagen stimmen: Phase-3-Punkte, die Werkzeuge in den Modelltests (`kb-llm/tests/real_server.rs`, `kb-models/tests/common/mod.rs`, `kb-parse/tests/common/mod.rs`, `kb-hub/tests/real.rs`) und die NICHT-baubaren Crates.

**M10 Code:** Alle neuen Bezeichner und Kommentare sind englisch. Clippy macOS ist sauber, ebenso Windows-Clippy für die sechs baubaren Crates außer B1. Unter Windows blieb also kein unbenutzter Import, umgekehrt fehlen zwei Importe (B1, B2). Das Muster `let _ = unix;` und `let _ = windows;` in `fake_worker` verhindert die Warnung für unbenutzte Parameter auf der jeweils anderen Plattform. Stil: B5.

## Hinweise (kein Befund)

- H1: `kb-core/tests/settings.rs` prüft die plattformneutralen Bereichsregeln (ADR 0025) nur unter Windows. Das war schon vorher so und ist nicht durch den Diff entstanden. Ein Teil der Fälle ließe sich mit `fixture_path` auch auf dem Mac fahren. Die Fälle mit Groß- und Kleinschreibung und Laufwerken bleiben Windows-Eigenheit.
- H2: `#[cfg_attr(not(windows), allow(unused_mut))]` in `kb-llm/src/server.rs` hat keinen Kommentar. Das ist vertretbar, weil die Ursache zwei Zeilen darunter steht (`child.start_kill()` nur im Windows-Zweig).

## Nicht geprüft

- Bau und Clippy von kb-store, kb-parse, kb-hub und ragoxide-app gegen `x86_64-pc-windows-msvc`: NICHT TESTBAR auf dem Mac (C-Abhängigkeiten). Das zeigt erst der nächste CI-Lauf auf windows-latest. B2 ist deshalb nur durch Lesen belegt.
- Tests unter Windows selbst: kein Windows-Rechner. Für M4 gibt es nur Lesen und Clippy.
- Vollständiger E2E-Lauf (`pnpm e2e`), wie beauftragt, nur KC78.
- Die Gegenprobe zu M7 (a57 ohne die Produktänderung rot) und die Ursache von B3 (nur vermutet).

## Gesamtergebnis

**FAIL.** Zwei Blocker für die Windows-CI: `kb-core/tests/mocks.rs` (B1, nachgewiesen) und `kb-store/tests/contract.rs` (B2, durch Lesen) verlieren den Import `PathBuf`, den ihre `#[cfg(windows)]`-Tests brauchen. Dazu kommt eine falsche Aussage in `docs/todo.md` (B4), ein Flake unter Last (B3) und ein verrutschter Doc-Kommentar (B5). Auf macOS ist alles grün: fmt, Clippy, 776 Rust-Tests, UI lint, check und test sowie KC78. Die Abbildung der Fixtures und die Hashes sind korrekt. Die Produktänderung in kb-parse ist korrekt.

## Zweiter Durchgang (2026-12-19)

- Bereich: derselbe uncommittete Stand auf `main` mit den Korrekturen zu B1, B2, B4 und B5 (nicht vom Prüfer). Umgebung wie im ersten Durchgang.

| Punkt | Urteil | Beleg |
|---|---|---|
| B1 `kb-core/tests/mocks.rs` | PASS | `use std::path::PathBuf;` steht im Rumpf von `canonical_path_and_key_on_windows` (Zeile 993). `cargo clippy -p kb-core --all-targets --all-features --target x86_64-pc-windows-msvc --keep-going -- -D warnings`: Exit 0. |
| B2 `kb-store/tests/contract.rs` | PASS (gelesen), Bau NICHT TESTBAR | `use std::path::PathBuf;` steht im Rumpf von `documents_are_sorted_by_path_key_like_the_mock` (Zeile 212), die Nutzungen stehen in Zeile 238 und 245. Die übrigen `cfg(windows)`-Tests (Zeile 159 und 625) brauchen nur `Path`, und das ist weiter importiert. Den Bau gegen das Windows-Target verhindern die C-Abhängigkeiten. |
| Übrige `cfg(windows)`-Stellen gegen entfernte Importe | PASS (gelesen) | Der Diff entfernt Importe in `kb-cli/tests/ingest.rs` (`Path`), `kb-core/tests/rejected_input.rs` (`Path`, `PathBuf`), `kb-eval/tests/matching.rs` (`Path`), `kb-hub/tests/process.rs` (`Error`), `kb-core/tests/mocks.rs` und `kb-store/tests/contract.rs` (je `PathBuf`). Die ersten drei Dateien haben keine `cfg(windows)`-Stelle und sind zudem durch Windows-Clippy gedeckt. `kb-hub/tests/process.rs` nutzt im `cfg(windows)`-Block (Zeile 259) `kb_core::Error::Io` voll qualifiziert. |
| B4 `docs/todo.md` | PASS | Der Eintrag sagt jetzt „Clippy gegen das Windows-Target sauber für kb-core, …, kb-models“. Das stimmt nach B1. Unit-Tests der UI und E2E sind getrennt beschrieben, mit der Ausnahme KC63/KC65 bei 960 px. Ein 960-px-Lauf von KC63/KC65 war nicht Teil dieses Durchgangs, die Aussage stammt aus dem bereits gemeldeten Befund. |
| B5 `kb-cli/tests/common/mod.rs` | PASS | `w` hat seinen eigenen Doc-Kommentar. „Every stdout line as JSON; …“ steht wieder direkt über `json_lines`. |
| fmt | PASS | `cargo fmt --all --check`: Exit 0. |
| Clippy macOS, Workspace | PASS | `CARGO_PROFILE_DEV_DEBUG=0 cargo clippy --workspace --all-targets --all-features -- -D warnings`: Exit 0. |
| Windows-Clippy kb-core, kb-chunk, kb-llm, kb-eval, kb-cli, kb-models | PASS | alle sechs Exit 0 (`--target x86_64-pc-windows-msvc -- -D warnings`). |
| Tests kb-core, kb-store, kb-cli auf macOS | PASS | `cargo test --no-fail-fast -p kb-core -p kb-store -p kb-cli`: 26 Testbinaries, 289 bestanden, 0 gescheitert, 2 ignoriert. |
| B3 (Flake) | nicht erneut aufgetreten | Der Test liegt in kb-llm. Dessen Tests liefen in diesem Durchgang nicht, nur sein Clippy. |

### Nicht geprüft

- Bau von kb-store, kb-parse, kb-hub und ragoxide-app gegen das Windows-Target: NICHT TESTBAR (C-Abhängigkeiten), erst im nächsten CI-Lauf.
- Tests der anderen Crates und die UI in diesem Durchgang (nicht beauftragt, im Diff gegenüber dem ersten Durchgang nur kb-core-, kb-store- und kb-cli-Tests sowie `docs/todo.md` berührt).

### Gesamtergebnis zweiter Durchgang

**PASS.** B1, B2, B4 und B5 sind behoben. B2 und die Importprüfung der übrigen `cfg(windows)`-Stellen sind nur durch Lesen belegt. Es gibt keine Regression bei fmt, Mac-Clippy, Windows-Clippy der sechs baubaren Crates und den Tests von kb-core, kb-store und kb-cli. Offen bleibt B3 als Beobachtung.
