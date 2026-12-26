# Prüfbericht Nachprüfung macOS B18, Gruppe B

## Erster Durchgang (2026-12-26)

- Auftrag: B18 aus `docs/mac-release-plan.md` nach ADR 0311 (M10, Option 1): je Paket ein kurzer unabhängiger Durchgang über die `-mac`-Kriterien und ein Testlauf auf macOS. Pakete: `kb-hub` (D), `kb-llm` (F), `kb-ingest` (H), `kb-rag` (I), `kb-cli`/`kb-eval` (N).
- Stand: Worktree `mac-nachpruefung-b` = `main` 283cc46. Gegenüber 29b9af4, dem letzten CI-Lauf mit Ergebnis, haben sich nur `docs/abnahme-kb-hub.md` und `docs/todo.md` geändert. Deshalb gilt CI-Lauf 51422503466 (29b9af4) als Beleg für die CI-Kriterien. Der Lauf zu 283cc46 (51910112568) lief zur Prüfzeit noch.
- Rechner: MacBook Pro M6, 32 GB, macOS 27.2, rustc 1.96.0, `TMPDIR=/tmp/b18b`. Parallel liefen andere Agenten, die Last lag während der Testläufe bei 28 bis 32 (Lastmittel über 1 min, 12 Kerne).
- Arbeitsweise: Ich habe nichts gebaut und nichts korrigiert. Gegenproben habe ich im Worktree gemacht und jede Datei danach mit `git checkout --` zurückgesetzt. `git status` war nach jeder Gegenprobe sauber. Angelegt habe ich nur diesen Bericht. Den eigenen Bau von `llama-server` (ADR 0315) habe ich aus `RagOxide-wt/b12/target/macos-bundle/llama-server/` lesend ins Scratchpad kopiert. Aus `~/ragoxide-mess/app-models` habe ich nur gelesen (Prüfsummen).
- Maßstab: `-mac`-Kriterien in `docs/abnahme-<paket>.md`, ADR 0298 bis 0318, bisherige Berichte (`docs/pruefung/mac-ci-hub.md`, `kb-llm.md` Abschnitt B5/B6, `kb-ingest.md` Abschnitt B8, `kb-rag.md` Abschnitt B11, `kb-index.md` Abschnitt B10, `macos-tests.md`, `messprogramme-macos.md`).

### Gesamturteil

**FAIL, nur formal (ein Doku-Befund in `kb-llm`, F44-mac).** Alle Kriterien zu Code und Tests sind PASS. Alle Testläufe waren beim ersten Versuch grün, auch unter hoher Fremdlast.

| Paket | Urteil |
|---|---|
| kb-hub | PASS (Bestätigung von `mac-ci-hub.md`) |
| kb-llm | FAIL (F44-mac, README widersprüchlich zum Mac-Server); sonst PASS bzw. NICHT TESTBAR |
| kb-ingest | PASS |
| kb-rag | PASS (Hinweis R1 zu veralteter Doku) |
| kb-cli / kb-eval | PASS |

### Testläufe (lokal, macOS, `cargo test -p <crate> --locked --no-fail-fast`)

| Crate | Testprogramme | bestanden | rot | ignoriert | Dauer |
|---|---|---|---|---|---|
| kb-hub | 12 | 84 | 0 | 0 | 47 s |
| kb-llm | 8 | 75 | 0 | 0 | 34 s |
| kb-ingest | 12 | 105 | 0 | 1 (`h56_measurements`, Messung von Hand) | 98 s |
| kb-rag | 13 | 85 | 0 | 0 | 31 s |
| kb-cli | 5 | 23 | 0 | 0 | 17 s |
| kb-eval | 5 | 41 | 0 | 0 | 19 s |

- Kein Test musste wiederholt werden, es gab keinen Timing-Flake. `h46_the_executor_is_never_blocked` und `f9_lost_events_…` waren unter Last 30 grün.
- Nach den Läufen gab `pgrep -fl "llama-server|kb-llm-fake-server|kb-llm-watchdog"` Exit 1, es lief also nichts mehr.
- `cargo fmt --all --check`: sauber.
- `cargo clippy -p kb-hub -p kb-llm -p kb-ingest -p kb-rag -p kb-cli -p kb-eval --all-targets --all-features --locked -- -D warnings`: sauber.
- CI 51422503466 (29b9af4), Job „macOS rust and ui“ auf `macos-latest`: success, 143 Testprogramme, 1151 bestanden, 0 rot, 4 ignoriert. Die übrigen drei Jobs (Windows Rust, UI, eigener Bau von `llama-server`) waren ebenfalls success.

---

### kb-hub (D)

Am 2026-12-23 in `docs/pruefung/mac-ci-hub.md` voll geprüft (PASS). Hier nur bestätigt: eigener Testlauf, eine Gegenprobe, Abgleich mit dem neuen Wortlaut von D35.

| Kriterium | Urteil | Beleg |
|---|---|---|
| F-D2-mac, D07-mac | PASS | `hardware_reports_the_memory_and_processors_of_windows_quickly` grün. Der Test vergleicht unter unix mit `sysctl -n hw.memsize`/`hw.logicalcpu` (Rechner: 34359738368 B, 12). |
| D08-mac | PASS | `storage_names_…` und `storage_of_a_folder_with_an_umlaut_in_nfd_keeps_its_name` grün. |
| F-D7-mac, D28-mac | PASS | `a_full_disk_112/39_…`, `an_endless_stream_…`, `errors::tests::enospc_and_edquot_…` grün. |
| F-D16-mac, D35-mac | PASS | `process.rs::a_file_fetched_by_another_process_…` grün. Gegenprobe: `file.try_lock()` in `open_exclusive` (`kb-hub/src/files.rs:284`) durch ein festes `Ok(())` ersetzt → `process.rs` rot (Zeile 288), zurückgesetzt. D35/D35-mac nennen seit 283cc46 `ResourceBusy`, wie der Code (H3 aus `mac-ci-hub.md` erledigt). |
| (F-D15 mit F-D16-mac) | PASS | `an_orphaned_partial_file_held_by_another_process_is_not_deleted` grün. |
| F-D1-mac, D39-mac | PASS | `a_server_with_an_untrusted_certificate_is_network_without_resume` grün. Proxy und Schlüsselbund wie in `mac-ci-hub.md`, nur am Quelltext geprüft, ohne Systemeinstellungen zu ändern. |
| D46-mac | PASS | CI 51422503466, macOS-Job grün. Lokal 84/84. |

Hinweis D1 (gering): Die Testnamen `hardware_reports_…_of_windows_…` und `a_file_fetched_by_another_process_is_io_…` passen nicht mehr zum Inhalt (unix bzw. `ResourceBusy`).

---

### kb-llm (F)

Seit der Prüfung B5/B6 (2026-12-23) gilt ADR 0315: Der Server für macOS ist ein eigener Bau ohne Weboberfläche statt des offiziellen Archivs. F-F12-mac und F40-mac sind darauf umgestellt (00a43a6). Deshalb habe ich diese beiden gegen den aktuellen Code neu geprüft.

| Kriterium | Urteil | Beleg |
|---|---|---|
| F-F1-mac | PASS | `src/` enthält keinen Bundle-Pfad und keinen Archivnamen. Die Suche nach `b12359`, `.tar.gz`, `.zip`, `Contents/` und `.app` trifft nur Kommentare und Tests. Server und Wächter kommen von außen (`GeneratorConfig.server`, `.watchdog`). |
| F-F2-mac | PASS (Schalter); „alle Schichten auf der GPU“ im Log NICHT TESTBAR (B17, kein Modell) | `gpu_layers` hängt an `std::env::consts::OS` (`platform.rs`). `arguments_follow_f_f2` und `command_line_follows_f_f2` grün. Eigener Bau: `--help` kennt `all` für `-ngl` und `-ngld`, `--list-devices` zeigt `MTL0: Apple M6 (25559 MiB)`, `--no-webui`, `--no-slots` und `--cache-ram` sind vorhanden. Gegenprobe G1 unten. |
| F-F4-mac | PASS | `the_end_of_stdin_ends_the_server`, `an_open_stdin_keeps_the_server` und `a_hard_kill_of_the_app_ends_the_server` grün. Der Wächter kommt ohne `unsafe` aus (Workspace `unsafe_code = "deny"`). Gegenprobe G2. |
| F-F9-mac | PASS | `no_proxy()` unverändert (wie B5/B6-Bericht). `proxy_variables_are_ignored` grün. |
| F-F12-mac | PASS (Wahl, Eintrag); Tests mit echten Modellen NICHT TESTBAR (B17) | `models.toml`: `llama-server-macos-arm64` mit Quellarchiv (SHA-256 und Größe) des Commits `b1b770d90…`, CMake-Schaltern im Kommentar und Programm `llama-server` ohne Prüfsumme. Die Wahl läuft über die Tabelle `SERVER_RUNTIMES`, ohne Archivnamen im Code. `the_runtime_follows_the_platform` prüft Windows x64 und macOS arm64 mit dem echten `models.toml` und ist grün. Die Prüfsumme des Quellarchivs habe ich nicht selbst nachgerechnet (Prüfung B12). |
| F03-mac | PASS (Umgebungsvariablen); Proxy der Netzwerkeinstellungen NICHT TESTBAR | Würde eine Systemeinstellung für den ganzen Rechner ändern, das ist für diesen Auftrag ausgeschlossen. `proxy_variables_are_ignored` grün unter dem Wächter. |
| F09-mac | PASS | siehe F-F2-mac. `llama_variables_do_not_reach_the_server` grün. |
| F30-mac | PASS | `a_hard_kill_of_the_app_ends_the_server` dreimal einzeln wiederholt, jeweils 10 Runden, davon die Hälfte während einer laufenden Antwort: Der Server endete 21 bis 36 ms nach `kill -9` (Frist 5 s). Nach `cargo test -p kb-llm` gab `pgrep -fl "llama-server\|kb-llm-fake-server\|kb-llm-watchdog"` Exit 1. Gegenprobe im Test (`without_the_watchdog_…`, grün) und G2. |
| F38-mac | NICHT TESTBAR (B17) | Messung auf dem Referenzgerät mit echten Modellen. |
| F40-mac | PASS (Server-Teil); mit Modellen NICHT TESTBAR (B17) | `real_server` mit `RAGOXIDE_TEST_LLAMA_SERVER_DIR` auf den eigenen Bau (Ausgabe von `--version`: `build 12359, commit b1b770d90`, `minos 14.0`, nur System-Frameworks laut `otool -L`) und leerem Modellordner: Die Serverprüfung besteht, alle 7 Tests brechen danach mit „the model of Fast with drafter is required“ ab. Gegenprobe Skript mit „build 12358“: „… is not the build of models.toml: expected "build 12359, commit b1b770d90", got …“. Ordner ohne Programm: „…/llama-server cannot be read: no file“. |
| F41-mac | PASS | CI 51422503466, macOS-Job grün. Tests mit echtem Server sind dort übersprungen. |
| F44-mac | **FAIL (gering, nur Doku)** | siehe unten. |
| F-F10, F31 | ZURÜCKGESTELLT (Windows, ADR 0300) | ohne Mac-Gegenstück |

**F44-mac, Reproduktion:** Das README nennt die Laufzeit je Plattform widersprüchlich.
- Richtig ist `kb-llm/README.md:24`: eigener Bau nach ADR 0315, Programm `llama-server` ohne Prüfsumme im Ausgabeordner von `build-llama-server.sh`.
- Noch auf dem alten offiziellen Archiv stehen dagegen:
  - `:20`: „`libllama-server-impl.dylib` und die Bibliotheken `lib*.1.dylib` … über `@rpath`“. Der eigene Bau ist ein einzelnes statisches Programm.
  - `:149`: „`llama-b12359-bin-macos-arm64.tar.gz`; unter macOS liegt der Server dann in `llama-b12359/` … `libllama-server-impl.dylib` und die neun Bibliotheken“.
  - `:191`: `# entpacktes llama-b12359-bin-macos-arm64.tar.gz`.
- Folgen:
  - Wer nach `:149`/`:191` das Archiv entpackt und die Variable auf diesen Ordner setzt, bekommt „…/llama-server cannot be read: no file“. Der Test sucht `<Ordner>/llama-server`, nicht `llama-b12359/llama-server`; gezeigt mit dem Lauf „Ordner ohne Programm“ oben.
  - Auch mit `<Ordner>/llama-b12359` scheitert es an der Prüfung von `--version` gegen den Commit.
- Für B17 relevant. Ebenso veraltet ist `kb-llm/BERICHT.md:9`/`:27` (Archiv, elf Dateien). Dafür gibt es kein eigenes Kriterium, der Punkt gehört aber zur selben Nacharbeit.

Gegenproben kb-llm:

| Nr. | Mutation | Ergebnis |
|---|---|---|
| G1 | `gpu_layers("macos")` gibt `"0"` (`platform.rs`) | rot: `gpu_layers_per_system`, `arguments_follow_f_f2` |
| G2 | `watchdog()` in `server.rs` gibt immer `None` | rot: `a_hard_kill_of_the_app_ends_the_server` („round 0: the server still runs 5 s after the hard kill“). Den einen verwaisten Ersatzserver habe ich per PID beendet. |

---

### kb-ingest (H)

| Kriterium | Urteil | Beleg |
|---|---|---|
| F9-mac | PASS (Ersatzbeleg wie B8) | `f9_lost_events_compare_every_folder_at_once` grün, Weg über `report_of`/`Flag::Rescan` wie im B8-Bericht. Ein echtes `MustScanSubDirs` lässt sich nicht gezielt auslösen. |
| F13-mac | PASS | `h48_a_file_being_hashed_can_be_renamed_overwritten_and_deleted` und `h48_the_ingestor_changes_no_file` grün. |
| H06-mac | PASS | `h06_a_folder_in_many_spellings_is_checked_and_read_once` grün. |
| H42-mac | PASS | `h42_paths_in_every_spelling_are_read_and_handed_out_canonically` grün. |
| H43-mac | PASS | `h43_mac_1/2/3`, `h43_mac_a_folder_renamed_to_a_package_and_back`, `h43_mac_the_exclusion_of_an_existing_dot_file_stays` und `h43_mac_a_file_made_hidden_leaves_while_watching` grün. `UF_HIDDEN` wird über `std::os::macos::fs::MetadataExt::st_flags` gelesen, ohne `unsafe` (`fs.rs:146-157`). Gegenprobe: Auswertung von `UF_HIDDEN` abgeschaltet (`&& false`) → `h43_mac_1` und `h43_mac_3` rot, zurückgesetzt. |
| H44-mac | PASS (Entscheidung, Trait-Fälle); echter Platzhalter NICHT TESTBAR | Die drei `h44_…` und `dataless_follows_only_its_flag` grün. Ein echter iCloud-/File-Provider-Platzhalter mit unterstütztem Format liegt nur in Ordnern mit fremden Daten (wie bei B8), dort habe ich H nicht laufen lassen. |
| H46-mac | PASS | `h46_limit_is_relative_to_the_idle_gap_outside_windows` und `h46_the_executor_is_never_blocked` grün, auch unter Last 30. Gegenprobe in `mac-ci-hub.md`. |
| H49, H50 (Mac-Teile) | PASS | `h49_the_same_sequence_gives_the_same_library_as_the_mock` grün. Die Zuordnung `k49_mac_*` im README ist unverändert seit B8. |
| Festlegung (b), H45 (Junctions) | ZURÜCKGESTELLT (Windows, ADR 0300) | ohne Mac-Gegenstück |

---

### kb-rag (I)

| Kriterium | Urteil | Beleg |
|---|---|---|
| F-I12-mac | PASS (Code); Lauf mit Modellen NICHT TESTBAR (B17) | `tests/real/mod.rs` wählt über `kb_llm::server_runtime_for_target`/`server_file` und prüft beim eigenen Bau (Programm ohne Prüfsumme) `--version` gegen `models.toml` (ADR 0315, wie F-F12-mac). Lauf `real_models` mit dem eigenen Bau und `~/ragoxide-mess/app-models`: Die Serverprüfung besteht, `embeddinggemma-2` besteht die Prüfsumme, Abbruch an „…/bge-reranker-v2-m3/tokenizer.json cannot be read: no file“. Mit dem Skript „build 12358“: „… is not the build of models.toml …“. Der Wächter wird neben dem Testprogramm gefunden. |
| I45-mac | NICHT TESTBAR (B17) | Messung mit echten Modellen auf dem Referenzgerät. |
| I48-mac | PASS | CI 51422503466, macOS-Job grün. Lokal 85/85. |

Hinweis R1 (Doku, gering): Der Wortlaut von F-I12-mac in `docs/abnahme-kb-rag.md` („entpackte macOS-arm64-Archiv … dessen Dateien aus `models.toml`“) ist nicht auf ADR 0315 umgestellt. Code und Test folgen richtig F-F12-mac. Ebenso noch auf dem Archiv stehen:
- `kb-rag/README.md:167` und `:179` („darin `llama-b12359/llama-server`“)
- `kb-rag/BERICHT.md:15`
- der Doc-Kommentar `kb-rag/tests/real/mod.rs:122`

Für B17 mit F44-mac zusammen nachziehen.

---

### kb-cli / kb-eval (N)

| Kriterium | Urteil | Beleg |
|---|---|---|
| N28-mac | PASS | `no_user_or_machine_on_unix` in `run_data_is_complete_and_free_of_personal_data` sucht nach `/Users/`, `HOME`, den Pfaden des Laufs, `USER` und `hostname` (ganz und kurz, ohne Groß/Klein). Eigene Gegenprobe, anders als in B10: Den kurzen Rechnernamen aus `sysinfo` in **Großbuchstaben** an das Feld `processor` gehängt (`kb-eval/src/system.rs`) → rot („host name …“), zurückgesetzt. |
| N37-mac | PASS | CI 51422503466, macOS-Job grün. Lokal kb-cli 23/23, kb-eval 41/41. |
| N39-mac | PASS | README hat zu den PowerShell-Blöcken zsh-Gegenstücke und den Abschnitt „zsh unter macOS“. In zsh selbst ausgeführt (Mock-Bau): `search "Prüffristen" --limit 2 --mode hybrid` gibt die Ausgabe wie im README, `$pipestatus` nach `| head` ist `0 0`, `status --json \| jq -c .counts` ergibt `{"failed":0,"indexed":7,"queued":0}`, `ask` ohne Anführungszeichen ergibt `zsh:1: no matches found: geprüft?`, wie im README beschrieben. |
| N14 (PowerShell 5.1) | ZURÜCKGESTELLT (Windows, ADR 0300) | ohne Mac-Gegenstück |

---

### Hinweise

- **H1 (B17-Vorbereitung):** F44-mac und R1 zusammen beheben, bevor B17 nach README misst. Sonst zeigt `RAGOXIDE_TEST_LLAMA_SERVER_DIR` auf ein Archiv, das die Tests nicht mehr annehmen.
- **H2:** Der CI-Lauf zu 283cc46 lief noch. Beleg ist 29b9af4 mit identischem Code.
- **H3:** Testnamen in `kb-hub` (D1 oben).

### Nicht geprüft

- Alles mit echten Antwortmodellen: F-F2-mac (Log „offloaded“), F38-mac, F40-mac/F-F12-mac bis zur Antwort, I45-mac, die echten Teile von F-I12-mac. Es liegen keine GGUF-Modelle vor, und laut Auftrag werden keine großen Modelle geladen. Das gehört zu B17.
- Proxy aus den Netzwerkeinstellungen (F03-mac, F-D1-mac/D39-mac): würde Systemeinstellungen ändern.
- H44-mac mit echtem dataless-Platzhalter, echtes FSEvents-`MustScanSubDirs`.
- Die SHA-256 des Quellarchivs von `llama.cpp` und den Bau selbst habe ich nicht nachgerechnet. Das ist Teil der Prüfung B12, hier wurde nur das gebaute Programm genutzt.
- `cargo test --workspace` lokal und E2E: Beleg ist die CI. Windows nur über die CI.

### Aufräumen

- Keine eigenen Prozesse übrig (`pgrep` nach Wächter, Ersatz- und echtem Server leer).
- Kopie des eigenen Baus, Skript „build 12358“, leerer Modellordner und Logs liegen nur im Scratchpad der Sitzung.
- `/tmp/b18b` (TMPDIR der Tests) ist gelöscht; das `target/` des Worktrees bleibt bis zum Aufräumen des Worktrees.
