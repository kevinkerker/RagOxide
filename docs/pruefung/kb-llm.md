---
feature: kb-llm
datum: 2026-11-27
commit: Branch paket-f-kb-llm, Basis bb7257b, Arbeit des Pakets uncommittet
spec: docs/abnahme-kb-llm.md
ergebnis: PASS (zweiter Durchgang 2026-11-27: F05, F46 und die Nacharbeit PASS, kein Blocker; CI, cargo deny und Windows-Proxy NICHT TESTBAR; erster Durchgang FAIL in F05 und F46)
---

Hinweis zur Übernahme: Die Berichte sind unverändert übernommen. Weggelassen ist je Durchgang nur der Anhang des Prüfers zum Aufräumen (Pfade seines Arbeitsordners), den er selbst als nicht zum Bericht gehörig gekennzeichnet hat.

# Prüfbericht kb-llm (Paket F, Antwortmodell)

- Datum: 2026-11-27
- Commit/Bereich: Worktree `paket-f-kb-llm`, Basis `main` bb7257b. Die Arbeit ist nicht committet (Diff gegen den Worktree plus die ungetrackten Dateien).
- Spezifikation: `docs/abnahme-kb-llm.md` (Fassung 2)
- Gesamtergebnis: **FAIL** (F05, F46)

## Erster Durchgang (2026-11-27)

### Gesamtergebnis

**FAIL.** 44 der 46 Kriterien sind PASS. Bei F03 und F41 ist je ein Teil NICHT TESTBAR.

Zwei Kriterien sind FAIL:
- **F05:** Der Prozessstart läuft synchron auf dem Executor-Thread. Der Test `the_executor_is_never_blocked` wird deshalb im ersten Lauf nach jedem frischen Bau rot (3 von 3) und gelegentlich auch in der vollen Suite (1 von 13). In der CI wird er wahrscheinlich rot.
- **F46:** Auch bestandene Testläufe hinterlassen ihre temporären Testordner.

Die Kernregeln sind sonst sauber umgesetzt. 20 meiner 23 Gegenproben werden gefangen.

### Kriterien

| ID | Kriterium | Ergebnis | Nachweis |
|---|---|---|---|
| F01 | Diff nur `kb-llm/` und `Cargo.lock` | PASS | `git status --porcelain` zeigt nur `M Cargo.lock`, `M kb-llm/Cargo.toml`, `M kb-llm/src/lib.rs` und `?? kb-llm/…`. `git diff -- Cargo.lock` hat 19 Zugänge: die Liste der Abhängigkeiten von `kb-llm` und den neuen Eintrag `win32job 2.1.0`. Dessen Abhängigkeiten `thiserror 1.0.69` und `windows` standen schon im Lock. Keine andere Version hat sich geändert. Der Bericht nennt das. |
| F02 | Aus dem Workspace nur `kb-core`, `mock` nur in dev | PASS | `kb-llm/Cargo.toml:11` und `:34`. `cargo tree -p kb-llm -e normal --depth 1` zeigt aus dem Workspace nur `kb-core`. |
| F03 | Feste Versionen, kein TLS, kein Proxy, Lizenzen | PASS, Teile NICHT TESTBAR | `reqwest =0.13.5` ohne Default-Features. `cargo tree -p kb-llm -e normal` enthält kein TLS-Crate. `no_proxy()` steht in `manager.rs:80`; in `reqwest` 0.13.5 setzt es `auto_sys_proxy = false` (`async_impl/client.rs:1436-1439`) und schaltet damit auch den Proxy aus den Windows-Einstellungen ab. Der Test `proxy_variables_are_ignored` ist grün, Gegenprobe G17 ist rot. Alle Lizenzen stehen in `allow` (`win32job`: MIT OR Apache-2.0). **NICHT TESTBAR:** der Windows-Proxy, weil sich das Setzen auf alle Programme des Benutzers auswirkt; `cargo deny` ist lokal nicht installiert und die CI lief nicht. Zu den Versionen siehe Offene Fragen. |
| F04 | Keine Modellnamen, Prüfsummen, Server-Version im Code | PASS | Die Wortsuche nach `gemma\|qwen\|gguf\|b12359\|huggingface\|unsloth` in `kb-llm/src` und die Suche nach 40- und 64-stelligen Hexfolgen finden nichts. |
| F05 | Executor wird nicht blockiert | **FAIL** | **Reproduktion:** `kb-llm` bauen oder nur neu linken (`touch kb-llm/src/lib.rs`), dann `lifecycle-*.exe --exact the_executor_is_never_blocked`. **Erwartet:** grün. **Tatsächlich:** im ersten Lauf nach dem Bau dreimal rot, mit `start: largest gap` 134, 156 und 218 ms; der zweite Lauf ist jeweils grün. In der vollen `lifecycle`-Suite des Originals war der Test in 1 von 13 Läufen rot (114,5 ms). **Ursache:** `ServerProcess::spawn` ruft `command.spawn()` synchron auf dem Executor-Thread auf (`server.rs:160`). Gemessen habe ich dafür allein 14 bis 24 ms und bei parallelen Starts bis 174 ms. Beim ersten Start einer neu gebauten Programmdatei sind es 130 bis 220 ms; die Ursache ist vermutlich die Virenprüfung. **Gegenexperiment:** Mit dem Start in `tokio::task::spawn_blocking` war der Test nach drei frischen Bauten 3 von 3 grün, die volle Suite ebenfalls. Kein `unsafe`, keine eigene Laufzeit: Die Suche nach `block_on`, `Runtime` und `block_in_place` in `src` findet nichts. |
| F06 | `description` und `lib.rs` ohne `TokenCounter` | PASS | Diff von `kb-llm/Cargo.toml:3` und `src/lib.rs:1-10`. |
| F07 | `check_level`: Kategorien, Drafter je Hardware-Stufe | PASS | Test `check_level_looks_only_at_the_files` ist grün: fehlende Datei, Ordner statt Datei, Drafter auf `Supported` nötig, sonst nicht. |
| F08 | Nur Metadaten, 3 Aufrufe ≤ 10 ms | PASS | Der Code nutzt nur `is_file` und `canonical_path` (`config.rs:112-135`). Mit den echten Modellen (Testdatei in einer Kopie) dauern 3 Aufrufe 0,76 bis 2,06 ms auf `Supported` und 0,07 bis 0,13 ms unter der Mindestanforderung. Danach läuft kein Server. |
| F09 | Kommandozeile, `LLAMA_*`, Host | PASS | `command_line_follows_f_f2`, `llama_variables_do_not_reach_the_server` und mit echtem Server `child_real_host_variable` sind grün. Gegenproben G11, G12 und G14 sind rot. |
| F10 | Strom in ≤ 100 ms, Phasen beim Laden | PASS | `generate_returns_before_the_model_is_loaded` ist grün. Gegenprobe G3 ist rot. |
| F11 | Ein Modell zur Zeit | PASS, Hinweis | `one_server_at_a_time` ist grün. Gegenprobe G9 (der Wechsel wartet nicht auf das Prozessende) wird aber nicht gefangen, siehe Vorschlag V2. |
| F12 | Wechsel wartet auf den Strom, nach Abbruch ≤ 1 s | PASS | `a_switch_waits_for_running_streams` ist grün. Gegenprobe G10 ist rot. |
| F13 | Fallen gelassener Start lädt weiter | PASS | `a_dropped_start_keeps_loading` ist grün. |
| F14 | Gescheiterter Start: Meldung, kein Prozess, neuer Versuch | PASS, Hinweis | `failed_starts_are_reported_and_retried` ist grün. Die Grenze von 4 KiB deckt kein Integrationstest ab (Gegenprobe G19 nicht gefangen, Vorschlag V3). |
| F15 | Belegter Port wird ersetzt | PASS | `a_taken_port_is_replaced` und `a_foreign_server_on_the_port_is_not_used` sind grün. Gegenprobe G18 ist rot. |
| F16 | Zählen über `/tokenize` | PASS | Ersatzserver grün. Echter Server: fünf Texte ergeben `[11, 23, 31, 26, 18]`, gleich der direkten Antwort von `/tokenize`, mit und ohne Drafter. |
| F17 | Zählen wartet nicht auf die Antwort | PASS | Ersatzserver unter 500 ms. Echter Server: `count_tokens during an answer: 2.5231ms`. Eine nicht nutzbare Stufe startet nichts. |
| F18 | Gültige Folgen | PASS | `every_complete_generation_is_valid` ist grün. Echter Server: E2B mit und ohne Drafter, E4B und 12B gültig. |
| F19 | `ReadingSources` immer, Fortschritt | PASS | Beide `reading_sources_*`-Tests sind grün. Gegenprobe G4 ist rot. |
| F20 | `Writing` vor dem verborgenen Token | PASS | `writing_comes_before_hidden_reasoning` ist grün. Gegenprobe G5 ist rot. Der echte Server sendet kein `reasoning_content`. |
| F21 | Text in Bytestücken, U+FFFD, E4B wortgleich | PASS | `text_survives_split_bytes` ist grün. Echter Server: `E4B streamed text equals the text without stream (294 chars)`, kein U+FFFD. |
| F22 | Body unverändert, `max_tokens` 5 | PASS | `the_request_carries_the_messages_unchanged` ist grün. Der echte Test zählt per Nachtokenisierung „Artikel 1 des Grund“ = 5. Meine direkte Abfrage mit denselben Schaltern ergab `usage.completion_tokens` 5, bei `max_tokens` 1 entsprechend 1. |
| F23 | Prüfung vor dem Strom | PASS | `invalid_requests_fail_before_the_stream` und der Einheitentest sind grün. |
| F24 | Prompt über dem Kontext | PASS | Ersatzserver grün. Echter Server: „the prompt has 1018 tokens and does not fit the context of 512 tokens“. Gegenprobe G20 ist rot. |
| F25 | Abbruch in jeder Phase | PASS, Hinweis | `cancel_ends_the_stream_in_every_phase` ist grün. Gegenprobe G6 ist rot. Hinweis: Beim Warten auf einen belegten Server prüft der Test das Schließen der Verbindung nur innerhalb von 2 s statt 1 s. |
| F26 | Fallenlassen schließt die Verbindung | PASS | `dropping_the_stream_closes_the_connection` ist grün. Gegenprobe G7 ist rot. |
| F27 | Nächste Anfrage nach Abbruch beim Lesen | PASS | Ersatzserver grün. Echter Server mit 3.313 Token, Abbruch 1,5 s nach der ersten Meldung: erstes `ReadingSources` nach 3,4 bis 5,5 ms, erster Fortschritt bei E2B nach 7,38 s, bei E4B nach 32,42 s und bei 12B nach 8,95 s. Fremdlast im Mittel 57 %. |
| F28 | Absturz im Strom | PASS | Ersatzserver grün, Gegenprobe G8 rot. Echter Server: `taskkill /F` beendet den Strom nach 0,906 s mit `Err(Generator)`; der Neustart meldet `StartingModel`. |
| F29 | Absturz zwischen Aufrufen | PASS, Hinweis | `a_server_that_ended_between_calls_is_restarted` ist grün. Zum Zeitfenster siehe Vorschlag V5. |
| F30 | Kein Prozess bleibt liegen | PASS | Nach dem Freigeben endet der Server nach 0,88 s, nach einem harten Abbruch nach 0,61 bis 1,01 s. Gegenprobe G21 ist rot: Ohne Kill-on-Close überlebte der Server den harten Abbruch. `tasklist \| grep -ciE "llama-server\|fake-server"` ergab nach jedem Lauf 0. |
| F31 | Kein Konsolenfenster | PASS | `server.rs:153-157`. Ein Startprogramm ohne Konsole (GUI-Subsystem) startete den echten Server; die Liste der sichtbaren Fenster davor und danach zeigt kein neues Fenster des Servers. **Gegenprobe** ohne `creation_flags`: ein neues sichtbares Terminalfenster mit dem Pfad des Servers als Titel. |
| F32 | Pipes laufen nicht voll | PASS | `a_flood_on_the_error_output_does_not_block` ist grün. Gegenprobe G22 ist rot (Zeitlimit 60 s). Kein Schreiben auf die Platte in `src` (Suche nach `fs::write`, `File::create`, `OpenOptions`). |
| F33 | Nur 127.0.0.1, Schlüssel, `/slots`, keine Weboberfläche | PASS | `real_server_is_closed_to_others` ist grün. Mein Mitschnitt sah zehn lauschende Ports von `llama-server`, alle auf `127.0.0.1`. |
| F34 | Nur Verbindungen auf der eigenen Maschine | PASS | Eigener Mitschnitt mit `Get-NetTCPConnection` alle rund 200 ms während beider `cargo test -p kb-llm` (42 und 140 Stichproben mit Testprozessen): 0 Verbindungen außerhalb von 127.0.0.1/::1, ungebundene Sockets ausgenommen. Der NetWatch der echten Tests ergab dreimal `[]`. |
| F35 | Keine Nachrichteninhalte in Fehlern | PASS | `error_messages_never_quote_the_messages` ist grün. `protocol.rs:69-112` nennt nur Status, Typ und Zahlen. |
| F36 | Leerlauf | PASS | `idle_models_of_the_large_levels_are_unloaded` ist grün. Gegenproben G15 und G16 sind rot. |
| F37 | Vergleich mit dem Mock | PASS, Hinweis | Beide Tests in `mock_comparison.rs` sind grün. `README.md:151` behauptet aber etwas Falsches, siehe Vorschlag V4. |
| F38 | Messprotokoll und Messprogramm | PASS | Das Protokoll ist vollständig (`README.md:156-185`). `cargo run --release -p kb-llm --example measure -- 8 fast` lief erneut durch (Fremdlast 33 bis 42 %): Laden 2,83/2,63 s ohne und 3,59/3,75 s mit Drafter; erster Text 3,49 s bei 881 und 10,27 s bei 3.313 Token; 21,2 und 15,6 Token/s; Nachlauf 5,92 s beim Lesen und 0,15 s beim Schreiben; 2,96/1,66 GB nach dem Laden. |
| F39 | CI-Tests mit Ersatzserver | PASS | Ohne Variablen sind 64 Tests grün, die echten Tests melden „übersprungen“. |
| F40 | Prüfsummen, „übersprungen“ | PASS | Ein falscher `llama-server.exe` in einem Ersatzordner lässt den Test rot werden: „… does not match models.toml: SHA-256 …“. Ist nur eine Variable gesetzt, kommt „übersprungen, RAGOXIDE_TEST_APP_MODELS_DIR ist nicht gesetzt“. Mit beiden laufen alle drei Stufen. |
| F41 | fmt, clippy, test, doc, Workspace, CI | PASS lokal, CI NICHT TESTBAR | Alle Befehle unten ohne Fehler. Die CI lief nicht (kein Push); nach F05 ist dort ein rotes Ergebnis wahrscheinlich. |
| F42 | Tests und Gegenproben | PASS, Hinweise | Der Bericht führt 15 Gegenproben auf. Von meinen 23 sind 20 rot, 3 bleiben grün (G1b, G9, G19). Alle Regeln laufen über die Methoden des Traits. |
| F43 | Robustheit | PASS | `robust_against_invalid_answers_and_odd_input` ist grün. 100 Aufrufe: Handles 122 → 122 und 124 → 124, Threads 9 → 6 bis 8. |
| F44 | README | PASS | Alle geforderten Abschnitte sind da, einschließlich der Begründung für `cache_prompt` und des fehlenden Zeitlimits beim Laden (steht auch in `docs/todo.md:100`). |
| F45 | Bericht | PASS | Alle Pflichtteile sind da; Kleinigkeiten K1 und K2. |
| F46 | Sprache, Doku, Pfade, Kodierung, Testordner | **FAIL** | **Reproduktion:** Anzahl von `%TEMP%\kb-llm-test-*` zählen, dann je zweimal `streams-*.exe`, `start_and_requests-*.exe`, `mock_comparison-*.exe` und `lifecycle-*.exe` laufen lassen (alle grün) und neu zählen. **Erwartet:** gleiche Anzahl. **Tatsächlich:** 81 vorher, 84 nachher. Zurück bleiben Ordner mit `models/fake-records/instance.lock`, `starts.jsonl` und `requests.jsonl`. Von den Läufen des Baus am 2026-11-23 liegen noch 67 solcher Ordner da. **Ursache:** Am Ende eines Tests läuft der Ersatzserver noch, weil `Drop` ihn ohne Warten beendet. Er hält `instance.lock` ohne Freigabe (`fake-server/main.rs:142-152`). `TempDir` kann den Ordner deshalb nicht entfernen und schweigt darüber. Der Rest von F46 ist erfüllt: englische Bezeichner und Kommentare, deutsche Doku, `missing_docs` und Rustdoc ohne Warnung, UTF-8 ohne BOM mit LF, keine Benutzer- oder Temp-Pfade (siehe auch K3). |

### Diff und Umfang

- **Geändert:** `Cargo.lock`, `kb-llm/Cargo.toml` und `kb-llm/src/lib.rs`.
- **Neu:** `kb-llm/{BERICHT.md, README.md, examples/measure.rs, fake-server/main.rs}`, `src/{config,generator,manager,protocol,server,sse,tail}.rs` sowie `tests/{lifecycle,mock_comparison,real_server,start_and_requests,streams}.rs` und `tests/common/{mod,real}.rs`.
- Ich habe alle Dateien vollständig gelesen.
- **Sicherheit im Code:**
  - Host fest auf 127.0.0.1 (`server.rs:61-62`).
  - Schlüssel aus 32 Zufallsbytes je Start (`server.rs:86-90`).
  - `LLAMA_*`-Variablen werden ohne Rücksicht auf Groß- und Kleinschreibung entfernt (`server.rs:144-152`).
  - Fehler von `reqwest` werden verworfen (`Err(_)`), so dass weder URL noch Header in Meldungen gelangen.
  - Die Fehlerausgabe des Servers wird nur aus einem Start zitiert, der noch keinen Prompt hatte (`manager.rs:457-463`).
- **Unaufgeforderte Extras:** `LlamaGenerator::loaded_level()` und `server_pid()` als öffentliche Diagnose. Tests und Messprogramm brauchen sie; sie sind klein und dokumentiert. Die Bestätigung des Schlüssels nach `/health` setzt die Festlegung des Projektmanagers um.

### Sicherheit

- Der Server lauscht nur auf 127.0.0.1. Ohne oder mit falschem Schlüssel antworten `/v1/chat/completions`, `/tokenize`, `/completion` und `/apply-template` mit 401. `/slots` ist abgeschaltet, `/` gibt 404. Nachweis: echter Server, F33.
- Weder Schlüssel noch Prompt stehen in Fehlermeldungen (Tests zu F14 und F35, Code wie oben).
- Ein Proxy wird nicht genutzt (G17), TLS ist nicht eingebunden.
- Bekannt und im README genannt: Prozesse desselben Benutzers können den Schlüssel aus der Kommandozeile lesen.
- Kein Befund zu Daten fremder Nutzer: Es gibt nur einen lokalen Nutzer.

### Gegenproben

Alle Mutationen liefen in einer Kopie außerhalb des Worktrees. Jede Datei wurde danach zurückgesetzt und per SHA-256 verglichen (vorher gleich nachher).

**Endkontrolle:** Die 551 Dateien des Worktrees sind byte-gleich mit dem Stand vor der Prüfung (`sha256sum` vorher und nachher), `git status` ist unverändert, der Index ist leer.

| # | Regel | Mutation | Test | Ergebnis |
|---|---|---|---|---|
| G1 | Executor | blockierendes Sleep von 300 ms im Abfragen von `/health` | `the_executor_is_never_blocked` | rot (start 303,8 ms) |
| G1b | Executor | blockierendes Sleep von 50 ms je Abfrage | dto. | **grün, nicht gefangen** |
| G2 | Executor | `Drop` blockiert 300 ms | dto. | rot (drop 301,5 und 301,9 ms) |
| G3 | `StartingModel` nur beim Laden | vor jedem `acquire` senden | `generate_returns_before_the_model_is_loaded` | rot |
| G4 | `ReadingSources` immer | erstes `ReadingSources` entfernt | `reading_sources_with_and_without_progress` | rot |
| G5 | `Writing` vor verborgenem Token | `Writing` nur bei `content` | `writing_comes_before_hidden_reasoning` | rot |
| G6 | Abbruch gegen das Token | Token im Strom nicht abgefragt | `cancel_ends_the_stream_in_every_phase` | rot (`Generator` statt `Cancelled`) |
| G7 | Abbruch der Anfrage | `Drop` bricht die Task nicht ab | `dropping_the_stream_closes_the_connection` | rot |
| G8 | `Err(Generator)` als letztes Element nach Absturz | Verbindungsabbruch als normales Ende | `a_crash_ends_the_stream_and_the_next_call_restarts` | rot |
| G9 | Ein Server zur Zeit | Wechsel ruft `kill()` statt `stop().await` | `one_server_at_a_time` | **grün in 6 von 6 Läufen, nicht gefangen** |
| G10 | Wechsel wartet auf laufende Ströme | Stopp trotz Nutzung | `a_switch_waits_for_running_streams` | rot |
| G11 | Drafter je Hardware-Stufe | Drafter-Schalter nie | `command_line_follows_f_f2` | rot |
| G12 | Host | `0.0.0.0` | dto. | rot |
| G13 | Schlüssel | falscher Schlüssel in `count_tokens` | `count_tokens_uses_tokenize_without_special_tokens` | rot |
| G14 | `LLAMA_*` | nicht entfernt | `llama_variables_do_not_reach_the_server` | rot |
| G15 | Leerlauf: `Fast` bleibt | `Fast` wird auch entladen | `idle_models_of_the_large_levels_are_unloaded` | rot |
| G16 | Leerlauf: große Stufen | nie entladen | dto. | rot |
| G17 | Kein Proxy | `no_proxy()` entfernt | `proxy_variables_are_ignored` | rot (hängt länger als 120 s) |
| G18 | Fremder Server auf dem Port | Bestätigung des Schlüssels immer gültig | `a_foreign_server_on_the_port_is_not_used` | rot |
| G19 | Fehlerausgabe höchstens 4 KiB | 1 MiB | `quoted_error_output_is_limited` | **grün, nicht gefangen** |
| G20 | Kontext ergibt `InvalidInput` | nie | `a_prompt_over_the_context_is_invalid_input` | rot |
| G21 | Job-Objekt | ohne Kill-on-Close | `a_hard_kill_of_the_app_ends_the_server` | rot: Der Server überlebte den harten Abbruch; ich habe ihn danach beendet |
| G22 | Pipes werden gelesen | Fehlerausgabe nicht gelesen | `a_flood_on_the_error_output_does_not_block` | rot (60 s) |
| G23 | Kein Fenster (F31) | `creation_flags` entfernt | Startprogramm ohne Konsole | sichtbares Konsolenfenster |

### Prüfbefehle mit Zahlen

Alle im Worktree mit `CARGO_BUILD_JOBS=6`.

| Befehl | Ergebnis |
|---|---|
| `cargo fmt --all --check` | Exit 0 |
| `cargo clippy -p kb-llm --all-targets --all-features -- -D warnings` | Exit 0 |
| `cargo test -p kb-llm` ohne Variablen | 64 grün (Einheitentests 15, `lifecycle` 13, `mock_comparison` 2, `real_server` 7 übersprungen, `start_and_requests` 15, `streams` 12), 1:18 min |
| `cargo test -p kb-llm` mit beiden Variablen | 64 grün, `real_server` 7 grün in 367 s, gesamt 7:27 min |
| `RUSTDOCFLAGS=-D warnings cargo doc -p kb-llm --no-deps` | Exit 0 |
| `cargo clippy --workspace --all-targets --all-features -- -D warnings` | Exit 0 |
| `cargo test --workspace --no-fail-fast` | Exit 0: 557 grün, 0 rot, 3 ignoriert, 4:29 min. `kb-parse` `a67_…` ist dabei grün. |
| `tasklist` am Ende | 0 `llama-server`, 0 Ersatzserver |

**Fremdlast durch den parallelen Bau von Paket C:**
- Zeitweise 4 bis 10 `rustc`-Prozesse, CPU-Last 70 bis 100 %.
- Während der echten Tests liefen Tests von Paket C mit (Mittel 57 %, Spitze 100 %).
- Während des Workspace-Laufs lief es in 8 von 11 Stichproben mit (Mittel 47 %, Spitze 77 %).

### Zeitabhängige Tests (`the_executor_is_never_blocked`, Grenze 100 ms in `lifecycle.rs:80`)

| Lauf | Ergebnis | Größte Lücke (instrumentierte Kopie) |
|---|---|---|
| allein, 10 Läufe, Last 5 bis 34 % | 10 von 10 grün | start 17,8 bis 71,0 ms; stream, switch und drop 16 bis 26 ms |
| allein unter künstlicher Last (30 Endlosschleifen, 100 %) | 3 von 3 grün | start 59,3, 95,3 und 20,9 ms |
| allein unter Baulast von Paket C (88 bis 100 %) | 3 von 3 grün | – |
| volle `lifecycle`-Suite (13 Tests parallel), Original | 13 Läufe, 1-mal rot (start 114,5 ms) | instrumentiert 1 von 3 rot (143 ms) |
| erster Lauf nach frischem Bau | 3 von 3 rot (134, 156, 218 ms); zweiter Lauf jeweils grün | – |

- In einem der 13 Suite-Läufe war zusätzlich ein Test mit Kindprozess rot. Die Ausgabe habe ich nicht erfasst; neun weitere Einzelläufe der drei Kindprozess-Tests waren grün.
- **Ursache:** Der synchrone `CreateProcess` in `server.rs:160` braucht allein 14 bis 24 ms. In der Suite waren es bei 31 Starts bis 174 ms, beim ersten Start einer neu gebauten Programmdatei 130 bis 220 ms.
- **Kann der Test in der CI kippen?** Ja, wahrscheinlich: Die CI baut immer frisch, und `lifecycle` ist die erste Integrations-Testdatei, die den Ersatzserver startet; dort starten mehrere Tests gleichzeitig. Ob auf `windows-latest` eine Echtzeit-Virenprüfung läuft, konnte ich nicht prüfen.
- **Gegenprobe:** Ein blockierender Aufruf auf dem Executor-Thread macht den Test rot (G1: 303,8 ms; G2: 301 ms). Blockierungen unter 100 ms je Aufruf bleiben unerkannt (G1b).
- `kb-parse` `a67_…`: im Workspace-Lauf grün; gehört nicht zu F.

**Vorschlag für eine robuste Form**, die einen blockierten Executor weiter sicher erkennt:
1. **Code:** Prozessstart und Zuordnung zum Job-Objekt in `tokio::task::spawn_blocking` verlegen. Experimentell geprüft: drei frische Bauten 3 von 3 grün, volle Suite grün.
2. **Test, asynchrone Phasen:** Statt der größten Einzellücke den Anteil der Ticks je Phase messen, mindestens 50 % von Phasendauer geteilt durch Tick-Periode. Die Phasen so lang anlegen, dass eine blockierende Umsetzung mindestens 1 s blockiert, etwa `load_ms` 2000 und Verzögerungen je Stück von 500 ms. Einzelne Ausreißer des Schedulers (bis rund 100 ms) kosten dann nur wenige Ticks, eine echte Blockierung kostet fast alle.
3. **Test, synchrone Teile:** `drop(generator)` und die Rückkehr von `generate` direkt mit `Instant` messen, Grenze etwa 50 ms. Das fängt G2 sicher und ist unabhängig vom Scheduler.
4. **Kein Wiederholen bei Rot:** Das würde echte Blockierungen verdecken.

### Blocker, Vorschläge, Kleinigkeiten

**Blocker**
- **B1 (F05):** Synchroner Prozessstart auf dem Executor-Thread; der Test ist im ersten Lauf nach jedem Bau rot. Abhilfe: Punkt 1 oben, und den Test robuster machen.
- **B2 (F46):** Testordner bleiben liegen. Abhilfe: `Setup` wartet in `Drop` vor dem Entfernen auf das Ende aller aufgezeichneten Prozesse (`wait_none_alive`), oder die Tests warten nach dem Freigeben auf das Prozessende.

**Vorschläge**
- **V1:** Robuste Form des Executor-Tests, siehe oben.
- **V2 (F11):** G9 wird nicht gefangen: Die Sperrdatei sieht eine Überlappung nur, wenn sie länger dauert als der Start des neuen Prozesses. Ein Test, der den Zeitpunkt des Prozessendes des alten Servers mit dem Start des neuen vergleicht, würde den Fehler fangen.
- **V3 (F14):** Der Ersatzserver sollte vor `exit_during_load` mehr als 4 KiB auf die Fehlerausgabe schreiben, und der Test sollte prüfen, dass höchstens 4 KiB zitiert werden (G19).
- **V4 (F37):** Ein schon ausgelöstes Token startet trotzdem einen Server: 11 von 20 Läufen in einer Testdatei der Kopie. Ursache ist `select!` ohne `biased` in `generator.rs:153-158`. Damit stimmt `README.md:151` („startet bei einem schon ausgelösten Token nichts“) nicht. Entweder `is_cancelled()` vor `acquire` prüfen bzw. `biased` mit dem Token zuerst, oder das README berichtigen. Der Vertrag verbietet den Start nicht.
- **V5 (F29):** Der Exit-Status wird erst gesetzt, nachdem bis zu 500 ms auf die Pipe-Leser gewartet wurde (`server.rs:197-205`). Ein Aufruf in diesem Fenster bekommt einen toten Server und `Err(Generator)` statt eines Neustarts. Abhilfe: Status vorher setzen oder bei abgewiesener Verbindung einmal mit neuer Nutzung wiederholen.

**Kleinigkeiten**
- **K1:** `BERICHT.md:3` nennt als Basis `main` 7513187; die Basis des Worktrees ist bb7257b.
- **K2:** Der Bericht führt die Workspace-Läufe als nicht ausgeführt (F41 „teilweise“). Diese Prüfung hat sie grün nachgeholt.
- **K3:** „Agent“ steht in `README.md:164` und in `BERICHT.md:124, 180, 181, 191` als Beschreibung der Fremdlast. Das ist Projektwortschatz, im README als Produktdoku aber entbehrlich.
- **K4 (F25):** Beim Warten auf einen belegten Server ist das Schließen der Verbindung nur mit 2 s statt 1 s geprüft.
- **K5 (F22):** Der echte Test zählt durch Nachtokenisieren statt über `usage.completion_tokens`. Meine direkte Abfrage bestätigt 5.
- **K6 (F27):** E2B wartete hier 7,38 s, mehr als die 6,3 s aus ADR 0101, bei 57 % Fremdlast. Der Bericht nennt 4,9 bis 6,5 s.

### Regressionen

- **Workspace:** 557 grün, 0 rot, 3 ignoriert. Vorher rote Tests gab es in diesem Lauf keine. Der gemeldete Fehler in `kb-parse` `a67_…` trat nicht auf; er hängt ohnehin nicht von diesem Diff ab.
- **`kb-llm`:** 64 grün, mit und ohne Variablen, bis auf die zeitabhängigen Fälle oben.

### Nicht geprüft

- CI auf `windows-latest`: kein Push.
- `cargo deny check` und der Pflegestatus der Abhängigkeiten: nicht installiert, keine Advisory-Datenbank lokal.
- Proxy aus den Windows-Einstellungen: Das Setzen hätte alle Programme des Benutzers betroffen. Belegt nur über den Code und die Quelle von `reqwest`.
- Speicherdruck und kalter Start: Leeren des Datei-Caches braucht Adminrechte; außerhalb des Umfangs bzw. Referenzgerät.
- Das Ausweichmodell `qwen3.5-4b`: wird nie gewählt.
- Messprotokoll: nur Stufe Schnell wiederholt, und unter Fremdlast.
- F34: Stichproben alle rund 200 ms; sehr kurze Verbindungen können fehlen.
- F31: per Fensteraufzählung geprüft, nicht mit eigenem Auge.
- Der einmal rote Kindprozess-Test in der Suite: Ausgabe nicht erfasst, nicht reproduziert.

### Offene Fragen

- **F03 „feste Version“:** `futures`, `serde`, `serde_json` und `tokio-util` kommen per `workspace = true` mit Caret-Version aus dem Wurzel-`Cargo.toml` und sind nur über den Lock fest. Die Abnahmen von `kb-ingest` und `kb-models` verlangen ausdrücklich `=x.y.z`. Gilt das auch hier?
- **F05:** Ich habe FAIL vergeben, weil der gelieferte Test selbst reproduzierbar rot wird und der Code tatsächlich 15 bis 220 ms auf dem Executor-Thread blockiert. Hält der Projektmanager kurze synchrone Systemaufrufe für zulässig, bleibt der Test für die CI trotzdem zu ändern.

# Prüfbericht Paket F (kb-llm), zweiter Durchgang

## Zweiter Durchgang (2026-11-27)

- Gegenstand: Worktree `paket-f-kb-llm`, Basis `main` bb7257b, nicht committet. Spezifikation `docs/abnahme-kb-llm.md` (Fassung 2). Festlegungen des Projektmanagers zu F03 und F05 sind berücksichtigt.
- Ein Nutzungslimit hat die Prüfung nach den Gegenproben G19, V4 und V5 unterbrochen. Danach habe ich den Stand geprüft: Worktree und Kopie byte-gleich (551 Dateien, SHA-256), kein `llama-server` und kein Ersatzserver aktiv. Unter `%TEMP%` lag 1 Ordner `kb-llm-test-*`, der Rest meiner eigenen Gegenprobe B2 (siehe unten).

### Gesamtergebnis

**PASS.** F05 und F46 sind jetzt erfüllt. Die Nacharbeit zu V2 bis V5 und K1 bis K4 ist umgesetzt, und jede ihrer Gegenproben fängt den Fehler. Die Gegenprobe des Bau-Agenten, die nicht gefangen wird, nämlich der Prozessstart wieder auf dem Executor-Thread, wird auch nach einem frischen Bau nicht gefangen. Das ist kein Verstoß gegen F05, weil der Code die Regel einhält. Ein gezielter Test wäre aber sinnvoll, siehe V6. Weiterhin NICHT TESTBAR sind die CI, `cargo deny` und der Proxy aus den Windows-Einstellungen.

### Befunde des ersten Durchgangs und ihr Stand

| Befund | Stand | Nachweis |
|---|---|---|
| B1 (F05) | behoben | `server.rs:140-154`: Port, Schlüssel, `CreateProcess` und Job-Objekt laufen in `spawn_blocking` (`spawn_process`, `:346-389`). Die Metadaten der Dateien werden ebenfalls im Blocking-Pool gelesen (`manager.rs:425-431`, `generator.rs:79-84`). Auf dem Executor bleiben nur `start_kill` (TerminateProcess, wartet nicht) und das Schließen des Job-Handles. In `src` gibt es kein `block_on`, kein `block_in_place`, keine eigene Laufzeit und kein `unsafe`. |
| B2 (F46) | behoben | `tests/common/mod.rs:216-235`: `Setup::drop` wartet bis zu 20 s auf das Ende aller aufgezeichneten Ersatzserver, auch fremder, und entfernt den Ordner dann mit Wiederholung. Zählung siehe F46. |
| V1 (robuster Executor-Test) | umgesetzt | Je Phase wird der Anteil der Ticks (≥ 50 %) und der Anteil der Stall-Zeit (≤ 25 %) gemessen; `generate` und `drop` direkt (≤ 50 ms). Kein Wiederholen. |
| V2 (F11, G9) | umgesetzt | `the_old_server_ends_before_the_new_one_starts`, fängt G9 (siehe unten) |
| V3 (F14, G19) | umgesetzt | `quoted_error_output_is_limited`, fängt G19 |
| V4 (F37) | umgesetzt | `generator.rs:165-171`: `select!` mit `biased`, das Token zuerst. `a_token_cancelled_before_starts_no_server` fängt die Mutation, und `README.md:153` stimmt jetzt. |
| V5 (F29) | umgesetzt | `server.rs:190-201`: Der Exit wird vor dem Leeren der Pipes gemeldet; `final_stderr_tail` wartet auf das Leeren. Der neue Test fängt die Mutation. |
| K1 | behoben | `BERICHT.md:3` nennt bb7257b |
| K2 | behoben | Die Workspace-Läufe stehen im Bericht |
| K3 | behoben | Die Suche nach „Agent“ in `kb-llm/` findet nichts |
| K4 (F25) | behoben | `streams.rs:319-324` prüft das Schließen der wartenden Verbindung innerhalb von 1 s |
| Offene Frage F03 | entschieden (Projektmanager) | `workspace = true` gilt über `Cargo.lock` als fest |
| Offene Frage F05 | entschieden (Projektmanager) | Kurze synchrone Systemaufrufe sind nicht zulässig. Der Code hält das für die blockierenden Aufrufe ein, siehe K7 zu TerminateProcess. |

### Kriterien

| ID | Kriterium | Ergebnis | Nachweis |
|---|---|---|---|
| F05 | Executor wird nicht blockiert | PASS, Hinweis V6 | **Erster Lauf nach frischem Bau**, dreimal `touch kb-llm/src/lib.rs`, dann `lifecycle-*.exe --exact the_executor_is_never_blocked --nocapture`: 3 von 3 grün. Tick-Anteil 0,98 bis 1,26, Stall 0,00, `generate` 288 bis 332 µs, `drop` 3,7 bis 5,2 µs. Ersatzserver und Testprogramm wurden jeweils neu gelinkt. **Volle `lifecycle`-Suite** 10-mal: 10 von 10 grün (15 von 15 Tests, je 62 bis 67 s). Stall in allen Phasen 0,00, `generate` 0,48 bis 3,5 ms. **Unter künstlicher Last** (30 Endlosschleifen auf 22 logischen CPUs, Last 100 %): 5 von 5 grün. Tick-Anteil ≥ 1,02, Stall höchstens 0,05, `generate` bis 19,5 ms. Auffällig dabei: Diese Läufe dauerten 55 bis 305 s statt 9 s (K8). Gegenproben G1, G1b und G2 sind rot. |
| F46 | Sprache, Doku, Pfade, Kodierung, Testordner | PASS | **Zählung** von `%TEMP%\kb-llm-test-*`: 0 vor und 0 nach zwei vollen `cargo test -p kb-llm` ohne Variablen. Auch nach dem Lauf mit Variablen und nach allen Läufen der Gegenproben bleibt es bei 0, darunter Tests, die mit Panic rot wurden. Ausgenommen ist der eine Ordner aus der Gegenprobe B2. **Gegenprobe B2:** `Setup::drop` ohne Warten ergibt 0 → 1 nach einem Lauf aller vier Testdateien mit Ersatzserver; die Zählung erkennt den Fehler also. Keine Datei unter `kb-llm/` hat BOM oder CR. Die Suche nach Werkzeug-, Benutzer- und Temp-Pfaden findet nichts. |
| F11 | Ein Modell zur Zeit, alter Prozess vor neuem beendet | PASS, Hinweis | `one_server_at_a_time` ist in allen 12 Suite-Läufen grün. `the_old_server_ends_before_the_new_one_starts` ist in 23 von 23 Läufen grün (10 in der Suite, 10 allein, 3 unter künstlicher Last). G9 ist 6 von 6 rot. Zur Stabilität siehe Prüfpunkt 4 und V7. |
| F14 | Gescheiterter Start, höchstens 4 KiB Fehlerausgabe | PASS | `failed_starts_are_reported_and_retried` und `quoted_error_output_is_limited` sind grün. Mit der Grenze 1 MiB (G19) ist der Test rot: „22986 bytes quoted“. |
| F25 | Abbruch in jeder Phase | PASS | `cancel_ends_the_stream_in_every_phase` ist grün und prüft jetzt auch beim wartenden Server das Schließen innerhalb von 1 s. `a_token_cancelled_before_starts_no_server` ist grün. Ohne `biased` (V4) ist er 3 von 3 rot („1 starts“). |
| F29 | Absturz zwischen Aufrufen | PASS | `a_server_that_ended_between_calls_is_restarted` und `the_end_of_the_server_is_known_before_its_pipes_close` sind grün. Mit dem Exit erst nach dem Leeren der Pipes (V5) ist der neue Test 2 von 2 rot (`lifecycle.rs:432`, `count_tokens` scheitert). Der alte Test bleibt unter dieser Mutation grün; erst der neue fängt sie. |
| F37 | Vergleich mit dem Mock | PASS | Beide Tests in `mock_comparison.rs` sind in allen Läufen grün. `README.md:153` („startet bei einem schon ausgelösten Token nichts“) ist jetzt durch V4 belegt. |
| F03 | Abhängigkeiten, kein Proxy | PASS, Teile NICHT TESTBAR | Versionen nach der Festlegung des Projektmanagers. `proxy_variables_are_ignored` ist grün. Der Windows-Proxy und `cargo deny` bleiben NICHT TESTBAR (Gründe wie im ersten Durchgang). |
| F10 | Strom in ≤ 100 ms | PASS | `generate_returns_before_the_model_is_loaded` ist grün, obwohl `generate` jetzt erst über `spawn_blocking` prüft. Das direkt gemessene `generate` dauert 0,3 bis 3,5 ms, unter Last bis 19,5 ms. |
| F23 | Prüfung vor dem Strom | PASS | `invalid_requests_fail_before_the_stream` und der Einheitentest sind grün. Die Reihenfolge ist Stufenprüfung (im Blocking-Pool), dann `validate`; beides läuft vor dem Strom. |
| F30 | Kein Prozess bleibt liegen | PASS | Alle Tests dazu sind grün. Nach jedem Lauf zeigt `tasklist \| grep -ciE "llama-server\|fake-server"` den Wert 0. |
| F39, F40 | CI-Tests, echte Tests | PASS | Ohne Variablen sind 67 Tests grün, die echten melden „übersprungen“. Mit beiden Variablen sind 67 grün, `real_server` 7 von 7 grün in 309 s. |
| F41 | Prüfbefehle | PASS lokal, CI NICHT TESTBAR | siehe unten; kein Push |
| F42 | Gegenproben | PASS, Hinweis V6 | Alle im Bericht genannten Gegenproben, die ich wiederholt habe, entsprechen dessen Angaben. Die als nicht gefangen gemeldete (B1 rückgängig) ist auch hier nicht gefangen. |
| F45 | Bericht | PASS | Der Abschnitt „Nacharbeit 2026-11-27“ ist vollständig; K1 und K2 sind behoben. |

Die übrigen Kriterien (F01, F02, F04, F06 bis F09, F12, F13, F15 bis F22, F24, F26 bis F28, F31 bis F36, F38, F43, F44) berührt die Nacharbeit nicht oder nur über Tests, die wieder grün liefen. Für sie gilt der erste Durchgang weiter. F27 mit echtem Server ergab dieses Mal 8,88 s (E2B), 27,17 s (E4B) und 4,64 s (12B) bis zum ersten Fortschritt, bei rund 53 % Fremdlast. E2B liegt damit über den 6,3 s aus ADR 0101; das Kriterium verlangt nur die Angabe, siehe K6 im ersten Durchgang.

### Gegenproben

Alle Mutationen liefen in einer eigenen Kopie außerhalb des Worktrees. Jede Datei wurde zurückgesetzt und per SHA-256 verglichen, nachher gleich vorher. **Endkontrolle:** Die 551 Dateien des Worktrees sind byte-gleich mit dem Stand vor der Prüfung, `git status --porcelain` ist unverändert, der Index ist leer.

| # | Mutation | Test | Ergebnis |
|---|---|---|---|
| G1 | 300 ms blockierend je Abfrage von `/health` | `the_executor_is_never_blocked` | rot, 2 von 2: start Ticks 0,23 bis 0,27, Stall 0,79 bis 0,85 |
| G1b | 50 ms blockierend je Abfrage | dto. | rot, 2 von 2: Stall 0,47 bis 0,48 (im ersten Durchgang nicht gefangen) |
| G2 | `Drop` blockiert 300 ms | dto. | rot: `drop` 300,3 ms |
| B1 rückgängig | `spawn_process` wieder synchron auf dem Executor | dto. | **grün, nicht gefangen**, auch im ersten Lauf nach drei frischen Bauten: start Stall 0,04 bis 0,06, Ticks 1,06 bis 1,07 |
| G9 | Wechsel ruft `kill()` statt `stop().await` (`manager.rs:292-295`) | `the_old_server_ends_before_the_new_one_starts` | rot, 6 von 6: alle 9 Wechsel negativ, −28 bis −197 ms |
| G9 | dto. | `one_server_at_a_time` | grün, 2 von 2, weiterhin nicht gefangen (nur Hinweis, der neue Test fängt G9) |
| G19 | Zitatgrenze 1 MiB | `quoted_error_output_is_limited` | rot (22.986 Bytes) |
| V4 | `select!` ohne `biased` | `a_token_cancelled_before_starts_no_server` | rot, 3 von 3 |
| V5 | Exit erst nach dem Leeren der Pipes | `the_end_of_the_server_is_known_before_its_pipes_close` | rot, 2 von 2 |
| B2 | `Setup::drop` wartet nicht und entfernt nicht selbst | Zählen von `%TEMP%\kb-llm-test-*` | rot: 0 → 1 |

**Reicht es, dass „Prozessstart wieder auf dem Executor-Thread“ nicht gefangen wird?** Für F05 ja: Das Kriterium verlangt den Nachweis, dass ein zweiter Task weiterläuft, und der Code hält die Regel ein. Als Schutz gegen ein Zurückfallen genügt der Test aber nicht.

- Der umgebaute Test toleriert eine einzelne Blockierung bis rund 25 % der Startphase, also etwa 500 ms. Damit fängt er genau den Fehler nicht mehr, der im ersten Durchgang zum FAIL führte, auch nicht im kritischen Fall des ersten Laufs nach einem Bau (gemessen 80 bis 130 ms Stall, Grenze 25 %).
- Die 15 bis 25 ms eines warmen Starts sind mit Ticks von 15,6 ms grundsätzlich nicht von Rauschen zu trennen.
- Messung mit einer eigenen Sonde (nur in der Kopie): eine `yield_now`-Schleife auf einer Laufzeit mit einem Thread, die den längsten einzelnen Poll der anderen Tasks je Start misst.
  - Korrekter Code: 0,5 bis 23 ms, auch im ersten Lauf nach dem Bau.
  - B1 rückgängig, erster Lauf nach dem Bau: 92,7 / 93,6 / 94,8 ms beim ersten Start.
  - B1 rückgängig, warm: 7 bis 21 ms, also nicht unterscheidbar.

Siehe V6.

### Prüfpunkt 4: `the_old_server_ends_before_the_new_one_starts`

- **Richtiger Code:** 23 Läufe grün, je 9 Wechsel. 12 von 207 Wechseln waren negativ (5,8 %), höchstens 2 je Lauf. Die Ausreißer reichen bis −65,5 ms und liegen damit im Bereich von G9. Ein einzelner Wechsel ist also nicht aussagekräftig, nur die Regel über alle neun.
- **Abschätzung:** Mit p = 0,058 liegt die Wahrscheinlichkeit für ≥ 4 negative von 9 bei rund 0,1 % je Lauf, lokal und auch unter künstlicher Last (3 Läufe, höchstens 1 negativ).
- **G9:** 54 von 54 Wechseln negativ, Median deutlich unter 0. Damit wird G9 sicher gefangen.
- **CI:** nicht prüfbar. Der Test hängt von der Latenz der `Exited`-Ereignisse in PowerShell, vom Start eines PowerShell-Beobachters und von 1 GiB je Ersatzserver ab. Auf einer langsameren CI-VM kann die Verspätung der Ereignisse größer sein, und die Toleranz ist nur lokal geeicht. Ich halte ihn für wahrscheinlich stabil, aber nicht belegt (V7).

### Prüfbefehle mit Zahlen

Alle im Worktree mit `CARGO_BUILD_JOBS=6`.

| Befehl | Ergebnis |
|---|---|
| `cargo fmt --all --check` | Exit 0 |
| `cargo clippy --workspace --all-targets --all-features -- -D warnings` | Exit 0 (aus dem Cache, nur `kb-llm` neu geprüft) |
| `RUSTDOCFLAGS=-D warnings cargo doc -p kb-llm --no-deps` | Exit 0 |
| `cargo test -p kb-llm` ohne Variablen, zweimal | je 67 grün (Einheitentests 15, `lifecycle` 15, `mock_comparison` 2, `real_server` 7 übersprungen, `start_and_requests` 15, `streams` 13), 98 s und 89 s |
| `cargo test -p kb-llm -- --nocapture` mit beiden Variablen | 67 grün, `real_server` 7 grün in 309 s, gesamt 403 s. F28: Strom endet 0,81 s nach `taskkill`. `count_tokens` während einer Antwort: 2,2 ms. |
| `cargo test --workspace --no-fail-fast` | 559 grün, **1 rot**, 3 ignoriert, 478 s. Rot war `kb-index` `add_and_search_do_not_block_a_single_threaded_executor` („longest gap 745 ms“). `kb-index` ist vom Diff nicht berührt; allein 3 von 3 grün. Ich werte das als Last-Ausreißer bei rund 64 % Fremdlast, nicht als Regression von F. |
| `tasklist` am Ende | 0 `llama-server`, 0 Ersatzserver |

**Fremdlast:** Stichproben alle 15 s, 330 Stück, enthalten meine eigenen Läufe. Mittlere CPU-Last 52 %, Spitze 100 %; in 119 Stichproben lief ein `rustc`, meist vom parallelen Prüfer von Paket C. Im Fenster des Workspace-Laufs lag die Last im Mittel bei 64 %, während der echten Tests bei 53 %. Die künstliche Last (30 Endlosschleifen) lief in zwei Abschnitten von 150 s und 400 s.

### Blocker / Vorschläge / Kleinigkeiten

**Blocker:** keine.

**Vorschläge**
- **V6 (F05):** Ein gezielter Test gegen das Zurückfallen von B1: Auf einer Laufzeit mit einem Thread misst eine `yield_now`-Schleife den längsten einzelnen Poll während eines Starts, Grenze etwa 50 ms. Gemessen: korrekt höchstens 23 ms, B1 rückgängig im ersten Lauf nach dem Bau rund 93 ms. Er fängt die Regression also dort, wo sie in der CI auftritt (frischer Bau), aber nicht warm. Unter starker CPU-Last ist die Grenze vorher zu prüfen, da Unterbrechungen durch das Betriebssystem ebenfalls als Lücke zählen.
- **V7 (F11):** Für die CI die Werte der Abstände ausgeben (geschieht schon) und nach den ersten CI-Läufen die Toleranz prüfen. Alternativ das Ende des alten Prozesses in einer Form vergleichen, die nicht von Ereignissen in PowerShell abhängt, etwa über das Warten auf den Prozess-Handle in einem eigenen Thread des Tests.

**Kleinigkeiten**
- **K7 (F05, Festlegung):** Auf dem Executor bleiben `child.start_kill()` (TerminateProcess) und das Schließen des Job-Handles. Beide warten nicht und kehren sofort zurück; `drop` wurde mit 3,7 bis 10,7 µs gemessen. Ob die Festlegung „keine kurzen synchronen Systemaufrufe“ auch solche nicht wartenden Aufrufe meint, sollte der Projektmanager bestätigen. Der Bericht nennt sie offen.
- **K8:** Unter künstlicher Volllast dauerte `the_executor_is_never_blocked` 55 bis 305 s statt 9 s, war aber grün. Nach der Reihenfolge der Ausgabe lag die Zeit nach dem Testkörper (Aufräumen, vermutlich `Setup::drop` oder Ende der Laufzeit). Die Ursache habe ich nicht weiter eingegrenzt.
- **K9:** `one_server_at_a_time` fängt G9 weiterhin nicht. Das ist nur ein Hinweis, der neue Test deckt die Regel ab.

### Nicht geprüft

- CI auf `windows-latest`: kein Push. Damit ist auch die Stabilität der beiden zeitabhängigen Tests in der CI offen.
- `cargo deny check` und der Windows-Proxy: wie im ersten Durchgang.
- F31 (kein Fenster), F33 und F34 (Netz): nicht wiederholt. Die Nacharbeit ändert daran nichts außer dem Ort, an dem der Start läuft; `creation_flags` und Host stehen unverändert in `spawn_process`.
- Messprotokoll F38: nicht wiederholt.
- Der Workspace-Clippy prüfte die anderen Crates nur aus dem Cache.

# Prüfbericht Paket F (kb-llm), Nacharbeit nach `kb-core` Fassung 13

## Prüfdurchgang Nacharbeit (2026-12-20)

Geprüft: Branch `paket-f-nacharbeit`, Kopf b5cbd3c (der Auftrag nannte 62bc1f8; dieses Objekt gibt es im Repo nicht, b5cbd3c ist gleich `origin/paket-f-nacharbeit` und der Stand des CI-Laufs). Diff `git diff origin/main...HEAD`: `kb-llm/src/config.rs`, `kb-llm/src/server.rs`, `kb-llm/tests/start_and_requests.rs`, `kb-llm/README.md`, `kb-llm/BERICHT.md`, `docs/todo.md`. Grundlage: `docs/abnahme-kb-llm.md` (F-F2, F-F3, F04, F09, F22, F44, F47), ADR 0196, 0254, 0276. Geprüft auf macOS; der Prüfer hat nichts gebaut und nichts korrigiert.

### Gesamtergebnis

**PASS** für F09, F22, F44 und F47, jeweils für den Teil, der mit dem Ersatzserver prüfbar ist. Die Teile mit dem echten `llama-server` `b12359` unter Windows sind NICHT TESTBAR (siehe unten). Keine Blocker.

### Kriterien

| Kriterium | Thema | Ergebnis | Beleg |
|---|---|---|---|
| F04 | keine Werte und Modellnamen im Code | PASS | Suche in `kb-llm/src` nach den ganzen Wörtern `gemma`, `qwen`, `gguf`, `b12359`, `huggingface`, `unsloth` (ohne Groß- und Kleinschreibung) und nach 40- und 64-stelligen Hexfolgen: kein Treffer. Keine Sampling-Werte im Code; `config.rs` übernimmt nur `entry.temperature`, `entry.top_p`, `entry.top_k` des Eintrags aus `answer_model(tier, level)`, `server.rs` verzweigt nicht nach Modell. |
| F09 | Kommandozeile nach F-F2 | PASS (Ersatzserver); echter Server mit `LLAMA_ARG_HOST` NICHT TESTBAR | `command_line_follows_f_f2` prüft für alle Stufen beider Hardware-Stufen zusätzlich `--temp`, `--top-p`, `--top-k` gegen den Eintrag in `models.toml` (Wert und Anzahl). Die übrigen Prüfungen nach F-F2 sind unverändert. Gegenproben M1 bis M5, M7 bis M9 fangen. |
| F22 | Anfrage-Body | PASS (Ersatzserver); `max_tokens` 5 mit echtem Server NICHT TESTBAR | `the_request_carries_the_messages_unchanged` und der Einheitentest `body_has_the_fields_of_f_f3` grün; `sampling_switches_follow_the_entry` prüft, dass eine `temperature` 0,25 der Anfrage neben den Startschaltern im Body steht. Gegenprobe M10 macht alle drei rot. |
| F44 | README | PASS | `kb-llm/README.md` nennt `[--temp <temperature>] [--top-p <top_p>] [--top-k <top_k>]` im Start und eine Tabellenzeile mit Herkunft (`answer_model(tier, level)`), „je nur, wenn gesetzt“, Standard des Servers ohne Wert, ADR 0196/0254/0276, K59, und dass eine `temperature` der Anfrage für diese Anfrage vor dem Startwert gilt. Werte stehen nicht im README, nur der Hinweis auf `models.toml`. Die übrigen Punkte von F44 sind unverändert (erster Durchgang). |
| F47 | Sampling je Antwortmodell | PASS (Ersatzserver); Wirkung im echten Server NICHT TESTBAR | `sampling_switches_follow_the_entry`: Manifest des Repos, Eintrag für `Fast` auf `Supported` geändert, nach `validate`; Fälle alle drei (0.35/0.85/37), nur `temperature`, nur `top_p`, nur `top_k`, keiner. Je Fall genau ein Start, Wert und Anzahl jedes Schalters (genau einmal bzw. gar nicht). Werte aus dem Eintrag von `answer_model(tier, level)`. README (F44) und Bericht mit Werten je Antwortmodell vorhanden; Gegenproben unten. |

**Abgleich Bericht und `models.toml`:** Die Tabelle in `kb-llm/BERICHT.md` stimmt mit `models.toml` überein: `gemma-4-e2b` (`fast`, `supported`/`below_minimum`), `gemma-4-e4b` (`balanced`, `supported`), `gemma-4-12b` (`thorough`, `supported`) je `temperature = 1.0`, `top_p = 0.95`, `top_k = 64`; `qwen3.5-4b` (`fast`, Vorzug 2, `supported`/`below_minimum`) `0.7`, `0.8`, `20`. Die Angabe `--temp 1` statt `1.0` entspricht `Display` von `f32`.

### Gegenproben

Alle im Worktree, je Mutation nur `cargo test -p kb-llm --test start_and_requests` (bei M10 zusätzlich `--lib`), danach `git checkout` der Datei. Endkontrolle: SHA-256 von `server.rs`, `config.rs`, `protocol.rs` gleich vorher, `git status --porcelain` leer.

| # | Mutation | Ergebnis |
|---|---|---|
| M1 | alle drei `args.extend` für das Sampling entfernt | rot: `sampling_switches_follow_the_entry`, `command_line_follows_f_f2` (`--temp` left `None`) |
| M2 | nur `--temp` entfernt | rot: beide Tests (`--temp`) |
| M3 | nur `--top-p` entfernt | rot: beide Tests (`--top-p`) |
| M4 | nur `--top-k` entfernt | rot: beide Tests (`--top-k`) |
| M5 | in `config.rs` `temperature` und `top_p` vertauscht | rot: beide Tests (`--temp` left `Some(0.95)`) |
| M6 | `--top-k` immer, ohne Wert 40 | rot: `sampling_switches_follow_the_entry` (`--top-k` left `Some(40)`); `command_line_follows_f_f2` grün, weil jeder Antwortmodell-Eintrag in `models.toml` `top_k` setzt (erwartbar) |
| M7 | `sampling: Sampling::default()` statt der Werte des Eintrags | rot: beide Tests |
| M8 | Schalternamen `--temp` und `--top-p` vertauscht | rot: beide Tests |
| M9 | `--temp` doppelt angehängt | rot: beide Tests (Anzahl 2) |
| M10 | `temperature` der Anfrage nicht in den Body | rot: `sampling_switches_follow_the_entry`, `the_request_carries_the_messages_unchanged`, `protocol::tests::body_has_the_fields_of_f_f3` |

Nicht als Mutation ausgeführt: Werte aus einem anderen Eintrag als dem von `answer_model` (etwa dem Ausweichmodell). Der Test ändert nur den gewählten Eintrag auf 0.35/0.85/37; jeder andere Eintrag hat andere Werte, M7 zeigt, dass ein Abweichen davon rot wird.

### Prüfbefehle mit Zahlen (macOS, 2026-12-20)

| Befehl | Ergebnis |
|---|---|
| `cargo fmt --all --check` | Exit 0 |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | Exit 0 |
| `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps` | Exit 0 |
| `cargo test --workspace --locked --no-fail-fast` | 884 grün, 1 rot, 4 ignoriert, 3:18 min. Rot: `kb-hub` `concurrency` `overlapping_calls_share_every_file_and_a_cancel_ends_only_its_own_call` („both report the shared file“, `concurrency.rs:377`), bekannter Timing-Flake, `kb-hub` vom Diff nicht berührt. Einzeln wiederholt: 3 von 3 grün. |
| `cargo test --locked -p kb-llm`, zweimal | je 65 grün: Einheitentests 15, `lifecycle` 12 (macOS ohne Windows-Tests), `mock_comparison` 2, `real_server` 7 (übersprungen), `start_and_requests` 16, `streams` 13 |
| CI-Lauf 50636469360 (`gh run view`) | `success`, Push auf `paket-f-nacharbeit`, `headSha` b5cbd3c, Windows Server 2025. Job „fmt, clippy, test, deny“ grün (16 min 16 s, mit `cargo fmt`, `clippy --all-features`, `cargo test`, `cargo deny check`): 945 grün, 0 rot, 4 ignoriert; `command_line_follows_f_f2`, `sampling_switches_follow_the_entry`, `arguments_follow_f_f2` grün. Job „ui …“ grün. Die drei vorigen Läufe des Branches sind abgebrochen (durch neuere Pushes ersetzt). |

### Blocker, Vorschläge, Kleinigkeiten

**Blocker:** keine.

**Kleinigkeiten**
- **K10:** Der Bericht nennt für macOS 885 grüne Tests ohne Wiederholung; hier 884 plus der bekannte Flake in `kb-hub`. Kein Befund gegen F.
- **K11:** Die Werte gehen in der kürzesten Form von `f32` an den Server (`1`, `0.95`). Dass `b12359` diese Form und die drei Schalter annimmt, ist nicht gegen den echten Server belegt (auch nicht im Bericht); die Kommentare in `models.toml` beziehen sich auf `--help` von Build 12977, nicht auf `b12359`.

### Nicht geprüft (NICHT TESTBAR)

- Start des echten `llama-server` `b12359` mit `--temp`, `--top-p`, `--top-k` (`real_server.rs`): braucht den Windows-Build und die Modelle; auf dem Mac nicht vorhanden. Damit auch nicht, ob `b12359` die Schalter kennt und die Werte wirken.
- F09, echter Server mit `LLAMA_ARG_HOST=0.0.0.0`, und F22, `max_tokens` 5 ergibt höchstens 5 Token: nur mit echtem Server unter Windows; die Nacharbeit ändert daran nichts, der Stand des ersten Durchgangs gilt.
- Windows-spezifische Tests von `lifecycle` lokal: unter macOS ausgenommen; in der CI auf Windows grün.
- Wirkung des Sampling auf die Antworten: Sache von `kb-eval` (Phase 2).

## Mac-Nacharbeit B5/B6 (2026-12-23)

Geprüft: Branch `mac-llm`, Kopf 768493b (gleich `origin/mac-llm`), Diff `git diff origin/main...HEAD` (Commits 2267da8 B5, f75a3f4 B6, 768493b `docs/todo.md`): `models.toml`, `kb-core/tests/manifest.rs`, `kb-llm/src/{config,lib,manager,platform,server}.rs`, `kb-llm/watchdog/main.rs`, `kb-llm/Cargo.toml`, Tests, README, BERICHT. Grundlage: `-mac`-Fassungen in `docs/abnahme-kb-llm.md`, F-O7-mac in `docs/abnahme-app.md` (nur der Teil von B5), `docs/mac-release-plan.md`, ADR 0160, 0300, 0301, 0303, 0304, 0308. Geprüft auf dem MacBook Pro M6 (macOS 27.2). Der Bau-Agent hat keinen Abschlussbericht abgegeben; maßgeblich waren Code, `kb-llm/BERICHT.md` und README. Der Prüfer hat nichts gebaut und nichts korrigiert; Mutationen nur in einer Kopie außerhalb des Repos.

### Gesamtergebnis

**PASS.** Kein Kriterium FAIL. NICHT TESTBAR: Anfrage an den echten Server mit Metal (kein kleines GGUF-Modell auf dem Rechner), Proxy aus den Netzwerkeinstellungen von macOS (F03-mac, Teil), F41-mac (kein macOS-Job in der CI dieses Branches). **Mindestversion macOS des Archivs: 13.3** (`LC_BUILD_VERSION minos 13.3`, `sdk 26.5` in `llama-server`, `libllama-server-impl.dylib` und allen neun `lib*.1.0.0.dylib`); mit ADR 0308 (macOS 14) verträglich.

### Kriterien

| Kriterium | Ergebnis | Beleg |
|---|---|---|
| F-F1-mac | PASS | `GeneratorConfig.server` nimmt den Pfad von außen; `src/` enthält keinen Pfad in ein Bundle und keinen Archivnamen (Suche nach `Contents/`, `.app`, `llama-b12359`: nur Tests). Der Programmname `llama-server` ohne Endung steht nur in `server_file()`, das ihn im Eintrag von `models.toml` sucht. Der Wächter kommt ebenfalls von außen (`config.watchdog`, nur der Dateiname über `watchdog_file_name()`). |
| F-F2-mac | PASS (Startzeile); „alle Schichten auf der GPU“ im Log des Servers NICHT TESTBAR | Eigenes Probeprogramm (Pfadabhängigkeit auf `kb-llm`, eigenes `target` im Scratchpad) startet über `LlamaGenerator` mit Wächter den echten `llama-server` `b12359` (macOS-Archiv) für `Fast`/`Supported`; `ps -axo pid,ppid,command` im Abstand von 1 ms: Wächter (Kind des Probeprogramms) und Server (Kind des Wächters) mit `-m … -c 5120 -t 4 -tb 4 -ngl all -np 1 --cache-ram 0 --host 127.0.0.1 --port <p> --no-webui --api-key <k> --no-slots --model-draft … --spec-type draft-mtp --spec-draft-n-max 4 -ngld all --temp 1 --top-p 0.95 --top-k 64`. Der Server lehnt nur die Platzhalter-Modelldatei ab („invalid magic characters“, Code 1), die Fehlermeldung des Pakets zitiert das. `--help` von `b12359`: `-ngl`/`-ngld` „an exact number, 'auto', or 'all'“; `all` statt 999 ist im Bericht genannt. Die Wahl hängt an `std::env::consts::OS` (`gpu_layers`), nicht an einer Erkennung der GPU. `--list-devices`: `MTL0: Apple M6 (25559 MiB)`. |
| F-F4-mac | PASS | Wächter `kb-llm-watchdog`: nur `std` und `tokio`, `unsafe_code = "deny"` im Workspace. Eigene Proben unten (P1 bis P4): Server endet nach `kill -9` der aufrufenden Seite in 9 bis 62 ms, auch mit echtem `llama-server`. `lsof`: stdin des Wächters ist die Pipe, deren Schreibende nur die App hält; Server hat `/dev/null` als stdin und dieselben Pipes für stdout/stderr wie der Wächter (laufendes Lesen, 64 KiB wie F-F4 unverändert). Ein danach von der App gestartetes anderes Kind (`/bin/sleep`) hält keine Pipe. |
| F-F9-mac | PASS | `reqwest::Client::builder().no_proxy()` in `manager.rs:76` unverändert. `reqwest` ist in `kb-llm` ohne Standard-Features eingebunden; im Workspace kommt `system-configuration` über andere Pakete in `Cargo.lock`, kann also im App-Bau durch Feature-Vereinigung mitgebaut werden; `no_proxy()` schaltet auch diesen Weg ab. |
| F-F12-mac | PASS (Archiv, Wahl, Prüfsummen); Tests mit echten Modellen NICHT TESTBAR | Archiv vom offiziellen Release `ggml-org/llama.cpp` `b12359` mit `gh release download` in einen frischen Ordner geladen: `llama-b12359-bin-macos-arm64.tar.gz`, 16.907.811 Byte, SHA-256 `82b00abc…ccde75`, gleich `models.toml` und dem Digest, den GitHub nennt (`.tar.gz` statt des vermuteten `.zip`, Oberordner `llama-b12359/`). Alle elf Dateien des Eintrags selbst nachgerechnet (SHA-256 und Größe): alle gleich, keine ist ein symbolischer Link. Abschluss von `otool -L` über `llama-server` und alle Bibliotheken: genau diese elf Dateien plus `/System` und `/usr/lib`; `LC_RPATH` `@loader_path`. Wahl nach Plattform über die Tabelle `SERVER_RUNTIMES` (keine Namensmuster), Test `the_runtime_follows_the_platform` mit dem echten `models.toml` für Windows x64 und macOS arm64. |
| F-O7-mac (Teil B5) | PASS | `models.toml` führt das macOS-arm64-Archiv mit Prüfsumme und Größe des Archivs und aller geladenen Dateien (siehe F-F12-mac); damit kann der Bau von O prüfen und abbrechen. Das Archiv enthält eine Lizenzdatei (`LICENSE`); Bundle, Lizenzdateien und `kb-llm-watchdog` im Bundle sind B12. |
| F03-mac | PASS (Umgebungsvariablen); Proxy der Netzwerkeinstellungen NICHT TESTBAR | `proxy_variables_are_ignored` (Kind mit `HTTP_PROXY`, `HTTPS_PROXY`, `ALL_PROXY`, `http_proxy`, `all_proxy` auf `127.0.0.1:9`) läuft unter macOS und ist grün, mit Ersatzserver unter dem Wächter. Ein Proxy über `networksetup` gilt für den ganzen Rechner (dort laufen parallel andere Agenten, Nextcloud und ein eigener `llama-server`) und verlangt die Bestätigung als Administrator; deshalb nicht gesetzt. |
| F09-mac | PASS | `server::tests::arguments_follow_f_f2` und `command_line_follows_f_f2` erwarten auf macOS `-ngl all` und mit Drafter `-ngld all`, sonst `0`; `llama_variables_do_not_reach_the_server` grün unter dem Wächter (Umgebung des Wächters ohne `LLAMA_*`, der Server erbt sie). Gegenprobe G3. |
| F30-mac | PASS | `a_hard_kill_of_the_app_ends_the_server` dreimal selbst ausgeführt, je zehn Runden, jede zweite während einer laufenden Antwort: Server jeweils nach 11 bis 62 ms beendet (Frist 5 s). Freigeben des Generators (P3): Server nach 7 bis 17 ms weg. Nach `cargo test --locked -p kb-llm` (75 grün): `pgrep -fl "llama-server\|kb-llm-fake-server\|kb-llm-watchdog"` findet nichts (Exit 1). Gegenprobe im Test (`without_the_watchdog_the_server_outlives_a_hard_kill`) und eigene Mutationen G1, G2: ohne den Weg wird der Test rot. |
| F40-mac | PASS | `real_server` mit `RAGOXIDE_TEST_LLAMA_SERVER_DIR` auf das selbst entpackte Archiv und leerem Modellordner: Prüfung der elf Serverdateien besteht, dann Abbruch „the model of Fast with drafter is required“. Kopie mit einem Byte mehr in `libggml-rpc.1.0.0.dylib`: „… does not match models.toml: SHA-256 6a9f…, expected 565e…“. Kopie ohne `libmtmd.1.0.0.dylib`: „… cannot be read: no file“. |
| F41-mac | NICHT TESTBAR | Die CI dieses Branches hat nur Jobs auf `windows-latest` (`.github/workflows`); der macOS-Job ist B1 (`mac-ci-hub`, nicht in `main`). Ersatz: lokaler Lauf auf macOS unten. |
| F44-mac | PASS | README: Metal mit `-ngl all`/`-ngld all`, Grund (ADR 0301), ADR 0160 nur noch Windows; Abschnitt „Archiv je Plattform“ (ADR 0304, Mindestversion 13.3); Abschnitt Wächter mit Ablauf nach `kill -9`, Grenzen (Wächter allein hart beendet, ohne `watchdog`), Tests unter macOS. |

**Windows unverändert:** `gpu_layers` gibt außerhalb von macOS `0`; `watchdog()` gibt unter Windows `None`, damit `stdin` `null`, `kill_on_drop(true)` und das Job-Objekt wie zuvor. `cargo clippy -p kb-llm --all-targets --locked --target x86_64-pc-windows-msvc -- -D warnings`: Exit 0. CI-Lauf 51042249621 (Kopf 768493b): Versuch 1 rot in `kb-hub` `provide` `the_checksum_cache_avoids_hashing_again_and_survives_a_restart` (`kb-hub` nicht im Diff), Versuch 2 `success`; darin auf Windows grün u. a. `arguments_follow_f_f2`, `gpu_layers_per_system`, `the_runtime_follows_the_platform`, `a_hard_kill_of_the_app_ends_the_server` (Job-Objekt), `idle_models_of_the_large_levels_are_unloaded`. Der Lauf 51042213279 (f75a3f4) war in Versuch 1 rot in `idle_models_of_the_large_levels_are_unloaded` (`lifecycle.rs:781`, `alive()` 2 statt 1), Versuch 2 grün; derselbe Test war im Lauf 51035399872 auf `mac-mcp` rot, das B6 nicht enthält: zeitabhängig unter Windows, nicht durch B6.

### Eigene Proben

| Nr. | Probe | Ergebnis |
|---|---|---|
| P1 | Echter `llama-server` `b12359` (Router-Modus, leerer Modellordner, freier Port, `/health` 200) unter `target/debug/kb-llm-watchdog`, gestartet von einem Python-Prozess, der die stdin des Wächters hält; dann `kill -9` bzw. `kill -15` auf den Python-Prozess. 10 Runden `-9`, 2 Runden `-15` | jedes Mal Server und Wächter weg, gemessen 29 bis 36 ms (darin rund 25 ms für die Zeitmessung selbst). Der LaunchAgent-Server auf Port 8081 lief nicht und wurde nicht angefasst. |
| P2 | Probeprogramm hält `LlamaGenerator` mit Wächter und Ersatzserver, startet danach `/bin/sleep`, wird mit `kill -9` beendet; 5 Runden | Server nach 9 bis 15 ms weg, Wächter weg; `sleep` hält keine Pipe. Ohne `watchdog` (Gegenprobe): Server lebt nach 3 s noch (danach von Hand beendet). |
| P3 | Generator im Probeprogramm freigeben (`drop`), 3 Runden | Server nach 7 bis 17 ms weg. |
| P4 | Startzeile mit echtem Server über das Paket (siehe F-F2-mac) | Wächter → Server, `-ngl all`, `-ngld all`, übrige Schalter nach F-F2. |
| P5 | Prüfsummen und `otool` (siehe F-F12-mac) | alle gleich; Abhängigkeiten vollständig im Eintrag. |

### Gegenproben (Mutationen in einer Kopie von 768493b außerhalb des Repos)

| Nr. | Mutation | Ergebnis |
|---|---|---|
| G0 | keine | `cargo test -p kb-llm` grün |
| G1 | Wächter wartet nie auf das Ende von stdin | rot u. a. `a_hard_kill_of_the_app_ends_the_server`, `dropping_the_generator_ends_the_server`, `many_alternating_calls_leave_nothing_behind`, `idle_models_of_the_large_levels_are_unloaded`, `the_end_of_stdin_ends_the_server`; der Lauf hängt an verwaisten Ersatzservern, bis sie von Hand beendet werden |
| G2 | Wächter endet bei Ende von stdin, ohne den Server zu beenden | rot: `a_hard_kill_of_the_app_ends_the_server` („round 0: the server still runs 5 s after the hard kill“), `the_end_of_stdin_ends_the_server` |
| G3 | `gpu_layers("macos")` gibt `0` | rot: `gpu_layers_per_system`, `arguments_follow_f_f2`, `command_line_follows_f_f2` |
| G4 | Tabelle bildet macOS auf `llama-server` (Windows) ab | rot: `the_runtime_follows_the_platform`, `a_manifest_without_the_runtime_is_a_config_error` |
| G5 | Ein Byte mehr bzw. eine fehlende Bibliothek im entpackten Archiv | `real_server` rot mit klarer Meldung (F40-mac) |

### Prüfbefehle mit Zahlen (macOS, 2026-12-23)

| Befehl | Ergebnis |
|---|---|
| `cargo fmt --all --check` | Exit 0 |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | Exit 0 |
| `cargo clippy -p kb-llm --all-targets --locked --target x86_64-pc-windows-msvc -- -D warnings` | Exit 0 |
| `cargo test --workspace --locked` | erster Lauf rot in `kb-mcp` `stdio` `j25_end_of_stdin_while_a_question_runs` („took 2.299s“, Grenze 1 s; `kb-mcp` hängt nicht von `kb-llm` ab und ist nicht im Diff); einzeln dreimal wiederholt: 3 von 3 grün |
| `cargo test --workspace --locked --no-fail-fast` | 1036 grün, 0 rot, 4 ignoriert |
| `cargo test --locked -p kb-llm` | 75 grün (Einheiten 18, `lifecycle` 15, `mock_comparison` 2, `real_server` 7 übersprungen, `start_and_requests` 16, `streams` 13, `watchdog` 4) |
| `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked` | Exit 0 |
| `cargo deny check` | advisories ok, bans ok, licenses ok, sources ok |

### Blocker, Vorschläge, Kleinigkeiten

**Blocker:** keine.

**Vorschläge**
- **V1 (B12):** `GeneratorConfig::new` setzt `watchdog: None`; ohne Wächter überlebt der Server einen harten Abbruch. Die App muss `kb-llm-watchdog` mitliefern und setzen. F-O7-mac und O23-mac nennen den Wächter nicht unter den Programmen im Bundle (ADR 0303 sagt „ein Programm mehr im Bundle“); beim Bau von B12 ergänzen und in O prüfen.
- **V2:** `kb-core/tests/manifest.rs` ist eine gesperrte Testdatei; die Änderung (zwei erwartete Listen um `llama-server-macos-arm64` ergänzt, Vertrag unverändert) braucht nach dem Bericht die Freigabe des Inhabers. ADR 0303 und 0304 stehen auf „vorgeschlagen“.

**Kleinigkeiten**
- **K12:** README „Freigeben … der Prozess endet in rund 0,5 bis 0,7 s“ ist der Windows-Wert; unter macOS mit Wächter gemessen 7 bis 17 ms.
- **K13:** Zeitabhängige Tests: `kb-mcp` J25 (lokal, unter Last) und `idle_models_of_the_large_levels_are_unloaded` (Windows-CI, auch ohne B6). Kein Befund gegen B5/B6.

### Nicht geprüft (NICHT TESTBAR)

- **Anfrage an den echten Server mit Metal, „alle Schichten auf der GPU“ im Log:** Auf dem Rechner liegt kein kleines GGUF-Modell. `~/models` hat nur `Qwen4-35B-A3B` als zwei Teile mit zusammen rund 30 GB (auf 32 GB gemeinsamen Speicher und bei parallel laufenden Agenten nicht sinnvoll); die Blobs von Ollama haben keinen GGUF-Kopf. Die Modelle aus `models.toml` sind nicht geladen. Belegt sind Startzeile, Schalter, `--list-devices` und das Ende nach `kill -9` mit dem echten Server.
- **F-F12-mac/F40-mac mit echten Modellen** (Prüfsummen der Modelldateien, Tests in `real_server.rs` bis zur Antwort): aus demselben Grund.
- **F03-mac, Proxy der Netzwerkeinstellungen:** siehe Tabelle.
- **F41-mac:** kein macOS-Job in der CI dieses Branches (B1).
- **F38-mac:** nicht Teil dieses Durchgangs (B17).

Aufgeräumt: keine eigenen Prozesse übrig (`pgrep` nach Wächter, Ersatzserver und Probeprogramm leer); Archiv, Probeprogramm und Mutationskopie liegen nur im Scratchpad.
