# Prüfbericht: Pause des Einlesens bis zum Entladen des Modells von „Gründlich“ (ADR 0327)

- **Datum:** 2026-12-27
- **Gegenstand:** Branch `mac-pause-unload` bei `a3a76dd` (Code `3a269b6`, Doku `a3a76dd`): `kb-llm/src/manager.rs` (`State::set_slot`, `Shared::resident`, `shut_down`), `kb-llm/src/generator.rs` (`LlamaGenerator::resident_level`), `app/src/ingest_pause.rs` (`IngestPause::follow_model`, Zähler `holds`), `app/src/wiring.rs` Schritt 8, Tests `kb-llm/tests/lifecycle.rs` (`the_resident_level_follows_load_unload_crash_and_drop`) und `app/tests/ingest_pause.rs` (21), Doku in `app/README.md`, `kb-llm/README.md`, `app/BERICHT.md`, `docs/todo.md`.
- **Maßstab:** ADR 0327, dazu ADR 0326 und die Hinweise H1 bis H6 aus `docs/pruefung/ingest-pause-16gb.md`. Wirkungen auf `docs/abnahme-kb-llm.md` (Lebenszyklus, F-F5, F-F6, F36 nach ADR 0170, F-F4-mac mit Wächter, F42, F46).
- **Prüfer:** unabhängig nach ADR 0011, hat nicht gebaut und nichts korrigiert. Eigene Proben liefen in einem Wegwerf-Worktree (`RagOxide-wt/pr27-probe`, eigener Zielordner), der danach entfernt wurde; keine Ersatzserver-Prozesse verblieben. Die installierte App, ihr Datenordner und der laufende `kb-parse-worker` des Inhabers wurden nicht angefasst, keine echten Modelle, keine VM.

## Gesamturteil

**PASS**, mit Hinweisen N1 bis N7. Kein FAIL.

ADR 0327 (Option 1) ist umgesetzt: Auf Geräten mit höchstens 16 GiB hält das geladene Modell von „Gründlich“ die Pause vom Start seines Servers (Laden eingeschlossen) bis zum Ende des Prozesses, die Antwort hält sie weiterhin über `PausingAnswerer`. Jeder Wechsel des Slots in kb-llm läuft über `set_slot` oder lässt die gemeldete Stufe bewusst unverändert (`Stopping`). Die eigene Probe mit einem Wächter, der sein Ende verzögert, belegt das bisher nur gelesene „`None` erst nach Prozessende“ (K1) für Entladen und Wechsel; die Gegenprobe K1 ist damit rot. Grenzen: Überschreitet der Wächter seine Frist von 5 s, meldet kb-llm das Ende, obwohl der Server noch läuft (N2, Altbestand von F-F4-mac). Zwei der drei tragenden Tests mit Ersatzserver laufen lokal nur mit gesetzter Variable (N1).

## Urteil je Punkt

| Punkt | Urteil | Begründung, Reproduktion |
|---|---|---|
| 1a ADR 0327 erfüllt | **PASS** mit N6 | Siehe Tabelle „ADR 0327“. |
| 1b Zustandsautomat kb-llm | **PASS** mit N2, N3, N4 | Siehe Abschnitt 1. |
| 1c Lebensdauer der Task, Executor | **PASS** | Siehe Abschnitt 1. |
| 2a Bestehende Kriterien kb-llm | **PASS** | Siehe Abschnitt 2. |
| 2b Öffentlicher Zusatz, kb-core | **PASS** | `git diff main...HEAD -- kb-core` leer. Siehe Abschnitt 2. |
| 3 Tests und Gegenproben | **PASS** mit N1, N7 | kb-llm-Test grün; `ingest_pause` 21 von 21 grün mit `RAGOXIDE_TEST_FAKE_LLAMA_SERVER`. Eigene Proben PA, PB, PC und Gegenprobe K1 (rot). Siehe Abschnitt 3. |
| 4 fmt, clippy, Tests | **PASS** | `cargo fmt --all --check` sauber. `cargo clippy --workspace --all-targets`: 0 Warnungen. `cargo test --workspace --no-fail-fast` (TMPDIR=/tmp/pr27): 1.151 bestanden, 0 fehlgeschlagen, 4 ignoriert, bei Last um 9 (kb-parse-worker des Inhabers); kein wackelnder Test. CI-Lauf 52082332198 auf `a3a76dd`: alle vier Jobs `success`. |
| 5 Doku | **PASS** mit N2, N7 | Siehe Abschnitt 4. |
| Lauf auf 16-GB-Gerät, echtes 12B | **NICHT TESTBAR** | Kein Gerät mit 16 GB; Messungen mit echten Modellen waren untersagt (Inhaber testet die installierte App). Speicherdruck bleibt ungemessen. |
| Windows | **NICHT TESTBAR** | Nicht gebaut. Der Code ist plattformneutral; ohne Wächter endet der Server über `start_kill` und `child.wait()`, `Empty` kommt also auch dort erst nach dem Ende. Die CI-Konfiguration setzt die Variable des Ersatzservers auch unter Windows (`ci.yml`), den Lauf dort habe ich nicht eingesehen. |

### ADR 0327

| Folge laut ADR | Urteil | Beleg |
|---|---|---|
| Einlesen wartet auf ≤ 16 GiB, solange das Modell von „Gründlich“ geladen ist | **PASS** | `follow_model` hält einen `AnswerHold`, solange `resident_level()` `Some(Thorough)` meldet; `PausingParser` wartet auf `holds == 0`. Tests `on_16_gb_no_parse_starts_while_the_thorough_model_is_resident`, `on_16_gb_the_wired_thorough_model_holds_the_pause_until_the_end` (Verdrahtung, Ersatzserver). |
| … also bis zu 5 Minuten nach der letzten Antwort | **PASS** | Das Ende kommt aus `supervise` nach `idle_timeout` (ADR 0170, unverändert) über `Stopping` → `stop()` → `stopped()` → `Empty`. Probe PA: bei 1 s Leerlauf und 2 s verzögertem Prozessende bleibt `Thorough` bis 3,0 s gemeldet. |
| Weiterhin während jeder Antwort in „Gründlich“ | **PASS** | `PausingAnswerer` unverändert in Schritt 10; H1-Test `on_16_gb_the_wired_answerer_holds_the_pause_during_a_thorough_answer` (Gegenprobe G3 des Entwicklers rot). |
| Test mit kurzer Entladezeit zeigt das Weiterlaufen nach dem Entladen | **PASS** mit N1 | `with_a_short_idle_time_parsing_goes_on_once_the_thorough_model_is_unloaded` (echter `LlamaGenerator`, Ersatzserver, Leerlauf 1,5 s) grün, aber nur mit gesetzter Variable; im Workspace-Lauf ohne Variable übersprungen. |
| Über 16 GiB keine Änderung | **PASS** | `follow_model` kehrt bei `!is_active()` sofort zurück, keine Task. Test `above_16_gb_the_resident_model_holds_nothing_back`. |
| Andere Stufen halten nicht, Wechsel gibt frei | **PASS** | `thorough`-Prädikat nur für `Some(Thorough)`. Test `a_switch_to_another_level_lets_parsing_go_on`; Probe PB. |
| Oberfläche zeigt „wartet“ | **nicht umgesetzt** (N6) | ADR: „sollte“; im Auftrag nicht enthalten, im Bericht als offen genannt. Kein FAIL. |

## 1. Zustandsautomat von kb-llm (Code gelesen, Proben)

Alle Schreibzugriffe auf `State::slot` (`grep "slot = \|set_slot\|mem::replace"`):

| Stelle | Übergang | Meldung | Bewertung |
|---|---|---|---|
| `step`, toter `Running` | → `Empty` | `None` | richtig, Prozess beendet (`exited_now`). Fällt der Aufruf gleich auf `begin_start`, kann `None` mit dem neuen Wert zusammenfallen (watch zeigt nur den letzten Wert); für die Pause unschädlich. |
| `begin_start` | → `Starting{level}` | `Some(level)` | Laden zählt mit; `step` prüft `shutdown` davor, nach dem Fallenlassen startet nichts. |
| `begin_stop` (Wechsel, auch während des Ladens) | `mem::replace` → `Stopping` | keine (Stufe bleibt) | gewollt: Prozess läuft noch. Die Rückgabe `other => state.slot = other` setzt nur `Empty`/`Stopping` zurück, keine Änderung der Stufe. |
| `stopped` | `Stopping` → `Empty` | `None` | nach `server.stop().await`, also nach `wait_exit`. |
| `start_task`, Erfolg | `Starting` → `Running` | `Some(level)` (unverändert) | nur wenn `!shutdown.is_cancelled()` unter der Sperre. |
| `start_task`, Erfolg nach Fallenlassen | → `Stopping`, dann `stop`, `stopped` | – / `None` | `None` war schon durch `shut_down` gemeldet. |
| `start_task`, Erfolg, Slot schon `Stopping` (Wechsel während des Ladens) | `stop`, `stopped` → `Empty` | `None` nach dem Ende | richtig. |
| `start_task`, Fehler | `Starting`/`Stopping` → `Empty` | `None` | Prozess ist in jedem Fehlerpfad von `launch` beendet oder nie entstanden (`Stopped`/`Foreign` mit `stop().await`, `Exited`, Spawn-Fehler). |
| `supervise`, Absturz | `Running` → `Empty` | `None` | über `wait_exit`. |
| `supervise`, Leerlauf | `Running` → `Stopping`, `stop`, `stopped` | – / `None` | Leerlauflogik unverändert. |
| `shut_down` (Drop) | Slot unverändert | `send_replace(None)` | sofort, dokumentiert; danach kann kein `Some` mehr kommen (`begin_start` und `Running` prüfen `shutdown`). |

- **Neustart nach Absturz:** Absturz → `None` → nächster Aufruf → `Starting` → `Some`. Absturz während eines Stroms: `supervise` setzt `Empty` erst nach `wait_exit`. Test (Absturz über `/fake-exit`) grün.
- **Gleichzeitige Anfragen:** `send_if_modified` läuft unter der Sperre von `State`; jeder Übergang wird in Reihenfolge gemeldet. Verpasst `follow_model` einen kurzen Zwischenwert, sieht es den letzten: Ein verpasstes `None` zwischen zwei Thorough-Prozessen hält die Pause weiter (richtig, es lebt wieder einer), ein verpasstes kurzes `Some(Thorough)` (Start scheitert sofort) belegt keinen Speicher.
- **Stufenwechsel:** `Thorough` bleibt gemeldet, bis der alte Prozess beendet ist, dann `None`, dann die neue Stufe (Probe PB). F-F5 (alter Prozess vor dem neuen beendet) gilt unverändert.
- **Hängen bleiben (`Some(Thorough)` ohne Prozess):** In den regulären Pfaden nicht möglich. Zwei theoretische Altfälle des Automaten wirken jetzt auch auf das Einlesen (N3, N4).
- **Zu frühe Freigabe:** nur beim Fallenlassen des Generators (Ende der App, dokumentiert) und wenn der Wächter seine Frist überschreitet (N2, Probe PC).
- **Lebensdauer der Task:** `follow_model` startet genau eine Task (Schritt 8, einmal je `wire`). Sie endet, wenn der Sender fällt, also mit dem letzten `Arc<Shared>`: Generator, `supervise` (endet über `shutdown`), Start- und Stopp-Tasks, Leases in Strömen. Bleibt `Shared` nach dem Drop kurz am Leben, wartet die Task nur ohne Halt, weil `shut_down` `None` gemeldet hat. Kein Leck. `wire_after_store` ist async, die Task entsteht also in der Laufzeit.
- **Executor:** Die Task wartet nur mit `watch::Receiver::wait_for`; `hold`/`Drop` sind `send_modify` ohne gemeinsame Sperre mit kb-llm. Kein blockierender Aufruf, kein Mutex über `await`. `set_slot` sendet unter dem std-Mutex von `State`, `watch`-Senden blockiert nicht.
- **H3-Analogon:** Zwischen `Some(Thorough)` und dem Halt der Task liegt ein Wechsel der Task. Alle Aufrufe des Generators in der App gehen durch `RagAnswerer` (`kb-rag/src/answerer.rs`: `count_tokens`, `generate`, `check_level`) und damit durch `PausingAnswerer`, der vor dem Laden hält (gelesen). Kein neues Fenster.

## 2. Wirkungen auf kb-llm und seine Abnahme

- **Lebenszyklus, F11 bis F13, F29, F30, F36, F-F4-mac:** Der Zusatz ändert keinen Übergang, er meldet nur. Die Suite `lifecycle.rs` (15 bestanden, 1 ignoriert), `watchdog.rs` und die übrigen kb-llm-Tests sind grün. F36 (Leerlauf): Logik in `supervise` unverändert.
- **F46:** `resident_level` ist dokumentiert (Rustdoc und README), Bezeichner englisch, kein `unsafe` (F-F10).
- **F42:** Neue Logik hat einen Test über den echten Generator mit Ersatzserver und Wächter.
- **Öffentlicher Zusatz:** Die Abnahme verbietet keine weiteren öffentlichen Methoden; `loaded_level()` und `server_pid()` sind ein Präzedenzfall. `kb-core` ist unverändert, der `Generator`-Vertrag unberührt. Die App holt den Empfänger am konkreten Typ, bevor er zu `Arc<dyn Generator>` wird.

## 3. Tests und eigene Proben

- `RAGOXIDE_TEST_FAKE_LLAMA_SERVER=…/target/debug/kb-llm-fake-server cargo test -p ragoxide-app --test ingest_pause`: 21 bestanden, 0 fehlgeschlagen.
- Ohne die Variable (Workspace-Lauf) werden `with_a_short_idle_time_…` und `on_16_gb_the_wired_thorough_model_holds_the_pause_until_the_end` übersprungen und als „ok“ gezählt (N1).

Eigene Proben (Wegwerf-Test `kb-llm/tests/k1_probe.rs`, Leerlauf 1 s, Ersatzserver unter einem Ersatz-Wächter als Shell-Skript: startet den Server im Hintergrund, wartet auf das Ende seiner Standardeingabe, schläft dann *n* s, beendet den Server mit `kill -9` und endet):

| Nr. | Aufbau | Ergebnis |
|---|---|---|
| PA | *n* = 2, `count_tokens(Thorough)`, dann warten | bei 2,2 s: `resident = Some(Thorough)`, 1 Ersatzserver lebt, `loaded_level() = None` (Slot `Stopping`); `None` nach 3,0 s, dann 0 lebende. **Belegt K1 für das Entladen.** |
| PB | *n* = 2, `Thorough` geladen, dann `count_tokens(Fast)` | Meldungen: 2,01 s `None` (0 lebend), 2,05 s `Some(Fast)`. Vorher keine Änderung. **Belegt K1 für den Wechsel.** |
| PC | *n* = 8 (über `WATCHDOG_GRACE` = 5 s) | `None` nach 6,0 s, aber 1 Ersatzserver lebt noch (kb-llm hat den Wächter nach 5 s mit SIGKILL beendet, der Server ist verwaist). Danach von Hand beendet. → N2. |
| K1 | Gegenprobe: `Slot::Stopping => Some(None)` in `set_slot` | PA **rot** (`None` nach 2,23 s bei 1 lebendem Prozess); `the_resident_level_follows_load_unload_crash_and_drop` bleibt grün. |

Zur Frage im Auftrag: Ein Ersatzserver, der SIGTERM ignoriert, hilft nicht, weil weder kb-llm (`start_kill`) noch der Wächter (`child.kill()`) SIGTERM senden, sondern SIGKILL. Beobachtbar wird das Fenster über einen Wächter, der sein Ende verzögert (wie oben).

## 4. Doku

- `kb-llm/README.md`: `resident_level` richtig beschrieben, auch das sofortige `None` beim Fallenlassen. „Eine Stufe verschwindet erst, wenn ihr Prozess beendet ist“ gilt unter macOS nur, solange der Wächter binnen 5 s endet (N2).
- `app/README.md`: Abschnitt 16 GB, Handbuch macOS und neuer Abschnitt „Handbuch: Windows“ (H5) stimmen mit dem Code. „Liest ein: wird gelesen“ bis zu 5 Minuten richtig genannt.
- `app/BERICHT.md`: stimmt mit dem Code; Zeile K1 („nicht beobachtbar“) ist durch PA/K1 überholt (N7). Vorschlag zu H4 nachvollziehbar.
- `docs/todo.md`: stimmt; „Prüfung steht aus“ ist mit diesem Bericht nachzuziehen.

## Hinweise

- **N1 (Testlauf):** Die beiden Tests mit Ersatzserver, die ADR 0327 über den echten Generator belegen, laufen nur mit `RAGOXIDE_TEST_FAKE_LLAMA_SERVER` und gelten sonst als bestanden. Die CI setzt die Variable (Windows und macOS), lokal fehlt sie im üblichen `cargo test --workspace`. Vorschlag: den Ersatzserver in den App-Tests über `CARGO_BIN_EXE`-Weg oder einen Bau-Schritt finden statt überspringen, oder im README der App den Aufruf mit Variable nennen.
- **N2 (Altbestand F-F4-mac, wirkt jetzt auf die Pause):** Endet der Wächter nicht binnen `WATCHDOG_GRACE` (5 s), beendet kb-llm ihn mit SIGKILL, meldet das Ende und damit `None`, obwohl der Server noch läuft und verwaist (PC). Mit dem echten Wächter (SIGKILL an den Server, dann `wait`) nur denkbar, wenn das Beenden des Servers über 5 s dauert. Folge: Einlesen läuft neben einem noch lebenden 12B; zusätzlich lebt der Server weiter. Kein FAIL, aber in README und Rustdoc ehrlicher zu formulieren.
- **N3 (theoretisch, gelesen):** `start_task` startet `supervise` nur, wenn der Server nach dem Setzen von `Running` noch lebt (`exited_now().is_none()`). Stirbt er genau in diesem Fenster (Mikrosekunden nach `Ready`), bleibt der Slot `Running` mit totem Prozess, ohne Überwachung und ohne Entladen. `resident_level` bleibt dann `Some(Thorough)`, und die Pause hält, bis der nächste Aufruf des Generators den toten Slot erkennt. Vor ADR 0327 war das folgenlos, jetzt kann es das Einlesen bis zur nächsten Frage anhalten. Nicht reproduziert.
- **N4 (theoretisch, Altbestand):** Ein Panic in `start_task` ließe den Slot dauerhaft auf `Starting` und damit die Pause dauerhaft gehalten (der Generator wäre dann ohnehin unbrauchbar). Kein Pfad zu einem Panic gefunden.
- **N5 (dokumentiert):** Beim Fallenlassen des Generators kommt `None` sofort, der Server endet erst nach etwa 0,5 bis 0,7 s. Betrifft nur das Ende der App, in dem das Einlesen ohnehin abbricht.
- **N6 (offen aus ADR 0327 und H6):** Die Oberfläche zeigt eine wartende Datei weiter als „wird gelesen“, jetzt bis zu 5 Minuten nach einer Antwort in „Gründlich“. H4 (Vermerk zu H34 in den Abnahmen), H2 und H3 der Vorprüfung bleiben offen; H1 und H5 sind erledigt (H1-Test vorhanden, Handbuch Windows ergänzt).
- **N7 (Tests):** Die Reihenfolge „`None` erst nach Prozessende“ ist im Test des Entwicklers nicht gegen die Gegenprobe K1 abgesichert. Vorschlag: Probe PA (Ersatz-Wächter mit verzögertem Ende, unix) als Test übernehmen; dann wird K1 rot. Die Aussage im Bericht, das Fenster sei nicht beobachtbar, ist zu berichtigen.

## Nicht geprüft

- Lauf auf einem echten 16-GB-Gerät, echtes 12B, Speicherdruck und Auslagern (verboten bzw. kein Gerät).
- Windows-Bau und -Lauf (CI-Lauf dort nicht im Einzelnen eingesehen, nur Gesamtergebnis `success`).
- Die installierte App (Inhaber testet von Hand).
- N3 und N4 nur gelesen, nicht reproduziert.
