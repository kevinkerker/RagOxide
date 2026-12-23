# Prüfbericht Messprogramme macOS (Vorbereitung B17)

## Erster Durchgang (2026-12-23)

- Bereich: Branch `mac-measure-prep`, Commits `d00683e` und `54233e1` gegen `origin/main` (`git diff origin/main...origin/mac-measure-prep`): `kb-llm/examples/measure.rs`, `kb-models/examples/measure.rs`, `kb-index/examples/measure.rs`, `kb-hub/examples/measure.rs`, `kb-models/tests/common/mod.rs` (Last über `top` für C28), `kb-llm/tests/common/real.rs` (`command_line` öffentlich), READMEs der vier Pakete, `docs/todo.md`.
- Grundlagen: F38-mac (`docs/abnahme-kb-llm.md`), C28-mac und C30 (`docs/abnahme-kb-models.md`), E50 (`docs/abnahme-kb-index.md`), D45 (`docs/abnahme-kb-hub.md`), `docs/mac-release-plan.md` Abschnitt „Messungen auf dem Referenzgerät“; ADR 0186, 0258, 0300, 0301, 0303, 0309.
- Umgebung: MacBook Pro M6 (`Mac18,1`, 12 Kerne: 2 Super, 4 Performance, 6 Efficiency), 32 GB, macOS 27.2.1. Kein `llama-server` und keine Modelle lokal; es wurde nichts heruntergeladen. Auf dem Rechner lief Ollama (PID 49263 und 49327), fremd und unberührt.
- Arbeitsweise: Am Code wurde nichts geändert. Für die Hilfsfunktionen lief ein eigenes Prüfprogramm im Scratchpad: der gemeinsame Block (`run` bis `print_host`), `metal_system`, `memory`, `alive`, `wait_gone`, `OwnServer`, `gpu_log` und `all_layers_on_gpu` aus `kb-llm/examples/measure.rs` sowie `cpu_load_top` aus `kb-models/tests/common/mod.rs` unverändert per `sed` herauskopiert. Als Server dienten zwei Shell-Skripte (eines meldet „offloaded“-Zeilen und „server is listening“ und schläft dann, eines endet sofort) und ein selbst gebautes Programm `llama-server`, das nur schläft.

## Prüfpunkte

| Nr. | Kriterium | Urteil |
|---|---|---|
| P1 | `cargo fmt --all -- --check` | PASS |
| P2 | `cargo clippy --workspace --all-targets --locked -- -D warnings` | PASS |
| P3 | `cargo test --workspace --locked` mit `TMPDIR=/tmp/p17-17898/` | PASS (1.097 bestanden, 0 fehlgeschlagen, 4 ignoriert; Tests mit echten Modellen übersprungen) |
| P4 | `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked` | PASS |
| P5 | `cargo build --release --locked -p kb-llm -p kb-models -p kb-index -p kb-hub --examples --bins` | PASS (`measure`, `measure-hub`, `measure-llm`, `measure-models`, `kb-llm-watchdog`) |
| P6 | CI 51368112986 | PASS (Commit `54233e1`, beide Jobs grün, Windows-Runner) |
| P7 | Nur eigene Prozesse werden gezählt und abgewartet, kein fremder Server angefasst | PASS |
| P8 | Speicher und Metal ohne Administratorrechte und ohne `unsafe` | PASS |
| P9 | Kopf mit Fremdlast korrekt | PASS |
| P10 | Klare Meldungen ohne Variablen oder Modelle, Code 2 | PASS mit Hinweis H4 |
| P11 | Zweiter Serverstart in `measure-llm` für das Log (Port, Beenden) | PASS mit Hinweisen H1 und H3 |
| P12 | C28-Änderung schwächt den Test nicht (Lastregel), Gegenprobe | PASS |
| P13 | `measure` (kb-index) selbst ausgeführt, Ergebnis gelöscht | PASS |
| P14 | Windows-Zweige nicht schlechter | PASS |
| P15 | Programme decken F38-mac, C28-mac, C30, E50, D45 und den Plan ab (wiederholbar) | PASS mit Hinweis H2 |
| P16 | Echte Messwerte auf dem M6 | NICHT TESTBAR (B17, keine Modelle und kein Server lokal) |

## Nachweise

**P3.** 139 Testläufe, 1.097 bestanden, keiner fehlgeschlagen, also musste nichts wiederholt werden. 45 Meldungen „übersprungen“ stammen von Tests, die ohne `RAGOXIDE_TEST_*` laufen. Darunter ist `c28_a_query_runs_before_waiting_chunks`: Dass `cpu_load` mitkompiliert und läuft, zeigt P12.

**P7.**
- `wait_gone` fragt nur die übergebenen PIDs ab (`ps -o stat= -p <pid>`, Zombie zählt als beendet, höchstens 60 s, dann Warnung). Die PIDs kommen aus `own_processes`: `server_pid()` des eigenen Generators (Wächter), dazu dessen Kind über `pgrep -P <pid>`. Gewartet wird also nicht mehr auf irgendein `llama-server` wie bisher unter Windows (`tasklist /FI "IMAGENAME eq llama-server.exe"`).
- Beendet wird nur das eigene Kind aus `gpu_log` über `Child::kill`, per Handle und ohne Namenssuche. Ein `kill`, `pkill` oder `taskkill` auf fremde Prozesse kommt in keinem der vier Programme vor.
- `foreign_servers` liest nur `ps -axo pid=,ppid=,rss=,comm=` und nimmt das eigene Programm samt Kindern und Enkeln aus.
- Probe: Ein fremdes, selbst gestartetes `llama-server` (Geschwisterprozess) wird gelistet (`llama-server (PID 64684, 0.00 GB)`). Dasselbe Programm als Kind des Prüfprogramms wird nicht gelistet. Ollama erscheint mit 0,03 und 0,05 GB, das passt zum RSS aus `ps`. Ollama lief vor und nach der Prüfung mit unveränderten PIDs.
- `wait_gone` auf ein `sleep 3` wartete 3,05 s, danach `alive` = false.

**P8.**
- `unsafe` steht in keiner der geänderten Dateien.
- `footprint -f bytes -p <pid>` lief für eigene Prozesse als normaler Benutzer: Python-Prozess mit 600 MB ergab `phys_footprint 0.61 GB (Spitze 0.61 GB), resident 0.61 GB`, Werte gleich der Rohausgabe von `footprint`.
- Die Kategoriezeilen `IOAccelerator` werden richtig summiert. Gegenprobe am Finder: Rohwerte 1.032.192 B und 65.536 B ergeben 0,00 GB.
- `ioreg -r -c AGXAccelerator -d 1` liefert ohne Rechte „in Benutzung 0.19 GB, zugeteilt 6.51 GB“. `sysctl iogpu.wired_limit_mb` ist lesbar. Das Absenken nach ADR 0309 macht das Programm nicht, das bleibt beim Inhaber.
- `kb-hub` nutzt unter macOS `memory_stats().physical_mem` (resident), ohne eigenes `unsafe`.

**P9.** Kopf aus `measure` (kb-index):
```
Datum: 2026-12-23 16:49
Prozessor: Apple M6
Maschine: Mac18,1, 12 Kerne (2 Super, 4 Performance, 6 Efficiency), 32 GB, macOS 27.2.1
Freier Speicher vorher: 81 % frei (kern.memorystatus_level)
Fremdlast vorher: 10.9 % CPU über 5 s, Load { 2.48 3.87 7.74 }
Fremde Modellserver vorher: 2 Prozess(e), zusammen 0.08 GB resident: Ollama (PID 49263, 0.03 GB), ollama (PID 49327, 0.05 GB)
```
Die CPU-Last aus `top` stimmt mit `iostat -c 4 -w 1` überein (26 % gegenüber 17 bis 51 % je Sekunde während eines Baus). Mit 12 eigenen `yes`-Prozessen kamen 99,3 %, ohne sie 5 bis 6 %. Der gemeinsame Block ist in allen vier Programmen zeichengleich (`diff` von `// --- the machine and its foreign load` bis `fn print_host`).

**P10.** Gebaute Programme ohne Variablen bzw. mit leeren Ordnern ausgeführt:
```
$ measure-llm                       → rc=2
measure-llm: übersprungen, RAGOXIDE_TEST_LLAMA_SERVER_DIR ist nicht gesetzt
measure-llm braucht RAGOXIDE_TEST_LLAMA_SERVER_DIR (Ordner mit dem entpackten Archiv von llama-server der Plattform) und RAGOXIDE_TEST_APP_MODELS_DIR (Modellordner <id>/<path>)
$ (Server- und Modellvariable auf leeren Ordner) measure-llm   → rc=2
measure-llm: Dateien des Servers: /tmp/nope/llama-b12359/llama-server cannot be read: no file
$ (Kopie ohne kb-llm-watchdog daneben) measure-llm             → rc=2
measure-llm: kb-llm-watchdog fehlt neben …/measure-llm; zuerst bauen: cargo build --release -p kb-llm --bin kb-llm-watchdog --example measure-llm
$ measure-models                    → rc=2  (nennt Variable und die drei Modell-IDs)
$ measure-models foo 4              → rc=2  unbekannte Variante foo, erwartet embedder, reranker, fallback oder both
$ (leerer Modellordner) measure-models both 4                  → rc=2  embeddinggemma-2 fehlt in /tmp/nope
$ measure-hub                       → rc=2  Arbeitsordner fehlt; Aufruf: measure-hub <Arbeitsordner> [<Modellordner>] …
```
`measure` (kb-index) braucht weder Variable noch Modell.

**P11.** `gpu_log` mit dem Skript-Server, Befehlszeile `<wd> <server> -m /m/x.gguf --port 4711 --api-key abc -ngl all`:
- Der Server bekam `--port 55268`, einen frei ermittelten Port statt 4711. Die übrigen Argumente kamen unverändert an.
- Gefiltert kamen nur die Zeilen „GPU name“, „offloaded“ und „buffer size“ zurück. Das Urteil bei 49/49 und 3/4 war richtig „NEIN“, bei 5/5 „ja“, ohne „offloaded“-Zeile „unbekannt“.
- Nach „server is listening“ war der Server sofort beendet (`ps -p` leer, Rückkehr nach 0,14 s), ebenso der Lesethread.
- Endet der Server vorzeitig, kommt die Funktion sofort zurück (0,2 s) und wartet nicht 300 s.
- Ein Pfad mit Leerzeichen ergibt `Err` („Pfad mit Leerzeichen …“), eine Befehlszeile ohne `--port` ebenfalls `Err`.
- `ps -o command=` kürzt in einer Pipe nicht (929 Zeichen vollständig).
- Der Wächter wird mit `<wächter> <server> <argumente…>` gestartet (`kb-llm/src/server.rs`), die Zerlegung passt dazu.
- Kein Argument des Servers enthält Leerzeichen: Schlüssel hex, Zahlen, feste Wörter. Pfade werden geprüft.
- Der Lauf erfolgt erst nach `drop(generator)` und `wait_gone`, also ohne gleichzeitigen eigenen Server mit Modell.

**P12.** Die Änderung ergänzt `cpu_load` nur um einen macOS-Zweig. Grenze (`LOAD_LIMIT` 20 %, ADR 0186) und Prüfung in `real_models.rs` sind unverändert. Auf `main` lieferte `cpu_load` auf dem Mac immer `None`, weil es dort weder `powershell` noch `pwsh` gibt. Die 0,5 s wurden auf macOS also nie geprüft. Jetzt gilt die Grenze bei gemessener Last unter 20 %, wie es ADR 0186 und C28-mac verlangen; die Änderung verschärft also. Gegenprobe mit der unveränderten Funktion:

| Zustand | `cpu_load_top()` | Folge in C28 |
|---|---|---|
| Leerlauf | 6,1 % / 5,4 % | 0,5 s wird geprüft |
| 3 eigene `yes` | 30,5 % | Zeitgrenze entfällt, Vermerk |
| 12 eigene `yes` | 99,2 % | Zeitgrenze entfällt, Vermerk |
| Bau läuft parallel | 42,8 % / 25,8 % | Zeitgrenze entfällt, Vermerk |

Die Reihenfolge prüft der Test weiter immer. Die erste Probe von `top` (ohne Zeitspanne) wird verworfen. Die 50 % aus ADR 0258 gelten für Paket H, C28 bleibt bei ADR 0186.

**P13.** `target/release/examples/measure 500,1000`: Kopf wie unter P9, Tabelle mit 500 und 1.000 Einträgen, `add` 92/96 ms je 1.000, Suche 0,5 bis 1,9 ms, exakte Kosinus-Reihenfolge „yes“, Ordner 2,2/4,3 MB, rc=0. `target/kb-index-measure/` gab es vorher nicht und wurde danach gelöscht. Zusätzlich lief `measure-hub <Scratchpad-Ordner>` ohne Modellordner: Kopf korrekt, Kopieren 2.154 MB/s, Hashen 2.925 MB/s, Laden 1.632 MB/s, Wachstum resident 7,9 MB, rc=0. Der Arbeitsordner war danach leer und wurde entfernt.

**P14.** Gelesen, die Windows-Zweige im Einzelnen:
- Speicher in `kb-llm`: gleicher PowerShell-Ausdruck wie auf `main`.
- `kb-hub`: weiter `virtual_mem`.
- `kb-models`: weiter `PrivateMemorySize64`.
- Fremdlast unter Windows: Mittel über 5 s statt fünf Einzelproben; im README vermerkt.
- `kb-index`: Datum und Prozessor jetzt über CIM statt `PROCESSOR_IDENTIFIER`.
- Gewartet wird nur noch auf eigene PIDs statt auf jeden `llama-server.exe`. Das ist eine Verbesserung, weil ein fremder Server die Messung früher blockierte.

Kompiliert und lintet unter Windows grün laut CI (P6, Windows-Runner, `--all-targets` schließt die Beispiele ein). Neu unter Windows ist nur die Liste fremder Server über `tasklist`.

**P15.**
- F38-mac: Je Stufe misst das Programm `phys_footprint` mit Spitze, Metal im Prozess und im System (`ioreg`), die Grenze `iogpu.wired_limit_mb`, `-ngl`/`-ngld` aus der Befehlszeile und das Urteil „alle Schichten auf der GPU“ aus dem Log. Der Server läuft unter dem Wächter (ADR 0303).
- C28-mac und C30: Kopf mit Fremdlast, Speicher je Variante. Der Befehl für C28 steht im README.
- E50, D45: Kopf mit Prozessor, Datum und Fremdlast.
- Die Summe aus Antwortmodell, Embedder und Reranker (F38-mac, ADR 0301, Plan) ist Aufgabe des Berichts in B17 und nicht des Programms. Die Programme liefern die Einzelwerte dafür.

## Hinweise (kein FAIL)

**H1 (gering): Das Urteil „Alle Schichten auf der GPU“ sagt „ja“, auch wenn der eigene Server vor „server is listening“ endete oder nach 300 s nicht bereit war.**
Reproduktion mit dem Skript-Server `early` (meldet `offloaded 10/10 layers` und endet mit Code 1):
```
all: ja
  load_tensors: offloaded 10/10 layers to GPU
  (Server nach 300 s nicht bereit oder beendet)
```
Die Zeile in Klammern steht darunter, das Urteil wirkt aber sicherer, als es ist. Vorschlag: in diesem Fall „unbekannt“ ausgeben.

**H2 (kosmetisch): Ohne `IOAccelerator`-Zeilen gibt `memory` „davon Metal … -0.00 GB“ aus.**
Ursache: Die Summe eines leeren `f64`-Iterators ist in Rust `-0.0`. Reproduktion: `memory(<pid eines Python-Prozesses>)` ergibt `davon Metal (IOAccelerator, schmutzig) -0.00 GB`. Bei `llama-server` mit Metal tritt das nicht auf.

**H3 (gering): Der zweite Serverstart in `gpu_log` weicht in zwei Punkten vom Start der App ab.**
- Er entfernt die Variablen `LLAMA_*` nicht, anders als `spawn_process` in `kb-llm/src/server.rs` (F-F2). Ist eine solche Variable gesetzt, kann sich das Log vom eigentlichen Lauf unterscheiden.
- Er läuft ohne Wächter. Wird das Messprogramm in dieser Phase hart abgebrochen (Ctrl-C, `kill -9`), bleibt der Server als Waise stehen; `Drop` läuft dann nicht. Das wiegt gering, weil der Start bis „listening“ Sekunden dauert. Die README könnte erwähnen, dass man danach `ps` prüft.
- Die Lücke zwischen Ermitteln und Belegen des freien Ports ist theoretisch, bei einem lokalen Messlauf ohne Bedeutung.

**H4 (kosmetisch): `measure-llm` ohne Variablen meldet zuerst „übersprungen“ (aus `RealEnv::get`) und endet dann mit Code 2.** Die zweite Zeile ist klar. Die Meldung von `verify_server` ist englisch („cannot be read: no file“), der Rest deutsch.

## Nicht geprüft

- **Echte Messwerte (P16, B17):** F38-mac mit Metal, C28-mac und C30 mit den echten Modellen, E50 mit 5.000/100.000 Einträgen, D45 mit Modellordner. Es gibt keine Modelle und keinen `llama-server` lokal, und herunterladen war nicht erlaubt.
- Nicht gegen einen echten `llama-server b12359` geprüft:
  - ob das Log „offloaded N/M layers“ und „server is listening“ auf stderr schreibt (geprüft nur mit Skript-Server);
  - ob die Metal-Puffer des Servers in `footprint` als `IOAccelerator` erscheinen oder etwa als gemappte Modelldatei, der Wert „davon Metal“ also aussagekräftig ist;
  - `own_processes` über `pgrep -P` mit dem echten Wächter.
- Der Test `c28_a_query_runs_before_waiting_chunks` selbst lief ohne Modelle nur bis „übersprungen“. Geprüft ist die Lastfunktion (P12).
- Windows nur über CI und Lesen, nicht auf einem Windows-Rechner ausgeführt.

## Urteil

**PASS.** Kein FAIL. Die Hinweise H1 bis H4 sind gering bzw. kosmetisch. Die echten Messungen bleiben B17.
