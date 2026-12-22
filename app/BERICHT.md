# Bericht Paket O (app/): Verdrahtung

Stand 2026-12-22, Branch `paket-o-app` auf `main` 3c3a201, gebaut und geprüft auf einem MacBook (macOS, Apple Silicon). Abnahme: `docs/abnahme-app.md` (Fassung 2 mit Ergänzungen vom 2026-12-12). Die macOS-Fassungen der Abnahme (ADR 0300 bis 0302, Commit c2a0669 auf dem Haupt-Checkout) sind nach dem Start dieses Branches entstanden und hier nur für die Verdrahtung berücksichtigt.

## Umfang und Richtungswechsel

Gebaut wurde die Verdrahtung nach F-O1 bis F-O9 mit Tests. Während des Baus kam die Vorgabe des Inhabers über den Koordinator: macOS zuerst bis zum Release, Windows danach; keine Arbeit an Windows-Installer, WebView2, Visual-C++-Laufzeit, Release-Workflow oder Paketierung, bis das ADR zur macOS-Paketierung da ist. Deshalb gibt es kein `runtimes.toml`, keinen Installer- oder Release-Workflow, keine Hinweisdatei, kein Skript für Offline-Paket oder Smoke-Test und kein Job-Objekt. Vor dem Richtungswechsel geladene Dateien (WebView2-Laufzeit, Visual-C++-Installationsprogramm) sind gelöscht, nichts davon ist im Repo.

Stufe: Zuerst Stufe 1 (Commit f1d0edd): Einlesen (H) war schon auf `main` und deshalb echt, Antworten (I) als Platzhalter `PendingAnswerer`. Nach dem Merge von I nach `main` (b26fd4f) hat der Koordinator den Austausch freigegeben, soweit die Abnahme ihn zulässt: ADR 0238 setzt Stufe 2 nach dem Zusammenführen von H und I an, und O14 verlangt ab Stufe 2 keine Platzhalter mehr. `origin/main` ist gemergt, `RagAnswerer` verdrahtet, `pending.rs` entfernt. Die Verdrahtung ist damit Stufe 2; die Kriterien mit [Stufe 2] sind deshalb nicht automatisch erfüllt, sondern hier je Kriterium bewertet.

## Was gebaut wurde

| Datei | Inhalt |
|---|---|
| `Cargo.toml` | Feature `mock-backend` (einziger Weg zu `kb-core/mock`), echte Crates, neue Abhängigkeiten |
| `src/wiring.rs` | `wire`: Verdrahtung F-O2 ohne Tauri-Typen, Nahtstellen `Components`, Neuaufbau des Index bei `EmbeddingMismatch`, Threads F-O8 |
| `src/lazy.rs` | `LazyModels`: Laden bei erster Nutzung, Entladen im Leerlauf, `OnnxLoader` |
| `src/slot.rs` | `BackendSlot`: Befehle warten auf die Verdrahtung |
| `src/start_error.rs` | Fehlerarten beim Start, Texte, Ausgangscodes |
| `src/paths.rs` | Datenordner und Programme |
| `src/log.rs` | Protokoll nach ADR 0247 |
| `src/backend.rs` | `Backend::shutdown`, keine neuen Operationen nach dem Ende |
| `src/commands.rs` | Befehle über `BackendSlot`; Kommentar zu `offline_package_levels` (O06) |
| `src/lib.rs` | Start im Hintergrund, Dialog bei Startfehler, Einzelinstanz, Anbieter für rustls, Beenden |
| `tests/wiring.rs`, `tests/lazy.rs`, `tests/shutdown.rs`, `tests/tls_provider*.rs`, `tests/version.rs`, `tests/common/` | neue Tests |

## Änderungen außerhalb von app/ (O01)

- `Cargo.lock`: neue Kanten von `ragoxide-app` (darunter `kb-rag` nach dem Merge) und das neue Paket `tauri-plugin-single-instance` 2.5.5; sonst nur, was der Merge von `main` mitbringt.
- `.github/workflows/ci.yml` zusätzlich: `protoc` im UI-Job, weil der Schritt „app with embedded interface“ die App jetzt samt Index baut (erster CI-Lauf 51029745155 scheiterte dort).
- `.github/workflows/ci.yml`: Clippy für `app` ohne Feature, Prüfung „kein `kb-core/mock` im echten Bau“ (`cargo tree`), Bau von `kb-llm-fake-server` und Variable `RAGOXIDE_TEST_FAKE_LLAMA_SERVER` für `cargo test`, Test von `app` mit `mock-backend`.
- `ui/api/bindings.ts` (ADR 0250 c): neu erzeugt nach dem geänderten Kommentar (O06), zwei Zeilen.
- `ui/api/index.ts` und `ui/vite.config.ts` (ADR 0250 b): Konstante `__RAGOXIDE_MOCK_BACKEND__`; im Bundle der Tauri-CLI (`TAURI_ENV_PLATFORM`) fehlt das Mock-Backend, Mock-Module gelten als frei von Nebenwirkungen. Gemessen: `index-*.js` 428,77 kB (gzip 131,85) mit Mock, 370,83 kB (gzip 114,65) ohne; die Fixture-Texte (`Jedes Gerät wird mindestens …`) fehlen im Bundle ohne Mock. Erster Ansatz (ohne Mock bei jedem `vite build`) brach `viewer/e2e/bundle.spec.ts`, der das gebaute Bundle mit Mock im Browser prüft; daher die Bedingung über die Tauri-CLI. Konflikt mit M in `vite.config.ts` möglich (W13 in der Abnahme von M).

## Abhängigkeiten (O03)

| Crate | Version | Zweck | Lizenz |
|---|---|---|---|
| `tauri-plugin-single-instance` | =2.5.5 | Einzelinstanz (ADR 0246) | Apache-2.0 OR MIT |
| `tokio` | =1.54.1 | Laden, Entladen, Warten | MIT |
| `rustls` | =0.23.46, Feature `aws_lc_rs` | Anbieter beim Start | Apache-2.0 OR ISC OR MIT |
| `tempfile` (dev) | =3.27.0 | Testordner | Apache-2.0 OR MIT |
| `sha2` (dev) | 0.10.9 | Prüfsummen im Testmanifest | Apache-2.0 OR MIT |

Dazu die Workspace-Crates `kb-chunk`, `kb-hub`, `kb-index`, `kb-ingest`, `kb-llm`, `kb-models`, `kb-parse`, `kb-store`. `cargo deny check`: advisories, bans, licenses, sources ok; `deny.toml` unverändert. `rustls` in der App mit den Features `aws_lc_rs`, `aws-lc-rs`, `ring`, `std`, `tls12` (vereinigt über `kb-index` und `kb-hub`).

## Prüfläufe (lokal, macOS)

| Prüfung | Ergebnis |
|---|---|
| `cargo fmt --all --check` | grün |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | grün |
| `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings` | grün (enthält `mock-backend`) |
| `cargo clippy -p ragoxide-app --all-targets [--features mock-backend] -- -D warnings` | beide grün |
| `cargo test --workspace --locked` mit `RAGOXIDE_TEST_FAKE_LLAMA_SERVER` | Stufe 1: 948 bestanden; nach dem Merge von `main` (mit I): 1023 bestanden, 0 fehlgeschlagen, 4 ignoriert; kein bekannter Flake nötig |
| `cargo test -p ragoxide-app` | 26 bestanden (echter Bau) |
| `cargo test -p ragoxide-app --features mock-backend` | 54 bestanden (zusätzlich 25 alte Tests in `tests/backend.rs`, 3 in `tests/shutdown.rs`) |
| `tests/lazy.rs`, `tests/wiring.rs`, `tests/shutdown.rs` | je drei bis fünf Wiederholungen grün (zeitabhängig) |
| `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked` | grün |
| `cargo deny check` | advisories, bans, licenses, sources ok |
| `ui/`: eslint, prettier, svelte-check, vitest, vite build | grün; vitest 26 Dateien, 465 Tests |
| `ui/`: Playwright (Chromium von Playwright, macOS) | 169 bestanden, 3 übersprungen; `viewer/e2e/bundle.spec.ts` nach der Korrektur einzeln: 15 bestanden, 2 übersprungen. Lokal braucht der Bundle-Test `pnpm` 12 (Shim auf `npx pnpm@12.6.0`) |

Kein Prozess `kb-llm-fake-server` oder `kb-parse-worker` blieb nach den Tests übrig (`ps`).

## CI

| Lauf | Commit | Ergebnis | Dauer |
|---|---|---|---|
| 51029745155 | f1d123d (Stufe 1) | Check-Job grün (61 min, kalter Cache), UI-Job rot: „app with embedded interface“ ohne `protoc`, seit die App den Index baut | – |
| 51038227821 | nach Merge, `kb-rag` | grün | 60 min (kalter Cache nach geändertem `Cargo.lock`) |
| 51050269408 | CI-Schritte zusammengelegt | grün | 24 min Wandzeit: Check-Job 18:41 min, UI-Job 24:04 min |

Vergleich mit `main` (Lauf 51026124473): 18:34 min Wandzeit (Check-Job 18:34, UI-Job 10:49). Mehrzeit mit warmem Cache im Check-Job 0:07 min; die Wandzeit steigt um rund 5,5 min, weil der UI-Job die App jetzt mit allen Crates baut („app with embedded interface“ 13:26 min statt 0:30, in diesem Lauf ohne Treffer im Cache des UI-Jobs). Innerhalb von O41 (höchstens +10 min). Die Tests mit `mock-backend` und die Bindings-Prüfung laufen im Workspace mit `--features ragoxide-app/mock-backend`, damit nur die App neu gebaut wird (0:40 min).

## Kriterien

„erfüllt“ heißt: Nachweis lokal auf macOS. „offen: Windows“ heißt: nach ADR 0300 bis zur Phase Windows zurückgestellt oder nur unter Windows prüfbar. „wartet auf ADR“: Paketierung, nach Vorgabe des Koordinators nicht begonnen.

| Kriterium | Stand | Nachweis / Grund |
|---|---|---|
| O01 | erfüllt | Abschnitt „Änderungen außerhalb von app/“ |
| O02 | teilweise | `cargo tree --package ragoxide-app --edges normal,features --invert kb-core`: nur `default`, `ts`; mit `--features mock-backend` zusätzlich `mock` (Gegenprobe). Alte Tests in `tests/backend.rs` (25) mit Feature grün, unverändert. Prüfung der Programmdateien des Installers: wartet auf ADR |
| O03 | erfüllt | Tabelle oben, `cargo deny check` grün |
| O04 | erfüllt | keine Modellnamen, Prüfsummen oder Archivnamen in `app/src/`; `MODELS_TOML` per `include_str!` |
| O05 | erfüllt | `tests/lazy.rs`: `loading_does_not_block_the_only_executor_thread_and_builds_once` (Laufzeit mit einem Thread, Bau blockiert 300 ms, Ticker läuft weiter), `the_wiring_runs_beside_other_work_on_one_thread` (blockierende Modellverwaltung und langsamer Speicher, 280 Ticks in 1,9 s). Gegenprobe: `spawn_blocking` in `Slot::acquire` durch direkten Aufruf ersetzt → „only 0 ticks during 300ms of building“, rot |
| O06 | erfüllt | Kommentar in `commands.rs`, Bindings neu erzeugt, `tests/bindings.rs` grün |
| O07 | erfüllt | `wiring.rs`; `cargo tree -p ragoxide-app` nennt `kb-store`, `kb-index`, `kb-parse`, `kb-chunk`, `kb-models`, `kb-hub`, `kb-llm`, `kb-ingest`, `kb-rag`; Test `the_app_starts_without_models_and_loads_them_after_providing` baut das Backend in einem leeren Datenordner mit Testmodellen, Testmanifest und Ersatzserver |
| O08 | teilweise | Befehle warten und antworten danach (`tests/lazy.rs`, `tests/shutdown.rs`, `BackendSlot`); Fenster vor dem Öffnen von Speicher und Index durch Aufbau (`setup` startet nur einen Task). Zeitmessung Start bis Fenster: offen (braucht gebaute App, Messung auf dem Referenzgerät) |
| O09 | erfüllt | gleicher Test: ohne Modelle `models_ready` falsch, Bibliothek, Umfang und Einstellungen gehen, nichts gebaut; `model_missing` vor dem Bereitstellen; nach `provide_models(fast)` aus dem Offline-Paket laden Embedder, Zähler und Reranker ohne Neustart. Suchen und Fragen nach dem Bereitstellen ohne Neustart: im selben Test (leere Bibliothek, `search` leer, `ask` mit `no_sources`); Einlesen echter Dateien braucht den Worker (Variablen) und ist offen |
| O10 | erfüllt bis auf Dialog | `tests/wiring.rs`: neuere Datenbank, schreibgeschützt, Datenordner nicht anlegbar, Index unlesbar → eigene Art, Code ≠ 0, Prüfsummen aller Dateien vorher = nachher; fehlender `llama-server` → `generator`, App startet. `EmbeddingMismatch` (Stufe 2 laut Abnahme, hier gebaut, weil H da ist): alter Ordner umbenannt und unverändert, neuer Index, Hinweis. Nicht geprüft: das Neu-Einlesen aller Dokumente nach dem Umbenennen (Code: `requeue_all`), der native Dialog und der Ausgangscode des Prozesses (brauchen die laufende App) |
| O11 | teilweise | Ordner nach F-O6 im Test; Temp-Ordner und Programmordner nach einem Lauf: offen (gebaute App) |
| O12 | offen sonst | `cargo tree -p ragoxide-app -e normal -i docling-pdf` und `-i ort`: Die App bindet über die Bibliothek `kb-parse` docling.rs samt `docling-pdf` und `docling-onnx` ein, obwohl nur der Worker sie aufruft. Antrag an A unten. Test der Reihenfolgen: Stufe 2 |
| O13 | teilweise | Konstante `MAX_THREADS` = 8, README; Last bei gleichzeitigem Einlesen und Antworten: Stufe 2 |
| O14 | erfüllt (Stufe 2) | keine Platzhalter mehr im Code (`pending.rs` entfernt); in Stufe 1 endete `search` mit `config` und „answering is not wired yet“ (Test in f1d0edd). Vor dem Bereitstellen enden `search` und `ask` jetzt mit `model_missing` (Test) |
| O15 | teilweise | Plugin als erstes registriert, Ausgangscode 0 aus dem Quelltext des Plugins; Test mit zwei Prozessen: offen (gebaute App) |
| O16 | teilweise | `tests/shutdown.rs`: laufende Antwort abgebrochen, als abgebrochen gespeichert, `shutdown` kehrt erst danach zurück, unter 5 s; Abgleich abgebrochen oder abgewiesen; danach keine neue Operation. Mit echtem Download und Prozessliste: offen (gebaute App) |
| O17 | offen: Windows | Weg im Code: tao wandelt `WM_ENDSESSION` in das Ende der Ereignisschleife, die App beendet in `RunEvent::Exit`. Auf macOS gilt O17-mac (Beenden-Aufforderung → `ExitRequested` → `Exit`), ungeprüft |
| O18 | offen: Windows | Job-Objekt nach F-O10 nicht gebaut (Windows-Anpassung, zurückgestellt); macOS nach F-O10-mac über F und A |
| O19, O20, O48 | offen | Messkriterien, brauchen gebaute App und Referenzgerät; gemessen nur mit Testmodellen: erstes Laden des Embedders 5 bis 17 ms, erneutes Laden 3 ms (`tests/wiring.rs`, aussagelos für echte Modelle) |
| O47 | erfüllt | `tests/lazy.rs`: getrenntes Entladen (Aufrufe nur des Embedders halten den Reranker nicht), laufender Aufruf und `hold_embedder` verhindern es, erneutes Laden mit gleichem Ergebnis, gleichzeitige Aufrufe bauen einmal (beim ersten Laden und nach dem Entladen), Laufzeit mit einem Thread; `tests/wiring.rs::models_unload_when_idle_and_load_again` mit echten Hüllen und Testmodellen. Standard 5 Minuten als `DEFAULT_IDLE_UNLOAD`. Laufender Abgleich zählt über den Parser (Datei in Umwandlung) und über die Aufrufe des Embedders, nicht über den ganzen Abgleich |
| O21 bis O28, O30, O31, O33, O35, O37, O38, O41 (Release-Workflow), O49, O50 | wartet auf ADR / offen: Windows | Paketierung nicht begonnen |
| O29 | teilweise | `tests/version.rs`: `tauri.conf.json` = Workspace-Version; Installer und Dateieigenschaften: wartet auf ADR |
| O32 | erfüllt | kein Updater im Code |
| O34 | offen | gehört zu Lizenzhinweisen und Paketierung |
| O36 | erfüllt | `capabilities/default.json` unverändert, `tests/capabilities.rs` grün; das Plugin der Einzelinstanz braucht keine Fähigkeit; CSP unverändert |
| O39 | offen | braucht echte Modelle (`RAGOXIDE_TEST_APP_MODELS_DIR` u. a.) und den Worker; nicht gebaut |
| O40 | teilweise | Datenordner `…/Jürgen Müller/Daten der App`: Speicher, Index, Bereitstellen und Ersatzserver mit Modellpfad dort im Test grün. Test zur Grenze von 259 Zeichen: offen; `kb-hub` prüft sie in `layout.rs` (`MAX_PATH_CHARS`), eine eigene Meldung der App fehlt noch |
| O41 (bestehender Workflow) | erfüllt | grün; Clippy für `app` mit (`--all-features`) und ohne Feature, Tests im echten Bau (`cargo test --workspace`) und mit Feature; +5,5 min Wandzeit (Abschnitt CI). Release-Workflow: wartet auf ADR |
| O42 | erfüllt (macOS) | siehe Prüfläufe |
| O43 | teilweise | `README.md` für den gebauten Teil; Installer, WebView2, Signatur, Smoke-Test, Handbuch-Hinweise: wartet auf ADR |
| O44 | dieser Bericht | |
| O45 | erfüllt | englische Bezeichner, deutsche Doku, keine Rechnerpfade im Repo |
| O46 | offen | Tor-2-Teil zum Installer wartet auf ADR |
| O51 | erfüllt | `tests/tls_provider.rs`: nach `install_crypto_provider` baut `ClientConfig::builder()` ohne Anbieter. Gegenprobe als eigener Test `tests/tls_provider_missing.rs`: ohne den Aufruf bricht `builder()` mit einer Panik ab |
| O52 | offen | Stufe 2; MCP nicht eingebunden (ADR 0248: Naht in Stufe 1). Die Naht ist der Lebenszyklus in `lib.rs` (Start nach `wire`, Ende in `shutdown`) |

## Entscheidungen im Bau

- H echt statt Platzhalter, weil auf `main` (Stand vor Briefing); I nach dem Merge ebenso.
- MCP (J ist auf `main`) nicht eingebunden: ADR 0248 und 0284 legen Kanal, Schalter und `set_mcp_enabled` in Stufe 2; die Schnittstelle der App bleibt unverändert (29 Befehle, 6 Ereignisse).
- Neuaufbau des Index nach `EmbeddingMismatch` schon jetzt (F-O5 nennt ihn Stufe 2), weil mit echtem H ein Abbruch des Starts F-O5 widerspräche. Der Hinweis kommt als nativer Dialog, ohne neues Ereignis.
- Beenden in `RunEvent::Exit` blockierend auf dem Hauptthread (kein Executor-Thread), höchstens 5 s; deckt Schließen, ⌘Q und unter Windows `WM_ENDSESSION` (tao ruft vor `exit(0)` das Ende der Schleife). Kein `prevent_exit`.
- Sprache des Startdialogs aus den Locale-Variablen (`LC_ALL`, `LC_MESSAGES`, `LANG`), sonst Deutsch; die Sprache des Systems unter Windows bzw. die Systemsprache von macOS liest die App nicht (F-O5-mac verlangt sie; Nacharbeit, wenn eine Abhängigkeit dafür freigegeben wird).
- Startfehler des Speichers werden am Text von `kb-store` unterschieden (neuere, schreibgeschützte Datenbank, Ordner), weil `kb-core` dafür keine Arten hat (Antrag unten).
- Ein `MockAnswerer` kommt nie in den echten Bau; die Tests der echten Verdrahtung nutzen eigene Doubles ohne `kb-core/mock`.

## Kandidaten für Änderungsanträge

1. An A (`kb-parse`): ein Feature, mit dem die Bibliothek ohne docling.rs baut (nur `DoclingParser`, `ParserConfig`, Start des Workers), damit die App `docling-pdf` und `docling-onnx` nicht einbindet (O12).
2. An `kb-core`/G: eigene Arten oder Kennzeichen für „Datenbank aus neuerer Version“ und „schreibgeschützt“, statt der Erkennung am Text.
3. Aus F-O16 unverändert: Schließen an `Store` und `Index`; „nur kopieren“ an `ModelHub::provide`; Entladen im Vertrag von Embedder und Reranker, falls die Messung O48 zeigt, dass das Fallenlassen den Speicher nicht freigibt.

## Widersprüche und Abweichungen

- Briefing gegen `main`: H ist fertig (Briefing: „H hat noch nicht begonnen“); siehe Entscheidungen.
- `docs/todo.md` und F-O3 sprechen von rund 180 MB für die feste WebView2-Laufzeit; das Archiv der Fassung 159.0.4402.78 (x64, 2026-12-21) hat 437 MB (nur geladen, vor dem Richtungswechsel). Für ADR 0253 relevant, wenn Windows wieder dran ist.
- F-O7-mac legt `llama-server` nach `Contents/Resources/llama-server/`; die App sucht ihn heute neben der Programmdatei (`paths::Programs`). Anpassen mit dem ADR zur macOS-Paketierung.
- F-O9-mac und Frage M9: Die App endet beim Schließen des letzten Fensters auch auf macOS (Standard von Tauri, kein `prevent_exit`), entspricht der Empfehlung.
- O53-mac (Menü): nicht bearbeitet; Tauri setzt auf macOS ein Standardmenü, ungeprüft.

## Nicht geprüft und warum

- Alles mit gebauter oder installierter App (Fenster-Zeiten, Einzelinstanz mit zwei Prozessen, Prozessliste nach dem Beenden, Startdialog und Ausgangscode, Messkriterien): auf dem Mac ohne Paketierung und Referenzgerät nicht sinnvoll; Paketierung wartet auf ADR.
- Echte Modelle (`RAGOXIDE_TEST_APP_MODELS_DIR`): nicht gesetzt, nicht genutzt.
- Windows: CI-Lauf ist der einzige Nachweis unter Windows.

## Teile für das Referenzgerät und Phase 2

O08 (Zeit), O15 (zwei Prozesse), O16 bis O18 mit echten Prozessen, O19, O20, O48, O38, O39 und alle [Referenzgerät]-Teile der Abnahme; O09 mit eingelesenen Dokumenten, O12-Test, O39.
