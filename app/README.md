# app – Desktop-App (Paket O)

Tauri-2-App über `KnowledgeBase` und `ModelHub`. Seit Paket O baut sie das Backend aus den echten Crates; das Phase-0-Backend über die Mocks von `kb-core` gibt es nur noch hinter dem Feature `mock-backend`. Abnahme: `docs/abnahme-app.md`, Stand und Nachweise: `BERICHT.md`.

Stand: Stufe 1 nach ADR 0238 mit echtem Einlesen (H ist auf `main`) und dem Platzhalter für Antworten (I fehlt). Die Paketierung (Installer, DMG, mitgelieferte Laufzeiten, Signatur, Release-Workflow, Lizenzhinweise, Smoke-Test) ist nicht gebaut: Nach dem Richtungswechsel des Inhabers (macOS zuerst, ADR 0300) wartet sie auf die Entscheidung zur macOS-Paketierung.

## Backends (F-O1)

| Bau | Aufruf | Backend |
|---|---|---|
| echter Bau | `cargo build -p ragoxide-app` | Verdrahtung aus `wiring.rs`, `kb-core` ohne `mock` |
| Entwicklung, Tests | `cargo build -p ragoxide-app --features mock-backend` | `mock.rs`, wie Phase 0 |

- Nur `mock-backend` schaltet `kb-core/mock` ein. Die CI prüft mit `cargo tree --package ragoxide-app --edges normal,features --invert kb-core`, dass im echten Bau kein `mock` aktiv ist.
- Die Tests `tests/backend.rs` und `tests/shutdown.rs` brauchen das Feature (`required-features`), alle anderen laufen im echten Bau.
- Platzhalter bis zum Merge von I: `PendingAnswerer` (`pending.rs`) nimmt dieselben Bausteine wie `kb_rag::RagAnswerer::new` (Embedder, Index, Reranker, Antwortmodell, `PipelineConfig`); `search`, `ask` und `ask_again` enden vor dem Strom mit `config` und „answering is not wired yet“. Der Austausch ist eine Zeile in `wiring.rs`. Ein Bau mit Platzhalter wird nie ausgeliefert.
- Einlesen ist echt (`kb_ingest::FileIngestor`); einen `PendingIngestor` gibt es deshalb nicht.

## Verdrahtung und Start (F-O2, F-O4)

`wiring::wire` baut ohne Tauri-Typen in dieser Reihenfolge: Datenordner, `models.toml` aus dem Programm (geprüft), Modellverwaltung (`LocalModelHub`, auf einem blockierenden Thread) und Hardware-Stufe, Speicher (`SqliteStore`), Index (`LanceIndex`, Raum aus dem Eintrag des Embedders), Parser (`DoclingParser`, Worker neben dem Programm, Arbeitsordner `work/`), Hüllen für Embedder, Zähler, Chunker und Reranker, Antwortmodell (`LlamaGenerator`), Einlesen und Antworten, `KnowledgeBase`, `Backend`, Ordnerüberwachung. `min_relevance` kommt vom Reranker-Eintrag in `models.toml`, sonst gelten die Standardwerte von `PipelineConfig`.

Das Fenster erscheint sofort: `setup` startet die Verdrahtung im Hintergrund, und jeder Befehl wartet in `BackendSlot::wait`, bis das Backend da ist. Kein `block_on` im `setup`, kein blockierender Konstruktor auf einem Executor-Thread. Die Nahtstellen (`wiring::Components`) erlauben in Tests langsame oder blockierende Doubles.

## Laden bei erster Nutzung und Entladen (F-O3, F-O19, ADR 0245)

`lazy.rs`: Embedder, Zähler, Chunker und Reranker werden erst beim ersten Aufruf gebaut, der sie braucht. Vorher prüft `OnnxLoader::check` über `ModelHub::missing`, ob die Dateien bereitliegen; sonst endet der Aufruf mit `model_missing`. Gebaut wird auf einem blockierenden Thread, bei gleichzeitigen ersten Aufrufen einmal. Nach `provide_models` wirkt das ohne Neustart.

Embedder und Reranker werden je für sich fallen gelassen, wenn sie `DEFAULT_IDLE_UNLOAD` (5 Minuten) nicht benutzt wurden; das Fallenlassen läuft auf einem blockierenden Thread. Als Nutzung zählen laufende Aufrufe und das Umwandeln einer Datei beim Einlesen (der Parser hält den Embedder, weil das Einbetten folgt). Der nächste Aufruf lädt neu; nach einer Pause wartet die erste Suche also auf das Laden (C misst 1,5 bis 3,5 s für den Embedder, 2,3 bis 4,3 s für den Reranker). Zähler und Chunker bleiben nach dem ersten Bau; sie halten den Tokenizer des Embedders (rund 32 MB).

## Fehler beim Start (F-O5)

`start_error.rs`: Datenordner nicht anlegbar, Platte voll, Datenbank in Benutzung (`ResourceBusy`), aus neuerer Version, schreibgeschützt oder unlesbar, Index unlesbar, Konfiguration defekt. Die App zeigt einen nativen Dialog (Texte in `src/i18n.json`, Sprache aus `LC_ALL`, `LC_MESSAGES` oder `LANG`, sonst Deutsch) und endet mit einem Code je Fehler (10 bis 17), ohne Dateien zu ändern. Ein Index in anderem Format oder mit anderem Embedding beendet den Start nicht: Der Ordner wird zu `index.old-<Sekunden>` umbenannt, ein neuer Index angelegt, alle Dokumente auf `Queued` gesetzt (die Überwachung liest sie neu ein), und ein Hinweis erscheint. Fehlen `llama-server` oder der Worker, startet die App; die Frage endet mit `generator`, die Datei mit `parse`.

## Pfade (F-O6)

Alles Veränderliche liegt unter `app_local_data_dir()` (Windows `%LOCALAPPDATA%\dev.kerker.ragoxide`, macOS `~/Library/Application Support/dev.kerker.ragoxide`): `models/`, `library.sqlite`, `index/`, `work/` (Arbeitsordner des Parsers, auf dem Laufwerk von `models/`) und `logs/`. Die Programme sucht die App neben ihrer Programmdatei (`kb-parse-worker`, `llama-server/llama-server`); wo sie im Paket liegen, legt die Paketierung fest.

## Threads (F-O8)

Antwortmodell und Embedder bekommen je `available_parallelism()`, höchstens `MAX_THREADS` = 8 (`wiring::default_threads`).

## Beenden (F-O9)

Beim Ende der Ereignisschleife (`RunEvent::Exit`: letztes Fenster geschlossen, ⌘Q, unter Windows auch `WM_ENDSESSION`, das tao vor dem Prozessende in `Exit` übersetzt) ruft die App `Backend::shutdown`: keine neue Operation, laufende Antworten werden abgebrochen und als abgebrochen gespeichert, Abgleiche und Downloads abgebrochen (Teil-Dateien bleiben), die Überwachung beendet; danach werden die Komponenten auf einem blockierenden Thread freigegeben (Speicher schließt, `llama-server` endet). Höchstens `SHUTDOWN_LIMIT` = 5 s.

## Einzelinstanz (ADR 0246)

`tauri-plugin-single-instance` ist das erste Plugin. Ein zweiter Start holt das Fenster nach vorn und endet mit Code 0 (im Plugin `std::process::exit(0)`), bevor er Datenbank oder Index öffnet; ADR 0122 bleibt die zweite Sicherung. Entwicklungsbau und installierte App teilen Kennung, Datenordner und Einzelinstanz (F-O15): vor Prüfungen am selben Rechner die installierte App beenden.

## Anbieter für rustls (ADR 0266)

`install_crypto_provider` setzt beim Start `aws-lc-rs` als Standard; im Programm stehen `ring` (über `kb-index`) und `aws-lc-rs` (über `kb-hub`).

## Protokoll (ADR 0247)

`logs/ragoxide.log`, höchstens fünf Dateien zu 1 MB: Start, Version, Dauer bis bereit, Art eines Startfehlers, Dauer des Beendens, Ort einer Panik. Keine Inhalte, keine Pfade, nichts wird übertragen.

## Oberfläche (ADR 0250)

`ui/vite.config.ts` setzt `__RAGOXIDE_MOCK_BACKEND__`: Im Bundle, das die Tauri-CLI für die App baut (`TAURI_ENV_PLATFORM` gesetzt), fehlt das Mock-Backend; Entwicklungsserver, Tests und die Bundle-Tests im Browser behalten es (`RAGOXIDE_MOCK_BACKEND=0` lässt es überall weg). Die Mock-Module gelten beim Bauen als frei von Nebenwirkungen und fallen so heraus.

## Tests

- `cargo test -p ragoxide-app`: echte Verdrahtung (`tests/wiring.rs`, `tests/lazy.rs`), Anbieter für rustls, Version, Bindings, Fähigkeiten.
- `cargo test -p ragoxide-app --features mock-backend`: zusätzlich das Phase-0-Backend und das Beenden.
- Ersatzserver (F-O14): `cargo build -p kb-llm --bin kb-llm-fake-server`, dann `RAGOXIDE_TEST_FAKE_LLAMA_SERVER=<target>/debug/kb-llm-fake-server[.exe]`. Ohne die Variable melden die betroffenen Teile „übersprungen“.
- Testmodelle: die kleinen Modelle aus `kb-models/testdata/models` unter den Kennungen der echten Modelle, in einem Testmanifest mit berechneten Prüfsummen.

## Abhängigkeiten

| Crate | Version | Zweck | Lizenz |
|---|---|---|---|
| `kb-chunk`, `kb-hub`, `kb-index`, `kb-ingest`, `kb-llm`, `kb-models`, `kb-parse`, `kb-store` | Workspace | Verdrahtung | FSL-1.1-ALv2 |
| `tauri-plugin-single-instance` | =2.5.5 | Einzelinstanz | Apache-2.0 OR MIT |
| `tokio` | =1.54.1 | Laden, Entladen, Warten auf die Verdrahtung | MIT |
| `rustls` | =0.23.46 | Anbieter beim Start | Apache-2.0 OR ISC OR MIT |
| `tempfile` (dev) | =3.27.0 | Testordner | Apache-2.0 OR MIT |
| `sha2` (dev) | 0.10.9 (Workspace) | Prüfsummen im Testmanifest | Apache-2.0 OR MIT |

## Offen

Wartet auf das ADR zur macOS-Paketierung (Koordinator, 2026-12-22): Installer bzw. DMG, mitgelieferte Laufzeiten, Lage der Programme im Paket, Signatur, Release-Workflow, Lizenzhinweise, Smoke-Test. Zurückgestellt bis zur Phase Windows (ADR 0300): Job-Objekt der App (F-O10), MSI und Visual-C++-Laufzeit, feste WebView2-Laufzeit. Einzelheiten in `BERICHT.md`.
