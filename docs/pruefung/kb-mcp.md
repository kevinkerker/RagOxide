# Prüfbericht Paket J (MCP-Server)

## Erster Durchgang (2026-12-12)

- Datum: 2026-12-12
- Commit/Bereich: Worktree `paket-j-kb-mcp` (Branch `paket-j-kb-mcp`) auf Basis `main` 3d06d93. Nichts ist committet. Geprüft wurden `git diff 3d06d93`, alle ungetrackten Dateien unter `kb-mcp/` und `Cargo.lock`. Die Dateien liegen im Worktree mit CRLF vor, geprüft habe ich die LF-Form, die beim Commit über `.gitattributes` entsteht.
- Spezifikation: `docs/abnahme-kb-mcp.md`, Fassung 2 (J01–J51, F-J1–F-J17, ADR 0206–0216). Dazu die Nachträge auf `main` bis da378fc: ADR 0279 (MCP-Schalter in eigener Datei der App), ADR 0284 (`set_mcp_enabled` in Phase 2), ADR 0288 und die Vermerke zu J28 und F-J14 (`resource_busy` wird wie jede andere Art geprüft).
- Prüfort: eigene Kopie im Scratchpad (Basis-Archiv plus J-Overlay), eigenes Target. Für die Merge-Probe und die Gegenproben eine zweite Kopie: `main` da378fc plus J-`kb-mcp`. Beide Kopien sind gelöscht, siehe „Nicht geprüft“.
- Gesamtergebnis: **FAIL**, formal aus zwei Gründen:
  - **J03:** `rmcp` ist nicht als Server eingebunden, der Bau hat einen eigenen JSON-RPC-Kern geschrieben. Die Abweichung ist begründet und am Quelltext von rmcp belegt.
  - **J46:** Im BERICHT fehlen die Messwerte zu J41.
  - In der Sache erfüllt das Paket alle übrigen Phase-1-Kriterien. Wird die Abweichung zu J03 per ADR angenommen und werden die Nacharbeiten N1 bis N4 erledigt, erwarte ich im nächsten Durchgang PASS.

### Kriterien

Testbefehl für alle Testnachweise: `cargo test -p kb-mcp`. Er lief zehnmal hintereinander mit je `74 passed; 0 failed` (Last 2–79 %, je 17–21 s). Die genannten Tests waren in allen zehn Läufen grün. „Gegenprobe Mxx“ verweist auf die Tabelle „Gegenproben“. Dort ist belegt, dass der Test rot wird, wenn man die zugehörige Zeile bricht.

| ID | Kriterium | Ergebnis | Nachweis |
|---|---|---|---|
| J01 | Nur `kb-mcp/` und `Cargo.lock` geändert, Lock-Änderungen nur durch neue Abhängigkeiten | PASS | `git status --short` zeigt nur `Cargo.lock`, `kb-mcp/Cargo.toml`, `kb-mcp/src/lib.rs` und ungetrackte Dateien unter `kb-mcp/`. `Cargo.lock` hat +285/−12 Zeilen: 23 neue Pakete und die Erhöhungen regex 1.13.1→1.13.2, regex-automata 0.4.18→0.4.19, regex-syntax 0.8.11→0.8.12. Die Erhöhung ist erzwungen, weil jsonschema 0.63.2 `regex ^1.13.2` verlangt (im Manifest geprüft). Auf `main` da378fc neu aufgelöst entstehen dieselben neuen Pakete. |
| J02 | Bibliothek hängt nur von `kb-core` ohne `mock` ab | PASS | `cargo tree -p kb-mcp -e normal,features` zeigt `kb-core` nur mit `default`. `mock` steht nur unter `[dev-dependencies]`. In den normalen Abhängigkeiten gibt es kein hyper, reqwest, axum, tower-http oder rmcp. |
| J03 | Feste Versionen; rmcp mit `default-features=false` und mindestens `server` und `transport-io`; Windows-API nur unter `cfg(windows)`; Lizenzen in `allow`; deny grün | **FAIL (Abweichung)** | Erfüllt sind feste Versionen (`=1.54.1`, `=0.61.2`, `=0.63.2`, `=3.12.0`, Workspace-Abhängigkeiten über Lock), `windows-sys` nur unter `[target.'cfg(windows)'.dependencies]` mit 5 Features, alle Lizenzen in `allow` und keine neue deny-Meldung (siehe Umfang und Lizenzen). Schritte: `kb-mcp/Cargo.toml` lesen. Erwartet: rmcp als normale Abhängigkeit mit `server` und `transport-io`. Tatsächlich: rmcp 3.12.0 steht nur unter `[dev-dependencies]` mit `client`, `transport-async-rw` und `transport-child-process`, als Testclient. Der Server ist ein eigener Kern über `serde_json`. Bewertung unter „Anträge des Baus“. |
| J04 | Kein Aufruf blockiert den Executor | PASS (bei mittlerer Last) | Test `j04_no_call_blocks_the_executor` war in 10/10 Läufen grün. Eigener Lauf bei Last 5→85 %: Lücke `ask` 26,3 ms, `get_document` 3,7 ms, `list_documents` 15,5 ms, alle drei 22,5 ms (Grenze 50 ms). Unter Volllast (100 %) war der Test 5/5 rot. Die Leerlauf-Grundlinie ohne jede Anfrage liegt dabei schon bei 63–116 ms, das ist also eine Grenze der Umgebung (siehe Messwerte). |
| J05 | `kb-core` unverändert | PASS | `git diff 3d06d93 -- kb-core Cargo.toml deny.toml` ist leer. |
| J06 | Server aus `KnowledgeBase`, Name, Version, Fähigkeiten, unbekannte Methoden | PASS | `j06_server_info_capabilities_and_unknown_methods` ist grün. |
| J07 | `tools/list` fest und gleich bei zwei Aufrufen | PASS | `j07_tool_list_is_fixed` ist grün. Gegenprobe M17b: ohne Sortierung der `required`-Listen und mit `serde_json/preserve_order` wird `j07` rot. M17c (Original mit `preserve_order`) ist grün. |
| J08 | `search` gleich der Fassade | PASS | `j08_hits_equal_the_facade` und `j08_untrimmed_query_default_limit_and_filters` sind grün. |
| J09 | Eingabefehler ergeben `invalid_input` ohne Aufruf der Fassade | PASS | `j09_invalid_input_never_reaches_the_facade` ist grün. Gegenproben M01 (Grenze von `limit`) und M02 (unbekanntes Feld) werden rot. |
| J10 | `search` wartet nicht auf die Schlange | PASS | `j10_search_does_not_wait_for_the_queue` ist grün. |
| J11 | Stufe aus `level`, nie aus den Settings; Frage unverändert | PASS | `j11_level_from_the_argument_never_from_the_settings` und `j11_invalid_levels` sind grün. Gegenproben M03 (Stufe aus Settings) und M04 (Stufe ignoriert) machen j11, j26 und j29 rot. M19 (Sprache der Settings ignoriert) macht j11 und j12 rot. |
| J12 | Zitate behalten die Nummern | PASS | `j12_citations_keep_the_numbers_of_the_contract` ist grün, M19 rot. |
| J13 | Fundstellen in Deutsch und Englisch | PASS | `j13_locations_in_both_languages` und `j13_locations_over_mcp_follow_the_language` sind grün. |
| J14 | Keine Quellen | PASS | `j14_no_sources` ist grün. |
| J15 | Nichts gespeichert, nichts verstellt | PASS | `j15_nothing_is_stored_or_changed` ist grün. `TestStore` zählt Schreibaufrufe nach `arm()`. |
| J16 | `get_document`: Abschnitte, Marken, Maskierung, Starts | PASS | `j16_sections_join_to_the_whole_text_for_every_fixture`, `j16_rendering_markers_masking_and_starts` und `j16_citation_paragraph_starts_at_its_element` sind grün. M14 (Marke immer) macht j16 rot. |
| J17 | `list_documents`: Seiten und Status | PASS | `j17_list_documents_pages_and_statuses` ist grün. M15 (Meldung gescheiterter Dokumente sichtbar) macht j17 rot. |
| J18 | Nur lesen | PASS | `j18_read_only_under_repeated_calls` ist grün. Die Codesuche nach Schreibmethoden des Store in `kb-mcp/src` hat keinen Treffer. |
| J19 | Gemeinsame Schlange in einem Prozess | PASS | `j19_app_holds_the_turn_mcp_waits`, `j19_mcp_holds_the_turn_app_waits` und `j19_two_connections_share_the_queue` sind grün. M20 und M21 (eigene `KnowledgeBase` statt Klon) machen je den betroffenen Test rot. |
| J20 | Parallel in einer Verbindung, eine Frage je Verbindung | PASS | `j20_parallel_requests_and_one_question_per_connection` ist grün. M13 (Platz wird nach Abbruch nicht frei) macht j20 rot. |
| J21 | Pipe: Name, Rechte, Besitzerprüfung, Abschalten | PASS (ohne zweites Konto) | Die Tests `j21_*` (6) sind grün. M12 (DACL ohne `P`) macht `j21_rights_of_the_pipe` rot. M18 (Besitzerprüfung nur auf Präfix) macht `j21_owner_check` und `j21_bridge_refuses_a_server_of_another_user` rot. Eigenes Auslesen mit `.NET` `[System.IO.File]::GetAccessControl` ergibt `O:<SID des Benutzers>G:<SID des Benutzers>D:P(A;;FA;;;SY)(A;;FA;;;<SID des Benutzers>)`. Abschalten bei vier Verbindungen dauert 0,91 ms. |
| J22 | Programm reicht Zeilen byte-gleich durch und spielt den Handshake nach | PASS | `j22_bridge_passes_lines_byte_for_byte`, `j22_replay_of_the_handshake`, `j22_no_replay_in_the_stateless_version` und `j22_end_of_stdin_ends_the_connection_to_the_app` sind grün. M05 (Programm serialisiert neu) macht zwei Tests rot, M06 (Antwort auf das Nachspielen sichtbar) macht den Replay-Test rot. |
| J23 | Ohne App: `unavailable`, neu verbinden, Kanalverlust | PASS | `j23_without_the_app_and_reconnect` und `j23_channel_lost_with_open_requests` sind grün. |
| J24 | Abbruch in jeder Phase, keine Antwort danach | PASS | Die Tests `j24_*` (4) sind grün. M07 (Antwort nach Abbruch) macht 3 Tests rot. M13 macht 2 j24-Tests rot. Gemessen: Waiting 0,23 ms, übrige Phasen 0,50–0,77 ms. |
| J25 | Verbindungsende verwirft die Ströme in höchstens 1 s | PASS | `j25_end_of_connection_drops_the_streams` und `j25_end_of_stdin_while_a_question_runs` sind grün. Gemessen: In-Memory 1,6 ms, Kindprozess 3,1 ms. Unter Volllast (100 %, 18 Brenner plus Bau): In-Memory 40/40 grün (maximal 57,5 ms), stdio 10/10 grün (72–105 ms), dazu 160 parallele Läufe grün. M08 (EOF hält Anfragen) macht `queue` j25 rot, und mit neu gebautem Beispiel auch stdio j25 („child ended after stdin in 4.5465096s“). Original mit neu gebautem Beispiel: 1 passed. Zum Exit-Code siehe F-J8. |
| J26 | Fortschritt nach Phasen | PASS | `j26_progress_follows_the_phases` und `j26_progress_after_a_wait_and_with_thorough` sind grün. M03 und M04 machen j26 rot. |
| J27 | Kein eigenes Zeitlimit | PASS | `j27_no_own_time_limit` ist grün (angehaltene Uhr, 15 min). |
| J28 | Jede `ErrorKind` über MCP abgebildet | PASS (gegen Fassung 2) | `j28_every_kind_from_a_component` und `j28_protocol_errors_keep_the_connection` sind grün. M09 (Meldung als Debug-Text) macht j28 und j31 rot, M10 (falsche Art) macht j28 rot. Hinweis: `resource_busy` (kb-core Fassung 13, ADR 0288) kennt die Basis 3d06d93 noch nicht. `kind_name` arbeitet generisch über serde, aber die Testliste `ALL_KINDS` muss beim Zusammenführen ergänzt werden (N3). |
| J29 | Fehlendes Modell, Stufe nicht angeboten | PASS | `j29_missing_model_and_level_not_offered` ist grün. |
| J30 | Gescheiterte Antwort | PASS | `j30_failed_answer_keeps_the_checked_text` ist grün. |
| J31 | Keine Inhalte in Meldungen und Protokoll | PASS | `j31_no_content_in_messages` und `j31_messages_of_components_pass_unchanged` sind grün. M09 macht j31 rot. |
| J32 | stdout trägt nur Nachrichten | PASS | `j32_stdout_carries_only_messages` ist grün. Codesuche nach `println!` und `print!` trifft nur `lib.rs:68` und `bin:47`, beide schreiben die Protokollzeile. |
| J33 | Beide Protokollfassungen | PASS | `j33_both_protocol_versions_in_memory`, `j33_both_versions_over_stdio` und `j33_both_versions_over_the_program` sind grün. M16 (vertauschte Codes für „nicht gefunden“) macht j33 und j50 rot. |
| J34 | Keine Netzverbindung | PASS | Die Codesuche nach dem Muster aus J34 hat keinen Treffer. Laufzeitprobe mit `Get-NetTCPConnection` und `Get-NetUDPEndpoint` für Kanalprozess, `ragoxide-mcp` und Testtreiber: jeweils tcp=0 und udp=0. |
| J35 | Datenschutz in Doku und Ausgabe | PASS | README gelesen: MCP ist standardmäßig aus, der Schalter mit Hinweis ist beschrieben, keine Pfade in erfolgreichen Ergebnissen (j31 und j16 grün, M11 „Pfad im Titel“ macht j49 rot). Hinweis: README Zeile 179 ist durch ADR 0279 überholt (N2). |
| J36 | Beispiel `mock_server` | PASS | `j36_example_answers_sensibly` ist grün. Das README zeigt `cargo run -p kb-mcp --example mock_server` und einen JSON-Ausschnitt mit Platzhaltern. |
| J37 | Ende-zu-Ende mit dem rmcp-Client | PASS | `j37_end_to_end_with_the_example` und `j37_end_to_end_over_the_program_and_the_channel` sind grün. Gemessen: Beispiel 21,9 und 38,4 ms, Programm 0,19 ms. Eigene Probe mit `ragoxide-mcp` über die Pipe (fremder Wert für USERNAME): `search` ergibt isError false mit 2 Treffern, `ask` endet complete mit 2 Zitaten. |
| J38 | MCP Inspector | offen (Phase 2) | Nicht Teil der Abnahme in Phase 1 (ADR 0213). |
| J39 | Echter MCP-Client | offen (Phase 2) | Nicht Teil der Abnahme in Phase 1 (ADR 0213). |
| J40 | Robust gegen feindliche Eingaben | PASS (mit Bedingung B1) | `j40_robust_against_hostile_input` und `j40_memory_with_a_line_over_16_mib` sind grün. Eigene Messung: Spitze 25.141.248 Bytes. Zur Workspace-Bedingung siehe Sicherheit B1. |
| J41 | Keine Lecks | PASS | `j41_no_leaks_in_memory` und `j41_no_leaks_over_the_pipe` sind grün. M13 macht `j41_no_leaks_in_memory` rot. |
| J42 | Begrenzung je Verbindung | PASS | `j42_limits_per_connection` und `j42_app_waits_for_at_most_one_mcp_answer_per_connection` sind grün. |
| J43 | Alles als Test ohne Modelle, Netz und App; Gegenproben im Bericht | PASS lokal, CI NICHT TESTBAR | 74 Tests ohne Modelle und ohne Netz. Im BERICHT stehen die Gegenproben 1–23, meine eigenen sind M01–M26. Ein CI-Lauf existiert nicht, weil nichts gepusht ist. |
| J44 | fmt, clippy, test, doc ohne Warnungen | PASS lokal, CI NICHT TESTBAR | `cargo fmt --all --check` gibt nichts aus, Exit 0. `cargo clippy -p kb-mcp --all-targets --all-features -- -D warnings`: Exit 0. `cargo test -p kb-mcp`: 10× ok. `RUSTDOCFLAGS=-D warnings cargo doc -p kb-mcp --no-deps`: Exit 0. |
| J45 | README vollständig | PASS | Gelesen: Zweck, Aufbau und Transport mit Prozessbild, Werkzeuge, Datenschutz, Beispiel, Abhängigkeiten. Veraltet ist Zeile 179 (N2). |
| J46 | BERICHT vollständig | **FAIL (Nacharbeit)** | Schritte: `grep -n J41 kb-mcp/BERICHT.md`. Erwartet laut J46: Messwerte zu J41. Tatsächlich: Die Messtabelle (Zeilen 80–91) hat Zeilen zu J04, J24, J25 und J40, aber keine zu J41. J41 erscheint nur in den Auslegungen 6 und 11. Außerdem nennt die offene Frage 4 die falsche ID RUSTSEC-2026-0659, gemeint ist 0650 (Stapelüberlauf). 0659 ist eine andere serde_json-Meldung. |
| J47 | Englische Bezeichner, deutsche Doku | PASS mit Hinweisen | Bezeichner, Beschreibungen und Meldungen sind englisch, README und BERICHT deutsch. Hinweise: `tests/pipe.rs:814` nutzt einen echten Vornamen als Benutzernamen (`pipe_name_for("Kevin")`). Vorschlag: neutraler Name. |
| J48 | `unsafe` nur im benannten Modul, je Block ein SAFETY-Kommentar | PASS in der Sache | (a) `rg -n "\bunsafe\b" kb-mcp -g "*.rs"` trifft `src/pipe_security.rs` 14× (13 Blöcke plus Doc) und zusätzlich `tests/pipe.rs:6`. Dort steht kein Code, sondern der Doc-Kommentar „`unsafe` in the tests.“, die wörtliche Suche ist also nicht leer (N4). (b) Gegenproben: M22 bis M25 (`unsafe` in Bibliothek, Programm, Test und Beispiel) brechen clippy mit „usage of an `unsafe` block“. M26 (SAFETY-Kommentar entfernt) bricht mit „unsafe block missing a safety comment“. Der saubere clippy-Lauf hat Exit 0. (c) Zeilenprüfung: alle 13 Blöcke ohne Mangel, Handles über `HandleGuard` und `LocalGuard`, kein `unsafe fn` und kein `unsafe impl`. |
| J49 | Vorlage und Ressourcenliste | PASS | `j49_template_and_paged_list` und `j49_reserved_characters_round_trip` sind grün. M11 macht beide rot. |
| J50 | `resources/read` | PASS | `j50_read_equals_get_document` und `j50_long_documents_errors_and_eras` sind grün. M16 macht j50 rot. |
| J51 | `resource_link` je Dokument einmal | PASS | `j51_resource_links_once_per_document` und `j51_links_of_answers` sind grün. |

### Festlegungen

- **F-J1 bis F-J7, F-J9 bis F-J13, F-J15 bis F-J17:** durch die Kriterien oben abgedeckt. Kein Widerspruch gefunden.
- **F-J8 (Verbindungsende, Exit-Code 0): FAIL (Nacharbeit N1).**
  - Schritte: Das Beispiel mit `RAGOXIDE_MCP_EXAMPLE_DELAY_MS=20` starten. Handshake, drei `list_documents` und ein `ask` mit `progressToken` schicken. Dann schließt der Client stdin und stdout gleichzeitig.
  - Erwartet: Exit-Code 0. Tatsächlich: 10/10 Exit 1.
  - Gleiches Ergebnis mit `ragoxide-mcp` ohne Kanal und 200 `tools/list`: 10/10 Exit 1.
  - Ursache: Im Drain von `connection::serve` und `bridge::run_bridge` wird ein Schreibfehler nach Eingabe-EOF als `Err` zurückgegeben (`Ok(Err(error)) if ended.is_ok() => Err(error)`).
  - Der Bau nennt das in Auslegung 14 bewusst. Die Spezifikation verlangt für das Ende der Verbindung aber Code 0.
  - J25 selbst (stdout bleibt offen) ist PASS.
- **F-J14:** Durch ADR 0279 und ADR 0284 erledigt (eigene Datei der App, `set_mcp_enabled` in Phase 2). README Zeile 179 und Antrag 1 im BERICHT sind veraltet.

### Gegenproben

Alle Gegenproben liefen in einer eigenen Kopie (`main` da378fc plus J-`kb-mcp`) mit eigenem Target. Je Probe habe ich eine Zeile geändert, den genannten Test oder clippy laufen lassen und danach zurückgesetzt. `git status` war nach jedem Lauf sauber.

| Nr. | Bruch | Ziel | Ergebnis |
|---|---|---|---|
| M01 | `limit` 0 und 21 erlaubt | search | rot: j09 |
| M02 | unbekanntes Feld erlaubt | search | rot: j09 |
| M03 | Stufe aus den Settings | ask | rot: j11, j26, j29 |
| M04 | `level` ignoriert | ask | rot: j11, j26, j29 |
| M05 | Programm serialisiert neu | pipe | rot: j22 byte_for_byte, j22 replay |
| M06 | Antwort auf das Nachspielen sichtbar | pipe | rot: j22 replay |
| M07 | Antwort nach Abbruch | queue | rot: 3 j24-Tests |
| M08 | EOF hält Anfragen | queue, stdio | rot: queue j25; stdio j25 mit neu gebautem Beispiel rot (4,55 s statt höchstens 1 s) |
| M09 | Meldung als Debug-Text | errors | rot: j28, j31 |
| M10 | falsche `kind` | errors | rot: j28 |
| M11 | Pfad im Titel | resources | rot: j49 (2 Tests) |
| M12 | DACL ohne `P` (vererbbar) | pipe | rot: j21 rights, j21 four_connections |
| M13 | Platz nach Abbruch nicht frei | queue | rot: j20, 2× j24, j41 |
| M14 | Marke immer | documents | rot: j16 |
| M15 | Meldung gescheiterter Dokumente sichtbar | documents | rot: j17 |
| M16 | Codes `-32002` und `-32602` vertauscht | resources, server | rot: j50, j33 |
| M17 | `required` unsortiert, ohne `preserve_order` | server | grün. Erwartet, weil die Map dann ohnehin sortiert ist (BTreeMap), der Bruch ist also wirkungslos. |
| M17b | `required` unsortiert, mit `--features serde_json/preserve_order` | server | rot: j07, j33 |
| M17c | Original, mit `preserve_order` | server | grün (5 passed) |
| M18 | Besitzerprüfung nur auf Präfix der SID | pipe | rot: j21 owner_check, j21 bridge_refuses |
| M19 | Sprache der Settings ignoriert | ask | rot: j11, j12 |
| M20 | J19 mit eigener KnowledgeBase (App und MCP) | queue | rot: j19 app_holds |
| M21 | J19 mit eigener KnowledgeBase je Verbindung | queue | rot: j19 two_connections |
| M22–M25 | `unsafe` in Bibliothek, Programm, Test, Beispiel | clippy | rot: „usage of an `unsafe` block“ |
| M26 | SAFETY-Kommentar entfernt | clippy | rot: „unsafe block missing a safety comment“ |
| sauber | Original | clippy | Exit 0 |

Die Gegenproben 1–23 aus dem BERICHT habe ich nicht wiederholt. Meine Proben decken die J43-Kernregeln unabhängig davon ab.

### Prüfbefehle

| Befehl | Ergebnis |
|---|---|
| `cargo fmt --all --check` | Exit 0, keine Ausgabe |
| `cargo clippy -p kb-mcp --all-targets --all-features -- -D warnings` | Exit 0 |
| `cargo clippy --workspace --all-targets --all-features -- -D warnings` | Exit 0, 0 Zeilen `warning` oder `error` (10 min 39 s) |
| `cargo test -p kb-mcp` (10×) | 10× `74 passed; 0 failed`, je 17–21 s |
| `cargo test --workspace --no-fail-fast` | 607 passed, 0 failed, 3 ignored, 78 Testziele |
| `RUSTDOCFLAGS=-D warnings cargo doc -p kb-mcp --no-deps` | Exit 0 |
| `cargo build --locked` | Exit 0, `Finished dev profile` (14 min 42 s) |
| `cargo tree -p kb-mcp -e normal,features` | siehe J02 |
| `cargo deny check` | advisories FAILED, bans, licenses und sources ok. Die Ausgabe ist identisch mit Basis 3d06d93 (je 86 Zeilen, `diff` leer). |

### Messwerte mit Last

Last ist `Win32_Processor.LoadPercentage`. Parallel liefen Bauten anderer Agenten.

| Wert | Messung | Last |
|---|---|---|
| J04 Lücke `ask` / `get_document` / `list_documents` allein | 26,3 / 3,7 / 15,5 ms | 5→85 % |
| J04 Lücke alle drei gleichzeitig | 22,5 ms (977 Ticks, 334 ms) | 5→85 % |
| J04 unter Volllast | 5/5 rot, 61–142 ms | 100 % |
| Leerlauf-Grundlinie (nur Tick, ohne Anfrage) | 20–25 ms ohne Brenner, 63–116 ms mit Brennern | 46 % / 100 % |
| J21 Abschalten bei vier Verbindungen | 0,91 ms | 5→85 % |
| J22 Testlauf | 0,36 ms, Programm-Ende 4,1 ms; 1.000 Zeilen, größte 2.000.136 Bytes | 5→85 % |
| J24 Abbruch | Waiting 0,23 ms, Phasen 0,50–0,77 ms | 5→85 % |
| J25 Ende | In-Memory 1,6 ms, Kindprozess 3,1 ms | 5→85 % |
| J25 unter Volllast | In-Memory 40/40 grün, höchstens 57,5 ms; stdio 10/10 grün, 72–105 ms; 160 parallele Läufe grün | 100 % |
| J37 | Beispiel 21,9 und 38,4 ms, Programm 0,19 ms | 5→85 % |
| J40 Spitze des Arbeitsspeichers nach Zeile über 16 MiB | 25.141.248 Bytes | 5→85 % |
| Programm-Ende nach stdin (eigene Probe über die Pipe) | 26 ms, Exit 0 | mittel |

### Umfang und Lizenzen

- **Neue direkte Abhängigkeiten:**
  - normal: `tokio =1.54.1`, `windows-sys =0.61.2` (nur `cfg(windows)`), `futures`, `serde_json` und `sha2` über den Workspace
  - Dev: `jsonschema =0.63.2` ohne Standard-Features, `rmcp =3.12.0`, `async-trait`, `kb-core` mit `mock`
- **Lizenzen** (alle in `allow`, `deny.toml` unverändert): rmcp Apache-2.0, jsonschema MIT, windows-sys MIT/Apache-2.0, jiff Unlicense/MIT, borrow-or-share MIT-0, unicode-general-category Apache-2.0.
- **`cargo deny`:** advisories rot wie auf der Basis (RUSTSEC-2026-0649/0650/0659 bei serde_json, drei zurückgezogene serde-Fassungen). Durch kb-mcp kommt keine neue Meldung dazu.

### Sicherheit

- **Pipe-Rechte (F-J17):** Die DACL ist geschützt (`P`), Vollzugriff haben nur SYSTEM und der eigene Benutzer. Dazu `first_pipe_instance` und `reject_remote_clients`. Belegt durch eigenes Auslesen der ACL, M12 und M18. Eine Probe mit zweitem Konto habe ich nicht gemacht.
- **Besitzerprüfung:** Das Programm vergleicht die volle SID des Pipe-Servers (`GetNamedPipeServerProcessId`, dann Prozess-Token). M18 belegt das. Theoretisch gibt es ein Rennen durch Wiederverwendung der PID zwischen Abfrage und `OpenProcess`, die Gefahr ist vernachlässigbar.
- **Meldungen (ADR 0211):** Keine Pfade und keine Inhalte in Meldungen und Protokoll (j31, M09, M11).
- **Kein Netz (J34):** Code und Laufzeit sind sauber.
- **B1, Stapelüberlauf über serde_json (RUSTSEC-2026-0650), Bedingung für den Merge:**
  - Nutzlast: `{"$serde_json::private::RawValue":"<120 verschachtelte Arrays>"}`, fünf Ebenen tief als `params`.
  - Im Workspace-Bau auf Basis 3d06d93 (serde_json 1.0.154, dort sind `raw_value` von tauri und `preserve_order` von lancedb aktiv) stürzen `ragoxide-mcp` und das Beispiel mit `0xC00000FD` ab („thread 'main' has overflowed its stack“) und antworten nicht.
  - Für `kb-mcp` allein gebaut, oder nur mit `raw_value`: kein Absturz.
  - Auf `main` da378fc (serde_json 1.0.157) mit `--features serde_json/raw_value,serde_json/preserve_order`: Antwort `-32700`, der Prozess bleibt erreichbar.
  - In Phase 2 könnte ein MCP-Client oder ein Prozess desselben Benutzers sonst die App über die Pipe abstürzen lassen.
  - Kein Fehler im Code von J. Bedingung: serde_json ≥ 1.0.157 beim Zusammenführen. Vorschlag: diese Nutzlast als Regressionstest, der im Workspace-Lauf mitläuft.
- **Kanal zur App:** Die Warteschlange im Programm ist unbegrenzt (`bridge.rs`). Sie wird nur von stdin des eigenen Clients gefüllt, zeilenweise auf 256 MiB begrenzt. Kein Befund, nur ein Hinweis.

### Regressionen

- `cargo test --workspace --no-fail-fast`: 607 grün, 0 rot, 3 ignoriert (78 Testziele, Last 45–83 %). Es gab keine Fehler, die schon vorher rot waren, und der Diff macht nichts rot.
- `cargo clippy --workspace …`, `cargo build --locked` und `cargo fmt`: sauber.
- Merge-Probe: J-`kb-mcp` auf `main` da378fc mit neu aufgelöstem Lock ergibt `cargo test -p kb-mcp` 74/0.
- `cargo deny`: Die vorbestehende rote Meldung ist unverändert, siehe oben.

### Befunde

**Blocker**
- Keiner im Code. Formal blockieren J03 (Abweichung, Entscheidung des Users nötig) und J46 (N1 im BERICHT nachtragen, siehe unten).

**Nacharbeit**
- **N1 (F-J8):** Exit-Code 1 statt 0, wenn der Client beide Richtungen schließt, während Antworten ausstehen. Betroffen sind `connection::serve` und `bridge::run_bridge`. Reproduktion unter „Festlegungen“.
- **N2 (J45/J46, F-J14):** README Zeile 179 und BERICHT Antrag 1 auf ADR 0279 und ADR 0284 umstellen. Im BERICHT die Messwerte zu J41 ergänzen und in der offenen Frage 4 die ID auf RUSTSEC-2026-0650 korrigieren.
- **N3 (J28):** Beim Zusammenführen mit kb-core Fassung 13 `resource_busy` in `ALL_KINDS` der Tests aufnehmen und über MCP prüfen (ADR 0288).
- **N4 (J48 a):** Den Doc-Kommentar in `tests/pipe.rs:6` so umformulieren, dass die wörtliche Suche nach J48 nur `pipe_security.rs` trifft.

**Vorschläge**
- Regressionstest für B1 im Workspace-Lauf.
- `tests/pipe.rs:814` mit neutralem Benutzernamen.
- J04 in CI und Prüfung mit Leerlauf-Grundlinie messen oder nur auf ruhigem Rechner werten.

### Auslegungen

- **J03:** Ich werte J03 wörtlich, also FAIL, und empfehle, die Abweichung anzunehmen. Die Begründung im BERICHT habe ich am Quelltext von rmcp 3.12.0 bestätigt:
  - `ServerInitializeError::ExpectedInitializeRequest` (`server.rs:674`): Kein Server ohne `initialize`, das widerspricht 2026-07-28 und `server/discover`.
  - `local_ct_pool.insert(id…)` (`service.rs:1655`): Doppelte IDs überschreiben das Abbruch-Token.
  - Drain von 5 s bei `QuitReason::Closed` (`service.rs:1838`): Das widerspricht J25 (höchstens 1 s).
  - Die übrigen Ziele von J03 sind erfüllt: feste Versionen, kein HTTP, Windows-API nur unter cfg, Lizenzen.
- **J04:** Bewertet mit dem Test bei mittlerer Last. Unter Volllast liegt schon die Grundlinie ohne Server über 50 ms, der Test kann dort nicht aussagekräftig sein.
- **J28:** Geprüft gegen Fassung 2 (17 Arten). Die Erweiterung um `resource_busy` gehört zu N3.
- **J43 und J44:** Die CI-Anteile sind NICHT TESTBAR, weil nichts gepusht ist. Lokal sind sie erfüllt.
- **Extras ohne Auftrag, harmlos:** `ping`, das Feld `instructions` im `initialize`, die Fortsetzungsmarke `<!-- continue with get_document, start_element n -->` nur im Textinhalt von `get_document` (das strukturierte `text` ist davon frei) und der Text „Keine Treffer.“ bei leerer Suche.

### Anträge des Baus

1. **Speicherort des MCP-Schalters:** durch ADR 0279 und ADR 0284 erledigt. README und BERICHT nachziehen (N2).
2. **Rustdoc-Satz in kb-core:** Ich empfehle ihn. Er hat keine Wirkung auf Phase 1.
3. **`documents_page` (seitenweises Lesen):** plausibel für große Bibliotheken, niedrige Priorität. Eine Änderung des Vertrags von kb-core braucht eine eigene Entscheidung.
- **Abweichung 1 (eigener Kern statt rmcp-Server):** siehe J03. Annahme per ADR empfohlen.
- **Abweichung 2:** ohne Einwand.

### Offene Fragen

- **Frage 1 des Baus (J04 unter Volllast):** Soll J04 gegen eine gemessene Leerlauf-Grundlinie bewertet werden oder nur auf ruhigem Rechner? Meine Messung spricht für eine der beiden Lösungen.
- **Frage 2 des Baus:** durch ADR 0279 erledigt.
- **Frage 3 des Baus (Release-Profil):** von der Spezifikation nicht festgelegt. Entscheidung durch den User.
- **Frage 4 des Baus:** falsche ID (gemeint ist 0650). Durch serde_json ≥ 1.0.157 auf `main` erledigt, siehe B1.
- **F-J8 gegen Auslegung 14 des Baus:** Ist ein Schreibfehler, nachdem der Client die Verbindung geschlossen hat, noch ein „Ende der Verbindung“ mit Code 0? Ich werte ja und deshalb FAIL. Falls der User anders entscheidet, entfällt N1.

### Nicht geprüft

- J38 und J39: Phase 2 (ADR 0213). Damit ist die Abnahme der Pakettabelle nur zur Hälfte geprüft.
- J21 mit zweitem Benutzerkonto: kein zweites Konto verfügbar.
- CI-Lauf (J43, J44, `cargo deny` in der CI): nichts gepusht.
- Echte App, echte Modelle und macOS: nicht im Umfang von Phase 1 oder nicht verfügbar.
- Get-Acl unter PowerShell 5.1 findet keine Pipes, pwsh ist nicht installiert. Die ACL habe ich ersatzweise über `.NET` ausgelesen.
- Gegenproben 1–23 des BERICHT nicht wiederholt.
- Aufräumen: Der eigene Prüfordner `j1-pruefung-1212` ist samt allen Targets gelöscht (danach 44 GB frei auf C:). Eigene Prozesse laufen keine mehr: keine Brenner, kein `mock_server`, kein `ragoxide-mcp`, keine Probeprogramme. Den Worktree habe ich nicht verändert (`git status` wie zu Beginn, HEAD 3d06d93).

## Zweiter Durchgang (2026-12-19)

- Datum: 2026-12-19
- Commit/Bereich: Branch `paket-j-kb-mcp`, Commit fc3e70a. Geprüft ist `git diff main...paket-j-kb-mcp` mit Merge-Basis 61e1241: nur `kb-mcp/` (30 Dateien) und `Cargo.lock` (+278/−12). `main` steht bei e0cda35 und ist seit der Merge-Basis nur in `docs/` und `ui/e2e/frame.spec.ts` weitergelaufen, also ohne Rust- oder Lock-Änderung.
- Spezifikation: `docs/abnahme-kb-mcp.md`, Fassung 4 (J01–J51, J56, F-J1–F-J17). Dazu ADR 0206–0216, 0258, 0279, 0280, 0284, 0288, 0292, 0293 und 0296.
- Prüfort: zwei eigene Kopien aus `git archive fc3e70a` mit je eigenem Target. Kopie 1 diente den Prüfbefehlen, Kopie 2 den Gegenproben. Die Kopien sind gelöscht.
- Umgebung: Windows 11, 22 logische Kerne, rustc und cargo 1.96.0, Test-Profil ohne Debug-Informationen (ADR 0149), `CARGO_BUILD_JOBS=6`. Parallel liefen andere Agenten. Die Fremdlast ohne meine Läufe lag nach `Win32_Processor.LoadPercentage` bei 54–100 %, die Werte stehen bei den Messungen.
- Gesamtergebnis: **PASS unter Vorbehalt.** Kein FAIL. NICHT GEPRÜFT wegen der Zeitgrenze der Sitzung sind die J04-Zeitgrenze bei höchstens 50 % Fremdlast und der Lauf `cargo build --locked`.

### Kriterien

Testbefehl: `cargo test -p kb-mcp --locked -- --nocapture` ergibt 81 bestanden und 0 fehlgeschlagen, bei 86–99 % Fremdlast. Im Workspace-Lauf ist `kb-mcp` ebenfalls 81/0. „Gegenprobe Gxx“ verweist auf die Tabelle „Gegenproben“.

| ID | Kriterium | Ergebnis | Nachweis |
|---|---|---|---|
| J01 | Nur `kb-mcp/` und `Cargo.lock`, Lock-Änderungen nur durch neue Abhängigkeiten | PASS | `git status --short --untracked-files=all` im Worktree ist leer. `git diff --stat main...paket-j-kb-mcp -- . ':!kb-mcp'` zeigt nur `Cargo.lock`. Im Lock kommen 22 Pakete neu hinzu (borrow-or-share, email_address, fancy-regex 0.20.2, fluent-uri, fraction, jiff/jiff-core/jiff-static 1.1.1, jsonschema/-regex/-value, referencing 0.63.2, micromap, num, num-cmp, num-iter, outref, process-wrap, rmcp 3.12.0, unicode-general-category, uuid-simd, vsimd). Dazu steigt regex/regex-automata/regex-syntax um eine Patch-Stufe. Das sind 28 geänderte `version`-Zeilen, genau wie im BERICHT. |
| J02 | Bibliothek hängt nur von `kb-core` ohne `mock` ab | PASS | `cargo tree -p kb-mcp -e normal,features` zeigt `kb-core feature "default"` und kein `mock`. `rg -n mock src` ergibt keinen Treffer. |
| J03 | Feste Versionen, eigener Kern (ADR 0296), rmcp nur als Dev-Abhängigkeit, kein HTTP, windows-sys nur unter cfg(windows), deny grün | PASS | `kb-mcp/Cargo.toml`: `tokio =1.54.1`, `windows-sys =0.61.2` nur unter `[target.'cfg(windows)'.dependencies]` mit 5 Features. `rmcp =3.12.0` steht nur unter `[dev-dependencies]` mit `default-features = false`, `client`, `transport-async-rw` und `transport-child-process`. `jsonschema =0.63.2` ist ohne Standard-Features. `cargo tree -p kb-mcp -e normal --locked` (96 Zeilen) liefert 0 Treffer für `rmcp\|hyper\|reqwest\|axum\|tower\|http`. Die Werkzeugliste steht nur in `catalog.rs`, Server und Programm nutzen sie gemeinsam. `cargo deny check` meldet `advisories ok, bans ok, licenses ok, sources ok` und 87 Hinweise `duplicate`. Auf `main` e0cda35 ist die Ausgabe identisch, gleiche 87 Hinweise, `diff` leer. Keine Meldung zu nicht mehr gepflegten Paketen. |
| J04 | Kein Aufruf blockiert den Executor; Lastregel nach ADR 0293 | **Teilweise geprüft:** Lastzweig PASS, Zeitgrenze NICHT GEPRÜFT | **Fremdlast über 50 % (geprüft):** Ich habe 22 Lastprozesse aus je einem Prozess gestartet, jeder per Affinität auf einen eigenen Kern gelegt und mit eigener Frist. Sie fragen keine gemeinsame Sperre ab. Messung über `Win32_PerfRawData_PerfOS_Processor` je Kern über 3 s, vor und nach den Läufen: `cores=22 min=100 max=100 total=100`, jeder Kern 100. Darunter lief `cargo test -p kb-mcp --test load -- --nocapture` dreimal: 3/3 `J04: time check left out, load of other processes 99 % > 50 %`. Die Antworten wurden geprüft (1 MB, 8 Zitate je 100.000 Zeichen, `get_document`, `total` 100.001). Die beste Runde lag bei 478, 447 und 390 ms, der Test ist grün. Ein Lauf bei 86 % Fremdlast durch andere Agenten zeigte ebenfalls den Vermerk, Lücke 47,96 ms. **Zeitgrenze bei höchstens 50 % (NICHT GEPRÜFT):** Die Fremdlast fiel während der Sitzung nie unter 50 %, auch die Gegenprobe `blocking_call` habe ich deshalb nicht wiederholt. Der Bau nennt 15,9 und 17,8 ms bei 6–8 % sowie 130,6 ms (rot) für `blocking_call`. Das habe ich nicht nachgestellt. Codesuche: keine `std::sync`-Sperre in `src` (nur `Arc`, Atomics, `OnceLock`). Eine Laufzeit erzeugt nur `src/bin/ragoxide-mcp.rs`. Anmerkung siehe Kleinigkeit K1. |
| J05 | `kb-core` unverändert | PASS | `git diff main...paket-j-kb-mcp -- kb-core Cargo.toml deny.toml` hat 0 Zeilen. |
| J06 | Name, Version, Fähigkeiten, unbekannte Methoden | PASS | `j06_server_info_capabilities_and_unknown_methods` ist grün. Eigene Probe über `ragoxide-mcp` und den Kanal: `initialize` liefert `{'name': 'ragoxide', 'version': '0.1.0'}` und `2025-11-25`. |
| J07 | `tools/list` fest | PASS | `j07_tool_list_is_fixed` ist grün, im Workspace-Lauf mit `preserve_order` ebenso. |
| J08–J10 | `search` | PASS | `tests/search.rs` 4/4 grün. Eigene Probe über den Kanal: `search` „Kühlgeräte“ mit `limit` 3 ergibt `isError False`, 3 Treffer. |
| J11–J15 | `ask` | PASS | `tests/ask.rs` 10/10 grün. Eigene Probe: `ask` endet `complete` mit 2 Zitaten. Die Gegenproben M03, M04 und M19 aus Durchgang 1 betreffen unveränderten Code: `tools.rs` hat seit 06aab5b keine Änderung. |
| J16–J18 | `get_document`, `list_documents`, nur lesen | PASS | `tests/documents.rs` 7/7 grün. Die Codesuche nach J18 in `src` ergibt keinen Treffer. |
| J19, J20 | Gemeinsame Schlange, Begrenzung je Verbindung | PASS | `tests/queue.rs` 12/12 grün. |
| J21 | Pipe: Name, Rechte, Besitzerprüfung, Abschalten | PASS (ohne zweites Konto) | `tests/pipe.rs` 13/13 grün. **Eigenes Auslesen der ACL mit PowerShell 5.1** gegen eine Pipe der Kanal-Funktion (`serve_pipe_named`, eigenes Probe-Beispiel in der Kopie): `Get-Acl -Path "\\.\pipe\<Name>"` liefert `ItemNotFoundException`, PS 5.1 findet keine Pipes. Über .NET: `(New-Object System.IO.Pipes.NamedPipeClientStream('.', $Name)).Connect(3000); $c.GetAccessControl().GetSecurityDescriptorSddlForm('All')` ergibt `O:<SID des Benutzers>G:<SID des Benutzers>D:P(A;;FA;;;SY)(A;;FA;;;<SID des Benutzers>)`. `AreAccessRulesProtected=True`, zwei Regeln mit `inherited=False` und `rights=2032127` (FILE_ALL_ACCESS) für `S-1-5-18` und die eigene SID. Bei vier offenen Instanzen: `D:P(A;;FA;;;SY)(A;;FA;;;<SID des Benutzers>)`. Den Namen nach F-J1 habe ich unabhängig geprüft: Ein Probe-Kanal unter `ragoxide-mcp-` plus SHA-256[:16] eines Testnamens, mit Python berechnet, wird von `ragoxide-mcp` mit diesem `USERNAME` gefunden. Gegenprobe G07 (DACL ungeschützt, mit „Jeder“) macht `j21_rights_of_the_pipe` und `j21_four_connections_…` rot. |
| J22, J23 | Programm `ragoxide-mcp`, ohne App | PASS | `j22_*` und `j23_*` sind grün. Eigene Probe über den Kanal: Ende von stdin ergibt Code 0 nach 2,3 ms, stderr leer. |
| J24 | Abbruch | PASS | `j24_*` sind grün, Code unverändert seit Durchgang 1. |
| J25 | Verbindungsende, auch beide Pipes zugleich geschlossen | PASS | Tests: `j25_end_of_connection_drops_the_streams`, `j25_end_of_stdin_while_a_question_runs`, `j25_example_…_closes_both` (10/10, 7–44 ms) und `j25_program_…_closes_both` (10/10) sind grün. **Eigene Probe** mit einem Python-Client, unabhängig von den Tests. Ablauf wie in der Spezifikation: Beim Beispiel mit `RAGOXIDE_MCP_EXAMPLE_DELAY_MS=20` Verbindungsaufbau, drei `list_documents` und `ask` mit `progressToken`. Beim Programm ohne Kanal 200 `tools/list`. Danach stdin und stdout direkt nacheinander schließen. Beispiel: 10/10 Code 0, genau 1 Zeile stderr `ragoxide-mcp: the client closed the connection before all answers were written`, 14,6–18,0 ms. Programm: 10/10, 6,8–9,4 ms. Zusätzlich je 30 Läufe in beiden Schließreihenfolgen (in/out und out/in), für Beispiel und Programm: 4×30/30 mit Code 0, 1 Zeile und unter 1 s. Fremdlast 66–91 %. Gegenproben G01–G03 und G08: rot. |
| J26, J27 | Fortschritt, kein eigenes Zeitlimit | PASS | Tests grün, Code unverändert. |
| J28 | Fehlerabbildung | PASS mit Anmerkung | `j28_every_kind_from_a_component` und `j28_protocol_errors_keep_the_connection` sind grün, mit 17 Arten von Fassung 12. **N3 `resource_busy`:** korrekt als offen dokumentiert (BERICHT „N3“ und offene Frage 5, Kommentar an `ALL_KINDS`). `ErrorKind` ist nicht `#[non_exhaustive]`, und `error_of` ist ein erschöpfendes `match`. Mit Fassung 13 übersetzt der Test nicht mehr, der Nachtrag wird also erzwungen. J28 knüpft den Teil ausdrücklich an das Zusammenführen mit Fassung 13. Diese Bedingung ist nicht eingetreten. Der Teil ist deshalb offen, aber kein Mangel. |
| J29–J31 | Fehlerfälle | PASS | Tests grün. |
| J32 | stdout nur Nachrichten | PASS | `j32_stdout_carries_only_messages` ist grün. `rg -n "\b(println\|print\|dbg)!" kb-mcp/src`: kein Treffer. `rg -n "std::io::stdout\|io::stdout\(" kb-mcp/src` trifft nur `lib.rs:77` und `bin:47`. |
| J33 | Beide Protokollfassungen | PASS | `j33_*` (3) sind grün. Die Versionen von rmcp stehen im BERICHT. |
| J34 | Kein Netz | PASS | Die Codesuche nach J34 in `src` ergibt keinen Treffer. Eigene Laufzeitprobe während `ragoxide-mcp` über den Kanal `search` und `ask` beantwortete: `Get-NetTCPConnection` und `Get-NetUDPEndpoint -OwningProcess` ergeben `ragoxide-mcp tcp=0 udp=0` und `probe_pipe tcp=0 udp=0` (zwei Kanalprozesse). Der Test `j37_…channel` prüft dasselbe selbst und war grün. |
| J35 | Datenschutz | PASS | README-Abschnitt „Datenschutz“ gelesen, vollständig nach J35. Die Pfadmarke wird in `Client::next` bei jedem erfolgreichen Ergebnis geprüft. |
| J36, J37 | Beispiel, Ende-zu-Ende mit rmcp | PASS | `j36_example_answers_sensibly`, `j37_end_to_end_with_the_example` und `j37_end_to_end_over_the_program_and_the_channel` sind grün. |
| J38, J39 | Inspector, echter Client | offen (Phase 2) | Nicht Teil der Abnahme in Phase 1 (ADR 0213). |
| J40 | Robust | PASS | `j40_robust_against_hostile_input` und `j40_memory_with_a_line_over_16_mib` sind grün. |
| J41 | Keine Lecks | PASS | `j41_no_leaks_in_memory` und `j41_no_leaks_over_the_pipe` sind grün. Messzeilen stehen jetzt im BERICHT. |
| J42 | Begrenzung je Verbindung | PASS | `j42_*` sind grün. |
| J43 | Alles als Test, Gegenproben im BERICHT | PASS lokal, CI NICHT TESTBAR | 81 Tests ohne Modelle und Netz. Gegenproben 1–23 und die der Nacharbeit stehen im BERICHT. Nichts ist gepusht, deshalb kein CI-Lauf. |
| J44 | fmt, clippy, test, doc | PASS lokal, CI NICHT TESTBAR | `cargo fmt --all --check`: Exit 0. `cargo clippy -p kb-mcp --all-targets --all-features --locked -- -D warnings`: Exit 0. `RUSTDOCFLAGS=-D warnings cargo doc -p kb-mcp --no-deps --locked`: Exit 0. `cargo test --workspace --no-fail-fast --locked`: Exit 0. `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`: Exit 0, 0 Zeilen `warning` oder `error`. |
| J45 | README | PASS | Alle Punkte vorhanden. Der Schalter ist nach ADR 0279 und 0284 beschrieben (README Z. 179: eigene Datei, `set_mcp_enabled`, kein Feld von `Settings`). Die Zeile `resource_busy` in der Fehlertabelle fehlt erwartungsgemäß bis Fassung 13 (N3). |
| J46 | BERICHT | PASS | Die Messtabelle hat J41-Zeilen (Pipe und In-Memory). Antrag 1 ist als erledigt mit ADR 0279 und 0284 markiert. RUSTSEC-2026-0650 ist richtig benannt, 0659 nur als Berichtigung und als eigene Meldung. „Abweichungen“ nennt den eigenen Kern mit ADR 0296. „Nicht geprüft“ ist vollständig. |
| J47 | Englische Bezeichner, deutsche Doku, keine Spuren | PASS | Suche nach BOM und CR in allen Dateien unter `kb-mcp/`: keine. Suche nach Hinweisen auf KI-Werkzeuge, Benutzer-, Temp- und Sitzungspfaden und dem Vornamen: keine. Der frühere Vorname in `tests/pipe.rs` ist jetzt `Testnutzer`. `missing_docs` ist `warn` und clippy mit `-D warnings` sauber. |
| J48 | `unsafe` nur im Modul, auch in Kommentaren | PASS | (a) `rg -n "\bunsafe\b" kb-mcp -g "*.rs"` trifft nur `src/pipe_security.rs` (14 Treffer: 13 Blöcke und 1 Doc-Zeile). `rg -n unsafe_code kb-mcp` trifft nur Z. 17, `rg -n undocumented_unsafe_blocks kb-mcp` nur Z. 18. Die Kommentarsuche ist mit `tests/source.rs` als Test festgehalten. G04 und G05 (das Wort in einem Kommentar von `tests/pipe.rs` bzw. `examples/mock_server.rs`) machen `j48_keyword_only_in_the_module` rot. (b) Ein `unsafe {}`-Block in `src/render.rs`, im Programm, in `tests/search.rs` und im Beispiel lässt clippy je mit „error: usage of an `unsafe` block“ scheitern (Exit 101). Ein entfernter `// SAFETY:` ergibt „error: unsafe block missing a safety comment“ und macht `j48_every_block_has_a_safety_comment…` rot. Die saubere Fassung hat Exit 0. (c) Zeilenprüfung, alle 13 Blöcke ohne Mangel: `CloseHandle` (nur aus erfolgreichem Open, einmal), `LocalFree` (nur nicht-null), `ConvertSidToStringSidW` (Ausgabe lokal, bei Fehler null), Lesen des UTF-16-Strings (Zählen bis NUL, Slice vor der Freigabe verworfen), `OpenProcessToken` (Token sofort in den Wächter), `GetTokenInformation` für die Größe (`needed==0` ist Fehler), `GetTokenInformation` für die Daten (Puffer aus `u64`, 8-Byte-ausgerichtet, ≥ needed, Rückgabe geprüft), Lesen von `TOKEN_USER.User.Sid` (Puffer lebt bis nach `sid_text`), `GetCurrentProcess` (Pseudo-Handle, nicht geschlossen), `ConvertStringSecurityDescriptorToSecurityDescriptorW` (NUL-terminiert, Wächter), `create_with_security_attributes_raw` (Deskriptor lebt bis nach dem Aufruf, der Kern übernimmt ihn), `GetNamedPipeServerProcessId` (geliehenes Handle, Rückgabe geprüft), `OpenProcess` (null geprüft, Wächter). Kein `unsafe fn`, kein `unsafe impl`, Modul nur unter `cfg(windows)`. (d) Genau die zwei Aufgaben. `pipe_security.rs` ist seit Durchgang 1 unverändert. |
| J49–J51 | Ressourcen | PASS | `tests/resources.rs` 6/6 grün. |
| J56 | Regressionstest RUSTSEC-2026-0650 | PASS | `j56_raw_value_payload_over_stdio` und `…_over_the_program` sind grün, in `-p kb-mcp` und im Workspace-Lauf. **Gegenprobe:** In Kopie 2 `kb-models/Cargo.toml` auf `=1.0.154` gesetzt, `cargo update -p serde_json --precise 1.0.154` („Downgrading serde_json v1.0.157 -> v1.0.154“), Beispiel und Programm neu gebaut. `cargo test -p kb-mcp --test stdio j56` ergibt `0 passed; 2 failed` („an answer instead of a crash“). Eigene Probe mit derselben Nutzlast (5 Schichten zu je 120 Listen, 1.645 Bytes): Mit 1.0.154 enden Beispiel und Programm mit `0xc00000fd` und „thread 'main' has overflowed its stack“. Mit 1.0.157 antworten beide `-32700`, danach `tools/list`, Code 0. Danach Lock und `kb-models/Cargo.toml` zurückgesetzt (`sha256sum -c` OK, Kopie 2 gleich Kopie 1). Dass die Features in den Dev-Abhängigkeiten gesetzt sind, steht im BERICHT und im README. |

### Festlegungen

- **F-J1 bis F-J7, F-J9 bis F-J13, F-J15 bis F-J17:** durch die Kriterien oben abgedeckt. Kein Widerspruch gefunden.
- **F-J8 (N1, ADR 0292): PASS.** `connection::serve` und `bridge::run` werten `BrokenPipe`, `ConnectionReset` und `ConnectionAborted` beim Schreiben als `Ending::ClientGone`. `serve_stdio` und `run_bridge` schreiben dann genau eine Zeile und geben `Ok` zurück. Die Reproduktion aus Durchgang 1 ergibt jetzt in 10 von 10 Läufen Code 0 statt Code 1, siehe J25. Mit G01 (`client_gone` immer falsch) ist das alte Verhalten zurück: `code Some(1)`, stderr „mock_server: Die Pipe wird gerade geschlossen. (os error 232)“ bzw. „ragoxide-mcp: connection to the client failed: BrokenPipe“.
- **F-J14:** erledigt durch ADR 0279 und 0284. README und BERICHT sind nachgezogen.

### Gegenproben

Alle Gegenproben liefen in Kopie 2 mit eigenem Target. Je Probe eine Stelle geändert, Beispiel und Programm ausdrücklich neu gebaut, Tests oder clippy laufen lassen und die Datei aus Kopie 1 zurückkopiert. Am Ende ist `diff -rq` zwischen den Kopien leer. Einzige Abweichung ist `app/gen` in Kopie 1, das der Bau der App erzeugt.

| Nr. | Bruch | Ergebnis |
|---|---|---|
| G01 | `client_gone` immer falsch | rot: `j25_end_of_connection_drops_the_streams`, `j25_example_…_closes_both`, `j25_program_…_closes_both` (Code 1) |
| G02 | `serve_stdio` ohne Zeile auf stderr | rot: `j25_example_…_closes_both` |
| G03 | `run_bridge` ohne Zeile auf stderr | rot: `j25_program_…_closes_both` |
| G04 | Das Wort `unsafe` in einem Kommentar von `tests/pipe.rs` | rot: `j48_keyword_only_in_the_module` |
| G05 | Das Wort `unsafe` in einem Kommentar von `examples/mock_server.rs` | rot: `j48_keyword_only_in_the_module` |
| G06 | ein `// SAFETY:` entfernt | rot: `j48_every_block_has_a_safety_comment…`, clippy „unsafe block missing a safety comment“ |
| G07 | DACL ohne `P`, dazu „Jeder“ lesend | rot: `j21_rights_of_the_pipe`, `j21_four_connections_share_the_queue_and_close_on_shutdown` |
| G08 | Verbindungsende wartet auf laufende Anfragen | rot: `j25_end_of_connection_drops_the_streams` |
| G09–G12 | `unsafe {}` in Bibliothek (`render.rs`), Programm, Test, Beispiel | clippy Exit 101: „usage of an `unsafe` block“ |
| G13 | `serde_json` 1.0.154 | rot: beide `j56_*` |
| sauber | Original | clippy Exit 0 |

Nicht wiederholt: `blocking_call` (J04), weil die Fremdlast nie unter 50 % lag, und die Gegenproben 1–23 des BERICHT.

### Prüfbefehle

| Befehl | Ergebnis |
|---|---|
| `cargo fmt --all --check` | Exit 0 |
| `cargo clippy -p kb-mcp --all-targets --all-features --locked -- -D warnings` | Exit 0 |
| `RUSTDOCFLAGS=-D warnings cargo doc -p kb-mcp --no-deps --locked` | Exit 0 |
| `cargo test -p kb-mcp --locked` | 81 bestanden, 0 fehlgeschlagen |
| `cargo test --workspace --no-fail-fast --locked` | Exit 0: 813 bestanden, 0 fehlgeschlagen, 3 ignoriert (nicht `kb-mcp`), 100 Testziele; 10:02–10:47 |
| `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings` | Exit 0, 0 Zeilen `warning` oder `error` |
| `cargo build --locked` | **NICHT GEPRÜFT:** wegen der Zeitgrenze abgebrochen (stand bei `lance` 14.0.2) |
| `cargo tree -p kb-mcp -e normal --locked` | ohne rmcp und ohne HTTP-Stack, siehe J03 |
| `cargo deny check` (0.22.3) | `advisories ok, bans ok, licenses ok, sources ok`, wie auf `main` e0cda35 |

### Messwerte mit Last

| Wert | Messung | Last |
|---|---|---|
| J04, 22 angeheftete Lastprozesse | je Kern 100 % (22/22, vor und nach den Läufen). Test 3/3 grün mit Vermerk, Fremdlast laut Test 99 %. Beste Runde 478, 447 und 390 ms; einzeln `ask` 442–465 ms, `get_document` 79–169 ms, `list_documents` 280–301 ms | 100 % |
| J04, Lauf ohne eigene Last | Vermerk „86 % > 50 %“, Lücke 47,96 ms; einzeln 38,1, 12,4 und 25,9 ms | 86 % (andere Agenten) |
| J04 bei höchstens 50 % | nicht erreicht, NICHT GEPRÜFT | – |
| J25, beide Pipes zu, Beispiel | 10/10 Code 0, 1 Zeile, 14,6–18,0 ms; dazu 2×30/30 | 66–91 % |
| J25, beide Pipes zu, Programm | 10/10 Code 0, 1 Zeile, 6,8–9,4 ms; dazu 2×30/30 | 66–91 % |
| J25 im Test | Beispiel 21,6–43,6 ms, Programm 5,9–22,4 ms, je 10/10 | 86–99 % |
| Programm-Ende nach stdin (eigene Probe über den Kanal) | 2,3 ms, Code 0 | hoch |

### Sicherheit

- **Pipe-Rechte:** Die DACL ist geschützt. Vollzugriff haben nur SYSTEM und der eigene Benutzer, auch bei vier Instanzen. Belegt durch eigenes Auslesen und G07. Eine Probe mit zweitem Konto war nicht möglich.
- **Besitzerprüfung:** Code unverändert seit Durchgang 1. Die Tests mit fremder SID sind grün. Das PID-Rennen ist wie in Durchgang 1 vernachlässigbar.
- **RUSTSEC-2026-0650:** Mit 1.0.157 ist der Fehler behoben und durch J56 abgesichert (G13 rot mit 1.0.154).
- **Meldungen und Protokoll:** stderr enthält bei Verbindungsende nur die feste Zeile ohne Inhalte. J31 und J32 sind grün.
- **Netz:** Code und Laufzeit sind sauber.

### Regressionen

- Workspace: 813 grün, 0 rot, 3 ignoriert (kb-store, kb-ingest und ein weiteres Paket, alle „measurement“ oder „child only“). Rote Tests, die schon vor diesem Diff rot waren, gibt es nicht. Der Diff macht keinen Test rot.
- Gegenüber `main` keine Änderung außerhalb von `kb-mcp/` und `Cargo.lock`. `cargo deny` liefert dasselbe Ergebnis wie auf `main`.

### Befunde

**Blocker**
- Keine.

**Kleinigkeiten**
- **K1 (J04):** Der Test wertet weiterhin die beste von bis zu drei Runden (Auslegung 1 des BERICHT). Die Spezifikation verlangt einen längsten Abstand von höchstens 50 ms, von Runden steht dort nichts. Seit ADR 0293 deckt die Lastregel den Fall ab, für den die Runden eingeführt wurden. Die Runden lockern die Zeitprüfung also nur noch bei geringer Last. Durchgang 1 hat das hingenommen. Ich werte es nicht als FAIL, nenne es aber als offene Frage.
- **K2:** Unter Fremdlast über 50 % kann J04 einen blockierenden Aufruf grundsätzlich nicht erkennen. Das ist die gewollte Folge von ADR 0293, CI-Läufe unter Last prüfen J04 also nur das Verhalten.
- **K3:** Die Zeile auf stderr beginnt auch beim Beispielserver mit `ragoxide-mcp:`. Das ist harmlos.

### Auslegungen

- **J28 und N3:** PASS mit Anmerkung. Der Teil zu `resource_busy` greift nach dem Wortlaut erst „nach dem Zusammenführen mit `kb-core` Fassung 13“. Das erschöpfende `match` erzwingt den Nachtrag.
- **J21:** `Get-Acl` unter PowerShell 5.1 findet keine Pipes. Die ACL habe ich in PowerShell über .NET gelesen, wie J21 es alternativ erlaubt.
- **J43 und J44:** CI-Anteile NICHT TESTBAR, weil nichts gepusht ist.

### Offene Fragen

- **K1:** Soll J04 nach ADR 0293 die Runden aufgeben und nur noch eine Messung werten?
- Mit `kb-core` Fassung 13: Nachtrag N3 (`ALL_KINDS`, `error_of`, Zeile im README) und erneute Prüfung von J28.

### Nicht geprüft

- **J04, Zeitgrenze bei höchstens 50 % Fremdlast, und die Gegenprobe `blocking_call`:** NICHT GEPRÜFT wegen der Zeitgrenze der Sitzung. Die Fremdlast anderer Agenten lag durchgehend über 50 %.
- **`cargo build --locked`:** NICHT GEPRÜFT, wegen der Zeitgrenze abgebrochen. Workspace-Test und Workspace-Clippy mit `--locked` sind grün.
- J38 und J39: Phase 2 (ADR 0213). Damit ist die Abnahme der Pakettabelle nur zur Hälfte geprüft.
- J21 mit zweitem Benutzerkonto: kein Konto vorhanden.
- CI-Lauf (J43, J44): nichts gepusht.
- Echte App, echte Modelle, macOS: nicht im Umfang von Phase 1 oder nicht verfügbar.
- Die Gegenproben 1–23 des BERICHT und M01–M21 aus Durchgang 1 habe ich nicht wiederholt. Der betroffene Code ist seit Durchgang 1 unverändert (`git diff 06aab5b fc3e70a` berührt nur `bridge.rs`, `connection.rs`, `diag.rs`, `lib.rs` und Tests).
- Aufräumen: Der eigene Prüfordner ist samt beider Kopien und Targets gelöscht. Keine eigenen Prozesse mehr. Worktree unverändert (`git status` leer, HEAD fc3e70a). Frei auf C: 85 GB.
