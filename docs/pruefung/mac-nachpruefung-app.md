# Prüfbericht Mac-Nachprüfung App (B18, ADR 0311): Paket O `app/`

## Erster Durchgang (2026-12-27)

- Datum: 2026-12-27
- Stand: Branch `mac-nachpruefung-app` = `main` d9dc21d. Zwischen d87ce6f (Bau des DMG der Checkliste) und d9dc21d ändert sich nur `docs/pruefung/mac-checkliste-inhaber.md`. Zwischen 50160c0 (letzter vollständig grüner CI-Lauf 52066796181) und d9dc21d ändert sich in `app/` und `.github/` nur `app/BERICHT.md`.
- Auftrag: Schritt B18 aus `docs/mac-release-plan.md` nach ADR 0311 für das App-Paket. Geprüft werden die Kriterien mit `-mac` aus `docs/abnahme-app.md` und die plattformneutralen Kriterien, soweit der Mac-Stand sie berührt.
- Grundlagen: `docs/abnahme-app.md`, ADR 0300 bis 0327. Vorhandene Belege, nicht neu erzeugt: `docs/pruefung/app.md` (B13, B12 Durchgänge 1 bis 6), `app-mcp.md`, `mac-smoke-b14.md`, `messung-b17-m6.md` mit `messung-b17-m6-pruefung{,-2,-3}.md`, `app-nap-b1.md`, `ingest-pause-16gb.md`, `mac-ci-hub.md`, `models-1.md`, `models-1-download.md`, `mac-nachpruefung-a.md`, `-b.md`, `-c.md`; dazu `app/BERICHT.md` und `app/README.md`.
- Gegenstand des Bundles: `target/macos-bundle/RagOxide_0.1.0_aarch64.dmg` im Haupt-Checkout. SHA-256 `ba44ab8be5b6c98904a556ee45eebbd94927ce4fd7fdfc02aa882c089dd421f8`, gleich `SHA256SUMS` und der Checkliste, 115.219.814 Byte. Eingehängt mit `hdiutil attach -readonly -nobrowse` unter einem eigenen Einhängepunkt. Die Kopie mit Quarantäne-Kennzeichen unter `~/ragoxide-mess/checkliste` und das vom Inhaber eingehängte DMG habe ich nicht angefasst.
- Umgebung: MacBook Pro M6, macOS 27.2.1, Rust 1.96.0. `TMPDIR=/tmp/b18o`, `CARGO_TARGET_DIR` = `target/` des Haupt-Checkouts (gleicher Commit). Parallel liefen andere Agenten, die Last lag bei Beginn bei 4,4 (1 min) und 17 (5 min).
- Einschränkung (Auftrag): Der Inhaber arbeitet gleichzeitig `docs/pruefung/mac-checkliste-inhaber.md` ab. Deshalb habe ich keine RagOxide gestartet, kein `ragoxide-mcp` gegen die echte App laufen lassen, nichts nach `/Applications` kopiert, nichts unter `~/Library/Application Support/dev.kerker.ragoxide` angefasst und keine Tart-VM gestartet. Bei Beginn gab es diesen Datenordner nicht (`ls ~/Library/Application\ Support | grep -i ragox` leer). Am Ende lief die App des Inhabers aus `/Applications` (Checkliste), nicht von mir. Was eine laufende App oder eine Person braucht, steht als MANUELL mit dem Punkt der Checkliste.
- Arbeitsweise: Der Prüfer hat nicht gebaut und nichts korrigiert. Im Worktree liegt nur dieser Bericht.

### Gesamturteil

**FAIL, nur formal (ein Doku-Befund, O23-mac).** Alle Kriterien zu Code, Bundle, Signatur, Lizenzen und Tests sind PASS, soweit sie ohne laufende App gehen. Die Dateiliste in `app/BERICHT.md` passt nicht zum DMG des Release-Kandidaten: Die Zeile `Contents/MacOS/ragoxide` stammt aus einem älteren Bau (vor App Nap und Pause). Der eigene Test dazu wird gegen diesen Bau rot. Behebung: `app-files.md` des Baus in den BERICHT übernehmen, sonst nichts.

Endgültig entscheiden lassen sich die Kriterien des Mac-Release erst mit dem Ergebnis der Checkliste: 17 Kriterien haben einen Teil MANUELL (Liste am Ende). O46-mac hängt an den Punkten 1 bis 3 der Checkliste und am Lauf des Release-Workflows.

| Bereich | Urteil |
|---|---|
| Bundle, DMG, Signatur, Architektur, Abhängigkeiten (F-O7-mac, F-O11-mac, O21/22/25/29/30-mac) | PASS (selbst am DMG geprüft) |
| Lizenzen (F-O12-mac, O33-mac) | PASS |
| Dateiliste (O23-mac) | **FAIL** (formal, Doku) |
| Lebenszyklus, Menü, Einzelinstanz (F-O9/10-mac, O15/16/17/18/53-mac) | PASS für den Teil ohne Person, Rest MANUELL (Punkte 6, 8, 9, 10, 13) |
| Messungen (O19/20/48-mac) | PASS (B17), Sichtwerte MANUELL (Punkte 3, 7, 8, 11) |
| Smoke-Test, Gatekeeper, Aktualisieren, Entfernen (F-O13-mac, O26/27/28/31/38-mac) | PASS für den Teil ohne Person (B14), Rest MANUELL (Punkte 1 bis 8, 14, 15) |
| Release-Workflow (O41-mac, Teil Release) | NICHT TESTBAR (nie gelaufen) |
| Plattformneutrale Kriterien, vom Mac-Stand berührt | PASS |

## Prüfbefehle

| Befehl | Ergebnis |
|---|---|
| `cargo fmt --all --check` | Exit 0 |
| `cargo build --locked -p kb-llm --bin kb-llm-fake-server -p kb-parse --bin kb-parse-worker` | Exit 0 |
| `cargo test --locked -p ragoxide-app --no-fail-fast` mit `RAGOXIDE_TEST_FAKE_LLAMA_SERVER`, `RAGOXIDE_TEST_PARSE_WORKER`, `TMPDIR=/tmp/b18o/` | 67 bestanden, 0 fehlgeschlagen: lib 15, `app_nap` 3, `bindings` 2, `bundle` 6 (ohne Bundle), `capabilities` 2, `ingest_pause` 13, `ingestion` 4, `lazy` 7, `menu` 2, `tls_provider` 1, `tls_provider_missing` 1, `version` 1, `wiring` 10 |
| dasselbe mit `--features mock-backend` | 108 bestanden, 0 fehlgeschlagen (dazu `backend` 25, `mcp` 13, `shutdown` 3) |
| `cargo clippy --locked -p ragoxide-app --all-targets -- -D warnings`, dasselbe mit `--features mock-backend` | je Exit 0 |
| `RUSTDOCFLAGS="-D warnings" cargo doc --locked -p ragoxide-app --no-deps` | Exit 0 |
| `cargo deny check` | advisories ok, bans ok, licenses ok, sources ok (bekannte Warnungen zu doppelten Versionen) |
| Vorher geprüft: Die Tests nutzen nicht den echten Datenordner | `app/tests` und `app/src` lesen `app_local_data_dir()` nur in `lib.rs:93` (App mit Fenster), die Tests bauen über `wiring` in `tempdir`. `kb_mcp::socket_path` (über `HOME`) nutzt nur `ragoxide-mcp`, die Tests nehmen `socket_path_in(dir)`. Den Datenordner `~/Library/Application Support/dev.kerker.ragoxide` gab es bei Beginn nicht, und die Tests haben ihn nicht angelegt. |
| `gh run list --branch main` | 52066796181 (50160c0): alle vier Jobs grün, auch „macOS rust and ui“. 52073976125 (1a68d4a): Windows, UI und `llama-server` grün, macOS lief noch. 52080831387 (d9dc21d): lief noch. Vorher rot: 52018552026 (3350ad7) Windows an `kb-hub` `a_cancel_ends_hashing_copying_and_downloading_of_1_gb_within_a_second` (`concurrency.rs:227`, Zeitgrenze, bekannte Familie); 52027555835 (2415c49) macOS-Job, Ursache im Log nicht eindeutig. Beide sind durch den grünen Lauf auf 50160c0 überholt. |
| `gh run list --workflow release-macos.yml` | keine Läufe. `gh release list`: nur `models-1`, kein Release der App. |

## Eigene Proben am DMG

Eingehängt unter `/tmp/b18o/mnt`, `ULFO` (UDIF, LZFSE). Inhalt: `RagOxide.app`, `Applications` → `/Applications`, `LICENSE.md` (`cmp` gleich `LICENSE.md` im Repo), `THIRD-PARTY-NOTICES.txt` (`cmp` gleich der Datei des Baus und der Datei in `Contents/Resources/`).

**Dateien der `.app` (O23-mac):** 10 Dateien, 307.364.731 Byte (`du -sk`: 300.176 KiB). Die eigene Liste ist mit `target/macos-bundle/app-files.sha256` des Baus gleich, 10 = 10.

| Datei | Byte | SHA-256 (DMG) | gegen `app/BERICHT.md` |
|---|---|---|---|
| `Contents/_CodeSignature/CodeResources` | 3866 | `21898f3a…dcd4c603` | gleich |
| `Contents/Info.plist` | 964 | `70591b7a…326df0d3` | gleich |
| `Contents/MacOS/kb-llm-watchdog` | 601296 | `fb880e60…f0413eee` | gleich |
| `Contents/MacOS/kb-parse-worker` | 44708656 | `78a4555e…4540197f` | gleich |
| `Contents/MacOS/ragoxide` | 239760800 | `fa7e37fc…31d492e4` | **anders**: BERICHT 239.710.048 Byte, `321d550a…22e08f6` |
| `Contents/MacOS/ragoxide-mcp` | 916992 | `bec7e3a8…75f9d0f2` | gleich |
| `Contents/Resources/icon.icns` | 16064 | `fb58a40c…0c50c5` | gleich |
| `Contents/Resources/llama-server/LICENSE` | 1078 | `94f29bbe…f1d010d` | gleich |
| `Contents/Resources/llama-server/llama-server` | 20236848 | `37f89f9a…2582dee` | gleich |
| `Contents/Resources/THIRD-PARTY-NOTICES.txt` | 1118167 | `6a2e5dd4…7a45bf9` | gleich |

Kein `.dSYM`, kein `kb-llm-fake-server`, keine Modelle, keine Test- oder Korpusdaten, kein weiteres Programm von llama.cpp.

**Signatur (O30-mac):** `codesign --verify --deep --strict --verbose=2`: „valid on disk“, „satisfies its Designated Requirement“, dabei `--validated` für `kb-llm-watchdog`, `kb-parse-worker` und `ragoxide-mcp`. `codesign -dv`: App bzw. `ragoxide`, Worker, Wächter und `ragoxide-mcp` mit `Signature=adhoc`, `flags=0x10002(adhoc,runtime)`, `TeamIdentifier=not set`. `llama-server` mit `Signature=adhoc`, `flags=0x20002(adhoc,linker-signed)`. `spctl -a -vv` und `spctl --assess --type execute`: `rejected` (erwartet, ad hoc und nicht notarisiert, ADR 0302).

**Architektur, Mindestversion, Abhängigkeiten (O21-mac, O25-mac, ADR 0308):** `lipo -archs` ergibt `arm64` für alle fünf Mach-O-Dateien. `minos` 14.0 für alle fünf (`LC_BUILD_VERSION`). `otool -L` zeigt nur `/System/Library/Frameworks/…` und `/usr/lib/…`: für `ragoxide` 19 Einträge (u. a. WebKit, AppKit, CoreML), für `kb-parse-worker` 7, für `llama-server` 8 (Metal, MetalKit, Accelerate), für Wächter und `ragoxide-mcp` nur `libiconv` und `libSystem`. Kein `LC_RPATH`, nichts unter `/opt/homebrew`, `/usr/local` oder `/Users`. Keine Bibliothek von ONNX Runtime (statisch gelinkt, `strings` findet die eingebettete Runtime).

**Info.plist (O29-mac):** `CFBundleShortVersionString` = `CFBundleVersion` = `0.1.0`, `LSMinimumSystemVersion` `14.0`, `CFBundleIdentifier` `dev.kerker.ragoxide`. `version = "0.1.0"` im Workspace-`Cargo.toml`, `"version": "0.1.0"` und `minimumSystemVersion` `14.0` in `app/tauri.conf.json`, Name des DMG `RagOxide_0.1.0_aarch64.dmg`.

**Kein Mock im Bau (O02):** `grep -c -a -F` in `ragoxide` und `ragoxide-mcp` ergibt je 0 für „mindestens einmal jährlich“ und „Jedes Gerät wird mindestens“ (`app/src/mock.rs`), „Wie oft wird ein Gerät“ und „StartingModel at position“ (`kb-core/src/mock/`). `cargo tree -p ragoxide-app -p kb-parse -p kb-mcp -e normal,features -i kb-core --target aarch64-apple-darwin` ohne `feature "mock"`. `cargo tree -p ragoxide-app -e normal -i docling-pdf`: „did not match any packages“. `nm ragoxide | grep -ci docling`: 0.

**Hinweisdatei gegen die Crates (O33-mac):** Liste `cargo tree -e normal --target aarch64-apple-darwin` für `ragoxide-app`, `kb-parse` (mit Standard-Features wie der Worker), `kb-llm` und `kb-mcp`: 699 Pakete. Ohne die eigenen Crates fehlen in der Hinweisdatei nur `hashbrown 0.12.3` und `indexmap 1.9.3`. Beide kommen allein über das Proc-Macro `tauri-macros` und werden nicht ausgeliefert, wie in B12. Stichproben (Treffer): `ragoxide-mcp` 1, `objc2-foundation` 2, `block2` 2 (neu mit B1), `httplib` 1, `Maratyszcza` 1, `Hoehrmann` 3, `Independent JPEG Group` 2, `Literata` 2, `OFL` 3, `pdfjs-dist`, `utif2`, `pako` je 1, `ONNX Runtime` 1. `WebView2` und `Visual C++`: 0, wie F-O12-mac verlangt.

**Bundletest am DMG:** `HOME=/tmp/b18o/home` (damit `ragoxide-mcp` nicht den Socket des echten Kontos sucht), `RAGOXIDE_TEST_APP_BUNDLE=/tmp/b18o/mnt/RagOxide.app`, `RAGOXIDE_TEST_APP_FILES=target/macos-bundle/app-files.sha256`, `cargo test -p ragoxide-app --test bundle`: 5 bestanden, 1 fehlgeschlagen. Bestanden: `the_programs_of_a_built_app_run_from_the_bundle` (Worker aus `Contents/MacOS` wandelt Markdown, Wächter startet `llama-server --version` mit „build 12359“, `ragoxide-mcp` beantwortet `initialize` selbst, Code 0), `the_app_is_signed_ad_hoc_for_macos_14` und die drei Konfigurationstests. **Rot:** `the_file_list_in_the_report_names_every_program_and_matches_the_build`, „file list of app/BERICHT.md against the build“, `bundle.rs:292` (siehe O23-mac). Ohne `RAGOXIDE_TEST_APP_FILES` ist derselbe Test grün. Danach liefen kein `ragoxide-mcp`, Worker, Wächter oder `llama-server` von mir, `/tmp/b18o/home` blieb leer.

## Kriterien

### Festlegungen `-mac`

| Kriterium | Urteil | Beleg |
|---|---|---|
| F-O5-mac | PASS (Code, Protokoll); Dialog NICHT TESTBAR | Sprache aus den Einstellungen, sonst aus `sys-locale` (B13, zweiter Durchgang von `app.md`). Probe P04 in B13 mit gebauter App: `start failed: DataFolderTooLong`, keine Datenbank, kein Index. Den Dialog im Wortlaut, seine Sprache und den Ausgangscode 18 hat die Checkliste bewusst ausgelassen („Bewusst nicht aufgenommen“: braucht ein manipuliertes HOME). Er ist deshalb weder MANUELL noch geprüft. |
| F-O6-mac | PASS; Reste nach dem Entfernen MANUELL (Punkt 15) | B13: alles unter `~/Library/Application Support/dev.kerker.ragoxide`, `work/` neben `models/`, `.app` unverändert. Orte der WKWebView genannt (`~/Library/WebKit/…`, `~/Library/Caches/…`, `DARWIN_USER_CACHE_DIR`, `DARWIN_USER_TEMP_DIR`). Im README stehen sie unter „Pfade“ und im Handbuch unter „Entfernen“. |
| F-O7-mac | PASS | Selbst am DMG: `llama-server` und `LICENSE` in `Contents/Resources/llama-server/`, sonst nichts. `kb-parse-worker`, `kb-llm-watchdog` und `ragoxide-mcp` in `Contents/MacOS/`. Alles arm64, nur System-Bibliotheken. `llama-server` ist bytegleich mit dem eigenen Bau aus B12/6 (`37f89f9a…`, ADR 0315). Im Bundletest meldet `llama-server --version` über den Wächter „build 12359“, wie `models.toml`. |
| F-O9-mac | PASS (Quelltext, Tests); Wege mit Person MANUELL (Punkte 8, 13) | B13: Alle Wege enden in `RunEvent::Exit` → `shutdown`. Test `the_end_waits_on_the_runtime_from_a_thread_outside_it` ist im eigenen Lauf grün. Gebaute App 9× über die Quit-Aufforderung beendet, je `shutdown done`. Hinweis H3 zum Wortlaut der Abnahme. |
| F-O10-mac | PASS (Mechanismus der Pakete); Wirkung in der gebauten App teils MANUELL (Punkt 8), teils NICHT TESTBAR | A06-mac (`mac-nachpruefung-a.md`) und F30-mac (`mac-nachpruefung-b.md`) sind PASS: Worker und Server enden nach `kill -9` in 21 bis 36 ms. Der Wächter liegt im Bundle (selbst geprüft), die App setzt ihn in `generator_config`. Nach ⌘Q prüft Punkt 8 mit `pgrep`, dass keine Kindprozesse bleiben. `kill -9` der App mit laufendem Server und Worker ist nicht in der Checkliste und in B18 nicht erlaubt (H5). |
| F-O11-mac | PASS (Konfiguration); Lauf des Workflows NICHT TESTBAR | `release-macos.yml`: Auslöser nur Tag `v*` und `workflow_dispatch`, Entwurf nur bei Tag, Hinweise zum Release aus dem Abschnitt „Installation unter macOS“ des README mit Prüfung auf „Dennoch öffnen“ (H21 a aus B12 erledigt). `tauri.conf.json`: Ziel `app`, `signingIdentity` `-`, `minimumSystemVersion` 14.0. Version 0.1.0 in `Info.plist`. Der Workflow ist nie gelaufen (`gh run list` leer). |
| F-O12-mac | PASS | Hinweisdatei in `Contents/Resources/` und im DMG, beide gleich der Datei des Baus. `LICENSE.md` im DMG. Inhalt wie B12/6 (PASS), dazu `ragoxide-mcp` und die Crates von B1. Keine Bedingungen für WebView2 oder Visual-C++-Laufzeit (0 Treffer). |
| F-O13-mac | PASS (B14); Probe von Gatekeeper mit Person MANUELL (Punkt 2) | B14, zweiter Durchgang PASS: frischer Klon je Lauf, Netz abschaltbar und geprüft, Nachweise außerhalb des Repos, keine Pfade des Rechners. In der Checkliste ist das Quarantäne-Kennzeichen nachgestellt, nicht per Browser aus dem CI-Artefakt geladen (Vorbemerkung 1 der Checkliste). Ein CI-Artefakt gibt es nicht, weil der Release-Workflow nie lief. |

### Kriterien `-mac`

| Kriterium | Urteil | Beleg |
|---|---|---|
| O11-mac | PASS für den geprüften Teil; Rest MANUELL (Punkt 15) | B13: Nach drei Läufen liegt Neues nur im Datenordner, `$TMPDIR` ist leer, die `.app` ist unverändert. B12/6: Start aus dem DMG, danach SHA-256 aller Dateien gleich und `TMPDIR` leer. `codesign --verify --deep --strict` am DMG jetzt gültig (oben). Nicht geprüft für diesen Bau nach einem Lauf in `/Applications`; [Stufe 2] nach Einlesen und Frage: Punkt 15 zählt die Reste nach der Checkliste. |
| O12-mac | PASS (`otool`); `vmmap` dieses Baus NICHT TESTBAR; Test mit PDF NICHT TESTBAR | `otool -L` ohne Bibliothek von ONNX Runtime (oben). `vmmap` einer laufenden App aus dem DMG ist in B12 (erster und sechster Durchgang) belegt, an diesem Bau nicht wiederholt (kein Start erlaubt). docling nicht in der App (oben). Einen Test „Suche und PDF in beiden Reihenfolgen“ gibt es nicht. Der Parser läuft in einem eigenen Prozess (ADR 0312), das Risiko einer zweiten ONNX-Umgebung ist damit weg. Praktisch laufen Einlesen und Suche in B17 und in den Punkten 5 und 7 der Checkliste. |
| O15-mac | PASS für Prozesse; „Fenster nach vorn“ MANUELL (Punkt 10) | B13: `open -n`, `open` und Aufruf der Programmdatei ergeben je einen Prozess, Code 0. Der Code ruft `unminimize`, `show` und `set_focus`. |
| O16-mac | PASS für den geprüften Teil; MANUELL (Punkte 8, 13); Download fortsetzen NICHT TESTBAR | B13: Beenden über die Aufforderung von macOS in unter 150 ms, kein Prozess bleibt. `tests/shutdown.rs` (Antwort und Abgleich laufen) ist im eigenen Lauf grün. ⌘Q während einer Antwort (Punkt 8), Menü, Dock, letztes Fenster und ⌘W (Punkt 13) brauchen eine Person. Ob ein Download nach dem Beenden fortsetzt, prüft die Checkliste nur, wenn eine Stufe im Offline-Paket fehlt. Das Paket enthält alle drei Stufen, die Probe entfällt also. Auf Ebene von `kb-hub` belegen das D-Tests (Gruppe A/B). |
| O17-mac | PASS für den geprüften Teil; echtes Abmelden MANUELL (Punkt 13.4) | B13: Die Quit-Aufforderung ist gleichwertig mit dem, was `loginwindow` schickt. Danach Start ohne Rollback-Meldung, kein Prozess bleibt. `NSSupportsSuddenTermination` fehlt in der `Info.plist` (selbst gesehen), macOS fragt die App also. |
| O18-mac | PASS für den App-Teil; Ende von Server und Worker in der App NICHT TESTBAR | B13 P05: 10× `kill -9` und Neustart, 11× `ready`, kein Startfehler. Das Ende der Kindprozesse ist auf Paketebene PASS (F-O10-mac). Ein Lauf mit Modellen über `app/scripts/check-lifecycle-macos.sh` fehlt. Die Checkliste lässt ihn bewusst aus, B18 durfte keine App starten (H5). |
| O53-mac | PASS für Aufbau und Texte; Wirkung MANUELL (Punkte 6, 9) | `tests/menu.rs` im eigenen Lauf grün (Aufbau, Texte aus `i18n.json` in beiden Sprachen). Die Einträge sind `PredefinedMenuItem` (B13). |
| O19-mac | PASS (Messkriterium, B17); Sichtwerte MANUELL (Punkte 3, 8, 11) | B17, dritter Prüfdurchgang PASS: App + WebKit (a) 253 MB, (b) 274 MB, (c) 2.236 MB, (d) 2.269 MB (+ `llama-server` 308 MB), (e) 769 MB, (f) 874 MB. Das liegt 374 MB über 500 MB, Ursache Allokator, vom Inhaber hingenommen (ADR 0325). Metal von `llama-server` nach F38-mac. H6 zum einmal ausgebliebenen Entladen. |
| O20-mac | PASS (B17) | Fenster warm 242 ms (leer) bzw. 264 ms (1.019 Dokumente), bereit 395 bzw. 571 ms, Beenden 160 bzw. 132 ms, erstes Laden 0,4 bis 0,7 s, erneutes Laden 0,65 s. Größen dieses Baus selbst gemessen: `.app` 307.364.731 Byte, `ragoxide` 239.760.800, `kb-parse-worker` 44.708.656, `kb-llm-watchdog` 601.296, `ragoxide-mcp` 916.992, Ordner `llama-server/` 20.237.926 Byte. Gegen den Bau von B17 ist nur `ragoxide` um 50.112 Byte größer (App Nap, Pause). |
| O48-mac | PASS (B17, `app-nap-b1.md`); Suche über die Oberfläche MANUELL (Punkte 7, 11) | (1) Speicher nach dem Entladen 583 bis 838 MB statt 193 MB, ADR 0325. (2) Ohne Drosselung: warm 1,47 s, erste Suche nach dem Entladen 2,12 s (je Median aus zehn), Anteil des Ladens 0,65 s, Abstand zu 10 s genannt (ADR 0245). B17 hat nur über MCP gemessen. Punkt 11 prüft dasselbe über die Oberfläche (Befund B1). |
| O21-mac | PASS für Format; Installation mit Person MANUELL (Punkte 1 bis 3); Standardbenutzer NICHT TESTBAR | Selbst am DMG: App, Verweis `Applications` → `/Applications`, `lipo -archs` `arm64` für alle fünf Programme. B14: Start als Benutzer, nicht als root. Einen Standardbenutzer ohne Admin-Rechte hat die Checkliste bewusst ausgelassen (neues Konto nötig). |
| O22-mac | PASS (Messkriterium) | DMG 115.219.814 Byte (115,2 MB) liegt unter 150 MB. Das Ziel gilt nach ADR 0316 für das DMG. Entpackte `.app` 307,4 MB: Programme 286,0 MB (`ragoxide` 239,8, `kb-parse-worker` 44,7, `ragoxide-mcp` 0,9, `kb-llm-watchdog` 0,6), `llama-server/` 20,2 MB, Ressourcen und Signatur 1,1 MB (Hinweisdatei 1,12 MB, Icon, `Info.plist`, `CodeResources`). |
| O23-mac | **FAIL** (formal, Doku) | Inhalt erfüllt (Tabelle oben). Aber die Liste im Bericht beschreibt nicht diesen Bau. Reproduktion: `grep -n 'Contents/MacOS/ragoxide |' app/BERICHT.md` → `239710048`, `321d550a…`. Das DMG hat `239760800`, `fa7e37fc…`. Der eigene Test schützt genau das: Mit `RAGOXIDE_TEST_APP_FILES=target/macos-bundle/app-files.sha256` ist `the_file_list_in_the_report_names_every_program_and_matches_the_build` rot (`bundle.rs:292`, „file list of app/BERICHT.md against the build“). Die Größe weicht ab, es ist also anderer Code (B1 App Nap, ADR 0326), nicht nur eine neue Signatur. Die Kopfzeile nennt noch „DMG `5dc961d2…f1bb7`“ statt `ba44ab8b…`. Behebung: `target/macos-bundle/app-files.md` des Release-Baus in den Abschnitt übernehmen. |
| O25-mac | PASS; Start auf macOS 14 NICHT TESTBAR | `otool -L`/`-l` aller fünf Programme selbst gelesen (oben). Start in der VM: B14 auf macOS 26.6.2 mit DMG `a04771b9…`, PASS. An diesem DMG ist das nicht wiederholt (keine VM erlaubt). Die Programme im Bundle starten im eigenen Test `the_programs_of_a_built_app_run_from_the_bundle` (siehe oben). macOS 14: kein Gerät, die Checkliste lässt es aus. |
| O26-mac | PASS für den Teil ohne Person (B14); Verhalten bei laufender App und echte Daten MANUELL (Punkt 14) | B14: 0.1.0 → 0.1.1, Daten (Modelle, Tabellen, Index) erhalten. Chats und Bibliothek hatten dort 0 Zeilen. |
| O27-mac | PASS für den Teil ohne Person (B14); Dialog und Code 13 NICHT TESTBAR; Index [Stufe 2] NICHT TESTBAR | B14: `start failed: DatabaseNewer`, Datenordner bitgleich. Den Dialog hat die Checkliste bewusst ausgelassen. Eine Fassung mit neuerem Indexformat gibt es nicht. |
| O28-mac | PASS (B14, README); Finder und Reste MANUELL (Punkt 15) | B14: App im Papierkorb, kein Prozess, Daten bleiben. `app/README.md`, „Entfernen“: Datenordner, WebKit und Caches. |
| O29-mac | PASS | Selbst geprüft (oben). `tests/version.rs` im eigenen Lauf grün. |
| O30-mac | PASS | Selbst geprüft (oben). Kein Geheimnis im Repo (Workflow nur `github.token`). Root-README und Handbuch: nicht notarisiert, ADR 0302. |
| O31-mac | MANUELL (Punkt 2, Vermerk) | Ohne Person: `spctl` `rejected` (oben). B14: Quarantäne geht auf die App über, `syspolicy_check` „Adhoc Signed App“, erster Start gehalten. Wortlaut, „Dennoch öffnen“, Fassung von macOS und Start ohne Rückfrage danach: Punkte 2 und 3. O31-mac verlangt den Download per Browser aus dem CI-Artefakt. In der Checkliste ist das Kennzeichen nachgestellt, und ein CI-Artefakt gibt es nicht. Der Prüfer der Checkliste muss das vermerken. Ob das genügt, entscheidet der Inhaber. |
| O33-mac | PASS | Abgleich der Crates oben (699, nur zwei Proc-Macro-Crates fehlen). Teile von `llama-server`, npm, pdf.js und Literata wie B12/6, Hinweisdatei gleich dem BERICHT (`6a2e5dd4…`). `LICENSE.md` im DMG. |
| O35-mac | PASS für Start, Leerlauf und Beenden (B14); Einrichtung, Download, Einlesen und Frage NICHT TESTBAR | B14: Mitschnitt ohne Sockets der App und der WKWebView, Gegenprobe rot. Die Einrichtung mit Bedienung, der Download (seit `models-1` grundsätzlich möglich) und [Stufe 2] Einlesen und Frage im Mitschnitt hat niemand geprüft. Die Checkliste lässt das bewusst aus (Lauf von `smoke-macos.sh` mit Person in der VM). |
| O38-mac | PASS für den Teil ohne Person (B14); MANUELL (Punkte 1 bis 8, 15); Benutzer mit Umlaut NICHT TESTBAR | B14: Installation, Start, Beenden und wieder öffnen, Papierkorb. Das Fenster mit der Einrichtung, Bibliothek, Einstellungen, Offline-Paket über die Einrichtung, Einlesen, Frage, Zitat und Neustart mit erhaltenem Chat sind Punkte 1 bis 8. Den Benutzer mit Umlaut und Leerzeichen lässt die Checkliste bewusst aus. |
| O41-mac | PASS für die CI; Release-Workflow NICHT TESTBAR | „macOS rust and ui“ auf `macos-latest` grün in 52066796181 (50160c0). Die Läufe auf 1a68d4a und d9dc21d liefen beim Abschluss noch. Der Release-Workflow lief nie. Ihn auszulösen legt Artefakte und bei einem Tag einen Entwurf an, das gehört zum Inhaber. |
| O43-mac | PASS für Inhalt; Richtigkeit der Wege MANUELL (Punkte 2, 14, 15) | `app/README.md`: Pfade, Laufzeiten im Bundle, Beenden je Weg, Ende der Kindprozesse (Wächter, ADR 0303), Bau des DMG und Signatur, Lizenzhinweise, Smoke-Test, Handbuch (Hineinziehen, Gatekeeper für macOS 14 und ab 15, Aktualisieren, Entfernen samt WebKit und Caches, FileVault, 16 GB, Tastatur). Root-README mit demselben Gatekeeper-Abschnitt. Der Release-Workflow schneidet die Hinweise daraus. Ob der Weg auf macOS 27 stimmt: Punkt 2. Hinweis H2 (veralteter Abschnitt „Offen“). |
| O46-mac | offen: erst mit der Checkliste und dem Release-Workflow | `cargo test`/`clippy` auf macOS grün (eigener Lauf, CI). O30-mac PASS. O21-mac und O38-mac vor „Grundausstattung“ ohne Person PASS (B14), mit Person Punkte 1 bis 3. O31-mac Punkt 2. Dazu der Teil „Release“ von O41-mac (nie gelaufen) und der Befund O23-mac. MSI, WebView2 und Visual-C++: ZURÜCKGESTELLT (Windows, ADR 0300). |

### Plattformneutrale Kriterien, vom Mac-Stand berührt

| Kriterium | Urteil | Beleg |
|---|---|---|
| O02 | PASS | Siehe „Kein Mock im Bau“. Mit `mock-backend` alle Tests grün (eigener Lauf). |
| O03 | PASS | Neu seit B12: `objc2-foundation =0.3.2` und `block2 =0.6.2`, nur für macOS (B1), fest in `app/Cargo.toml`, mit Zweck und Lizenz (MIT) in README und BERICHT. `cargo deny check` grün, `deny.toml` unverändert. |
| O04 | PASS | `grep -i -E 'gemma|qwen|\.gguf|b12359|[0-9a-f]{64}'` in `app/src`, Bauskripten, Smoke-Skripten und Workflows: nur zwei Kommentare mit `b12359` (`build-llama-server.sh:2`, `notices.mjs:156`), keine Konstanten. Das Skript liest den Commit aus `models.toml` (Test `the_llama_server_build_follows_models_toml` grün). |
| O05 | PASS | Kein `unsafe` in `app/src` (`grep -rn '\bunsafe\b'` leer, auch nicht in `activity.rs`, ADR 0207 laut `app-nap-b1.md`). Test `the_wiring_runs_beside_other_work_on_one_thread` grün. |
| O07, O14 | PASS | Stufe 2: Keine Platzhalter mehr (`grep 'Pending(Ingestor|Answerer)|not wired yet' app/src` leer), `RagAnswerer` und `FileIngestor` verdrahtet (in `AwakeAnswerer`/`AwakeIngestor`, ADR 0324, und `PausingAnswerer`, ADR 0326). `tests/wiring.rs` grün. |
| O36 | PASS | `tests/capabilities.rs` grün. |
| O42 | PASS (App lokal, Workspace über die CI) | Eigener Lauf: `fmt`, `clippy -p ragoxide-app` mit und ohne `mock-backend`, Tests, `cargo doc` (siehe Prüfbefehle). `cargo test --workspace` und `pnpm` nicht lokal wiederholt. Belege: CI 52066796181 (alle Jobs) und `mac-nachpruefung-c.md` für die Oberfläche. |
| O44 | PASS | `app/BERICHT.md` hat Abschnitte zu B1 (App Nap), zur Pause nach ADR 0326, zu B17, Stufe 2 MCP und B14, mit Tests und Gegenproben. Rest der Liste: H2. |
| O45 | PASS | Keine Pfade des Rechners (`grep /Users/` trifft nur die Beschreibung einer Prüfung in `BERICHT.md:431`), keine Hinweise auf KI-Werkzeuge (Treffer „openai“ nur in Zitaten von Quellstellen in llama.cpp und im Tap von Tart, ADR 0321), keine BOM, kein CRLF in `app/`, `.github/`, `README.md`. |
| O47, F-O19 | PASS | `tests/lazy.rs` und `tests/app_nap.rs` grün (eigener Lauf). Entladen in B17 und `app-nap-b1.md` gemessen. H6. |
| O51 | PASS | `tests/tls_provider.rs` und `tests/tls_provider_missing.rs` grün. |
| O52, F-O22 | PASS (`app-mcp.md`, zweiter Durchgang); Vorprobe mit Client MANUELL (Punkt 12) | `tests/mcp.rs` grün (eigener Lauf). Punkt 12 schaltet über `mcp.json` und prüft Rechte, Werkzeuge und `unavailable` nach dem Ausschalten. |
| ADR 0324, 0326 | PASS (`app-nap-b1.md`, `ingest-pause-16gb.md`) | `tests/app_nap.rs` und `tests/ingest_pause.rs` grün. |
| ADR 0327 | nicht umgesetzt (kein Befund) | `follow_model` und `resident_level` gibt es auf `main` nicht. Laut ADR gilt bis zur Umsetzung ADR 0326. Das DMG der Checkliste enthält also nur die Pause während der Antwort (H4). |

## Hinweise (keine Blocker)

- **H1 (O23-mac, Wiederholung):** Die Liste im BERICHT veraltet mit jedem Bau, weil `ragoxide` nicht bytegleich baut (H28 aus B12). Für das Release reicht es, die Liste des Release-DMG einzutragen, aber dann genau dieses. Sonst verweist der BERICHT besser nur auf `app-files.sha256` im Artefakt. Das müsste die Abnahme zulassen.
- **H2 (`app/README.md`, Abschnitt „Offen“, Z. 150-152):** „Wartet auf das ADR zur macOS-Paketierung … Installer bzw. DMG, …, Smoke-Test“ ist überholt. DMG, Release-Workflow, Lizenzhinweise und Smoke-Test gibt es (ADR 0302, B12, B14).
- **H3 (Abnahme F-O9-mac):** Der Text sagt weiter „kommt sie in Tauri als `RunEvent::ExitRequested` an“. Nach B13 (H18 in `app.md`) kommt sie als `RunEvent::Exit` ohne `ExitRequested`. Das README beschreibt es richtig, die Abnahme ist nicht nachgezogen.
- **H4 (ADR 0327):** angenommen, aber nicht auf `main` (in Arbeit). Vor dem Release entscheiden, ob es hinein soll. Sonst steht die Überlagerung von Modell „Gründlich“ und Parser auf 16-GB-Geräten bis 5 min nach einer Antwort im DMG.
- **H5 (O18-mac mit Modellen):** Niemand hat geprüft, dass Server und Worker nach `kill -9` der gebauten App enden. Belegt ist das nur auf Paketebene (A06-mac, F30-mac), und der Wächter liegt im Bundle. Ein Lauf von `app/scripts/check-lifecycle-macos.sh` mit Modellen nach der Checkliste würde das schließen. Er braucht keine Person, aber eine App, und das war in B18 nicht erlaubt.
- **H6 (aus B17/3, H7):** Das Entladen blieb in einer von vier Leerlaufphasen nach 330 s aus. Das ist nicht reproduziert. Punkt 11 der Checkliste zeigt es gegebenenfalls (Speicher bleibt hoch).
- **H7 (`messung-b17-m6-pruefung-3.md`):** Im Abschnitt „Hinweise“ steht nach H1 ein Rest „ERGEBNIS_“, gefolgt von einer Kopie von Abschnitt 4. Ein redaktioneller Fehler, ohne Folge für die Urteile.
- **H8 (CI):** Zwei rote Läufe auf `main` am 2026-12-26 (Zeitgrenze in `kb-hub` unter Windows, macOS-Job auf 2415c49). Beide sind durch 50160c0 überholt. Die Läufe auf 1a68d4a und d9dc21d liefen beim Abschluss noch. Vor dem Release-Tag sollte ein grüner Lauf auf dem Release-Commit stehen.

## Erst mit dem Ergebnis der Checkliste zu entscheiden

| Kriterium | Punkt der Checkliste | Was offen ist |
|---|---|---|
| O21-mac | 1, 2, 3 | Hineinziehen im Finder ohne Admin-Kennwort, Start nach Gatekeeper, normaler Benutzer |
| O31-mac | 2, 3 | Wortlaut der Warnung, „Dennoch öffnen“, `spctl`/`xattr` an der installierten App, zweiter Start ohne Rückfrage; Vermerk zum nachgestellten Kennzeichen |
| O43-mac | 2, 14, 15 | Weg im README stimmt auf macOS 27, Handbuch „Aktualisieren“ und „Entfernen“ |
| O38-mac | 1 bis 8, 15 | Fotos, Einrichtung, Offline-Paket über die Einrichtung, Bibliothek, Einstellungen, Einlesen, Frage, Zitat, Neustart, Papierkorb |
| O46-mac | 1, 2, 3 (dazu Release-Workflow, O23-mac) | Abnahme der Paketierung |
| O19-mac | 3, 8, 11 | Sichtwerte (a), (c), (f) in der Aktivitätsanzeige |
| O48-mac | 7, 11 | T2 warm, T3/T4 nach dem Entladen über die Oberfläche (Befund B1) |
| F-O19 / H6 | 11 | Speicher nach 6 min deutlich unter dem geladenen Wert |
| O16-mac | 8, 13 | ⌘Q mit laufender Antwort, Menü, Dock, letztes Fenster, ⌘W, je höchstens 5 s, `pgrep` leer |
| F-O9-mac | 8, 13 | dito, Protokoll `shutdown done` bzw. `exit requested, code None` |
| F-O10-mac | 8 | kein `llama-server`, `kb-parse-worker`, `kb-llm-watchdog` nach ⌘Q |
| O17-mac | 13.4 | echtes Abmelden ohne Hinweis „hat das Abmelden verhindert“, danach Start ohne Rollback |
| O53-mac | 6, 9 | Menütexte deutsch und englisch, Wirkung von ⌘C, ⌘V, ⌘X, ⌘A, ⌘Z |
| O15-mac | 10 | Fenster nach vorn, auch aus dem Dock, genau ein Prozess |
| O26-mac | 14 | Dialog des Finders bei laufender App im Wortlaut, Daten mit echten Chats und Bibliothek |
| O28-mac, O11-mac, F-O6-mac | 15 | Papierkorb, Daten bleiben, Reste nach dem Löschen laut Handbuch, Socket der Einzelinstanz |
| O52 (Vorprobe) | 12 | Kanal über `mcp.json`, Rechte, vier Werkzeuge, `unavailable` nach dem Ausschalten |

Weicht ein Punkt ab, wird das betreffende Kriterium FAIL mit dem Wortlaut der Checkliste als Reproduktion.

## Nicht geprüft

- **Alles mit laufender App** (nach Auftrag): kein Start, kein `vmmap` und `footprint` an diesem Bau, kein `check-lifecycle-macos.sh`, kein `ragoxide-mcp` gegen eine App. Das Programm `ragoxide-mcp` lief nur im Bundletest mit eigenem `HOME` (nur `initialize`, ohne App).
- **Tart-VM** (nach Auftrag): Start von diesem DMG in der leeren Umgebung (O25-mac, O38-mac) nicht wiederholt, Beleg ist B14 mit einem älteren DMG.
- **Von der Checkliste bewusst ausgelassen und damit offen:** F-O5-mac (Dialog), O27-mac (Dialog, Code 13, Index), O21-mac (Standardbenutzer), O38-mac (Benutzer mit Umlaut), O25-mac/O38-mac auf macOS 14, O35-mac (Einrichtung, Download, Einlesen und Frage im Mitschnitt), O18-mac (`kill -9` mit Server und Worker), O16-mac (Download setzt fort).
- **Release-Workflow** (O41-mac, F-O11-mac): nie gelaufen, nicht ausgelöst.
- **`cargo test --workspace` und `pnpm`** lokal nicht wiederholt (Belege: CI 52066796181, `mac-nachpruefung-a/b/c.md`).
- **Windows-Teile:** ZURÜCKGESTELLT (Windows, ADR 0300), nach der Liste am Anfang der Abnahme (F-O17, F-O18, F-O20, O24, F-O16 (4), O37, O49, O50) und alle Grundfassungen der hier geprüften `-mac`-Kriterien.

## Aufgeräumt

DMG ausgehängt (`hdiutil detach` des eigenen Einhängepunkts `/tmp/b18o/mnt`), `/Volumes/RagOxide 0.1.0` des Inhabers nicht angefasst. Kein eigener Prozess läuft mehr (`pgrep` auf `ragoxide`, `ragoxide-mcp`, `kb-parse-worker`, `kb-llm-watchdog`, `llama-server` ohne eigene Treffer; am Ende lief nur `/Applications/RagOxide.app` des Inhabers für die Checkliste, die Cargo-Prozesse gehören dem Worktree `pause2`). `/tmp/b18o` gelöscht. Die Testläufe haben Artefakte nach `target/debug` des Haupt-Checkouts geschrieben (gleicher Commit, ignoriert). Im Worktree liegt nur dieser Bericht.

## Zweiter Durchgang (2026-12-27)

- Stand: Branch `mac-nachpruefung-app` mit `origin/main` c686ded zusammengeführt (fb98419). Seit dem ersten Durchgang auf `main`: ADR 0327 (Pause bis zum Entladen), ADR 0328 (Fortschritt beim Einlesen, kb-core Fassung 15, neuer Befehl `get_ingest_progress`), ADR 0329 (App-Icon), Dateiliste in `app/BERICHT.md` übernommen (c686ded). `Cargo.lock` und `deny.toml` unverändert.
- Gegenstand: `target/macos-bundle/RagOxide_0.1.0_aarch64.dmg` im Haupt-Checkout, gebaut aus `main` acd44bf (Commit 13:43, Bau 13:44). SHA-256 `bfb35f839f826b186be1f24cbc07cfd25378658d809e17e2892a78b0c0dd65f8`, gleich `SHA256SUMS`, 115.617.197 Byte, `ULFO` (UDIF, LZFSE). Eingehängt mit `hdiutil attach -readonly -nobrowse` unter `/tmp/b18o2/mnt`, danach ausgehängt.
- Umgebung wie im ersten Durchgang, `TMPDIR=/tmp/b18o2`, `CARGO_TARGET_DIR` = `target/` des Haupt-Checkouts. Keine RagOxide gestartet, nichts in `/Applications` oder im Datenordner angefasst, `/Volumes/RagOxide 0.1.0` des Inhabers nicht ausgehängt. Den Datenordner gibt es inzwischen (angelegt 09:36 durch die Checkliste des Inhabers, vor diesem Durchgang).

### Gesamturteil zweiter Durchgang

**O23-mac jetzt PASS. Alle `-mac`-Kriterien ohne Regression, Urteile wie im ersten Durchgang. Neu FAIL: O03 (`cargo deny check`, advisories), Ursache von außen (RUSTSEC-2026-0724 vom 2026-12-26 in `zbus` 5.19.0), nicht durch die Änderungen.** `zbus` hängt nur für Linux an `tauri-plugin-opener` und `tauri-plugin-single-instance` und ist nicht im DMG. Am Mac-Bundle ändert das nichts, aber das Kriterium verlangt `cargo deny check` grün, und der Job „fmt, clippy, test, deny“ der CI wird damit rot. Gesamturteil deshalb **FAIL, nur wegen O03**. Die MANUELL-Punkte bleiben an die Checkliste gebunden (Tabelle „Erst mit dem Ergebnis der Checkliste zu entscheiden“ oben unverändert).

| Bereich | Urteil |
|---|---|
| Dateiliste (O23-mac) | **PASS** (vorher FAIL) |
| Bundle, DMG, Signatur, Architektur, Abhängigkeiten (F-O7-mac, F-O11-mac, O21/22/25/29/30-mac) | PASS, keine Regression |
| Lizenzen (F-O12-mac, O33-mac) | PASS, keine Regression |
| Übrige `-mac`-Kriterien (Lebenszyklus, Messungen, Smoke-Test, Release-Workflow) | wie im ersten Durchgang |
| O03 | **FAIL** (neu, von außen) |
| Übrige plattformneutrale Kriterien | PASS |

### Prüfbefehle zweiter Durchgang

| Befehl | Ergebnis |
|---|---|
| `HOME=/tmp/b18o2/home RAGOXIDE_TEST_APP_BUNDLE=/tmp/b18o2/mnt/RagOxide.app RAGOXIDE_TEST_APP_FILES=<Haupt-Checkout>/target/macos-bundle/app-files.sha256 cargo test --locked -p ragoxide-app --test bundle` | 6 bestanden, 0 fehlgeschlagen, auch `the_file_list_in_the_report_names_every_program_and_matches_the_build` und `the_programs_of_a_built_app_run_from_the_bundle`. `/tmp/b18o2/home` blieb leer. |
| `cargo test --locked -p ragoxide-app --no-fail-fast` mit Fake-Server und Worker | 80 bestanden, 0 fehlgeschlagen (lib 18, `ingest_pause` 23, sonst wie im ersten Durchgang) |
| dasselbe mit `--features mock-backend` | 122 bestanden, 0 fehlgeschlagen (`backend` 26) |
| `cargo fmt --all --check`; `cargo clippy --locked -p ragoxide-app --all-targets -- -D warnings`, auch mit `mock-backend`; `RUSTDOCFLAGS="-D warnings" cargo doc --locked -p ragoxide-app --no-deps` | je Exit 0 |
| `cargo deny check` | **advisories FAILED**, bans ok, licenses ok, sources ok |
| `gh run list --branch main` | 52101279196 (bf8c1fb, App-Icon) und 52089649754 (e619551) rot nur im Job „macOS rust and ui“: e2e WebKit `library.spec.ts:34` (Zeitüberschreitung `locator.click`) bzw. `kb-models/tests/reranker.rs:356` `the_cancel_check_between_runs_works_on_its_own`. Der Deny-Job war dort noch grün. 52110309235 (acd44bf) und 52110561822 (c686ded) liefen beim Abschluss noch. |

### Eigene Proben am neuen DMG

**Dateien der `.app` (O23-mac):** 10 Dateien, 307.881.374 Byte (`du -sk` 300.680 KiB). Eigene Liste aus dem DMG = `target/macos-bundle/app-files.sha256` = Tabelle in `app/BERICHT.md` (alle zehn Zeilen, Größe und SHA-256). Gegenüber dem DMG des ersten Durchgangs geändert: `CodeResources` (`702db430…`), `kb-parse-worker` (44.725.344 Byte, `9cb8b05f…`, kb-core Fassung 15), `ragoxide` (239.828.384 Byte, `e1f158eb…`), `icon.icns` (448.435 Byte, `ba895053…`). Unverändert: `Info.plist`, `kb-llm-watchdog`, `ragoxide-mcp`, `llama-server` (`37f89f9a…`), dessen `LICENSE`, Hinweisdatei (`6a2e5dd4…`). Kein `.dSYM`, kein Fake-Server, keine Modelle oder Testdaten.

**Icon (Frage des Auftrags):** Die Änderung von 16.064 auf 448.435 Byte ist gewollt. Sie kommt aus ADR 0329 (App-Icon „Lupe aus blauem Glas über einem Blatt“, Inhaber 2026-12-27, Merge bf8c1fb, Prüfbericht `docs/pruefung/app-icon.md` PASS). `Contents/Resources/icon.icns` ist bytegleich mit `app/icons/icon.icns` im Repo (`cmp`). Inhalt nach `iconutil -c iconset`: 16@2x, 32@2x, 128, 128@2x, 256, 256@2x, 512, 512@2x, keine 1x-Einträge für 16 und 32 (wie ADR 0329 begründet). Bild 128 px angesehen: neue Zeichnung, nicht der graue Platzhalter. Die Größe kommt von den PNG-Einträgen bis 1024 px statt einer einfarbigen Fläche. Die Quellen sind eigene SVG-Zeichnungen ohne Schrift oder fremde Grafik, die Hinweisdatei braucht keinen Eintrag.

**Signatur (O30-mac):** `codesign --verify --deep --strict --verbose=2` „valid on disk“, „satisfies its Designated Requirement“. `ragoxide`, Worker, Wächter, `ragoxide-mcp`: `Signature=adhoc`, `flags=0x10002(adhoc,runtime)`, `TeamIdentifier=not set`. `llama-server`: `0x20002(adhoc,linker-signed)`. `spctl -a -vv`: `rejected` (erwartet).

**Architektur, Mindestversion, Abhängigkeiten (O21-mac, O25-mac):** `lipo -archs` `arm64` für alle fünf Programme, `minos 14.0` für alle fünf, kein `LC_RPATH`. `otool -L` nur `/System/Library/…` und `/usr/lib/…`, Anzahl wie vorher (`ragoxide` 19, Worker 7, `llama-server` 8, Wächter und `ragoxide-mcp` je 2).

**Info.plist (O29-mac):** 0.1.0 / 0.1.0, `LSMinimumSystemVersion` 14.0, `dev.kerker.ragoxide`, `CFBundleIconFile` `icon.icns`. Bytegleich mit dem ersten Durchgang.

**Kein Mock (O02):** Die vier Merkmalsätze aus den Mocks je 0 Treffer in `ragoxide` und `ragoxide-mcp`, `nm ragoxide | grep -ci docling` 0. `get_ingest_progress` steht in `ragoxide` (1 Treffer), der Bau enthält also ADR 0328.

**Hinweisdatei und Lizenzen (F-O12-mac, O33-mac):** DMG-Datei, `Contents/Resources/` und Datei des Baus bytegleich (`6a2e5dd4…`, unverändert seit dem ersten Durchgang). `Cargo.lock` unverändert, also keine neuen Crates, der Abgleich des ersten Durchgangs gilt weiter. `LICENSE.md` im DMG gleich dem Repo.

**Größe (O22-mac):** DMG 115.617.197 Byte (115,6 MB), unter 150 MB. Zuwachs gegenüber dem ersten Durchgang 397.383 Byte, davon 432.371 Byte Icon (unkomprimiert), `ragoxide` +67.584, Worker +16.688.

**Schnittstelle:** 32 Befehle in `app/src/commands.rs` (Makro `commands!`), wie O54 und `app/README.md` angeben, `get_ingest_progress` in `ui/api/bindings.ts`, `bindings_are_up_to_date` grün. Die `-mac`-Kriterien nennen keine Befehlszahl.

### Kriterien zweiter Durchgang

| Kriterium | Urteil | Beleg |
|---|---|---|
| O23-mac | **PASS** | Siehe oben: Liste im BERICHT = Bau = DMG, Test mit `RAGOXIDE_TEST_APP_FILES` grün. Die Kopfzeile nennt `main` acd44bf, DMG `bfb35f83…65f8`, 115.617.197 Byte, passend zum DMG. |
| F-O7-mac, F-O12-mac, O21-mac, O22-mac, O25-mac, O29-mac, O30-mac, O33-mac | PASS, keine Regression | Proben oben am neuen DMG wiederholt. |
| F-O9/10/11/13-mac, F-O5/6-mac, O11/12/15/16/17/18/19/20/26/27/28/31/35/38/41/43/46/48/53-mac | wie im ersten Durchgang | Die Änderungen betreffen Einlesen, Pause und Icon. Lebenszyklus, Menü, Einzelinstanz, Workflow und README zu Paketierung sind unberührt (`git diff d9dc21d acd44bf -- app/` ohne `lib.rs` außer 4 Zeilen Verdrahtung, ohne `tauri.conf.json`, Skripte und Workflows). Tests dazu im eigenen Lauf grün. O20-mac: Größen des neuen Baus oben, Zeiten aus B17 an einem älteren Bau. O46-mac weiter offen (Checkliste, Release-Workflow), O23-mac ist als Teil davon erledigt. |
| O03 | **FAIL** (neu, von außen) | Reproduktion: `cargo deny check advisories` → `error[vulnerability]` RUSTSEC-2026-0724 (`zbus` 5.19.0, `Cargo.lock:954`, Datum der Meldung 2026-12-26, behoben erst ab 6.9.0). `tauri-plugin-opener` 2.7.3 und `tauri-plugin-single-instance` 2.5.5 verlangen `zbus ^5.9`, ein Update geht also nicht. `cargo tree -e normal --target aarch64-apple-darwin -i zbus`: nichts, `zbus` kommt nur unter Linux in den Baum, RagOxide liefert für Linux nichts aus. `deny.toml` hat in `[graph]` keine `targets`, deshalb zählt Linux mit. Lösung verlangt eine Änderung an `deny.toml` (Ausnahme mit Begründung oder `targets` auf Windows und macOS), O03 sagt „ohne Änderung an `deny.toml`“ (dort für die Lizenzen). Entscheidung des Inhabers, am besten mit ADR. |
| O02, O05, O36, O42, O45, O47, O51, O52, ADR 0324/0326 | PASS, keine Regression | Eigene Läufe oben; `grep '\bunsafe\b' app/src` leer, auch in `ingest_state.rs`. |
| ADR 0327 | jetzt umgesetzt | Auf `main` seit 56e7d28 (Prüfung `ingest-pause-entladen.md` PASS), im DMG enthalten, `tests/ingest_pause.rs` 23 grün. H4 des ersten Durchgangs ist damit erledigt. |

### Hinweise zweiter Durchgang

- **H2 weiter offen:** `app/README.md` Abschnitt „Offen“ (jetzt Z. 169-171) sagt weiter „Wartet auf das ADR zur macOS-Paketierung …“.
- **H3 weiter offen:** `docs/abnahme-app.md:53` (F-O9-mac) sagt weiter „kommt sie in Tauri als `RunEvent::ExitRequested` an“.
- **H4 erledigt** (ADR 0327 im Bau).
- **H8 aktualisiert:** Auf `main` ist seit dem ersten Durchgang kein Lauf vollständig grün: zwei rote macOS-Jobs (e2e WebKit `library.spec.ts:34` Zeitüberschreitung, `reranker.rs:356` Abbruchprüfung), zwei Läufe offen. Mit O03 wird zusätzlich der Deny-Job rot. Vor dem Release-Tag braucht es einen grünen Lauf auf dem Release-Commit.
- **H9 (neu, `app/BERICHT.md` Z. 405):** Die Kopfzeile der Dateiliste nennt App Nap, ADR 0326/0327 und 0328, aber nicht ADR 0329, obwohl sich `icon.icns` deshalb geändert hat. Ohne Folge für O23-mac.
- **H1 gilt weiter:** Mit jedem neuen Bau muss die Liste erneut übernommen werden. Das Release-DMG muss genau dieses sein (`bfb35f83…`) oder die Liste wird erneut nachgezogen.

### Aufgeräumt zweiter Durchgang

DMG ausgehängt (`hdiutil detach` von `/tmp/b18o2/mnt`, „disk7 ejected“), `/Volumes/RagOxide 0.1.0` des Inhabers eingehängt gelassen. `/tmp/b18o2` gelöscht. Kein eigener Prozess von `ragoxide`, `ragoxide-mcp`, Worker, Wächter oder `llama-server` läuft. Testläufe schrieben nach `target/debug` des Haupt-Checkouts (ignoriert). Im Worktree ist nur dieser Bericht geändert.

## Dritter Durchgang (2026-12-27)

- Anlass: Entscheidung des Inhabers zu O03, ADR 0330 (auf `main` 81546b2): `cargo deny` prüft nur noch `x86_64-pc-windows-msvc` und `aarch64-apple-darwin`.
- Gegenstand: Branch `deny-targets`, Commit cf493be (Eltern 81546b2, enthält `main` c686ded), Worktree `RagOxide-wt/deny`, dort direkt gelesen und geprüft, nicht in diesen Branch gemergt. Der Commit ändert `deny.toml` (drei Zeilen: Kommentar und `targets` unter `[graph]`), `docs/abnahme-app.md` (O03, F-O9-mac), `app/README.md` (Abschnitt „Offen“) und `app/BERICHT.md` (Kopfzeile der Dateiliste). `Cargo.lock`, Code und Bau sind unverändert, das DMG `bfb35f83…65f8` des zweiten Durchgangs bleibt der Gegenstand der übrigen Kriterien.
- Vergleich „vorher“: dieser Worktree, `deny.toml` und `Cargo.lock` gleich `origin/main`. Keine RagOxide gestartet, kein DMG eingehängt.

### Gesamturteil dritter Durchgang

**PASS, sobald cf493be auf `main` ist.** O03 ist mit dem Stand von `deny-targets` PASS, die Beschränkung nimmt nichts Ausgeliefertes aus der Prüfung, die neuen Texte erledigen H2, H3 und H9. Damit bleibt kein FAIL. Auf `main` selbst ist O03 bis zum Merge weiter FAIL (Deny-Job rot in 52112962810 auf 3785dd2 und 52110561822 auf c686ded). Die MANUELL-Punkte bleiben an die Checkliste gebunden, O46-mac bleibt offen (Checkliste, Release-Workflow, NICHT TESTBAR für den Lauf des Release-Workflows wie im ersten Durchgang).

| Bereich | Urteil |
|---|---|
| O03 | **PASS** mit cf493be (auf `main` bis zum Merge FAIL) |
| Dateiliste (O23-mac) und übrige `-mac`-Kriterien | wie im zweiten Durchgang, durch cf493be nicht berührt |
| H2, H3, H9 | erledigt mit cf493be |

### 1. `cargo deny check` vorher und nachher (selbst ausgeführt)

| Stand | Ergebnis |
|---|---|
| vorher (`origin/main`, dieser Worktree) | Exit 1: `error[vulnerability]` RUSTSEC-2026-0724 (`zbus` 5.19.0), `advisories FAILED, bans ok, licenses ok, sources ok` |
| nachher (cf493be, Worktree `deny`) | Exit 0: `advisories ok, bans ok, licenses ok, sources ok`, nur die bekannten Warnungen zu doppelten Versionen (47 Crates) |

Die Ausgaben des Entwicklers (`deny-before.txt`, `deny-after.txt` im Scratchpad) stimmen in den Ergebniszeilen damit überein. CI-Lauf 52112970564 auf `deny-targets` cf493be: alle vier Jobs grün, auch „fmt, clippy, test, deny“ und „macOS rust and ui“. `cargo-deny` 0.22.3.

### 2. Nimmt die Beschränkung etwas Ausgeliefertes aus der Prüfung?

**Nein.** Verfahren:

- `cargo deny list -f json -l crate` vorher und nachher: 952 bzw. 765 Crates (nach Name und Version), nachher kommt keines dazu, 187 fallen weg (dazu die eigenen Crates, die nur wegen des Worktree-Pfads verschieden zählen).
- Gegenprobe mit Cargo selbst: `cargo tree --workspace --all-features -e normal,build,dev --target x86_64-pc-windows-msvc --target aarch64-apple-darwin -i <crate>` für jedes Stichproben-Crate der weggefallenen (u. a. `zbus`, `kqueue`, `const-random`, `link-section`, `objc2-core-image`, `cesu8`, `thread_local`): jeweils „nothing to print“, Cargo nimmt sie für die beiden Ziele also gar nicht in den Bau.
- Umgekehrt: Jedes Crate, das `cargo tree` für die beiden Ziele mit normalen und Build-Abhängigkeiten nennt, steht auch nachher in der Liste von `cargo deny`. `cargo deny` prüft dort sogar mehr (`winreg`, `vswhom`, `vswhom-sys`, `objc2-core-graphics` als Build-Abhängigkeiten des Windows-Wirts bzw. über Features).

Die 187 weggefallenen Crates gehören nur zu anderen Plattformen oder zu Bauhilfen für diese: Linux (GTK, `webkit2gtk`, `soup3`, `zbus`, `dbus`, X11, Wayland, `inotify`, `io-uring`, `openssl-probe`, `webpki-root-certs`), Android (`jni`, `ndk`), iOS (`objc2-ui-kit` und Verwandte), WASM (`wasm-bindgen`, `js-sys`, `web-sys`, `wasi`), Redox, Haiku, Hermit, UEFI (`r-efi`), BSD (`kqueue`, unter macOS nur mit dem nicht gesetzten Feature `macos_kqueue` von `notify`), Windows auf i686, ARM oder GNU (`windows_*_gnu`, `windows_aarch64_*`, `windows-sys` 0.45 über `jni`), `loom` nur mit `--cfg loom`, und Proc-Macro-/Build-Hilfen nur dieser Zweige (`glib-macros`, `system-deps`, `toml` 0.8, `syn` 1). Grenzfall `windows-sys` 0.52.0: Es kam vorher über `ring` nur für Windows auf ARM in den Baum; für Windows x64 hängt es nur an `memory-stats`, einer Dev-Abhängigkeit von `kb-hub`, und Dev-Abhängigkeiten nennt `cargo deny list` schon vorher nicht (`rmcp`, `jsonschema`, `memory-stats`, `rcgen` fehlen vorher und nachher). Dev-Abhängigkeiten werden nicht ausgeliefert, die Änderung berührt das nicht.

Die Workflows nennen keine eigenen Zieltripel: Die CI und `release-macos.yml` bauen nativ auf `windows-latest` (x64) und `macos-latest` (arm64), das DMG ist arm64 (zweiter Durchgang). Damit decken die beiden Einträge genau die ausgelieferten Plattformen. Kommt eine Plattform dazu, muss sie nach ADR 0330 in `targets` ergänzt werden.

### 3. Neue Texte gegen die Hinweise

| Hinweis | Urteil | Beleg |
|---|---|---|
| H2 (`app/README.md`, „Offen“) | erledigt | Neu: DMG, mitgelieferte Laufzeiten, ad-hoc-Signatur, Release-Workflow, Lizenzhinweise und Smoke-Test für macOS gibt es (ADR 0302); der Release-Workflow lief nie, deshalb kein CI-Artefakt des DMG; Windows-Teile zurückgestellt (ADR 0300). Das stimmt mit dem Stand überein (`gh run list --workflow release-macos.yml` leer im ersten Durchgang). |
| H3 (F-O9-mac) | erledigt | Neu: „kommt in Tauri als `RunEvent::Exit` ohne vorheriges `RunEvent::ExitRequested` an, siehe `app/README.md`, „Beenden““. Der Abschnitt „Beenden (F-O9, F-O9-mac)“ (`app/README.md:108`) sagt in Z. 115 dasselbe; für das letzte Fenster bleibt `ExitRequested { code: None }`, dann `Exit` (Z. 114), was der neue Text nicht bestreitet, weil er nur die Aufforderung von macOS beschreibt. |
| H9 (Kopfzeile der Dateiliste) | erledigt | `app/BERICHT.md:405` nennt jetzt „App-Icon nach ADR 0329“. Tabelle unverändert, O23-mac bleibt PASS. |
| O03 (Wortlaut) | stimmig | „ohne Änderung an `deny.toml` außer der Liste `targets` unter `[graph]` nach ADR 0330“. Der Verweis `:25-41` trifft nach der Änderung genau die Liste `allow` (Z. 25 `allow = [` bis Z. 41 `]`). Der Diff von `deny.toml` enthält nur Kommentar und `targets`. |

### 4. Gleiche Formulierung in anderen Abnahmen

- **J03** in `docs/abnahme-kb-mcp.md:63` hat dieselbe Bedingung („Die Lizenzen stehen in `allow` von `deny.toml`, ohne dass `deny.toml` geändert wird“) und verweist auf `deny.toml:12-38`, das nach der Änderung nicht mehr auf `allow` zeigt (jetzt Z. 25-41). Mit cf493be ist J03 dem Wortlaut nach verletzt, solange J03 nicht wie O03 nachgezogen wird.
- Dieselbe Formulierung („ohne dass `deny.toml` geändert wird“) steht außerdem in `docs/abnahme-kb-cli-eval.md:76`, `-kb-hub.md:62`, `-kb-index.md:46`, `-kb-ingest.md:74`, `-kb-llm.md:58`, `-kb-models.md:52`, `-kb-parse.md:53` und `-kb-rag.md:84`. In `docs/abnahme-ui-viewer.md:68, 246` heißt es „`deny.toml` bleibt unverändert“, dort aber begründet mit Daten statt Crates, also nicht betroffen.
- Vorschlag: J03 und die genannten Kriterien mit demselben Zusatz wie O03 versehen, oder ADR 0330 als allgemeine Ausnahme für alle Abnahmen festhalten. Entscheidung beim Inhaber bzw. Projektmanager; kein Blocker für B18.

### Hinweise dritter Durchgang

- **H1** gilt weiter (Dateiliste je Bau).
- **H8** gilt weiter: Auf `main` ist der Deny-Job bis zum Merge von cf493be rot, die macOS-Jobs waren zuletzt zweimal rot (siehe zweiter Durchgang). Vor dem Release-Tag braucht es einen grünen Lauf auf dem Release-Commit; 52112970564 auf cf493be ist ein solcher Lauf für den Stand von `deny-targets`.
- **H10 (neu):** J03 und acht weitere Abnahmen mit „ohne dass `deny.toml` geändert wird“ (Abschnitt 4).

### Aufgeräumt dritter Durchgang

Nur gelesen und `cargo deny`/`cargo tree` ausgeführt, kein Bau, kein DMG, keine App. Zwischenergebnisse unter `/tmp/b18o3` gelöscht. Im Worktree `deny` nichts geändert. In diesem Worktree ist nur dieser Bericht geändert.
