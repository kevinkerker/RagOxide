# Bericht Paket J – kb-mcp

Stand: 2026-12-12. Grundlage: `docs/abnahme-kb-mcp.md` Fassung 2 (J01 bis J51, F-J1 bis F-J17, ADR 0206 bis ADR 0216), Vertrag `kb-core` Fassung 12 auf `main` (3d06d93). Kein Commit, kein Push.

## Umfang

Gebaut, alles unter `kb-mcp/`:

- **Bibliothek** `kb_mcp`: `McpServer` über einer `KnowledgeBase` mit `serve_connection`, `serve_stdio` und unter Windows `serve_pipe`/`serve_pipe_named` (Kanal der App); `run_bridge` mit `BridgeOptions` (Ablauf des Programms); `pipe_name`/`pipe_name_for`; Werkzeugliste und Vorlage (`tools`, `resource_template`).
  - `src/protocol.rs`: Zeilen, Fassungen 2025-11-25 und 2026-07-28, Fehlercodes, lokale Antworten (`initialize`, `server/discover`, `ping`, `tools/list`, `resources/templates/list`).
  - `src/connection.rs`: eine Verbindung: Zeilen bis 16 MiB, Dispatch, Grenzen je Verbindung, Abbruch, Verbindungsende, Serialisierung großer Ergebnisse auf dem Blocking-Pool.
  - `src/tools.rs`, `src/render.rs`, `src/catalog.rs`: die vier Werkzeuge, Ressourcen, Markdown der Dokumente, Fundstellen, Adressen, Cursor, Schemata.
  - `src/pipe.rs`: Kanal (Named Pipe), `src/pipe_security.rs`: Rechte und Besitzerprüfung (einziges Modul mit `unsafe`), `src/bridge.rs`: Ablauf von `ragoxide-mcp`, `src/diag.rs`: Diagnose auf stderr.
- **Programm** `src/bin/ragoxide-mcp.rs` (Konsolenprogramm, `run_bridge` auf stdio, Panic-Hook nur nach stderr).
- **Beispiel** `examples/mock_server.rs` (Mock-Wissensbasis mit `kb-core/testdata`, Testvariablen `RAGOXIDE_MCP_EXAMPLE_DELAY_MS` und `RAGOXIDE_MCP_EXAMPLE_PANIC`).
- **Tests** in `tests/` (Testmittel in `tests/common/mod.rs`, erwartete Werkzeugliste in `tests/data/tools.json`).
- **README.md** (deutsch, mit Zuordnung Kriterium → Test) und dieser Bericht.

Außerhalb von `kb-mcp/` geändert: nur `Cargo.lock` (neue Abhängigkeiten von `kb-mcp`). `kb-core` und das Wurzel-`Cargo.toml` sind unverändert (`git diff -- kb-core Cargo.toml` leer).

## Tests und Ergebnisse

Schlusslauf am 2026-12-12, 10:36 bis 10:45, Fremdlast laut `Win32_Processor.LoadPercentage` 10 bis 79 %, freier Platz auf C: 40 GB:

| Prüfung | Ergebnis |
|---|---|
| `cargo fmt --all --check` | sauber |
| `cargo clippy --workspace --all-targets --all-features -- -D warnings` | sauber |
| `cargo test --workspace --no-fail-fast` | 607 bestanden, 0 fehlgeschlagen, 3 ignoriert (die ignorierten gehören nicht zu `kb-mcp`) |
| `cargo test -p kb-mcp`, zehnmal nacheinander | 10 von 10 grün, je 74 Tests |
| `RUSTDOCFLAGS=-D warnings cargo doc -p kb-mcp --no-deps` | sauber |
| `cargo build --locked` | sauber |
| `cargo deny check` | siehe unten: `advisories` mit den bekannten Meldungen zu `serde`/`serde_json`, sonst ok |

Tests von `kb-mcp` (74): Einheitentests in `src` 5, `tests/ask.rs` 10, `tests/documents.rs` 7, `tests/errors.rs` 3, `tests/load.rs` 1, `tests/pipe.rs` 13 (nur Windows), `tests/queue.rs` 12, `tests/resources.rs` 6, `tests/search.rs` 4, `tests/server.rs` 5, `tests/stdio.rs` 8. Die Zuordnung Kriterium → Test steht im README.

## Abhängigkeiten

| Abhängigkeit | Version | Art | Zweck | Lizenz |
|---|---|---|---|---|
| `kb-core` | Workspace | normal | Vertrag, Fassade | Workspace |
| `tokio` | `=1.54.1` | normal (`io-util`, `io-std`, `macros`, `rt`, `time`; Windows: `net`); dev: `process`, `rt-multi-thread`, `test-util` | Ein- und Ausgabe, Zeit, Named Pipe | MIT |
| `futures` | Workspace, 0.3.34 | normal | Ströme, `FuturesUnordered`, `Abortable` | MIT OR Apache-2.0 |
| `serde_json` | Workspace, 1.0.154 | normal | JSON-RPC | MIT OR Apache-2.0 |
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

285 Zeilen hinzu, 12 entfernt (`git diff --numstat Cargo.lock`). 23 neue Pakete, alle nur über die Dev-Abhängigkeiten `rmcp` und `jsonschema`: `borrow-or-share` 0.2.4, `data-encoding` 2.11.1, `email_address` 0.2.10, `fancy-regex` 0.20.2, `fluent-uri` 0.4.1, `fraction` 0.17.0, `jiff`/`jiff-core`/`jiff-static` 1.1.1, `jsonschema`/`jsonschema-regex`/`jsonschema-value`/`referencing` 0.63.2, `micromap` 0.3.0, `num` 0.4.3, `num-cmp` 0.1.0, `num-iter` 0.1.46, `outref` 0.5.2, `process-wrap` 10.0.2, `rmcp` 3.12.0, `unicode-general-category` 1.1.0, `uuid-simd` 0.8.0, `vsimd` 0.8.0. Drei bestehende Pakete sind gestiegen, weil `jsonschema` 0.63.2 `regex >= 1.13.2` verlangt: `regex` 1.13.1 → 1.13.2, `regex-automata` 0.4.18 → 0.4.19, `regex-syntax` 0.8.11 → 0.8.12 (alle vom 2026-11-18, MIT OR Apache-2.0, nur Patch-Stufe). Die übrigen entfernten Zeilen sind Abhängigkeitslisten bestehender Einträge (`kb-mcp` selbst, `jiff` 0.2.45/`jiff-static` 0.2.45 wegen der zweiten `jiff`-Linie, `getrandom` mit `js-sys`/`wasm-bindgen` nur für wasm-Ziele).

### `cargo deny check`

`cargo deny check` (Lauf vom 2026-12-12): `advisories FAILED, bans ok, licenses ok, sources ok`. Die Fehler unter `advisories` sind genau die bekannten des Workspace: RUSTSEC-2026-0649, RUSTSEC-2026-0650 und RUSTSEC-2026-0659 (`serde_json`) sowie die zurückgezogenen Fassungen von `serde`, `serde_derive` und `serde_core`. Auf `main` ergibt `cargo deny check` dieselben Meldungen; `kb-mcp` bringt keine neue. RUSTSEC-2026-0628 ist befristet ausgenommen (ADR 0255) und erscheint nicht. Zu RUSTSEC-2026-0659 siehe Offene Fragen. Die Warnungen `duplicate` (80 im Arbeitsbaum) sind Hinweise, keine Fehler; jede davon meldet `cargo deny check bans` auch auf dem heutigen `main` (6cc6a95, dort 87), `kb-mcp` bringt also keine neue doppelte Linie.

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

Das Modul ist nur unter `cfg(windows)` eingebunden (`lib.rs`), beginnt mit `#![allow(unsafe_code)]` und `#![deny(clippy::undocumented_unsafe_blocks)]`, hat kein `unsafe fn` und kein `unsafe impl`. Die 13 Blöcke:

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

1. **`rmcp` nur als Client (J03).** J03 verlangt `rmcp` mit den Features `server` und `transport-io`. Der Server ist stattdessen eine eigene schmale Schicht über `serde_json`; `rmcp` steht nur unter `[dev-dependencies]` als Client. Gründe aus dem Quelltext von `rmcp` 3.12.0:
   1. Eine Nachricht vor `initialize`, die keine Anfrage ist, beendet die Verbindung (`ServerInitializeError::ExpectedInitializeRequest`); F-J12 und J28 verlangen, dass die Verbindung bleibt.
   2. Doppelte Kennungen überschreiben still den Eintrag (`local_ct_pool.insert`); F-J12 verlangt `-32600` und eine unberührte laufende Anfrage.
   3. Nach dem Ende der Eingabe wartet `rmcp` bis zu 5 s auf Antworten der Handler, bevor es sie abbricht; J25 verlangt Ende und freie Schlange in 1 s.
   4. Ein Panic in einem Handler beendet dessen Task, die Anfrage bleibt ohne Antwort; J32 verlangt eine Antwort oder ein sauberes Ende.
   5. Das Programm muss ohne App dieselben Antworten auf `initialize`, `server/discover` und `tools/list` geben wie der Server (F-J15); das braucht einen gemeinsamen Kern ohne Laufzeit von `rmcp`.
   Folge: kein `server`/`transport-io`, aber auch kein HTTP-Stack und keine zusätzliche Laufzeitabhängigkeit; die Werkzeugliste ist ein fester, im Test gegen `tests/data/tools.json` und per `jsonschema` geprüfter Katalog. Die Verträglichkeit mit einem echten MCP-Client prüft J37 mit `rmcp` in beiden Lebenszyklen.
2. **Programm im Test über `USERNAME`.** Die Tests von J22/J33/J37 mit dem echten Programm setzen im Kindprozess `USERNAME` auf einen Testnamen. Der Name der Pipe entsteht nach F-J1 ohnehin aus dem Benutzernamen; die Besitzerprüfung nutzt die SID aus dem Token, nicht die Variable. So findet das Programm die Pipe des Tests und nie den Kanal einer echten App. Das Programm liest keine eigene Testvariable.

## Auslegungen

1. **J04, Messung in Runden.** Der Test misst zuerst jede der drei Anfragen allein und dann bis zu dreimal alle drei gleichzeitig; er besteht, wenn in mindestens einer gleichzeitigen Runde der längste Tick-Abstand höchstens 50 ms ist, und gibt jede Runde aus. Begründung: Unter voller Fremdlast (bis 100 % CPU durch parallele Bauten) verdrängt Windows den einzigen Thread der Serverlaufzeit für Zeitscheiben von 15 bis 60 ms, auch wenn der Server nichts blockiert; ein einzelner Lauf misst dann den Rechner, nicht den Executor. Drei Runden trennen beides, ohne die Grenze zu lockern: Ein echter blockierender Aufruf (Gegenprobe 20, `blocking_call`) überschreitet die 50 ms in jeder Runde.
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
14. **J25, Ende mit fehlgeschlagenem Schreiben.** `serve_connection` endet laut Rustdoc mit einem Fehler, wenn ein Schreiben fehlschlägt. Schließt ein Client beide Richtungen, während der Server noch Fortschrittsmeldungen für ihn hat, ist das Ende deshalb `Ok` oder `BrokenPipe`, je nachdem, was zuerst bemerkt wird. `j25_end_of_connection_drops_the_streams` nimmt beides an (Hilfsfunktion `gone`); vorher schlug er unter Last gelegentlich fehl.

## Änderungsanträge

1. **F-J14 (1) Schalter für MCP in `Settings`.** Vorschlag: `Settings::mcp_enabled: bool`, Standard `false`, dazu `SettingsUpdate::mcp_enabled: Option<bool>`. Begründung: Die App speichert ihre Einstellungen über den `Store` der Wissensbasis mit Migrationen; ein eigener Speicher der App nur für diesen Schalter wäre ein zweiter Ort für Einstellungen. Die Bibliothek liest den Schalter nicht (sie hat keinen Weg, sich selbst einzuschalten, J35); die App entscheidet damit, ob sie `serve_pipe` aufruft.
2. **F-J14 (3) Rustdoc von `KnowledgeBase`.** Ein Satz an `KnowledgeBase::ask`: „MCP-Fragen (Paket J) laufen ohne Chat und in der Stufe aus dem Parameter `level` des Werkzeugs, Standard `Fast`; `Settings::answer_level` gilt für sie nicht (ADR 0208).“
3. **Neu: Seitenweises Lesen der Bibliothek.** `KnowledgeBase::documents()` liefert immer alle Einträge; `list_documents` und `resources/list` brauchen je Aufruf nur eine Seite. Bei 100.000 Einträgen kopiert der `Store` jedes Mal die ganze Liste (in J04 der größte Posten von `list_documents`). Vorschlag: `KnowledgeBase::documents_page(offset, limit) -> Result<(usize, Vec<DocumentRecord>)>` in der Reihenfolge von `documents()`, für `resources/list` zusätzlich gefiltert auf `indexed`. Kein Kriterium hängt davon ab.

## Was die App in Phase 2 einbinden muss

- `McpServer::new(kb.clone()).serve_pipe(token)` auf der `tokio`-Laufzeit von Tauri starten, nur wenn MCP eingeschaltet ist; beim Ausschalten und Beenden das Token auslösen (Verbindungen sind dann in höchstens 1 s zu).
- Fehler `AddrInUse` beim Start anzeigen (Kanal belegt, etwa zweite Instanz oder fremdes Programm).
- Schalter in den Einstellungen, standardmäßig aus, mit Datenschutzhinweis (ADR 0212; Speicherort nach Änderungsantrag 1).
- Paket O: `ragoxide-mcp.exe` in Installer und Signierweg (ADR 0248); Programm und App aus demselben Installer.

## Offene Fragen

1. **J04 unter Volllast.** Die Messung beruht auf Wanduhr-Ticks; bei 100 % Fremdlast scheitert sie trotz drei Runden gelegentlich (siehe Messwerte). Soll J04 in CI und in der Prüfung auf einem ruhigen Rechner laufen, oder soll der Test bei hoher Systemlast als NICHT TESTBAR enden statt rot?
2. **Ort des MCP-Schalters.** `Settings` der Wissensbasis (Änderungsantrag 1) oder eigener Speicher der App? Davon hängt ab, ob `kb-core` eine Migration bekommt.
3. **Release-Profil.** J04 verlangt das Test-Profil; ob im Release-Profil eine strengere Grenze gelten soll, ist nicht festgelegt.
4. **RUSTSEC-2026-0659 (`serde_json`, Stapelüberlauf beim Parsen nicht vertrauenswürdiger Eingaben).** `kb-mcp` liest JSON von einem Client. J40 mit 10.000 Ebenen besteht (Rekursionsgrenze von `serde_json` greift); die Meldung betrifft den ganzen Workspace und steht auf `main` genauso. Eine Entscheidung zur Aktualisierung von `serde_json` steht aus.

## Nicht geprüft

- **J38, J39 (Phase 2):** MCP Inspector und ein echter MCP-Client (LM Studio, Jan) gegen die echte App; damit ist die Abnahme der Pakettabelle („Tools laufen mit dem MCP Inspector und in einem MCP-Client“) in Phase 1 nur zur Hälfte erfüllt (ADR 0213). Einziger Nachweis mit einem MCP-Client ist J37 mit `rmcp`.
- **Echte App, echte Modelle:** In Phase 1 nur Mocks; Dauern je Stufe und das Verhalten beim Modellwechsel sind nicht gemessen.
- **Zweites Benutzerkonto:** Ein zweites Konto stand nicht zur Verfügung; dass ein fremder Benutzer nicht verbinden kann und das Programm dessen Server ablehnt, ist nur über die DACL und die Besitzerprüfung mit fremder SID belegt.
- **macOS und Linux:** nicht gebaut und nicht getestet; dort gibt es keinen Kanal.
- **CI auf `windows-latest`:** nicht ausgeführt (kein Push); alle Prüfungen liefen lokal.
- **Release-Profil:** J04 nur im Test-Profil gemessen, wie J04 verlangt.
