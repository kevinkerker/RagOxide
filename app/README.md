# app – Desktop-App (Paket O)

Tauri-2-App über `KnowledgeBase` und `ModelHub`. Seit Paket O baut sie das Backend aus den echten Crates; das Phase-0-Backend über die Mocks von `kb-core` gibt es nur noch hinter dem Feature `mock-backend`. Abnahme: `docs/abnahme-app.md`, Stand und Nachweise: `BERICHT.md`.

Stand: Stufe 2 nach ADR 0238 für die Verdrahtung: Einlesen (H) und Antworten (I) sind echt, Platzhalter gibt es nicht mehr. MCP (J) ist eingebunden (Stufe 2 MCP, Abschnitt „MCP-Kanal“); der Schalter in den Einstellungen kommt mit Phase 2. Paketierung: Für macOS gibt es seit B12 das ad-hoc signierte DMG mit den mitgelieferten Laufzeiten, der Hinweisdatei und dem Release-Workflow (Abschnitt „Paket für macOS“). Smoke-Test für macOS seit B14 (Abschnitt „Smoke-Test macOS“). Installer für Windows fehlt noch (macOS zuerst, ADR 0300).

## Backends (F-O1)

| Bau | Aufruf | Backend |
|---|---|---|
| echter Bau | `cargo build -p ragoxide-app` | Verdrahtung aus `wiring.rs`, `kb-core` ohne `mock` |
| Entwicklung, Tests | `cargo build -p ragoxide-app --features mock-backend` | `mock.rs`, wie Phase 0 |

- Nur `mock-backend` schaltet `kb-core/mock` ein. Die CI prüft mit `cargo tree --package ragoxide-app --edges normal,features --invert kb-core`, dass im echten Bau kein `mock` aktiv ist.
- Die Tests `tests/backend.rs`, `tests/shutdown.rs` und `tests/mcp.rs` brauchen das Feature (`required-features`), alle anderen laufen im echten Bau.
- Einlesen `kb_ingest::FileIngestor`, Antworten `kb_rag::RagAnswerer`; beide teilen Embedder, Index und Speicher. Bis zum Merge von I stand an dieser Stelle der Platzhalter `PendingAnswerer` (Stufe 1); er ist entfernt.

## Verdrahtung und Start (F-O2, F-O4)

`wiring::wire` baut ohne Tauri-Typen in dieser Reihenfolge: Datenordner, `models.toml` aus dem Programm (geprüft), Modellverwaltung (`LocalModelHub`, auf einem blockierenden Thread) und Hardware-Stufe, Speicher (`SqliteStore`), Index (`LanceIndex`, Raum aus dem Eintrag des Embedders), Parser (`DoclingParser`, Worker neben dem Programm, Arbeitsordner `work/`), Hüllen für Embedder, Zähler, Chunker und Reranker, Antwortmodell (`LlamaGenerator`), Einlesen (H) und Antworten (I), `KnowledgeBase`, `Backend`, Ordnerüberwachung. `min_relevance` kommt vom Reranker-Eintrag in `models.toml`, sonst gelten die Standardwerte von `PipelineConfig`.

Das Fenster erscheint sofort: `setup` startet die Verdrahtung im Hintergrund, und jeder Befehl wartet in `BackendSlot::wait`, bis das Backend da ist. Kein `block_on` im `setup`, kein blockierender Konstruktor auf einem Executor-Thread. Die Nahtstellen (`wiring::Components`) erlauben in Tests langsame oder blockierende Doubles.

## Laden bei erster Nutzung und Entladen (F-O3, F-O19, ADR 0245)

`lazy.rs`: Embedder, Zähler, Chunker und Reranker werden erst beim ersten Aufruf gebaut, der sie braucht. Vorher prüft `OnnxLoader::check` über `ModelHub::missing`, ob die Dateien bereitliegen; sonst endet der Aufruf mit `model_missing`. Gebaut wird auf einem blockierenden Thread, bei gleichzeitigen ersten Aufrufen einmal. Nach `provide_models` wirkt das ohne Neustart.

Embedder und Reranker werden je für sich fallen gelassen, wenn sie `DEFAULT_IDLE_UNLOAD` (5 Minuten) nicht benutzt wurden; das Fallenlassen läuft auf einem blockierenden Thread. Als Nutzung zählen laufende Aufrufe sowie das Umwandeln und Zerlegen einer Datei beim Einlesen (Parser und Chunker halten den Embedder, weil das Einbetten folgt). Der nächste Aufruf lädt neu; nach einer Pause wartet die erste Suche also auf das Laden (C misst 1,5 bis 3,5 s für den Embedder, 2,3 bis 4,3 s für den Reranker). Zähler und Chunker bleiben nach dem ersten Bau; sie halten den Tokenizer des Embedders (rund 32 MB). Nach dem Fallenlassen lebt kein Objekt mehr, aber der Allokator von macOS behält rund 0,4 bis 0,7 GB freigegebenen Speicher (Messung in `BERICHT.md`, Nacharbeit B1; Kandidat nach F-O16 (3)).

App Nap (B1): Solange ein Modell lädt oder in Gebrauch ist (jeder `UseGuard`, auch das Halten beim Einlesen), hält die App unter macOS eine Aktivität von `NSProcessInfo` (`activity.rs`, „vom Benutzer ausgelöst“, Ruhezustand des Systems bleibt erlaubt). Ohne sie legt macOS die App schlafen, sobald ihr Fenster verdeckt, ausgeblendet oder der Bildschirm aus ist: Alle Threads laufen dann mit Priorität 4 auf den Effizienzkernen, und eine Suche über MCP dauerte rund zehnmal so lang (B17-Messung, Befund B1). Ein eigener Thread läuft in `performActivityWithOptions:reason:usingBlock:`, bis die letzte `Activity` endet; so braucht das Modul kein `unsafe`. Unter Windows tut `Activity` nichts.

## Fehler beim Start (F-O5)

`start_error.rs`: Datenordner nicht anlegbar oder sein Pfad zu lang, Platte voll, Datenbank in Benutzung (`ResourceBusy`), aus neuerer Version, schreibgeschützt oder unlesbar, Index unlesbar, Konfiguration defekt. Die App zeigt einen nativen Dialog (Texte in `src/i18n.json`) in der Sprache der Einstellungen, wenn der Speicher schon offen war, sonst in der Sprache des Systems (`sys-locale`: unter macOS die erste bevorzugte Sprache, auch beim Start aus Finder oder Dock; unter Windows das Gebietsschema des Benutzers; Englisch für `en…`, sonst Deutsch). Danach endet sie mit einem Code je Fehler (10 bis 18), ohne Dateien zu ändern (das Protokoll unter `logs/` ausgenommen). Ein Index in anderem Format oder mit anderem Embedding beendet den Start nicht: Der Ordner wird zu `index.old-<Sekunden>` umbenannt, ein neuer Index angelegt, alle Dokumente auf `Queued` gesetzt (die Überwachung liest sie neu ein), und ein Hinweis erscheint. Fehlen `llama-server` oder der Worker, startet die App; die Frage endet mit `generator`, die Datei mit `parse` (`IngestionParser` prüft den Worker vor jedem Aufruf, weil `kb-parse` ein nicht startbares Programm als `io` meldet).

Pfadlänge (O40): Die Modellverwaltung nimmt nur Modelldateien und Teil-Dateien an, deren Pfad `<Daten>/models/partial files/<id>/<path>` höchstens 259 Zeichen hat. Die App prüft vor dem Anlegen von Ordnern, ob der Datenordner dafür kurz genug ist (`paths::max_data_dir_chars`), und endet sonst mit eigener Meldung samt größter Länge (Code 18). Mit dem heutigen `models.toml` sind das 183 Zeichen.

## Einlesen während „Gründlich“ auf 16 GB (ADR 0326, ADR 0327)

Eine Antwort in „Gründlich“ belegt rund 12,7 GB, der Parse-Worker beim Einlesen bis 3,9 GB (B17); auf einem Gerät mit 16 GB lagert macOS dann aus. Nach der Antwort bleibt das Modell bis zum Entladen geladen (ADR 0170, 5 Minuten). Auf Geräten mit höchstens `PAUSE_INGEST_MAX_RAM_BYTES` (16 GiB) physischem Speicher, wie ihn die Modellverwaltung meldet (`sysinfo`: unter macOS `hw.memsize`, unter Windows der gesamte physische Speicher), startet deshalb kein neuer Parse-Worker, solange das Modell von „Gründlich“ geladen ist oder eine Antwort in „Gründlich“ läuft (`ingest_pause.rs`). Zwei Dinge halten die Pause, gemeinsam gezählt:

- `PausingAnswerer` zählt die Antwort vom Aufruf von `ask` an, bis ihr Strom endet oder fallen gelassen wird; ein gescheiterter oder abgebrochener Aufruf endet ebenso. Das deckt die Zeit vor dem Laden (Suche, Umschreiben) und Antworten ab, deren Laden scheitert.
- `IngestPause::follow_model` folgt `LlamaGenerator::resident_level()` (kb-llm, ADR 0327): Solange dort „Gründlich“ steht, also vom Start des Servers mit diesem Modell (Laden eingeschlossen) bis sein Prozess beendet ist, hält eine Task die Pause. Frei wird sie nach dem Entladen nach der Leerlaufzeit, nach einem Absturz oder Beenden des Servers, beim Wechsel in eine andere Stufe und beim Ende der App (der Generator wird fallen gelassen, der Kanal schließt).

`PausingParser` liegt um `IngestionParser` und wartet vor jeder Datei asynchron, bis beides vorbei ist; ein Abbruch des Einlesens und das Beenden der App beenden das Warten. Eine Datei, die schon umgewandelt wird, läuft zu Ende; Zerlegen und Einbetten bereits umgewandelter Dateien laufen weiter. Die wartende Datei meldet die App als wartend (`ingest_progress` mit `waiting: "thorough"`, ADR 0328); die Oberfläche zeigt „Wartet, bis „Gründlich“ fertig ist“ statt „wird gelesen“, nach einer Antwort in „Gründlich“ also bis zu 5 Minuten. `PausingParser::with_notice` sagt dafür, welche Datei zu warten beginnt und wann sie weitergeht (`wiring::wait_notice`). Antworten der Oberfläche und über MCP gehen durch denselben Answerer und denselben Generator. Über 16 GiB und in den anderen Stufen ändert sich nichts. Tests: `tests/ingest_pause.rs`, dazu `the_resident_level_follows_load_unload_crash_and_drop` in `kb-llm/tests/lifecycle.rs`.

## Pfade (F-O6)

Alles Veränderliche liegt unter `app_local_data_dir()` (Windows `%LOCALAPPDATA%\dev.kerker.ragoxide`, macOS `~/Library/Application Support/dev.kerker.ragoxide`): `models/`, `library.sqlite`, `index/`, `work/` (Arbeitsordner des Parsers, auf dem Laufwerk von `models/`) und `logs/`. Die Programme sucht die App relativ zu ihrer Programmdatei (`paths::Programs`): unter macOS `kb-parse-worker` und `kb-llm-watchdog` daneben in `Contents/MacOS/`, `llama-server` in `Contents/Resources/llama-server/`; unter Windows `kb-parse-worker.exe` daneben und `llama-server\llama-server.exe`, ohne Wächter. Im Entwicklungsbau (`target/debug`) liegt keiner davon dort; Fragen enden dann mit `generator`, Dateien mit `parse`.

## Fortschritt beim Einlesen (ADR 0328)

Der Speicher hält eine Datei in Arbeit nur als `DocumentStatus::Queued`; Stufe und Menge kommen nur als `ingest_progress`. `ingest_state::IngestTracker` merkt sich je Datei (nach `path_key`) das letzte Ereignis samt Lauf, Menge und Wartegrund, bis die Datei einen Endzustand erreicht oder ihr Lauf endet (`ingest_finished`, auch beim Neustart des Ordnerwächters). Der Befehl `get_ingest_progress()` liefert diese Ereignisse nach Pfad geordnet; die Oberfläche lädt sie beim Start, damit eine während eines Laufs geladene Ansicht die Stufe zeigt und nicht „Wartet“. `IngestProgress::waiting` (`IngestWait::Thorough`) setzt die Pause nach ADR 0326/0327 (oben); das Ereignis mit gesetztem und wieder gelöschtem Grund geht sofort hinaus. Der Durchlauf: `kb-parse-worker` meldet Seiten, `kb-ingest` reicht sie als `Parsing` mit Menge durch und meldet Abschnitte beim Einbetten, `PausingParser` und `IngestionParser` reichen den Rückruf weiter. Die Schnittstelle hat damit 32 Befehle und 7 Ereignisse. Tests: `ingest_state.rs` (Einheiten), `the_last_stage_of_a_file_is_kept_until_it_ends` in `tests/backend.rs`, `on_16_gb_a_waiting_file_is_reported_as_waiting` und `the_pausing_parser_forwards_progress_and_tells_who_waits` in `tests/ingest_pause.rs`.

## MCP-Kanal (F-O22, O52; ADR 0206, 0212, 0248, 0284, 0305)

`mcp.rs`: Der MCP-Server von J (`kb_mcp::McpServer`) läuft in der App über derselben `KnowledgeBase`; Clients verbinden sich über `ragoxide-mcp` mit dem Kanal (macOS: Socket `mcp/mcp.sock` im Datenordner, Ordner `0700`, Socket `0600`; Windows: Named Pipe des Benutzers).

- **Schalter:** eigene Datei `mcp.json` im Datenordner (`{"enabled":true}` bzw. `false`), atomar geschrieben (temporäre Datei, `fsync`, Umbenennen). Fehlt sie oder ist sie nicht lesbar oder kaputt, ist MCP aus (ADR 0212, 0279). Kein Feld von `Settings`.
- **Lebenszyklus:** Nach der Verdrahtung und vor dem ersten Befehl öffnet die App den Kanal, wenn der Schalter an ist; ein Fehler dabei landet nur mit seiner Art im Protokoll (`mcp channel not opened: AddrInUse`), der Schalter bleibt, die App läuft ohne Kanal weiter. Beim Beenden schließt sie den Kanal zuerst (laufende MCP-Anfragen abgebrochen, Verbindungen in höchstens 1 s zu, Socket-Datei entfernt) und gibt erst dann die Komponenten frei (`mcp::finish`). Endet die App, während der Kanal am Start noch öffnet, schließt sie ihn gleich wieder (`McpSlot` ist nach dem Ende zu), damit kein Socket zurückbleibt.
- **`set_mcp_enabled({ enabled })`:** an: öffnet den Kanal, dann schreibt es den Schalter; scheitert das Öffnen, lehnt der Befehl ab (`resource_busy`, wenn ein anderes Programm den Kanal bedient, sonst `io` mit dem Grund, etwa falsche Rechte des Ordners oder ein zu langer Pfad) und schreibt den Schalter aus (scheitert auch das, steht die Fehlerart im Protokoll: `mcp switch not written off`). Aus: schreibt den Schalter und schließt den Kanal. Als offen gilt der Kanal, wenn der Server nach `mcp::OPEN_WAIT` (200 ms) noch läuft; die Prüfungen von J (Länge, Ordner, erste Instanz, Bind) sind bis dahin längst durch.
- **`get_mcp_state()` und Ereignis `mcp_state_changed` (ADR 0322):** `{ enabled, open, error }` mit Art und Grund des letzten gescheiterten Öffnens, auch eines beim Start; das Ereignis kommt nach jedem `set_mcp_enabled` und beim Start mit Schalter an.
- Mit `mock-backend` bedient der Kanal die Mock-Wissensbasis.

## Paket für macOS (F-O7-mac, F-O11-mac, F-O12-mac, ADR 0302)

Bau: `app/bundle/build-macos.sh` auf einem Mac mit Apple Silicon (Command Line Tools von Xcode, CMake und Ninja für `llama-server`, Rust-Toolchain des Repos, `protoc`, Node 24 mit pnpm 12, `cargo-about`). Das Skript schreibt nur unter `target/macos-bundle/`, `target/llama-server-build/` und `target/release/`:

1. **`llama-server`:** eigener Bau aus der Quelle von llama.cpp `b12359` (ADR 0315) mit `bundle/build-llama-server.sh`: lädt GitHubs Archiv des Commits `b1b770d90…` (`codeload.github.com`), prüft Größe und SHA-256 gegen den Eintrag `llama-server-macos-arm64` in `models.toml` und bricht sonst ab; baut mit festen CMake-Schaltern (Liste in Skript und `models.toml`, ein Test vergleicht beide): Metal an und eingebettet, Weboberfläche aus (`LLAMA_BUILD_UI=OFF`, `LLAMA_USE_PREBUILT_UI=OFF`), ohne TLS (`LLAMA_OPENSSL=OFF`), statisch (`BUILD_SHARED_LIBS=OFF`), ohne `-mcpu=native` (`GGML_NATIVE=OFF`), arm64, macOS 14.0, nur das Ziel `llama-server`, mit `-ffile-prefix-map` für Quell- und Bauordner (keine Pfade des Bau-Rechners im Programm; das Skript prüft das). Ergebnis ist ein einzelnes Programm, das nur Frameworks des Systems lädt (Metal, Accelerate). Das Skript prüft Architektur, Mindestversion, Abhängigkeiten, die leere Tabelle der Web-Assets, kein TLS und die Version (`build 12359, commit b1b770d90`). Mitgeliefert unter `Contents/Resources/llama-server/`: `llama-server` und `LICENSE` von llama.cpp. Das gebaute Programm hat keine Prüfsumme in `models.toml` (Compiler und SDK der Xcode-Fassung gehen ins Programm ein, der CI-Runner wechselt Xcode von selbst); die echten Tests von `kb-llm` und `kb-rag` prüfen stattdessen `llama-server --version` gegen Build und Commit aus `models.toml`; die SHA-256 jedes Baus steht in `app-files.sha256` und im Bericht. Baut auf dem M6 in rund 75 s, Zwischenstand in `target/llama-server-build/`.
2. **Worker, Wächter, MCP-Programm:** `kb-parse-worker` (mit Feature `docling`), `kb-llm-watchdog` und `ragoxide-mcp` (aus `kb-mcp`, ADR 0248) in je eigenem `cargo build --release`; ein gemeinsamer Aufruf mit der App würde die Features vereinigen und docling.rs in die App bringen (ADR 0312, H11). Alle drei liegen in `Contents/MacOS/` (`externalBin`); MCP-Clients tragen `/Applications/RagOxide.app/Contents/MacOS/ragoxide-mcp` als stdio-Server ein. Die App setzt den Wächter in `GeneratorConfig::watchdog` (`wiring::generator_config`, ADR 0303).
3. **Prüfungen des App-Baus:** kein `kb-core/mock` in `cargo tree -p ragoxide-app` und `-p kb-mcp`, kein `docling-pdf` in `cargo tree -p ragoxide-app` (genau der Aufruf, mit dem die Tauri-CLI baut); ein anderer Fehler von `cargo tree` bricht ab.
4. **Hinweisdatei:** `THIRD-PARTY-NOTICES.txt` aus `cargo about` (`bundle/about.toml`, je ein Lauf für App, Worker, Wächter, MCP-Programm) und `bundle/notices.mjs`: alle Rust-Crates mit Lizenztexten, `NOTICE`-Dateien, Quellort der MPL-2.0-Crates, Lizenzdateien der Daten von `docling-pdf`, die npm-Pakete des Bundles (`pnpm licenses list --prod`), die Teile von pdf.js aus dem Bericht von M, Literata (`OFL.txt`), die `LICENSE` von llama.cpp und die Texte der Teile anderer Autoren im eigenen Bau von `llama-server` (`bundle/licenses/llama.cpp/`: cpp-httplib, nlohmann/json, miniaudio, stb_image, subprocess.h, SHA-256 und rotate-bits aus `vendor/hash`, `common/base64.hpp`, tinyBLAS von llamafile, YaRN, der aus ggllm.cpp übernommene BPE-Tokenizer, die `expf`-Routinen aus Arms optimized-routines, FP16, das Resampling aus Pillow, Audio-Code aus whisper.cpp, der DRY-Sampler aus koboldcpp mit der MIT-Freigabe seines Autors, die Unicode-Daten, die Teile anderer Autoren in nlohmann/json und miniaudio, der IJG-Vermerk zu stb_image; Stand Commit `b1b770d90`). Welche Teile das sind, ermittelt `bundle/scan-llama-notices.sh` aus dem fertigen Bau (alle übersetzten Dateien und Header mit `vendor/`, jede Zeile mit Copyright-, SPDX-, Lizenz- oder Herkunftsvermerk); die Einordnung jeder Zeile steht in `BERICHT.md`, ONNX Runtime 1.31.0 (`bundle/licenses/onnxruntime/`, Stand des Tags `v1.31.0`). Fehlt eine Datei, bricht der Bau ab. Liegt in `Contents/Resources/` und im DMG.
5. **App:** Tauri-CLI (`pnpm tauri build --bundles app --config app/bundle/tauri.macos-release.json`). Die CLI baut die Oberfläche ohne Mock-Backend (ADR 0250, H5). Release-Profil über Umgebungsvariablen (F-O11): `LTO=false` (Thin-LTO bricht beim Linken der App ab, `___isPlatformVersionAtLeast` aus dem CoreML-Teil von ONNX Runtime; mit `libclang_rt.osx.a` von Hand gelinkt war die Programmdatei größer), `STRIP=symbols` (nicht für Build-Skripte und Proc-Macros, die das nicht vertragen), `CODEGEN_UNITS=16`, `OPT_LEVEL=3`. `MACOSX_DEPLOYMENT_TARGET` = `minimumSystemVersion` aus `tauri.conf.json` = 14.0 (ADR 0308; auch `llama-server` wird für 14.0 gebaut).
6. **Signatur:** ad hoc (`signingIdentity` `-`, ADR 0302), durch den Bundler von Tauri für App, Worker, Wächter und `ragoxide-mcp`. `llama-server` trägt die Signatur des Linkers aus dem eigenen Bau. Das Skript prüft `codesign --verify --deep --strict`, `Signature=adhoc`, `lipo -archs` = `arm64` für jede Programmdatei, keine Bibliothek aus `/opt/homebrew`, `/usr/local` oder `/Users`, kein `.dSYM`, kein `kb-llm-fake-server`, Version und Mindestversion in `Info.plist`. Ohne Developer-ID gibt es keine Notarisierung.
7. **DMG:** `RagOxide_<Version>_aarch64.dmg` mit `hdiutil` (LZFSE): die App, ein Verweis auf `/Applications`, `LICENSE.md` und die Hinweisdatei. Nicht das DMG-Ziel von Tauri: Das kann keine weiteren Dateien neben die App legen (F-O12-mac) und richtet das Fenster per AppleScript über Finder ein. Dazu `SHA256SUMS` und `app-files.sha256` (jede Datei der App mit SHA-256, O23-mac).

`tauri.conf.json` hält Ziel (`app`), Mindestversion und Signatur; `bundle/tauri.macos-release.json` schaltet das Bundle ein und nennt Programme und Ressourcen. Es liegt bewusst nicht in `tauri.macos.conf.json`: Diese Datei läse auch `cargo build` auf dem Mac, und ohne vorherigen Lauf des Skripts fehlten die Ressourcen.

Release-Workflow: `.github/workflows/release-macos.yml` auf `macos-latest`, nur bei einem Tag `v*` und von Hand (`workflow_dispatch`). Er führt das Skript aus, legt DMG, `SHA256SUMS`, Hinweisdatei und Dateiliste als Artefakt ab und legt bei einem Tag höchstens einen Entwurf eines Release an; veröffentlicht wird von Hand. Die Hinweise zum Entwurf (`RELEASE-NOTES.md`, auch im Artefakt) schneidet der Workflow aus dem Abschnitt „Installation unter macOS“ des `README.md` im Wurzelordner; sie enthalten damit den Weg an Gatekeeper vorbei. `cargo-about` ist auf 0.9.3 festgelegt wie lokal; `GH_TOKEN` bekommt nur der Schritt, der den Entwurf anlegt.

## Handbuch: macOS

- **Installation:** DMG öffnen, `RagOxide` auf den Verweis `Applications` ziehen (der Ordner „Programme“ im Finder). Läuft als normaler Benutzer, ohne Admin-Rechte; braucht macOS 14 oder neuer auf Apple Silicon.
- **Erster Start und Gatekeeper:** Die App ist nur ad hoc signiert und nicht notarisiert (ADR 0302). Beim ersten Start meldet macOS, dass die App nicht geöffnet werden kann bzw. der Entwickler nicht verifiziert ist.
  - macOS 14: im Finder unter `Programme` Rechtsklick (oder Ctrl-Klick) auf `RagOxide` → „Öffnen“ und im Dialog erneut „Öffnen“.
  - ab macOS 15: die App einmal öffnen, die Meldung mit „Fertig“ schließen, dann Systemeinstellungen → „Datenschutz & Sicherheit“ → unten bei „RagOxide wurde blockiert …“ auf „Dennoch öffnen“ klicken und mit dem Passwort bestätigen.
  - Danach startet die App ohne Rückfrage.
- **Aktualisieren:** die App beenden, die neue Fassung aus dem DMG nach `Programme` ziehen und ersetzen; die Daten bleiben. Nach dem Ersetzen fragt Gatekeeper wie beim ersten Start.
- **Entfernen:** die App in den Papierkorb legen. Die Daten bleiben unter `~/Library/Application Support/dev.kerker.ragoxide` (Modelle, Datenbank, Index, Protokoll); wer sie nicht mehr braucht, löscht diesen Ordner und die Daten der Web-Ansicht unter `~/Library/WebKit/dev.kerker.ragoxide` und `~/Library/Caches/dev.kerker.ragoxide`.
- **Datenschutz:** Die Datenbank ist nicht eigens verschlüsselt (ADR 0121); FileVault sollte eingeschaltet sein.
- **Mac mit 16 GB:** Während einer Antwort in „Gründlich“ und danach, solange deren Modell geladen bleibt (bis zu 5 Minuten nach der letzten Antwort in „Gründlich“), beginnt die App keine neue Datei beim Einlesen; danach geht das Einlesen von selbst weiter (ADR 0326, ADR 0327). Mit mehr als 16 GB laufen beide gleichzeitig.
- **Bedienen mit der Tastatur:** Wie in Safari und jeder Mac-App führt Tab ohne die Systemeinstellung „Tastaturnavigation“ nur zu Eingabefeldern und Listen. Knöpfe, Menüs, Filter und Zitatmarken erreicht man dann mit Wahl+Tab (rückwärts Wahl+Umschalt+Tab). Wer die App ganz mit der Tastatur bedient, schaltet unter Systemeinstellungen → „Tastatur“ die „Tastaturnavigation“ ein; dann erreicht Tab jedes Bedienelement (ADR 0306).

## Handbuch: Windows

Das vollständige Handbuch für Windows folgt mit O43; bis dahin der Hinweis, der beide Plattformen betrifft:

- **PC mit 16 GB:** Während einer Antwort in „Gründlich“ und danach, solange deren Modell geladen bleibt (bis zu 5 Minuten nach der letzten Antwort in „Gründlich“), beginnt die App keine neue Datei beim Einlesen; danach geht das Einlesen von selbst weiter (ADR 0326, ADR 0327). Maßgeblich ist der gesamte physische Speicher, wie Windows ihn meldet (bei 16 GB eingebautem Speicher meist etwas weniger); mit mehr als 16 GiB laufen beide gleichzeitig.

## Smoke-Test macOS (F-O13-mac, B14, ADR 0307)

`smoke/macos/`: `prepare-host.sh` füllt einen Freigabeordner (DMG, eine abgeleitete neuere Fassung, Modellpaket nach `models.toml`), `smoke-macos.sh` läuft in einer frischen macOS-VM und schreibt ein Protokoll mit PASS/FAIL je Prüfung (Installation, Gatekeeper, Start, Programme im Bundle, Grundausstattung, Neustart, Aktualisieren, Zurück, Entfernen, Netzmitschnitt), `run-in-tart.sh` macht den Lauf in Tart ohne Person (Klon, Netz an oder aus, Klon löschen). Schritte, Kriterien, Grenzen und die Anleitung für die VM stehen in `smoke/macos/README.md`. Dialoge von Gatekeeper, Bildschirmfotos und die Fragen an eine Person (Einrichtung sichtbar, Bibliothek bedienbar) gehen nur im Lauf mit Fenster.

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

## App-Icon (ADR 0329)

Quellen sind `icons/source/icon.svg` und `icons/source/icon-small.svg` (vereinfacht, bis 32 px). Nach einer Änderung erzeugt `node app/icons/source/render.mjs` alle Dateien in `icons/` neu (macOS mit `iconutil`, Pakete von `ui/` und Chromium von Playwright installiert); `tauri icon` nicht verwenden, es kennt nur ein Bild.

## Tests

- `cargo test -p ragoxide-app`: echte Verdrahtung (`tests/wiring.rs`, `tests/lazy.rs`, `tests/ingestion.rs`), Aktivität gegen App Nap (`tests/app_nap.rs`, nur macOS), Menü (`tests/menu.rs`), Anbieter für rustls, Version, Bindings, Fähigkeiten.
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
| `objc2-foundation` (nur macOS) | =0.3.2, Features `std`, `block2`, `NSProcessInfo`, `NSString` | Aktivität gegen App Nap (B1) | MIT |
| `block2` (nur macOS) | =0.6.2 | Block für `performActivityWithOptions` | MIT |
| `tempfile` (dev) | =3.27.0 | Testordner | Apache-2.0 OR MIT |
| `sha2` (dev) | 0.10.9 (Workspace) | Prüfsummen im Testmanifest | Apache-2.0 OR MIT |

## Offen

DMG, mitgelieferte Laufzeiten, ad-hoc-Signatur, Release-Workflow, Lizenzhinweise und Smoke-Test für macOS gibt es (ADR 0302, Abschnitte oben). Der Release-Workflow ist noch nie gelaufen; ein CI-Artefakt des DMG gibt es deshalb nicht. Zurückgestellt bis zur Phase Windows (ADR 0300): Job-Objekt der App (F-O10), MSI und Visual-C++-Laufzeit, feste WebView2-Laufzeit. Einzelheiten in `BERICHT.md`.
