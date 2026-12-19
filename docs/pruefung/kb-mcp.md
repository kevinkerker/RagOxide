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
