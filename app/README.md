# app – Desktop-App (Paket O)

Tauri-2-App über `KnowledgeBase` und `ModelHub`. Seit Paket O baut sie das Backend aus den echten Crates; das Phase-0-Backend über die Mocks von `kb-core` gibt es nur noch hinter dem Feature `mock-backend`. Abnahme: `docs/abnahme-app.md`, Stand und Nachweise: `BERICHT.md`.

Stand: Stufe 2 nach ADR 0238 für die Verdrahtung: Einlesen (H) und Antworten (I) sind echt, Platzhalter gibt es nicht mehr. MCP (J) ist noch nicht eingebunden (ADR 0248, 0284). Die Paketierung (Installer, DMG, mitgelieferte Laufzeiten, Signatur, Release-Workflow, Lizenzhinweise, Smoke-Test) ist nicht gebaut: Nach dem Richtungswechsel des Inhabers (macOS zuerst, ADR 0300) wartet sie auf die Entscheidung zur macOS-Paketierung.

## Backends (F-O1)

| Bau | Aufruf | Backend |
|---|---|---|
| echter Bau | `cargo build -p ragoxide-app` | Verdrahtung aus `wiring.rs`, `kb-core` ohne `mock` |
| Entwicklung, Tests | `cargo build -p ragoxide-app --features mock-backend` | `mock.rs`, wie Phase 0 |

- Nur `mock-backend` schaltet `kb-core/mock` ein. Die CI prüft mit `cargo tree --package ragoxide-app --edges normal,features --invert kb-core`, dass im echten Bau kein `mock` aktiv ist.
- Die Tests `tests/backend.rs` und `tests/shutdown.rs` brauchen das Feature (`required-features`), alle anderen laufen im echten Bau.
- Einlesen `kb_ingest::FileIngestor`, Antworten `kb_rag::RagAnswerer`; beide teilen Embedder, Index und Speicher. Bis zum Merge von I stand an dieser Stelle der Platzhalter `PendingAnswerer` (Stufe 1); er ist entfernt.

## Verdrahtung und Start (F-O2, F-O4)

`wiring::wire` baut ohne Tauri-Typen in dieser Reihenfolge: Datenordner, `models.toml` aus dem Programm (geprüft), Modellverwaltung (`LocalModelHub`, auf einem blockierenden Thread) und Hardware-Stufe, Speicher (`SqliteStore`), Index (`LanceIndex`, Raum aus dem Eintrag des Embedders), Parser (`DoclingParser`, Worker neben dem Programm, Arbeitsordner `work/`), Hüllen für Embedder, Zähler, Chunker und Reranker, Antwortmodell (`LlamaGenerator`), Einlesen (H) und Antworten (I), `KnowledgeBase`, `Backend`, Ordnerüberwachung. `min_relevance` kommt vom Reranker-Eintrag in `models.toml`, sonst gelten die Standardwerte von `PipelineConfig`.

Das Fenster erscheint sofort: `setup` startet die Verdrahtung im Hintergrund, und jeder Befehl wartet in `BackendSlot::wait`, bis das Backend da ist. Kein `block_on` im `setup`, kein blockierender Konstruktor auf einem Executor-Thread. Die Nahtstellen (`wiring::Components`) erlauben in Tests langsame oder blockierende Doubles.

## Laden bei erster Nutzung und Entladen (F-O3, F-O19, ADR 0245)

`lazy.rs`: Embedder, Zähler, Chunker und Reranker werden erst beim ersten Aufruf gebaut, der sie braucht. Vorher prüft `OnnxLoader::check` über `ModelHub::missing`, ob die Dateien bereitliegen; sonst endet der Aufruf mit `model_missing`. Gebaut wird auf einem blockierenden Thread, bei gleichzeitigen ersten Aufrufen einmal. Nach `provide_models` wirkt das ohne Neustart.

Embedder und Reranker werden je für sich fallen gelassen, wenn sie `DEFAULT_IDLE_UNLOAD` (5 Minuten) nicht benutzt wurden; das Fallenlassen läuft auf einem blockierenden Thread. Als Nutzung zählen laufende Aufrufe sowie das Umwandeln und Zerlegen einer Datei beim Einlesen (Parser und Chunker halten den Embedder, weil das Einbetten folgt). Der nächste Aufruf lädt neu; nach einer Pause wartet die erste Suche also auf das Laden (C misst 1,5 bis 3,5 s für den Embedder, 2,3 bis 4,3 s für den Reranker). Zähler und Chunker bleiben nach dem ersten Bau; sie halten den Tokenizer des Embedders (rund 32 MB).

## Fehler beim Start (F-O5)

`start_error.rs`: Datenordner nicht anlegbar oder sein Pfad zu lang, Platte voll, Datenbank in Benutzung (`ResourceBusy`), aus neuerer Version, schreibgeschützt oder unlesbar, Index unlesbar, Konfiguration defekt. Die App zeigt einen nativen Dialog (Texte in `src/i18n.json`) in der Sprache der Einstellungen, wenn der Speicher schon offen war, sonst in der Sprache des Systems (`sys-locale`: unter macOS die erste bevorzugte Sprache, auch beim Start aus Finder oder Dock; unter Windows das Gebietsschema des Benutzers; Englisch für `en…`, sonst Deutsch). Danach endet sie mit einem Code je Fehler (10 bis 18), ohne Dateien zu ändern (das Protokoll unter `logs/` ausgenommen). Ein Index in anderem Format oder mit anderem Embedding beendet den Start nicht: Der Ordner wird zu `index.old-<Sekunden>` umbenannt, ein neuer Index angelegt, alle Dokumente auf `Queued` gesetzt (die Überwachung liest sie neu ein), und ein Hinweis erscheint. Fehlen `llama-server` oder der Worker, startet die App; die Frage endet mit `generator`, die Datei mit `parse` (`IngestionParser` prüft den Worker vor jedem Aufruf, weil `kb-parse` ein nicht startbares Programm als `io` meldet).

Pfadlänge (O40): Die Modellverwaltung nimmt nur Modelldateien und Teil-Dateien an, deren Pfad `<Daten>/models/partial files/<id>/<path>` höchstens 259 Zeichen hat. Die App prüft vor dem Anlegen von Ordnern, ob der Datenordner dafür kurz genug ist (`paths::max_data_dir_chars`), und endet sonst mit eigener Meldung samt größter Länge (Code 18). Mit dem heutigen `models.toml` sind das 183 Zeichen.

## Pfade (F-O6)

Alles Veränderliche liegt unter `app_local_data_dir()` (Windows `%LOCALAPPDATA%\dev.kerker.ragoxide`, macOS `~/Library/Application Support/dev.kerker.ragoxide`): `models/`, `library.sqlite`, `index/`, `work/` (Arbeitsordner des Parsers, auf dem Laufwerk von `models/`) und `logs/`. Die Programme sucht die App neben ihrer Programmdatei (`kb-parse-worker`, `llama-server/llama-server`); wo sie im Paket liegen, legt die Paketierung fest.

## Handbuch: macOS

- **Bedienen mit der Tastatur:** Wie in Safari und jeder Mac-App führt Tab ohne die Systemeinstellung „Tastaturnavigation“ nur zu Eingabefeldern und Listen. Knöpfe, Menüs, Filter und Zitatmarken erreicht man dann mit Wahl+Tab (rückwärts Wahl+Umschalt+Tab). Wer die App ganz mit der Tastatur bedient, schaltet unter Systemeinstellungen → „Tastatur“ die „Tastaturnavigation“ ein; dann erreicht Tab jedes Bedienelement (ADR 0306).

## Threads (F-O8)

Antwortmodell und Embedder bekommen je `available_parallelism()`, höchstens `MAX_THREADS` = 8 (`wiring::default_threads`).

## Beenden (F-O9, F-O9-mac)

Jeder Weg zum Ende läuft über das Ende der Ereignisschleife (`RunEvent::Exit`), dort ruft die App auf dem Hauptthread `shutdown`:

| Weg | Was Tauri/tao liefert |
|---|---|
| letztes Fenster schließen (auch ⌘W; ADR 0310: die App endet auch auf macOS) | `ExitRequested { code: None }`, dann `Exit` |
| macOS: ⌘Q, „RagOxide beenden“ im Menü, „Beenden“ im Dock, Abmelden, Neustarten, Ausschalten | macOS schickt die Aufforderung zum Beenden, AppKit ruft `applicationWillTerminate`, tao macht daraus `Exit` **ohne** `ExitRequested`; der Prozess endet, wenn `shutdown` zurückkehrt |
| Startfehler (`AppHandle::exit`) | `ExitRequested { code: Some(..) }`, dann `Exit` |
| Windows: Abmelden, Herunterfahren | tao übersetzt `WM_ENDSESSION` vor dem Prozessende in `Exit` |

`shutdown` ruft `Backend::shutdown`: keine neue Operation, laufende Antworten werden abgebrochen und als abgebrochen gespeichert, Abgleiche und Downloads abgebrochen (Teil-Dateien bleiben), die Überwachung beendet; danach werden die Komponenten auf einem blockierenden Thread freigegeben (Speicher schließt, das Antwortmodell fällt und beendet `llama-server`; `tests/wiring.rs::the_end_releases_the_answer_model_and_its_server`). Höchstens `SHUTDOWN_LIMIT` = 5 s. Das Protokoll nennt `exit requested` (falls es kam) und die Dauer des Beendens. Ein harter Abbruch (`kill -9`) erreicht `shutdown` nicht; dann enden Server und Worker über ihren Wächter an stdin (ADR 0303, B4/B6).

## Menü (O53-mac)

Unter macOS setzt die App statt des englischen Standardmenüs von Tauri ein eigenes (`src/menu.rs`): App-Menü (Über RagOxide, Dienste, Ausblenden, Andere ausblenden, Alle einblenden, RagOxide beenden ⌘Q), „Bearbeiten“ (Widerrufen ⌘Z, Wiederholen ⇧⌘Z, Ausschneiden ⌘X, Kopieren ⌘C, Einsetzen ⌘V, Alles auswählen ⌘A) und „Fenster“ (Im Dock ablegen, Zoomen, Fenster schließen ⌘W). Alles sind vordefinierte Einträge von macOS; die Einträge von „Bearbeiten“ schicken die Standardaktionen an die WebView, erst dadurch wirken die Tastenkürzel in Eingabefeldern und markiertem Text. Texte aus `src/i18n.json` in der Sprache der Einstellungen (beim Start, bis die Einstellungen lesbar sind, in der Sprache des Systems; danach bei jeder Änderung neu). Windows bekommt keine Menüleiste.

## Einzelinstanz (ADR 0246, O15-mac)

`tauri-plugin-single-instance` ist das erste Plugin. Ein zweiter Start holt das Fenster nach vorn und endet mit Code 0 (im Plugin `std::process::exit(0)`), bevor er Datenbank oder Index öffnet; ADR 0122 bleibt die zweite Sicherung. Unter macOS meldet sich der zweite Prozess über den Unix-Socket `/tmp/dev_kerker_ragoxide_si.sock` (fester Ort des Plugins; beim Beenden entfernt, nach `kill -9` verwaist und beim nächsten Start ersetzt). Ein Doppelklick auf die laufende App startet keinen zweiten Prozess (LaunchServices holt sie nach vorn); `open -n` und der Aufruf der Programmdatei starten einen, der sofort endet. Entwicklungsbau und installierte App teilen Kennung, Datenordner und Einzelinstanz (F-O15): vor Prüfungen am selben Rechner die installierte App beenden.

Prüfskript für die gebaute App (macOS): `scripts/check-lifecycle-macos.sh <RagOxide.app> <leerer Ausgabeordner>` prüft Start, Einzelinstanz, Beenden über die Aufforderung von macOS, `kill -9` mit Neustart und die angelegten Dateien; HOME und TMPDIR der App liegen dabei im Ausgabeordner.

## Anbieter für rustls (ADR 0266)

`install_crypto_provider` setzt `aws-lc-rs` als Standard, als erster Schritt von `wiring::wire` (der Start der App), bevor Modellverwaltung oder Index TLS nutzen; im Programm stehen `ring` (über `kb-index`) und `aws-lc-rs` (über `kb-hub`).

## Protokoll (ADR 0247)

`logs/ragoxide.log`, höchstens fünf Dateien zu 1 MB: Start, Version, Dauer bis bereit, Art eines Startfehlers, Dauer des Beendens, Ort einer Panik. Keine Inhalte, keine Pfade, nichts wird übertragen.

## Oberfläche (ADR 0250)

`ui/vite.config.ts` setzt `__RAGOXIDE_MOCK_BACKEND__`: Im Bundle, das die Tauri-CLI für die App baut (`TAURI_ENV_PLATFORM` gesetzt), fehlt das Mock-Backend; Entwicklungsserver, Tests und die Bundle-Tests im Browser behalten es (`RAGOXIDE_MOCK_BACKEND=0` lässt es überall weg). Die Mock-Module gelten beim Bauen als frei von Nebenwirkungen und fallen so heraus.

## Tests

- `cargo test -p ragoxide-app`: echte Verdrahtung (`tests/wiring.rs`, `tests/lazy.rs`, `tests/ingestion.rs`), Menü (`tests/menu.rs`), Anbieter für rustls, Version, Bindings, Fähigkeiten.
- `cargo test -p ragoxide-app --features mock-backend`: zusätzlich das Phase-0-Backend und das Beenden.
- Ersatzserver (F-O14): `cargo build -p kb-llm --bin kb-llm-fake-server`, dann `RAGOXIDE_TEST_FAKE_LLAMA_SERVER=<target>/debug/kb-llm-fake-server[.exe]`. Ohne die Variable melden die betroffenen Teile „übersprungen“.
- Parse-Worker: `cargo build -p kb-parse --bin kb-parse-worker`, dann `RAGOXIDE_TEST_PARSE_WORKER=<target>/debug/kb-parse-worker[.exe]` für den Test des Neu-Einlesens nach dem Neuaufbau des Index.
- Testmodelle: die kleinen Modelle aus `kb-models/testdata/models` unter den Kennungen der echten Modelle, in einem Testmanifest mit berechneten Prüfsummen.

## Abhängigkeiten

| Crate | Version | Zweck | Lizenz |
|---|---|---|---|
| `kb-chunk`, `kb-hub`, `kb-index`, `kb-ingest`, `kb-llm`, `kb-models`, `kb-parse` (ohne Feature `docling`, ADR 0312), `kb-rag`, `kb-store` | Workspace | Verdrahtung | FSL-1.1-ALv2 |
| `tauri-plugin-single-instance` | =2.5.5 | Einzelinstanz | Apache-2.0 OR MIT |
| `tokio` | =1.54.1 | Laden, Entladen, Warten auf die Verdrahtung | MIT |
| `rustls` | =0.23.46 | Anbieter beim Start | Apache-2.0 OR ISC OR MIT |
| `sys-locale` | =0.3.2 | Sprache des Systems für den Startdialog | MIT OR Apache-2.0 |
| `tempfile` (dev) | =3.27.0 | Testordner | Apache-2.0 OR MIT |
| `sha2` (dev) | 0.10.9 (Workspace) | Prüfsummen im Testmanifest | Apache-2.0 OR MIT |

## Offen

Wartet auf das ADR zur macOS-Paketierung (Koordinator, 2026-12-22): Installer bzw. DMG, mitgelieferte Laufzeiten, Lage der Programme im Paket, Signatur, Release-Workflow, Lizenzhinweise, Smoke-Test. Zurückgestellt bis zur Phase Windows (ADR 0300): Job-Objekt der App (F-O10), MSI und Visual-C++-Laufzeit, feste WebView2-Laufzeit. Einzelheiten in `BERICHT.md`.
