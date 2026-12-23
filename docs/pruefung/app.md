---
feature: app
datum: 2026-12-23
commit: Branch mac-app-lifecycle bei 0d27f4e (Mac-Nacharbeit B13); zuvor paket-o-app bei cf6fd0e (zweiter Durchgang) und 9375bc5 (erster)
spec: docs/abnahme-app.md (Fassung 2, ergänzt 2026-12-12 und um die macOS-Fassungen vom 2026-12-22, ADR 0300 bis 0311)
ergebnis: PASS (Mac-Nacharbeit B13 2026-12-23, kein FAIL; Bedienung per Taste/Klick, echtes Abmelden, Modelle und B12-Bau NICHT TESTBAR); zweiter Durchgang 2026-12-22 PASS, erster FAIL
---

# Prüfbericht Paket O (`app/`, Verdrahtung)

## Erster Durchgang (2026-12-22)

- Datum: 2026-12-22
- Commit/Bereich: Worktree `RagOxide-wt/o`, Branch `paket-o-app`, Kopf `9375bc5` (= `origin/paket-o-app`). Maßgeblich ist `git diff origin/main...HEAD`. `origin/main` (`c17ea7d`) ist inzwischen um vier Commits weiter (Mac-Nacharbeit B3/B4 an `kb-parse`). Diese Commits berühren `app/` nicht.
- Umfang: Stufe 2 der Verdrahtung nach ADR 0238. Einlesen (H) und Antworten (I) sind echt verdrahtet, MCP (J) noch nicht. Nicht Teil dieses Bauschritts sind die Paketierung (DMG, ADR 0302), der Release-Workflow, die Messungen auf dem Referenzgerät, echte Modelle und MCP (O52). Diese Teile stehen als NICHT TESTBAR mit dem Schritt aus `docs/mac-release-plan.md`, in dem sie folgen: B12 Paketierung, B13 Beenden/Einzelinstanz/Menü/Pfade, B14 Smoke-Test, B15 Doku, B17 Messungen. Nur unter Windows prüfbare Teile stehen als ZURÜCKGESTELLT (Windows, ADR 0300).
- Spezifikation: `docs/abnahme-app.md`. Die Fassung auf dem Branch ist identisch mit der auf `origin/main`.
- Prüfort: MacBook Pro, Apple M6, 12 Kerne, rustc 1.96.0, cargo-deny 0.22.3. Geprüft im Worktree selbst und mit dessen Target. Fremdlast: Last-Mittel 4,2 bis 5,8 bei 12 Kernen, weil andere Sitzungen parallel liefen.
- Gesamtergebnis: **FAIL.** Vier Kriterien sind FAIL:
  - O10: Ein fehlender Worker ergibt `io` statt `parse`. Die Sprache des Startdialogs weicht von F-O5/F-O5-mac ab.
  - O12: Die ML-Teile von docling sind in die App gelinkt.
  - O40: Der Test zur Pfadlänge fehlt.
  - O51: Die Gegenprobe greift nicht.

  Der Kern der Verdrahtung trägt dagegen. Gemeint sind F-O2 bis F-O4, das Laden und Entladen, der Neuaufbau des Index und das Beenden auf Ebene des Backends. Die Prüfbefehle sind grün, die zentralen Gegenproben werden rot.

### Prüfbefehle

| Befehl | Ergebnis |
|---|---|
| `cargo fmt --all --check` | Exit 0 |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | Exit 0 |
| `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings` | Exit 0 |
| `cargo clippy -p ragoxide-app --all-targets --locked -- -D warnings`, dasselbe mit `--features mock-backend` | je Exit 0, jeweils nach `touch app/src/lib.rs` neu geprüft |
| `cargo build -p kb-llm --bin kb-llm-fake-server`, danach `RAGOXIDE_TEST_FAKE_LLAMA_SERVER=<target>/debug/kb-llm-fake-server cargo test --workspace --locked --no-fail-fast` | 1.022 passed, 1 failed, 4 ignored. Rot war `kb-models --test construction` mit `files_are_loaded_once_when_built`: `…/testdata/models/tiny-embedd/model.onnx_data` wurde nicht gefunden (gekürzter Pfad). Einzeln dreimal wiederholt: 3× 11/11 grün. Dieser Flake steht nicht in `docs/todo.md` und hat nichts mit O zu tun, denn `kb-models` ist unverändert (H6). Die Tests der App melden mit gesetzter Variable kein „übersprungen“. |
| `cargo test -p ragoxide-app --features mock-backend --locked` | Exit 0, 54 passed (darunter die 25 alten Tests in `tests/backend.rs`, unverändert) |
| `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked` | Exit 0 |
| `cargo deny check` | Exit 0: advisories ok, bans ok, licenses ok, sources ok. Nur Warnungen `duplicate`. `deny.toml` ist unverändert. |
| `ui/`: `eslint .`, `prettier --check .`, `svelte-check --fail-on-warnings`, `vitest run`, `vite build` | je Exit 0. vitest: 26 Dateien, 465 Tests |
| `ui/`: `vite build` mit und ohne `TAURI_ENV_PLATFORM=darwin` | Ohne die Variable hat `index-*.js` 428,77 kB und enthält den Fixture-Text „Jedes Gerät wird mindestens“. Mit der Variable hat `index-*.js` 370,83 kB, der Fixture-Text fehlt, dafür steht „this build has no mock backend“ darin. `dist/` wurde danach entfernt. |
| `ui/`: Playwright (`--reporter=line --global-timeout=900000`), Chromium von Playwright | 169 passed, 3 skipped, 1 failed, 16 did not run (5,0 min). Rot war `viewer/e2e/bundle.spec.ts:139`, weil der Test `pnpm exec vite build` aufruft und das lokale `pnpm` 9.15.9 mit „packages field missing or empty“ abbricht. `package.json` verlangt `pnpm@12.6.0`. Die 16 nicht gelaufenen Tests sind der Rest dieser seriellen Datei. Die Ursache liegt in der Umgebung, nicht im Branch: Derselbe Fehler steht im BERICHT. Ein zweiter Lauf nur dieser Datei mit `pnpm@12.6.0` über `npx` kam bis Test 17/17 ohne Fehlermeldung. Ich habe ihn danach bei der Zeitmessung M27 abgebrochen, ein vollständiges Ergebnis fehlt also. In der CI (51055135514) lief e2e mit 187 passed, 2 skipped. Danach `pkill -f ms-playwright`, `pkill -f vite`, kein Prozess übrig. |
| `gh run view 51055135514` (Kopf `9375bc5`) | `success`. Job „fmt, clippy, test, deny“ lief 20:54 min, Job „ui …“ 12:46 min, beide auf `windows-latest`. Im Log laufen die Schritte „cargo clippy for the real app (without mock-backend)“, „no mock of kb-core in the real app“ und „build kb-llm-fake-server“. `cargo test` lief mit `RAGOXIDE_TEST_FAKE_LLAMA_SERVER`. Von der App waren grün: `wiring` (8 Tests), `lazy` (5), `tls_provider`, `tls_provider_missing`, `version`. Kein „übersprungen“ bei der App. Danach `backend` (25), `bindings` (2) und `shutdown` (3) mit `--features ragoxide-app/mock-backend`. |
| `gh run view 51050269408` (`deb2f0e`) | `success`. Check-Job 18:41 min, UI-Job 24:05 min (Wandzeit 24:05) |
| Vergleich `main` | Lauf 51026124473 (`c2a0669`): Wandzeit 18:34 min. 51026303160: 18:31 min. 51023832043: 18:33 min. |

### Kriterien

„G“ verweist auf die Tabelle „Eigene Gegenproben“, „P“ auf „Eigene Proben“.

| ID | Kriterium | Ergebnis | Nachweis |
|---|---|---|---|
| O01 | Diff nur in erlaubten Orten, im Bericht genannt | PASS (ohne `f1d123d`, `de5f953`) | `git diff --stat origin/main...HEAD`: 26 Dateien. Außerhalb von `app/` stehen `.github/workflows/ci.yml`, `Cargo.lock`, `ui/api/bindings.ts`, `ui/api/index.ts`, `ui/vite.config.ts` (ADR 0250) und `docs/todo.md`. Der `Cargo.lock`-Diff betrifft nur die Abhängigkeiten von `ragoxide-app` und das neue Paket `tauri-plugin-single-instance` 2.5.5. `docs/todo.md` kommt allein aus den getrennten Commits `f1d123d` und `de5f953` (je +1/−1). **Vermerk:** Die Änderung an `docs/` verstößt gegen „Verzeichnis“ und fehlt in der Liste „Änderungen außerhalb von app/“ des BERICHTS. Wie bei Paket I (`docs/pruefung/kb-rag.md`, I01) entscheidet die Hauptsitzung, ob die Commits bleiben. |
| O02 | Kein `kb-core/mock` im echten Bau | PASS (Teil Installer NICHT TESTBAR – folgt mit B12) | `cargo tree -p ragoxide-app -p kb-parse -e normal,features -i kb-core`: nur `default` und `ts`. Mit `-p kb-mcp` zusätzlich (Stufe 2): 0 × `mock`. Gegenprobe mit `--features ragoxide-app/mock-backend`: `kb-core feature "mock"` erscheint. Die Programmdatei `target/debug/ragoxide` des echten Baus enthält weder „Jedes Gerät wird mindestens“ (`app/src/mock.rs:35`) noch „Writing more than once“ (`kb-core/src/mock/mod.rs`) noch `MockAnswerer` oder `MockFiles` (je 0 Treffer). Der Bau mit dem Feature enthält den Text (2 Treffer). Die alten Tests in `tests/backend.rs` sind unverändert und laufen mit dem Feature grün. Offen bleiben die Programmdateien des DMG (B12). |
| O03 | Abhängigkeiten fest, begründet, deny grün | PASS | `tauri-plugin-single-instance =2.5.5`, `tokio =1.54.1`, `rustls =0.23.46`, `tempfile =3.27.0`. `sha2` und `futures` kommen fest über den Workspace. README und BERICHT nennen Zweck und Lizenz. `deny.toml` ist unverändert, `cargo deny check` grün, keine Meldung `unmaintained`. |
| O04 | Keine Modellnamen, Prüfsummen, Archivnamen | PASS | `grep -rnE "gemma\|qwen\|gguf\|b12359\|bge\|[0-9a-f]{64}" app/src`: kein Treffer. `MODELS_TOML` kommt über `include_str!`. |
| O05 | Kein `unsafe`, kein `block_on` auf Laufzeit-Threads, `spawn_blocking` | PASS | Kein `unsafe` in `app/src`. Das einzige `block_on` außerhalb von `mock.rs` steht in `lib.rs:203` (`shutdown`, Hauptthread in `RunEvent::Exit`, kein Thread der Laufzeit). Die Konstruktoren von C laufen in `Slot::acquire` per `spawn_blocking`. Die Modellverwaltung, das Anlegen der Ordner und das Schließen des Speichers laufen ebenfalls per `spawn_blocking`. Test mit einem Thread: `loading_does_not_block_the_only_executor_thread_and_builds_once`. G01 macht ihn rot. Hinweis H1: G08 bleibt grün. |
| O06 | Kommentar `offline_package_levels`, Bindings neu | PASS | `commands.rs` nennt ADR 0181/0184 und den direkten Aufruf durch L. `ui/api/bindings.ts` hat zwei Zeilen dazu. `tests/bindings.rs` ist lokal und in der CI grün. |
| O07 | Echte Bausteine nach F-O2, Test im leeren Datenordner | PASS | `wiring.rs` folgt der Reihenfolge (1) bis (10) aus F-O2 (gelesen). `cargo tree -p ragoxide-app -e normal --depth 1` nennt `kb-store`, `kb-index`, `kb-parse`, `kb-chunk`, `kb-models`, `kb-hub`, `kb-llm`, `kb-ingest` und `kb-rag`. `Backend` bekommt `LocalModelHub`. Test `the_app_starts_without_models_and_loads_them_after_providing`: leerer Datenordner, Testmodelle von C, Testmanifest, Ersatzserver. Er ist lokal und in der CI grün, nicht übersprungen. |
| O08 | Fenster ≤ 2 s, Befehle warten | NICHT TESTBAR – folgt mit B13/B17 (Logik PASS) | `setup` startet die Verdrahtung nur als Task (`lib.rs`, `start`), kein `block_on`. Befehle warten in `BackendSlot::wait`: `commands_wait_for_the_backend_and_end_after_the_app_stops` und `the_wiring_runs_beside_other_work_on_one_thread` (langsamer Speicher, ein wartender Befehl antwortet danach). Die Zeit bis zum sichtbaren Fenster braucht die gebaute App. |
| O09 | Start ohne Modelle, Laden nach `provide_models` ohne Neustart | PASS (Teil höhere Stufe NICHT TESTBAR) | Test wie O07. Ohne Modelle: `models_ready` ist falsch, Bibliothek, Umfang und Einstellungen gehen, nichts ist gebaut, `model_missing` vor dem Bereitstellen. Danach laden Embedder, Zähler und Reranker ohne Neustart. [Stufe 2] Eigene Probe P01: Nach `provide_models(fast)` liest der echte Worker eine `.md` ein (`Indexed`, 1 Chunk), und `search` findet sie, ohne Neustart. Fragen nach dem Bereitstellen deckt der Test nur mit leerer Bibliothek ab (`no_sources`). Der Download einer höheren Stufe braucht echte Modelle bzw. Netz und ist NICHT TESTBAR. |
| O10 | Fehler beim Start nach F-O5 | **FAIL** | Erfüllt: neuere Datenbank, schreibgeschützt, Datenordner nicht anlegbar und Index unlesbar ergeben je eine eigene Art und Code ≠ 0. Alle Prüfsummen sind vorher und nachher gleich (`tests/wiring.rs`, 4 Tests, G09 macht den Umbenennungstest rot). Fehlender `llama-server` ergibt `generator`. [Stufe 2] `EmbeddingMismatch`: Der Ordner wird umbenannt, ein neuer Index entsteht, der Hinweistext deckt beide Ursachen ab (`i18n.json`). Eigene Probe P03: Danach liest ein `sync` das Dokument neu ein, und es ist im neuen Index auffindbar. **FAIL 1, fehlender Worker:** Reproduktion P02: `wire` mit nicht vorhandenem `kb-parse-worker`, Modelle bereitgestellt, Ordner mit `pruefung.md` angemeldet, `sync(Normal)`. Ergebnis: `Failed { kind: Io, message: "I/O error: cannot start worker …: No such file or directory" }`. F-O5 und O10 verlangen `parse`, und das README behauptet „die Datei mit `parse`“. **FAIL 2, Sprache des Startdialogs:** `fail()` nimmt immer `system_language()`, auch wenn die Einstellungen lesbar wären, etwa bei unlesbarem Index nach geöffnetem Speicher. `system_language()` liest nur `LC_ALL`, `LC_MESSAGES` und `LANG`. Eine aus Finder oder Dock gestartete Mac-App bekommt diese Variablen nicht (`launchctl getenv LANG` ist leer). Der Dialog ist dann immer deutsch, unabhängig von der Sprache von macOS (`defaults read -g AppleLanguages`). F-O5-mac verlangt „Einstellungen, wenn lesbar, sonst Sprache von macOS“. Die Abweichung ist im BERICHT genannt, aber durch kein ADR gedeckt. NICHT TESTBAR (B13): der native Dialog und der Ausgangscode des Prozesses. |
| O11 | Pfade nach F-O6 | ZURÜCKGESTELLT (Windows, ADR 0300) | Unter Windows prüfbarer Teil (Programmordner, `%TEMP%`). |
| O11-mac | Pfade nach F-O6-mac | NICHT TESTBAR – folgt mit B12/B13 (Teil Datenordner PASS) | `AppPaths`: alles unter dem Datenordner, `work/` neben `models/` (Unit-Test und `tests/wiring.rs`). Temp-Ordner nach dem Beenden und `codesign --verify` der `.app` brauchen die gebaute App. |
| O12 | Eine ONNX-Umgebung je Prozess | **FAIL** (Test NICHT TESTBAR) | Reproduktion: `cargo tree -p ragoxide-app -e normal -i docling-pdf` ergibt `docling-pdf ← docling ← kb-parse ← ragoxide-app`. `-i ort` zeigt `docling-onnx` und `docling-pdf` in der App. Das Kriterium verlangt, dass die App die ML-Teile von docling nicht einbindet. Im Code ruft die App sie nicht auf: `parser.rs` nutzt aus `convert` nur Datentypen, `convert::convert` läuft nur in `worker.rs`. Gelinkt sind sie trotzdem. Behebung nur über `kb-parse` (Kandidat 1 im BERICHT, Antrag an A), die Entscheidung liegt beim Inhaber. Der Reihenfolgentest mit PDF braucht echte Parser-Modelle. |
| O12-mac | `otool -L`, `vmmap` | NICHT TESTBAR – folgt mit B12 | braucht das Bundle |
| O13 | Threads nach F-O8 | PASS (Teil Last NICHT TESTBAR – folgt mit B17) | `MAX_THREADS = 8`, `default_threads()` = `available_parallelism().min(8)`, für Embedder und Antwortmodell. Steht im README. |
| O14 | Platzhalter, ab Stufe 2 keine | PASS | Stufe 2: `grep -rn "not wired yet\|Pending\|MockAnswerer" app/src` ohne `mock.rs` ergibt keinen Treffer, `pending.rs` ist entfernt. `RagAnswerer` ist verdrahtet. Ohne `kb-core/mock` (O02) kann im echten Bau kein Mock stecken. |
| O15 | Einzelinstanz (Windows) | ZURÜCKGESTELLT (Windows, ADR 0300) | |
| O15-mac | Einzelinstanz auf macOS | NICHT TESTBAR – folgt mit B13 | Code: `tauri_plugin_single_instance` ist als erstes Plugin registriert und holt das Fenster nach vorn. Der Ausgangscode 0 ist nur aus dem Quelltext des Plugins belegt, nicht im Test. |
| O16 | Beenden (Windows-Prozesse) | ZURÜCKGESTELLT (Windows, ADR 0300) | |
| O16-mac | Beenden über ⌘Q, Menü, letztes Fenster | NICHT TESTBAR – folgt mit B13 (Logik PASS) | `tests/shutdown.rs`: Eine laufende Antwort wird abgebrochen und als abgebrochen gespeichert, `shutdown` kehrt erst danach zurück. Ein Abgleich wird abgebrochen, danach startet keine neue Operation. G10 macht den Test rot. `RunEvent::Exit` → `shutdown` mit `timeout(SHUTDOWN_LIMIT = 5 s)`. Die Komponenten werden auf einem blockierenden Thread fallen gelassen (gelesen; G07 bleibt grün, H2). Zur Prozessliste, zum echten Download und zu ⌘Q fehlt die gebaute App. |
| O17 | `WM_ENDSESSION` | ZURÜCKGESTELLT (Windows, ADR 0300) | |
| O17-mac | Abmelden | NICHT TESTBAR – folgt mit B13 | Der Weg im Code (`ExitRequested` → `Exit` → `shutdown`) ist ungeprüft. |
| O18 | Harter Abbruch, Job-Objekt | ZURÜCKGESTELLT (Windows, ADR 0300) | F-O10 ist nicht gebaut. |
| O18-mac | `kill -9` | NICHT TESTBAR – folgt mit B13 | Nach F-O10-mac über F und A (B4 ist auf `main`, B6 noch offen). |
| O19, O20, O48 | Messkriterien (Windows) | ZURÜCKGESTELLT (Windows, ADR 0300) | |
| O19-mac, O20-mac, O48-mac | Messkriterien auf dem M6 | NICHT TESTBAR – folgt mit B17 | Nur Testmodelle: erstes Laden 136 ms in der CI, erneutes Laden 7 ms. Für echte Modelle sagt das nichts. |
| O47 | Entladen nach F-O19 | PASS | `tests/lazy.rs`: getrenntes Entladen (`embedder_and_reranker_unload_each_on_its_own`), laufender Aufruf und `UseGuard` halten (`a_running_call_and_a_use_guard_keep_the_model`, G06 macht ihn rot). Erneutes Laden gibt dasselbe Ergebnis und baut bei gleichzeitigen Aufrufen einmal. Laufzeit mit einem Thread (G01). Mit echten Hüllen: `models_unload_when_idle_and_load_again`. `DEFAULT_IDLE_UNLOAD = 5 min`. Den laufenden Abgleich hält die Hülle `IngestionParser` (`hold_embedder`), das ist gelesen. Hinweis H3: G05 bleibt grün, und zwischen Umwandeln und Einbetten (Chunking) hält nichts den Embedder. |
| O21 bis O28, O30, O31, O33 | Installer, MSI, Setup, Signatur, SmartScreen, Hinweisdatei | ZURÜCKGESTELLT (Windows, ADR 0300) | Zu O24 ist ohne Mac-Gegenstück nur ZURÜCKGESTELLT vorgesehen. |
| O21-mac, O22-mac, O23-mac, O25-mac, O29-mac, O30-mac, O33-mac | DMG, Größe, Inhalt, Abhängigkeiten, Version, ad-hoc-Signatur, Hinweisdatei | NICHT TESTBAR – folgt mit B12 | nicht gebaut |
| O26-mac, O27-mac, O28-mac, O31-mac | Aktualisieren, Zurück, Entfernen, Gatekeeper | NICHT TESTBAR – folgt mit B14 | O27-mac: Den Teil „Meldung nach ADR 0119, Datenbank unverändert“ belegt `a_database_of_a_newer_version_ends_the_start_and_stays_unchanged` auf Ebene von `wire`. |
| O29 | Version | PASS (Teil Installer ZURÜCKGESTELLT bzw. B12) | `tests/version.rs`: `tauri.conf.json` = Workspace-Version 0.1.0 |
| O32 | Kein Updater | PASS | Kein `tauri-plugin-updater` in `app/Cargo.toml`, `Cargo.lock` und Code. Die einzige neue Verbindung läuft über die Modellverwaltung. |
| O34 | Offene Lizenzpunkte in README/BERICHT | NICHT TESTBAR – folgt mit B12 | gehört zur Hinweisdatei und Paketierung, im README noch nicht vorhanden |
| O35 | Netzmitschnitt Windows | ZURÜCKGESTELLT (Windows, ADR 0300) | |
| O35-mac | Netzmitschnitt macOS | NICHT TESTBAR – folgt mit B14 | |
| O36 | Fähigkeiten, CSP, Plugin ohne Berechtigung | PASS | `capabilities/` und `tauri.conf.json` sind nicht im Diff. `tests/capabilities.rs` grün. Das Plugin der Einzelinstanz trägt keine Fähigkeit ein. |
| O37, O49, O50 | Konsole, Registrierung, WebView2-Pflege | ZURÜCKGESTELLT (Windows, ADR 0300) | |
| O38 | Smoke-Test Sandbox | ZURÜCKGESTELLT (Windows, ADR 0300) | |
| O38-mac | Smoke-Test macOS | NICHT TESTBAR – folgt mit B14 | |
| O39 | Ende-zu-Ende mit echten Modellen | NICHT TESTBAR (echte Modelle, B17) | Der Test ist nicht gebaut. Der BERICHT nennt das. Die Variablen sind nicht gesetzt. |
| O40 | Nicht-ASCII und Pfadlänge | **FAIL** (Teil PDF NICHT TESTBAR) | Erfüllt: Datenordner `…/Jürgen Müller/Daten der App` mit Speicher, Index, Bereitstellen und Ersatzserver mit Modellpfad dort (Test wie O07). **FAIL:** Es gibt keinen zweiten Test mit einem Datenordner über der Grenze von 259 Zeichen (`kb-hub/src/layout.rs:20`, `MAX_PATH_CHARS`) und keine eigene verständliche Meldung der App. Der BERICHT nennt keine größte zulässige Länge. Reproduktion: `grep -rn "259\|MAX_PATH" app/src app/tests` ergibt keinen Treffer. Der BERICHT selbst nennt die Stelle „offen“. Das Kriterium braucht weder Paketierung noch echte Modelle. Das Einlesen eines PDF dort braucht die Parser-Modelle (Variablen) und ist NICHT TESTBAR. |
| O41 | CI | PASS (Release-Workflow NICHT TESTBAR – folgt mit B12) | Der bestehende Workflow ist grün (51055135514, 51050269408). Zusätzlich gibt es Clippy ohne Feature, mit `--all-features` (enthält `mock-backend`), die Prüfung `cargo tree` auf `mock`, den Bau von `kb-llm-fake-server` mit Variable und Tests ohne und mit Feature. Mehrzeit der Wandzeit gegen `main` (18:31 bis 18:34 min): +2:20 min beim Kopf (20:54) und +5:31 min bei `deb2f0e` (24:05). Beides liegt unter +10 min. |
| O41-mac | Release-Workflow und CI auf `macos-latest` | NICHT TESTBAR – folgt mit B1/B12 | Es gibt keinen Job auf `macos-latest`, beide Jobs laufen auf `windows-latest`. |
| O42 | Ohne Fehler und Warnungen | PASS (macOS lokal, Windows über CI) | Siehe Prüfbefehle. Den einzigen roten Test (kb-models, H6) habe ich einzeln dreimal grün wiederholt. `pnpm e2e` ist lokal grün bis auf `bundle.spec.ts`, das wegen der lokalen pnpm-Fassung scheitert. In der CI ist e2e grün (187 passed). |
| O43 | README Windows-Fassung | NICHT TESTBAR – folgt mit B12/B15 (gebauter Teil PASS mit Mängeln) | Vorhanden: Backends, Verdrahtung, Laden/Entladen mit Wartezeit, Startfehler, Pfade, Threads, Beenden, Einzelinstanz, F-O15, Protokoll, ADR 0250. Es fehlen Installer, Laufzeiten, Signatur, Lizenzhinweise, Smoke-Test, Handbuch-Hinweise und Job-Objekt (offen benannt). Mängel: Die Aussage „die Datei mit `parse`“ ist falsch (O10). Die Sprache des Startdialogs ist als Ist-Stand beschrieben statt als Abweichung. |
| O43-mac | README macOS | NICHT TESTBAR – folgt mit B15 | |
| O44 | BERICHT | PASS (Stand Verdrahtung) | Gebautes, Stufe, Prüfläufe, CI mit Zeiten, Abhängigkeiten, Änderungen außerhalb von `app/` (ohne `docs/todo.md`, siehe O01), Kriterien-Stand, Entscheidungen, Anträge, Widersprüche, „nicht geprüft“ und die Liste für das Referenzgerät. Messwerte und Nachweise folgen mit B12/B14/B17. Der BERICHT beurteilt O10 und O14 nicht vollständig: Der fehlende Worker ist dort nicht geprüft. |
| O45 | Sprache, keine Pfade und Hinweise, UTF-8/LF | PASS | Alle 26 geänderten Dateien: kein BOM, kein CR. Suche nach `Claude\|Anthropic\|Copilot\|ChatGPT\|/Users/\|/home/\|C:\\Users\|/tmp/\|/private/` ergibt keinen Treffer. Bezeichner und Kommentare sind englisch, README und BERICHT deutsch. |
| O46 | Tor 2 (Windows) | ZURÜCKGESTELLT (Windows, ADR 0300) | |
| O46-mac | Abnahme Mac-Release | NICHT TESTBAR – folgt mit B12/B14 | |
| O51 | Anbieter für rustls | **FAIL** | `run()` ruft `install_crypto_provider()` als erste Zeile auf (gelesen). Der Test `tls_provider.rs` ruft aber die Funktion selbst auf, nicht den Start der App. Reproduktion G03: Die Zeile `install_crypto_provider();` aus `run()` entfernen, danach `cargo test -p ragoxide-app`. Alle Tests bleiben grün. Das Kriterium verlangt: „Ohne den Aufruf beim Start wird der Test rot.“ Erst ein leerer Rumpf der Funktion (G04) macht `a_client_configuration_builds_after_the_start` rot. `tls_provider_missing.rs` belegt nur, dass ohne Anbieter `builder()` abbricht. Vorschlag: den Aufruf in einen Pfad legen, den ein Test durchläuft (etwa in `wire` oder eine gemeinsame Startfunktion), oder den Test über diesen Pfad führen. Version `rustls` 0.23.46 mit `aws_lc_rs`, die Features stehen im BERICHT. |
| O52 | Schalter MCP | NICHT TESTBAR (Stufe 2 MCP, nicht Teil dieses Bauschritts) | |
| O53-mac | Menü und Tastenkürzel | NICHT TESTBAR – folgt mit B13 | nicht bearbeitet, das sagt auch der BERICHT |

### Festlegungen und genannte Abweichungen

- **F-O1:** PASS. `mock-backend` ist der einzige Weg zu `kb-core/mock` (O02). `tests/backend.rs` und `tests/shutdown.rs` haben `required-features`.
- **F-O2:** PASS. `wire` ist ohne Tauri-Typen gebaut, die Reihenfolge stimmt. Fehler in (1), (2), (4) und (5) beenden den Start. Fehlende Modelle beenden ihn nicht.
- **F-O3, F-O19:** PASS (O47). Der Tokenizer bleibt über Zähler und Chunker erhalten, wie vorgesehen.
- **F-O4:** PASS (O08, Logik).
- **F-O5, F-O5-mac:** FAIL, siehe O10 (Worker, Sprache).
- **F-O6, F-O6-mac:** PASS für den Datenordner.
- **F-O8:** PASS.
- **F-O9, F-O9-mac:** PASS für die Logik. Das Beenden läuft in `RunEvent::Exit`, blockierend auf dem Hauptthread, kein Thread der Laufzeit, höchstens 5 s. Schließen des letzten Fensters beendet die App, das entspricht der Empfehlung zu M9. Prozessebene: B13.
- **F-O14:** PASS. Die Variable wird lokal und in der CI gesetzt, sonst steht sichtbar „übersprungen: … braucht die Variable“ (`tests/common/mod.rs`).
- **F-O21:** PASS im Code, der Test ist schwach (O51).
- **Abweichung „Neuaufbau des Index vorgezogen“:** zulässig. F-O5 ordnet den Neuaufbau Stufe 2 zu, und die Verdrahtung ist mit echtem H Stufe 2. Ein Abbruch des Starts bei `EmbeddingMismatch` widerspräche F-O5. Das Verhalten ist geprüft: Umbenennen (G09) und neues Einlesen (P03). Testlücke H4: G02 (ohne `requeue_all`) bleibt in den Tests des Branches grün.
- **Abweichung „Sprache des Startdialogs“:** nicht zulässig ohne Entscheidung, siehe O10 FAIL 2. Für die Behebung braucht es keine neue Freigabe einer Abhängigkeit (O03 verlangt nur Begründung). Unter macOS liefert etwa `defaults read -g AppleLanguages` bzw. `CFLocale` die Sprache, ein Crate wie `sys-locale` geht für beide Plattformen. Zusätzlich sollten die Einstellungen gelesen werden, wenn der Speicher offen ist.
- **Abweichung „Mock-Backend im Bundle“:** zulässig nach ADR 0250 (b). Das Bundle, das die Tauri-CLI baut (`beforeBuildCommand` mit `TAURI_ENV_PLATFORM`), enthält das Mock-Backend nicht. Das ist nachgemessen: 370,83 kB statt 428,77 kB, ohne Fixture-Text. Ein schlichtes `pnpm build` behält es für die Bundle-Tests im Browser. Folge für B12: Das DMG muss über die Tauri-CLI gebaut werden, nicht über `pnpm build` plus `cargo build --features tauri/custom-protocol`, wie es der UI-Job der CI tut (H5).
- **Abweichung „Lage llama-server“:** für diesen Schritt zulässig, offen für B12. `Programs::in_folder` sucht `<Programmordner>/llama-server/llama-server`, in der `.app` also `Contents/MacOS/llama-server/llama-server`. F-O7-mac legt ihn nach `Contents/Resources/llama-server/`. B12 muss den Pfad anpassen. Bis dahin endet jede Frage in der gebauten App mit `generator`.

### Eigene Gegenproben

Jede Gegenprobe ändert eine Stelle in `app/src/` per `perl`. Danach lief `cargo test -p ragoxide-app --locked --no-fail-fast` (G10 mit `--features mock-backend`), anschließend `git checkout -- <datei>`. Während G01 bis G10 lagen meine Proben P01 bis P03 als `app/tests/zz_probe.rs` im Baum. Danach habe ich die Datei gelöscht. P02 ist in jedem Lauf rot (O10 FAIL 1) und ist unten nicht mitgezählt. Am Ende ist `git status` sauber.

| Nr. | Bruch | Ziel | Ergebnis |
|---|---|---|---|
| G01 | `Slot::acquire` baut direkt statt per `spawn_blocking` | O05, F-O3 | rot: `loading_does_not_block_the_only_executor_thread_and_builds_once` |
| G02 | Kein `requeue_all` nach `EmbeddingMismatch` | O10 [Stufe 2] | Tests des Branches grün (H4). Rot nur meine Probe `probe_rebuilt_index_reads_all_documents_again`. |
| G03 | Aufruf `install_crypto_provider()` aus `run()` entfernt | O51 | **grün** (FAIL O51) |
| G04 | Rumpf von `install_crypto_provider` leer | O51 | rot: `a_client_configuration_builds_after_the_start` |
| G05 | `IngestionParser` hält den Embedder nicht | O47, F-O19 | grün (H3) |
| G06 | Entladen trotz laufender Nutzung (`busy` ignoriert) | O47 | rot: `a_running_call_and_a_use_guard_keep_the_model` |
| G07 | `Wired::shutdown` lässt die Komponenten auf dem Executor fallen | F-O9, O05 | grün (H2) |
| G08 | Modellverwaltung direkt statt per `spawn_blocking` gebaut | O05 | grün, 167 Ticks bei 300 ms Blockade (H1) |
| G09 | Alten Index löschen statt umbenennen | F-O5 | rot: `an_index_of_another_embedding_is_renamed_and_built_again` |
| G10 | `Backend::shutdown` wartet nicht auf laufende Operationen | F-O9, O16 | rot: `shutdown_cancels_a_writing_answer_and_waits_for_it` |

### Eigene Proben

Alle drei Proben liefen über `wire` mit Testmanifest, Offline-Paket aus `common::test_models_in` und dem echten `target/debug/kb-parse-worker`. Die Datei war `Dokumente/pruefung.md` („# Prüfintervall … Elektrofachkraft …“).

| Nr. | Ablauf | Ergebnis |
|---|---|---|
| P01 | Bereitstellen (fast), Ordner anmelden, `sync(Normal)`, `list_documents`, `search("Elektrofachkraft")` | `Indexed { chunks: 1 }`, Treffer da, ohne Neustart (O09 Stufe 2) |
| P02 | wie P01, aber Worker-Pfad existiert nicht | `Failed { kind: Io, … cannot start worker … }`: **FAIL O10** (erwartet `parse`) |
| P03 | wie P01 mit Dimension 768, `shutdown`, neu verdrahten mit Dimension 512 (anderer Raum), `sync(Normal)`, `search` | Hinweis `IndexRebuilt`, Dokument neu eingelesen (`Indexed`), Treffer im neuen Index (O10 Stufe 2) |

### Hinweise (kein FAIL)

- **H1 Testlücke O05:** Baut man die Modellverwaltung direkt auf dem einzigen Executor-Thread (G08), bleibt `the_wiring_runs_beside_other_work_on_one_thread` grün. Die Ticks während des asynchronen Wartens auf den Speicher reichen für die Schwelle 40. Der Code ist richtig, nur der Test erkennt den Bruch nicht. Vorschlag: Ticks je Abschnitt zählen oder die Wartezeit des Speichers aus dem Test nehmen. Kleinere blockierende Aufrufe auf dem Executor sind `std::fs::rename` des Index und `hub.hardware()` (kurz).
- **H2 Testlücke F-O9:** Dass `Wired::shutdown` den Speicher außerhalb eines Executor-Threads fallen lässt, prüft kein Test (G07 grün). `the_app_starts…` öffnet den Speicher danach nur erneut, und das gelingt auch so.
- **H3 Entladen während des Abgleichs:** Nur das Umwandeln (`IngestionParser`) und die Aufrufe des Embedders halten ihn. Zwischen beiden liegt das Chunking. Praktisch ist das kurz, aber ungeschützt, und kein Test deckt den Halt durch den Parser (G05 grün).
- **H4 Testlücke Neuaufbau:** `an_index_of_another_embedding_is_renamed_and_built_again` prüft nicht, dass die Dokumente neu eingelesen werden (G02 grün). Meine Probe P03 wäre eine passende Ergänzung.
- **H5 Bundle in der CI:** Der UI-Job baut die App mit `cargo build --features tauri/custom-protocol` nach `pnpm build` und bettet damit ein Bundle mit Mock-Backend ein. Für die Prüfung der CI ist das richtig, für den Release-Bau (B12) nicht. Dort muss die Tauri-CLI bauen, oder `RAGOXIDE_MOCK_BACKEND=0` muss gesetzt sein.
- **H6 Neuer Flake in `kb-models`:** `construction::files_are_loaded_once_when_built` war im vollen Workspace-Lauf einmal rot. Die Datei `…/testdata/models/tiny-embedd/model.onnx_data` wurde nicht gefunden, der Pfad ist gekürzt. Vermutlich wechselt ein paralleler Test derselben Datei das Arbeitsverzeichnis (`snapshot(&cwd)`). Einzeln war der Test 3× grün. Er steht nicht in `docs/todo.md` und sollte dort aufgenommen werden.
- **H7 Protokoll bei Startfehler:** Die gebaute App schreibt vor und nach einem Startfehler in `logs/ragoxide.log` im Datenordner. Eine Prüfsumme über den ganzen Datenordner (O10, „keine geänderte Datei“) wäre dann nicht gleich. Die Tests über `wire` schreiben kein Protokoll. Vorschlag: Die Abnahme sollte klarstellen, dass das Protokoll ausgenommen ist.
- **H8 CI prüft `mock` nur für `-p ragoxide-app`:** Der Schritt „no mock of kb-core in the real app“ nimmt nicht den Aufruf des Installers mit `-p kb-parse` (und in Stufe 2 `-p kb-mcp`). Heute ist das Ergebnis gleich. Für B12 sollte der Schritt den Bauaufruf des DMG übernehmen (O02).

### Nicht geprüft

- Alles mit gebauter `.app` oder DMG: Fenster-Zeit, Einzelinstanz mit zwei Prozessen, ⌘Q, Abmelden, `kill -9`, Prozessliste, Startdialog und Ausgangscode, Temp-Ordner, Menü, Gatekeeper, Netz. Das folgt mit B12/B13/B14.
- Messkriterien (O19-mac, O20-mac, O48-mac) auf dem M6: B17.
- Echte Modelle (O39, Teile von O09, O12, O40): Die Variablen sind nicht gesetzt.
- MCP (O52, F-O22): nicht Teil dieses Bauschritts.
- Windows lokal: nur über die CI-Läufe 51055135514 und 51050269408. Nur unter Windows prüfbare Kriterien sind ZURÜCKGESTELLT (ADR 0300).
- Die Gegenproben des BERICHTS (`spawn_blocking` in `Slot::acquire`, `tls_provider_missing`) habe ich mit G01 und G04 unabhängig wiederholt, mit demselben Ergebnis.

## Zweiter Durchgang (2026-12-22)

- Commit/Bereich: Branch `paket-o-app`, Kopf `cf6fd0e`. Die Nacharbeit besteht aus `a299b38` (Merge von `origin/main` bis `8f9a4aa`, mit ADR 0312), `be1dd25` (`kb-parse`, Feature `docling`), `5c8d944` (Nacharbeit 1) und `cf6fd0e` (Test der größten Länge nur außerhalb von Windows). Der Branch enthält `origin/main` vollständig. Maßgeblich ist `git diff origin/main...HEAD`.
- Prüfort wie im ersten Durchgang. Fremdlast: Last-Mittel 4 bis 6, gegen Ende bis 60 bei 12 Kernen (andere Sitzungen).
- Gesamtergebnis: **PASS.** Die vier FAILs des ersten Durchgangs (O10, O12, O40, O51) sind behoben, jede Behebung macht meine Gegenprobe rot. Die Testlücken H1, H2 und H4 sind geschlossen. H3 ist bis auf den Halt durch den Chunker geschlossen, der ungetestet bleibt (H9). Kein Kriterium ist FAIL. Die Einstufungen NICHT TESTBAR und ZURÜCKGESTELLT des ersten Durchgangs gelten unverändert, dazu kommt der Windows-Teil von O40. `ui/` ist seit dem ersten Durchgang unverändert (`git diff e91e1f2..HEAD -- ui` ist leer), deshalb gelten dessen UI-Ergebnisse weiter.

### Prüfbefehle

| Befehl | Ergebnis |
|---|---|
| `cargo fmt --all --check` | Exit 0 |
| `cargo clippy --workspace --all-targets --locked -- -D warnings`, dasselbe mit `--all-features` | je Exit 0 |
| `cargo clippy -p ragoxide-app --all-targets [--features mock-backend] --locked -- -D warnings` | je Exit 0 |
| `cargo clippy -p kb-parse --no-default-features --all-targets --locked -- -D warnings` | Exit 0 (Bau von A ohne docling.rs) |
| `cargo test -p kb-parse --locked` (nur dieses Paket, Standard-Features) | Exit 0, 98 passed, 0 failed |
| `cargo build -p kb-llm --bin kb-llm-fake-server -p kb-parse --bin kb-parse-worker`, danach `cargo test --workspace --locked --no-fail-fast` mit `RAGOXIDE_TEST_FAKE_LLAMA_SERVER` und `RAGOXIDE_TEST_PARSE_WORKER` | 1.057 passed, 1 failed, 4 ignored. Rot war `kb-mcp --test stdio` mit `j33_both_versions_over_the_program_and_the_socket` (`exit.took < 1 s`, gemessen 2,57 s unter Last). Einzeln dreimal wiederholt: 3× 12/12 grün. Der Test kommt mit B9 aus `main`, `kb-mcp` ist auf dem Branch nicht geändert (H10). Alle Tests von `kb-parse` und `ragoxide-app` sind grün, keiner der App ist übersprungen. |
| `cargo test -p ragoxide-app --features mock-backend --locked` | Exit 0, 63 passed |
| `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked` | Exit 0 |
| `cargo deny check` | Exit 0: advisories ok, bans ok, licenses ok, sources ok. `sys-locale` 0.3.2 steht unter MIT OR Apache-2.0. |
| `cargo tree -p ragoxide-app -e normal -i docling-pdf` | „did not match any packages“ (leer). `-i ort` nennt nur noch `kb-models`. |
| `cargo tree -p ragoxide-app -p kb-parse -p kb-mcp -e normal,features -i kb-core` | 0 × `mock` |
| Programmdatei `target/debug/ragoxide` des echten Baus | 0 Treffer für `docling_pdf`/`docling-pdf` und für den Mock-Text |
| `gh run view 51092240793` (Kopf `cf6fd0e`) | `success`. Check-Job 30:14 min, UI-Job 12:55 min. Im Log ist der Schritt „no mock of kb-core and no docling.rs in the real app“ grün, `RAGOXIDE_TEST_PARSE_WORKER` ist gesetzt. `tests\ingestion.rs` hat 4 Tests, alle ok, keiner übersprungen. e2e: 187 passed, 2 skipped. |
| `gh run view 51068036278` (`5c8d944`) | `failure`, behoben durch `cf6fd0e`: Unter Windows öffnet der Index einen Datenordner der größten Länge nicht (siehe O40) |
| Vergleich `main` für O41 | `main` ist durch die Tests von B9 selbst langsamer geworden: `8f9a4aa` 32:03 min, `a02f4c0` 39:45 min Wandzeit. Der Branch enthält diesen Stand und braucht 30:14 min. Eine Mehrzeit durch O ist nicht messbar, sicher unter +10 min. |

### Kriterien (nur Änderungen gegenüber dem ersten Durchgang)

| ID | Ergebnis | Nachweis |
|---|---|---|
| O01 | PASS (Vermerk) | Neu außerhalb von `app/` ist `kb-parse/` (`Cargo.toml`, `README.md`, `src/convert/mod.rs`, `src/worker.rs`). Grundlage ist ADR 0312, Status „vorgeschlagen“, Freigabe durch den Koordinator. Der BERICHT nennt die Änderung. Kein Testcode von A ist geändert, die Änderungen an `kb-parse/tests` stammen aus `main` (B3/B4). **Vermerk:** Bestätigt der Inhaber ADR 0312 nicht, verstößt die Änderung an `kb-parse/` gegen „Verzeichnis“. Die Commits an `docs/todo.md` sind unverändert, siehe erster Durchgang. Es sind keine neuen dazugekommen. |
| O03 | PASS | neu: `sys-locale =0.3.2` (Zweck und Lizenz in README und BERICHT); `tokio` zusätzlich mit Feature `fs`; deny grün |
| O05 | PASS | H1 ist geschlossen: `the_wiring_runs_beside_other_work_on_one_thread` zählt die Ticks je Abschnitt. G19 (Modellverwaltung direkt gebaut) macht ihn jetzt rot. |
| O09 | PASS | wie im ersten Durchgang. Das Einlesen nach dem Bereitstellen ohne Neustart ist jetzt im Branch getestet (`after_rebuilding_the_index_every_document_is_read_in_again`, erster Teil, mit echtem Worker). |
| O10 | **PASS** (Dialog und Ausgangscode des Prozesses NICHT TESTBAR – folgt mit B13) | FAIL 1 ist behoben: `IngestionParser` prüft vor jedem Aufruf, ob der Worker vorhanden ist, und meldet sonst `Error::Parse` („the parse worker … is missing“). Test `a_missing_parse_worker_fails_the_file_with_parse`, G12 macht ihn rot. Eine unlesbare Datei bleibt `io`. FAIL 2 ist behoben: Schlägt der Start nach dem Öffnen des Speichers fehl, liest `wire` die Einstellungen (`error.language`). Sonst gilt `sys-locale` (`get_locale`, unter macOS `CFLocaleCopyPreferredLanguages` laut Quelltext 0.3.2, ohne `LANG`). `en…` wird Englisch, alles andere Deutsch. Tests `the_start_dialog_speaks_the_language_of_the_settings` (G13 macht ihn rot) und `locales_map_to_the_languages_of_the_app`. Den Teil [Stufe 2] (Neu-Einlesen nach `EmbeddingMismatch`) deckt jetzt der Branch ab (`after_rebuilding_the_index_every_document_is_read_in_again`, G20 macht ihn rot). Das Protokoll unter `logs/` ist laut README von „keine geänderte Datei“ ausgenommen (H7 als Vorschlag an die Abnahme im BERICHT). |
| O12 | **PASS** (Test mit PDF NICHT TESTBAR, echte Modelle; O12-mac NICHT TESTBAR – folgt mit B12) | Mit ADR 0312 hat `kb-parse` das Feature `docling` (Standard an), die App bindet `kb-parse` mit `default-features = false` ein. `cargo tree -p ragoxide-app -e normal -i docling-pdf` ist leer. ONNX Runtime kommt nur noch über `kb-models` (Embedder, gewollt). Die Programmdatei enthält keine Zeichenfolge von docling-pdf. Die Tests von A sind mit Standard-Features unverändert grün (98, `-p kb-parse` allein) und ohne Feature clippy-sauber. Die CI prüft das. Hinweis H11 zum Bauaufruf des DMG. |
| O40 | **PASS** (macOS; Windows-Teil ZURÜCKGESTELLT (Windows, ADR 0300); PDF-Teil NICHT TESTBAR) | `wire` prüft vor dem Anlegen eines Ordners die Länge des absoluten Datenordners gegen `paths::max_data_dir_chars(manifest)`, berechnet aus der längsten Datei unter `models/partial files/<id>/`. Darüber kommt `DataFolderTooLong { length, max }` mit Code 18 und einer Meldung mit beiden Zahlen (DE/EN). Größte zulässige Länge mit dem heutigen `models.toml`: 183 Zeichen (Unit-Test, selbst ausgegeben). Test `a_data_folder_over_the_path_limit_ends_the_start_with_its_own_message`: `max + 1` endet mit eigener Meldung, nichts wird angelegt. Genau `max` startet, und die Modellverwaltung nimmt alle Modelldateien an. G14 (Grenze um 1 verschoben) und G15 (keine Prüfung) machen ihn rot. Windows-Rest: Dort öffnet LanceDB einen Datenordner von 183 Zeichen nicht (CI-Lauf 51068036278, `IndexUnreadable`). Die genannte größte Länge stimmt unter Windows also nicht, und ein Datenordner zwischen der wahren Grenze des Index und 183 endet dort mit der allgemeinen Meldung „Index unlesbar“ statt mit der eigenen. Das ist nur unter Windows prüfbar und offen benannt (BERICHT, Vorschlag für `docs/todo.md`), deshalb ZURÜCKGESTELLT. Hinweis H12 zur Prüfsummen-Datei von `kb-hub`. |
| O41 | PASS (Release-Workflow NICHT TESTBAR – folgt mit B12) | siehe Prüfbefehle |
| O43 | NICHT TESTBAR – folgt mit B12/B15 (gebauter Teil PASS) | Die Mängel des ersten Durchgangs sind behoben: Das README nennt `parse` für den fehlenden Worker samt Prüfung in `IngestionParser`, die Sprache des Dialogs über Einstellungen und `sys-locale`, Code 18 und die Ausnahme des Protokolls. |
| O44 | PASS (Stand Verdrahtung) | Der BERICHT hat einen Abschnitt „Nacharbeit 1“ je Punkt mit Gegenprobe, nennt `kb-parse/` unter den Änderungen außerhalb von `app/` und hat Vorschläge für `docs/todo.md`, statt sie zu committen. |
| O47 | PASS | H3 ist geschlossen für den Parser: `parsing_for_ingestion_keeps_the_embedder`, G16 macht ihn rot. Den Halt durch den Chunker (`LazyChunker::chunk`) deckt kein Test (G17 bleibt grün, H9). |
| O51 | **PASS** | Der Aufruf steht jetzt als Schritt (0) in `wiring::wire`, den `run` über `start` nutzt. `tests/tls_provider.rs` startet über `wire` und baut danach `ClientConfig::builder()` ohne Anbieter. Gegenprobe G11 (Aufruf aus `wire` entfernt) macht ihn rot. Damit ist die verlangte Gegenprobe „ohne den Aufruf beim Start wird der Test rot“ erfüllt. Hinweis: Im Bau mit `mock-backend` läuft `wire` nicht, dort setzt niemand einen Anbieter. Der Bau mit dem Feature wird nie ausgeliefert (F-O1), deshalb ist das kein Befund. |
| F-O9 | PASS (Logik) | H2 ist geschlossen: `the_end_frees_the_store_off_the_executor_thread` prüft auf einer Laufzeit mit einem Thread, dass der Speicher beim Beenden und nach einem Startfehler außerhalb des Executors fällt. G18 macht ihn rot. |

Alle übrigen Kriterien sind wie im ersten Durchgang bewertet, der Code dazu ist unverändert. O08, O11-mac, O15-mac bis O18-mac, O53-mac, O19-mac, O20-mac und O48-mac sowie die Paketierungskriterien bleiben NICHT TESTBAR (B12/B13/B14/B15/B17). Die nur unter Windows prüfbaren Kriterien bleiben ZURÜCKGESTELLT. O39 und O52 bleiben NICHT TESTBAR.

### Eigene Gegenproben

Jede Gegenprobe ändert eine Stelle per `perl`. Danach lief `cargo test -p ragoxide-app --locked --no-fail-fast` mit `RAGOXIDE_TEST_FAKE_LLAMA_SERVER` und `RAGOXIDE_TEST_PARSE_WORKER`, anschließend `git checkout -- <datei>`. Am Ende ist `git status` sauber.

| Nr. | Bruch | Ziel | Ergebnis |
|---|---|---|---|
| G11 | `crate::install_crypto_provider()` aus `wire` entfernt | O51 | rot: `a_client_configuration_builds_after_the_start` |
| G12 | Prüfung des Workers in `IngestionParser` abgeschaltet | O10 | rot: `a_missing_parse_worker_fails_the_file_with_parse` |
| G13 | Einstellungen beim Startfehler nicht gelesen (`language = None`) | O10, F-O5 | rot: `the_start_dialog_speaks_the_language_of_the_settings` |
| G14 | Grenze um 1 verschoben (`length > max + 1`) | O40 | rot: `a_data_folder_over_the_path_limit_ends_the_start_with_its_own_message` |
| G15 | Längenprüfung abgeschaltet | O40 | rot: derselbe Test |
| G16 | `IngestionParser` hält den Embedder nicht (wie G05) | O47, H3 | rot: `parsing_for_ingestion_keeps_the_embedder` |
| G17 | `LazyChunker` hält den Embedder nicht | O47, H3 | **grün** (H9) |
| G18 | `Wired::shutdown` lässt auf dem Executor fallen (wie G07) | F-O9, H2 | rot: `the_end_frees_the_store_off_the_executor_thread` |
| G19 | Modellverwaltung direkt gebaut (wie G08) | O05, H1 | rot: `the_wiring_runs_beside_other_work_on_one_thread` |
| G20 | kein `requeue_all` (wie G02) | O10, H4 | rot: `after_rebuilding_the_index_every_document_is_read_in_again` |

### Hinweise (kein FAIL)

- **H9 Halt durch den Chunker ungetestet:** `LazyChunker::chunk` hält seit der Nacharbeit den Embedder. Das schließt die Lücke zwischen Umwandeln und Einbetten aus H3, kein Test deckt es aber (G17 grün). Vorschlag: ein Test wie `parsing_for_ingestion_keeps_the_embedder` mit langsamem Zähler.
- **H10 Neuer Flake in `kb-mcp`:** `stdio::j33_both_versions_over_the_program_and_the_socket` war im vollen Lauf unter Last rot (2,57 s statt < 1 s bis zum Ende nach stdin). Einzeln war der Test 3× grün. Er kommt aus `main` (B9) und hat nichts mit O zu tun. Er steht nicht in `docs/todo.md`.
- **H11 Bauaufruf des DMG (B12):** Mit `cargo tree -p ragoxide-app -p kb-parse -e normal -i docling-pdf` ist docling.rs wieder in der App. Die Features werden innerhalb eines Aufrufs vereinigt, und der Worker braucht `docling`. Der Bau des DMG muss App und Worker deshalb in getrennten Cargo-Aufrufen bauen. Auch die Prüfung nach O02 („genau der Aufruf, mit dem der Installer gebaut wird“) und der CI-Schritt gelten nur für `-p ragoxide-app` allein. Dazu: Der CI-Schritt wertet jeden Fehler von `cargo tree` als „nicht eingebunden“. Ein anderer Fehler, etwa im Netz oder beim Lock, ließe ihn still grün.
- **H12 Prüfsummen-Datei:** Neben einer Teil-Datei legt `kb-hub` `<Teil-Datei> sha256` an, 7 Zeichen länger, die `max_data_dir_chars` nicht mitzählt. Unter macOS ist das ohne Folge, weil die Grenze von 259 Zeichen dort nur eine Regel von `kb-hub` ist. Unter Windows kann diese Datei bei genau `max` über die Grenze der Win32-Pfade gehen. Der BERICHT nennt es als Hinweis an D. Es gehört zum Windows-Rest von O40.
- H1 bis H4 sind geschlossen, H3 bis auf H9. H5 (Bundle mit Mock nur bei Bau ohne Tauri-CLI) und H8 (CI-Prüfung nur für `-p ragoxide-app`, siehe H11) bleiben für B12 offen. H6 (Flake `kb-models`) und H7 (Protokoll) stehen als Vorschläge für `docs/todo.md` bzw. die Abnahme im BERICHT.

### Nicht geprüft

- Wie im ersten Durchgang: alles mit gebauter `.app` oder DMG (B12/B13/B14), die Messungen (B17), echte Modelle, MCP und Windows lokal.
- Unter Windows die wahre größte Länge des Datenordners für den Index (O40, Windows-Rest).
- Playwright lokal habe ich nicht wiederholt, weil `ui/` unverändert ist. In der CI ist e2e grün (51092240793: 187 passed, 2 skipped).

## Mac-Nacharbeit B13 (2026-12-23)

- Commit/Bereich: Branch `mac-app-lifecycle`, Kopf `0d27f4e` (Commits `cfb77cf`, `810ca10`, `2bc8ba5`, `0d27f4e`) auf `main` `6928237`. Maßgeblich ist `git diff origin/main...origin/mac-app-lifecycle`: nur `app/` (`src/lib.rs`, `src/menu.rs`, `src/i18n.json`, `tests/menu.rs`, `tests/wiring.rs`, `scripts/check-lifecycle-macos.sh`, `README.md`, `BERICHT.md`). `Cargo.lock` ist unverändert. `main` ist seitdem weiter (B5/B6 `kb-llm` mit Metal und Wächter), das ist nicht im Branch.
- Prüfort: MacBook Pro M6, macOS 27.2.1, eigener Worktree. Fremdlast durch andere Sitzungen: Last-Mittel bis 36 bei laufenden Tests. Der Bildschirm war gesperrt (`loginwindow` vorn), Bedienungshilfen-Rechte fehlen (`osascript` an System Events: Fehler -1719).
- Gesamtergebnis: **PASS.** Kein Kriterium ist FAIL. Die Panik beim Beenden ist behoben, Test und Gegenprobe (Unit-Test und gebaute App) bestätigen das. Die Aussage zu `ExitRequested` stimmt mit dem Quelltext von tao 0.37.2 und tauri-runtime-wry 2.12.3 überein. Was Tastendrücke, Klicks, einen sichtbaren Bildschirm, echtes Abmelden, Modelle oder den Bau von B12 braucht, ist NICHT TESTBAR und unten für den Inhaber aufgeführt.

### Prüfbefehle

| Befehl | Ergebnis |
|---|---|
| `cargo fmt --all --check` | Exit 0 |
| `cargo clippy --workspace --all-targets --locked -- -D warnings`, dasselbe mit `--all-features` | je Exit 0 |
| `cargo clippy -p ragoxide-app --all-targets [--features mock-backend] --locked -- -D warnings` | je Exit 0 |
| `cargo build -p kb-llm --bin kb-llm-fake-server -p kb-parse --bin kb-parse-worker`, danach `cargo test --workspace --locked --no-fail-fast` mit `RAGOXIDE_TEST_FAKE_LLAMA_SERVER` und `RAGOXIDE_TEST_PARSE_WORKER` | 1.060 passed, 2 failed, 4 ignored. Rot waren `kb-models --test embedder` `c35_unusual_text_does_not_panic` (`all_time < small_time * 20`, Zeitmessung unter Last) und `kb-models --test reranker` `c26_cancel_before_and_during_rerank` (Rerank fertig vor dem Abbruch; in `docs/todo.md` als zeitabhängig bekannt). Einzeln je 3× wiederholt: 6× grün. `kb-models` ist auf dem Branch nicht geändert (H17). Alle Tests von `ragoxide-app` sind grün, darunter die neuen: `tests::the_end_waits_on_the_runtime_from_a_thread_outside_it`, `the_end_releases_the_answer_model_and_its_server`, `the_menu_has_about_quit_and_the_editing_actions`, `every_text_of_the_menu_comes_from_i18n_in_its_language`. |
| `cargo test -p ragoxide-app --features mock-backend --locked` | Exit 0, 67 passed |
| `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked` | Exit 0 |
| `pnpm tauri build --debug --bundles app --config '{"bundle":{"active":true}}'` (in `ui/`, pnpm 12.6.0 nach `packageManager`) | Exit 0, `target/debug/bundle/macos/RagOxide.app` (459 MiB, Debug, ohne Modelle, ohne `kb-parse-worker` und `llama-server` im Bundle, das ist B12). Kein DMG. |
| `app/scripts/check-lifecycle-macos.sh <RagOxide.app> <Ordner>` | 3 Läufe, Ergebnis unter „Gebaute App“. Lauf 2 brach in Schritt 4 ab (H16), Läufe 1 und 3 vollständig. |
| `gh run view 51278972499` (Kopf `2bc8ba5`) | `success` im 2. Versuch. Versuch 1: Check-Job rot in `kb-llm --test lifecycle` `the_old_server_ends_before_the_new_one_starts` (`lifecycle.rs:527`), bekannt als V7. UI-Job grün. Clippy unter Windows grün, der `dead_code`-Fehler aus 51277163736 ist mit `2bc8ba5` behoben. |
| `gh run view 51284625945` (Kopf `0d27f4e`) | `success` erst im **3.** Versuch. Versuche 1 und 2: Check-Job rot in `kb-hub --test concurrency` `when_the_last_waiting_call_cancels_the_transfer_ends_within_a_second` (`concurrency.rs:468`, `Option::unwrap()` auf `None`: die Teil-Datei war 600 ms nach dem ersten Abbruch nicht lesbar). UI-Job jeweils grün. `kb-hub` ist auf dem Branch nicht geändert. Der Test steht nicht in `docs/todo.md` (H17). Der BERICHT nennt diesen Lauf nicht, er lief erst nach dem Commit des BERICHTS. |

### Quelltext tao und Tauri (Aussage des Baus zu F-O9-mac)

Geprüft in `~/.cargo/registry` mit den Fassungen aus `Cargo.lock` (tao 0.37.2, tauri 2.12.5, tauri-runtime-wry 2.12.3, tauri-plugin-single-instance 2.5.5):

- tao registriert im App-Delegate nur `applicationWillTerminate:` (`platform_impl/macos/app_delegate.rs:62`), kein `applicationShouldTerminate:` (kein Treffer im ganzen `src/`). AppKit beendet ⌘Q, den vordefinierten Eintrag „Beenden“ (`terminate:`), „Beenden“ im Dock und die Quit-Aufforderung beim Abmelden deshalb immer sofort (`NSTerminateNow`). `application_will_terminate` ruft `AppState::exit()` (`app_delegate.rs:130`), das `Event::LoopDestroyed` auslöst (`app_state.rs:271-281`). tauri-runtime-wry macht daraus `RunEvent::Exit` (`lib.rs:4131`). Danach beendet AppKit den Prozess.
- `RunEvent::ExitRequested` entsteht in tauri-runtime-wry nur an zwei Stellen: wenn das letzte Fenster zerstört ist (`lib.rs:4256-4268`, `code: None`) und bei `Message::RequestExit` aus `AppHandle::exit` (`lib.rs:4300-4310`, `code: Some`). **Die Aussage des Baus stimmt:** Bei ⌘Q, Menü, Dock und Abmelden kommt nur `Exit`, ohne `ExitRequested`. Die gebaute App bestätigt es: Das Protokoll zeigt nach dem Beenden über `NSRunningApplication.terminate` nur `shutdown done`, kein `exit requested`.
- In `App::run` (tauri `app.rs:1448-1452`) läuft bei `Exit` erst der Handler der App (`shutdown`), danach `cleanup_before_exit` (Ressourcen leeren, damit auch das Entfernen des Sockets der Einzelinstanz). Eine Panik in `shutdown` verhindert deshalb das Aufräumen, wie der Bau beschreibt.
- **Folgen für F-O9-mac:** Der verlangte Ablauf (abbrechen, warten, freigeben, enden) ist erfüllt, weil alle Wege in `RunEvent::Exit` → `shutdown` enden. Die Annahme der Abnahme („kommt in Tauri als `RunEvent::ExitRequested` an“) ist falsch und sollte berichtigt werden, wie der BERICHT vorschlägt. Weitere Folgen: (a) Beim Beenden über macOS kann die App nichts aufhalten oder nachfragen (`prevent_exit` wirkt nur bei `ExitRequested`). Mit ADR 0310 ist das gewollt. Eine spätere Rückfrage („Antwort läuft noch, wirklich beenden?“) bräuchte ein eigenes `applicationShouldTerminate`. (b) `shutdown` blockiert in `applicationWillTerminate` den Hauptthread bis zu 5 s, solange ist das Fenster eingefroren (H15). (c) Beim Abmelden gilt die Frist von macOS für das Beenden von Apps. Unter 5 s ist sie nach eigener Kenntnis eingehalten, gemessen ist das nicht. (d) `NSSupportsSuddenTermination` steht nicht in der `Info.plist` der gebauten App, macOS beendet sie beim Abmelden also nicht ohne Aufforderung.

### Kriterien

| ID | Ergebnis | Nachweis |
|---|---|---|
| F-O5-mac | **PASS** (Dialogtext, Sprache im Dialog und Ausgangscode nach dem Klick NICHT TESTBAR) | Sprache wie im zweiten Durchgang (Einstellungen, sonst `sys-locale`). Eigene Probe P04 mit gebauter App: HOME so gewählt, dass der Datenordner 281 Zeichen hat. Ergebnis: Protokoll `start failed: DataFolderTooLong { length: 281, max: 183 }`, ein Fenster auf dem Bildschirm (Ebene 0), im Datenordner nur `logs/`, keine Datenbank und kein Index. Das Beenden über die Aufforderung von macOS während des Dialogs ergibt `shutdown done after 0 ms`, der Socket ist entfernt. Den Dialog zu lesen und zu bestätigen braucht einen sichtbaren Bildschirm und einen Klick. |
| F-O6-mac | PASS | Datenordner der gebauten App: `index/`, `library.sqlite`, `library.sqlite-journal` (0 Byte), `logs/`, `work/` unter `<HOME>/Library/Application Support/dev.kerker.ragoxide`. `work/` liegt im selben Ordner wie `models/` (dasselbe Volume). `models/` legt die App ohne Download nicht an. Orte der WKWebView wie im BERICHT, selbst gesehen: `~/Library/WebKit/dev.kerker.ragoxide` (11 Dateien), `~/Library/Caches/dev.kerker.ragoxide` (2), in `DARWIN_USER_CACHE_DIR` `com.apple.WebKit.GPU+ragoxide-…` (2) und leere Ordner, in `DARWIN_USER_TEMP_DIR` vier leere Ordner. Die `.app` bleibt unbeschrieben (SHA-256 aller Dateien vorher = nachher). |
| F-O9-mac | **PASS** (echtes Abmelden, ⌘Q als Tastendruck und Schließen per Klick NICHT TESTBAR) | Alle Wege enden in `RunEvent::Exit` → `shutdown` (Quelltext oben). Die Panik ist behoben: `finish_within` legt den Timer in `block_on` an. Test `the_end_waits_on_the_runtime_from_a_thread_outside_it` läuft auf einem Thread ohne Laufzeit. G21 und G22 machen den Fehler sichtbar. Gebaute App über `NSRunningApplication.terminate` (dieselbe Quit-Aufforderung wie ⌘Q, Menü, Dock und Abmelden): 9 Mal beendet (im Skript nach 83 bis 140 ms ohne Prozess), jedes Mal `shutdown done after 0–1 ms`, Socket entfernt. Die Freigabe des Antwortmodells samt Server deckt `the_end_releases_the_answer_model_and_its_server` (G23). Der Ablauf mit laufender Antwort und laufendem Abgleich ist in `tests/shutdown.rs` geprüft (Prüfung F-O9, Durchgänge 1 und 2). |
| F-O10-mac | PASS (App-Teil; Wirkung in der gebauten App NICHT TESTBAR) | Die App hat keinen eigenen Mechanismus, das verlangt das Kriterium auch nicht, wenn F und A ihn liefern. Der Wächter von `llama-server` (B6) ist seit `5a21362` auf `main`, aber nicht im Branch. Der Worker (B4) ist auf `main`. In der gebauten App laufen weder Server noch Worker (keine Modelle, Programme nicht im Bundle, B12). |
| O11-mac | PASS für den geprüften Teil (`codesign` NICHT TESTBAR, folgt mit B12; [Stufe 2] NICHT TESTBAR) | Nach 3 Läufen: Neues liegt nur im Datenordner, im `$TMPDIR` der App liegt nach dem Ende nichts (0 Einträge), sonst nur an den genannten Orten der WKWebView. Unter HOME außerhalb des Datenordners entstehen nur die Elternordner. Die `.app` ist unverändert. `codesign --verify --deep --strict` meldet beim Debug-Bau schon vor dem Lauf „code has no resources but signature indicates they must be present“ (nur vom Linker signiert). Das ist keine Änderung durch die App, für die Prüfung braucht es aber den ad-hoc signierten Bau von B12. |
| O15-mac | **PASS** („Fenster nach vorn“ NICHT TESTBAR) | In 3 Läufen ergaben `open -n`, `open` (wie ein Doppelklick) und der Aufruf der Programmdatei je genau einen Prozess und keinen neuen Start im Protokoll, also keine zweite Datenbank und keinen zweiten Index. Die Programmdatei endete mit Code 0, wie O15 verlangt. Der Vordergrund war wegen des gesperrten Bildschirms nicht messbar (`loginwindow` vorn). Der Code ruft `unminimize`, `show` und `set_focus`. |
| O16-mac | PASS für den geprüften Teil (Lage mit Download und Antwort, ⌘Q als Tastendruck und Schließen des letzten Fensters NICHT TESTBAR) | Beenden über die Aufforderung von macOS in unter 150 ms, danach kein Prozess der App (`pgrep`). Ohne Modelle laufen weder `llama-server` noch `kb-parse-worker`. Das Fortsetzen des Downloads gehört zu `kb-hub` und ist in der gebauten App nicht prüfbar (kein Release `models-1`). Das Schließen des letzten Fensters (`ExitRequested { code: None }` → `Exit`) ist nur am Quelltext geprüft. Unverändertes Verhalten von Tauri nach ADR 0310. |
| O17-mac | PASS für den geprüften Teil (echtes Abmelden NICHT TESTBAR, [Stufe 2] NICHT TESTBAR) | Die Aufforderung zum Beenden über `NSRunningApplication.terminate` ist gleichwertig mit `tell application … to quit` und dem, was `loginwindow` beim Abmelden schickt. Die App endet geordnet. Beim nächsten Start gibt es keine Fehler- oder Rollback-Meldung (Protokoll: nur `start`, `ready`, `shutdown done`), kein Prozess bleibt liegen. Echtes Abmelden hätte die Sitzungen anderer Agenten beendet. |
| O18-mac | PASS für den App-Teil (Ende von Server und Worker NICHT TESTBAR; [Stufe 2] NICHT TESTBAR) | Eigene Probe P05: 10× Start, `kill -9`, Neustart mit derselben Programmdatei und demselben Datenordner. Ergebnis: 11 Starts, 11× `ready`, kein `start failed`, keine Panik. Der verwaiste Socket wird beim nächsten Start ersetzt, zum Schluss endet die App geordnet. Dazu kommen die Läufe des Skripts mit `kill -9` (2×). Das Ende von Server und Worker nach `kill -9` liegt bei B4/B6 (F-O10-mac). |
| O53-mac | PASS für Aufbau und Texte (Wirkung von ⌘C, ⌘V, ⌘X, ⌘A und ⌘Z NICHT TESTBAR) | `menu.rs` baut die Einträge nur aus `PredefinedMenuItem` (Über mit Name und Version, Dienste, Ausblenden, Andere ausblenden, Alle einblenden, Beenden; Widerrufen, Wiederholen, Ausschneiden, Kopieren, Einsetzen, Alles auswählen; Im Dock ablegen, Zoomen, Fenster schließen). Damit gehen die Standardaktionen (`copy:`, `paste:` …) über die Responder-Kette an die WebView. „Fenster“ hat `WINDOW_SUBMENU_ID`. `enable_macos_default_menu(false)` ersetzt das englische Standardmenü. Die Texte kommen aus `i18n.json`, beim Start in der Sprache des Systems, danach in der Sprache der Einstellungen (bereit, `settings_changed`). Neu gebaut wird nur bei einem Wechsel der Sprache (`Shown`, plattformneutral seit `2bc8ba5`). Die Tests `tests/menu.rs` prüfen Aufbau und Texte in beiden Sprachen. Das Menü in der gebauten App zu sehen und die Kürzel zu drücken braucht Bedienungshilfen-Rechte oder einen Menschen. |
| O43-mac | PASS für die Abschnitte von B13 (Rest folgt mit B12/B15) | Das README beschreibt jetzt Beenden je Weg (Tabelle, stimmt mit dem Quelltext überein), Menü, Einzelinstanz mit Socket und das Prüfskript. |
| O44 | PASS | Der BERICHT hat den Abschnitt „Nacharbeit B13“ mit Quelltextbefund, gefundenem Fehler samt Gegenprobe, Ergebnissen der gebauten App, Stand je Kriterium, Entscheidungen, Vorschlägen für `docs/todo.md` (nicht committet) und Prüfläufen. |
| O45 | PASS | Bezeichner, Kommentare und Skript sind englisch, die Ausgaben des Skripts, README und BERICHT deutsch. Im Repo stehen keine Pfade des Rechners: Das Skript ermittelt sie zur Laufzeit, der BERICHT nennt `<…>`. |

### Eigene Gegenproben

Jede Gegenprobe ändert eine Stelle per `perl`, danach `git checkout -- <datei>`. Am Ende ist `git status` sauber.

| Nr. | Bruch | Ziel | Ergebnis |
|---|---|---|---|
| G21 | `finish_within` in der alten Form: `block_on(tokio::time::timeout(limit, work)).is_ok()` | F-O9-mac | rot: `the_end_waits_on_the_runtime_from_a_thread_outside_it`, Panik „there is no reactor running, must be called from the context of a Tokio 1.x runtime“ (`lib.rs:240`) |
| G22 | wie G21, als gebaute App (Programmdatei direkt gestartet, HOME und TMPDIR im Prüfordner), beendet über `NSRunningApplication.terminate` | F-O9-mac, O16/O17-mac | Protokoll `panic at app/src/lib.rs:240`, kein `shutdown done`, Ausgangscode 101, Socket `/tmp/dev_kerker_ragoxide_si.sock` bleibt liegen. Mit dem Stand des Branches dagegen `shutdown done`, Code 0, Socket entfernt. Der Fehler und die Behebung sind damit in der gebauten App belegt. |
| G23 | `std::mem::forget(self.generator.clone())` in `Wired::shutdown` | F-O9, O16-mac | rot: `the_end_releases_the_answer_model_and_its_server` („the answer model is still held after the end“). Danach lief kein Ersatzserver mehr (`ps`). |

### Hinweise (kein FAIL)

- **H13 Socket der Einzelinstanz im gemeinsamen `/tmp`:** Das Plugin legt `/tmp/dev_kerker_ragoxide_si.sock` mit dem umask des Benutzers an. Gemessen: `srwxr-xr-x`, Besitzer der erste Benutzer, `/tmp` mit Sticky-Bit. Folgen auf einem Mac mit mehreren Konten: (a) Läuft die App bei Benutzer A, bekommt Benutzer B beim Verbinden `EACCES`. Das Plugin startet dann „normal“, ohne eigenen Socket. Jeder weitere Start von B läuft ebenfalls ohne Schutz. Mehrere Instanzen von B auf derselben Datenbank fängt nur noch ADR 0122 ab. (b) Einen verwaisten Socket von A kann B nicht ersetzen, mit derselben Folge. (c) Ein anderes lokales Konto kann den Pfad vorher belegen und mit Modus `0777` lauschen. Dann endet jeder Start des Opfers sofort mit Code 0 (Dienstverweigerung), und das Opfer schickt sein Arbeitsverzeichnis und seine Argumente an diesen Prozess. Bewertung: Auf einem Mac mit einem Benutzer (Zielbild) ist das Risiko gering. Auf geteilten Firmen-Macs ist es mittel, weil (a) die Datenbank nicht korrumpiert (ADR 0122), aber (c) die App für einen Benutzer unbrauchbar machen kann. Vorschlag für `docs/todo.md` und den Zusammenhang mit M3: ein Ort je Benutzer (etwa `$TMPDIR` aus `confstr`, nach eigener Kenntnis kurz genug für 104 Byte, oder die UID im Namen). Das erfordert einen Patch des Plugins oder eine eigene Einzelinstanz. Der BERICHT nennt (a) und (b), (c) nicht.
- **H14 Zweiter Start während des Beendens:** Der Socket lauscht, bis `cleanup_before_exit` nach `shutdown` läuft, also bis zu 5 s lang. Ein Start in dieser Zeit meldet sich bei der endenden Instanz und endet mit Code 0, die App erscheint dann nicht. Das ist ein Randfall, ein zweiter Doppelklick hilft.
- **H15 Fenster friert beim Beenden ein:** `shutdown` läuft in `applicationWillTerminate` auf dem Hauptthread. Bei laufender Antwort oder laufendem Download ist das Fenster bis zu 5 s ohne Reaktion. Das ist vertretbar und sollte bei der Sichtprüfung mit laufender Antwort beachtet werden.
- **H16 Prüfskript:** (a) Lauf 2 brach in Schritt 4 mit `_LSOpenURLsWithCompletionHandler() failed with error -600` ab, die App war nicht bereit. Der Neustart über `open` direkt nach dem Ende hat keine Wiederholung. Läufe 1 und 3 liefen durch. (b) `terminate` beendet jede laufende Instanz mit der Kennung `dev.kerker.ragoxide`. Die Prüfung am Anfang zählt aber nur Prozesse der eigenen Programmdatei, und `open` holt bei gleicher Kennung eine fremde Instanz nach vorn, statt die eigene zu starten. Das ist hier passiert: Um 13:07 startete eine andere Sitzung ihre App (Stand `main`, echtes HOME). Mein erster Versuch zu G22 traf über `open` und `terminate` diese Instanz. Sie panikte mit `panic at app/src/lib.rs:203`, der alten Form auf `main`, und hinterließ ihren Socket. Das bestätigt unabhängig, dass `main` ohne diesen Branch bei jedem Beenden panikt. Der Datenordner `~/Library/Application Support/dev.kerker.ragoxide` (13:07) gehört zu dieser Sitzung und ist nicht von mir. Ich habe ihn nicht angerührt. Vorschlag: Das Skript prüft vorher auf jede Instanz der Kennung und beendet nur die eigene PID (`runningApplicationWithProcessIdentifier`). G22 und P05 laufen so. Parallele Prüfungen der App am selben Rechner stören sich nach F-O15 sonst gegenseitig.
- **H17 Flakes:** `kb-models` `c35_unusual_text_does_not_panic` (Zeitverhältnis unter Last) ist neu und steht nicht in `docs/todo.md`. `c26` ist bekannt. In der CI war `kb-hub` `when_the_last_waiting_call_cancels_the_transfer_ends_within_a_second` zweimal hintereinander rot (51284625945, Versuche 1 und 2). Er steht nicht in `docs/todo.md`, verwandt mit dem bekannten Flake in `concurrency.rs` (`settles`).
- **H18 Abnahme F-O9-mac berichtigen:** wie vom BERICHT vorgeschlagen. Die Aufforderung zum Beenden kommt als `RunEvent::Exit` ohne `ExitRequested`, ein Abbrechen ist ohne eigenes `applicationShouldTerminate` nicht möglich.

### Nicht geprüft (für den Inhaber von Hand)

- **⌘C, ⌘V, ⌘X, ⌘A, ⌘Z (O53-mac):** in einem Eingabefeld (Frage) und in markiertem Text einer Antwort und eines Dokuments. Dazu das Menü ansehen: Titel deutsch, „RagOxide beenden ⌘Q“, nach Umstellen der Sprache in den Einstellungen englisch.
- **⌘Q, Menü „RagOxide beenden“, „Beenden“ im Dock, Schließen des letzten Fensters per Klick und ⌘W (O16-mac, ADR 0310):** Die App ist danach in höchstens 5 s weg (`pgrep -fl MacOS/ragoxide` leer). Im Protokoll steht `shutdown done`, beim Schließen des Fensters zusätzlich `exit requested, code None`.
- **Zweiter Start holt das Fenster nach vorn (O15-mac):** Doppelklick auf die laufende App und `open -n`, auch bei minimiertem Fenster.
- **Echtes Abmelden (O17-mac):** einmal mit laufender App. Danach dürfen kein Hinweis „RagOxide hat das Abmelden verhindert“ erscheinen und kein Prozess liegen bleiben. Beim nächsten Start soll `shutdown done` im Protokoll stehen.
- **Startdialog (F-O5-mac):** Text und Sprache des Dialogs lesen und bestätigen, danach den Ausgangscode prüfen (18 bei zu langem Datenordner).
- **Mit Modellen, Download und laufender Antwort:** O16-mac und O17-mac in der verlangten Lage, O18-mac mit Server und Worker (nach B12, mit B6 aus `main`), `codesign` für O11-mac am signierten Bau (B12).

### Aufgeräumt

Eigene Instanzen sind beendet (`pgrep` leer), meine Sockets entfernt. Die Prüfordner liegen im Scratchpad außerhalb des Repos. Die gebaute Debug-`.app` in `target/` des Worktrees ist wieder auf dem Stand des Branches gebaut. Die Orte der WKWebView unter `~/Library` (WebKit, Caches) teilen sich alle Läufe aller Sitzungen mit derselben Kennung. Sie bleiben stehen.

## Mac-Nacharbeit B12 (2026-12-23)

- Commit/Bereich: Branch `mac-dmg`, Kopf `7d18147` (gleich `origin/mac-dmg`; Commits `076eec6` B12/B15, `f48f6c6` Merge von `main` mit B13, `7d18147` BERICHT). Maßgeblich ist `git diff origin/main...origin/mac-dmg`: `app/bundle/` (Skript, Release-Konfiguration, `notices.mjs`, `about.toml`, Lizenztexte von ONNX Runtime), `app/src/{paths,wiring}.rs`, `app/tests/{bundle,wiring}.rs`, `app/tests/common/mod.rs`, `app/tauri.conf.json`, `app/README.md`, `README.md` (neu), `.github/workflows/{ci,release-macos}.yml`, `.gitattributes`, `app/BERICHT.md`. Grundlage: F-O7/11/12-mac, O12/21/22/23/25/29/30/33/41/43-mac in `docs/abnahme-app.md`, ADR 0300, 0301, 0302, 0308, 0312, H5/H8/H11 oben, V1 in `docs/pruefung/kb-llm.md` (B5/B6).
- Prüfort: MacBook Pro M6, macOS 27.2.1 (26B7131), Worktree `RagOxide-wt/b12`. Andere Sitzungen liefen parallel (u. a. Tests aus dem Worktree `b7`).
- Gesamtergebnis: **FAIL.** Das DMG ist sauber gebaut, vollständig für die Programme, ad hoc signiert, arm64, ohne Abhängigkeit außerhalb von Bundle und System, die App startet daraus und endet sauber; alle Prüfläufe sind grün. FAIL sind die Hinweisdatei (ein mitgelieferter Drittteil in `llama-server` ohne Lizenztext, F-O12-mac/O33-mac) und formal O23-mac (Dateiliste nicht im Bericht).

### Prüfbefehle

| Befehl | Ergebnis |
|---|---|
| `rm -rf target/macos-bundle`, dann `mise exec pnpm@12.6.0 -- app/bundle/build-macos.sh` | Exit 0. Archiv neu geladen und geprüft, alle Schritte des Skripts bestanden. Die Rust-Programme kamen aus dem Cache von `target/release` des Worktrees (Bau-Agent, gleicher Stand); `llama-server/`, Hinweisdatei, `ui/dist`, `.app` und DMG sind neu erzeugt. DMG 120.901.556 Byte, SHA-256 `39938d51…ec6d14`. |
| `hdiutil attach -nobrowse -readonly -mountpoint <scratchpad>/mnt` | `ULFO` (UDIF, LZFSE). Inhalt: `RagOxide.app`, `Applications` → `/Applications`, `LICENSE.md` (gleich `LICENSE.md` im Repo), `THIRD-PARTY-NOTICES.txt` (gleich der Datei im Bundle). |
| App aus dem gemounteten DMG, `HOME` und `TMPDIR` eigene Ordner (`<scratchpad>/home-<rand>`, `/tmp/pb-<rand>-t`); vorher `pgrep` auf App, Worker, Wächter, Server leer, kein Socket der Einzelinstanz | Protokoll `start, version 0.1.0`, `ready after 200 ms`. `vmmap`: außer System nur die eigene Programmdatei, keine Bibliothek von ONNX Runtime. Beendet nur die eigene PID über `NSRunningApplication.runningApplicationWithProcessIdentifier(<pid>).terminate`: `shutdown done after 0 ms`, Prozess weg, Socket entfernt, `TMPDIR` leer, `.app` unverändert (SHA-256 aller Dateien vorher = nachher). |
| `cargo test -p ragoxide-app --test bundle` mit `RAGOXIDE_TEST_APP_BUNDLE` auf die App im DMG | 4 passed |
| Worker und Wächter aus dem Bundle von Hand (stdin offen) | Worker wandelt `p.md` (Titel, zwei Elemente), Exit 0. `kb-llm-watchdog <bundle>/Contents/Resources/llama-server/llama-server --version`: `version: 1.0.0-dev (build 12359, commit b1b770d90)`. |
| `cargo fmt --all --check` | Exit 0 |
| `cargo clippy --workspace --all-targets --locked -- -D warnings`, dasselbe mit `--all-features`; `cargo clippy -p ragoxide-app --all-targets [--features mock-backend] --locked -- -D warnings` | je Exit 0 |
| `cargo build -p kb-llm --bin kb-llm-fake-server -p kb-parse --bin kb-parse-worker`, dann `cargo test --workspace --locked --no-fail-fast` mit `RAGOXIDE_TEST_FAKE_LLAMA_SERVER`, `RAGOXIDE_TEST_PARSE_WORKER`, `TMPDIR=/tmp/pb-<rand>/` | Exit 0: 1.081 passed, 0 failed, 4 ignored. Kein Flake, keine Wiederholung nötig. Neu und grün: `programs_on_macos_lie_in_the_app_bundle`, `programs_on_windows_lie_next_to_the_executable`, `program_names_follow_their_packages`, `the_answer_model_runs_under_the_watchdog_of_the_package`, die drei Tests in `tests/bundle.rs` ohne Bundle. |
| `cargo test -p ragoxide-app --features mock-backend --locked` | Exit 0, 74 passed |
| `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked` | Exit 0 |
| `cargo deny check` | advisories ok, bans ok, licenses ok, sources ok |
| `gh run view 51333974802` (Kopf `7d18147`) | `success` im 1. Versuch: Check-Job 20:27 min, UI-Job 12:06 min, beide auf `windows-latest` (Image `windows-2025-vs2026`). Der Schritt „no mock of kb-core and no docling.rs in the real app“ läuft mit der neuen Fehlerprüfung. Einen Job auf `macos-latest` gibt es noch nicht (B1). |
| `gh run list --workflow release-macos.yml`, `gh release list` | Workflow auf `main` unbekannt (404, liegt nur im Branch), kein Release: nichts ausgelöst, nichts veröffentlicht. |

### Inhalt des Bundles (O23-mac, selbst gebaut)

19 Dateien, 317.079.275 Byte (302,4 MiB). SHA-256 (gekürzt; vollständig in `target/macos-bundle/app-files.sha256` des Baus):

| Datei | SHA-256 | Byte |
|---|---|---|
| `Contents/MacOS/ragoxide` | `3b621d879bac2637…` | 239.130.064 |
| `Contents/MacOS/kb-parse-worker` | `78a4555e1b0f892b…` | 44.708.656 |
| `Contents/MacOS/kb-llm-watchdog` | `fb880e6096e09c16…` | 601.296 |
| `Contents/Resources/llama-server/` (11 Mach-O + `LICENSE`) | je gleich `models.toml` (s. u.), `LICENSE` `94f29bbed6a22c35…` = `LICENSE` des Archivs | 31.557.934 |
| `Contents/Resources/THIRD-PARTY-NOTICES.txt` | `3dc460e1655c226b…` | 1.057.945 |
| `Contents/Resources/icon.icns`, `Info.plist`, `_CodeSignature/CodeResources` | `fb58a40c…`, `70591b7a…`, `da4b023b…` | 16.064, 964, 6.352 |

Kein `.dSYM`, kein `__DWARF`-Segment in den drei eigenen Programmen, kein `kb-llm-fake-server`, keine Modelle, keine Test- oder Korpusdaten, kein weiteres Programm des Archivs (`ggml-rpc-server`, `llama-*` fehlen wie verlangt).

### Kriterien

| ID | Ergebnis | Nachweis |
|---|---|---|
| F-O7-mac | **PASS** (Start in der Umgebung nach F-O13-mac NICHT TESTBAR, B14; `ragoxide-mcp` [Stufe 2]) | Archiv `llama-b12359-bin-macos-arm64.tar.gz` neu geladen, SHA-256 `82b00abc…` = `models.toml`. Alle 11 eingetragenen Dateien im Bundle unter dem Ladenamen (`libggml.1.0.0.dylib` → `libggml.1.dylib`) mit SHA-256 gleich `models.toml`, selbst nachgerechnet. Die einzige Lizenzdatei des Archivs (`LICENSE`) liegt bei. Worker und Wächter in `Contents/MacOS`, `llama-server` in `Contents/Resources/llama-server/`; `Programs::for_os("macos")` zeigt genau dorthin (Tests und Lauf aus dem DMG). Metal ist eingebaut (`libggml-metal.1.dylib`, Metal/MetalKit). Wächter im Bundle und in `generator_config` gesetzt: **V1 aus `docs/pruefung/kb-llm.md` erledigt**. Die Gegenproben G3/G4 des Baus (Abbruch bei falscher Prüfsumme, fehlender Bibliothek) sind im Skript nachvollziehbar (`check_file`, Prüfschleife über `otool -L`). |
| F-O11-mac | **PASS** (Lauf des Workflows NICHT TESTBAR, nicht ausgelöst nach Auftrag) | `release-macos.yml` nur gelesen: Auslöser nur `push` auf Tags `v*` und `workflow_dispatch`; `permissions: contents: read`, nur der Job `draft` hat `contents: write`, läuft nur bei `refs/tags/v*` und legt mit `gh release create --draft` einen Entwurf an. Artefakt: DMG, `SHA256SUMS`, Hinweisdatei, Dateiliste. Release-Profil über Umgebungsvariablen nach F-O11 (LTO aus mit Begründung, `STRIP=symbols`, 16 CGU, `opt-level` 3). `bundle.targets` ist `app`, das DMG kommt aus `hdiutil` statt aus dem DMG-Ziel von Tauri; das Kriterium nennt `dmg` nur „nach eigener Kenntnis“, die Abweichung ist im BERICHT begründet (`LICENSE.md` im DMG). Version 0.1.0 in `Info.plist`, Mindestversion 14.0 in `tauri.conf.json` (ADR 0308). |
| F-O12-mac | **FAIL** | Die Hinweisdatei liegt in `Contents/Resources/` und im DMG, `LICENSE.md` im DMG; sie enthält die Lizenzdatei des Archivs, nichts zu WebView2 oder Visual-C++-Laufzeit. Aber F-O12 verlangt „alle Lizenztexte mitgelieferter Drittteile“, und `llama-server` bringt Drittteile mit, deren Texte das Archiv nicht enthält. Reproduktion: `strings <app>/Contents/Resources/llama-server/libllama-server-impl.dylib \| grep -c httplib` → Treffer (cpp-httplib, MIT, `vendor/cpp-httplib/LICENSE` im Tag `b12359` von llama.cpp); `grep -c -i httplib THIRD-PARTY-NOTICES.txt` → 0. Ebenso eingebaut: miniaudio und stb_image in `libmtmd.1.dylib` (`nm … \| grep ma_decoder`; Lizenz im Kopf der Header, Public Domain oder MIT-0/MIT), nlohmann/json in `libllama-common.1.dylib` (`licenses/LICENSE-jsonhpp` im Tag; der MIT-Text von nlohmann steht nur zufällig über die `ThirdPartyNotices.txt` von ONNX Runtime in der Datei). Mindestens der MIT-Text von cpp-httplib fehlt. Abhilfe-Vorschlag: die Lizenzdateien aus `vendor/` und `licenses/` des Tags `b12359` wie bei ONNX Runtime ins Repo und in den Abschnitt „llama.cpp“. |
| O12-mac | **PASS** (Test mit PDF und echten Modellen NICHT TESTBAR, [Stufe 2]) | `otool -L` der App: keine Bibliothek von ONNX Runtime (statisch). `vmmap` der laufenden App aus dem DMG: außer `/System` und `/usr/lib` nur die eigene Programmdatei. docling: `nm` der App ohne Treffer, `strings` ohne `docling-pdf`/`docling_onnx`-Pfade (Treffer nur aus dem eingebetteten `models.toml` und Feldnamen von `kb-parse`); der Worker hat sie (7 Treffer). `cargo tree -p ragoxide-app -e normal -i docling-pdf`: „did not match any packages“, im Skript und in der CI geprüft. **H11 und H8 geschlossen:** Skript baut Worker und Wächter in eigenen Cargo-Aufrufen, CI-Schritt und Skript werten andere Fehler von `cargo tree` als Fehler. |
| O21-mac | **PASS** für Format (Installation in der Umgebung nach F-O13-mac NICHT TESTBAR, B14) | DMG mit `RagOxide.app` und Verweis `Applications` → `/Applications`; `lipo -archs` = `arm64` für alle 14 Mach-O-Dateien. |
| O22-mac | **PASS** als Messkriterium; Entscheidung des Inhabers offen | DMG 120.901.556 Byte (120,9 MB, 115,3 MiB). Entpackt 317.079.275 Byte (317 MB, 302,4 MiB): Programme `ragoxide` 239,1 MB (`__text` 176,4 MB), `kb-parse-worker` 44,7 MB, `kb-llm-watchdog` 0,6 MB; Bibliotheken `llama-server/` 31,6 MB (11 Dateien, davon `llama-server` 0,05 MB); Ressourcen 1,1 MB (Hinweisdatei 1,06 MB, Icon, `Info.plist`, Signatur). Bewertung: ADR 0007/0253 setzen „Größe des Installers ohne Modelle … höchstens 150 MB“ und machen die Größe in Paket O ausdrücklich zum Messkriterium. Als Installer gilt auf macOS das DMG: **120,9 MB liegen unter 150 MB.** Die entpackte App liegt mit 317 MB doppelt darüber; ob der Zielwert auch für die entpackte Größe gelten soll, steht in keinem ADR. Das entscheidet der Inhaber (der BERICHT wertet 302 MB entpackt als „über Zielwert“, H22). |
| O23-mac | **FAIL** (formal) | Inhalt erfüllt (Tabelle oben). Das Kriterium verlangt aber „Eine Liste aller Dateien der `.app` mit SHA-256 steht im Bericht“; `app/BERICHT.md` nennt nur „19 Dateien, Liste mit SHA-256 in `target/macos-bundle/app-files.sha256` (Artefakt des Workflows)“. Diese Datei liegt nicht im Repo und der Workflow lief nie. Reproduktion: `grep -c 'Contents/MacOS/ragoxide' app/BERICHT.md` → 0. |
| O25-mac | **PASS** (Start in der Umgebung nach F-O13-mac NICHT TESTBAR, B14) | `otool -L`/`otool -l` aller 14 Mach-O selbst gelesen: App, Worker, Wächter nur `/System/Library/Frameworks/…` und `/usr/lib/…`, kein `LC_RPATH`. `llama-server` und Bibliotheken nur `@rpath/…` (jede Datei im Ordner vorhanden), `LC_RPATH` `@loader_path`, sonst System. Nichts unter `/opt/homebrew`, `/usr/local` oder `/Users`. `/usr/lib/librdma.dylib` ist schwach gebunden (`dyld_info -dependents`: `weak-link`) und fehlt auf diesem Rechner als Datei; `llama-server --version` läuft trotzdem (H20). Alle drei Programme starten aus dem Bundle (App-Lauf, Test, Probe von Hand). |
| O29-mac | **PASS** | `CFBundleShortVersionString` = `CFBundleVersion` = 0.1.0 = `version` im Workspace (`ragoxide-app` über `version.workspace`) = `tauri.conf.json` = Name `RagOxide_0.1.0_aarch64.dmg`; das Skript bricht bei Abweichung ab. Protokoll der App: `start, version 0.1.0`. |
| O30-mac | **PASS** | `codesign -dv` App: `Signature=adhoc`, `flags=0x10002(adhoc,runtime)`, `TeamIdentifier=not set`; Worker und Wächter ebenso `adhoc,runtime`. `llama-server` und alle Bibliotheken: `Signature=adhoc`, `flags=0x20002(adhoc,linker-signed)` (Signatur des Archivs, Bytes gleich `models.toml`). `codesign --verify --deep --strict --verbose=2`: „valid on disk“, „satisfies its Designated Requirement“. Eigene Gegenproben G24/G25 zeigen, dass `llama-server/` versiegelt ist. Kein Geheimnis im Diff (Workflow nur `github.token`). Ohne Developer-ID keine Notarisierung, im README und BERICHT genannt (ADR 0302). `spctl -a -vv` und `spctl --assess --type execute`: `rejected` (erwartet, ad hoc, ohne Notarisierung). |
| O31-mac | NICHT TESTBAR (B14) | Braucht Download aus dem CI-Artefakt mit Quarantäne-Kennzeichen; das DMG ist lokal gebaut (`xattr` nur `com.apple.provenance`). |
| O33-mac | **FAIL** | Wie F-O12-mac. Sonst vollständig: Abgleich `cargo tree -e normal --target aarch64-apple-darwin` für App, `kb-parse` und `kb-llm` gegen die Liste der Hinweisdatei: 687 Crates, es fehlen nur `hashbrown 0.12.3` und `indexmap 1.9.3`, die allein über das Proc-Macro `tauri-macros` kommen und nicht ausgeliefert werden. Stichproben: Tauri (`tauri 2.12.5`, `tao`, `wry`, MIT-/Apache-Texte mit „used by: tauri 2.12.5, …“), LanceDB (`lancedb 0.41.0`, `lance 14.0.2`, `datafusion 54.2.0`, Apache-2.0), ONNX Runtime (`LICENSE` und `ThirdPartyNotices.txt` im Repo per `git hash-object` gleich `v1.31.0` bei microsoft/onnxruntime), llama.cpp (`LICENSE` des Archivs), NOTICE-Dateien, MPL-Quellorte, Daten von docling-pdf, npm-Pakete, Teile von pdf.js, Literata. `LICENSE.md` im DMG. |
| O41-mac | NICHT TESTBAR (Workflow nicht ausgelöst nach Auftrag; CI auf `macos-latest` ist B1) | Der bestehende Workflow lief grün (51333974802), nur Windows. |
| O43-mac | **PASS** für README und Handbuch (Hinweise zum Release NICHT TESTBAR, kein Release; Smoke-Test fehlt, B14) | Root-`README.md` und `app/README.md`: macOS 14 Rechtsklick (Ctrl-Klick) → „Öffnen“, im Dialog erneut „Öffnen“; ab macOS 15 Meldung mit „Fertig“ schließen, Systemeinstellungen → „Datenschutz & Sicherheit“ → „Dennoch öffnen“, mit Passwort bestätigen. Das entspricht nach eigener Kenntnis dem Verhalten ab Sequoia (der Weg über Rechtsklick entfällt dort). Dazu Installation, Aktualisieren, Entfernen samt Daten (auch WebKit und Caches), Datenort, FileVault (ADR 0121), Bau und ad-hoc-Signatur, Pfade, Laufzeiten, Lizenzhinweise. Die Release-Hinweise legt der Workflow leer an (`--notes-file /dev/null`); der Inhaber übernimmt den Abschnitt von Hand (H21). |
| ADR 0300 | PASS | macOS-Paket zuerst, Windows-Pfad in `Programs::for_os("windows")` unverändert (Test). |
| ADR 0301 | PASS | macOS-arm64-Build mit Metal mitgeliefert. |
| ADR 0302 | PASS | ad-hoc signiertes DMG mit `llama-server`, Worker, Hinweisdatei; Gatekeeper-Weg im README. |
| ADR 0308 | PASS | `minimumSystemVersion` 14.0, `LSMinimumSystemVersion` 14.0, `minos` 14.0 für App, Worker, Wächter; llama.cpp `minos` 13.3 (darunter, also gedeckt). |
| ADR 0312 | PASS | siehe O12-mac. |
| H5 (Bundle mit Mock) | geschlossen | `ui/dist` aus dem Lauf des Skripts (Tauri-CLI): `index-*.js` 371,56 kB, kein Treffer für den Fixture-Text `Jedes Gerät wird mindestens` (`grep -rl … ui/dist` leer). In der Programmdatei selbst ist der Text nicht prüfbar, Tauri bettet die Assets komprimiert ein. |

### Eigene Gegenproben

Nur in einer Kopie der App unter `/tmp/pb-<rand>-copy`, danach gelöscht.

| Nr. | Bruch | Ziel | Ergebnis |
|---|---|---|---|
| G24 | ein Byte an `Resources/llama-server/libggml.1.dylib` angehängt | O30-mac | `codesign --verify --deep --strict`: „a sealed resource is missing or invalid“ |
| G25 | `Resources/llama-server/libmtmd.1.dylib` gelöscht | O30-mac, O25-mac | `codesign --verify`: „a sealed resource is missing or invalid“; `llama-server --version`: `dyld: Library not loaded: @rpath/libmtmd.1.dylib` |

### Hinweise (kein FAIL)

- **H19 WebKit schreibt ins echte HOME:** Mit eigenem `HOME` landen Datenbank, Index und Protokoll im eigenen Ordner, die WKWebView schreibt aber weiter unter dem echten `~/Library/WebKit/dev.kerker.ragoxide` und `~/Library/Caches/dev.kerker.ragoxide` (Dateien nach dem Start geändert; WebKit nimmt das Home des Kontos, nicht `$HOME`). Für die App ohne Folge, für Prüfungen heißt es: Diese Orte teilen sich alle Läufe am Rechner. Ich habe sie nicht gelöscht, sie bestanden vorher (04:13) und gehören auch anderen Sitzungen.
- **H20 `librdma` schwach gebunden:** Alle Bibliotheken von llama.cpp und `llama-server` binden `/usr/lib/librdma.dylib` schwach. Auf macOS 14 fehlt sie nach eigener Kenntnis; der Lader überspringt schwache Bindungen. Belegt ist das nur auf macOS 27.2; der Start auf macOS 14 gehört in B14.
- **H21 Release-Workflow:** (a) Die Hinweise zum Release sind leer, O43-mac verlangt dort den Gatekeeper-Abschnitt; Vorschlag `--notes-file` mit dem Abschnitt aus `README.md`. (b) `GH_TOKEN` wird auch an den Bau-Schritt gegeben, der ihn nicht braucht. (c) Actions per Tag, nicht per Commit gepinnt, `cargo-about` ohne Version (lokal 0.9.3): Die Hinweisdatei kann sich in der CI von der lokalen unterscheiden.
- **H22 Größenangabe im BERICHT:** „302 MB entpackt“ sind 302,4 MiB = 317 MB; „115,3 MiB“ für das DMG stimmt (120,9 MB).
- **H23 Name des Verweises:** README und Handbuch sagen „auf den Verweis `Programme` ziehen“, im DMG heißt der Link `Applications`. Ob der Finder ihn lokalisiert zeigt, habe ich nicht gesehen (kein sichtbarer Bildschirm). Gegebenenfalls „`Applications` (Programme)“ schreiben.
- **H24 Programme in `Resources` und Quarantäne:** `llama-server` und Bibliotheken tragen nur die Linker-Signatur und keine Hardened Runtime; sie liegen versiegelt in den Ressourcen der App. Ob sie nach dem Öffnen per „Dennoch öffnen“ aus einem Bundle mit Quarantäne-Kennzeichen starten, zeigt erst O31-mac (B14) mit einer echten Antwort.

### Nicht geprüft

- O31-mac, F-O13-mac und die Installation in der Umgebung nach F-O13-mac (B14): Download mit Quarantäne, Gatekeeper-Dialoge im Wortlaut, Start auf macOS 14.
- Release-Workflow und CI auf `macos-latest` (O41-mac): nicht ausgelöst bzw. B1.
- Antwort mit echtem Modell über den Wächter aus dem Bundle (keine Modelle); Ende des Servers nach hartem Abbruch der App deckt B6 (`kb-llm`, Tests grün im Workspace-Lauf).
- Sichtprüfung des DMG-Fensters (kein Hintergrund, kein Layout, laut BERICHT gewollt).

### Aufgeräumt

App über die eigene PID beendet, `pgrep` auf App, Wächter und `llama-server` leer (laufende `kb-parse-worker` gehören zum Worktree `b7`, nicht zu dieser Prüfung). DMG ausgehängt, eigenes `HOME`, `TMPDIR` und `/tmp/pb-<rand>*` gelöscht. Im Worktree liegen nur die Bauergebnisse unter `target/` (ignoriert); `git status` war vor dem Bericht sauber.

## Mac-Nacharbeit B12, zweiter Durchgang (2026-12-23)

- Commit/Bereich: Branch `mac-dmg`, Kopf `3797b5c` (gleich `origin/mac-dmg`). Geändert seit dem ersten Durchgang (`54b2873..3797b5c`): `app/bundle/notices.mjs`, `app/bundle/licenses/llama.cpp/` (10 Lizenztexte, neu), `.github/workflows/release-macos.yml`, `README.md`, `app/README.md`, `app/BERICHT.md`. Kein Rust-Code geändert.
- Prüfort: MacBook Pro M6, macOS 27.2.1, Worktree `RagOxide-wt/b12`.
- Gesamtergebnis: **FAIL.** Beide FAILs des ersten Durchgangs sind in dem Umfang behoben, in dem sie beschrieben waren: Die zehn Texte aus `vendor/`, `licenses/` und BoringSSL stimmen mit der Quelle überein, die Dateiliste im BERICHT stimmt mit dem Bau überein (O23-mac **PASS**). Bei der eigenen Suche nach weiteren Drittteilen fand ich aber einen größeren, bisher (auch von mir im ersten Durchgang) übersehenen Teil: `libllama-server-impl.dylib` enthält die komplette Web-Oberfläche von llama.cpp (`tools/ui`, SvelteKit-Build, 9,8 MB JavaScript gzip-komprimiert) mit Dutzenden npm-Paketen, deren Lizenztexte in der Hinweisdatei fehlen. Damit bleiben F-O12-mac und O33-mac **FAIL**. Alles andere ist gleich gut wie im ersten Durchgang oder besser.

### Prüfbefehle

| Befehl | Ergebnis |
|---|---|
| `git pull` | „Already up to date“, Kopf `3797b5c` |
| `rm -rf target/macos-bundle`, dann `mise exec pnpm@12.6.0 -- app/bundle/build-macos.sh` | Exit 0, alle Prüfschritte des Skripts bestanden (`checks of the app`, `DMG`, `done`). Archiv neu geladen, App neu kompiliert. DMG 120.888.601 Byte, SHA-256 `cd60c323…6929c0c7f`; Hinweisdatei 1.082.655 Byte, SHA-256 `9baffae7…5c1c81f9c` (= Wert im BERICHT, = `SHA256SUMS`) |
| `hdiutil attach -nobrowse -readonly -mountpoint <scratchpad>/mnt` | `ULFO`. Inhalt `RagOxide.app`, `Applications` → `/Applications`, `LICENSE.md` (= Repo), `THIRD-PARTY-NOTICES.txt` (= Datei des Baus) |
| `codesign --verify --deep --strict --verbose=2`, `codesign -dv` | „valid on disk“, „satisfies its Designated Requirement“; App, Worker, Wächter `Signature=adhoc`, `flags=0x10002(adhoc,runtime)`, `TeamIdentifier=not set` |
| `spctl -a -vv`, `spctl --assess --type execute` | `rejected` (erwartet, ad hoc, nicht notarisiert, ADR 0302) |
| `lipo -archs` über alle Mach-O; `otool -L` der drei eigenen Programme; `Info.plist` | 14 × `arm64`; nur `/System` und `/usr/lib`; Version 0.1.0, `LSMinimumSystemVersion` 14.0 |
| App aus dem gemounteten DMG, `HOME` = `<scratchpad>/home-<rand>`, `TMPDIR` = `/tmp/pb2-<rand>-t`; vorher `pgrep` leer | Protokoll `start, version 0.1.0`, `ready after 204 ms`; `vmmap`: außer System nur die eigene Programmdatei. Beendet nur die eigene PID über `NSRunningApplication…terminate`: `shutdown done after 0 ms`, Prozess weg, `TMPDIR` leer, `.app` unverändert (SHA-256 aller Dateien vorher = nachher), `pgrep` auf App, Wächter, `llama-server` leer |
| `RAGOXIDE_TEST_APP_BUNDLE=<mnt>/RagOxide.app cargo test -p ragoxide-app --test bundle` | 4 passed |
| `cargo fmt --all --check` | Exit 0 |
| `cargo clippy --workspace --all-targets --locked -- -D warnings`; `cargo clippy -p ragoxide-app --all-targets [--features mock-backend] --locked -- -D warnings` | je Exit 0 |
| `cargo test -p ragoxide-app --locked` / `--features mock-backend`, `TMPDIR=/tmp/pb2-XXXX/` | Exit 0: 46 passed / 74 passed, 0 failed; `TMPDIR` danach leer |
| `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked` | Exit 0 |
| `cargo deny check` | advisories ok, bans ok, licenses ok, sources ok |
| `gh run view 51341030035` | Kopf `3797b5c`, `success` im 1. Versuch: „fmt, clippy, test, deny“ 21:14 min, „ui lint, typecheck, test, build, e2e“ 11:54 min (Windows; `macos-latest` ist B1) |
| `gh run list --workflow release-macos.yml`, `gh release list` | 404 (Workflow nur im Branch), kein Release: nichts ausgelöst |

### Lizenztexte gegen die Quelle (Stichprobe, frischer Scratchpad-Ordner)

Tag `b12359` von ggml-org/llama.cpp zeigt auf `b1b770d90d94…` (= `llama-server --version`, = Angabe in `notices.mjs`). Dateien per `curl` von `raw.githubusercontent.com/ggml-org/llama.cpp/b12359/…` bzw. `google/boringssl/0.20261105.0/…` (Tag → `5e7f7792f222…`, = Angabe im BERICHT).

| Datei im Repo | Quelle | Ergebnis |
|---|---|---|
| `cpp-httplib.LICENSE` | `vendor/cpp-httplib/LICENSE` | `cmp` gleich |
| `nlohmann-json.LICENSE` | `licenses/LICENSE-jsonhpp` | `cmp` gleich |
| `xxhash.LICENSE` | `vendor/hash/xxhash/LICENSE` | `cmp` gleich |
| `sha256.LICENSE` | `vendor/hash/sha256/LICENSE` | `cmp` gleich |
| `rotate-bits.LICENSE` | `vendor/hash/rotate-bits/LICENSE.md` | `cmp` gleich |
| `miniaudio.LICENSE`, `stb_image.LICENSE`, `subprocess.LICENSE`, `sha1.LICENSE` | Kopf bzw. Ende von `vendor/miniaudio/miniaudio.h`, `vendor/stb/stb_image.h`, `vendor/sheredom/subprocess.h`, `vendor/hash/sha1/sha1.c` | jede nichtleere Zeile kommt wörtlich im Quelltext vor (u. a. „Copyright 2026 David Reid“, „Copyright (c) 2017 Sean Barrett“) |
| `boringssl.LICENSE` | `LICENSE` von BoringSSL `0.20261105.0`; Version aus `vendor/cpp-httplib/CMakeLists.txt` (`BORINGSSL_VERSION "0.20261105.0"`) | `cmp` gleich |

Alle zehn Texte stehen vollständig (Python, Teilstring) in der gebauten `THIRD-PARTY-NOTICES.txt`, je mit Überschrift im Abschnitt „llama.cpp“. Die Lizenzdateien des Baums unter `vendor/` und `licenses/` sind damit vollständig abgedeckt (`git/trees/b12359?recursive=1`: nur die fünf genannten Dateien plus die Header-Lizenzen).

### Eigene Suche nach weiteren Drittteilen in `llama-server/`

`nm -C` und `strings -a` über `llama-server` und alle zehn Bibliotheken (Bytes gleich dem Archiv, `cmp` für `libllama-server-impl.dylib`), Suchwörter u. a. httplib, nlohmann, ma_decoder, stbi_, subprocess_, sha1/sha256/XXH, boringssl, EVP_, curl, zlib/inflate, regex, jinja/minja, llguidance, sentencepiece, vulkan, Copyright, MIT License, index.html, svelte, katex:

| Fund | Bewertung |
|---|---|
| cpp-httplib, BoringSSL, nlohmann/json, miniaudio, stb_image, subprocess.h, vendor/hash | in der Hinweisdatei (oben) |
| `dr_*`-Treffer in `libmtmd` | Teil von `miniaudio.h` (eingebettete dr_wav/dr_flac/dr_mp3), durch dessen Text gedeckt; keine eigenen `drwav`/`drmp3`-Symbole |
| zlib, curl | nur Zeichenketten (`httplib::detail::is_zlib_encoding`, Meldungen); keine `deflate`/`inflate`/`curl_`-Symbole, keine Bindung an `libz`/`libcurl` (`nm -u`, `otool -L`) |
| regex, jinja, unicode, llguidance | `std::regex` aus libc++ (System), Jinja- und Unicode-Code von llama.cpp selbst (MIT, `LICENSE` des Archivs); llguidance nicht eingebaut („llguidance is not enabled“) |
| `libggml-metal.1.dylib`: eingebetteter Metal-Quelltext mit „MIT licensed. Copyright (c) 2023 Jeffrey Quesnelle and Bowen Peng.“ (YaRN) | Hinweis steht selbst in der ausgelieferten Datei; Quelltext gehört zu ggml. Kein FAIL (H26) |
| **`libllama-server-impl.dylib`: 70 Symbole `asset_0…asset_69` mit gzip-Daten** | **Web-Oberfläche von llama.cpp, nicht in der Hinweisdatei.** Siehe F-O12-mac |

### Kriterien (nur geänderte oder erneut geprüfte)

| ID | Ergebnis | Nachweis |
|---|---|---|
| F-O12-mac | **FAIL** | Die im ersten Durchgang fehlenden Texte sind da (oben). Neu gefunden: `libllama-server-impl.dylib` bettet die gebaute Web-Oberfläche aus `tools/ui` des Tags ein (`tools/server/CMakeLists.txt`: `target_link_libraries(… llama-ui …)`, `add_dependencies(… llama-ui-assets)`). Entpackt: `asset_1` = 9.810.310 Byte JavaScript (`_app/immutable/bundle.DG7eroDT.js`), `asset_0` = 608.153 Byte CSS (Tailwind, KaTeX-Schriften), `index.html` („This is a static build of the frontend“), Service-Worker mit workbox, PNG/ICO. `tools/ui/package.json` des Tags nennt 84 Pakete (alle als `devDependencies`, gebündelt von Vite), dazu `src/lib/vendors/{big-integer,decimal.js,nerdamer-prime}`. Im JavaScript nachweisbar u. a.: mermaid (88 Treffer), svelte (102), highlight.js (`hljs` 97), nerdamer (29), big-integer (`bigInt` 28), Dexie (18), KaTeX, DOMPurify, CodeMirror, micromark, pdf.js („Copyright 2024 Mozilla Foundation … Apache License, Version 2.0“), decimal.js („Copyright (c) 2025 Michael Mclaughlin … MIT Licence“), `@modelcontextprotocol`. Reproduktion: `python3 -c "import zlib,sys;d=open(sys.argv[1],'rb').read();i=d.find(b'\x1f\x8b\x08',0x3f6589);open('ui.js','wb').write(zlib.decompressobj(31).decompress(d[i:]))" <app>/Contents/Resources/llama-server/libllama-server-impl.dylib`, dann `grep -c mermaid ui.js` → Treffer; in `THIRD-PARTY-NOTICES.txt`: `grep -c -i` auf katex, mermaid, svelte, dexie, nerdamer, big-integer, dompurify, highlight.js, „Michael Mclaughlin“ → je 0. Dass `kb-llm` den Server mit `--no-webui` startet (`kb-llm/src/server.rs:78`), ändert nichts: Die Bytes werden mitgeliefert. Abhilfe-Vorschläge (Entscheidung beim Bau bzw. Inhaber): (a) Lizenztexte der gebündelten Pakete aus `tools/ui/package-lock.json` des Tags `b12359` erzeugen (z. B. `npm ci` im Scratchpad und Lizenzliste nur der Pakete, die im Bundle landen) und wie bei ONNX Runtime ins Repo legen, dazu die drei `vendors/`; (b) `llama-server` selbst ohne Web-Oberfläche bauen statt das Archiv zu nehmen (ändert F-O7-mac und `models.toml`). |
| O33-mac | **FAIL** | wie F-O12-mac; sonst unverändert vollständig (Rust-Crates, npm der eigenen UI, ONNX Runtime, docling-pdf-Daten, Literata wie im ersten Durchgang; `notices.mjs` nur ergänzt) |
| O23-mac | **PASS** | `app/BERICHT.md` enthält jetzt alle 19 Dateien mit Größe und vollem SHA-256. Abgleich mit dem eigenen Bau (`find … -type f`, `shasum -a 256`, `stat -f %z`, im gemounteten DMG): 19 = 19 Pfade, **18 Dateien gleich in Größe und SHA-256**, darunter alle zwölf unter `llama-server/` (elf = `models.toml`, `LICENSE` = Archiv), Hinweisdatei, `Info.plist`, `CodeResources`, Worker und Wächter. Nur `Contents/MacOS/ragoxide` weicht ab (Größe gleich 239.130.064, Hash `8024364b…` im BERICHT, anders im eigenen Bau); der BERICHT sagt das für die App ausdrücklich voraus („ändern sich mit jedem Bau“). Die `app-files.sha256` des eigenen Baus ist gleich der eigenen Liste. Summe 317.103.985 Byte. |
| O22-mac | **offene Entscheidung des Inhabers** (kein FAIL) | DMG 120.888.601 Byte (120,9 MB, 115,3 MiB), entpackt 317.103.985 Byte (317,1 MB, 302,4 MiB). Angaben im BERICHT jetzt in MB und MiB getrennt und richtig (H22 erledigt). Ob der Zielwert 150 MB für das DMG (erfüllt) oder für die entpackte App (doppelt überschritten) gilt, entscheidet der Inhaber. |
| F-O11-mac, O43-mac (Workflow, nur gelesen) | **PASS** (Lauf NICHT TESTBAR, nicht ausgelöst) | H21 (a): neuer Schritt „release notes“ schneidet mit `awk` den Abschnitt „Installation unter macOS“ aus `README.md`, bricht ohne „Dennoch öffnen“ ab; lokal nachgestellt: 11 Zeilen, von `## Installation unter macOS` bis vor `## Bauen`, enthält „Dennoch öffnen“. Die Datei geht ins Artefakt und als `--notes-file RELEASE-NOTES.md` in den Entwurf (`download-artifact` legt sie ins Arbeitsverzeichnis, `*.dmg` u. a. liegen dort ebenso). (b) `GH_TOKEN` steht nur noch im Schritt „create draft release“ des Jobs `draft` (`contents: write` nur dort); `build-macos.sh` lädt mit `curl` ohne Token. (c) `cargo-about@0.9.3` fest; Actions weiter per Tag (wie `ci.yml`, H27). Auslöser unverändert nur Tag `v*` und `workflow_dispatch`, nur Entwurf. |
| O21-mac, O25-mac, O29-mac, O30-mac, O12-mac | **PASS** wie im ersten Durchgang | eigener Bau oben: Inhalt des DMG, 14 × arm64, Bibliotheken, Version, ad-hoc-Signatur, keine ONNX-Runtime-Bibliothek in `vmmap`; keine Änderung an Skript oder Rust-Code |
| H23 | erledigt | README und Handbuch: „auf den Verweis `Applications` ziehen (der Ordner „Programme“ im Finder)“, passt zum Link im DMG |

### Hinweise (kein FAIL)

- **H25 fiat-crypto in BoringSSL:** BoringSSL baut `third_party/fiat` (Apache-2.0, „Copyright 2015-2020 the fiat-crypto authors“) in libcrypto ein. Der Apache-Text steht über BoringSSL in der Datei, die Copyright-Zeile von fiat nicht. Bei der Ergänzung für F-O12-mac gleich mitnehmen (`third_party/fiat/LICENSE` des Tags `0.20261105.0`).
- **H26 YaRN-Hinweis in ggml-metal:** Der MIT-Hinweis steht im eingebetteten Shader-Quelltext und wird damit mitgeliefert; optional in den Abschnitt „llama.cpp“ aufnehmen.
- **H27 Actions per Tag:** `actions/checkout@v5`, `taiki-e/install-action@v2` usw. sind nicht per Commit gepinnt; der Bau-Agent begründet das mit `ci.yml`. Offen, kein Kriterium.
- **H28 App nicht bitgleich reproduzierbar:** Zwei Bauten desselben Stands ergeben unterschiedliche `ragoxide` (gleiche Größe). Für O23-mac ohne Folge (Liste je Bau als `app-files.sha256`), für spätere Prüfungen heißt es: Der Hash der App im BERICHT ist nur ein Beispiel.
- H19, H20, H24 aus dem ersten Durchgang bleiben offen (WebKit-Ordner im echten Home, `librdma` schwach gebunden, Quarantäne-Start erst in B14).

### Nicht geprüft

- O31-mac, F-O13-mac, Installation in der Umgebung nach F-O13-mac und Start auf macOS 14 (B14).
- Lauf des Release-Workflows und CI auf `macos-latest` (O41-mac): nach Auftrag nicht ausgelöst bzw. B1.
- Vollständige Liste der in der Web-Oberfläche von llama.cpp gebündelten npm-Pakete: nur Stichprobe per Zeichenketten; die genaue Liste ergibt sich erst aus dem Bau von `tools/ui`.
- Sichtprüfung des DMG-Fensters und des Finder-Namens des Verweises (kein sichtbarer Bildschirm).

### Aufgeräumt

App über die eigene PID beendet, `pgrep` leer, DMG ausgehängt (`disk7` ejected). Eigenes `HOME`, `TMPDIR`, `/tmp/pb2-*`, entpacktes Archiv gelöscht. Im Worktree nur Bauergebnisse unter `target/` (ignoriert); `git status` vor dem Bericht sauber. Die WebKit-Ordner unter dem echten Home (H19) habe ich nicht angefasst.

## Mac-Nacharbeit B12, dritter Durchgang (2026-12-23)

- Commit/Bereich: Branch `mac-dmg`, Kopf `2eafd6f` (gleich `origin/mac-dmg`). Geändert seit dem zweiten Durchgang (`737d29a..2eafd6f`): `app/bundle/licenses/llama.cpp/webui/{THIRD-PARTY.txt,collect.mjs}` (neu), `boringssl-fiat.LICENSE`, `yarn.LICENSE` (neu), `app/bundle/notices.mjs`, `app/BERICHT.md`, `app/README.md`. Kein Rust-Code geändert.
- Prüfort: MacBook Pro M6, macOS 27.2.1, Worktree `RagOxide-wt/b12`.
- Gesamtergebnis: **FAIL.** H25 und H26 sind erledigt, `THIRD-PARTY.txt` ist mit `collect.mjs` bytegleich reproduzierbar, die neun Pakete ohne Lizenzdatei haben je einen Autor. Die Auswahl deckt aber nicht alles ab, was in den Assets steckt: Mehrere npm-Pakete bringen fremden Code **vorgebündelt in ihrem `dist/`** mit (als ihre eigenen `devDependencies`, deshalb nicht in `package-lock.json` von `tools/ui`), und der Service-Worker enthält Workbox-Teile, die die Wurzelliste nicht nennt. Mindestens zwölf Pakete stehen nachweislich im ausgelieferten JavaScript und fehlen in der Liste (F-O12-mac). Alles andere ist PASS.

### Prüfbefehle

| Befehl | Ergebnis |
|---|---|
| `git pull` | „Already up to date“, Kopf `2eafd6f` |
| `rm -rf target/macos-bundle`, dann `mise exec pnpm@12.6.0 -- app/bundle/build-macos.sh` | Exit 0, alle Prüfschritte des Skripts bestanden. DMG 120.932.802 Byte, SHA-256 `6d2e1722ee569a1ff662e28c66521d6a4504e1d60b1acb0f2c15c929c8339702` (= `SHA256SUMS`); Hinweisdatei 1.700.527 Byte, `dc09c1f3…62dae7d46d` (= Wert im BERICHT) |
| `hdiutil attach -nobrowse -readonly -mountpoint <scratchpad>/mnt3` | UDIF lzfse. Inhalt `RagOxide.app`, `Applications` → `/Applications`, `LICENSE.md` (`cmp` = Repo), `THIRD-PARTY-NOTICES.txt` (`cmp` = Datei des Baus) |
| `codesign --verify --deep --strict --verbose=2`, `codesign -dv` | „valid on disk“, „satisfies its Designated Requirement“; App, Worker, Wächter `Signature=adhoc`, `flags=0x10002(adhoc,runtime)`, `TeamIdentifier=not set` |
| `spctl -a -vv` | `rejected` (erwartet, ad hoc, ADR 0302) |
| App aus dem gemounteten DMG, `HOME` = `<scratchpad>/home3-<rand>`, `TMPDIR` = `/tmp/pb3-<rand>-t`; vorher `pgrep -x` auf ragoxide, llama-server, kb-llm-watchdog leer | Protokoll `start, version 0.1.0`, `ready after 190 ms`; `vmmap`: außer System nur die eigene Programmdatei. Erster Lauf mit `kill -TERM <eigene PID>` beendet (sofort weg, kein `shutdown`-Eintrag), zweiter Lauf über `NSRunningApplication…terminate` der eigenen PID: `ready after 178 ms`, `shutdown done after 0 ms`, Exit 0. Danach `TMPDIR` leer, `.app` unverändert (SHA-256 aller Dateien vorher = nachher), `pgrep -x` leer |
| `RAGOXIDE_TEST_APP_BUNDLE=<mnt>/RagOxide.app cargo test -p ragoxide-app --test bundle` | 4 passed |
| `cargo fmt --all --check` | Exit 0 |
| `cargo clippy --workspace --all-targets --locked -- -D warnings`; `cargo clippy -p ragoxide-app --all-targets [--features mock-backend] --locked -- -D warnings` | je Exit 0 |
| `cargo test -p ragoxide-app --locked` / `--features mock-backend`, `TMPDIR=/tmp/pb3-XXXX/` | Exit 0: 46 passed / 74 passed, 0 failed; `TMPDIR` danach leer |
| `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked` | Exit 0 |
| `cargo deny check` | advisories ok, bans ok, licenses ok, sources ok |
| `gh run view 51354105853` | Kopf `2eafd6f`, `success` im **2. Versuch**. Versuch 1 `failure` im Schritt „e2e (playwright)“ des UI-Jobs (Rust-Job grün); der Commit ändert keine UI-Datei, also Ausreißer der E2E-Tests (Log des 1. Versuchs ist von GitHub durch den 2. ersetzt, Ursache nicht einsehbar). Versuch 2: „fmt, clippy, test, deny“ und „ui lint, typecheck, test, build, e2e“ grün (191 passed) |

### Web-Oberfläche: Auswahl gegen die Assets (F-O12-mac, O33-mac)

**Reproduktion der Liste.** Frischer Scratchpad-Ordner, `git clone --depth 1 --branch b12359 --filter=blob:none --sparse` (Kopf `b1b770d90d94…`), `sparse-checkout set tools/ui`, `npm ci --ignore-scripts` (1.076 Pakete), dann `node <repo>/…/webui/collect.mjs src/tools/ui`: Ausgabe `402 packages, 9 without file, missing roots: big-integer, decimal.js, hast`, Datei **`cmp` gleich** `THIRD-PARTY.txt`.

**Pakete ohne Lizenzdatei.** Alle neun (`@polka/url`, `fastdom`, `is-reference`, `locate-character`, `mdast`, `rehype-katex`, `remark-math`, `sirv`, `strictdom`) haben den Satz „package.json states the license MIT and the author …“ mit Autor (Luke Edwards, Wilson Page, Rich Harris, Titus Wormer, Junyoung Choi) und verweisen auf den MIT-Text am Kopf der Datei; der Text ist der Standardtext. In Ordnung.

**Assets selbst entpackt.** `nm -n` auf `libllama-server-impl.dylib` des eigenen Baus: **70** Symbole `asset_0…asset_69` in `__TEXT,__const` (Adresse = Dateiversatz), alle 70 gzip (der BERICHT nennt 60). Text-Assets: `asset_0` CSS 608.153 Byte, `asset_1` JavaScript 9.810.310 Byte, `asset_57` `index.html`, `asset_68` `sw.js`, `asset_69` Workbox-Chunk des Service-Workers (21.669 Byte), dazu Manifest, zwei SVG; der Rest PNG/ICO.

**Stichprobe (in Assets und Liste, 32 Pakete).** Merkmal im JavaScript bzw. CSS → Paket in `THIRD-PARTY.txt`: `Dexie` → dexie; `mermaid` → mermaid; `KaTeX_Main` (CSS), `katex` → katex; `DOMPurify` → dompurify; `hljs-` → highlight.js; `cm-editor` → @codemirror/view; `micromark` → micromark; `bigInt`/`nerdamer` → vendors big-integer, nerdamer-prime; Kopfkommentar „Copyright (c) 2025 Michael Mclaughlin“ → vendors decimal.js; Kopfkommentar „Copyright 2024 Mozilla Foundation … Apache License“ → pdfjs-dist (der BERICHT nennt decimal.js als einzigen erhaltenen Kommentar, es sind zwei); `cytoscape`, `cose-bilkent`, `fcose` → cytoscape, cytoscape-cose-bilkent, cytoscape-fcose (mit cose-base, layout-base); `dagre` → dagre-d3-es; `marked` → marked; `uuid` → uuid; `ZodError` → zod; `ajv` → ajv; `lucide` → @lucide/svelte; `sonner` → svelte-sonner; `vaul` → vaul-svelte; `mode-watcher` → mode-watcher; `runed` → runed; `hachure` → roughjs; `venn` → @upsetjs/venn.js; `sankey` → d3-sankey; `fastdom` → fastdom; `__sveltekit`, `uneval` → @sveltejs/kit, devalue; `twMerge` → tailwind-merge; `__core-js_shared__` → lodash-es; `--tw-`, `.prose`, `--tw-enter` (CSS) → tailwindcss, @tailwindcss/typography, tw-animate-css; `workbox:core`, `workbox:window` → workbox-core, workbox-window. Alle in der Liste.

**Gegenprobe: im Asset, aber nicht in der Liste.** Methode: Quellkarten (`*.map`) aller 402 genommenen Pakete auf `node_modules/<paket>` durchsucht, die nicht in der Liste stehen; jeden Treffer dann im entpackten Asset gesucht. Dazu `node_modules/…`-Pfade im Asset selbst und die Workbox-Kennungen im Service-Worker.

| Paket (Lizenz laut npm) | Herkunft | Nachweis im Asset |
|---|---|---|
| **langium** (MIT) | in `@mermaid-js/parser/dist` vorgebündelt (devDependency dort) | `asset_1`: `langiumDocumentFactory`, `LangiumDocuments` (29 Treffer „langium“) |
| **chevrotain** (Apache-2.0), **@chevrotain/regexp-to-ast**, **@chevrotain/utils**, **@chevrotain/gast** (Apache-2.0) | ebenso; in der Liste steht nur `@chevrotain/types` | `MismatchedTokenException`, `EarlyExitException`, `EmbeddedActionsParser`, `Unable to use "first char"`, „regexp-to-ast“ (2) |
| **chevrotain-allstar** (MIT) | ebenso | `LLStarLookahead` |
| **vscode-jsonrpc** 8.2.0 (MIT) | ebenso | Pfadliteral `node_modules/.pnpm/vscode-jsonrpc@8.2.0/node_modules/vscode-jsonrpc/lib/common/cancellation.js` (17 Pfade) |
| **vscode-languageserver-protocol** 3.17.5 (MIT) | ebenso | 27 Pfadliterale `…/vscode-languageserver-protocol@3.17.5/…` |
| **vscode-languageserver-types** 3.17.5 (MIT) | ebenso | 1 Pfadliteral; `DiagnosticSeverity`, `MarkupKind` |
| vscode-languageserver-textdocument (MIT) | ebenso | `FullTextDocument` (2), wahrscheinlich |
| **path-browserify** (MIT) | ebenso | `Path must be a string. Received` |
| **js-yaml** (MIT, Vitaly Puzrin) | in `mermaid/dist` vorgebündelt (`mermaid.core` Chunk) | `YAMLException`, „Function yaml.… is removed in js-yaml 4“ |
| **safari-14-idb-fix** (Apache-2.0) | in `dexie/dist` vorgebündelt | `!navigator.userAgentData&&/Safari\//.test(…)&&indexedDB.databases` (2 Stellen) |
| **workbox-expiration** (MIT) | Service-Worker (`generateSW` von vite-plugin-pwa/workbox-build), nicht unter den Wurzeln von `collect.mjs` | `asset_69`: `workbox:expiration:7.4.0`, `ExpirationPlugin` |
| **idb** (ISC, Jake Archibald) | Abhängigkeit von workbox-expiration, im Service-Worker | `asset_69`: Proxy-Wrapper `IDBCursor.prototype.advance…`, `[IDBDatabase,IDBObjectStore,IDBIndex,IDBCursor,IDBTransaction]` |

In der Hinweisdatei des Baus: `grep -c` auf „TypeFox“ (Langium, chevrotain-allstar), „Jake Archibald“, „langium“, „vscode-jsonrpc“, „path-browserify“, „safari-14-idb-fix“, „workbox-expiration“ → je 0; `js-yaml` nicht als Paket (nur Puzrin über pako der eigenen UI). Ursache: `collect.mjs` folgt nur den `dependencies` aus `package-lock.json`; was ein Paket in sein `dist/` einbündelt, steht dort nicht, und der Service-Worker bekommt seine Workbox-Module über `workbox-build`.

Nicht als FAIL gewertet (Hinweis H29): Laufzeit-Hilfen der Bauwerkzeuge im Asset, Vite (Preload-Helfer mit `vite:preloadError`, `modulepreload`), esbuild (`var p5e=t=>{throw TypeError(t)}` und Private-Field-Helfer), `getDefaultExportFromCjs` (CommonJS-Helfer), tslib-Helfer in dexie (0BSD, kein Hinweis nötig). Kein in `@internationalized/date` (optionaler Peer von bits-ui), `@opentelemetry/api`, `@cfworker/json-schema`, `@fluent/*` oder `core-js` (nur in `pdfjs-dist/legacy` und `web/pdf_viewer`, nicht importiert) gefundenes Merkmal.

### Kriterien (nur geänderte oder erneut geprüfte)

| ID | Ergebnis | Nachweis |
|---|---|---|
| F-O12-mac | **FAIL** | Liste der Web-Oberfläche unvollständig, siehe Tabelle oben (mind. zwölf Pakete im ausgelieferten JavaScript ohne Lizenztext, darunter Apache-2.0-Code von chevrotain und safari-14-idb-fix). Reproduktion: `asset_1` und `asset_69` wie im zweiten Durchgang entpacken (Symboladresse aus `nm -n … | grep asset_`, `zlib.decompressobj(31)`), dann `grep -c 'vscode-jsonrpc@8.2.0' asset_1` → 17, `grep -c LLStarLookahead asset_1` → 1, `grep -c 'workbox:expiration' asset_69` → 1; in `THIRD-PARTY.txt` `grep -c -E '^(langium|chevrotain|vscode-jsonrpc|path-browserify|idb|workbox-expiration|safari-14-idb-fix) '` → 0. Abhilfe-Vorschlag: in `collect.mjs` zusätzlich die Quellkarten der genommenen Pakete auswerten (`sources` mit `node_modules/…`, Lizenztext dann aus dem npm-Paket der passenden Version) und die Wurzeln um die Workbox-Module des Service-Workers ergänzen (workbox-build bzw. alle `workbox:*`-Kennungen in `sw.js`), oder `tools/ui` mit Quellkarten bauen und die Modulliste daraus nehmen. Alternative ohne Lizenzpflege: Frage an den Inhaber unten |
| O33-mac | **FAIL** | wie F-O12-mac. Sonst vollständig: alle 15 Dateien unter `app/bundle/licenses/` (darunter `webui/THIRD-PARTY.txt`, `boringssl-fiat.LICENSE`, `yarn.LICENSE`, ONNX Runtime) stehen als Teilstring in der gebauten Hinweisdatei; alle 685 Crates (Name und Version) aus `about-{app,worker,watchdog}.json` stehen darin; Abschnitte Rust-Crates, NOTICE-Dateien, MPL-2.0-Quellort, docling-pdf-Daten, JavaScript der eigenen UI, pdf.js-Teile, Literata, llama.cpp vorhanden |
| H25 | erledigt | `boringssl-fiat.LICENSE` `cmp` gleich `third_party/fiat/LICENSE` von `google/boringssl` Tag `0.20261105.0` (frisch per `curl`); steht in der Hinweisdatei („fiat-crypto authors“) |
| H26 | erledigt | `yarn.LICENSE` mit „MIT licensed. Copyright (c) 2023 Jeffrey Quesnelle and Bowen Peng.“ wie im eingebetteten Metal-Quelltext; Verweis auf den MIT-Text der llama.cpp-`LICENSE` im selben Abschnitt; steht in der Hinweisdatei |
| O23-mac | **PASS** | Abgleich `app/BERICHT.md` mit dem eigenen Bau (im gemounteten DMG, `find -type f`, `stat -f %z`, `shasum -a 256`): 19 = 19 Pfade, **18 gleich in Größe und SHA-256**, jetzt auch `CodeResources` und die Hinweisdatei; nur `Contents/MacOS/ragoxide` weicht im Hash ab (Größe gleich, H28, vom BERICHT so angekündigt). `app-files.sha256` des Baus = eigene Liste. Summe 317.721.857 Byte |
| O22-mac | **offene Entscheidung des Inhabers** (kein FAIL) | DMG 120.932.802 Byte (120,9 MB), entpackt 317.721.857 Byte (317,7 MB). Zielwert 150 MB nur für das DMG erfüllt |
| O21-mac, O25-mac, O29-mac, O30-mac, O12-mac | **PASS** wie im zweiten Durchgang | eigener Bau oben: Inhalt des DMG, ad-hoc-Signatur, Start und Ende aus dem DMG; kein Rust-Code und kein Bauskript-Schritt geändert |

### Fragen an den Inhaber

- **O22-mac:** Gilt der Zielwert 150 MB für das DMG (erfüllt) oder für die entpackte App (doppelt überschritten)?
- **Web-Oberfläche von llama-server:** RagOxide startet den Server mit `--no-webui` (`kb-llm/src/server.rs`), liefert die Oberfläche aber mit. Statt deren Lizenzliste weiter zu pflegen (rund 415 Pakete, vorgebündelte Teile nur über Quellkarten auffindbar, bei jedem Wechsel des llama.cpp-Tags neu): `llama-server` selbst ohne Web-Oberfläche bauen (CMake-Option von `tools/ui` bzw. ohne `llama-ui`), Archiv mit eigener Prüfsumme in `models.toml`. Folge: eigener Bau von llama.cpp in CI, F-O7-mac und `models.toml` ändern sich, der Abschnitt „Web interface“ entfällt.

### Hinweise (kein FAIL)

- **H29 Laufzeit-Helfer der Bauwerkzeuge:** Vite (Preload-Helfer, `modulepreload`), esbuild (Klassen- und Fehlerhelfer) und ein CommonJS-Helfer stehen im Asset. Übliche Praxis ist, sie nicht aufzuführen; der Vollständigkeit halber könnten Vite und esbuild (beide MIT) mit in die Liste.
- **H30 Angaben im BERICHT:** „60 gzip-Teile“ statt 70; „einziger erhaltener Kopfkommentar decimal.js“, tatsächlich auch der von pdf.js (Mozilla). Die Stichprobe im BERICHT nannte nur Pakete, die auch in der Liste stehen; das Verfahren hätte die vorgebündelten Teile nicht finden können.
- H27, H28 sowie H19, H20, H24 bleiben offen wie im zweiten Durchgang.

### Nicht geprüft

- O31-mac, F-O13-mac, Installation nach F-O13-mac und Start auf macOS 14 (B14).
- Lauf des Release-Workflows und CI auf `macos-latest` (O41-mac): nicht ausgelöst bzw. B1.
- Vollständige Modulliste der Web-Oberfläche: `tools/ui` nicht gebaut (fremder Bau-Code); Pakete, die fremden Code ohne Quellkarte vorgebündelt mitbringen, findet die Methode oben nicht. Die Tabelle oben ist deshalb eine Untergrenze.
- Ursache des E2E-Fehlers im 1. Versuch von CI 51354105853 (Log nicht mehr einsehbar).
- Sichtprüfung des DMG-Fensters (kein sichtbarer Bildschirm).

### Aufgeräumt

Beide App-Läufe über die eigene PID beendet und per `kill -0` bis zum Ende gewartet, `pgrep -x` leer, DMG ausgehängt (`disk7` ejected). Eigenes `HOME`, `TMPDIR`, `/tmp/pb3*`, Sparse-Checkout mit `node_modules`, entpackte Assets gelöscht. Im Worktree nur Bauergebnisse unter `target/` (ignoriert); `git status` vor dem Bericht sauber.

## Mac-Nacharbeit B12, vierter Durchgang (2026-12-23)

- Commit/Bereich: Branch `mac-dmg`, Kopf `e2b1c37` (gleich `origin/mac-dmg`). Geändert seit dem dritten Durchgang: ADR 0315 (llama-server auf macOS selbst bauen, ohne Weboberfläche) und ADR 0316 (Größenziel gilt für das DMG) über den Merge `0b5b154`, dann `e2b1c37`: `app/bundle/build-llama-server.sh` (neu), `build-macos.sh`, `notices.mjs`, `licenses/llama.cpp/` (neu `base64`, `llamafile-sgemm`, `ggllm`; entfernt `webui/`, BoringSSL, fiat, xxHash, SHA-1), `models.toml`, `kb-llm/src/platform.rs`, `kb-llm/tests/common/real.rs`, `kb-rag/tests/real/mod.rs`, `app/tests/bundle.rs`, `.github/workflows/{ci,release-macos}.yml`, `app/{BERICHT,README}.md`. Grundlage: F-O7/11/12-mac, O12/21/22/23/25/29/30/33/41/43-mac (`docs/abnahme-app.md`), F-F12-mac (`docs/abnahme-kb-llm.md`, soweit durch ADR 0315 geändert), ADR 0301, 0302, 0303, 0308, 0312, 0315, 0316.
- Prüfort: MacBook Pro M6, macOS 27.2.1, AppleClang 21.0.0.21000503, CMake 4.5.1. Eigener Bauort: `git archive HEAD` nach `/tmp/p12-4c867d/repo` (eigenes `target/`, eigener `target/llama-server-build/`, kein Cache des Bau-Agenten).
- Gesamtergebnis: **FAIL**, nur noch wegen der Lizenzhinweise. Der eigene Bau von `llama-server` hält alles, was ADR 0315 verlangt (Quelle per Prüfsumme gesperrt, Metal, keine Weboberfläche, kein TLS, statisch, arm64, macOS 14.0), das DMG ist 114,7 MB, sauber signiert und startet. In `llama-server` steckt aber Code mit Herkunftsvermerk, der in der Hinweisdatei für llama-server fehlt: die `expf`-Routinen aus Arms optimized-routines (gar nicht in der Datei) und die Pillow-Resampling-Routine (Text nur zufällig im Abschnitt von ONNX Runtime). F-O12-mac und O33-mac sind deshalb FAIL. Alles andere ist PASS oder NICHT TESTBAR.

### Prüfbefehle

| Befehl | Ergebnis |
|---|---|
| `git pull` | „Already up to date“, Kopf `e2b1c37` |
| `git ls-remote https://github.com/ggml-org/llama.cpp refs/tags/b12359` | `b1b770d90d94cad9e9ea5b993bdbc383a522fb28` = `commit=` im Skript = `source` in `models.toml` |
| `app/bundle/build-llama-server.sh /tmp/p12-4c867d/out` (im Export) | Exit 0, 28 s (263 Ninja-Schritte). Archiv frisch von `codeload.github.com` geladen, 38.905.965 Byte, SHA-256 `ae855667…ddde1acb4` = `models.toml`. CMake: Accelerate als BLAS, Metal, „Git repository not found“ (Build-Info aus den Schaltern). Ergebnis `llama-server` 20.253.360 Byte, SHA-256 `de9db34767f693bfeca77503cf5b12ad367217ab9d4bc5147811bb145ae6b782`, dazu `LICENSE` 1.078 Byte |
| Gegenprobe: ein Bit im Quellarchiv gekippt (Größe gleich) | Exit 1: „… does not match models.toml: 38905965 bytes, SHA-256 ae7b0997…; expected 38905965 bytes, ae855667…“, kein Ausgabeordner angelegt |
| Gegenprobe: ein Byte angehängt | Exit 1: „… 38905966 bytes, SHA-256 09e15d06…“. Archiv danach zurückkopiert, SHA-256 wieder `ae855667…` |
| Zweiter Bau im selben Pfad (`build/` und `stamp` gelöscht) | SHA-256 wieder `de9db347…`, `cmp` gleich: **bei gleichem Pfad und gleicher Toolchain bytegleich** (siehe „Prüfsumme des gebauten Programms“) |
| `lipo -archs`; `otool -l` (`LC_BUILD_VERSION`); `otool -L`; `LC_RPATH` | `arm64`; `minos 14.0`, `sdk 27.2`; nur Accelerate, Foundation, Metal, MetalKit, CoreFoundation, `libSystem`, `libc++`, `libobjc` (alle `/System` bzw. `/usr/lib`); kein `LC_RPATH` |
| Weboberfläche: `build/tools/ui/ui.cpp`; Python-Suche nach gzip-Kopf `1f 8b 08`; `nm \| grep asset_`; `strings -a \| grep -ciE '_app/immutable\|workbox\|mermaid\|svelte\|katex'` | `std::array<llama_ui_asset, 0> g_assets` (694 Byte); **0** gzip-Köpfe im Programm; 0 Symbole `asset_*`; 0 Treffer |
| TLS: `nm \| grep -ciE 'EVP_\|SSL_\|BIO_\|X509\|boringssl\|openssl'`; `strings -a` | 0 Symbole; nur `httplib::ClientImpl::is_ssl`/`shutdown_ssl` (Rümpfe ohne TLS) und die Meldungen „HTTPS requested but CPPHTTPLIB_OPENSSL_SUPPORT is not defined“, „-DLLAMA_OPENSSL=ON (default, …)“ |
| `llama-server --version`; `--list-devices` (eigenes `HOME`/`TMPDIR`) | `version: 1.0.0-dev (build 12359, commit b1b770d90)`, „built with AppleClang 21.0.0.21000503 for Darwin arm64“; `MTL0: Apple M6 (25559 MiB …)`, `BLAS: Accelerate` |
| `codesign -dv` auf `llama-server` | `flags=0x20002(adhoc,linker-signed)`, `Signature=adhoc` |
| `mise exec pnpm@12.6.0 -- bash app/bundle/build-macos.sh` (im Export, kalter Rust-Bau) | Exit 0, alle Prüfschritte des Skripts bestanden; Bau von `llama-server` aus dem eigenen Cache (Stempel gleich). DMG 114.670.477 Byte, SHA-256 `11a62f58b85647e04a3899401484893a9f29840a4877a1d612f2eb9ec96bfbfd` (= `SHA256SUMS`); Hinweisdatei 1.070.907 Byte, `89f3cf0f…ef3566d41` (= Wert im BERICHT, bytegleich) |
| `hdiutil attach -nobrowse -readonly -mountpoint /tmp/p12-4c867d/mnt`; `hdiutil imageinfo` | UDIF ULFO (lzfse). Inhalt: `RagOxide.app`, `Applications` → `/Applications`, `LICENSE.md` (`cmp` = Repo), `THIRD-PARTY-NOTICES.txt` (`cmp` = Datei des Baus) |
| `codesign --verify --deep --strict --verbose=2`; `codesign -dv` je Datei | „valid on disk“, „satisfies its Designated Requirement“; App, `ragoxide`, Worker, Wächter `flags=0x10002(adhoc,runtime)`, `llama-server` `0x20002(adhoc,linker-signed)`, alle `Signature=adhoc` |
| `spctl -a -vv` | `rejected` (erwartet, ad hoc, ADR 0302) |
| `lipo`, `otool -L`, `otool -l` für die vier Mach-O-Dateien der App | alle `arm64`, `minos 14.0`; keine Abhängigkeit außerhalb von `/System`/`/usr/lib`, kein `LC_RPATH` außerhalb des Bundles; kein `.dSYM`, kein `*fake*` |
| `Info.plist` | `CFBundleShortVersionString` 0.1.0, `CFBundleVersion` 0.1.0, `LSMinimumSystemVersion` 14.0; DMG-Name `RagOxide_0.1.0_aarch64.dmg` |
| App aus dem gemounteten DMG, `HOME=/tmp/p12-4c867d/home-7029bb`, `TMPDIR=/tmp/p12-7029bb-t`; vorher `pgrep -x` auf ragoxide, llama-server, kb-llm-watchdog leer | Protokoll `start, version 0.1.0`, `ready after 190 ms`; `vmmap`: außer System nur `…/RagOxide.app/Contents/MacOS/ragoxide`. Ende über `NSRunningApplication.terminate` der eigenen PID 90054: `shutdown done after 0 ms`, Prozess nach `kill -0` weg. Danach `TMPDIR` leer, `pgrep -x` leer, `.app` unverändert (Liste aller SHA-256 = `app-files.sha256`) |
| `RAGOXIDE_TEST_APP_BUNDLE=<mnt>/RagOxide.app cargo test -p ragoxide-app --locked --test bundle` | 5 passed (darunter `the_llama_server_build_follows_models_toml`, `the_programs_of_a_built_app_run_from_the_bundle`) |
| `cargo fmt --all --check` | Exit 0 |
| `cargo clippy --workspace --all-targets --locked -- -D warnings`; `-p ragoxide-app --all-targets` ohne und mit `--features mock-backend` | je Exit 0 |
| `TMPDIR=/tmp/p12-575609/ cargo test --workspace --locked --no-fail-fast` | Exit 0: **1115 passed, 0 failed, 4 ignored**; `kb-core/tests/manifest.rs` 26 passed; `the_runtime_follows_the_platform` ok. Im `TMPDIR` blieb `kb-parse-tests/<pid>/caller-work-*` zurück (Paket kb-parse, auf dem Branch nicht geändert; H34) |
| `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked` | Exit 0 |
| `cargo deny check` | advisories ok, bans ok, licenses ok, sources ok (nur Duplikat-Warnungen) |
| `gh run view 51368205257` | Kopf `e2b1c37`, Ereignis `push`, `success`: „fmt, clippy, test, deny“ (16 min), **„llama-server for macOS (own build)“** (3 min, Cache leer, AppleClang 21.0.0.21000101 aus Xcode 26.6, Ausgabe `llama-server: 4299f6ea…fad512`, Cache danach gespeichert), „ui lint, typecheck, test, build, e2e“ |
| `.github/workflows/release-macos.yml` gelesen | nur Tag `v*` und `workflow_dispatch`, `contents: read`, Ninja per Homebrew, Bau über `build-macos.sh`, Artefakt mit DMG, `SHA256SUMS`, Hinweisdatei, `app-files.sha256`, Release-Notizen; Entwurf nur bei Tag, `contents: write` nur im Job `draft`. Nicht ausgelöst |

### Inhalt des Bundles (O23-mac, eigener Bau)

| Datei | Größe | SHA-256 eigener Bau | gegen `app/BERICHT.md` |
|---|---|---|---|
| `Contents/_CodeSignature/CodeResources` | 3644 | `ded78502…e3fa991` | Größe gleich, Hash anders (hängt an `llama-server`) |
| `Contents/Info.plist` | 964 | `70591b7a…6df0d3` | gleich |
| `Contents/MacOS/kb-llm-watchdog` | 601296 | `fb880e60…413eee` | gleich |
| `Contents/MacOS/kb-parse-worker` | 44708656 | `78a4555e…40197f` | gleich |
| `Contents/MacOS/ragoxide` | 239146432 | `383d7cae…80eca9` | Größe gleich, Hash anders (H28, angekündigt) |
| `Contents/Resources/icon.icns` | 16064 | `fb58a40c…0c50c5` | gleich |
| `Contents/Resources/THIRD-PARTY-NOTICES.txt` | 1070907 | `89f3cf0f…ef3566d41` | gleich |
| `Contents/Resources/llama-server/LICENSE` | 1078 | `94f29bbe…f1d010d` | gleich (= `LICENSE` der Quelle) |
| `Contents/Resources/llama-server/llama-server` | 20253360 | `de9db34767f693bfeca77503cf5b12ad367217ab9d4bc5147811bb145ae6b782` | Größe gleich, Hash anders (anderer Baupfad, siehe unten) |

9 = 9 Pfade, 6 bytegleich, 3 abweichend nur dort, wo der BERICHT es ankündigt. Summe 305.802.401 Byte (`du` 298.652 KiB).

### Lizenzen: eigene Suche im eigenen Bau (F-O12-mac, O33-mac)

**Methode.** Übersetzte Quellen aus `ninja -t commands llama-server` (211 Dateien), dazu alle eingebundenen Header aus `ninja -t deps` ohne SDK (zusammen 602 Dateien), dazu die 36 eingebetteten Metal-Quellen (`build/ggml/src/ggml-metal/autogenerated/*.metal`) und `ggml-metal/kernels/*`. Darin `grep -iE 'copyright|licen[cs]e|public domain|\(c\) [0-9]|adapted from|ported from|based on|taken from|borrowed from'` (112 Dateien mit Treffern, jeder Treffer gelesen); dann im Programm per `nm -C`/`strings -a` nachgesehen, ob der Teil wirklich gelinkt ist.

**Vorhanden und richtig.** `cmp` gleich mit der Quelle: `cpp-httplib.LICENSE` (`vendor/cpp-httplib/LICENSE`), `nlohmann-json.LICENSE` (`licenses/LICENSE-jsonhpp`), `sha256.LICENSE`, `rotate-bits.LICENSE` (`vendor/hash/…`; `sha256.c` bindet `rotate-bits.h` ein). Jede Zeile wörtlich im Kopf der Quelle: `base64.LICENSE` (`common/base64.hpp`, Unlicense), `llamafile-sgemm.LICENSE` (`ggml-cpu/llamafile/sgemm.cpp`, „Copyright 2024 Mozilla Foundation“), `miniaudio.LICENSE`, `stb_image.LICENSE`, `subprocess.LICENSE`. `ggllm.LICENSE` passt zu „adapted from https://github.com/cmp-nct/ggllm.cpp [MIT License]“ in `src/llama-vocab.cpp`; `yarn.LICENSE` zu `ops.cpp` und `rope.metal`. Im Programm gelinkt: `stbi_` 153, `ma_decoder` 17, `subprocess_` 18, httplib 2617, nlohmann 259, base64 16, `sgemm` 2, `ggml_rope_yarn` 1, `_sha256_*`. Alle 11 Dateien unter `licenses/llama.cpp/` und beide von ONNX Runtime stehen als Teilstring in der gebauten Hinweisdatei. Webui, BoringSSL, fiat, xxHash, SHA-1 sind aus dem Abschnitt llama.cpp entfernt.

**Richtig entfernt.** xxHash und SHA-1 werden zwar übersetzt (`libvendor-hash.a` enthält `_XXH*`), der Linker nimmt sie aber nicht: `nm` auf das Programm zeigt kein `XXH`/`sha1`-Symbol außer `httplib::detail::sha1`. Die OpenVINO-Funktion in `ggml-cpu/vec.h` („borrowed from … openvino“) steht unter `__ARM_FEATURE_SVE`, das auf Apple-Chips nicht gesetzt ist. Keine `Copyright`-Zeichenkette im Programm außer YaRN.

**Fehlt (FAIL).**

| Teil | Quelle im eigenen Bau | Im Programm | Lizenz | In der Hinweisdatei |
|---|---|---|---|---|
| **Arm optimized-routines** (`expf`-Näherung) | `ggml/src/ggml-cpu/vec.h` Z. 1186, 1232, 1282, 1352, 1405, 1452: „adapted from arm limited optimized routine“ (`ggml_v_expf`, `ggml_v_silu` u. a.), Zweig `__ARM_NEON && __aarch64__`, also auf arm64 übersetzt | ja (inline in ggml-cpu) | MIT OR Apache-2.0 WITH LLVM-exception, „Copyright (c) … Arm Limited“ | **nein**. `grep -ci 'arm limited\|optimized-routines'` trifft nur KleidiAI (BSD-3, „Copyright 2024-2025 Arm Limited“, Abschnitt ONNX Runtime) |
| **Pillow** (Resampling Bilinear/Bicubic/Lanczos) | `tools/mtmd/mtmd-image.cpp` Z. 202: „Adapted from https://github.com/python-pillow/Pillow/blob/main/src/libImaging/Resample.c“ | ja: `img_tool::resize_pillow` | HPND („copyright notice and this permission notice appear in supporting documentation“) | **nicht für llama-server**. Der HPND-Text von Pillow steht nur zufällig in den ThirdPartyNotices von ONNX Runtime (Zeile 19586 ff.), dem Leser ist nicht erkennbar, dass er auch `llama-server` betrifft |

Maßstab ist der des Baus selbst: Der Abschnitt nimmt ggllm.cpp und YaRN aus genau solchen Herkunftsvermerken auf; dieselbe Suche findet die zwei Teile oben. Reproduktion: `grep -n 'adapted from arm limited' <src>/ggml/src/ggml-cpu/vec.h` → 6 Zeilen; `grep -n 'Adapted from https://github.com/python-pillow' <src>/tools/mtmd/mtmd-image.cpp` → 1; `nm -C <app>/Contents/Resources/llama-server/llama-server | grep resize_pillow` → `img_tool::resize_pillow`; in `THIRD-PARTY-NOTICES.txt` ab der Überschrift „llama.cpp (llama-server, own build)“ bis „ONNX Runtime“ (`sed -n 14519,14807p`) `grep -ciE 'pillow|optimized-routines|arm limited'` → 0. Abhilfe: zwei Einträge in `notices.mjs`/`licenses/llama.cpp/` (Text von `ARM-software/optimized-routines` `LICENSE` bzw. Pillow `LICENSE`), Stand je nach eigener Wahl festhalten.

**Prüfen lassen (kein FAIL).** `src/llama-sampler.cpp` Z. 3302/3366: DRY-Sampler „Ported from Koboldcpp, original PR … (Original author: pi6am)“; koboldcpp steht unter AGPL-3.0. Ob der Urheber den Teil für llama.cpp unter MIT freigegeben hat, steht nicht in der Quelle (Frage an den Inhaber, H32). Weitere Vermerke sind nur Algorithmen ohne übernommenen Code (Z-Algorithmus „public domain“, SentencePiece-Viterbi „based on … algorithm“, Abramowitz-Stegun, torchvision-Gewichte als Verhaltensreferenz). `src/unicode-data.cpp` ist aus Unicode-Daten erzeugt (`scripts/gen-unicode-data.py`); die Unicode-Lizenz steht über Rust-Crates bereits sechsmal in der Datei (H33).

### Prüfsumme des gebauten Programms (ADR 0315, F-O7-mac, F-F12-mac)

- Zwei eigene Bauten im selben Pfad: bytegleich (`de9db347…`). Bau des Agenten im Worktree: `85397aa0…`, gleiche Größe, anderer `LC_UUID`. CI: `4299f6ea…` mit AppleClang 21.0.0.21000101. Ursache der Abweichung zwischen meinem und dem Bau des Agenten ist der **Baupfad**: `strings -a` findet 279 absolute Quellpfade (`__FILE__` in `GGML_ASSERT`/Logs), im Bau des Agenten `/Users/kerker/dev/tools/RagOxide-wt/b12/target/llama-server-build/src/…`, in meinem `/tmp/p12-4c867d/…`. Zwischen Xcode-Fassungen kommt der Compiler dazu.
- **Bewertung: vertretbar.** Der Runner wechselt Xcode ohne Zutun (CI zeigt schon heute eine andere Clang-Fassung als der M6), eine feste Prüfsumme in `models.toml` bräche den Bau. Die Kette bleibt geschlossen: Quelle per SHA-256 und Größe gesperrt (Gegenprobe oben), Schalter fest und per Test mit `models.toml` verglichen, Version im Programm vom Skript geprüft. Die Begründung im BERICHT („Mach-O-UUID, Code des Compilers“) nennt den Hauptgrund aber nicht; mit `-ffile-prefix-map` wäre der Bau je Xcode-Fassung reproduzierbar (H31).
- **Wo festgehalten:** Das Skript gibt `llama-server: <sha256>` aus (Log von CI und Release); `build-macos.sh` schreibt `app-files.sha256` (Artefakt des Release-Workflows, nicht im Entwurf des Release; aus dem DMG jederzeit neu zu berechnen); `app/BERICHT.md` nennt den Bau des Agenten. Für F-O7-mac in der Fassung von ADR 0315 reicht das.
- **Tests (F-F12-mac/F40-mac):** `verify_server` in kb-llm und kb-rag prüft unter macOS nur, ob die Datei da ist. Selbst probiert: `RAGOXIDE_TEST_LLAMA_SERVER_DIR` auf meinen Bau → Prüfung besteht, dann „the model of Fast with drafter is required“ (kb-llm) bzw. „…/embeddinggemma-2/… cannot be read“ (kb-rag) mit leerem Modellordner; auf einen Ordner ohne `llama-server` → „…/llama-server cannot be read: no file (… must name the folder of llama-server)“; auf einen Ordner mit `/usr/bin/true` als `llama-server` → **Prüfung besteht** ebenso. Kein FAIL (ADR 0315 überlässt dem Bau die Form), aber eine Prüfung von `--version` auf `build 12359, commit b1b770d90` wäre der naheliegende Ersatz für die Prüfsumme (H39).

### Kriterien

| ID | Ergebnis | Nachweis |
|---|---|---|
| F-O7-mac (in der Fassung von ADR 0315) | **PASS** | Bau aus der per SHA-256 und Größe gesperrten Quelle, Abbruch bei einem gekippten Bit oder einem Byte mehr; im Bundle unter `Contents/Resources/llama-server/` nur `llama-server` und `LICENSE`; Metal eingebettet (`--list-devices` MTL0); `kb-parse-worker` und `kb-llm-watchdog` in `Contents/MacOS/`; alles arm64, keine Bibliothek außerhalb von System und Bundle. Der Text des Kriteriums nennt noch das Archiv (H35) |
| F-O11-mac | **PASS** (Lauf NICHT TESTBAR) | Workflow gelesen: Auslöser, Rechte, Ninja, Artefakt, nur Entwurf; nicht ausgelöst |
| F-O12-mac | **FAIL** | Arm optimized-routines fehlen, Pillow nicht für llama-server genannt; Reproduktion oben. Sonst vollständig: alle übrigen eingebauten Teile mit richtigem Text, Webui/TLS-Teile entfernt, `LICENSE.md` im DMG |
| O12-mac | **PASS** | `otool -L` der App ohne ONNX-Runtime-Bibliothek; `vmmap` beim Lauf: außer System nur die eigene Programmdatei |
| O21-mac | **PASS** (Installation nach F-O13-mac NICHT TESTBAR) | DMG mit ad-hoc signierter App, Verweis `/Applications`, alle Programme arm64; Start aus dem DMG als normaler Benutzer |
| O22-mac (nach ADR 0316) | **PASS** | DMG 114.670.477 Byte (114,7 MB, 109,4 MiB) < 150 MB. Entpackt 305.802.401 Byte (305,8 MB): `ragoxide` 239,1 MB, `kb-parse-worker` 44,7 MB, `llama-server` 20,3 MB, Wächter 0,6 MB, Ressourcen 1,1 MB (nur genannt, kein Kriterium) |
| O23-mac | **PASS** | Tabelle oben: Liste im BERICHT gegen den eigenen Bau 9 = 9, Abweichungen nur wie angekündigt; keine `.dSYM`, kein Fake-Server, keine Test-/Korpusdaten, keine Modelle; `llama-server` aus der Quelle von `models.toml` |
| O25-mac | **PASS** | `otool -L`/`-l` für alle vier Programme oben; alle drei Programme starten (App aus dem DMG; Worker und `llama-server --version` über `tests/bundle.rs` gegen das DMG) |
| O29-mac | **PASS** | 0.1.0 in `Info.plist` (beide Schlüssel), DMG-Name und Workspace (Skript prüft) |
| O30-mac | **PASS** | `codesign --verify --deep --strict` gültig, alle `Signature=adhoc`; `llama-server` nur Linker-Signatur ohne `runtime` (H36). Kein Geheimnis im Repo |
| O33-mac | **FAIL** | wie F-O12-mac. Sonst alle Abschnitte da (Rust-Crates, NOTICE, MPL-Quellort, docling-Daten, npm der UI, pdf.js, Literata, llama.cpp, ONNX Runtime) |
| O41-mac | **PASS** für CI, Release-Workflow **NICHT TESTBAR** | CI 51368205257 auf `e2b1c37` grün, inklusive neuem Job „llama-server for macOS (own build)“ auf `macos-latest`; Release nach Auftrag nicht ausgelöst |
| O43-mac | **PASS** (Hinweis H37) | `app/README.md` beschreibt den eigenen Bau, Schalter, Prüfungen, Signatur von `llama-server`, Hinweisdatei; Gatekeeper-Text unverändert vorhanden |
| F-F12-mac (soweit durch ADR 0315 geändert) | **PASS** (echte Läufe NICHT TESTBAR) | `server_file` findet `llama-server` ohne Archiv; Test `the_runtime_follows_the_platform` belegt Windows (Archiv, alle Prüfsummen) und macOS (Programm ohne Archiv und Prüfsumme, Quellarchiv mit SHA-256); kb-llm- und kb-rag-Tests nutzen unter macOS das gebaute Programm (selbst probiert, oben). Windows-Eintrag in `models.toml` unverändert; `kb-core/tests/manifest.rs` unverändert (`git diff origin/main...HEAD -- kb-core` leer), 26 grün. Ohne Modelle nur bis zur Modellprüfung |
| ADR 0301 | **PASS** | Metal an und eingebettet, `MTL0: Apple M6` |
| ADR 0302 | **PASS** | ad-hoc signiertes DMG, `spctl` `rejected` wie erwartet |
| ADR 0303 | **PASS** | Wächter im Bundle startet `llama-server` (`tests/bundle.rs`), App endet ohne Restprozesse |
| ADR 0308 | **PASS** | `minos 14.0` für alle vier Programme, `LSMinimumSystemVersion` 14.0 |
| ADR 0312 | **PASS** | Skriptprüfung „kein docling-pdf/kb-core mock in der App“ bestanden |
| ADR 0315 | **PASS** bis auf die Lizenzhinweise (F-O12-mac) | Bau, Schalter, Quelle, CI-Job, Prüfsummen-Regel wie oben |
| ADR 0316 | **PASS** | O22-mac misst das DMG |

### Hinweise (kein FAIL)

- **H39 Tests prüfen nur das Vorhandensein:** siehe oben; Vorschlag `--version`-Prüfung in `verify_server`.
- **H31 Baupfad im Programm:** `llama-server` enthält 279 absolute Pfade des Bau-Rechners, beim lokalen Bau des Agenten mit dem Benutzernamen (`/Users/kerker/…`), bei CI `/Users/runner/…`. Mit `-ffile-prefix-map=<src>=.` (bzw. `-fmacro-prefix-map`) verschwänden die Pfade und der Bau würde je Xcode-Fassung bytegleich. Die Begründung im BERICHT dazu ergänzen.
- **H32 DRY-Sampler aus koboldcpp:** Herkunft und Lizenz klären (siehe oben).
- **H33 Unicode-Daten:** `unicode-data.cpp` stammt aus der Unicode-Datenbank; der Text steht schon über Rust-Crates in der Datei. Optional im Abschnitt llama.cpp darauf verweisen.
- **H34 Rest im TMPDIR:** `kb-parse-tests/<pid>/caller-work-*` blieb nach `cargo test --workspace` zurück (kb-parse, nicht Teil dieses Branches).
- **H35 Abnahmetexte nicht nachgezogen:** F-O7-mac, F-F12-mac, F40-mac und F-O12-mac nennen noch das macOS-Archiv bzw. dessen Lizenzdateien; ADR 0315 kündigt die Anpassung an. Geprüft wurde nach ADR 0315.
- **H36 `llama-server` ohne Hardened Runtime:** nur `adhoc,linker-signed`; für ad hoc ohne Folge, für eine spätere Notarisierung nachsignieren.
- **H37 README:** `app/README.md` nennt als Voraussetzungen noch nicht CMake, Ninja und die Command Line Tools, „schreibt nur unter `target/macos-bundle/` und `target/release/`“ (auch `target/llama-server-build/`), und in Punkt 5 steht noch „das llama.cpp-Archiv verlangt 13.3“.
- **H38 Quelle von `codeload.github.com`:** GitHub erzeugt das Archiv bei Abruf; ändert GitHub die Erzeugung, bricht der Bau mit Prüfsummenfehler ab (sicher, aber dann Neuaufnahme nötig).
- H19, H20, H24, H27, H28 bleiben offen wie zuvor.

### Nicht geprüft

- O31-mac, F-O13-mac, Installation in der Umgebung nach F-O13-mac und Start auf macOS 14 (B14).
- Lauf des Release-Workflows (nach Auftrag nicht ausgelöst).
- Echte Läufe von kb-llm/kb-rag mit Modellen (keine Modelle auf dem Gerät); nur bis zur Prüfung der Server- und Modelldateien.
- Freigabe des DRY-Codes durch den Urheber (H32), nur nach der Quelle beurteilt.
- Sichtprüfung des DMG-Fensters (kein sichtbarer Bildschirm).

### Aufgeräumt

App über die eigene PID beendet und per `kill -0` bis zum Ende gewartet, `pgrep -x` auf ragoxide, llama-server, kb-llm-watchdog leer, DMG ausgehängt (`disk7` ejected). Export mit eigenem `target/` und Bauordner, eigenes `HOME`, `TMPDIR`, Test-`TMPDIR` (`/tmp/p12-4c867d`, `/tmp/p12-7029bb-t`, `/tmp/p12-575609`) gelöscht. Im Worktree nur Bauergebnisse unter `target/` (ignoriert); `git status` vor dem Bericht sauber.

## Mac-Nacharbeit B12, fünfter Durchgang (2026-12-23)

- Commit/Bereich: Branch `mac-dmg`, Kopf `2b2b68e` (gleich `origin/mac-dmg`). Geändert seit dem vierten Durchgang: `00a43a6` (Abnahmetexte F-O7-mac, F-O12-mac, O23-mac, O33-mac, F-F1-mac, F-F12-mac, F40-mac, F44-mac auf ADR 0315) und `2b2b68e` (`licenses/llama.cpp/` neu `arm-optimized-routines`, `pillow`, `whisper.cpp`, `dry-koboldcpp`, `unicode`; `notices.mjs`; `build-llama-server.sh` mit `-ffile-prefix-map` und Pfadprüfung; `verify_server` in kb-llm/kb-rag prüft `--version`; `app/README.md`, `app/BERICHT.md`, Kommentar in `models.toml`).
- Prüfort: MacBook Pro M6, macOS 27.2.1, AppleClang 21.0.0.21000503. Eigene Bauorte: zwei Exporte `git archive HEAD` nach `/tmp/p125-0f584c/{a,b}` (je eigenes `target/`, eigener `target/llama-server-build/`).
- Gesamtergebnis: **FAIL**, wieder nur wegen der Lizenzhinweise. Die fünf neuen Einträge sind richtig (Arm, Pillow `cmp`-gleich mit der Quelle; DRY-Freigabe im PR belegt; whisper.cpp und Unicode passend). Die eigene Suche mit den vom Bau nicht benutzten Mustern `ref:` und `SPDX-FileCopyrightText` sowie in `vendor/` (vom Bau ausgenommen) findet aber noch zwei gelinkte Teile fremder Urheber unter MIT ohne deren Copyright-Vermerk: die FP16-Umrechnung aus **Maratyszcza/FP16** und **Grisu2 (Loitsch) und UTF-8-Decoder (Hoehrmann)** in nlohmann/json. F-O12-mac und O33-mac sind deshalb FAIL. `-ffile-prefix-map`, Bytegleichheit, `--version`-Tests, README und Abnahme-Umstellung sind PASS.

### Prüfbefehle

| Befehl | Ergebnis |
|---|---|
| `git pull` | „Already up to date“, Kopf `2b2b68e` |
| `app/bundle/build-llama-server.sh <export>/out` in Export a, dann in Export b (je frisch) | je Exit 0, 27 s, 263 Ninja-Schritte; beide `llama-server: 37f89f9a68ff52958be1b53d728672d7b7eb651f2009c64f3c2bd2cee2582dee`, 20.236.848 Byte; `cmp` a/b gleich. Bau des Agenten im Worktree (`/Users/kerker/…/b12/target/llama-server-build/build/bin/llama-server`, 17:20) ebenfalls `37f89f9a…`: **drei Bauten in drei verschiedenen Pfaden bytegleich** (vorher 3 verschiedene Hashes je Pfad). Stempel enthält `file-prefix-map`, alter Cache wird also neu gebaut |
| `ninja -t commands llama-server` (Export b) | jeder Compileraufruf trägt `-ffile-prefix-map=<src>=.` und `-ffile-prefix-map=<build>=build`; Metal-Quellen nur als eingebetteter Text |
| `strings -a llama-server \| grep -c /Users`; `grep -E '/tmp\|/private\|p125'` | **0**; einziger Treffer `/tmp/perf-metal-%d.gputrace` (Zeichenkette von ggml, kein Baupfad). Dateinamen erscheinen relativ (`tools/server/server.cpp`) |
| CI-Log 51381417656, Job „llama-server for macOS (own build)“ | AppleClang 21.0.0.21000101, `llama-server: f881c085…1247d4` (anderer Compiler, erwartet; keine Prüfsumme in `models.toml`) |
| `RAGOXIDE_TEST_LLAMA_SERVER_DIR` = eigener Bau, Modellordner leer; `cargo test -p kb-llm --test real_server`, `-p kb-rag --test real_models` | Serverprüfung besteht, Abbruch erst bei „the model of Fast with drafter is required“ bzw. „…/embeddinggemma-2/… cannot be read“ |
| Gegenprobe: Ordner mit `/usr/bin/true` als `llama-server` | kb-llm und kb-rag: „…/llama-server is not the build of models.toml: expected "build 12359, commit b1b770d90", got ""“ (**vorher bestand diese Probe**, H39 erledigt) |
| Gegenprobe: leerer Ordner | „…/llama-server cannot be read: no file (… must name the folder of llama-server)“ |
| `mise exec pnpm@12.6.0 -- bash app/bundle/build-macos.sh` (Export a, kalter Rust-Bau) | Exit 0, alle Prüfschritte des Skripts bestanden (inkl. neuer Pfadprüfung). DMG 114.630.483 Byte, SHA-256 `02c9399211075df3d5c24876dfcba6a8fba1f699c84653dd757f61c104d86b04` (= `SHA256SUMS`); Hinweisdatei 1.088.864 Byte, `545ad7ea…5f7341`, `cmp` gleich mit der Datei des Agenten |
| `hdiutil attach -nobrowse -readonly -mountpoint …/mnt` | Inhalt `RagOxide.app`, `Applications` → `/Applications`, `LICENSE.md` (`cmp` = Repo), `THIRD-PARTY-NOTICES.txt` (`cmp` = Datei des Baus) |
| `codesign --verify --deep --strict --verbose=2`; `codesign -dv` je Programm; `lipo -archs` | „valid on disk“, „satisfies its Designated Requirement“; App, Worker, Wächter `0x10002(adhoc,runtime)`, `llama-server` `0x20002(adhoc,linker-signed)`, alle `Signature=adhoc`, alle `arm64`; `llama-server` im Bundle `cmp`-gleich mit Bau b |
| `spctl -a -vv` | `rejected` (erwartet, ad hoc, ADR 0302) |
| Probe: `ragoxide` aus dem gemounteten DMG mit `HOME=/tmp/p125-0f584c/home-186089`, `TMPDIR=/tmp/p125-186089-t`; vorher `pgrep -x` auf ragoxide, llama-server, kb-llm-watchdog, kb-parse-worker leer | Protokoll `start, version 0.1.0`, `ready after 197 ms`; `vmmap` der PID 40694: außer System nur `…/RagOxide.app/Contents/MacOS/ragoxide`. Ende über `NSRunningApplication.terminate` nur dieser PID, gewartet per `kill -0`: `shutdown done after 0 ms`. Danach `TMPDIR` leer, `pgrep -x` leer, `.app` unverändert (Liste aller SHA-256 vor/nach gleich) |
| `RAGOXIDE_TEST_APP_BUNDLE=<mnt>/RagOxide.app cargo test -p ragoxide-app --locked --test bundle` | 5 passed |
| `cargo fmt --all --check` | Exit 0 |
| `cargo clippy --workspace --all-targets --locked -- -D warnings`; `-p ragoxide-app --all-targets` ohne und mit `--features mock-backend` | je Exit 0 |
| `TMPDIR=/tmp/p125-40d950/ cargo test --workspace --locked --no-fail-fast` | Exit 0: **1115 passed, 0 failed, 4 ignored**. Rest `kb-parse-tests/<pid>/…` im `TMPDIR` wie H34 |
| `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked` | Exit 0 |
| `cargo deny check` | advisories ok, bans ok, licenses ok, sources ok |
| `gh run view 51381417656` | Kopf `2b2b68e`, Ereignis `push`, `success`: „llama-server for macOS (own build)“, „fmt, clippy, test, deny“, „ui lint, typecheck, test, build, e2e“ |
| Release-Workflow | nicht ausgelöst |

### Dateiliste der `.app` (O23-mac)

| Datei | Größe | SHA-256 eigener Bau | gegen `app/BERICHT.md` |
|---|---|---|---|
| `Contents/_CodeSignature/CodeResources` | 3644 | `82eeddd7…cd2fcb` | gleich |
| `Contents/Info.plist` | 964 | `70591b7a…6df0d3` | gleich |
| `Contents/MacOS/kb-llm-watchdog` | 601296 | `fb880e60…413eee` | gleich |
| `Contents/MacOS/kb-parse-worker` | 44708656 | `78a4555e…40197f` | gleich |
| `Contents/MacOS/ragoxide` | 239146432 | `15834178…c0ce78` | Größe gleich, Hash anders (H28, angekündigt) |
| `Contents/Resources/icon.icns` | 16064 | `fb58a40c…0c50c5` | gleich |
| `Contents/Resources/llama-server/LICENSE` | 1078 | `94f29bbe…f1d010d` | gleich |
| `Contents/Resources/llama-server/llama-server` | 20236848 | `37f89f9a…2582dee` | **gleich** (dank `-ffile-prefix-map`) |
| `Contents/Resources/THIRD-PARTY-NOTICES.txt` | 1088864 | `545ad7ea…5f7341` | gleich |

9 = 9 Pfade, 8 bytegleich, nur `ragoxide` abweichend wie angekündigt.

### Lizenzen: eigene Suche im eigenen Bau (F-O12-mac, O33-mac)

**Methode.** Export b: 211 übersetzte Quellen aus `ninja -t commands llama-server`, 602 eingebundene Dateien aus `ninja -t deps` ohne SDK (deckt auch die Unity-Dateien von `src/` und `mtmd` ab), 36 eingebettete `.metal` und `ggml-metal/kernels/*` – zusammen 679 Dateien, **einschließlich `vendor/`**. Darin `grep -iE` nach `adapted (from|to)`, `ported (from|to)`, `based on`, `derived from`, `copied from`, `borrowed from`, `inspired by`, `taken from`, `copyright`, `SPDX-…`, `public domain`, `(c) <Jahr>` (441 Treffer in 198 Dateien), zusätzlich alle URLs außerhalb von `vendor/` (rund 120 verschiedene) und alle Kommentare `ref:`/`see:`. Gelesen: jeder Treffer außer den 208 „based on“ (davon alle Kommentarzeilen gelesen, 110); danach per `nm -C`/`otool -tV` geprüft, ob der Teil gelinkt ist.

**Stichproben selbst gelesen (Auswahl, 38).** Neu aufgenommen und richtig: `vec.h` Z. 1186/1232/1282/1352/1405/1452 (Arm; `arm-optimized-routines.LICENSE` `cmp`-gleich mit `ARM-software/optimized-routines` `LICENSE` von heute), `mtmd-image.cpp` Z. 202 (Pillow; `pillow.LICENSE` `diff`-gleich mit `python-pillow/Pillow` `LICENSE`), `mtmd-audio.cpp` Z. 13 (whisper.cpp; dessen `LICENSE` lautet wie die von llama.cpp „MIT License, Copyright (c) 2023-2026 The ggml authors“, Vermerk korrekt), `llama-sampler.cpp` Z. 3302/3366 (DRY, siehe unten), Z. 3451 (Z-Algorithmus von ivanyu, laut Vermerk und PR-Kommentar public domain), `unicode-data.cpp` (Kopf „generated with scripts/gen-unicode-data.py“, Quelle `unicode.org/Public/UCD/latest`; Unicode License V3 vorhanden). Bisher schon vorhanden und weiterhin richtig: `sgemm.cpp` Z. 1, `ops.cpp` Z. 6081/6082 und `rope.metal` Z. 11/12 (YaRN), `llama-vocab.cpp` Z. 244 (ggllm), `base64.hpp`, `httplib.h` Z. 4, `sha256.c` Z. 2/3 (Pavlov, „based on public domain code from Wei Dai's Crypto++“), `subprocess.h`, `miniaudio.h` (Ende, Z. 69314 Tonic public domain, Z. 69582 MurmurHash3 public domain), `stb_image.h` (Ende; Z. 1927/2429 IDCT „derived from IJG's jidctint“, siehe H41). Begründet weggelassen und nachgeprüft: `vec.h` Z. 1109 OpenVINO steht unter `#if defined(__ARM_FEATURE_SVE)`; mit dem echten Compileraufruf von `vec.cpp` und `-E -dM` ist **`__ARM_FEATURE_SVE` nicht definiert** (nur `DOTPROD`, `FP16_*`), im Aufruf kein `-march`/`sve`. `amx/mmq.cpp` (Intel-Beispiel) steht unter `__AMX_INT8__ && __AVX512VNNI__`, auf arm64 leer. xxHash und SHA-1 übersetzt, aber nicht gelinkt (wie im vierten Durchgang). Nur Verfahren bzw. Verweise ohne übernommenen Text: Abramowitz-Stegun/johndcook-`erf` (Konstanten einer Formel), SentencePiece-Viterbi, `llama4.cpp` (transformers/mlx-vlm als Verhaltensreferenz), `deepseekocr.cpp` („approach suggested by Acly“), `ops.cpp` Z. 8132 (PyTorch-Antialias als Verhaltensreferenz, eigener Code), Z. 9944 (mamba softplus-Schwelle), Z. 10400/10455 (segment-anything), `ggml-impl.h` Z. 49 (Stack-Overflow-Idee für `static_assert`, zwei Makrozeilen), `llama.h` Z. 1317 („Inspired by hf apply_chat_template“). Übernahmen innerhalb von llama.cpp (`copied from qwen2`, `adapted from deepseek32.cpp`, `copied from common_tokenize`) brauchen nichts.

**DRY-Sampler (H32).** `dry-koboldcpp.LICENSE` verweist auf https://github.com/ggml-org/llama.cpp/pull/9702#discussion_r1805786189. Selbst per `gh api repos/ggml-org/llama.cpp/pulls/comments/1805786189` gelesen: Benutzer `pi6am` (= „Original author: pi6am“ der Quelle), 2024-10-18T03:25:10Z: „I officially give permission to incorporate it into llama.cpp under the MIT license.“ Verweis vorhanden und korrekt. Ob ein PR-Kommentar als Freigabe genügt, bleibt **Frage an den Inhaber** (kein FAIL).

**Fehlt (FAIL).**

| Teil | Quelle im eigenen Bau | Im Programm | Lizenz | In der Hinweisdatei |
|---|---|---|---|---|
| **FP16 von Marat Dukhan** (`Maratyszcza/FP16`) | `ggml/src/ggml-impl.h` Z. 380–449: „// ref: https://github.com/Maratyszcza/FP16“, danach `ggml_compute_fp16_to_fp32` und `ggml_compute_fp32_to_fp16`. Gegen `include/fp16/fp16.h` von heute verglichen: der portable Zweig von `fp16_ieee_to_fp32_value`/`fp16_ieee_from_fp32_value` ist Zeile für Zeile gleich (Namen `exp_offset`, `magic_mask`, `magic_bias`, `denormalized_cutoff`, `scale_to_inf`, `scale_to_zero`, Konstanten `0x71000000`, `0x07800000`, `0x7E00`), nur Funktionsname und `#if`-Bedingung geändert. Über `GGML_FP16_TO_FP32`/`GGML_FP32_TO_FP16` ohne Plattformweiche in `ggml.c` Z. 463–489 genutzt | ja: `nm` zeigt `_ggml_fp32_to_fp16`, `_ggml_fp16_to_fp32` und die `_row`-Fassungen; `otool -tV -p _ggml_fp32_to_fp16` zeigt `mov w8, #0x77800000`, `#0x8800000`, `#0x71000000` (die Konstanten von FP16) | MIT, „Copyright (c) 2017 Facebook Inc., Copyright (c) 2017 Georgia Institute of Technology, Copyright 2019 Google LLC“ | **nein**: `grep -c Maratyszcza` 0; „Marat Dukhan“ nur einmal in den ThirdPartyNotices von ONNX Runtime bei **pytorch/cpuinfo** (BSD-2, anderes Projekt) |
| **nlohmann/json: Grisu2 von Florian Loitsch und UTF-8-Decoder von Björn Hoehrmann** | `vendor/nlohmann/json.hpp` Z. 17635 „SPDX-FileCopyrightText: 2009 Florian Loitsch“ (`detail/conversions/to_chars.hpp`), Z. 17609 „SPDX-FileCopyrightText: 2008 - 2009 Björn Hoehrmann“ (`detail/output/serializer.hpp`), je `SPDX-License-Identifier: MIT` | ja: `nlohmann::…::detail::to_chars<double>`, 7 Symbole `dtoa_impl::` (`grisu2_round`, `format_buffer` …), `serializer<…>::decode(…)::utf8d` | MIT mit eigenem Copyright-Vermerk | **nein**: `nlohmann-json.LICENSE` nennt nur „Copyright (c) 2013-2025 Niels Lohmann“; `grep -c 'Loitsch\|Hoehrmann'` 0 |

Maßstab ist der des Baus selbst: YaRN und ggllm.cpp sind aus genau solchen Vermerken aufgenommen, die FP16-Routinen sind sogar wörtlicher übernommen. Der Bau hat `vendor/` von der Suche ausgenommen („Teile schon einzeln geprüft“) und weder `ref:` noch `SPDX-FileCopyrightText` gesucht; der vierte Durchgang hatte nlohmann ebenfalls nur per `cmp` der Hauptlizenz geprüft. Reproduktion: `grep -n 'Maratyszcza' <src>/ggml/src/ggml-impl.h` → Z. 383; `grep -n 'SPDX-FileCopyrightText: 20\(08\|09\)' <src>/vendor/nlohmann/json.hpp` → Z. 17609, 17635; `nm -C <app>/Contents/Resources/llama-server/llama-server | grep -E 'ggml_fp32_to_fp16$|dtoa_impl|::decode'`; in `THIRD-PARTY-NOTICES.txt` `grep -cE 'Maratyszcza|Loitsch|Hoehrmann'` → 0. Abhilfe: Eintrag „FP16 conversion from Maratyszcza/FP16 (ggml/src/ggml-impl.h)“ mit dessen `LICENSE`; beim nlohmann-Eintrag die Vermerke von Loitsch und Hoehrmann ergänzen (dieselbe MIT-Lizenz, nur die Copyright-Zeilen). Dabei mitnehmen: `json.hpp` Z. 341 „2016 - 2021 Evan Nemerson“ (Hedley, nur Makros) und Z. 3199 „2018 The Abseil Authors“ (`integer_sequence`, nur Typen); beide ohne eigenen Maschinencode, deshalb hier kein FAIL, aber mit einer Zeile vollständig.

### Abnahme-Umstellung `00a43a6`

Wortweiser Vergleich gelesen. Keine Abschwächung über ADR 0315 hinaus: F-O7-mac verlangt jetzt Bau aus gesperrter Quelle mit Prüfsumme und Größe, feste Schalter, Prüfung „keine Web-Assets“, nur `llama-server` und `LICENSE`; F-O12-mac verlangt **mehr** als vorher („die Texte aller Teile anderer Autoren …, mit `nm`/`strings` und den Herkunftsvermerken belegt“). O23-mac ersetzt den Hash-Vergleich mit dem Archiv durch „eigener Bau nach F-O7-mac, Version laut `--version` wie `models.toml`“, F40-mac die SHA-256-Prüfung durch Vorhandensein plus `--version`; beides folgt aus ADR 0315 („wie die Prüfsummen der gebauten Dateien festgehalten werden, legt der Bau fest und begründet es“) und ist durch die Gegenprobe oben tatsächlich wirksam. F-F12-mac nennt die Quelle mit Prüfsumme und Größe und die Schalter; die Wahl je Plattform und der Test mit dem echten `models.toml` bleiben. F-F1-mac/F44-mac nur Wortlaut. H35 erledigt.

### Kriterien

| ID | Ergebnis | Nachweis |
|---|---|---|
| F-O7-mac | **PASS** | eigener Bau wie oben; im Bundle nur `llama-server` und `LICENSE`; alles arm64, nur System-Bibliotheken |
| F-O12-mac | **FAIL** | FP16 (Maratyszcza) und Loitsch/Hoehrmann in nlohmann/json fehlen; Reproduktion oben. Die fünf neuen Einträge sind richtig |
| O23-mac | **PASS** | Dateiliste 9 = 9, 8 bytegleich mit dem BERICHT, `ragoxide` wie angekündigt; Version `build 12359, commit b1b770d90` |
| O33-mac | **FAIL** | wie F-O12-mac |
| F-F12-mac | **PASS** (echte Läufe NICHT TESTBAR) | Tests nehmen den eigenen Bau; Lauf ohne Modelle nur bis zur Modellprüfung |
| F40-mac | **PASS** | `--version`-Prüfung in kb-llm und kb-rag; `/usr/bin/true` und leerer Ordner werden abgewiesen |
| O43-mac | **PASS** | README nennt CMake, Ninja, Command Line Tools, `target/llama-server-build/`, `-ffile-prefix-map`, 14.0 statt „Archiv verlangt 13.3“ (H37 erledigt) |
| O21/22/25/29/30-mac | **PASS** | DMG 114.630.483 Byte < 150 MB; Signatur ad hoc gültig; `spctl` `rejected` wie erwartet; Start aus dem DMG |
| O41-mac | **PASS** für CI, Release **NICHT TESTBAR** | CI 51381417656 auf `2b2b68e` grün; Release nicht ausgelöst |
| ADR 0315 | **PASS** bis auf die Lizenzhinweise | Bau, Schalter, Quelle, Pfadfreiheit, Tests |

### Hinweise (kein FAIL)

- **H31 erledigt:** keine Baupfade mehr, Bau je Xcode-Fassung pfadunabhängig bytegleich (drei Pfade, ein Hash). Das Skript prüft nur den eigenen Bauordner; `strings | grep /Users` ist trotzdem 0.
- **H39 erledigt**, **H35 erledigt**, **H37 erledigt**.
- **H40 Hedley und Abseil in nlohmann/json:** siehe oben, ohne Maschinencode; beim Nachtrag mit aufnehmen.
- **H41 stb_image und IJG:** `stb_image.h` nennt seine JPEG-IDCT „derived from IJG's jidctint“. Die IJG-Lizenz verlangt bei Weitergabe als Programm den Satz „this software is based in part on the work of the Independent JPEG Group“. stb stellt den Code unter Public Domain/MIT, er ist eine Neufassung mit denselben Konstanten; übliche Praxis ist kein IJG-Vermerk. Entscheidung beim Inhaber, ein Satz in der Hinweisdatei kostet nichts.
- **H32 DRY:** Verweis vorhanden und geprüft, Freigabeform bleibt Frage an den Inhaber.
- H19, H20, H24, H27, H28, H34, H36, H38 bleiben offen wie zuvor.

### Nicht geprüft

- O31-mac, F-O13-mac, Installation und Start auf macOS 14 (B14).
- Lauf des Release-Workflows (nach Auftrag nicht ausgelöst).
- Echte Läufe von kb-llm/kb-rag mit Modellen (keine Modelle auf dem Gerät).
- Bytegleichheit mit dem CI-Bau (andere Xcode-Fassung, nicht erwartet).
- Sichtprüfung des DMG-Fensters (kein sichtbarer Bildschirm).

### Aufgeräumt

App nur über die eigene PID 40694 beendet und per `kill -0` bis zum Ende gewartet, `pgrep -x` auf ragoxide, llama-server, kb-llm-watchdog, kb-parse-worker leer, DMG ausgehängt (`disk7` ejected). Exporte mit eigenem `target/` und Bauordner, eigenes `HOME`, `TMPDIR`, Test-`TMPDIR` (`/tmp/p125-0f584c`, `/tmp/p125-186089-t`, `/tmp/p125-40d950`) gelöscht. Im Worktree nur Bauergebnisse unter `target/` (ignoriert); `git status` vor dem Bericht sauber.

## Mac-Nacharbeit B12, sechster Durchgang (2026-12-23)

- Commit/Bereich: Branch `mac-dmg`, Kopf `d82eacb` (gleich `origin/mac-dmg`). Neu seit dem fünften Durchgang: `app/bundle/scan-llama-notices.sh`, `licenses/llama.cpp/` `fp16`, `ijg`, `miniaudio-parts`, `nlohmann-json-parts` (neu), `sha256` (Crypto++-Satz), `notices.mjs`, Einordnung aller 549 Treffer in `app/BERICHT.md`.
- Prüfort: MacBook Pro M6, macOS 27.2.1. Eigener Bauort: Export `git archive HEAD` nach `/tmp/p126-441a81/a` (eigenes `target/`, eigener `target/llama-server-build/`).
- Gesamtergebnis: **PASS**. Die beiden FAILs des fünften Durchgangs sind behoben: FP16 und die Teile in nlohmann/json stehen mit richtigem Lizenztext in der Hinweisdatei des selbst gebauten DMG. Das Skript läuft wiederholbar und liefert in zwei Bauorten dieselben 549 Zeilen wie der BERICHT. Es hat zwei Lücken (eine Metal-Datei fehlt in der Dateiliste, einige Schreibweisen von Herkunftsvermerken fehlen in den Mustern). Meine erweiterte Suche findet dadurch aber keinen gelinkten Teil mit eigenem Lizenz- oder Copyright-Vermerk, der in der Hinweisdatei fehlt. Deshalb nur Hinweise (H42–H45).

### Prüfbefehle

| Befehl | Ergebnis |
|---|---|
| `git pull` | „Already up to date“, Kopf `d82eacb` |
| `mise exec pnpm@12.6.0 -- bash app/bundle/build-macos.sh` (Export, kalt) | Exit 0, alle Prüfschritte des Skripts bestanden. `llama-server` `37f89f9a…2582dee` (gleich Worktree und fünfter Durchgang). DMG 114.658.558 Byte, `bb54191f…5d20d27` (= `SHA256SUMS`); Hinweisdatei 1.118.153 Byte, `677ea1cc…8070e017`, **gleich dem BERICHT** |
| `app/bundle/scan-llama-notices.sh` im Worktree, zweimal | je 549 Zeilen, `cmp` gleich; Laufzeit 27 s |
| dasselbe im Export (anderer Pfad) | 549 Zeilen, `cmp` gleich mit dem Worktree |
| Schlüssel (Datei, Zeile) der Tabelle in `app/BERICHT.md` gegen die Ausgabe | 549 = 549, `diff` leer |
| `hdiutil attach -nobrowse -readonly -mountpoint …/mnt` | `RagOxide.app`, `Applications` → `/Applications`, `LICENSE.md` (`cmp` = Repo), `THIRD-PARTY-NOTICES.txt` (`cmp` = Datei des Baus) |
| `codesign --verify --deep --strict --verbose=2`; `codesign -dv`; `lipo -archs` | „valid on disk“, „satisfies its Designated Requirement“; App, Worker, Wächter `0x10002(adhoc,runtime)`, `llama-server` `0x20002(adhoc,linker-signed)`, alle `Signature=adhoc`, alle `arm64` |
| `spctl -a -vv` | `rejected` (erwartet, ad hoc, ADR 0302) |
| Probe: `ragoxide` aus dem gemounteten DMG mit eigenem `HOME` (`/tmp/p126-441a81/home`) und `TMPDIR` (`/tmp/p126-a1-t`); vorher `pgrep -x` auf ragoxide, llama-server, kb-llm-watchdog, kb-parse-worker leer | Protokoll `start, version 0.1.0`, `ready after 176 ms`; `vmmap` der PID 93920: als `__TEXT` außer System nur `…/RagOxide.app/Contents/MacOS/ragoxide`. Ende über `NSRunningApplication.terminate` nur dieser PID, gewartet per `kill -0`: `shutdown done after 0 ms`. Danach `TMPDIR` leer, `pgrep -x` leer, `.app` unverändert (SHA-256 aller Dateien vor/nach gleich). Auf stderr eine Zeile `sandbox_extension_issue_file_to_process failed … (Operation not permitted)` (WebKit, ohne Folgen) |
| `RAGOXIDE_TEST_APP_BUNDLE=<mnt>/RagOxide.app cargo test -p ragoxide-app --locked --test bundle` | 5 passed |
| `cargo fmt --all --check` | Exit 0 |
| `cargo clippy --workspace --all-targets --locked -- -D warnings`; `-p ragoxide-app --all-targets` ohne und mit `--features mock-backend` | je Exit 0 |
| `TMPDIR=/tmp/p126-tf1ab/ cargo test -p ragoxide-app --locked` | Exit 0, 47 passed, 0 failed |
| `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked` | Exit 0 |
| `cargo deny check` | advisories ok, bans ok, licenses ok, sources ok |
| `gh run view 51394111332` | Workflow CI, Kopf `d82eacb`, Ereignis `push`, `success`: „llama-server for macOS (own build)“, „fmt, clippy, test, deny“, „ui lint, typecheck, test, build, e2e“ |
| Release-Workflow | nicht ausgelöst |

### Dateiliste der `.app` (O23-mac)

| Datei | Größe | SHA-256 eigener Bau | gegen `app/BERICHT.md` |
|---|---|---|---|
| `Contents/_CodeSignature/CodeResources` | 3644 | `f7893ade…60e96f` | gleich |
| `Contents/Info.plist` | 964 | `70591b7a…6df0d3` | gleich |
| `Contents/MacOS/kb-llm-watchdog` | 601296 | `fb880e60…413eee` | gleich |
| `Contents/MacOS/kb-parse-worker` | 44708656 | `78a4555e…40197f` | gleich |
| `Contents/MacOS/ragoxide` | 239146432 | `be303fa7…165955` | Größe gleich, Hash anders (H28, angekündigt) |
| `Contents/Resources/icon.icns` | 16064 | `fb58a40c…0c50c5` | gleich |
| `Contents/Resources/llama-server/LICENSE` | 1078 | `94f29bbe…f1d010d` | gleich |
| `Contents/Resources/llama-server/llama-server` | 20236848 | `37f89f9a…2582dee` | gleich |
| `Contents/Resources/THIRD-PARTY-NOTICES.txt` | 1118153 | `677ea1cc…8070e017` | gleich |

9 = 9 Pfade, 8 bytegleich, nur `ragoxide` abweichend wie angekündigt. `app-files.sha256` des Baus stimmt mit der eigenen Liste überein.

### Skript `scan-llama-notices.sh`

**Dateiliste.** Nachgebaut aus `ninja -t commands llama-server` (263 Befehle: 211 mit `-c`, dazu Archiv-, Link-, UI- und Metal-Einbettungsschritte) und `ninja -t deps` (2489 Pfade; außerhalb des Bauordners nur `/Library/Developer/CommandLineTools` und `/Applications/Xcode.app`, also SDK/Toolchain; `otool -L` zeigt nur System-Bibliotheken). `vendor/` ist enthalten. Die Ausgabe enthält keine `build/..`-Pfade oder Doppel.

- **Lücke (H42):** Die Metal-Einbettung (`ggml-metal-embed-*.metal`) entsteht per `cat kernels/common.h [kernels/dequantize.h|quantize.h] kernels/<x>.metal` plus `ggml-common.h` und `ggml-metal-impl.h`. Das Skript nimmt nur `*.metal` (`find -name '*.metal'`); `ggml-common.h` und `ggml-metal-impl.h` kommen über die Abhängigkeitsdateien, **`kernels/common.h`, `kernels/dequantize.h` und `kernels/quantize.h` fehlen**. Mit dem Muster des Skripts ergibt das 3 fehlende Treffer, alle in `kernels/common.h`: Z. 25 `ref:` Metal-Spezifikation, Z. 93/94 Abramowitz-Stegun und johndcook-`erf` (dieselbe Methode, die in `ggml.h` Z. 1003 schon eingeordnet ist). Keine Folge für die Hinweisdatei. Abhilfe: alle Dateien unter `ggml-metal/kernels/` nehmen oder die erzeugten `build/…/autogenerated/ggml-metal-embed-*.metal` durchsuchen.
- Sonst vollständig: Jede Quelldatei aus den `-c`-Aufrufen und jede Datei aus den Abhängigkeitsdateien im Quell- oder Bauordner steht in der Liste. Die Web-Oberfläche ist mit `BUILD_UI=OFF` ausgeschaltet (`ui-assets.cmake`).

**Muster.** In einer Kopie außerhalb des Repos (Scratchpad, `repo` fest, `pattern` aus der Umgebung, optional `kernels/*` dazu) zuerst mit dem Originalmuster: Ausgabe `cmp`-gleich mit dem Original. Dann erweitert um `\(c\)` ohne Jahr, `copr.`, `author`, `originally`, `original (code|implementation|…)`, `written by`, `contributed by`, `courtesy`, `credit`, `thanks to`, `code (from|by)`, `implementation (from|by|of)`, `port of`, `translated from`, `modified from`, `lifted from`, `public domain`, `unlicense`, `permission is hereby`, `redistribution and use`, `warranty`, `apache`, `gpl`, `bsd`, `mozilla`, `cc0`, `boost`, `reference implementation`, `algorithm (by|from|of)`, `source:`, `origin`, alle `https?://` und `stackoverflow`. Ergebnis 2318 statt 549 Zeilen; **alle 549 alten sind enthalten, 1769 neu**. Die neuen habe ich nach fremden Urhebern gefiltert und die verbleibenden rund 150 Zeilen gelesen, dazu jede neue URL außerhalb von ggml-org/ggerganov (rund 70 verschiedene).

- Neue Lizenztexte ohne SPDX: keine. Die Treffer zu `Permission is hereby`, `Redistribution and use`, `public domain` und `warranty` liegen alle in Teilen, die schon aufgenommen sind (sgemm/tinyBLAS, base64.hpp, subprocess.h, stb_image, miniaudio, sha1/sha256) oder nicht gelinkt sind (xxHash).
- **Herkunftsvermerke, die das Skript nicht findet (H43):**
  - `vendor/cpp-httplib/httplib.cpp` Z. 755: „This code came up with the following stackoverflow post: …/questions/180947/base64-decode-snippet-in-c“. **Gelinkt** (`nm`: `httplib::detail::base64_encode`), rund 20 Zeilen.
  - `vendor/nlohmann/json.hpp` Z. 2916 („inspired from https://stackoverflow.com/a/26745591“), Z. 9839 („@note from https://stackoverflow.com/a/1001328/266378“) und Z. 20355 („ObjectType trick from https://stackoverflow.com/a/9860911“): nur Templates bzw. Doku.
  - `json.hpp` Z. 10640/12197 „code from RFC 7049, Appendix D, Figure 3“ (CBOR-Halbgenauigkeit): **nicht gelinkt** (`nm`: 0 × `binary_reader`/`cbor`).
  - `stb_image.h` Z. 6550 (GIF-Lader „public domain by Jean-Marc Lienher“) und Z. 7085 (HDR „originally by Nicolas Schulz“): gelinkt (`stbi__gif_*`, `stbi__hdr_*`), aber Beiträge zu stb und unter dessen Lizenz, die aufgenommen ist.
  - `xxhash.h` Z. 3827 (@easyaspi314) und Z. 4927 (highwayhash): nicht gelinkt.
  - Außerhalb von `vendor/`: `mtmd-image.cpp` Z. 1463/1565 „port of load_image / safe_resize / … from inference/image_processor.py“ (DeepSeek), `mtmd-image.h` Z. 45 „implementation of LLaVA-UHD“, `qwen3a.cpp` Z. 4 „Ref implementation: …Qwen3-ASR…“, `llama-sampler.cpp` Z. 1920 (typical sampling, transformers), `llama-context.cpp` Z. 2582 (Selection Sort nach Wikipedia), `ngram-cache.h` Z. 42 (Fibonacci-Hashing, Blog). Das sind Nachbauten von Python-Referenzen bzw. bekannte Verfahren, derselbe Fall wie die schon als „Methode/Referenz“ eingeordneten transformers-, gemma_pytorch- und segment-anything-Verweise.

  Maßstab wie im fünften Durchgang: Ein FAIL gab es dort für gelinkten Code mit eigenem Copyright- oder SPDX-Vermerk und Lizenz, die den Vermerk verlangt (FP16, Loitsch, Hoehrmann). Keiner der neuen Funde hat das. Das Stack-Overflow-Stück in httplib ist ein Teil von cpp-httplib (MIT, aufgenommen) und steht dort seit Jahren ohne eigenen Vermerk. Wie im fünften Durchgang bei `ggml-impl.h` Z. 49 deshalb kein FAIL. Ob für Stack-Overflow-Teile (CC BY-SA) eine Nennung gewünscht ist, entscheidet der Inhaber. Das Skript sollte die Muster `inspired from`, `code from`, `came up with`, `originally by`, `port of`, `public domain` und `stackoverflow.com` mitnehmen, sonst ist es für spätere Versionen von llama.cpp nicht abschließend.

### Einordnung im BERICHT (Stichprobe)

Gelesen und gegen Quelle bzw. Programm geprüft: alle 58 „Methode/Referenz“, alle 4 „Methode“, alle 20 „nicht gelinkt“, die eine Zeile „nicht übersetzt“, alle 20 „Text im Code“ ohne „based on“, rund 100 „based on“-Zeilen, alle 29 „Verweis innerhalb …“ ohne ggml-org-URL, dazu 10 Quellstellen im Zusammenhang (`llama-vocab.cpp` Z. 1055, `ggml.h` Z. 2195, `llama-context.cpp` Z. 276, `server-schema.cpp` Z. 243, `amx/mmq.cpp` Z. 200, `mtmd-audio.cpp` Z. 338, `phi2.cpp` Z. 85, `mtmd-image.cpp` Z. 1455–1568, `mtmd.cpp` Z. 2854, `httplib.h` Z. 1–6). Zusammen weit über 40 Zeilen.

- **nicht gelinkt / nicht übersetzt, mit eigenem `nm` belegt:** `XXH` 0 (xxHash, 20 Zeilen), `exp_ps_sve` 0 (OpenVINO, `vec.h` Z. 1109), `ggml_tile_config_init` 0 (Intel-AMX-Beispiel), `binary_reader`/`cbor` 0. **Richtig.**
- **Methode/Referenz:** inhaltlich richtig. Verweise auf Spezifikationen (Metal, OCP-MX, RIFF/WAV/WebP, Hugging-Face-Cache), Paper und Python-Referenzen, an denen Formeln oder Verhalten nachgebaut sind (z. B. `phi2.cpp`: ein `ggml_scale`; `llama-context.cpp` Z. 276: YaRN-mscale mit eigenen Variablen; `server-schema.cpp` Z. 243: nur Format der DRY-Sequence-Breakers). Kein übernommener Text gefunden.
- **Text im Code:** fast alle richtig (Wortgebrauch „based on“, „derived from“). **Falsch beschriftet, inhaltlich ohne Folge (H44):** `httplib.h` Z. 5 „MIT License“ und `miniaudio.h` Z. 2 „Choice of public domain or MIT-0“ sind Lizenzvermerke (Teile aufgenommen). `llama-vocab.cpp` Z. 1055 (SentencePiece-Viterbi), `llama.h` Z. 1317 (hf `apply_chat_template`), `deepseekocr.cpp` Z. 3/26 („approach suggested by Acly“) und `ggml.h` Z. 1003 (Abramowitz-Stegun) sind Herkunftsvermerke für Methoden, gehören also zu „Methode/Referenz“. Ebenso sind `mtmd-image.cpp` Z. 1467/1476/1510/1523 und `mtmd-subcontext.cpp` Z. 1389 (`ref:` auf Funktionen in DeepSeeks `image_processor.py`) als „Verweis innerhalb von llama.cpp“ beschriftet. Es sind externe Referenzen, gleich eingeordnet wie `mtmd-image.h` Z. 184/200.
- **aufgenommen:** Die Zuordnung je Zeile stimmt mit den Einträgen in `notices.mjs` überein. **Zu viel aufgenommen, ohne Schaden (H45):** Tonic (Pink Noise) und MurmurHash3 aus miniaudio sind im Programm nicht vorhanden. `mtmd-helper.cpp` setzt `MA_NO_GENERATION`, `MA_NO_ENGINE` und `MA_NO_RESOURCE_MANAGER`, und `nm` findet 0 × `ma_noise` und 0 × `ma_hash`. Der Eintrag schadet nicht.

### Hinweisdatei: neu aufgenommene Teile

Alle im DMG selbst geprüft (`THIRD-PARTY-NOTICES.txt` aus dem gemounteten DMG; jede neue `.LICENSE` steht wörtlich darin):

| Teil | Abschnitt | Lizenztext geprüft gegen | Ergebnis |
|---|---|---|---|
| FP16 (Maratyszcza) | „FP16 conversion after Maratyszcza/FP16 (ggml-impl.h)“ | `gh api repos/Maratyszcza/FP16/contents/LICENSE?ref=ba1d31f` | `diff` gleich (MIT; Facebook, Georgia Tech, Google) |
| Hoehrmann (UTF-8-Decoder) | „Parts of other authors in nlohmann/json …“ | `json.hpp` Z. 17609, 19869 | Copyright-Zeile wörtlich, MIT; der MIT-Text steht beim Eintrag nlohmann/json und in der LICENSE von llama.cpp |
| Grisu2 (Loitsch) | dito | `json.hpp` Z. 17635, 17663 | wörtlich, MIT |
| Hedley (Evan Nemerson) | dito, mit COPYING | `nemequ/hedley` `COPYING` @ `24576ef` | `diff -wB` gleich (CC0-1.0) |
| Abseil (`integer_sequence`) | dito, mit LICENSE | `abseil/abseil-cpp` `LICENSE` @ `10cb35e` (Commit wie in `json.hpp` Z. 3233) | `diff -wB` gleich (Apache-2.0) |
| range-v3 (`priority_tag`, `static_const`) | dito, mit LICENSE.txt | `ericniebler/range-v3` `LICENSE.txt` @ `7ed3da0` | `diff -wB` gleich (BSL-1.0 mit den libc++-, Stepanov/McJones- und SGI-Teilen) |
| Xiang Fan (`is_complete_type`) | dito | `json.hpp` Z. 3886/3887 | Vermerk wörtlich („agreed to using it in this library“), keine weitere Lizenz verfügbar |
| Tonic, MurmurHash3, dr_libs | „Parts named inside miniaudio …“ | `miniaudio.h` Vermerke | public domain bzw. Lizenz von miniaudio; im Programm nicht vorhanden (H45) |
| IJG | „Independent JPEG Group (IDCT in stb_image)“ | IJG-README, Bedingung 3 | geforderter Satz „This software is based in part on the work of the Independent JPEG Group.“ vorhanden (H41 erledigt) |
| Crypto++ | Eintrag SHA-256 | `sha256.c` Z. 2/3 | Satz zu Wei Dai/Crypto++ (public domain) vorhanden |

Zählung im DMG: `Georgia Institute` 2, `Maratyszcza` 1, `Hoehrmann` 3, `Loitsch` 3, `Evan Nemerson` 1, `Abseil` 4, `range-v3` 3, `Xiang Fan` 1, `Tonic` 3, `MurmurHash3` 4, `Independent JPEG Group` 2, `Crypto++` 1. Die FAIL-Reproduktion des fünften Durchgangs (`grep -cE 'Maratyszcza|Loitsch|Hoehrmann'` → 0) ergibt jetzt 7.

**DRY-Sampler (H32):** unverändert, Verweis auf die Freigabe im PR vorhanden. Ob ein PR-Kommentar als Freigabe genügt, bleibt **Frage an den Inhaber** (kein FAIL).

### Kriterien

| ID | Ergebnis | Nachweis |
|---|---|---|
| F-O7-mac | **PASS** | eigener Bau, `llama-server` bytegleich in Worktree und Export; im Bundle nur `llama-server` und `LICENSE`; alles arm64, nur System-Bibliotheken |
| F-O12-mac | **PASS** | FP16, Loitsch, Hoehrmann, Hedley, Abseil, range-v3, Xiang Fan, IJG, Crypto++ mit korrektem Text im DMG; Skript wiederholbar; erweiterte Suche ohne fehlenden Teil mit eigenem Vermerk (H42, H43 als Hinweise) |
| O23-mac | **PASS** | Dateiliste 9 = 9, 8 bytegleich mit dem BERICHT, `ragoxide` wie angekündigt |
| O33-mac | **PASS** | wie F-O12-mac; Hinweisdatei bytegleich mit dem BERICHT |
| F-F12-mac | **PASS** (echte Läufe NICHT TESTBAR) | unverändert seit dem fünften Durchgang (`llama-server` gleich, Rust-Code unverändert) |
| F40-mac | **PASS** | unverändert seit dem fünften Durchgang |
| O43-mac | **PASS** | `app/README.md` Punkt 4 nennt die neuen Teile (FP16, Teile in nlohmann/json und miniaudio, IJG) und das Skript; die Aussage „alle übersetzten Dateien und Header“ gilt bis auf H42 |
| O21/22/25/29/30-mac | **PASS** | DMG 114.658.558 Byte < 150 MB; Signatur ad hoc gültig; `spctl` `rejected` wie erwartet; Start aus dem DMG mit eigenem `HOME`/`TMPDIR` |
| O41-mac | **PASS** für CI, Release **NICHT TESTBAR** | CI 51394111332 auf `d82eacb` grün; Release nicht ausgelöst |
| ADR 0315 | **PASS** | Bau, Schalter, Quelle, Pfadfreiheit, Hinweise |

### Hinweise (kein FAIL)

- **H42 Skript, Dateiliste:** `ggml-metal/kernels/common.h`, `dequantize.h` und `quantize.h` (in jede Metal-Einbettung kopiert) fehlen. Folge heute: 3 Treffer, alle Methode/Referenz.
- **H43 Skript, Muster:** Schreibweisen wie „inspired from“, „code from“, „came up with … stackoverflow“, „originally by“, „port of“ und „public domain by“ fehlen. Gelinkt und nicht in der Hinweisdatei ist dadurch nur `httplib::detail::base64_encode` (Stack Overflow, CC BY-SA, als Teil von cpp-httplib unter MIT). Ob dafür eine Nennung gewünscht ist, entscheidet der Inhaber. Die DeepSeek-/LLaVA-UHD-Ports in `mtmd-image.*` sind Nachbauten von Python-Referenzen wie die schon akzeptierten transformers-Fälle.
- **H44 Beschriftung:** etwa 12 Zeilen im BERICHT haben die falsche Klasse (siehe oben), inhaltlich ohne Folge.
- **H45 Zu viel aufgenommen:** Tonic und MurmurHash3 sind im Programm nicht vorhanden (`MA_NO_GENERATION`; `nm` 0). Der Eintrag schadet nicht.
- **H41 erledigt** (IJG-Satz vorhanden), **H40 erledigt** (Hedley, Abseil).
- **H32 DRY:** Frage an den Inhaber.
- H19, H20, H24, H27, H28, H34, H36, H38 bleiben offen wie zuvor.

### Nicht geprüft

- O31-mac, F-O13-mac, Installation und Start auf macOS 14 (B14).
- Lauf des Release-Workflows (nach Auftrag nicht ausgelöst).
- Echte Läufe von kb-llm/kb-rag mit Modellen (keine Modelle auf dem Gerät).
- Ganzer Workspace-Test: nicht wiederholt, weil der Rust-Code seit dem fünften Durchgang unverändert ist (dort 1115 passed). Geprüft wurden `-p ragoxide-app` und der CI-Lauf.
- Rechtliche Bewertung von Stack-Overflow-Teilen und PR-Freigaben (beim Inhaber).
- Sichtprüfung des DMG-Fensters (kein sichtbarer Bildschirm).

### Aufgeräumt

App nur über die eigene PID 93920 beendet und per `kill -0` bis zum Ende gewartet. `pgrep -x` auf ragoxide, llama-server, kb-llm-watchdog und kb-parse-worker vorher und nachher leer, DMG ausgehängt (`disk7` ejected). Gelöscht: Export mit eigenem `target/` und Bauordner sowie eigenem `HOME` (`/tmp/p126-441a81`), `TMPDIR` der Probe (`/tmp/p126-a1-t`) und Test-`TMPDIR` (`/tmp/p126-tf1ab`, `/tmp/p126-bt`). Die Skriptkopie liegt nur im Scratchpad außerhalb des Repos. Im Worktree nur Bauergebnisse unter `target/` (ignoriert); `git status` vor dem Bericht sauber.
