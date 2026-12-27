# Bericht Paket J – kb-mcp

Stand: 2026-12-12. Grundlage: `docs/abnahme-kb-mcp.md` Fassung 4 (J01 bis J56, F-J1 bis F-J17, ADR 0206 bis ADR 0216, dazu ADR 0279, 0280, 0284, 0288, 0292, 0293, 0296), Vertrag `kb-core` Fassung 12. Durchgang 1 entstand nach Fassung 2; was die Nacharbeit nach Fassung 4 geändert hat, steht im Abschnitt „Nacharbeit nach Fassung 4“ am Ende. Kein Push; lokal liegen ein Zwischenstand und der Merge von `main` als Commits auf dem Paket-Branch.

## Umfang

Gebaut, alles unter `kb-mcp/`:

- **Bibliothek** `kb_mcp`: `McpServer` über einer `KnowledgeBase` mit `serve_connection`, `serve_stdio`, unter Windows `serve_pipe`/`serve_pipe_named` und unter unix `serve_socket`/`serve_socket_at` (Kanal der App); `run_bridge` mit `BridgeOptions` (Ablauf des Programms); `pipe_name`/`pipe_name_for` (nur Windows), `socket_path`/`socket_path_in` (nur unix); Werkzeugliste und Vorlage (`tools`, `resource_template`).
  - `src/protocol.rs`: Zeilen, Fassungen 2025-11-25 und 2026-07-28, Fehlercodes, lokale Antworten (`initialize`, `server/discover`, `ping`, `tools/list`, `resources/templates/list`).
  - `src/connection.rs`: eine Verbindung: Zeilen bis 16 MiB, Dispatch, Grenzen je Verbindung, Abbruch, Verbindungsende, Serialisierung großer Ergebnisse auf dem Blocking-Pool.
  - `src/tools.rs`, `src/render.rs`, `src/catalog.rs`: die vier Werkzeuge, Ressourcen, Markdown der Dokumente, Fundstellen, Adressen, Cursor, Schemata.
  - `src/pipe.rs`: Kanal (Named Pipe), `src/pipe_security.rs`: Rechte und Besitzerprüfung (einziges Modul mit `unsafe`), `src/bridge.rs`: Ablauf von `ragoxide-mcp`, `src/diag.rs`: Diagnose auf stderr.
  - Seit B9 (2026-12-22): `src/socket.rs`: Kanal unter unix (Unix-Socket), `src/socket_security.rs`: UID des Gegenübers, beide ohne `unsafe`.
- **Programm** `src/bin/ragoxide-mcp.rs` (Konsolenprogramm, `run_bridge` auf stdio, Panic-Hook nur nach stderr).
- **Beispiel** `examples/mock_server.rs` (Mock-Wissensbasis mit `kb-core/testdata`, Testvariablen `RAGOXIDE_MCP_EXAMPLE_DELAY_MS` und `RAGOXIDE_MCP_EXAMPLE_PANIC`).
- **Tests** in `tests/` (Testmittel in `tests/common/mod.rs`, erwartete Werkzeugliste in `tests/data/tools.json`).
- **README.md** (deutsch, mit Zuordnung Kriterium → Test) und dieser Bericht.

Außerhalb von `kb-mcp/` geändert: nur `Cargo.lock` (neue Abhängigkeiten von `kb-mcp`). `kb-core` und das Wurzel-`Cargo.toml` sind unverändert (`git diff -- kb-core Cargo.toml` leer).

## Tests und Ergebnisse

Schlusslauf von Durchgang 1 am 2026-12-12, 10:36 bis 10:45 (Schlusslauf der Nacharbeit siehe „Nacharbeit nach Fassung 4“), Fremdlast laut `Win32_Processor.LoadPercentage` 10 bis 79 %, freier Platz auf C: 40 GB:

| Prüfung | Ergebnis |
|---|---|
| `cargo fmt --all --check` | sauber |
| `cargo clippy --workspace --all-targets --all-features -- -D warnings` | sauber |
| `cargo test --workspace --no-fail-fast` | 607 bestanden, 0 fehlgeschlagen, 3 ignoriert (die ignorierten gehören nicht zu `kb-mcp`) |
| `cargo test -p kb-mcp`, zehnmal nacheinander | 10 von 10 grün, je 74 Tests |
| `RUSTDOCFLAGS=-D warnings cargo doc -p kb-mcp --no-deps` | sauber |
| `cargo build --locked` | sauber |
| `cargo deny check` | siehe unten: `advisories` mit den bekannten Meldungen zu `serde`/`serde_json`, sonst ok |

Tests von `kb-mcp` nach der Nacharbeit (81): Einheitentests in `src` 5, `tests/ask.rs` 10, `tests/documents.rs` 7, `tests/errors.rs` 3, `tests/load.rs` 1, `tests/pipe.rs` 13 (nur Windows), `tests/queue.rs` 12, `tests/resources.rs` 6, `tests/search.rs` 4, `tests/server.rs` 5, `tests/source.rs` 3, `tests/stdio.rs` 12. Die Zuordnung Kriterium → Test steht im README.

## Abhängigkeiten

| Abhängigkeit | Version | Art | Zweck | Lizenz |
|---|---|---|---|---|
| `kb-core` | Workspace | normal | Vertrag, Fassade | Workspace |
| `tokio` | `=1.54.1` | normal (`io-util`, `io-std`, `macros`, `rt`, `time`; Windows: `net`); dev: `process`, `rt-multi-thread`, `test-util` | Ein- und Ausgabe, Zeit, Named Pipe | MIT |
| `futures` | Workspace, 0.3.34 | normal | Ströme, `FuturesUnordered`, `Abortable` | MIT OR Apache-2.0 |
| `serde_json` | Workspace, 1.0.157 | normal; dev zusätzlich mit `raw_value` und `preserve_order` (J56) | JSON-RPC | MIT OR Apache-2.0 |
| `sha2` | Workspace, 0.10.9 | normal | Name der Pipe | MIT OR Apache-2.0 |
| `windows-sys` | `=0.61.2` | nur `[target.'cfg(windows)'.dependencies]`, fünf Features | F-J17 | MIT OR Apache-2.0 |
| `kb-core` (`mock`) | Workspace | dev | Mocks | Workspace |
| `async-trait` | Workspace, 0.1.92 | dev | Testdoubles | MIT OR Apache-2.0 |
| `jsonschema` | `=0.63.2`, `default-features = false` | dev | Schemaprüfung | MIT |
| `rmcp` | `=3.12.0`, `default-features = false`, `client`, `transport-async-rw`, `transport-child-process` | dev | MCP-Client (J37) | Apache-2.0 |

Versionen und Alter (Regel: aktuell, aber mindestens zwei Wochen alt): `rmcp` 3.12.0 vom 2026-11-26 und `jsonschema` 0.63.2 vom 2026-11-26 sind die neuesten Fassungen, die die Regel erfüllen. `tokio` bleibt auf 1.54.1 aus `Cargo.lock` (1.54.2 ist vom 2026-12-11, zu neu), `windows-sys` auf 0.61.2 (0.101.0 ist vom 2026-11-30, zu neu). Lizenzen stehen in `allow` von `deny.toml`; `deny.toml` ist unverändert.

Quellen: docs.rs/crate/rmcp/3.12.0; github.com/modelcontextprotocol/rust-sdk, `CHANGELOG.md` „3.12.0 – 2026-11-26“; Lizenzfeld `license = "Apache-2.0"` im `Cargo.toml` des veröffentlichten Crates; crates.io-Seiten der genannten Crates für Datum und Lizenz.

`cargo tree -p kb-mcp -e normal` nennt nur `futures`, `kb-core`, `serde_json`, `sha2`, `tokio`, `windows-sys` und deren Abhängigkeiten; kein `hyper`, `reqwest`, `axum`, `tower-http`, kein `rmcp`, kein Feature `mock`.

### Änderungen an `Cargo.lock`

Gegen `main` nach dem Merge: 278 Zeilen hinzu, 12 entfernt (`git diff --numstat main -- Cargo.lock`). 22 neue Pakete, alle nur über die Dev-Abhängigkeiten `rmcp` und `jsonschema` (`data-encoding` 2.11.1 liegt inzwischen schon auf `main`): `borrow-or-share` 0.2.4, `email_address` 0.2.10, `fancy-regex` 0.20.2, `fluent-uri` 0.4.1, `fraction` 0.17.0, `jiff`/`jiff-core`/`jiff-static` 1.1.1, `jsonschema`/`jsonschema-regex`/`jsonschema-value`/`referencing` 0.63.2, `micromap` 0.3.0, `num` 0.4.3, `num-cmp` 0.1.0, `num-iter` 0.1.46, `outref` 0.5.2, `process-wrap` 10.0.2, `rmcp` 3.12.0, `unicode-general-category` 1.1.0, `uuid-simd` 0.8.0, `vsimd` 0.8.0. Drei bestehende Pakete sind gestiegen, weil `jsonschema` 0.63.2 `regex >= 1.13.2` verlangt: `regex` 1.13.1 → 1.13.2, `regex-automata` 0.4.18 → 0.4.19, `regex-syntax` 0.8.11 → 0.8.12 (alle vom 2026-11-18, MIT OR Apache-2.0, nur Patch-Stufe). Die übrigen entfernten Zeilen sind Abhängigkeitslisten bestehender Einträge (`kb-mcp` selbst, `jiff` 0.2.45/`jiff-static` 0.2.45 wegen der zweiten `jiff`-Linie, `getrandom` mit `js-sys`/`wasm-bindgen` nur für wasm-Ziele).

### `cargo deny check`

Durchgang 1 (vor dem Merge, `serde_json` 1.0.154): `advisories FAILED, bans ok, licenses ok, sources ok`, mit den damals bekannten Meldungen des Workspace: RUSTSEC-2026-0649 (`RawValue` aus einer Map ohne Prüfung), RUSTSEC-2026-0650 (Stapelüberlauf beim Parsen nicht vertrauenswürdiger Eingaben) und RUSTSEC-2026-0659 (`bool` als Map-Schlüssel, Fehlermeldung nicht UTF-8), alle `serde_json`, dazu die zurückgezogenen Fassungen von `serde`, `serde_derive` und `serde_core`. Durchgang 1 hatte den Stapelüberlauf fälschlich RUSTSEC-2026-0659 zugeordnet; richtig ist RUSTSEC-2026-0650. Mit `main` kam `serde_json` 1.0.157, das alle drei behebt; den Stand nach dem Merge nennt „Nacharbeit nach Fassung 4“. RUSTSEC-2026-0628 ist befristet ausgenommen (ADR 0255) und erscheint nicht. Die Warnungen `duplicate` (80 im Arbeitsbaum) sind Hinweise, keine Fehler; jede davon meldet `cargo deny check bans` auch auf dem heutigen `main` (6cc6a95, dort 87), `kb-mcp` bringt also keine neue doppelte Linie.

## Protokollversionen (J33)

Der Server spricht 2025-11-25 (mit `initialize`) und 2026-07-28 (zustandslos, `server/discover`, Version je Anfrage in `_meta`). Eine andere Version in `_meta` ergibt `-32022` mit `data.requested` und `data.supported`; `initialize` mit unbekannter Version wird mit 2025-11-25 beantwortet (Verhandlung nach 2025-11-25). Das gilt direkt, über stdio und über `ragoxide-mcp` ohne App und nach dem Nachspielen.

`rmcp` 3.12.0 kennt die Fassungen 2024-11-05, 2025-03-26, 2025-06-18, 2025-11-25 und 2026-07-28 (`ProtocolVersion::V_…` in `src/model.rs`, `LATEST = V_2026_07_28`); der Client in J37 läuft in beiden Lebenszyklen (`ClientLifecycleMode::Initialize` und `Discover` mit 2026-07-28).

Quellen: modelcontextprotocol.io/specification/2026-07-28/changelog, …/basic/transports/stdio, …/basic/utilities/cancellation; docs.rs/crate/rmcp/3.12.0.

## Messwerte

Profil: Test-Profil des Workspace ohne Debug-Informationen (`[profile.dev] debug = 0`, ADR 0149), Windows 11, `CARGO_BUILD_JOBS=6`. Fremdlast: auf dem Rechner liefen parallel Bauten und Tests anderer Agenten; die CPU-Last lag laut `Win32_Processor.LoadPercentage` bei den Einzelmessungen zwischen 69 und 100 %, beim Schlusslauf zwischen 10 und 79 %. Die Zeiten stammen aus den `eprintln!`-Ausgaben der Tests (`--nocapture`).

| Kriterium | Messung | Ergebnis | Grenze |
|---|---|---|---|
| J04 | längster Tick-Abstand, jede Anfrage allein (`ask` / `get_document` / `list_documents`) | 39–76 / 9–46 / 11–87 ms (stark lastabhängig) | nur Information |
| J04 | längster Tick-Abstand, alle drei gleichzeitig, bestes von höchstens drei Runden | 22–49 ms bei geringer Last | 50 ms |
| J04 | 10 Läufe nacheinander unter Fremdlast (Zwischenstand, vor den letzten Änderungen) | 9 von 10 bestanden bei 69–100 % CPU; der eine Fehlschlag bei 94–100 %, alle drei Runden über 50 ms | 50 ms |
| alle | `cargo test -p kb-mcp` zehnmal (Schlussstand) | 10 von 10 grün bei 10–79 % CPU | – |
| J24 | Abbruch bis `Done`/`Cancelled` am Answerer, je Phase | 0,25–9,5 ms | sofort, 1 s Stille |
| J25 | Ende der Eingabe bis Ende der Verbindung (In-Memory) | 3,9 ms | 1 s |
| J25 | Ende von stdin bis Ende des Kindprozesses (Beispiel) | 18–51 ms | 1 s |
| J21 | Token ausgelöst bis alle vier Verbindungen zu | 1,2 ms | 1 s |
| J22 | Ende von stdin bis Ende der Verbindung zur App | 0,3–0,8 ms | 1 s |
| J22 | Ende von stdin bis Ende des Programms | 4,9–55 ms | 1 s |
| J37 | Ende von stdin bis Ende des Beispiels / des Programms | 8–312 ms / unter 1 ms | 1 s |
| J40 | Spitzen-Arbeitsspeicher des Beispiels nach einer Zeile über 16 MiB (17 MiB) | 24.662.016 Bytes (etwa 23,5 MiB, Spitze des Arbeitssatzes laut `PeakWorkingSet64`); danach `-32700` und `tools/list` beantwortet | keine Panik, erreichbar |
| J22 | größte durchgereichte Zeile (1.000 Zeilen byte-genau) | 2.000.136 Bytes | – |
| J32 | Zeilen auf stderr bei `RAGOXIDE_MCP_LOG=debug` | 20, keine mit Probe-Zeichenfolge | – |

Die längeren Polls im Test-Profil, die J04 bei Last an die Grenze bringen, liegen in den gesperrten Mocks von `kb-core` (siehe Auslegung 2).

## Gegenproben

Jede Gegenprobe ändert genau eine Stelle im Quelltext, baut das Paket, führt die genannten Tests aus und stellt die Datei danach wieder her (Prüfsummen vorher und nachher verglichen, alle gleich). 24 Gegenproben, 22 davon machen mindestens einen Test rot.

| Nr. | Gegenprobe | Änderung | Rot wird |
|---|---|---|---|
| 1 | `level_default` | `ask` ohne `level` nimmt `Balanced` statt `Fast` (`tools.rs`) | `j11_level_from_the_argument_never_from_the_settings` |
| 2 | `stores_chat` | `ask` mit einer `ChatId` statt `None` | `j15_nothing_is_stored_or_changed` |
| 3 | `renumber` | Zitate fortlaufend neu nummeriert statt mit der Nummer des Vertrags | `j12_citations_keep_the_numbers_of_the_contract` |
| 4 | `cancel_no_token` | `notifications/cancelled` löst das Token nicht aus (`connection.rs`) | `j24_cancel_in_every_phase` |
| 5 | `answer_after_cancel` | Antwort einer abgebrochenen Anfrage wird trotzdem gesendet | `j24_cancel_other_requests` |
| 6 | `streams_kept` | Verbindungsende wartet auf laufende Anfragen, statt sie zu verwerfen | `j25_end_of_connection_drops_the_streams` (nach Härtung: Zeitgrenze 1 s auf das Ende der Verbindung; vorher hing der Test) |
| 7 | `writes` | `resources/read` speichert den Inhalt über `Store::save_content` | `j18_read_only_under_repeated_calls` |
| 8 | `limit_bound` | Obergrenze von `limit` bei `search` 21 statt 20 | `j09_invalid_input_never_reaches_the_facade` |
| 9 | `protocol_error` | ungültige Argumente als JSON-RPC-Fehler `-32602` statt `isError` | `j09_invalid_input_never_reaches_the_facade` |
| 10 | `stdout_diag` | Diagnose auf stdout statt stderr (`diag.rs`) | `j32_stdout_carries_only_messages` |
| 11 | `max_other` | Grenze gleichzeitiger anderer Anfragen 9 statt 8 | `j42_limits_per_connection` |
| 12 | `no_replay` | Programm spielt `initialize` nach dem Wiederverbinden nicht nach (`bridge.rs`) | `j22_replay_of_the_handshake` |
| 13 | `page_size` | Seitengröße von `resources/list` 201 statt 200 | `j49_template_and_paged_list` |
| 14 | `links_twice` | Ressourcenlinks je Dokument nicht mehr nur einmal | `j51_links_of_answers`, `j51_resource_links_once_per_document` |
| 15 | `pipe_rights` | DACL ungeschützt mit Administratoren, „Jeder“ lesend und anonym lesend | `j21_rights_of_the_pipe` |
| 16 | `owner_always` | Besitzerprüfung besteht immer | `j21_owner_check`, `j21_bridge_refuses_a_server_of_another_user` |
| 17 | `late_cancel` | später Abbruch einer fertigen Anfrage unterdrückt deren Antwort | `j24_late_unknown_and_malformed_cancels` |
| 18 | `method_logged` | unbekannte Methodennamen ungefiltert ins Protokoll | `j32_stdout_carries_only_messages` |
| 19 | `folder_in_name` | Dateiname mit ganzem Pfad statt nur dem letzten Teil (`render.rs`) | `j17_list_documents_pages_and_statuses`, `j18_read_only_under_repeated_calls`, `j49_template_and_paged_list`, `j49_reserved_characters_round_trip`, `j51_resource_links_once_per_document`, `j26_progress_follows_the_phases`, `j29_missing_model_and_level_not_offered` (Prüfung J35 in `Client::next`) |
| 20 | `blocking_call` | `get_document` blockiert den Thread 120 ms (`std::thread::sleep`) | `j04_no_call_blocks_the_executor` |
| 20a | `unsorted_required` | `required` ohne Sortierung (`catalog.rs`, Stand vor Auslegung 13) | `j07_tool_list_is_fixed`, `j33_both_protocol_versions_in_memory`, nur in `cargo test --workspace` (dort tatsächlich beobachtet) |
| 21 | `inline_serialize` | Antwortzeile auf dem Executor statt auf dem Blocking-Pool serialisiert | **bleibt grün** (siehe unten) |
| 22 | `not_biased` | `select!` ohne `biased` (Zeilen nicht mehr vor laufenden Anfragen) | **bleibt grün**, auch in 10 Läufen aller J24-Tests (siehe unten) |
| 23 | gemeinsame Schlange | – | nicht als Gegenprobe machbar (siehe unten) |

- **`inline_serialize` (21):** Seit `response_line` die Hülle ohne tiefe Kopie baut, bleibt das Serialisieren der größten Antwort (etwa 2,8 MB) im Test-Profil bei geringer Last unter 50 ms; J04 erkennt die Verlagerung daher nicht. Der Blocking-Pool bleibt als Reserve gegen Last; dass J04 einen echten blockierenden Aufruf erkennt, zeigt Gegenprobe 20.
- **`not_biased` (22):** Ohne `biased` wird eine Abbruchzeile, die direkt hinter ihrer Anfrage kommt, mal vor, mal nach dem ersten Poll der Anfrage gelesen. In beiden Reihenfolgen endet der Strom mit `Cancelled` und es kommt keine Antwort, was J24 verlangt; ob `ask` vorher schon aufgerufen wurde, prüft kein Kriterium. Die Ordnung ist eine Härtung, kein Kriterium.
- **Gemeinsame Schlange (23):** Dass alle Verbindungen dieselbe `KnowledgeBase` und damit dieselbe Schlange der Fassade nutzen (J19, J21), lässt sich im Paket nicht verletzen: Der Server erhält die `KnowledgeBase` von außen und kann ohne die Mocks von `kb-core` keine eigene bauen.

## Rechte der Pipe und Besitzerprüfung (J21)

- Gelesen mit einem PowerShell-Kindprozess über .NET (`NamedPipeClientStream.GetAccessControl().GetSecurityDescriptorSddlForm('Access')`), ohne `unsafe` im Test. Ergebnis bei einer und bei vier offenen Instanzen: `D:P(A;;FA;;;SY)(A;;FA;;;<SID des Benutzers>)` – geschützt (`P`), keine geerbten Einträge, genau Benutzer und System mit Vollzugriff, kein Eintrag für Administratoren, „Jeder“, anonym, Netzwerk oder authentifizierte Benutzer.
- Belegter Name (fremder Testserver mit Standardrechten zuerst): `serve_pipe_named` endet sofort mit `AddrInUse` („a pipe with the name of the MCP channel exists already …“).
- Besitzerprüfung gegen eine Pipe der Kanal-Funktion: mit der eigenen SID erfolgreich, mit `S-1-5-18` und mit der erfundenen SID `S-1-5-21-1111111111-2222222222-3333333333-4242` `PermissionDenied`. `run_bridge` mit fremder erwarteter SID gegen einen fremden Testserver: `tools/call` ergibt `unavailable`, der Testserver empfängt 0 Bytes.
- Gegenproben: Standardrechte (`D:` ohne `P` mit Administratoren, „Jeder“ lesend, anonym lesend) und eine Besitzerprüfung, die immer besteht, machen je Tests rot (siehe Gegenproben).
- Zweites Benutzerkonto: nicht geprüft (siehe „Nicht geprüft“).

## `unsafe`-Blöcke in `src/pipe_security.rs` (F-J17)

Das Modul ist nur unter `cfg(windows)` eingebunden (`lib.rs`), beginnt mit den zwei Attributzeilen, die dort `unsafe` erlauben und Blöcke ohne `// SAFETY:` zum Fehler machen (Zeilen 17 und 18), hat kein `unsafe fn` und kein `unsafe impl`. Die 13 Blöcke:

| Nr. | Stelle | Aufruf | Vorbedingungen, Zeiger, Freigabe |
|---|---|---|---|
| 1 | `HandleGuard::drop` | `CloseHandle` | Handle aus erfolgreichem `OpenProcess`/`OpenProcessToken`, genau einmal geschlossen. |
| 2 | `LocalGuard::drop` | `LocalFree` | Nur nicht-null; Speicher aus `ConvertSidToStringSidW` bzw. `ConvertStringSecurityDescriptorToSecurityDescriptorW` (`LocalAlloc`), genau einmal freigegeben. |
| 3 | `sid_text` | `ConvertSidToStringSidW` | SID im Puffer des Aufrufers, der während des Aufrufs lebt; Ausgabezeiger auf lokale Variable; bei Fehler bleibt er null, nichts freizugeben. |
| 4 | `sid_text` | Lesen der UTF-16-Zeichenkette | Zählen bis NUL innerhalb der Zuteilung, Slice endet vor dem Freigeben durch den Wächter. |
| 5 | `process_user_sid` | `OpenProcessToken` | gültiges Prozess-Handle; Token nur bei Erfolg genutzt, dann im Wächter. |
| 6 | `process_user_sid` | `GetTokenInformation` (Größe) | Null-Puffer mit Länge 0 erlaubt, schreibt nur `needed`; `needed == 0` ist Fehler. |
| 7 | `process_user_sid` | `GetTokenInformation` (Daten) | Puffer aus `u64` (8-Byte-Ausrichtung für `TOKEN_USER`), mindestens `needed` Bytes, lebt bis Funktionsende; Rückgabewert geprüft. |
| 8 | `process_user_sid` | Lesen von `TOKEN_USER.User.Sid` | nur nach Erfolg; die SID zeigt in denselben Puffer, der lebt, solange `sid_text` liest. |
| 9 | `current_user_sid` | `GetCurrentProcess` | keine Vorbedingung; Pseudo-Handle, wird nicht geschlossen (kein Wächter). |
| 10 | `create_pipe_instance` | `ConvertStringSecurityDescriptorToSecurityDescriptorW` | NUL-terminierte UTF-16-SDDL lebt während des Aufrufs; Ausgabe im `LocalGuard`; bei Fehler null. |
| 11 | `create_pipe_instance` | `ServerOptions::create_with_security_attributes_raw` | `SECURITY_ATTRIBUTES` auf dem Stack, Deskriptor vom Wächter bis nach dem Aufruf gehalten; der Kern kopiert ihn, danach Freigabe erlaubt; Handle gehört dem `NamedPipeServer`. |
| 12 | `check_server_owner` | `GetNamedPipeServerProcessId` | Handle der ausgeliehenen Client-Seite bleibt offen; Ausgabe in lokale Variable; Rückgabewert geprüft. |
| 13 | `check_server_owner` | `OpenProcess` | keine Zeigerargumente; null ist Fehler, sonst im Wächter. |

Fehler kommen als `io::Error` mit `last_os_error` bzw. `PermissionDenied`, nie als Panik.

## Laufzeitprobe Netz (J34)

Während `j37_end_to_end_over_the_program_and_the_channel` (Programm `ragoxide-mcp`, Beispielserver, Testprozess mit dem Kanal) fragt der Test für jede der drei Prozesskennungen:

```
foreach ($p in @(<pid ragoxide-mcp>,<pid mock_server>,<pid Testprozess>)) {
  $t = @(Get-NetTCPConnection -OwningProcess $p -ErrorAction SilentlyContinue).Count
  $u = @(Get-NetUDPEndpoint -OwningProcess $p -ErrorAction SilentlyContinue).Count
  "$p tcp=$t udp=$u" }
```

Ausgabe (zwei Läufe): `43188 tcp=0 udp=0`, `24972 tcp=0 udp=0`, `18456 tcp=0 udp=0` bzw. `2040 tcp=0 udp=0`, `37588 tcp=0 udp=0`, `46804 tcp=0 udp=0`. Die Codesuche `rg -n "TcpListener|TcpStream|UdpSocket|std::net|tokio::net::(Tcp|Udp)|reqwest|hyper|axum" kb-mcp/src` ergibt keinen Treffer.

## Abweichungen

1. **Eigener Kern, `rmcp` nur als Client (J03).** Angenommen mit ADR 0296 (ersetzt ADR 0290 und 0291): Der eigene Kern bleibt, kein Umbau auf `rmcp`, kein Fork; `rmcp` steht nur unter `[dev-dependencies]` mit fester Version und `default-features = false`. Durchgang 1 hatte das als Abweichung von J03 in Fassung 2 begründet: Der Server ist eine eigene schmale Schicht über `serde_json`; `rmcp` steht nur unter `[dev-dependencies]` als Client. Gründe aus dem Quelltext von `rmcp` 3.12.0:
   1. Eine Nachricht vor `initialize`, die keine Anfrage ist, beendet die Verbindung (`ServerInitializeError::ExpectedInitializeRequest`); F-J12 und J28 verlangen, dass die Verbindung bleibt.
   2. Doppelte Kennungen überschreiben still den Eintrag (`local_ct_pool.insert`); F-J12 verlangt `-32600` und eine unberührte laufende Anfrage.
   3. Nach dem Ende der Eingabe wartet `rmcp` bis zu 5 s auf Antworten der Handler, bevor es sie abbricht; J25 verlangt Ende und freie Schlange in 1 s.
   4. Ein Panic in einem Handler beendet dessen Task, die Anfrage bleibt ohne Antwort; J32 verlangt eine Antwort oder ein sauberes Ende.
   5. Das Programm muss ohne App dieselben Antworten auf `initialize`, `server/discover` und `tools/list` geben wie der Server (F-J15); das braucht einen gemeinsamen Kern ohne Laufzeit von `rmcp`.
   Folge: kein `server`/`transport-io`, aber auch kein HTTP-Stack und keine zusätzliche Laufzeitabhängigkeit; die Werkzeugliste ist ein fester, im Test gegen `tests/data/tools.json` und per `jsonschema` geprüfter Katalog. Die Verträglichkeit mit einem echten MCP-Client prüft J37 mit `rmcp` in beiden Lebenszyklen.
2. **Programm im Test über `USERNAME`.** Die Tests von J22/J33/J37 mit dem echten Programm setzen im Kindprozess `USERNAME` auf einen Testnamen. Der Name der Pipe entsteht nach F-J1 ohnehin aus dem Benutzernamen; die Besitzerprüfung nutzt die SID aus dem Token, nicht die Variable. So findet das Programm die Pipe des Tests und nie den Kanal einer echten App. Das Programm liest keine eigene Testvariable.

## Auslegungen

1. **J04, Messung in Runden.** Entfallen mit ADR 0299 (2026-12-20): Der Test misst „alle drei gleichzeitig“ nur noch einmal, Fremdlast regelt ADR 0293. Bisheriger Text: Der Test misst zuerst jede der drei Anfragen allein und dann bis zu dreimal alle drei gleichzeitig; er besteht, wenn in mindestens einer gleichzeitigen Runde der längste Tick-Abstand höchstens 50 ms ist, und gibt jede Runde aus. Begründung: Unter voller Fremdlast (bis 100 % CPU durch parallele Bauten) verdrängt Windows den einzigen Thread der Serverlaufzeit für Zeitscheiben von 15 bis 60 ms, auch wenn der Server nichts blockiert; ein einzelner Lauf misst dann den Rechner, nicht den Executor. Drei Runden trennen beides, ohne die Grenze zu lockern: Ein echter blockierender Aufruf (Gegenprobe 20, `blocking_call`) überschreitet die 50 ms in jeder Runde.
2. **J04, Mittel gegen lange Polls.** Damit kein Poll länger als einige Millisekunden dauert: Die Antwortzeile großer Ergebnisse (`tools/call`, `resources/read`) wird auf dem Blocking-Pool serialisiert (`spawn_blocking`), große Werte (Dokument, Liste mit 100.000 Einträgen) werden dort freigegeben, nach jedem Element des Antwortstroms gibt `ask` den Executor einmal frei, und `response_line` baut die Hülle ohne tiefe Kopie. Die Testdoubles für J04 (`BigGenerator`, `TestIndex`, `TestStore` in `tests/common`) geben selbst zwischendurch frei, wie es echte Komponenten mit Ein- und Ausgabe tun; verbleibende längere Polls liegen in den Mocks von `kb-core` (`MockIndex` etwa 16 ms, `MockReranker` etwa 21 ms im Test-Profil), die gesperrt sind.
3. **J24, später Abbruch.** Eine Anfrage gilt als fertig, sobald ihr Ergebnis vorliegt; ein `notifications/cancelled`, das danach eintrifft, während die Zeile noch serialisiert wird, wird wie der Abbruch einer fertigen Anfrage ignoriert, die Antwort kommt.
4. **J21, Beenden mit laufenden Anfragen.** Nach dem Auslösen des Tokens werden laufende Anfragen abgebrochen und die Verbindungen geschlossen (1,2 ms gemessen). Eine Antwort, die vor dem Schließen schon fertig war, kann noch auf der Leitung stehen; der Test nimmt für die laufende Frage deshalb „keine Antwort“ oder eine Antwort mit `cancelled` an, beides vor dem Ende der Verbindung.
5. **J21, Rechte lesen.** `Get-Acl` auf `\\.\pipe\<Name>` liefert unter Windows PowerShell 5.1 keine Ausgabe; der Test liest die Beschreibung deshalb über .NET (`NamedPipeClientStream.GetAccessControl()`), wie J21 alternativ erlaubt.
6. **J22/J41, kein halbes Schließen.** Named Pipes kennen kein Schließen nur der Schreibseite; ein Client der Pipe beendet seine Verbindung, indem er sein Ende schließt. Die Pipe-Tests schließen so; die Verbindungen über stdio und In-Memory schließen weiterhin nur die Eingabe.
7. **J23, Satz.** `message` (bei `-32000`) und der Text des Werkzeugergebnisses sind genau der Satz aus J23, ohne Zusatz; die Art steht in `data.kind` bzw. im strukturierten Ergebnis.
8. **J31, `data.uri`.** `-32002` („Resource not found“) trägt in `data.uri` die vom Client gesendete Adresse; das ist kein Inhalt der Wissensbasis, die Probe-Zeichenfolge steht nicht darin.
9. **J32, Protokoll.** Auf stderr stehen je Anfrage nur Methode, Kennungsart, Dauer und Ausgang. Methoden außerhalb der acht bekannten (`initialize`, `ping`, `server/discover`, `tools/list`, `tools/call`, `resources/list`, `resources/read`, `resources/templates/list`) werden als „unknown method“ protokolliert, damit ein Client keinen Text über den Methodennamen ins Protokoll schreibt.
10. **J36, „sinnvoll“.** Geprüft: Die Suche nach „Kühlgeräte“ findet eine Fundstelle mit dem Wort, `ask` liefert mindestens ein Zitat, `list_documents` zeigt alle Testdokumente, `get_document` liest jedes, `resources/list` zeigt alle indexierten und jede Adresse lässt sich lesen.
11. **J41, Pipe.** Die 50 Verbindungen über die Pipe laufen über die Kanal-Funktion; `num_alive_tasks` und `strong_count` werden auf der Laufzeit des Tests gemessen, auf der auch der Kanal läuft.
12. **Programmtests über `USERNAME`.** Siehe Abweichung 2; die Variable ändert nur den Namen der Pipe, nicht die Besitzerprüfung.
13. **J07, feste Reihenfolge in `required`.** Die Listen `required` der Schemata entstehen aus den Schlüsseln von `properties` und werden sortiert. Ohne Sortierung hing ihre Reihenfolge davon ab, ob ein anderes Paket des Builds das Feature `preserve_order` von `serde_json` einschaltet: Im Workspace tut das ein anderes Paket, `cargo test -p kb-mcp` allein nicht. `j07_tool_list_is_fixed` und `j33_both_protocol_versions_in_memory` waren deshalb nur in `cargo test --workspace` rot. Gefunden beim Schlusslauf, behoben in `src/catalog.rs`; die App baut im Workspace und hätte eine andere Liste geliefert als `ragoxide-mcp` allein.
14. **J25, Ende mit fehlgeschlagenem Schreiben.** Durch F-J8 (ADR 0292) überholt: Ein Schreibfehler, weil der Client gegangen ist, ist ein normales Ende (siehe „Nacharbeit nach Fassung 4“). `j25_end_of_connection_drops_the_streams` nimmt deshalb nur noch `Ok` an; die Hilfsfunktion `gone` macht jeden Fehler rot.

## Änderungsanträge

1. **F-J14 (1) Schalter für MCP in `Settings`.** Erledigt durch ADR 0279 und 0284: Der Schalter liegt in einer eigenen Datei im Datenordner der App, nicht in `Settings`; README beschreibt das. Ursprünglicher Vorschlag: `Settings::mcp_enabled: bool`, Standard `false`, dazu `SettingsUpdate::mcp_enabled: Option<bool>`. Begründung: Die App speichert ihre Einstellungen über den `Store` der Wissensbasis mit Migrationen; ein eigener Speicher der App nur für diesen Schalter wäre ein zweiter Ort für Einstellungen. Die Bibliothek liest den Schalter nicht (sie hat keinen Weg, sich selbst einzuschalten, J35); die App entscheidet damit, ob sie `serve_pipe` aufruft.
2. **F-J14 (3) Rustdoc von `KnowledgeBase`.** Ein Satz an `KnowledgeBase::ask`: „MCP-Fragen (Paket J) laufen ohne Chat und in der Stufe aus dem Parameter `level` des Werkzeugs, Standard `Fast`; `Settings::answer_level` gilt für sie nicht (ADR 0208).“
3. **Neu: Seitenweises Lesen der Bibliothek.** `KnowledgeBase::documents()` liefert immer alle Einträge; `list_documents` und `resources/list` brauchen je Aufruf nur eine Seite. Bei 100.000 Einträgen kopiert der `Store` jedes Mal die ganze Liste (in J04 der größte Posten von `list_documents`). Vorschlag: `KnowledgeBase::documents_page(offset, limit) -> Result<(usize, Vec<DocumentRecord>)>` in der Reihenfolge von `documents()`, für `resources/list` zusätzlich gefiltert auf `indexed`. Kein Kriterium hängt davon ab.

## Was die App in Phase 2 einbinden muss

- `McpServer::new(kb.clone()).serve_pipe(token)` auf der `tokio`-Laufzeit von Tauri starten, nur wenn MCP eingeschaltet ist; beim Ausschalten und Beenden das Token auslösen (Verbindungen sind dann in höchstens 1 s zu).
- Fehler `AddrInUse` beim Start anzeigen (Kanal belegt, etwa zweite Instanz oder fremdes Programm).
- Schalter in den Einstellungen, standardmäßig aus, mit Datenschutzhinweis (ADR 0212); gespeichert in einer eigenen Datei im Datenordner der App, atomar geschrieben, fehlende Datei heißt aus (ADR 0279, 0284), gesetzt über `set_mcp_enabled` (Paket O, Stufe 2).
- Paket O: `ragoxide-mcp.exe` in Installer und Signierweg (ADR 0248); Programm und App aus demselben Installer.

## Offene Fragen

1. **J04 unter Volllast.** Geklärt durch ADR 0293: Fremdlast als Testparameter, umgesetzt in der Nacharbeit.
2. **Ort des MCP-Schalters.** Geklärt durch ADR 0279 und 0284: eigene Datei der App, keine Migration in `kb-core`.
3. **Release-Profil.** Geklärt: J04 gilt im Test-Profil, ein Release-Lauf ist in Phase 1 nicht verlangt.
4. **RUSTSEC-2026-0650 (`serde_json`, Stapelüberlauf beim Parsen nicht vertrauenswürdiger Eingaben; in Durchgang 1 fälschlich als RUSTSEC-2026-0659 geführt).** Geklärt: `main` hebt `serde_json` auf 1.0.157; J56 sichert das als Regressionstest ab.
5. **`resource_busy` (J28, ADR 0288).** Erledigt 2026-12-20 mit `kb-core` Fassung 13, siehe „Nacharbeit nach Fassung 4“, N3.

## Nicht geprüft

- **J38, J39 (Phase 2):** MCP Inspector und ein echter MCP-Client (LM Studio, Jan) gegen die echte App; damit ist die Abnahme der Pakettabelle („Tools laufen mit dem MCP Inspector und in einem MCP-Client“) in Phase 1 nur zur Hälfte erfüllt (ADR 0213). Einziger Nachweis mit einem MCP-Client ist J37 mit `rmcp`.
- **Echte App, echte Modelle:** In Phase 1 nur Mocks; Dauern je Stufe und das Verhalten beim Modellwechsel sind nicht gemessen.
- **Zweites Benutzerkonto:** Ein zweites Konto stand nicht zur Verfügung; dass ein fremder Benutzer nicht verbinden kann und das Programm dessen Server ablehnt, ist nur über die DACL und die Besitzerprüfung mit fremder SID belegt.
- **macOS und Linux:** Seit 2026-12-20 baut und testet das Paket auf macOS (siehe „Nacharbeit nach Prüfung 2“); Linux nicht gebaut. Den Kanal unter unix gibt es seit B9 (siehe „B9: Kanal unter macOS“); unter Linux ist er nicht gebaut und nicht getestet.
- **CI auf `windows-latest`:** Stand 2026-12-20 siehe „Nacharbeit nach Prüfung 3“.
- **Release-Profil:** J04 nur im Test-Profil gemessen, wie J04 verlangt.

## Nacharbeit nach Fassung 4

Stand 2026-12-12, nach `docs/abnahme-kb-mcp.md` Fassung 4 und dem Prüfbericht `docs/pruefung/kb-mcp.md`. Geändert nur unter `kb-mcp/` und in `Cargo.lock`; `kb-core` unverändert.

### Merge von `main`

Zwischenstand lokal als Commit gesichert, dann `main` (mit 8a74fd1, Fassung 4) in den Paket-Branch gemergt. Einziger Konflikt war `Cargo.lock`: beide Seiten behalten, alphabetisch eingeordnet (`fancy-regex` 0.17.0 für `tokenizers` und 0.20.2 für `jsonschema`, Verweise in beiden mit Version), danach `cargo metadata --locked` sauber, kein `cargo update`, keine Nebenauflösungen. Delta zu `main` siehe „Änderungen an `Cargo.lock`“ (278/12 Zeilen, 22 Pakete). Im Lock steht `fancy-regex` jetzt doppelt (0.17.0 und 0.20.2); die zweite Fassung kommt nur über die Dev-Abhängigkeit `jsonschema`, `cargo deny check` meldet sie nicht. Nach dem Merge ist `main` um einen Commit weitergelaufen (nur `ui/e2e`); nicht nachgezogen.

### N1, F-J8 (ADR 0292): Client geht, Server endet mit Code 0

- `connection::serve` endet mit `Ending::Closed` oder `Ending::ClientGone`. Ein Schreibfehler der Art `BrokenPipe`, `ConnectionReset` oder `ConnectionAborted` ist ein normales Ende (`ClientGone`), beim Schreiben einer Antwort wie beim Leeren am Ende. Unter Windows liefert ein geschlossenes stdout `ERROR_NO_DATA` (232); die Standardbibliothek meldet das als `BrokenPipe` (mit Gegenprobe belegt, siehe unten).
- `serve_stdio` und `run_bridge` (Programm `ragoxide-mcp`) geben bei `ClientGone` genau eine Zeile auf stderr aus (`ragoxide-mcp: the client closed the connection before all answers were written`) und enden mit `Ok`, also Code 0. `serve_connection` und die Pipe enden bei `ClientGone` ebenfalls mit `Ok`, ohne Zeile.
- Eine zwischenzeitlich eingebaute Behandlung von Lesefehlern und der Windows-Codes 109/232 wurde wieder entfernt: Die Gegenproben `read_error_is_failure` und `no_windows_codes` blieben grün, der Code war also wirkungslos.
- Neue Tests (J25, Schließen beider Richtungen zugleich, je 10 Runden, jede Runde Code 0, genau eine Zeile auf stderr, Ende in unter 1 s):
  - `j25_example_ends_with_code_0_when_the_client_closes_both` (Beispielserver, `initialize`, drei `list_documents`, `ask` mit Fortschritt, Verzögerung 20 ms): 10 von 10, 8 bis 16 ms.
  - `j25_program_ends_with_code_0_when_the_client_closes_both` (Programm ohne App, 200 `tools/list`): 10 von 10, etwa 11 ms bei geringer Last, 150 bis 350 ms bei 100 % CPU.
- J32: Ein Panic in einem Werkzeug wird weiter gefangen; `j32_*` grün, 20 Zeilen auf stderr, keine mit Probe-Zeichenfolge.

### N2, J45 und J46: README und Bericht

README beschreibt den Schalter nach ADR 0279 und 0284 (eigene Datei im Datenordner der App, atomar geschrieben, fehlend heißt aus, nicht in `Settings`, `set_mcp_enabled` in Paket O Stufe 2). In diesem Bericht: Änderungsantrag 1 als erledigt markiert, die Kennung des Stapelüberlaufs auf RUSTSEC-2026-0650 berichtigt, der eigene Kern unter Abweichungen mit ADR 0296, Offene Fragen 1 bis 4 geklärt, J41 in den Messwerten unten.

### N3, J28: `resource_busy`

**Erledigt am 2026-12-20** nach dem Merge von `main` mit `kb-core` Fassung 13 (53ae382): `error_of` bildet `ErrorKind::ResourceBusy` auf `Error::ResourceBusy` ab, `ALL_KINDS` hat 18 Einträge, `j28_every_kind_from_a_component` prüft `resource_busy` bei `search` (Embedder und Index), `list_documents`, `get_document`, `resources/list` und `resources/read` wie jede andere Art. Die Fehlertabelle des README nennt `resource_busy`. Die Bibliothek blieb unverändert. Gegenprobe: `kind_name` liefert für `ResourceBusy` vorübergehend `busy` → `j28_every_kind_from_a_component` rot (`left: "busy"`, `right: "resource_busy"`), Datei danach wiederhergestellt (Prüfsumme gleich). Ursprünglicher Plan (Stand 2026-12-12, Fassung 12 ohne `ResourceBusy`):

1. In `error_of` (`tests/common/mod.rs`) den Zweig für `ErrorKind::ResourceBusy` mit der passenden Variante von `kb_core::Error` ergänzen; der `match` übersetzt sonst nicht mehr, das erzwingt den Schritt.
2. `ResourceBusy` in `ALL_KINDS` aufnehmen (dann 18); `j28_every_kind_from_a_component` prüft `resource_busy` danach wie jede andere Art.
3. In der Fehlertabelle des README eine Zeile `resource_busy` ergänzen.

Die Bibliothek braucht keine Änderung: Der Name der Art kommt generisch über `serde`, die Zuordnungen in `src/tools.rs` haben einen Zweig für alle übrigen Arten.

### N4, J48: Codesuche auch über Kommentare

Die Codesuche aus J48 a erfasst jetzt auch Kommentare und Doku-Kommentare; die betroffenen Stellen sind umformuliert (Doku von `tests/pipe.rs`, README; dieser Bericht nennt die Lint-Namen nicht wörtlich). `tests/source.rs` hält das fest; die gesuchten Wörter entstehen erst zur Laufzeit, damit die Datei sich nicht selbst findet:

- `j48_keyword_only_in_the_module`: das Schlüsselwort als ganzes Wort in keiner `.rs`-Datei außer `src/pipe_security.rs`, Kommentare eingeschlossen.
- `j48_lint_lines_only_at_the_top_of_the_module`: die beiden Lint-Namen in allen Dateien des Pakets nur in den zwei Attributzeilen am Anfang des Moduls; der Workspace setzt die Lint-Stufe auf `deny`.
- `j48_every_block_has_a_safety_comment_and_nothing_else_is_marked`: 13 Blöcke, jeder mit `// SAFETY:` im Kommentar direkt darüber, keine markierten Funktionen oder `impl`, Modul nur unter `cfg(windows)`.

### J56: Regressionstest RUSTSEC-2026-0650

Nutzlast aus Befund B1, gebaut wie in der Meldung (fünf Schichten `$serde_json::private::RawValue`, je 120 verschachtelte Listen). `j56_raw_value_payload_over_stdio` und `j56_raw_value_payload_over_the_program` verlangen eine Fehlerantwort (gemessen `-32700`), danach die vollständige Antwort auf `tools/list` und Code 0. Damit der Test auch bei `cargo test -p kb-mcp` greift, schaltet `kb-mcp` die Features `raw_value` und `preserve_order` von `serde_json` in seinen Dev-Abhängigkeiten ein (im Workspace tun das andere Pakete ohnehin; die Lücke braucht beide). Gegenprobe mit `serde_json` 1.0.154: beide Kindprozesse sterben ohne Antwort, beide Tests rot; dafür wurde die Pinnung in `kb-models/Cargo.toml` vorübergehend gelockert, danach `Cargo.lock` und `kb-models/Cargo.toml` wiederhergestellt (Prüfsummen gleich). Im README dokumentiert.

### J04 (ADR 0293): Fremdlast als Testparameter

`tests/common/load.rs` ist aus den Tests von `kb-ingest` (Paket H) übernommen, ohne deren Warte-Hilfen. Der Test misst die Last anderer Prozesse über die Leistungszähler (`Win32_PerfRawData_PerfOS_Processor`, `_Total`, Leerlauf und Zeitstempel, dazu die Prozessorzeit des Testprozesses, vorher und nachher über PowerShell): Fremdlast = Gesamtlast − eigene Last / Kerne. Bis 50 % gilt die Grenze von 50 ms; darüber prüft er nur die Antworten und schreibt `J04: time check left out, load of other processes <Wert> % > 50 %` mit den Zeiten.

Nachweis mit erzeugter Last (Python-Prozesse, je mit eigener Frist, ohne gemeinsame Sperre, 22 Kerne):

| Last | gemessene Fremdlast | Ergebnis |
|---|---|---|
| keine erzeugte | 6 bis 8 % | Zeitprüfung angewandt, 15,9 und 17,8 ms, grün |
| 8 Lastprozesse (CPU 59–85 %) | 43 % | Zeitprüfung angewandt, 31,5 ms, grün |
| 22 Lastprozesse (CPU 100 %) | 89 % | „time check left out“, bestes von drei Runden 57,9 ms, Antworten geprüft, grün |

Gegenprobe `blocking_call` (`get_document` blockiert 120 ms) bei 6 % Fremdlast: rot mit 130,6 ms.

### Messwerte der Nacharbeit

Lauf `cargo test -p kb-mcp -- --nocapture`, Fremdlast 12 % bis 0 %, 81 bestanden, 0 fehlgeschlagen:

| Kriterium | Messung | Ergebnis | Grenze |
|---|---|---|---|
| J04 | längster Tick-Abstand `ask` / `get_document` / `list_documents` allein | 28 / 3,9 / 8,2 ms | nur Information |
| J04 | alle drei gleichzeitig, bestes von höchstens drei Runden (2.167 Ticks) | 17,8 ms, Fremdlast unter 50 % | 50 ms |
| J41 | Pipe: 50 Verbindungen nacheinander | 102–152 ms; Tasks 1 → 1, Referenzen Answerer 5 → 5, Store 5 → 5 | keine Zunahme |
| J41 | In-Memory: 200 `ask`, 200 abgebrochen, 200 `resources/read`, 50 Verbindungen | 455–473 ms; Tasks 0 → 0, Answerer 3 → 3, Store 3 → 3, Index 2 → 2 | keine Zunahme |
| J25 | Ende der Eingabe bis Ende der Verbindung (In-Memory) / Kindprozess nach stdin | 1,39 ms / 2,8 ms | 1 s |
| J25 | beide Richtungen zu, Beispiel / Programm, je 10 Runden | 10/10 Code 0, 8–16 ms / 10/10 Code 0, 11–350 ms | 1 s |
| J21 | Beenden mit vier Verbindungen | 763 µs | 1 s |
| J22 | Ende von stdin bis Ende der Verbindung zur App / des Programms | 280 µs / 3,8 ms | 1 s |
| J24 | Abbruch je Phase | 187–336 µs | sofort |
| J37 | Ende Beispiel / Programm | 2,1–2,5 ms / 75 µs | 1 s |
| J40 | Spitzen-Arbeitsspeicher nach einer Zeile über 16 MiB | 24.715.264 Bytes | erreichbar |
| J34 | Netzverbindungen der drei Prozesse | tcp=0 udp=0 | 0 |
| J56 | Antwort auf die Nutzlast, Beispiel / Programm | `-32700` / `-32700` | Fehlerantwort |

### Gegenproben der Nacharbeit

Wie oben: eine Stelle ändern, bauen (Beispiele und Programm ausdrücklich mitbauen, `--test` baut sie nicht neu), Tests laufen lassen, Datei wiederherstellen, Prüfsummen vergleichen (alle gleich).

| Gegenprobe | Änderung | Rot wird |
|---|---|---|
| `client_gone_never` | Schreibfehler nie als „Client gegangen“ | `j25_end_of_connection_drops_the_streams`, beide `j25_*_closes_both` |
| `no_line_stdio` | `serve_stdio` ohne Zeile auf stderr | `j25_example_ends_with_code_0_when_the_client_closes_both` |
| `no_line_program` | `run_bridge` ohne Zeile auf stderr | `j25_program_ends_with_code_0_when_the_client_closes_both` |
| `streams_kept` | Ende wartet auf laufende Anfragen | `j25_end_of_connection_drops_the_streams`, `j25_end_of_stdin_while_a_question_runs` |
| `keyword_in_test_comment` | Schlüsselwort in einem Doku-Kommentar von `tests/pipe.rs` | `j48_keyword_only_in_the_module` |
| `lint_name_in_readme` | Lint-Name wörtlich im README | `j48_lint_lines_only_at_the_top_of_the_module` |
| `safety_comment_missing` | ein `// SAFETY:` entfernt | `j48_every_block_has_a_safety_comment_and_nothing_else_is_marked` |
| `blocking_call` | `get_document` blockiert 120 ms | `j04_no_call_blocks_the_executor` (130,6 ms bei 6 % Fremdlast) |
| `serde_json` 1.0.154 | ältere Fassung im Lock | `j56_raw_value_payload_over_stdio`, `j56_raw_value_payload_over_the_program` |
| `read_error_is_failure`, `no_windows_codes` | Lesefehler-Zweig bzw. Codes 109/232 aus | bleiben grün; der Code ist deshalb entfernt |

### Schlusslauf der Nacharbeit

Am 2026-12-12, 14:24 bis 14:53, CPU-Last laut `Win32_Processor.LoadPercentage` 7 bis 13 %, freier Platz auf C: 51 bis 100 GB, Build-Verzeichnis vorher geleert:

| Prüfung | Ergebnis |
|---|---|
| `cargo fmt --all --check` | sauber |
| `cargo clippy --workspace --all-targets --all-features -- -D warnings` | sauber, 0 Warnungen |
| `cargo test --workspace --no-fail-fast` | 813 bestanden, 0 fehlgeschlagen, 3 ignoriert (nicht `kb-mcp`), 100 Testziele; `kb-mcp` 81 bestanden |
| `RUSTDOCFLAGS=-D warnings cargo doc -p kb-mcp --no-deps` | sauber |
| `cargo build --locked` | sauber |
| `cargo deny check` | `advisories ok, bans ok, licenses ok, sources ok`; mit `serde_json` 1.0.157 keine Meldung mehr. 87 Hinweise `duplicate` (keine Fehler), `fancy-regex` nicht darunter |

Nach jedem Lauf: kein Prozess `mock_server` oder `ragoxide-mcp` und keine Pipe des Pakets offen.

## Nacharbeit nach Prüfung 2 (macOS, ADR 0298 und 0299)

Stand 2026-12-20, nach dem Merge von `main` (4ab807f, ohne Konflikte). MacBook (Apple Silicon, 12 Kerne), Test-Profil, `CARGO_BUILD_JOBS=6`, parallel lief der Bau eines anderen Agenten (Fremdlast laut Test 11–24 %).

### macOS

- Produktcode: nur `src/bridge.rs`, der Import `FutureExt` und die Konstante `APP_LINE_LIMIT` stehen unter `cfg(windows)`, weil nur das Öffnen der Pipe sie braucht (sonst Warnungen unter unix). Verhalten unverändert.
- Testpfade: `FOLDER` bleibt in Windows-Form, `folder()` in `tests/common/mod.rs` bildet ihn über `kb_core::mock::fixtures::fixture_path` ab (ADR 0298). Fehlermeldungen mit `{FOLDER}` bleiben Text.
- Nur unter Windows (Kanal, unter unix keine Umsetzung, Phase 3): `tests/pipe.rs` (13 Tests), `j33_both_versions_over_the_program` und `j37_end_to_end_over_the_program_and_the_channel` mit J34. `j25_program_…` und `j56_…_over_the_program` laufen jetzt überall, weil das Programm ohne Kanal selbst antwortet.
- J40: Die Spitze des Arbeitsspeichers liest der Test unter macOS aus `/usr/bin/time -l` (Beispiel als Kind von `time`), unter Windows unverändert über PowerShell. Gemessen: 24.690.688 Bytes.
- J04: `tests/common/load.rs` misst die Fremdlast unter macOS mit einem Thread, der `top -l 2 -n 0 -s 1` wiederholt (Last je Sekunde), abzüglich der Prozessorzeit des Testprozesses aus `ps -o time=`. Unter Windows unverändert. Auf anderen Plattformen wird nicht gemessen, die Grenze gilt.

### J04, eine Messung (ADR 0299, K1 des Prüfberichts)

Die Runden sind aufgegeben. Messwerte auf dem Mac:

| Lauf | Fremdlast | längster Abstand, alle drei gleichzeitig | Ergebnis |
|---|---|---|---|
| 10 Läufe nacheinander | 11–15 % | 9,4–19,5 ms | 10/10 grün |
| 12 Prozesse `yes` | 97 % | 29,1 ms | Zeitprüfung entfallen mit Vermerk, grün |
| Gegenprobe `blocking_call` (120 ms in `get_document`) | 14 % | 128–144 ms | 3/3 rot |

Eine Messung ohne Fremdlast war nicht möglich (paralleler Bau eines anderen Agenten).

### Schlusslauf

| Prüfung | Ergebnis |
|---|---|
| `cargo fmt --all --check` | sauber |
| `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings` | sauber |
| `cargo clippy -p kb-mcp --all-targets --all-features --locked --target x86_64-pc-windows-msvc -- -D warnings` | sauber |
| `cargo build --locked` | sauber, 3 min 23 s |
| `cargo test -p kb-mcp --locked` | 66 bestanden, 0 fehlgeschlagen (die übrigen 15 nur unter Windows) |
| `cargo test --workspace --locked --no-fail-fast` | 842 bestanden, 0 fehlgeschlagen, 3 ignoriert, 108 Testziele; keine der bekannten Wackler trat auf |

Nicht ausgeführt: die Tests unter Windows auf einem eigenen Rechner (kein Windows-Rechner in dieser Sitzung). Korrektur (Prüfung 3, K6): Die CI lief, der Push hatte sie angestoßen, und war rot, siehe „Nacharbeit nach Prüfung 3“.

## Nacharbeit nach Prüfung 3

Stand 2026-12-20, nach dem dritten Durchgang in `docs/pruefung/kb-mcp.md` (FAIL wegen B1).

### CI-Läufe vor der Nacharbeit (K6)

Die Aussage „CI nicht angestoßen“ war falsch. Jeder Push des Branches stößt die CI auf `windows-latest` an, beide Läufe waren rot:

| Lauf | Commit | Ergebnis |
|---|---|---|
| 50466559076 (2026-12-19) | fc3e70a | rot |
| 50617979397 (2026-12-20) | 6b33c27 | rot |

Ursache in beiden: `j21_rights_of_the_pipe` und `j21_four_connections_share_the_queue_and_close_on_shutdown` in `tests/pipe.rs`. Der Runner läuft als eingebautes Administratorkonto (RID 500). Die DACL der Pipe ist richtig, `D:P(A;;FA;;;SY)(A;;FA;;;LA)`, aber SDDL schreibt für dieses Konto den Alias `LA` statt der SID, und der Test kannte den Alias nicht. Weil `cargo test --workspace` ohne `--no-fail-fast` läuft, brach die CI danach ab: 42 Tests von `kb-mcp`, die übrigen Pakete und `cargo deny` liefen nicht.

### B1: Rechte über die SIDs statt über SDDL-Text

Nur der Test ist geändert, der Server nicht. `dacl()` in `tests/pipe.rs` liest den Sicherheitsdeskriptor der Pipe weiter in PowerShell über .NET, baut daraus aber einen `RawSecurityDescriptor` aus der Binärform und gibt je Eintrag Typ, Vererbung und `SecurityIdentifier.Value` aus. So kommt jede SID als `S-1-…`, unabhängig davon, ob SDDL dafür einen Alias kennt (`LA`, `LG`, `BA`, `SY` usw.). Die Tabelle der Aliase (`sid_of`) ist entfallen. `assert_rights` prüft wie bisher: DACL geschützt, genau zwei erlaubende, nicht vererbte Einträge, SIDs genau eigener Benutzer und System, keine bekannte fremde Gruppe. Die SDDL-Form steht nur noch in den Meldungen.

### Offen

- **J04 in der CI ohne Werte:** Die CI ruft `cargo test --workspace` ohne `--nocapture` auf, Fremdlast und Zeit von J04 sind dort nicht sichtbar. Empfehlung des Prüfers: J04 in der CI mit sichtbarer Ausgabe. Nicht umgesetzt, `.github/workflows/ci.yml` gehört zu Paket O; Entscheidung beim Inhaber (ADR 0299 „vorgeschlagen“).
- **K4:** Rückverweis von ADR 0293 auf 0299 erst, wenn 0299 angenommen ist.

## B9: Kanal unter macOS (F-J1-mac, F-J15-mac, F-J17-mac)

Stand 2026-12-22, Branch `mac-mcp` (von `main` 6917fb7), Bau-Nacharbeit B9 aus `docs/mac-release-plan.md`. Ort nach ADR 0305 (Frage M3, Option 1, Status „vorgeschlagen“; gilt für diesen Bau). MacBook Pro M6, Test-Profil; parallel liefen Bauten anderer Agenten.

### Umfang

- `src/socket.rs` (nur unix): `serve_socket`/`serve_socket_at`, `socket_path`/`socket_path_in`, `APP_IDENTIFIER`, `MAX_SOCKET_PATH_BYTES`. Ablauf beim Öffnen: Länge prüfen (vor jedem Zugriff auf das Dateisystem), Ordner `mcp` mit genau `0700` anlegen oder einen vorhandenen prüfen (echter Ordner, eigener Benutzer, genau `0700`, sonst `PermissionDenied` ohne Änderung), erste Instanz (antwortender Server `AddrInUse`, verwaiste Datei ersetzt, anderes als ein Socket `AlreadyExists`), `bind`, dann `0600`. Jede angenommene Verbindung: UID über `peer_cred`, fremde ohne ein Byte geschlossen. Ende: Socket-Datei entfernt (nur wenn Gerät und Inode noch passen, auch wenn das Future fallen gelassen wird), Verbindungen in höchstens 0,9 s zu, wie die Pipe.
- `src/socket_security.rs` (nur unix, öffentlich): `current_uid` (über `UnixStream::pair` und `peer_cred`, Fehler statt Panic ohne Laufzeit), `check_peer_owner(stream, expected_uid)`.
- `src/bridge.rs`: `BridgeOptions` hat unter Windows `pipe_name`/`expected_owner` und unter unix `socket_path`/`expected_uid`; `open_link` verbindet unter unix mit dem Socket und prüft die UID des Servers vor dem ersten Byte. Der gemeinsame Teil (Zeilenleser und Schreiber) steht in `Link::new`; der Windows-Zweig ruft ihn mit denselben Werten auf wie vorher.
- `src/lib.rs`: `pipe_name`/`pipe_name_for` nur unter Windows.
- `src/bin/ragoxide-mcp.rs`: baut die Laufzeit vor `BridgeOptions::for_current_user` (unter unix braucht das Lesen der eigenen UID die Laufzeit). Unter Windows bleibt das Verhalten gleich, nur die Reihenfolge der beiden Fehlermeldungen beim Start ist getauscht.
- `Cargo.toml`: `tokio` mit Feature `net` zusätzlich unter `cfg(unix)`; keine neue Abhängigkeit, `Cargo.lock` unverändert.

### Entscheidungen

1. **Eigene UID ohne `libc`:** Die Standardbibliothek hat kein `getuid`, und `peer_cred` von `std` ist nicht stabil. `current_uid` liest die UID deshalb über ein verbundenes Paar von `tokio::net::UnixStream` (das Gegenüber ist der eigene Prozess). So bleibt es bei der einen sicheren Schnittstelle aus F-J17-mac und ohne neue Abhängigkeit (`rustix` wäre die Alternative gewesen). Preis: Die Funktion braucht eine laufende `tokio`-Laufzeit; ohne meldet sie einen Fehler.
2. **Länge 103 Byte:** Das Feld `sun_path` hat auf macOS 104 Byte samt Nullbyte; `std` lehnt ab 104 Byte Pfad ab. Die Grenze steht als `MAX_SOCKET_PATH_BYTES` (unter anderen unix 107). Mit `/Users/<Name>/Library/Application Support/dev.kerker.ragoxide/mcp/mcp.sock` (68 Byte ohne Namen) reicht das für Benutzernamen bis 35 Byte, nicht 40 wie in M3 geschätzt. Den Dateinamen `mcp.sock` aus ADR 0305 habe ich nicht gekürzt.
3. **Vorhandener Ordner mit falschen Rechten wird nicht korrigiert**, sondern abgelehnt (F-J17-mac „benutzt … nicht“). Ein neu angelegter Ordner bekommt `0700` ausdrücklich, damit eine ungewöhnliche umask nichts ändert.
4. **Rechte des Sockets erst nach `bind`:** Ohne `umask` (bräuchte `libc`) entsteht der Socket mit den Rechten der umask und bekommt sofort danach `0600`. In der Lücke schützt der Ordner mit `0700`.
5. **Verwaiste Datei:** Nur ein Socket, an dem das Verbinden mit `ConnectionRefused` scheitert, wird entfernt. Grenze: Zwei Instanzen, die im selben Augenblick starten, können beide die verwaiste Datei sehen; die zweite scheitert dann am `bind` mit `AddrInUse` oder ersetzt die Datei der ersten. Die App ist Einzelinstanz (B13), deshalb nicht weiter abgesichert.
6. **Ort für das Programm:** `socket_path` nutzt `std::env::home_dir` (zuerst `HOME`) und den Bezeichner der App; ein Test vergleicht `APP_IDENTIFIER` mit `app/tauri.conf.json`. Eine App mit anderem Datenordner kann `serve_socket_at` nutzen, das Programm findet sie dann aber nicht.
7. **Fremde UID an der Kanal-Funktion:** Ohne zweites Konto lässt sie sich nur simulieren. Die Schleife des Kanals (`serve_with`) nimmt die erwartete UID als Parameter; ein Unit-Test in `src/socket.rs` startet sie mit `0` und einer erfundenen UID und zeigt: keine Verbindung wird bedient, kein Byte gelesen, der Client bekommt nichts. Die öffentliche Funktion nutzt immer die eigene UID.

### Tests

Neu unter unix: `tests/socket.rs` (17 Tests, Gegenstück zu `tests/pipe.rs`: Rechte, vier Verbindungen mit gemeinsamer Schlange und Ende in 1 s, antwortender Server, verwaiste Datei, Ordner `0755`/`0750`/`0701`/`1700` und Link, Pfad mit 103 und 104 Byte, UID-Prüfung mit `0` und erfundener UID, fremder Server, Pfad des Benutzers, `current_uid` ohne Laufzeit, J22/J23/J41 über den Socket), der Unit-Test `socket::tests::j21_mac_channel_refuses_a_process_of_another_user` und in `tests/stdio.rs` `j37_end_to_end_over_the_program_and_the_socket` (echtes Programm, `rmcp`, J34-mac mit `lsof`) und `j33_both_versions_over_the_program_and_the_socket`. Das Programm bekommt dort einen eigenen `HOME` unter `/tmp` (unter `/var/folders/…` wäre der Pfad über 103 Byte). Die Windows-Tests sind unverändert.

Gemessen: Ende mit vier Verbindungen und laufender Frage 1 bis 3 ms; Rechte laut Test `uid 501, folder 0700, socket 0600`. J34-mac (`lsof -nP -i -a -p <pid>` für Programm, Beispielserver und Testprozess mit dem Kanal): je `net=0`, `lsof` gibt nichts aus. Kontrolle, dass `lsof` Verbindungen sieht: ein Python-Prozess mit TCP-Listener auf 127.0.0.1 erscheint mit einer Zeile `TCP 127.0.0.1:<port> (LISTEN)`.

### Gegenproben

Je eine Änderung in `src/socket.rs` bzw. `src/socket_security.rs`, `cargo test -p kb-mcp --locked --no-fail-fast --lib --test socket`, danach zurückgenommen (Dateien gegen eine Sicherung verglichen):

| Nr. | Änderung | Rot |
|---|---|---|
| G1 | Socket `0666` statt `0600` | `j21_mac_rights_of_folder_and_socket`, `…_four_connections_…`, `…_orphaned_socket_file_is_replaced` |
| G2 | `check_peer_owner` besteht immer | Unit-Test `j21_mac_channel_refuses_a_process_of_another_user`, `j21_mac_owner_check`, `j21_mac_bridge_refuses_a_server_of_another_user` |
| G3 | Rechte des vorhandenen Ordners nicht geprüft | `j21_mac_folder_with_other_rights_is_refused` |
| G4 | Grenze 104 statt 103 Byte | `j21_mac_path_length` (bei 104 Byte scheitert erst `bind` mit der Meldung von `std` ohne Länge) |
| G5 | verwaiste Datei nicht ersetzt | `j21_mac_orphaned_socket_file_is_replaced` |
| G6 | Socket-Datei beim Ende nicht entfernt | `…_rights_of_folder_and_socket`, `…_four_connections_…`, `…_orphaned_…` |
| G7 | `metadata` statt `symlink_metadata` (Link als Ordner) | `j21_mac_folder_with_other_rights_is_refused` |
| G8 | neuer Ordner mit `0755` | 8 Tests in `tests/socket.rs` und der Unit-Test (der Kanal öffnet nicht mehr) |
| G9 | Längenprüfung entfernt | `j21_mac_path_length` |
| G10 | antwortender Server wird ersetzt statt `AddrInUse` | `j21_mac_answering_server_is_a_clear_error` |

Zwei Tests hingen bei den Gegenproben, statt rot zu werden (G3, G7: der Kanal öffnete und lief ohne Token weiter; G8: Verbindungsschleife des Unit-Tests ohne Frist). Beide haben jetzt eine Frist von 5 s (`refused` in `tests/socket.rs`, Schleife im Unit-Test), die Gegenproben liefen danach erneut rot durch.

### Schlusslauf

| Prüfung | Ergebnis |
|---|---|
| `cargo fmt --all --check` | sauber |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | sauber |
| `cargo clippy -p kb-mcp --all-targets --all-features --locked --target x86_64-pc-windows-msvc -- -D warnings` | sauber (Windows-Zweig übersetzt, nicht ausgeführt) |
| `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked` | sauber |
| `cargo test -p kb-mcp --locked` | 86 bestanden, 0 fehlgeschlagen (vorher 66; neu 17 in `tests/socket.rs`, 2 in `tests/stdio.rs`, 1 Unit-Test) |
| `cargo test --workspace --locked --no-fail-fast` | 971 bestanden, 0 fehlgeschlagen, 4 ignoriert, 120 Testziele, zweimal; keiner der bekannten Wackler trat auf |

Nicht ausgeführt: die Tests unter Windows auf einem eigenen Rechner; dafür läuft die CI auf `windows-latest`.

### Kriterien

- **F-J1-mac, F-J15-mac, F-J17-mac:** umgesetzt wie oben; Abweichung nur bei der geschätzten Länge des Benutzernamens (35 statt rund 40 Byte).
- **J21-mac:** alle Teile mit Test, bis auf die Probe mit einem zweiten Benutzerkonto (kein Konto vorhanden; ersetzt durch die simulierte fremde UID an beiden Seiten). `ls -la` macht der Prüfer.
- **J34-mac:** Laufzeitprobe im Test, Codesuche unverändert (`rg -n "TcpListener|TcpStream|UdpSocket|std::net|tokio::net::(Tcp|Udp)|reqwest|hyper|axum" kb-mcp/src` ohne Treffer).
- **J44-mac:** offen. Die CI auf `main` läuft noch nur auf `windows-latest` (B1 nicht gemergt); die Kanaltests nach J21-mac laufen dort erst mit dem Mac-Job.
- **J45-mac:** README beschreibt Socket, Ort, Rechte, UID-Prüfung, Längengrenze und den Pfad im Bundle.
- **J48-mac:** `rg -n "\bunsafe\b" kb-mcp -g "*.rs"` trifft nur `src/pipe_security.rs`, das unter macOS nicht übersetzt wird; `tests/source.rs` grün.
- **J04-mac:** nicht Teil von B9 (B17).

## Messung B17 auf dem M6 (2026-12-26)

J04-mac gemessen, Protokoll: `docs/pruefung/messung-b17-m6.md`. Test-Profil, Fremdlast 19 %, längster Abstand der Ticks 19,0 ms (Grenze 50 ms), alle drei Antworten in 133,9 ms.
