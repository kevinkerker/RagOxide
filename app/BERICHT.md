# Bericht Paket O (app/): Verdrahtung

Stand 2026-12-22, Nacharbeit B13 vom 2026-12-23 (Abschnitt unten), Branch `paket-o-app` auf `main` 3c3a201, gebaut und geprüft auf einem MacBook (macOS, Apple Silicon). Abnahme: `docs/abnahme-app.md` (Fassung 2 mit Ergänzungen vom 2026-12-12). Die macOS-Fassungen der Abnahme (ADR 0300 bis 0302, Commit c2a0669 auf dem Haupt-Checkout) sind nach dem Start dieses Branches entstanden und hier nur für die Verdrahtung berücksichtigt.

## Umfang und Richtungswechsel

Gebaut wurde die Verdrahtung nach F-O1 bis F-O9 mit Tests. Während des Baus kam die Vorgabe des Inhabers über den Koordinator: macOS zuerst bis zum Release, Windows danach; keine Arbeit an Windows-Installer, WebView2, Visual-C++-Laufzeit, Release-Workflow oder Paketierung, bis das ADR zur macOS-Paketierung da ist. Deshalb gibt es kein `runtimes.toml`, keinen Installer- oder Release-Workflow, keine Hinweisdatei, kein Skript für Offline-Paket oder Smoke-Test und kein Job-Objekt. Vor dem Richtungswechsel geladene Dateien (WebView2-Laufzeit, Visual-C++-Installationsprogramm) sind gelöscht, nichts davon ist im Repo.

Stufe: Zuerst Stufe 1 (Commit f1d0edd): Einlesen (H) war schon auf `main` und deshalb echt, Antworten (I) als Platzhalter `PendingAnswerer`. Nach dem Merge von I nach `main` (b26fd4f) hat der Koordinator den Austausch freigegeben, soweit die Abnahme ihn zulässt: ADR 0238 setzt Stufe 2 nach dem Zusammenführen von H und I an, und O14 verlangt ab Stufe 2 keine Platzhalter mehr. `origin/main` ist gemergt, `RagAnswerer` verdrahtet, `pending.rs` entfernt. Die Verdrahtung ist damit Stufe 2; die Kriterien mit [Stufe 2] sind deshalb nicht automatisch erfüllt, sondern hier je Kriterium bewertet.

## Nacharbeit 1 (Prüfung erster Durchgang FAIL, `docs/pruefung/app.md`)

`origin/main` mit ADR 0312 (8f9a4aa) gemergt. Je Punkt:

| Punkt | Stand | Nachweis und Gegenprobe |
|---|---|---|
| 1 O10 Worker | erledigt | `IngestionParser` meldet einen fehlenden Worker als `parse`; Test `a_missing_parse_worker_fails_the_file_with_parse`; ohne die Prüfung rot mit `Io` |
| 2 O10/F-O5-mac Sprache | erledigt | Einstellungen, sonst `sys-locale` (macOS: CFLocale, unabhängig von `LANG`); Tests in `tests/ingestion.rs` und `start_error.rs`; ohne Lesen der Einstellungen rot |
| 3 O12 | erledigt | Feature `docling` in `kb-parse` (ADR 0312), App ohne es; `cargo tree … -i docling-pdf` leer; Prüfung in der CI |
| 4 O40 | erledigt | Prüfung vor dem Anlegen von Ordnern, Code 18, Meldung mit größter Länge (183 Zeichen); Test mit `max + 1` und `max`; ohne die Prüfung rot |
| 5 O51 | erledigt | Aufruf in `wire`, Test über `wire`; ohne den Aufruf rot |
| 6 Testlücken | erledigt | H1: Ticks je Abschnitt, Modellverwaltung direkt gebaut → rot. H2: `the_end_frees_the_store_off_the_executor_thread` (Laufzeit mit einem Thread, Speicher mit Kennung des Threads beim Fallenlassen; beim Beenden und nach einem Startfehler): `drop(self)` statt `spawn_blocking` → rot, ebenso im Fehlerpfad. H3: `parsing_for_ingestion_keeps_the_embedder`, ohne Halt → rot; dazu hält der Chunker. H4: `after_rebuilding_the_index_every_document_is_read_in_again` mit echtem Worker (`RAGOXIDE_TEST_PARSE_WORKER`, in der CI gesetzt), ohne `requeue_all` → rot |
| 7 O01 todo | erledigt | Vermerk bei O01; keine weiteren Commits an `docs/todo.md` |

## Nacharbeit B13: Lebenszyklus auf macOS (2026-12-23)

Branch `mac-app-lifecycle` auf `main` 6928237 (Paket O Verdrahtung). Auftrag nach `docs/mac-release-plan.md`, B13: Beenden über ⌘Q und Menü, letztes Fenster (ADR 0310, vorgeschlagen), Abmelden, Einzelinstanz, Menü „Bearbeiten“ (O53-mac), Pfade nach F-O6-mac. Gebaut und geprüft auf dem MacBook Pro M6 (macOS 27.2.1), unter künstlicher Fremdlast eines parallelen Agenten (Load bis über 100).

### Was Tauri/tao auf macOS liefert (selbst geprüft)

Quelltext von tao 0.37.2 (`platform_impl/macos/app_delegate.rs`, `app_state.rs`) und tauri-runtime-wry 2.12.3, bestätigt mit der gebauten App:

- ⌘Q, „Beenden“ im Menü (vordefinierter Eintrag, `terminate:`), „Beenden“ im Dock und Abmelden, Neustarten, Ausschalten: macOS schickt die Aufforderung zum Beenden, AppKit ruft `applicationWillTerminate`, tao macht daraus das Ende der Schleife (`LoopDestroyed` → `RunEvent::Exit`). **`RunEvent::ExitRequested` kommt dabei nicht** (gegen die Annahme in F-O9-mac); es gibt auch kein `applicationShouldTerminate`, also kein Abbrechen. Der Prozess endet (AppKit ruft `exit`), sobald der Handler zurückkehrt. Beleg: Das Protokoll der gebauten App zeigt nach dem Beenden über `NSRunningApplication.terminate` nur `shutdown done …`, kein `exit requested`.
- Letztes Fenster schließen (auch ⌘W): `ExitRequested { code: None }`, dann `Exit`.
- `AppHandle::exit` (Startfehler): `ExitRequested { code: Some(..) }`, dann `Exit` mit dem Code.

Alle Wege treffen sich damit in `RunEvent::Exit`; dort beendet die App wie bisher (F-O9). Neu wird `ExitRequested` ins Protokoll geschrieben, damit der Weg nachweisbar ist.

### Fehler gefunden und behoben: jedes Beenden panikte

Der erste Lauf mit gebauter App zeigte im Protokoll `panic at app/src/lib.rs:216`: `shutdown` baute `tokio::time::timeout(...)` auf dem Hauptthread, außerhalb der Laufzeit, und übergab es erst dann an `block_on`. Ein Timer braucht beim Anlegen den Zeittreiber der Laufzeit („there is no reactor running, must be called from the context of a Tokio 1.x runtime“). Folge auf macOS: Die Panik in `applicationWillTerminate` beendete den Prozess sofort, ohne `Backend::shutdown` (keine als abgebrochen gespeicherte Antwort, Speicher nicht geschlossen, Socket der Einzelinstanz blieb liegen). Unter Windows gilt derselbe Weg. Die Tests über `Wired::shutdown` und `Backend::shutdown` liefen immer innerhalb einer Laufzeit und konnten das nicht zeigen.

Behebung: `finish_within(limit, work)` legt den Timer innerhalb von `block_on` an. Test `lib.rs::tests::the_end_waits_on_the_runtime_from_a_thread_outside_it` (gewöhnlicher Test-Thread ohne Laufzeit, wie der Hauptthread): Ende innerhalb der Frist ergibt `true`, eine zu lange Arbeit wird nach 100 ms abgeschnitten. **Gegenprobe:** alte Form (`block_on(timeout(..))`) → Test rot mit genau dieser Panik. Nach der Behebung: `shutdown done after 0–1 ms`, Socket entfernt.

### Gebaut

| Datei | Inhalt |
|---|---|
| `src/menu.rs` | Menü für macOS (O53-mac): App-Menü (Über, Dienste, Ausblenden, Andere ausblenden, Alle einblenden, Beenden ⌘Q), „Bearbeiten“ (Widerrufen, Wiederholen, Ausschneiden, Kopieren, Einsetzen, Alles auswählen), „Fenster“ (Im Dock ablegen, Zoomen, Fenster schließen). Nur vordefinierte Einträge von macOS, damit die Bearbeiten-Aktionen die WebView erreichen. Aufbau ohne Tauri-Typen (`layout`), testbar überall; Tauri-Teil nur unter macOS, Windows bekommt keine Menüleiste. |
| `src/i18n.json` | 17 Texte `menu_*` je Sprache |
| `src/lib.rs` | eigenes Menü statt des englischen Standardmenüs (`enable_macos_default_menu(false)`), Sprache des Systems beim Start, danach die der Einstellungen (bereit und bei `settings_changed`); `finish_within` (Behebung oben); `ExitRequested` im Protokoll; Doku der Wege zum Ende |
| `tests/menu.rs` | Aufbau und Texte in beiden Sprachen aus `i18n.json` |
| `tests/wiring.rs` | `the_end_releases_the_answer_model_and_its_server`: Nach `Wired::shutdown` hält niemand mehr das Antwortmodell (`Weak` leer), und der Ersatzserver läuft nicht mehr (`ps`, höchstens 5 s) |
| `scripts/check-lifecycle-macos.sh` | Prüfskript für die gebaute `.app` (HOME und TMPDIR im Ausgabeordner, keine Bedienungshilfen-Rechte nötig) |
| `README.md` | Abschnitte Beenden, Menü, Einzelinstanz |

Keine Änderung außerhalb von `app/`, kein neues Crate, `Cargo.lock` unverändert. `llama-server` selbst (Ende ohne Job-Objekt, Wächter nach ADR 0303) bleibt B6 (Branch `mac-llm`); die App sorgt nur dafür, dass sie das Antwortmodell beim Beenden fallen lässt.

### Ergebnisse mit gebauter App

Bau: `pnpm tauri build --debug --bundles app --config '{"bundle":{"active":true}}'` (nur lokal, kein DMG; Paketierung ist B12). Lauf: `app/scripts/check-lifecycle-macos.sh target/debug/bundle/macos/RagOxide.app <Ordner>`, Stand des dritten Laufs nach der Behebung:

| Schritt | Ergebnis |
|---|---|
| Start | bereit nach 582–671 ms (Debug-Bau, ohne Modelle), ein Fenster auf dem Bildschirm, Socket `/tmp/dev_kerker_ragoxide_si.sock` angelegt |
| Einzelinstanz: `open -n`, `open` (wie Doppelklick), Aufruf der Programmdatei | je weiter genau 1 Prozess, kein neuer Start im Protokoll (keine zweite Datenbank, kein zweiter Index); Programmdatei endet mit Code 0. `open` startet keinen Prozess, LaunchServices holt die laufende App nach vorn |
| Beenden über die Aufforderung von macOS (`NSRunningApplication.terminate`, dieselbe Aufforderung wie ⌘Q, Menü, Dock, Abmelden) | Prozessliste nach 84–93 ms leer, Protokoll `shutdown done after 0 ms`, kein `exit requested`, Socket entfernt |
| Neustart danach | bereit, kein Startfehler |
| `kill -9`, dann Neustart | Socket bleibt verwaist, der nächste Start ersetzt ihn und läuft als einzige Instanz; kein Startfehler im Protokoll |
| Dateien | im Datenordner `index/`, `library.sqlite`, `library.sqlite-journal` (0 Byte, `journal_mode=TRUNCATE` von G), `logs/`, `work/`; `$TMPDIR` der App nach dem Ende leer; die `.app` ist unverändert (SHA-256 aller Dateien vorher = nachher); keine Prozesse übrig |

Orte, an denen WebKit (das System, unabhängig von HOME und TMPDIR) Daten der App ablegt (F-O6-mac): `~/Library/WebKit/dev.kerker.ragoxide/` (WebsiteData, 11 Dateien), `~/Library/Caches/dev.kerker.ragoxide/` (2 Dateien), im Cache-Ordner des Benutzers (`getconf DARWIN_USER_CACHE_DIR`) `com.apple.WebKit.GPU+ragoxide-<…>` (2 Dateien, Shader) sowie leere Ordner `dev.kerker.ragoxide` und `com.apple.WebKit.{Networking,WebContent}+ragoxide-<…>`, im Temp-Ordner des Benutzers (`getconf DARWIN_USER_TEMP_DIR`) vier leere Ordner gleichen Namens. Bei O11-mac zählen diese leeren Ordner wie die bekannten von LanceDB.

Vordergrund nach dem zweiten Start: nicht eindeutig messbar. In 2 von 4 Versuchen (Programmdatei, `open -n`) war RagOxide danach vorn; in den anderen holte sich eine andere App des Rechners den Vordergrund, einmal sogar nach einem normalen `open`. Auf macOS 14 und neuer darf sich eine App im Hintergrund nach eigener Kenntnis nur eingeschränkt selbst aktivieren. Das Fenster wird sicher gezeigt und entminimiert; ob es nach vorn kommt, braucht eine Sichtprüfung.

### Kriterien-Stand (B13)

| Kriterium | Stand | Nachweis |
|---|---|---|
| F-O5-mac | erfüllt (Teil Dialog in gebauter App offen) | Sprache wie bisher (Nacharbeit 1). Dialog und Ausgangscode in der gebauten App nicht geprüft: Ein Startfehler braucht einen präparierten Datenordner, und der Dialog braucht einen Klick (keine Bedienungshilfen-Rechte in der Nachtsession). Der Code bis `exit(code)` ist derselbe Weg wie oben (`ExitRequested { code: Some }`), und das Beenden danach panikt nicht mehr |
| F-O6-mac | erfüllt | Datenordner unter `app_local_data_dir()` (`~/Library/Application Support/dev.kerker.ragoxide`), Unterordner wie F-O6; Orte der WKWebView oben genannt |
| F-O9-mac | erfüllt bis auf Sichtprüfungen | alle Wege enden in `RunEvent::Exit` → `shutdown` (oben); Panik behoben und getestet; gebaute App endet über die Aufforderung von macOS in unter 100 ms ohne laufende Arbeit; Freigabe des Antwortmodells getestet |
| F-O10-mac | Sache von B4/B6 | App braucht nach F-O10-mac keinen eigenen Mechanismus; B4 ist auf `main`, B6 nicht |
| O11-mac | erfüllt bis auf `codesign` | siehe Dateien; `codesign --verify --deep --strict` scheitert am Debug-Bau („code has no resources but signature indicates they must be present“, nur vom Linker signiert), die Signatur gehört zu B12. [Stufe 2] Einlesen und Frage: nicht geprüft (keine Modelle) |
| O15-mac | erfüllt bis auf Sichtprüfung „nach vorn“ | `open -n`, `open`, Programmdatei: 1 Prozess, kein zweiter Start, Code 0 |
| O16-mac | teilweise | Weg und Zeit (unter 100 ms ohne Last) mit gebauter App; Logik mit laufender Antwort und Abgleich in `tests/shutdown.rs`; Antwortmodell und Server frei in `tests/wiring.rs`. Offen: echter Download und laufende Antwort in der gebauten App (Release `models-1` fehlt, ADR 0162; keine Modelle), ⌘Q als Tastendruck und Schließen des letzten Fensters per Klick (keine Bedienungshilfen-Rechte; gleicher Weg wie die Aufforderung bzw. `ExitRequested`) |
| O17-mac | teilweise | Aufforderung zum Beenden mit gebauter App wie oben, Neustart ohne Fehler. Echtes Abmelden auf dem Referenzgerät nicht gemacht (hätte die Nachtsession und die parallelen Agenten beendet) |
| O18-mac | Teil App erfüllt | `kill -9` und Neustart ohne Fehler, Einzelinstanz übernimmt; Ende von Server und Worker nach `kill -9` ist B4/B6 |
| O53-mac | erfüllt bis auf Tastentest | Aufbau und Texte getestet; vordefinierte Einträge von macOS. Die Wirkung von ⌘C, ⌘V, ⌘X, ⌘A, ⌘Z in der WebView braucht Tastendrücke in der gebauten App (Bedienungshilfen-Rechte bzw. Sichtprüfung), nicht geprüft |

### Entscheidungen

- **Beenden in `RunEvent::Exit`, nicht in `ExitRequested`:** Auf macOS kommt `ExitRequested` bei ⌘Q und Abmelden nicht; nur `Exit` erreichen alle Wege. Kein `prevent_exit`.
- **Letztes Fenster beendet die App** (ADR 0310, vorgeschlagen): Standard von Tauri, unverändert.
- **Eigenes Menü statt Tauris Standardmenü:** Tauris Menü ist englisch und hat Einträge ohne Nutzen (Vollbild, Hilfe); O53-mac verlangt Texte aus `i18n.json`. Vordefinierte Einträge, weil nur sie die Bearbeiten-Aktionen an die WebView geben. Sprache: Einstellungen wie die Oberfläche, vorher die des Systems.
- **Kein Umbau der Einzelinstanz:** Das Plugin nutzt auf macOS einen Socket in `/tmp`; das reicht für O15-mac. Schwäche (nur Hinweis): Der Socket liegt im gemeinsamen `/tmp`; läuft die App bei einem anderen Benutzer zuerst, kann der zweite Benutzer weder verbinden noch den Socket ersetzen und startet ohne Einzelinstanz-Schutz (zweite Sicherung bleibt ADR 0122).
- **Prüfskript im Repo** statt nur im Bericht, damit die Prüfung es wiederholen kann; es setzt HOME und TMPDIR der App in den Ausgabeordner und braucht keine Bedienungshilfen-Rechte.

### Nacharbeit B12: Paket für macOS (2026-12-23)

Branch `mac-dmg` auf `main` 54738a1, danach `origin/main` 001b19d (mit B13) gemergt. Auftrag nach `docs/mac-release-plan.md`, B12 und B15. Gebaut und geprüft auf dem MacBook Pro M6 (macOS 27.2), parallel zu anderen Agenten. Ablauf und Aufbau: `README.md`, Abschnitte „Paket für macOS“ und „Handbuch: macOS“.

### Was gebaut wurde

| Datei | Inhalt |
|---|---|
| `bundle/build-macos.sh` | Bau des DMG: Laufzeit aus `models.toml` laden und prüfen, Worker und Wächter getrennt bauen, Prüfungen des App-Baus (H8, H11), Hinweisdatei, App über die Tauri-CLI, Prüfungen der App, DMG mit `hdiutil` |
| `bundle/tauri.macos-release.json` | schaltet das Bundle ein: `externalBin` (Worker, Wächter), `resources` (`llama-server/`, Hinweisdatei) |
| `bundle/notices.mjs`, `bundle/about.toml`, `bundle/licenses/onnxruntime/` | Hinweisdatei (F-O12-mac) |
| `tauri.conf.json` | `targets` `app`, `macOS.minimumSystemVersion` 14.0, `macOS.signingIdentity` `-`; `active` bleibt `false` |
| `src/paths.rs` | `Programs::for_os`: macOS `Contents/Resources/llama-server/llama-server`, Worker und Wächter in `Contents/MacOS`; Feld `watchdog` |
| `src/wiring.rs` | `generator_config` setzt den Wächter (Vorschlag V1 aus `docs/pruefung/kb-llm.md`) |
| `tests/bundle.rs`, Tests in `src/paths.rs`, `tests/wiring.rs` | siehe Gegenproben |
| `../.github/workflows/release-macos.yml` | Release-Workflow, nur Tag `v*` und von Hand; nicht ausgelöst |
| `../.github/workflows/ci.yml` | Prüfung auf `docling-pdf`: ein anderer Fehler von `cargo tree` ist rot (H11); sonst unverändert, keine Mehrzeit |
| `../README.md` (neu), `README.md` | Gatekeeper-Hinweis (B15, O43-mac), Handbuch macOS |

### Lokale Probe (DMG nach dem Merge von B13)

| Prüfung | Ergebnis |
|---|---|
| Bau `app/bundle/build-macos.sh` | grün; alle Prüfungen des Skripts bestanden |
| DMG | `RagOxide_0.1.0_aarch64.dmg`, 120.901.595 Byte (115,3 MiB), LZFSE; Inhalt: `RagOxide.app`, `Applications` → `/Applications`, `LICENSE.md`, `THIRD-PARTY-NOTICES.txt` |
| Größe der App (O22-mac) | 317 MB (302,4 MiB) entpackt: `ragoxide` 239,1 MB, `kb-parse-worker` 44,7 MB, `kb-llm-watchdog` 0,6 MB, `llama-server/` 31,6 MB, Hinweisdatei 1,1 MB. **Über dem Zielwert 150 MB**; der größte Teil ist `__text` der App (176 MB: LanceDB/DataFusion, ONNX Runtime statisch, WebKit-Anbindung) |
| Inhalt (O23-mac) | 19 Dateien, Liste mit SHA-256 im Abschnitt „Nacharbeit nach der Prüfung“ (Stand des letzten Baus); kein `.dSYM`, kein `kb-llm-fake-server`, keine Modelle, keine Testdaten |
| Dateien von `llama-server` | alle elf mit SHA-256 gleich `models.toml` (Bibliotheken unter dem Ladenamen, z. B. `libggml.1.dylib` = `libggml.1.0.0.dylib`), dazu `LICENSE` des Archivs; `llama-server --version` aus dem Bundle: build 12359 |
| Start aus dem gemounteten DMG | eigenes `HOME`/`TMPDIR` im Scratchpad: `start, version 0.1.0`, `ready after 187 ms`; Beenden nur der eigenen PID über `NSRunningApplication.terminate`: `shutdown done after 0 ms`, Ausgangscode 0 |
| Programme im Bundle (`tests/bundle.rs` mit `RAGOXIDE_TEST_APP_BUNDLE` auf das gemountete DMG) | Worker aus `Contents/MacOS` wandelt eine Markdown-Datei; Wächter aus `Contents/MacOS` startet `llama-server` aus `Contents/Resources/llama-server` (`--version`, Code 0). Pfade aus `Programs::for_os`, wie die App sie nimmt |
| Abhängigkeiten (O25-mac) | `otool -L`: App, Worker, Wächter nur `/System/Library/Frameworks` und `/usr/lib`, kein `LC_RPATH`; `llama-server` und Bibliotheken nur `@rpath/…` (im Ordner, `LC_RPATH` `@loader_path`) und System |
| Architektur, Mindestversion | `lipo -archs` = `arm64` für jede Programmdatei; `minos` 14.0 (App, Worker, Wächter), 13.3 (llama.cpp); `LSMinimumSystemVersion` 14.0; `CFBundleShortVersionString` = `CFBundleVersion` = 0.1.0 = Workspace = Name des DMG (O29-mac) |
| Signatur (O30-mac) | `codesign -dv`: `Signature=adhoc`, `flags=0x10002(adhoc,runtime)` für App, Worker, Wächter; `llama-server` und Bibliotheken behalten die Linker-Signatur des Archivs (`adhoc,linker-signed`, Bytes unverändert). `codesign --verify --deep --strict --verbose=2`: „valid on disk“, „satisfies its Designated Requirement“. Ohne Developer-ID keine Notarisierung (ADR 0302) |
| `spctl -a -vv` / `spctl --assess --type execute` | `rejected` (erwartet; ohne Quarantäne-Kennzeichen, das DMG ist lokal gebaut). Die Probe mit Browser-Download ist O31-mac (B14) |
| Aufräumen | App beendet, DMG ausgehängt, keine eigenen Prozesse (`pgrep` auf `ragoxide`, Worker, Wächter, `llama-server` leer). Den Datenordner `~/Library/Application Support/dev.kerker.ragoxide`, den die erste Probe vor dem Hinweis des Koordinators im echten `HOME` angelegt hatte, habe ich gelöscht (er bestand vorher nicht, enthielt nur die eigenen Einträge) |

Erste Probe vor dem Merge (DMG aus 076eec6): Start aus dem DMG mit echtem `HOME`, `ready after 309 ms`. Beim Beenden über Apple Event panikte die App (`panic at app/src/lib.rs:203`, Zeitgeber außerhalb der Laufzeit); das behebt B13, nach dem Merge endet sie sauber. In diese Probe griff ein Prüfer von B13 ein (`open`/`terminate` auf dieselbe Kennung, 13:07 bis 13:08); deshalb gilt nur die Probe oben.

### Gegenproben

| Nr. | Mutation | Ergebnis |
|---|---|---|
| G1 | `Programs::for_os("macos")` sucht `llama-server` neben der Programmdatei (alter Stand) | rot: `programs_on_macos_lie_in_the_app_bundle`, `the_release_configuration_puts_the_programs_where_the_app_looks`, `the_programs_of_a_built_app_run_from_the_bundle` |
| G2 | `generator_config` setzt den Wächter nicht | rot: `the_answer_model_runs_under_the_watchdog_of_the_package` |
| G3 | ein Byte mehr im geladenen Archiv | Bau bricht ab: „… does not match models.toml: 16907812 bytes, SHA-256 4e53…; expected 16907811 bytes, 82b0…“ |
| G4 | Ordner `llama-server` ohne `libmtmd.1.dylib` (Prüfschleife des Skripts) | Abbruch: „llama-server needs @rpath/libmtmd.1.dylib, which is not in the folder“ |
| G5 | `kb-llm-watchdog` aus `externalBin` entfernt | rot: `the_release_configuration_puts_the_programs_where_the_app_looks` |

### Entscheidungen im Bau

- **DMG mit `hdiutil`, nicht mit dem DMG-Ziel von Tauri:** Tauris `DmgConfig` kennt keine weiteren Dateien; F-O12-mac verlangt `LICENSE.md` im DMG. Außerdem richtet Tauri das Fenster per AppleScript über Finder ein (Rückfrage zur Automatisierung, Fehlerquelle in der CI). Tauri baut nur die `.app` (`targets` `app`). Folge: kein Hintergrundbild, kein vorgegebenes Fensterlayout.
- **Bibliotheken unter dem Ladenamen statt symbolischer Links:** `llama-server` lädt `@rpath/libggml.1.dylib` usw.; das Archiv löst das über Links. Im Bundle liegt jede Bibliothek einmal als gewöhnliche Datei unter dem Namen aus `otool -D`. Keine Änderung an den Mach-O-Dateien (`install_name_tool`), damit Bytes und Linker-Signatur gleich `models.toml` bleiben.
- **Bundle-Einstellungen in einer eigenen Datei:** `tauri.macos.conf.json` würde auch `cargo build` auf dem Mac lesen, und `tauri-build` bräche ohne vorherigen Lauf des Skripts an den fehlenden Ressourcen ab. Deshalb `bundle/tauri.macos-release.json` mit `--config`; `tauri.conf.json` hält nur Ziel, Mindestversion und Signatur (F-O11-mac).
- **Kein LTO:** Thin-LTO bricht beim Linken der App ab (`___isPlatformVersionAtLeast` aus `host_utils.mm.o`/`model.mm.o` von ONNX Runtime fehlt); mit `libclang_rt.osx.a` von Hand gelinkt baut es, ist aber größer (247,6 MB statt 240,5 MB). `STRIP=symbols` nicht für Build-Skripte und Proc-Macros (`CARGO_PROFILE_RELEASE_BUILD_OVERRIDE_STRIP=false`): gestrippt findet rustc die Proc-Macro-Bibliotheken nicht mehr („can't find crate for `rustversion`“).
- **Hardened Runtime** (Standard von Tauri) bleibt an; die App lädt keine Bibliotheken außerhalb des Systems, `llama-server` ist ein eigener Prozess mit eigener Signatur.
- **Hinweisdatei:** eine Textdatei `THIRD-PARTY-NOTICES.txt` (1,06 MB, 685 Crates). Rust über `cargo about` je Bauaufruf (App, Worker, Wächter; Ziel `aarch64-apple-darwin`, ohne Dev- und Build-Abhängigkeiten). Die Texte von ONNX Runtime liegen im Repo (`LICENSE`, `ThirdPartyNotices.txt` vom Tag `v1.31.0`, Commit 402979a wie in `models.toml`), weil `ort` sie nicht mitbringt. CDLA-Permissive-2.0 kommt im Graphen für macOS nicht vor (nur `webpki-roots` außerhalb des Ziels), daher kein solcher Text. Die Lizenzen von `qcms`/`quickjs` aus `pdfjs-dist/wasm` sind nicht aufgenommen: Das Bundle enthält diese Dateien nicht (nur die beiden Ersatzdecoder).
- **Release-Profil:** Umgebungsvariablen nach F-O11 (`LTO=false`, `STRIP=symbols`, `CODEGEN_UNITS=16`, `OPT_LEVEL=3`), `MACOSX_DEPLOYMENT_TARGET` aus `tauri.conf.json` auch für Worker und Wächter.
- **Release-Workflow:** Bau auf `macos-latest`, Entwurf eines Release mit `gh` in einem eigenen Job auf `ubuntu-latest` nur bei Tag. Nicht ausgelöst; `workflow_dispatch` erscheint erst, wenn die Datei auf `main` liegt.

### Kriterien (Stand des Baus, Bewertung durch die Prüfung)

| Kriterium | Stand |
|---|---|
| F-O7-mac | gebaut; Wächter zusätzlich im Bundle (ADR 0303, V1); `ragoxide-mcp` erst in Stufe 2 |
| F-O11-mac | gebaut; Workflow nicht gelaufen (O41-mac offen) |
| F-O12-mac, O33-mac | gebaut; Abgleich gegen `pnpm licenses list --prod` und `cargo about` im Skript, nicht gegen `cargo metadata` von Hand |
| O21-mac | DMG mit App und Verweis auf `/Applications`, `arm64`; Installation in der Umgebung nach F-O13-mac ist B14 |
| O22-mac | gemessen, 317 MB (302,4 MiB) entpackt, 120,9 MB (115,3 MiB) DMG: über 150 MB |
| O23-mac, O25-mac, O29-mac, O30-mac | erfüllt nach Probe oben; Start der drei Programme in der Umgebung nach F-O13-mac ist B14 |
| O31-mac | B14 |
| O41-mac | Release-Workflow nicht ausgelöst (Auftrag); bestehende CI auf `macos-latest` ist B1 |
| O43-mac | Gatekeeper, Installation, Aktualisieren, Entfernen, Datenort, FileVault, Bau und Signatur in `README.md`; Smoke-Test fehlt (B14) |
| O12-mac | `cargo tree -p ragoxide-app -e normal -i docling-pdf` leer, auch im Skript; Programmdatei ohne docling.rs |

### Prüfläufe (lokal, nach dem Merge von B13)

| Befehl | Ergebnis |
|---|---|
| `cargo fmt --all --check` | Exit 0 |
| `cargo clippy --workspace --all-targets --locked -- -D warnings`, dazu `--all-features` (mit `mock-backend`) und `-p ragoxide-app` allein | Exit 0 |
| `cargo test --workspace --locked --no-fail-fast` (Ersatzserver und Worker gesetzt) | 1081 grün, 0 rot, 4 ignoriert; vor dem Merge 1075 grün |
| `cargo test -p ragoxide-app --test bundle` mit `RAGOXIDE_TEST_APP_BUNDLE` auf das gemountete DMG | 4 grün |
| `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked` | Exit 0 |
| `cargo deny check` | advisories, bans, licenses, sources ok |
| `ui`: `pnpm lint`, `pnpm check`, `pnpm test` | Exit 0; 0 Fehler, 0 Warnungen; 466 Tests grün (`ui` unverändert) |

### Nacharbeit nach der Prüfung (B12 FAIL, `docs/pruefung/app.md` 54b2873)

| Punkt | Stand | Nachweis |
|---|---|---|
| F-O12-mac, O33-mac: Drittteile in `llama-server` | erledigt | Lizenztexte unter `bundle/licenses/llama.cpp/`, von `notices.mjs` in den Abschnitt „llama.cpp“ aufgenommen; fehlt eine Datei, bricht der Bau ab. Herkunft: Tag `b12359` von llama.cpp (Commit b1b770d90): `vendor/cpp-httplib/LICENSE`, `licenses/LICENSE-jsonhpp`, `vendor/hash/{xxhash,sha256}/LICENSE`, `vendor/hash/rotate-bits/LICENSE.md`; aus den Köpfen bzw. Enden der Quelltexte: `vendor/miniaudio/miniaudio.h` (Public Domain oder MIT-0), `vendor/stb/stb_image.h` (MIT oder Public Domain), `vendor/sheredom/subprocess.h` (Unlicense), `vendor/hash/sha1/sha1.c` (Public Domain). Dazu BoringSSL `0.20261105.0` (Commit 5e7f779, `LICENSE`), das der Bau des Archivs für cpp-httplib holt (`vendor/cpp-httplib/CMakeLists.txt`, `BORINGSSL_VERSION`) |
| Suche nach weiteren eingebauten Teilen | erledigt | `nm -C` und `strings` über `llama-server` und alle zehn Bibliotheken gegen die Liste in `vendor/`: cpp-httplib (`httplib`: libllama-common, libllama-server-impl), nlohmann/json (libllama-common), miniaudio (`ma_decoder`) und stb_image (`stbi_`) in libmtmd, subprocess.h (`subprocess_*`: libllama-common, libllama-server-impl, libmtmd), SHA-256 aus `vendor/hash` (`hash_sha256_hex`, `_sha256_*`: libmtmd), BoringSSL (`EVP_aead_*`, Pfade `_deps/boringssl-src`: libllama-common, libllama-server-impl). `XXH*` und das SHA-1 aus `vendor/hash` sind nicht als Symbol sichtbar; sie gehören zur selben statischen Bibliothek `vendor-hash` und stehen vorsorglich mit drin. Andere `_deps/` als BoringSSL kommen in den Zeichenketten nicht vor. In `THIRD-PARTY-NOTICES.txt` je mindestens ein Treffer für httplib, BoringSSL, Niels Lohmann, miniaudio, stb_image, sheredom, Igor Pavlov, Steve Reid, xxHash, William Casarin |
| O23-mac: Dateiliste im Bericht | erledigt | Tabelle unten |
| H21 Release-Workflow | erledigt (a, b; c teilweise) | (a) Schritt „release notes“ schneidet den Abschnitt „Installation unter macOS“ aus `README.md` (bricht ab ohne „Dennoch öffnen“), der Entwurf nutzt ihn mit `--notes-file`; (b) `GH_TOKEN` nur noch im Schritt des Entwurfs; (c) `cargo-about@0.9.3` festgelegt, die Actions bleiben per Tag gepinnt wie in `ci.yml` |
| H22 Größen | erledigt | Angaben in MB und MiB getrennt |
| H23 Name des Verweises | erledigt | README und Handbuch: „auf den Verweis `Applications` ziehen (der Ordner „Programme“ im Finder)“ |

Neuer Bau und Probe (eigenes `HOME`/`TMPDIR` im Scratchpad, beendet nur die eigene PID): Bau grün; DMG 120.888.609 Byte, SHA-256 `f1de3802…2e31b9b8`; Hinweisdatei `9baffae7…5c1c81f9c`. Start aus dem gemounteten DMG `ready after 180 ms`, `shutdown done after 0 ms`, Code 0; `codesign --verify --deep --strict` gültig, `Signature=adhoc`, `spctl -a -vv` `rejected`; `tests/bundle.rs` gegen das DMG 4 grün; DMG ausgehängt, keine eigenen Prozesse.

Dateien der `.app` (O23-mac, Bau nach dem vierten Durchgang; Größe in Byte):

| Datei | Größe | SHA-256 |
|---|---|---|
| `Contents/_CodeSignature/CodeResources` | 3644 | `82eeddd71dbcf96adda440281405f940ee9b96bbe2bdebed030340819ccd2fcb` |
| `Contents/Info.plist` | 964 | `70591b7ac10502ddf09af80a169b81b4beadb631ca35ae979997a471326df0d3` |
| `Contents/MacOS/kb-llm-watchdog` | 601296 | `fb880e6096e09c16dfae7326128941e9f01f541d8ae6b78b0ff31d7250413eee` |
| `Contents/MacOS/kb-parse-worker` | 44708656 | `78a4555e1b0f892b4e85993f9ddb105b974143d6e0d8b3a39855296e4540197f` |
| `Contents/MacOS/ragoxide` | 239146432 | `c15cbcd8b6a6f1761e530f028d3948d061090d9bbf3b4d5c61942c51b0110eef` |
| `Contents/Resources/icon.icns` | 16064 | `fb58a40c23ba3c8d263c38718c3f571f355eceb8aabe2fb2a4935307eaf450c5` |
| `Contents/Resources/llama-server/LICENSE` | 1078 | `94f29bbed6a22c35b992c5c6ebf0e7c92f13b836b90f36f461c9cf2f0f1d010d` |
| `Contents/Resources/llama-server/llama-server` | 20236848 | `37f89f9a68ff52958be1b53d728672d7b7eb651f2009c64f3c2bd2cee2582dee` |
| `Contents/Resources/THIRD-PARTY-NOTICES.txt` | 1088864 | `545ad7eabf16d765dccae9dd2d7f3b8f90cc0fe2146721c74e6c59fc675f7341` |

`llama-server/` enthält seit ADR 0315 nur noch das selbst gebaute `llama-server` und die `LICENSE` von llama.cpp. `ragoxide`, `kb-parse-worker`, `kb-llm-watchdog`, `llama-server`, `Info.plist` und `CodeResources` ändern sich mit jedem Bau (Signatur, Bau); die Liste jedes Baus liegt als `app-files.sha256` neben dem DMG und im Artefakt des Workflows.

### Nacharbeit nach dem zweiten Durchgang (B12 FAIL, `docs/pruefung/app.md` 737d29a)

Entscheidung des Koordinators (Option 1): Lizenztexte der eingebauten Web-Oberfläche von llama.cpp ergänzen, `tools/ui` nicht selbst bauen.

| Punkt | Stand | Nachweis |
|---|---|---|
| F-O12-mac, O33-mac: Web-Oberfläche in `libllama-server-impl.dylib` | erledigt | `bundle/licenses/llama.cpp/webui/THIRD-PARTY.txt` (617 kB), erzeugt von `webui/collect.mjs` aus `tools/ui` des Tags `b12359` (Sparse-Checkout in den Scratchpad, `npm ci --ignore-scripts` aus `package-lock.json`, nichts gebaut, nichts veröffentlicht). `notices.mjs` nimmt die Datei in den Abschnitt „llama.cpp“; fehlt sie, bricht der Bau ab. **402 npm-Pakete** (je Name, Version, SPDX und alle `LICENSE`/`LICENCE`/`COPYING`/`NOTICE`-Dateien) und die drei Ordner unter `src/lib/vendors/` (big-integer, decimal.js, nerdamer-prime). Neun Pakete haben keine Lizenzdatei, alle MIT laut `package.json` (`@polka/url`, `fastdom`, `is-reference`, `locate-character`, `mdast`, `rehype-katex`, `remark-math`, `sirv`, `strictdom`); für sie steht der MIT-Text mit dem Autor aus `package.json` in der Datei |
| Auswahl der Pakete | begründet | Alle 84 Pakete von `tools/ui/package.json` sind `devDependencies` (Vite bündelt sie), die Regel „ohne devDependencies“ trennt also nichts. Genommen: die Pakete, die `src/` importiert (ohne Tests und Stories), die Imports und Plugins von `src/app.css` (tailwindcss, @tailwindcss/forms, @tailwindcss/typography, tw-animate-css), die Laufzeit von SvelteKit, Svelte und dem Service-Worker (workbox-window, -precaching, -routing, -core, -strategies), transitiv mit ihren `dependencies` aus `package-lock.json`. Ohne `optionalDependencies` (native Node-Bauten wie `@napi-rs/canvas`) und ohne `peerDependencies` (die zieht sonst Vite, Rollup und esbuild herein; ausgelieferte Peers wie Svelte sind selbst Wurzeln). Die PWA-Plugins (`@vite-pwa/sveltekit`, `vite-plugin-pwa`) laufen beim Bau; nur sie selbst sind drin. Ergebnis ist eine Obermenge dessen, was Vite bündelt (etwa die Server-Teile von `@modelcontextprotocol/sdk`); 1.076 Pakete installiert, 402 genommen |
| Abgleich mit den Assets | Stichprobe | Die 60 gzip-Teile aus `libllama-server-impl.dylib` entpackt (größter 9.810.310 Byte JavaScript, wie im Prüfbericht). Kopfkommentare sind fast alle weg-minifiziert; der einzige erhaltene ist der von decimal.js (Michael Mclaughlin, Ordner `vendors/`), er steht in der Liste. Zeichenketten-Stichprobe in den Assets und Liste: mermaid, katex, dompurify, dexie, highlight.js, @codemirror/view, svelte, d3, dayjs, cytoscape, marked, uuid, zod, ajv je in Assets und Liste; pdfjs-dist, fflate, workbox-window, lodash-es, khroma, roughjs, stylis, dagre-d3-es, @braintree/sanitize-url, tailwind-merge in der Liste (in den minifizierten Assets nicht am Namen erkennbar). Kein in den Assets erkanntes Paket fehlt in der Liste |
| H25 fiat-crypto | erledigt | `boringssl-fiat.LICENSE` (`third_party/fiat/LICENSE` des Tags `0.20261105.0`, mit „Copyright 2015-2020 the fiat-crypto authors“) |
| H26 YaRN | erledigt | `yarn.LICENSE` mit dem Hinweis aus dem Metal-Quelltext in `libggml-metal` |

Neuer Bau und Probe (eigenes `HOME`/`TMPDIR`, beendet nur die eigene PID): Bau grün; DMG 120.932.873 Byte, SHA-256 `a6464566…a4c96cfb`; Hinweisdatei 1.700.527 Byte, `dc09c1f3…62dae7d46d`. Start aus dem gemounteten DMG `ready after 225 ms`, `shutdown done after 0 ms`, Code 0; `codesign --verify --deep --strict` gültig, `Signature=adhoc`, `spctl -a -vv` `rejected`; `tests/bundle.rs` gegen das DMG 4 grün; DMG ausgehängt, PID beendet. Dateiliste oben auf diesen Bau aktualisiert (geändert: `ragoxide`, `CodeResources`, Hinweisdatei).

### Nacharbeit nach dem dritten Durchgang (B12 FAIL 65a53a4; ADR 0315, 0316)

Der Inhaber hat entschieden: `llama-server` auf macOS selbst bauen, aus `b12359`, mit Metal, ohne Weboberfläche (ADR 0315); das Größenziel gilt für das DMG (ADR 0316). `origin/main` (bb34e78) ist gemergt. Damit sind das offizielle macOS-Archiv, die zehn Bibliotheken, `webui/THIRD-PARTY.txt`, `webui/collect.mjs` und die Texte zu BoringSSL, fiat-crypto, xxHash und SHA-1 entfallen; die Abschnitte oben zu Archiv, Ladenamen und Web-Oberfläche beschreiben den früheren Stand.

| Punkt | Stand | Nachweis |
|---|---|---|
| Bauskript | `bundle/build-llama-server.sh` | Quelle: GitHubs Archiv des Commits `b1b770d90d94cad9e9ea5b993bdbc383a522fb28` (Tag `b12359`) von `codeload.github.com`, SHA-256 `ae855667…ddde1acb4`, 38.905.965 Byte; lokal über beide Adressen von GitHub gleich. Prüfung gegen `models.toml`, sonst Abbruch (G7). Gebaut wird nur das Ziel `llama-server`, Zwischenstand und Quelle in `target/llama-server-build/` mit Stempel (Prüfsumme der Quelle und Schalter); rund 75 s auf dem M6 |
| CMake-Schalter | fest, im Skript und in `models.toml` | `CMAKE_BUILD_TYPE=Release`, `CMAKE_OSX_ARCHITECTURES=arm64`, `CMAKE_OSX_DEPLOYMENT_TARGET=14.0`, `BUILD_SHARED_LIBS=OFF`, `GGML_NATIVE=OFF`, `GGML_METAL=ON`, `GGML_METAL_EMBED_LIBRARY=ON`, `GGML_BLAS=ON`, `GGML_RPC=OFF`, `GGML_CCACHE=OFF`, `LLAMA_BUILD_UI=OFF`, `LLAMA_USE_PREBUILT_UI=OFF`, `LLAMA_OPENSSL=OFF`, `LLAMA_BUILD_TESTS=OFF`, `LLAMA_BUILD_EXAMPLES=OFF`, `LLAMA_BUILD_TOOLS=ON`, `LLAMA_BUILD_SERVER=ON`, `LLAMA_BUILD_APP=OFF`, `LLAMA_CONNECT=OFF`, `LLAMA_BUILD_NUMBER=12359`, `LLAMA_BUILD_COMMIT=b1b770d90`. Begründung je Schalter: Weboberfläche kommt nach `scripts/ui-assets.cmake` aus `tools/ui/dist`, aus `npm` (`LLAMA_BUILD_UI`, Standard aus) oder als Download vom HF-Bucket (`LLAMA_USE_PREBUILT_UI`, Standard **an**), deshalb beide aus; `LLAMA_OPENSSL` (Standard an) fände sonst das OpenSSL von Homebrew und linkte es dynamisch, die App spricht den Server nur über HTTP auf 127.0.0.1 an; `GGML_NATIVE=OFF`, damit kein `-mcpu=native` des Bau-Rechners (M6) auf älteren Apple-Chips fehlt; statisch, damit keine Bibliotheken und kein `@rpath` nötig sind; Build-Nummer und Commit fest, weil das Archiv kein Git hat (und `GIT_CEILING_DIRECTORIES` verhindert, dass CMake den Commit von RagOxide nimmt). Der Test `the_llama_server_build_follows_models_toml` vergleicht die Listen in Skript und `models.toml` |
| Belege des Baus | im Skript geprüft und selbst nachgesehen | `ui.cpp` mit `std::array<llama_ui_asset, 0>`; im Programm 0 gzip-Teile über 1 kB (vorher 60), 0 Treffer für `_app/immutable`, `workbox`, `mermaid`, `EVP_`, `boringssl`; `otool -L` nur Accelerate, Foundation, Metal, MetalKit, CoreFoundation, `libSystem`, `libc++`, `libobjc`; `lipo` arm64, `minos 14.0`; `--version` `build 12359, commit b1b770d90`; `--list-devices` `MTL0: Apple M6`. Gegenprobe G8: `ui.cpp` mit drei Assets → Abbruch „the build embeds web assets“ |
| `models.toml` | umgestellt | Eintrag `llama-server-macos-arm64` (Id und Version unverändert): `source` auf den Commit, Datei 1 das Quellarchiv mit SHA-256 und Größe (ohne `source`-Feld: das Schema kennt nur Release-Assets und Hugging Face), Datei 2 `llama-server` ohne Prüfsumme; Schalter und Begründung im Kommentar |
| Prüfsummen der gebauten Datei | entschieden | Nicht in `models.toml`: Der Bau ist über Xcode-Fassungen und Rechner nicht bytegleich (Mach-O-UUID, Code des Compilers), eine feste Prüfsumme bräche jeden Bau in der CI. Festgehalten werden stattdessen die Prüfsumme der Quelle und die Schalter (`models.toml`) und die SHA-256 jedes Baus in `app-files.sha256` (Artefakt) und in der Dateiliste dieses Berichts. Dieser Bau: `85397aa0…b7c53f77`, 20.253.360 Byte |
| kb-llm | angepasst | `server_file` sucht das Programm am Namen, auch ohne Archiv (Windows unverändert im Archiv). Test `the_runtime_follows_the_platform`: macOS-Programm `llama-server` ohne Archiv und Prüfsumme, Quellarchiv des Commits mit SHA-256 und Größe. `tests/common/real.rs` `verify_server`: prüft weiter jede Archivdatei (Windows), unter macOS nur, dass das Programm da ist. `real_server` mit `RAGOXIDE_TEST_LLAMA_SERVER_DIR` auf `Contents/Resources/llama-server` im gemounteten DMG: Prüfung der Serverdateien besteht, dann wie vorher Abbruch „the model of Fast with drafter is required“ (keine Modelle) |
| kb-rag | angepasst | `tests/real/mod.rs` `verify_server`: das Programm muss da sein, Archivdateien wie bisher (Windows); `measure` nutzt dieselbe Prüfung |
| kb-core | **nicht betroffen** | `kb-core/tests/manifest.rs` (gesperrt) prüft für `llama-server-macos-arm64` nur Id und Version `b12359`, beide unverändert; `every_pinned_file_keeps_its_measured_values` führt den Eintrag nicht. 26 grün, keine Änderung nötig |
| Lizenzen | nur noch der eigene Bau | Gesucht mit `nm`/`strings` im Programm und mit `grep` nach Copyright-, Lizenz- und Public-Domain-Vermerken in allen 158 kompilierten Quelldateien (aus den Objektdateien des Baus, dazu die Unity-Dateien von `src/` und `tools/mtmd/` und die Metal-Kernels). Enthalten und aufgenommen: `LICENSE` von llama.cpp, cpp-httplib (`httplib`), nlohmann/json, miniaudio (`ma_decoder`), stb_image (`stbi_`), subprocess.h, SHA-256 aus `vendor/hash` (`hash_sha256_hex`) mit rotate-bits (Header), neu `common/base64.hpp` (Unlicense), tinyBLAS von llamafile (`ggml-cpu/llamafile/sgemm.cpp`, MIT, Mozilla Foundation), YaRN (CPU und Metal), der aus ggllm.cpp übernommene BPE-Tokenizer (MIT, Vermerk in `src/llama-vocab.cpp`). Nicht enthalten und entfernt: Weboberfläche, BoringSSL/fiat-crypto, xxHash und SHA-1 aus `vendor/hash` (keine Symbole; das SHA-1 im Programm ist das von cpp-httplib) |
| Release-Workflow, CI | angepasst | Release: Ninja installieren, Bau über `build-macos.sh`. CI: neuer Job „llama-server for macOS (own build)“ auf `macos-latest`, parallel zu den Windows-Jobs, mit Cache von `target/llama-server-build` je Skript und `models.toml`; führt das Bauskript samt aller Prüfungen aus |
| O22-mac (ADR 0316) | erfüllt | DMG 114.670.108 Byte (114,7 MB, 109,4 MiB) < 150 MB; entpackte App 305.802.401 Byte (305,8 MB), davon `llama-server` 20,3 MB statt vorher 31,6 MB in elf Dateien |

Neuer Bau und Probe (eigenes `HOME`/`TMPDIR`, beendet nur die eigene PID): Bau grün; DMG SHA-256 `641500e9…38d06a62`; Hinweisdatei 1.070.907 Byte, `89f3cf0f…ef3566d41`. Start aus dem gemounteten DMG `ready after 212 ms`, `shutdown done after 0 ms`, Code 0; `codesign --verify --deep --strict` gültig, App `Signature=adhoc`, `llama-server` `adhoc,linker-signed`; `spctl -a -vv` `rejected`; `tests/bundle.rs` gegen das DMG 5 grün (Worker wandelt, Wächter startet `llama-server --version` aus dem Bundle); DMG ausgehängt, PID beendet.

Prüfbefehle nach dieser Nacharbeit: `cargo fmt --all --check` Exit 0; `cargo clippy` (Workspace, `--all-features`, `-p ragoxide-app` allein) Exit 0; `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked` Exit 0; `cargo deny check` ok; `cargo test --workspace --locked --no-fail-fast` 1114 grün, 1 rot: `kb-mcp` `stdio` `j25_program_ends_with_code_0_when_the_client_closes_both` (Ende nach 1,43 s unter Last; `kb-mcp` nicht berührt), einzeln dreimal wiederholt 3 von 3 grün; 4 ignoriert.

Gegenproben: G7 ein Byte mehr im Quellarchiv → „… does not match models.toml: 38905966 bytes …“; G8 Web-Assets in `ui.cpp` → „the build embeds web assets“; die Schalterlisten in Skript und `models.toml` vergleicht ein Test.

### Nacharbeit nach dem vierten Durchgang (B12 FAIL 8790fba)

| Punkt | Stand | Nachweis |
|---|---|---|
| Suche nach Herkunftsvermerken | systematisch | Alle Dateien, die in `llama-server` eingehen: übersetzte Quellen aus `ninja -t commands llama-server`, eingebundene Header aus `ninja -t deps` ohne SDK (zusammen 602), die eingebetteten Metal-Quellen. Darin `grep -iE` nach „adapted from“, „ported from“, „based on“, „derived from“, „taken from“, „borrowed from“, „inspired by“, „copied from“, „copyright“, „(c) <Jahr>“, „licen[cs]e“ (ohne `vendor/`, dessen Teile schon einzeln geprüft sind); 140 Treffer, jeder gelesen |
| Aufgenommen | neu | **Arm optimized-routines** (`ggml-cpu/vec.h`, sechs `expf`/`silu`-Routinen, Zweig `__ARM_NEON && __aarch64__`): `arm-optimized-routines.LICENSE` (LICENSE des Repos ARM-software/optimized-routines, Stand Commit 189dfef, MIT OR Apache-2.0 WITH LLVM-exception, „Copyright (c) 1999-2022, Arm Limited“). **Pillow** (`tools/mtmd/mtmd-image.cpp`, Resampling, im Programm `img_tool::resize_pillow`): `pillow.LICENSE` (HPND/MIT-CMU, LICENSE von python-pillow/Pillow, Stand Commit 7c12163). **whisper.cpp** (`tools/mtmd/mtmd-audio.cpp`, „some of the code here is copied from whisper.cpp“; MIT der ggml-Autoren wie llama.cpp): Vermerk. **DRY-Sampler** (`src/llama-sampler.cpp`, „Ported from Koboldcpp … (Original author: pi6am)“): Vermerk mit der MIT-Freigabe des Autors (unten). **Unicode-Daten** (`src/unicode-data.cpp`, erzeugt aus der Unicode-Datenbank, H33): `unicode.LICENSE` (Unicode License v3, aus `unicode-ident` 1.0.27) |
| Begründet weggelassen | | `ggml-cpu/vec.h` Z. 1109 „borrowed from … openvino“ (`exp_ps_sve`): nur unter `__ARM_FEATURE_SVE`, der Bau hat keine SVE-Schalter (`ninja -t commands`: 0 × `sve`), Apple-Chips kennen kein SVE. Reine Verfahren ohne übernommenen Code: Z-Algorithmus (Vermerk „public domain“), SentencePiece-Viterbi („based on … algorithm“), Abramowitz-Stegun, Aufbau von Modellen nach Referenzen in transformers/torchvision (`llama4.cpp`, „approach suggested by Acly“), „Inspired by hf apply_chat_template“. Übernahmen innerhalb von llama.cpp selbst („copied from qwen2“, „adapted from deepseek32.cpp“, `copied from common_tokenize`) |
| DRY-Sampler (H32) | recherchiert, **offen für den Inhaber** | Der Code kam mit llama.cpp PR #9702 (wwoodsTM, gemergt 2024-10-25) aus koboldcpp (AGPL-3.0, PR LostRuins/koboldcpp#982, Autor pi6am). In derselben PR schreibt pi6am am 2024-10-18: „I don't have any objections to porting any or all of my DRY implementation from koboldcpp into llama.cpp. I officially give permission to incorporate it into llama.cpp under the MIT license.“ (https://github.com/ggml-org/llama.cpp/pull/9702#discussion_r1805786189); wwoodsTM bestätigt das am selben Tag und führt pi6am als Mitautor. Nach der Quelle ist der Teil damit unter MIT in llama.cpp; ob eine Freigabe in einem PR-Kommentar genügt, entscheidet der Inhaber. Bis dahin steht ein Vermerk mit Link in der Hinweisdatei |
| H31 Pfade im Programm | erledigt | `-ffile-prefix-map` für Quell- und Bauordner (C, C++, Objective-C); das Skript bricht ab, wenn der Bauordner im Programm steht. `strings -a llama-server \| grep -c /Users/` → 0 (vorher 279). Zweiter Bau aus frischem Bauordner: gleiche SHA-256 `37f89f9a…2582dee`, also auf derselben Xcode-Fassung bytegleich. Eine Prüfsumme in `models.toml` bleibt trotzdem aus (der CI-Runner hat eine andere Clang-Fassung) |
| H39 Tests | erledigt | `verify_server` in `kb-llm/tests/common/real.rs` und `kb-rag/tests/real/mod.rs`: für ein Programm ohne Prüfsumme zusätzlich `--version`, erwartet „build 12359, commit b1b770d90“ aus Version und Commit in `models.toml`. Gegenprobe: Ordner mit `/usr/bin/true` als `llama-server` → kb-llm und kb-rag „… is not the build of models.toml: expected "build 12359, commit b1b770d90", got """; mit dem Bau aus dem DMG besteht die Prüfung, danach Abbruch an den fehlenden Modellen |
| H37 README | erledigt | Voraussetzungen (Command Line Tools, CMake, Ninja), Schreibort `target/llama-server-build/`, Satz zu 13.3 ersetzt; den Abschnitt „Handbuch: macOS“ (B16) nicht angefasst |
| H35 Abnahmetexte | erledigt, eigener Commit | F-O7-mac, F-O12-mac, O23-mac, O33-mac (`docs/abnahme-app.md`), F-F12-mac, F40-mac, F-F1-mac, F44-mac (`docs/abnahme-kb-llm.md`) auf ADR 0315 |

Prüfbefehle: `cargo fmt --all --check` Exit 0; `cargo clippy` (Workspace, `--all-features`) Exit 0; `cargo doc` mit `-D warnings` Exit 0; `cargo deny check` ok; `cargo test --workspace --locked --no-fail-fast` 1115 grün, 0 rot, 4 ignoriert.

Neuer Bau und Probe (eigenes `HOME`/`TMPDIR`, beendet nur die eigene PID): DMG 114.631.176 Byte, SHA-256 `e47fc152…59cf9d325`; Hinweisdatei 1.088.864 Byte, `545ad7ea…675f7341`; `llama-server` 20.236.848 Byte. Start aus dem gemounteten DMG `ready after 195 ms`, `shutdown done after 0 ms`, Code 0; `codesign --verify --deep --strict` gültig, `Signature=adhoc`, `spctl -a -vv` `rejected`; `tests/bundle.rs` gegen das DMG 5 grün; in der Hinweisdatei je mindestens ein Treffer für „Arm Limited“, „Secret Labs“ (Pillow), „pi6am“, „UNICODE LICENSE V3“, „whisper.cpp“; DMG ausgehängt, PID beendet. Entpackte App 305.803.846 Byte.

### Offen und Hinweise

- **O22-mac:** nach ADR 0316 erfüllt (DMG 114,7 MB). Frühere Notiz: entpackt 317 MB statt 150 MB. Hebel: Fat-LTO (nicht versucht; Thin-LTO brachte nichts), `opt-level = "s"`, Funktionen von LanceDB/DataFusion abschalten, ONNX Runtime ohne CoreML. Entscheidung des Inhabers nötig (ADR 0253 gilt für Windows mit WebView2).
- Die Daten der Web-Ansicht liegen unter `~/Library/WebKit/dev.kerker.ragoxide` und `~/Library/Caches/dev.kerker.ragoxide` (F-O6-mac; Ordner nach dem Start vorhanden).
- Die Hinweise zum Entwurf des Release schneidet der Workflow aus dem Abschnitt „Installation unter macOS“ des `README.md` (seit der Nacharbeit nach der Prüfung).
- Lokal braucht das Skript pnpm 12; im Worktree löste `pnpm` auf 9.15.9 auf (mise), deshalb `mise exec pnpm@12.6.0 -- app/bundle/build-macos.sh`.
- `cargo-about` 0.9.3 lokal installiert (`cargo install cargo-about --locked --features cli`).

## Vorschläge für docs/todo.md (nicht committet)

- F-O9-mac in der Abnahme berichtigen: Unter macOS kommt die Aufforderung zum Beenden als `RunEvent::Exit` ohne `ExitRequested` an.
- Sichtprüfung durch den Inhaber oder die Prüfung: ⌘C/⌘V/⌘X/⌘A/⌘Z in Eingabefeld und markierter Antwort, ⌘Q und Schließen des letzten Fensters per Klick, Fenster nach zweitem Start vorn, einmal echtes Abmelden (O17-mac).
- Startdialog und Ausgangscode (F-O5-mac, O10) in der gebauten App: Skript mit präpariertem Datenordner, Dialog per Hand bestätigen.
- Socket der Einzelinstanz in `/tmp` (mehrere Benutzer, siehe Entscheidungen); bei Bedarf im Plugin bzw. mit eigenem Ort (vgl. M3).
- Lokal: Die Tauri-CLI setzt `MACOSX_DEPLOYMENT_TARGET=10.13`; wer abwechselnd `cargo test` und `pnpm tauri build` laufen lässt, übersetzt sonst jedes Mal LanceDB neu (im Debug-Bau über eine Stunde). Hängt mit M7 (Mindestversion) zusammen.

### Prüfläufe B13

| Prüfung | Ergebnis |
|---|---|
| `cargo fmt --all --check` | grün |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | grün |
| `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings` | grün |
| `cargo clippy -p ragoxide-app --all-targets [--features mock-backend] -- -D warnings` | beide grün |
| `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked` | grün |
| `cargo test --workspace --locked` mit Ersatzserver und Worker | 1062 bestanden, 0 fehlgeschlagen, 4 ignoriert; kein Flake, keine Wiederholung nötig |
| `cargo test -p ragoxide-app --features mock-backend` | 67 bestanden |
| neue Tests | `tests/menu.rs` (2), `the_end_releases_the_answer_model_and_its_server`, `the_end_waits_on_the_runtime_from_a_thread_outside_it` |
| Gegenproben | Antwortmodell beim Beenden festgehalten (`mem::forget` eines Klons in `Wired::shutdown`) → `the_end_releases…` rot; Timer außerhalb der Laufzeit (alte Form) → `the_end_waits…` rot mit „there is no reactor running“; gebaute App vor der Behebung: `panic at app/src/lib.rs:216`, Socket blieb liegen |
| `ui/`: eslint, prettier, svelte-check, vitest | grün; svelte-check 530 Dateien ohne Fehler und Warnungen, vitest 26 Dateien, 465 Tests (`ui/` unverändert) |
| gebaute App | `scripts/check-lifecycle-macos.sh`, drei Läufe, Ergebnis oben |

CI (Windows): Lauf 51277163736 (810ca10) rot in Clippy: `menu::Shown` wird unter Windows nie gelesen (`dead_code`); behoben in 2bc8ba5 (Prüfung „schon gezeigt“ im gemeinsamen Teil). Lauf 51278972499 (2bc8ba5): Clippy grün, UI-Job grün; im Check-Job war `kb-llm --test lifecycle`, `the_old_server_ends_before_the_new_one_starts` rot („the watcher saw every server“, 0 statt 10), bekannt als V7 in `docs/todo.md`, `kb-llm` nicht berührt; Wiederholung mit `gh run rerun --failed`: beide Jobs grün.

## Vorschläge für docs/todo.md

Nicht committet (Punkt 7):

- Paket O, Eintrag vom 2026-12-22: „Anträge aus dem Bericht: `kb-parse` ohne docling.rs“ ist mit ADR 0312 und der Nacharbeit erledigt; ADR 0312 wartet auf die Bestätigung des Inhabers.
- Neuer Flake (Prüfung H6): `kb-models`, `construction::files_are_loaded_once_when_built` scheiterte einmal im vollen Lauf (gekürzter Pfad `tiny-embedd/…`).
- Hinweis an D: Die Datei `<Teil-Datei> sha256` neben einer Teil-Datei ist 7 Zeichen länger als die Teil-Datei, `check_paths` prüft sie nicht.
- Abnahme O10: Das Protokoll unter `logs/` ist bei „keine geänderte Datei“ ausgenommen (Prüfung H7).
- Phase Windows: größte Länge des Datenordners für den Index (LanceDB) unter Windows ermitteln; dort bricht der Index vor der Grenze der Modellverwaltung (O40).
- Neuer Flake in der CI (Windows): `kb-parse --test process`, `a67_one_pdf_or_image_call_at_a_time_in_the_order_they_come` (Reihenfolge c vor b bei 150 ms Abstand unter Last); lokal dreimal grün, Logik von A nicht berührt.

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
- `kb-parse/` (ADR 0312, Freigabe durch den Koordinator): Feature `docling` (Standard an) in `Cargo.toml`, dazu `optional` an docling.rs und den nur von der Umwandlung genutzten Crates, `required-features` an den beiden Programmen und den vier Testprogrammen; `#[cfg(feature = "docling")]` in `src/convert/mod.rs` und `src/worker.rs`; ein Absatz im README. Kein Testcode geändert.
- `.github/workflows/ci.yml`: Clippy für `app` ohne Feature, Prüfung „kein `kb-core/mock` im echten Bau“ (`cargo tree`), Bau von `kb-llm-fake-server` und Variable `RAGOXIDE_TEST_FAKE_LLAMA_SERVER` für `cargo test`, Test von `app` mit `mock-backend`.
- `ui/api/bindings.ts` (ADR 0250 c): neu erzeugt nach dem geänderten Kommentar (O06), zwei Zeilen.
- `ui/api/index.ts` und `ui/vite.config.ts` (ADR 0250 b): Konstante `__RAGOXIDE_MOCK_BACKEND__`; im Bundle der Tauri-CLI (`TAURI_ENV_PLATFORM`) fehlt das Mock-Backend, Mock-Module gelten als frei von Nebenwirkungen. Gemessen: `index-*.js` 428,77 kB (gzip 131,85) mit Mock, 370,83 kB (gzip 114,65) ohne; die Fixture-Texte (`Jedes Gerät wird mindestens …`) fehlen im Bundle ohne Mock. Erster Ansatz (ohne Mock bei jedem `vite build`) brach `viewer/e2e/bundle.spec.ts`, der das gebaute Bundle mit Mock im Browser prüft; daher die Bedingung über die Tauri-CLI. Konflikt mit M in `vite.config.ts` möglich (W13 in der Abnahme von M).

## Abhängigkeiten (O03)

| Crate | Version | Zweck | Lizenz |
|---|---|---|---|
| `tauri-plugin-single-instance` | =2.5.5 | Einzelinstanz (ADR 0246) | Apache-2.0 OR MIT |
| `tokio` | =1.54.1 | Laden, Entladen, Warten | MIT |
| `rustls` | =0.23.46, Feature `aws_lc_rs` | Anbieter beim Start | Apache-2.0 OR ISC OR MIT |
| `sys-locale` | =0.3.2 | Sprache des Systems für den Startdialog (Nacharbeit 1) | MIT OR Apache-2.0 |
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
| O01 | erfüllt mit Vermerk | Abschnitt „Änderungen außerhalb von app/“. Die zwei Commits an `docs/todo.md` (f1d123d, de5f953) verstoßen gegen „Verzeichnis“; sie bleiben nach Vorgabe des Koordinators stehen, künftige todo-Änderungen nennt der Bericht nur (Abschnitt „Vorschläge für docs/todo.md“) |
| O02 | teilweise | `cargo tree --package ragoxide-app --edges normal,features --invert kb-core`: nur `default`, `ts`; mit `--features mock-backend` zusätzlich `mock` (Gegenprobe). Alte Tests in `tests/backend.rs` (25) mit Feature grün, unverändert. Prüfung der Programmdateien des Installers: wartet auf ADR |
| O03 | erfüllt | Tabelle oben, `cargo deny check` grün |
| O04 | erfüllt | keine Modellnamen, Prüfsummen oder Archivnamen in `app/src/`; `MODELS_TOML` per `include_str!` |
| O05 | erfüllt | `tests/lazy.rs`: `loading_does_not_block_the_only_executor_thread_and_builds_once` (Bau der Modelle) und `the_wiring_runs_beside_other_work_on_one_thread`, der seit der Nacharbeit die Ticks je Abschnitt zählt: 41 während des blockierenden Baus der Modellverwaltung, 40 während des langsamen Öffnens des Speichers (je 300 ms, Schwelle 20). Gegenproben: `spawn_blocking` in `Slot::acquire` entfernt → „only 0 ticks during 300ms of building“; Modellverwaltung direkt gebaut (G08 der Prüfung) → „only 0 ticks while the hub was built“. Freigabe des Speichers siehe F-O9 unten |
| O06 | erfüllt | Kommentar in `commands.rs`, Bindings neu erzeugt, `tests/bindings.rs` grün |
| O07 | erfüllt | `wiring.rs`; `cargo tree -p ragoxide-app` nennt `kb-store`, `kb-index`, `kb-parse`, `kb-chunk`, `kb-models`, `kb-hub`, `kb-llm`, `kb-ingest`, `kb-rag`; Test `the_app_starts_without_models_and_loads_them_after_providing` baut das Backend in einem leeren Datenordner mit Testmodellen, Testmanifest und Ersatzserver |
| O08 | teilweise | Befehle warten und antworten danach (`tests/lazy.rs`, `tests/shutdown.rs`, `BackendSlot`); Fenster vor dem Öffnen von Speicher und Index durch Aufbau (`setup` startet nur einen Task). Zeitmessung Start bis Fenster: offen (braucht gebaute App, Messung auf dem Referenzgerät) |
| O09 | erfüllt | gleicher Test: ohne Modelle `models_ready` falsch, Bibliothek, Umfang und Einstellungen gehen, nichts gebaut; `model_missing` vor dem Bereitstellen; nach `provide_models(fast)` aus dem Offline-Paket laden Embedder, Zähler und Reranker ohne Neustart. Suchen und Fragen nach dem Bereitstellen ohne Neustart: im selben Test (leere Bibliothek, `search` leer, `ask` mit `no_sources`); Einlesen echter Dateien braucht den Worker (Variablen) und ist offen |
| O10 | erfüllt bis auf Dialog und Ausgangscode des Prozesses | `tests/wiring.rs`: neuere Datenbank, schreibgeschützt, Datenordner nicht anlegbar, Index unlesbar → eigene Art, Code ≠ 0, Prüfsummen vorher = nachher; fehlender `llama-server` → `generator`. Fehlender Worker → `parse` (`tests/ingestion.rs::a_missing_parse_worker_fails_the_file_with_parse`; Gegenprobe ohne die Prüfung in `IngestionParser`: rot mit `Io`, „cannot start worker“). Sprache des Dialogs: Einstellungen, wenn der Speicher offen war, sonst Sprache des Systems über `sys-locale` (`the_start_dialog_speaks_the_language_of_the_settings`, Unit-Tests in `start_error.rs`; Gegenprobe ohne Lesen der Einstellungen: rot, `None`). `EmbeddingMismatch`: umbenannt, neuer Index, Hinweis, und das Dokument wird neu eingelesen und ist im neuen Index auffindbar (`after_rebuilding_the_index_every_document_is_read_in_again` mit echtem Worker; Gegenprobe ohne `requeue_all`: rot, `Unchanged`). Nicht geprüft: der native Dialog und der Ausgangscode des laufenden Prozesses (gebaute App, B13) |
| O11 | teilweise | Ordner nach F-O6 im Test; Temp-Ordner und Programmordner nach einem Lauf: offen (gebaute App) |
| O12 | erfüllt im Code und Baum (Test mit PDF offen) | Nach ADR 0312: `kb-parse` hat das Feature `docling` (Standard an), die App bindet `kb-parse` mit `default-features = false`. `cargo tree -p ragoxide-app -e normal -i docling-pdf`: „did not match any packages“ (leer); `-i ort` nennt nur noch `kb-models`. Gegenprobe: `cargo tree -p kb-parse -e normal -i docling-pdf` zeigt es. Die CI prüft das im Schritt „no mock of kb-core and no docling.rs in the real app“. Tests von A unverändert und grün (Workspace-Lauf). Test der Reihenfolgen mit PDF braucht echte Parser-Modelle |
| O13 | teilweise | Konstante `MAX_THREADS` = 8, README; Last bei gleichzeitigem Einlesen und Antworten: Stufe 2 |
| O14 | erfüllt (Stufe 2) | keine Platzhalter mehr im Code (`pending.rs` entfernt); in Stufe 1 endete `search` mit `config` und „answering is not wired yet“ (Test in f1d0edd). Vor dem Bereitstellen enden `search` und `ask` jetzt mit `model_missing` (Test) |
| O15 | teilweise | Plugin als erstes registriert, Ausgangscode 0 aus dem Quelltext des Plugins; Test mit zwei Prozessen: offen (gebaute App) |
| O16 | teilweise | `tests/shutdown.rs`: laufende Antwort abgebrochen, als abgebrochen gespeichert, `shutdown` kehrt erst danach zurück, unter 5 s; Abgleich abgebrochen oder abgewiesen; danach keine neue Operation. Mit echtem Download und Prozessliste: offen (gebaute App) |
| O17 | offen: Windows | Weg im Code: tao wandelt `WM_ENDSESSION` in das Ende der Ereignisschleife, die App beendet in `RunEvent::Exit`. Auf macOS gilt O17-mac (Beenden-Aufforderung → `ExitRequested` → `Exit`), ungeprüft |
| O18 | offen: Windows | Job-Objekt nach F-O10 nicht gebaut (Windows-Anpassung, zurückgestellt); macOS nach F-O10-mac über F und A |
| O19, O20, O48 | offen | Messkriterien, brauchen gebaute App und Referenzgerät; gemessen nur mit Testmodellen: erstes Laden des Embedders 5 bis 17 ms, erneutes Laden 3 ms (`tests/wiring.rs`, aussagelos für echte Modelle) |
| O47 | erfüllt | `tests/lazy.rs`: getrenntes Entladen (Aufrufe nur des Embedders halten den Reranker nicht), laufender Aufruf und `hold_embedder` verhindern es, erneutes Laden mit gleichem Ergebnis, gleichzeitige Aufrufe bauen einmal (beim ersten Laden und nach dem Entladen), Laufzeit mit einem Thread; `tests/wiring.rs::models_unload_when_idle_and_load_again` mit echten Hüllen. Seit der Nacharbeit: `parsing_for_ingestion_keeps_the_embedder` (der Parser hält den Embedder während der Umwandlung; Gegenprobe ohne `hold_embedder` im Parser: rot), und der Chunker hält ihn ebenfalls, sodass zwischen Umwandeln und Einbetten keine Lücke bleibt. Standard 5 Minuten als `DEFAULT_IDLE_UNLOAD` |
| O21 bis O28, O30, O31, O33, O35, O37, O38, O41 (Release-Workflow), O49, O50 | wartet auf ADR / offen: Windows | Paketierung nicht begonnen |
| O29 | teilweise | `tests/version.rs`: `tauri.conf.json` = Workspace-Version; Installer und Dateieigenschaften: wartet auf ADR |
| O32 | erfüllt | kein Updater im Code |
| O34 | offen | gehört zu Lizenzhinweisen und Paketierung |
| O36 | erfüllt | `capabilities/default.json` unverändert, `tests/capabilities.rs` grün; das Plugin der Einzelinstanz braucht keine Fähigkeit; CSP unverändert |
| O39 | offen | braucht echte Modelle (`RAGOXIDE_TEST_APP_MODELS_DIR` u. a.) und den Worker; nicht gebaut |
| O40 | erfüllt (Teil PDF offen) | Umlaute und Leerzeichen wie bisher. Pfadlänge: `tests/ingestion.rs::a_data_folder_over_the_path_limit_ends_the_start_with_its_own_message` – ein Datenordner von `max + 1` Zeichen endet vor dem Anlegen von Ordnern mit `DataFolderTooLong` (Code 18) und einer Meldung mit der größten Länge; einer von genau `max` Zeichen startet, und die Modellverwaltung nimmt alle Modelldateien an. Gegenprobe ohne die Prüfung: rot („the start must fail“). Größte zulässige Länge des Datenordners mit dem heutigen `models.toml`: 183 Zeichen (`paths::max_data_dir_chars`, Unit-Test). Die Grenze von `kb-hub` gilt auf allen Plattformen (Zeichen, unter Windows UTF-16-Einheiten). **Offen: Windows:** Unter Windows öffnet der Index (LanceDB) einen Datenordner von 183 Zeichen nicht („cannot create index table“, `IndexUnreadable`, CI-Lauf 51068036278, Versuch 4), weil die eigenen Dateipfade von LanceDB die Grenze der Win32-Pfade früher erreichen; die größte zulässige Länge ist dort kleiner und noch nicht ermittelt. Der Teil „größte Länge startet“ läuft deshalb nur außerhalb von Windows; die Meldung über der Grenze gilt überall. Die Datei `<Teil-Datei> sha256` ist 7 Zeichen länger als die Teil-Datei; `kb-hub` prüft sie nicht (Hinweis an D) |
| O41 (bestehender Workflow) | erfüllt | grün; Clippy für `app` mit (`--all-features`) und ohne Feature, Tests im echten Bau (`cargo test --workspace`) und mit Feature; +5,5 min Wandzeit (Abschnitt CI). Release-Workflow: wartet auf ADR |
| O42 | erfüllt (macOS) | siehe Prüfläufe |
| O43 | teilweise | `README.md` für den gebauten Teil; Installer, WebView2, Signatur, Smoke-Test, Handbuch-Hinweise: wartet auf ADR |
| O44 | dieser Bericht | |
| O45 | erfüllt | englische Bezeichner, deutsche Doku, keine Rechnerpfade im Repo |
| O46 | offen | Tor-2-Teil zum Installer wartet auf ADR |
| O51 | erfüllt | Der Aufruf `install_crypto_provider()` steht als Schritt (0) in `wiring::wire`, den der Start der App nutzt (`run` → `start` → `wire`), und nicht mehr in `run`. `tests/tls_provider.rs` startet über `wire` und baut danach `ClientConfig::builder()` ohne Anbieter. Gegenprobe: Aufruf in `wire` entfernt → rot („no default provider after the start: wire must install one“). `tests/tls_provider_missing.rs` zeigt weiter, dass ohne Anbieter eine Panik kommt |
| O52 | offen | Stufe 2; MCP nicht eingebunden (ADR 0248: Naht in Stufe 1). Die Naht ist der Lebenszyklus in `lib.rs` (Start nach `wire`, Ende in `shutdown`) |

## Entscheidungen im Bau

- H echt statt Platzhalter, weil auf `main` (Stand vor Briefing); I nach dem Merge ebenso.
- MCP (J ist auf `main`) nicht eingebunden: ADR 0248 und 0284 legen Kanal, Schalter und `set_mcp_enabled` in Stufe 2; die Schnittstelle der App bleibt unverändert (29 Befehle, 6 Ereignisse).
- Neuaufbau des Index nach `EmbeddingMismatch` schon jetzt (F-O5 nennt ihn Stufe 2), weil mit echtem H ein Abbruch des Starts F-O5 widerspräche. Der Hinweis kommt als nativer Dialog, ohne neues Ereignis.
- Beenden in `RunEvent::Exit` blockierend auf dem Hauptthread (kein Executor-Thread), höchstens 5 s; deckt Schließen, ⌘Q und unter Windows `WM_ENDSESSION` (tao ruft vor `exit(0)` das Ende der Schleife). Kein `prevent_exit`.
- Sprache des Startdialogs: Einstellungen, sonst `sys-locale` (neue Abhängigkeit, MIT OR Apache-2.0), nach F-O5 und F-O5-mac.
- `install_crypto_provider` nur noch in `wire`; der Bau mit `mock-backend` nutzt kein TLS.
- Startfehler des Speichers werden am Text von `kb-store` unterschieden (neuere, schreibgeschützte Datenbank, Ordner), weil `kb-core` dafür keine Arten hat (Antrag unten).
- Ein `MockAnswerer` kommt nie in den echten Bau; die Tests der echten Verdrahtung nutzen eigene Doubles ohne `kb-core/mock`.

## Kandidaten für Änderungsanträge

1. An A (`kb-parse`): erledigt mit ADR 0312 (vorgeschlagen) in dieser Nacharbeit.
2. An `kb-core`/G: eigene Arten oder Kennzeichen für „Datenbank aus neuerer Version“ und „schreibgeschützt“, statt der Erkennung am Text.
3. Aus F-O16 unverändert: Schließen an `Store` und `Index`; „nur kopieren“ an `ModelHub::provide`; Entladen im Vertrag von Embedder und Reranker, falls die Messung O48 zeigt, dass das Fallenlassen den Speicher nicht freigibt.

## Widersprüche und Abweichungen

- Briefing gegen `main`: H ist fertig (Briefing: „H hat noch nicht begonnen“); siehe Entscheidungen.
- `docs/todo.md` und F-O3 sprechen von rund 180 MB für die feste WebView2-Laufzeit; das Archiv der Fassung 159.0.4402.78 (x64, 2026-12-21) hat 437 MB (nur geladen, vor dem Richtungswechsel). Für ADR 0253 relevant, wenn Windows wieder dran ist.
- F-O7-mac legt `llama-server` nach `Contents/Resources/llama-server/`; seit Nacharbeit B12 sucht die App ihn dort (`paths::Programs::for_os`).
- F-O9-mac und Frage M9: Die App endet beim Schließen des letzten Fensters auch auf macOS (Standard von Tauri, kein `prevent_exit`), entspricht ADR 0310 (vorgeschlagen).
- F-O9-mac nimmt an, die Aufforderung zum Beenden komme als `RunEvent::ExitRequested`; tatsächlich kommt nur `RunEvent::Exit` (Nacharbeit B13).
- O53-mac (Menü): mit B13 gebaut (`menu.rs`).

## Nicht geprüft und warum

- Alles mit gebauter oder installierter App (Fenster-Zeiten, Einzelinstanz mit zwei Prozessen, Prozessliste nach dem Beenden, Startdialog und Ausgangscode, Messkriterien): auf dem Mac ohne Paketierung und Referenzgerät nicht sinnvoll; Paketierung wartet auf ADR.
- Echte Modelle (`RAGOXIDE_TEST_APP_MODELS_DIR`): nicht gesetzt, nicht genutzt.
- Windows: CI-Lauf ist der einzige Nachweis unter Windows.

## Teile für das Referenzgerät und Phase 2

O08 (Zeit), O15 (zwei Prozesse), O16 bis O18 mit echten Prozessen, O19, O20, O48, O38, O39 und alle [Referenzgerät]-Teile der Abnahme; O09 mit eingelesenen Dokumenten, O12-Test, O39.
