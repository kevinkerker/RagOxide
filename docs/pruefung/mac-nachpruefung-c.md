# Prüfbericht Mac-Nachprüfung C (B18, ADR 0311): kb-mcp, ui-chat, ui-library, ui-viewer

## Erster Durchgang (2026-12-26)

- Datum: 2026-12-26
- Stand: Branch `mac-nachpruefung-c` = `main` 283cc46. Zwischen 29b9af4 (letzter grüner CI-Lauf 51422503466) und 283cc46 ändern sich nur `docs/abnahme-kb-hub.md` und `docs/todo.md`.
- Auftrag: Schritt B18 aus `docs/mac-release-plan.md` nach ADR 0311 (M10, Option 1): je Paket ein kurzer unabhängiger Durchgang über die `-mac`-Kriterien und ein voller Testlauf auf macOS.
- Grundlagen: `docs/abnahme-kb-mcp.md`, `docs/abnahme-ui-chat.md`, `docs/abnahme-ui-library.md`, `docs/abnahme-ui-viewer.md`, S04-mac aus `docs/abnahme-schnittstelle.md`, ADR 0298, 0300, 0305, 0306, 0311; frühere Berichte `docs/pruefung/kb-mcp.md` (Abschnitt „Mac-Nacharbeit B9“), `docs/pruefung/ui-webkit.md`, `docs/pruefung/macos-tests.md`, `docs/pruefung/mac-ci-hub.md`.
- Umgebung: MacBook Pro M6 (arm64), macOS 27.2.1, Rust 1.96.0, Node 26.13.1, pnpm 12.6.0, Playwright 1.65.1 (Chromium und WebKit von Playwright, WebKit meldet `Version/27.2 Safari/605.1.15`). `TMPDIR=/tmp/b18c` (kurze Socket-Pfade). Eigener E2E-Port 5287. Parallel liefen andere Agenten.
- Arbeitsweise: Der Prüfer hat nicht gebaut und nichts korrigiert. Gegenproben und zwei Probedateien (`kb-mcp/tests/zz_probe.rs`, `ui/e2e/zz-probe.spec.ts`) lagen nur vorübergehend im Worktree und sind entfernt; `git status` war danach sauber. Nach jedem Lauf war Port 5287 frei, kein eigener Vite- oder Playwright-Prozess mehr da.

### Gesamturteil

**PASS.** Kein FAIL. Alle Testläufe sind grün, ohne Wackler und ohne Wiederholung. Die Gegenproben machen die Tests rot, nur die Gegenprobe zum fremden Besitzer des Ordners nicht (H1, schon bekannt). Die Sichtung in der gebauten Desktop-App ist NICHT TESTBAR. J04-mac hängt an B17.

| Paket | Urteil |
|---|---|
| kb-mcp | PASS (J04-mac NICHT TESTBAR wegen B17, zweites Benutzerkonto nicht geprüft) |
| ui-chat | PASS (Browser-Teil); Sichtung in der Desktop-App NICHT TESTBAR |
| ui-library | PASS (Browser-Teil); Sichtung mit nativem Ordnerdialog NICHT TESTBAR |
| ui-viewer | PASS (Browser-Teil); PDF-Sichtung in der Desktop-App NICHT TESTBAR |

## kb-mcp

### Testlauf

| Befehl | Ergebnis |
|---|---|
| `cargo fmt --all --check` | sauber |
| `cargo clippy -p kb-mcp --all-targets --all-features --locked -- -D warnings` | sauber |
| `cargo test -p kb-mcp --locked --no-fail-fast` (`TMPDIR=/tmp/b18c`) | 86 bestanden, 0 fehlgeschlagen, 0 ignoriert: lib 6, ask 10, documents 7, errors 3, load 1, pipe 0 (nur Windows), queue 12, resources 6, search 4, server 5, socket 17, source 3, stdio 12 |
| CI 51422503466 (29b9af4), Job „macOS rust and ui“ | grün; darin alle 11 `j21_mac_*`-Tests und der Unit-Test `j21_mac_channel_refuses_a_process_of_another_user` |

### Eigene Proben (macOS)

Kanal über eine vorübergehende Probe (`McpServer::serve_socket` am Standardpfad unter `HOME=/tmp/b18c/h`, Mock-Wissensbasis aus `tests/common`), dazu das echte Programm `target/debug/ragoxide-mcp` als Client.

```
$ ls -la "/tmp/b18c/h/Library/Application Support/dev.kerker.ragoxide/mcp"
drwx------@ 3 kerker  wheel  96 Dec 26 07:39 .
drwxr-xr-x@ 3 kerker  wheel  96 Dec 26 07:39 ..
srw-------@ 1 kerker  wheel   0 Dec 26 07:39 mcp.sock
$ stat -f '%Sp %Lp %Su %HT %N' <Ordner> <Socket>
drwx------ 700 kerker Directory …/dev.kerker.ragoxide/mcp
srw------- 600 kerker Socket …/dev.kerker.ragoxide/mcp/mcp.sock
$ id -u
501
```

- **Programm über den Socket:** `initialize`, `notifications/initialized` und `tools/call list_documents` über `ragoxide-mcp` liefern `protocolVersion 2025-11-25` und „Documents 1 to 7 of 7“; Code 0 nach dem Ende von stdin.
- **J34-mac (`lsof`):** `lsof -nP -i -a -p <pid>` für `ragoxide-mcp` (43384) und für den Prozess mit Server und Kanal (41544): keine Ausgabe, Exit 1. `lsof -nP -U -a -p 43384` zeigt nur Unix-Sockets.
- **Verwaiste Datei:** Prozess mit Kanal per `kill -9` beendet. `mcp.sock` bleibt liegen (`srw-------`), Verbinden ergibt `ConnectionRefusedError: [Errno 61] Connection refused`. Ein Neustart ersetzt die Datei, Verbinden klappt, Rechte wieder `0700`/`0600`.
- **Ende über das Token:** `Ok(())` nach 151 µs. Danach ist `mcp.sock` weg, der Ordner `mcp` bleibt leer.
- **Codesuche J48-mac:** `rg -n "\bunsafe\b" kb-mcp -g "*.rs"` trifft nur `src/pipe_security.rs`, das hinter `#[cfg(windows)]` steht (`src/lib.rs:22-23`). `socket.rs` und `socket_security.rs` enthalten kein `unsafe`.

### Gegenproben des Prüfers

Je eine Änderung, dann `cargo test -p kb-mcp --locked --no-fail-fast --lib --test socket --test stdio`, danach `git checkout -- kb-mcp/src`.

| Nr. | Änderung | Ergebnis |
|---|---|---|
| G1 | `SOCKET_MODE` `0o666` statt `0o600` (Gegenprobe aus J21-mac) | rot: `j21_mac_rights_of_folder_and_socket`, `…_four_connections_…`, `…_orphaned_socket_file_is_replaced` |
| G2 | `check_peer_owner` besteht immer (Gegenprobe aus J21-mac) | rot: Unit-Test `j21_mac_channel_refuses_a_process_of_another_user`, `j21_mac_owner_check`, `j21_mac_bridge_refuses_a_server_of_another_user` |
| G3 | Längenprüfung wirkungslos | rot: `j21_mac_path_length` |
| G4 | Verwaiste Datei wird nicht ersetzt | rot: `j21_mac_orphaned_socket_file_is_replaced` |
| G5 | Prüfung des Besitzers des vorhandenen Ordners entfernt | **grün** (H1) |
| G6 | Prüfung der Rechte des vorhandenen Ordners entfernt | rot: `j21_mac_folder_with_other_rights_is_refused` |
| G7 | Socket-Datei bleibt nach dem Ende (`mem::forget(file)`) | rot: `…_rights_of_folder_and_socket`, `…_four_connections_…`, `…_orphaned_socket_file_is_replaced` |

### Kriterien

| Kriterium | Urteil | Beleg |
|---|---|---|
| F-J1-mac | PASS | Ort nach ADR 0305 (`socket_path`: `~/Library/Application Support/dev.kerker.ragoxide/mcp/mcp.sock`, Test `j21_mac_socket_path_of_the_user`). Ordner `0700`. Grenze 103 Byte (`ADDRESS_BYTES` 104 unter macOS) mit Fehler `InvalidInput`, der die Länge nennt (`j21_mac_path_length`, G3). Ein antwortender Server ergibt `AddrInUse` (`j21_mac_answering_server_is_a_clear_error`). Eine verwaiste Datei wird nur bei „connection refused“ ersetzt (eigene Probe mit `kill -9`, G4). Nach dem Token ist die Datei weg (eigene Probe, G7). „Programm im Bundle ohne Endung“ gehört zu F-O7-mac (Paket O), hier nicht geprüft. |
| F-J15-mac | PASS | `open_link` unter unix (`src/bridge.rs:149-172`) prüft `check_peer_owner` vor dem ersten Byte. Mit fremder UID kommt `unavailable` (`j21_mac_bridge_refuses_a_server_of_another_user`, G2). Eigene Probe mit dem echten Programm. |
| F-J17-mac | PASS mit H1 | Rechte `0700`/`0600` mit eigenem Besitzer (siehe `ls -la` oben). Ordner mit anderen Rechten wird abgelehnt, ohne Änderung (G6). Prüfung des Gegenübers an beiden Seiten über `peer_cred`, die erwartete UID ist Parameter (`serve_with`, `BridgeOptions::expected_uid`). Kein `unsafe`. Fehler kommen als `io::Error`. Die Ablehnung eines Ordners mit fremdem Besitzer steht im Code (`prepare_folder`, `src/socket.rs:130-135`), hat aber keinen Test (G5). |
| J04-mac | NICHT TESTBAR (B17) | Der Test J04 läuft auf macOS grün (`tests/load.rs`, 1 bestanden). Die Messung auf dem Referenzgerät mit gemessener Fremdlast samt Bericht gehört zu B17. |
| J21-mac | PASS | `tests/socket.rs` 17/17 und der Unit-Test grün, lokal und in der macOS-CI: vier Verbindungen über dieselbe Schlange, Ende in 1 s mit Abbruch, Socket-Datei weg; antwortender Server; verwaiste Datei; Rechte über `symlink_metadata`; `0755` abgelehnt; UID `0` und erfundene UID; Programm mit fremder UID gibt `unavailable`; Pfad über der Grenze. Die Gegenproben `0666` (G1) und „Prüfung besteht immer“ (G2) machen Tests rot. `ls -la` oben. Zweites Benutzerkonto: nicht geprüft, siehe unten. |
| J34-mac | PASS | `lsof -nP -i -a -p` ohne Netzverbindung für Programm und Prozess mit Server und Kanal (oben). Zusätzlich prüft der Test `j37_end_to_end_over_the_program_and_the_socket` mit `lsof`, grün. |
| J44-mac | PASS | CI 51422503466 auf 29b9af4: Job „macOS rust and ui“ auf `macos-latest` grün, mit `cargo test --workspace --locked --no-fail-fast` und den Kanaltests nach J21-mac (im Log). Der Lauf 51910112568 auf 283cc46 lief beim Abschluss noch; er enthält nur Doku-Änderungen. |
| J45-mac | PASS | `kb-mcp/README.md`, Abschnitt „macOS“ (Z. 55-63): Socket, Ort, Rechte, UID-Prüfung beider Seiten, Grenze von 103 Byte bzw. 35 Byte Benutzername. Z. 184: Pfad im Bundle `/Applications/RagOxide.app/Contents/MacOS/ragoxide-mcp`. |
| J48-mac | PASS | Codesuche oben. `cargo clippy -p kb-mcp --all-targets --all-features -- -D warnings` auf macOS grün. `tests/source.rs` 3/3. |

## Oberfläche (ui-chat, ui-library, ui-viewer)

### Testlauf (`ui/`)

| Befehl | Ergebnis |
|---|---|
| `pnpm install --frozen-lockfile` | sauber |
| `pnpm lint` (eslint, prettier) | sauber |
| `pnpm check` (svelte-check `--fail-on-warnings`) | sauber |
| `pnpm test` (vitest) | 26 Dateien, 468 Tests bestanden |
| `pnpm build` | gebaut (507 ms) |
| `E2E_PORT=5287 pnpm e2e --project=webkit` (= Projekte `chromium` und `webkit`) | 388 Tests, **378 bestanden, 10 übersprungen, 0 rot, 0 flaky** (6,0 min) |
| zweiter Lauf, nur `--project=webkit`, mit `SCREENSHOT_DIR` | 194 Tests, 189 bestanden, 5 übersprungen, 0 rot, 0 flaky (5,4 min) |
| CI 51422503466, Job „macOS rust and ui“ | E2E in beiden Engines: 378 bestanden, 10 übersprungen (26,8 min) |

Übersprungen sind je Engine 5 Tests: 3 Varianten der KC78-Scrollbar-Tests (`process.platform !== "win32"`, macOS hat Overlay-Scrollleisten; laut Abnahme ui-chat ZURÜCKGESTELLT (Windows, ADR 0300)) und 2 Messungen in `viewer/e2e/bundle.spec.ts` (nur mit `VIEWER_MEASURE=1`, M62). Kein `skip` nach Browser (`rg "test\.skip|browserName"` über alle Specs).

### Sichtung (Bildschirmfotos in WebKit)

Aus dem WebKit-Lauf habe ich diese Bilder angesehen:

- Rahmen „Antwort und Beleg“: breit und schmal, hell und dunkel (`frame-de-light-wide`, `frame-de-dark-wide`, `frame-de-dark-narrow`).
- Bibliothek: Übersicht breit dunkel und Menü schmal hell (`library-overview-wide-dark-de`, `library-menu-narrow-light-de`).
- Dokumentansicht, mittlere Breite: ganze Seite dunkel und Tabellenblatt hell (`m57-medium-dark-de-whole-page`, `m57-medium-light-de-sheet`).

Ergebnis:

- Keine abgeschnittenen oder überlappenden Bedienelemente. Kontrast und Hervorhebungen sind in beiden Schemata in Ordnung.
- Die Zoomwahl „Seitenbreite“ ist mit nativem Doppelpfeil so hoch wie „Ausschnitt“ (Fix aus B16).
- Lange Pfade und Dateinamen brechen um.
- Bedienelemente stehen in der Systemschrift von macOS, Antworten und Auszüge in Literata.

Systemschrift: `--font-ui` ist `"Segoe UI Variable Text", "Segoe UI", system-ui, -apple-system, "SF Pro Text", …`. Segoe ist auf diesem Mac nicht installiert (`/Library/Fonts`, `~/Library/Fonts`, `/System/Library/Fonts`), also greift `system-ui` (SF, `SFNS.ttf`). Das bestätigen die Bilder.

Beobachtung ohne Befund: Im Bild `frame-de-light-wide` aus dem WebKit-Lauf ist das Seitenvorschaubild der PDF noch leer. Eine eigene Probe (WebKit, 1440 × 900, hell, Foto nach 3 s) zeigt das Vorschaubild vollständig. Das Bild wurde also nur aufgenommen, bevor das Vorschaubild fertig gezeichnet war. Kein Test verlangt das Vorschaubild zu diesem Zeitpunkt.

Tastenkürzel ⌘: Die Oberfläche hat keine Kürzel mit Strg oder ⌘ (`rg "metaKey|ctrlKey|Ctrl|Strg"` ohne Treffer außerhalb der Tests). Sie nutzt nur Enter/Umschalt+Enter (mit `isComposing`), Esc, Pfeiltasten, Pos1/Ende und Tab. Unter macOS braucht Tab in WebKit bei ausgeschalteter Tastaturnavigation Wahl+Tab. Das ist bekannt (ui-webkit, H1) und steht im Handbuch (029adde). ⌘C/⌘V/⌘X/⌘A/⌘Z über das Menü „Bearbeiten“ ist O53-mac im Paket O und gehört nicht zu diesen Paketen.

### Kriterien ui-chat

| Kriterium | Urteil | Beleg |
|---|---|---|
| KC68-mac (Browser-Tests in Chromium und WebKit, ganze Suite nach ADR 0306) | PASS | Eigener Lauf: alle Chat-Tests in beiden Engines grün (Teil der 378). In der CI auf macOS beide Engines (`pnpm e2e --project=webkit` ergänzt `chromium`), 378 bestanden. |
| KC68-mac (Sichtung in der gebauten Desktop-App mit Bildschirmfotos nach KC65) | NICHT TESTBAR | Auf dem Rechner gibt es keine installierte App. Im Worktree gibt es keine gebaute App, `cargo tauri` ist nicht installiert. Es gibt ein DMG aus dem Worktree `b12` mit echtem Backend. Dessen Start würde den echten Datenordner `~/Library/Application Support/dev.kerker.ragoxide` anlegen bzw. nutzen. Vor allem hat diese Sitzung keine Freigabe für Bildschirmaufnahmen (`screencapture` meldet „could not create image from display“) und kein Werkzeug, um eine Desktop-App zu bedienen. Die Freigabe zu erteilen wäre eine Änderung der Systemeinstellungen. |
| KC78-Scrollbar-Tests | ZURÜCKGESTELLT (Windows, ADR 0300) | Laut Abnahme ohne Mac-Gegenstück. In der Windows-CI (Job „ui lint, typecheck, test, build, e2e“) grün. |
| KC21 / S06 Systemschrift (Mac-Seite) | PASS (Browser) | Siehe „Sichtung“: SF über `system-ui`, Literata in Antworten. |
| S04-mac (WKWebView statt WebView2) | PASS (Browser-Teil), Rest NICHT TESTBAR | Die Wächter gegen fremde Anfragen laufen in WebKit grün (KC24, Literata ohne Netz, `watch()` im Viewer, `guard` in Bibliothek und Einstellungen). Der Mitschnitt eigener Verbindungen von WKWebView ist O35-mac in der App (Paket O, B14). |

### Kriterien ui-library

| Kriterium | Urteil | Beleg |
|---|---|---|
| L41-mac (Browser-Tests in Chromium und WebKit) | PASS | Alle Tests unter `library/e2e/` und `settings/e2e/` grün, in beiden Engines lokal und in der macOS-CI. Darunter L36/L38 in drei Breiten × hell/dunkel. |
| L41-mac (Sichtung in der Desktop-App mit nativem Ordnerdialog) | NICHT TESTBAR | Wie bei KC68-mac. Den nativen Ordnerdialog gibt es nur in der App, und er lässt sich ohne Bedienwerkzeug nicht öffnen. |

### Kriterien ui-viewer

| Kriterium | Urteil | Beleg |
|---|---|---|
| M60-mac (Browser-Tests in Chromium und WebKit) | PASS | Alle Tests unter `viewer/e2e/` grün in beiden Engines (alle Varianten von „states in … (M55, M57)“). Bildschirmfotos angesehen (siehe oben). |
| M60-mac (PDF-Anzeige mit Worker und CSP in der gebauten Desktop-App gesichtet, M13) | NICHT TESTBAR | Wie bei KC68-mac. Die CSP der App gilt nur in WKWebView mit `tauri://`, im Browser nicht nachstellbar. |

## Hinweise (keine Blocker)

- **H1 (kb-mcp, schon im Bericht B9 als H2):** Kein Test für einen vorhandenen Ordner `mcp` mit fremdem Besitzer. Gegenprobe G5 bleibt grün. Der Code lehnt ihn ab (`prepare_folder`). J21-mac verlangt dafür keinen Test, F-J17-mac verlangt das Verhalten. Das ließe sich wie die fremde UID simulieren, weil `prepare_folder` den Besitzer schon als Parameter nimmt.
- **H2 (kb-mcp, schon im Bericht B9 als H1):** Die Doku von `current_uid` sagt weiter: „without a runtime it fails with an error instead of a panic“. In einer Laufzeit ohne IO panikt `tokio` aber. Im Betrieb ist IO immer an.
- **H3 (Umgebung):** In den Worktrees unter `RagOxide-wt/` löst `pnpm` über mise zu pnpm 9.15.9 auf (`node/lts/bin/pnpm`). Das bricht bei `ui/pnpm-workspace.yaml` ohne `packages` ab („packages field missing or empty“). Im Hauptrepo greift 12.6.0. Ich habe mit `mise exec pnpm@12.6.0 -- pnpm …` gearbeitet, ohne globale Installation. Das betrifft weder Produkt noch CI, aber Agenten in Worktrees.
- **H4:** Der CI-Schritt heißt „e2e (playwright, Chromium and WebKit)“ und ruft `pnpm e2e --project=webkit` auf. Das ist richtig, weil `pnpm e2e` schon `--project=chromium` setzt. Es ist aber nicht offensichtlich.

## Nicht geprüft

- **Sichtung in der gebauten Desktop-App** (KC68-mac, L41-mac, M60-mac, Rest von S04-mac): NICHT TESTBAR, Gründe oben (keine Freigabe für Bildschirmaufnahmen, kein Bedienwerkzeug, keine Installation erlaubt, DMG nur mit echtem Backend).
- **J04-mac Messung:** B17.
- **Zweites Benutzerkonto (J21-mac):** keins vorhanden. Ein neues Konto anzulegen wäre eine Systemänderung. Die fremde UID ist nur simuliert, belegt durch G2 und die Tests.
- **Pfadlänge 103/104 Byte:** nicht als eigene Probe wiederholt, nur über `j21_mac_path_length` und G3 (eigene Probe im Bericht B9).
- **Windows:** nicht Teil von B18. Die Windows-Jobs der CI 51422503466 sind grün.
- **Echte Eingabegeräte** (Touchpad-Nachlauf in WebKit): Alle Ereignisse in den Tests sind synthetisch.
- **Aufräumen:** Probedateien entfernt, Gegenproben zurückgenommen, Worktree bis auf diesen Bericht unverändert. Bildschirmfotos und Testausgaben liegen nur unter `/tmp/b18c`, nicht im Repo.
