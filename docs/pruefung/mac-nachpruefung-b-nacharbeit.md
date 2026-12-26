# Prüfung: Nacharbeit zu F44-mac und Hinweis R1 (Nachprüfung B18)

Stand 2026-12-26. Unabhängige Prüfung nach ADR 0011: Ich habe nichts gebaut und nichts korrigiert.

- Gegenstand: Branch `mac-docs-llama`, Commit `ce0f22c` (Diff `git diff main...mac-docs-llama`).
- Grundlage: Befund F44-mac (FAIL) und Hinweis R1 aus `docs/pruefung/mac-nachpruefung-b.md` (Branch `mac-nachpruefung-b`), ADR 0315, `docs/abnahme-kb-llm.md` (F40-mac, F44-mac, F-F12-mac) und `docs/abnahme-kb-rag.md` (F-I12-mac).
- Geprüft auf dem MacBook Pro M6 mit dem vorhandenen eigenen Bau `RagOxide-wt/b14/target/macos-bundle/llama-server/`, nicht neu gebaut. `--version`: `build 12359, commit b1b770d90`.

## Ergebnis

**F44-mac: PASS.** Die Nacharbeit behebt den Befund und R1 vollständig. Drei Nebenstellen außerhalb der READMEs nennen noch das Archiv (N1 bis N3). Sie sind gering und blockieren nicht.

| Punkt | Urteil |
|---|---|
| 1. Doku kb-llm und kb-rag, Text F-I12-mac | PASS |
| 2. Restliche veraltete Stellen | PASS (Suchmuster des Auftrags); Hinweise N1 bis N3 aus erweiterter Suche |
| 3. Doku praktisch befolgt | PASS (Serverprüfung in beiden Paketen bestanden) |
| 4. Nur Doku und Kommentare | PASS |

## 1. Doku in kb-llm und kb-rag, Text von F-I12-mac: PASS

Die Stellen aus dem Befund F44-mac, jeweils `kb-llm/README.md`:

| Stelle | Vorher | Jetzt |
|---|---|---|
| `:20` | `libllama-server-impl.dylib` und `lib*.1.dylib` über `@rpath` | Windows: Ordner mit DLLs. macOS: eigener Bau, ein statisches Programm ohne Bibliotheken (ADR 0315) |
| `:149` | Archiv `llama-b12359-bin-macos-arm64.tar.gz`, Server in `llama-b12359/`, elf Dateien mit SHA-256 | Ausgabeordner von `app/bundle/build-llama-server.sh <Ordner>`, `llama-server` direkt darin. Prüfung: vorhanden und `--version` nennt `build 12359, commit b1b770d90` |
| `:191` | `# entpacktes …macos-arm64.tar.gz` | Aufruf des Bauskripts, danach die Variable auf diesen Ordner |

Abgleich:

- **Mit `:24` und F40-mac:** widerspruchsfrei.
- **Mit dem Code** (`kb-llm/tests/common/real.rs:132-157`, `check_build`): Der Test prüft unter macOS das Programm `<Ordner>/llama-server` und dessen `--version`, der erwartete Text kommt aus `version` und `source` in `models.toml`. Das README beschreibt das richtig.
- **Mit dem Bauskript:** Es schreibt `llama-server` und `LICENSE` direkt in den Ausgabeordner (`build-llama-server.sh:114-115`), wie im README angegeben.
- **F44-mac:** Das README nennt jetzt die Laufzeit je Plattform einheitlich (Windows-Archiv, eigener Bau für macOS).

kb-rag (R1):

- **`README.md:167`, `:169`, `:179`:** auf den Ausgabeordner und die Prüfung über `--version` umgestellt. Das passt zu `verify_server` in `kb-rag/tests/real/mod.rs:247-273`.
- **Doc-Kommentare `real/mod.rs:36-38` und `:121-122`:** richtig.
- **`kb-llm/BERICHT.md:9` und `:27`, `kb-rag/BERICHT.md:15` und `:31`:** Der alte Wortlaut bleibt als Bericht stehen und ist mit „Überholt durch ADR 0315“ bzw. „Stand vor ADR 0315“ markiert. Das ist sinnvoll, denn ein Bericht ist Historie.
- **Neue Meldung in `kb-rag/BERICHT.md:31`:** „…/llama-server cannot be read: no file (RAGOXIDE_TEST_LLAMA_SERVER_DIR must name the folder of llama-server)“. Sie stimmt mit `real/mod.rs:252` überein und ist in Punkt 3 live bestätigt.

Abnahmetext F-I12-mac (`docs/abnahme-kb-rag.md`), Änderung laut Wortdiff:

- „das entpackte macOS-arm64-Archiv“ → „den Ordner mit dem eigenen Bau von `llama-server`“
- „geprüft werden dessen Dateien aus `models.toml`“ → „geprüft wird der Server nach F40-mac (Programm vorhanden, `--version` nennt Build und Commit aus `models.toml`)“
- Verweis „F-F12-mac (ADR 0315)“ ergänzt.

Bewertung: Der Sinn ist unverändert. Die Testmittel unter macOS folgen der kb-llm-Laufzeit nach F-F12-mac, der Server wird gegen `models.toml` geprüft, sonst gilt F-I12. Die Prüfart folgt jetzt wortgleich F40-mac und ADR 0315. Die Änderung ist rein sachlich, eine neue Anforderung kommt nicht hinzu, eine bestehende fällt nicht weg. Der Eintrag in `docs/todo.md` beschreibt die Nacharbeit zutreffend.

## 2. Restliche veraltete Stellen: PASS, mit Hinweisen

`grep -rn "bin-macos-arm64\|llama-b12359/" --exclude-dir=target --exclude-dir=node_modules` findet nur noch:

- **Prüfberichte:** `docs/pruefung/app.md:369`, `kb-llm.md:426`, `messprogramme-macos.md:66`, `kb-rag.md:155` und `:174`. Historisch, zulässig.
- **Berichte:** `kb-llm/BERICHT.md:9`, `kb-rag/BERICHT.md:15` und `:31`. Als überholt markiert, siehe Punkt 1.
- **Testdaten:** `kb-rag/tests/server_processes.rs:48`, `:57`, `:268`. Das sind beliebige Prozesspfade für die Auswertung der Prozessliste (Pfad mit Leerzeichen, Wächter-Befehlszeile), keine Aussage über den Aufbau des Servers. Unschädlich.

Eine erweiterte Suche (`archiv|unpacked|entpack|dylib` in READMEs, Tests und Beispielen von kb-llm und kb-rag) findet drei Nebenstellen. Keine davon ist ein README-Text zu F44-mac, keine ändert Verhalten:

- **N1 `kb-llm/examples/measure.rs:634`:** Die Meldung beim Überspringen nennt `RAGOXIDE_TEST_LLAMA_SERVER_DIR` „Ordner mit dem entpackten Archiv von llama-server der Plattform“. Unter macOS ist das falsch, und die Meldung ist für B17 sichtbar. Der Abschnitt im README (`:191`) ist richtig.
- **N2 `kb-rag/tests/real_models.rs:15`:** Der Modulkommentar sagt „The server is the program of the archive `models.toml` lists for this platform“. Unter macOS gibt es kein Archiv mehr.
- **N3 `kb-rag/README.md:231`:** „wählt Archiv, Wächter und Prozessliste je Plattform“. Unscharf, aber vertretbar, weil Windows weiter ein Archiv nutzt.

Empfehlung: N1 und N2 bei nächster Gelegenheit nachziehen, N1 vor B17.

## 3. Doku praktisch befolgt: PASS

Vorgehen wie in `kb-llm/README.md:149` und `kb-rag/README.md:167-182`, ohne Neubau:

- `TMPDIR=/tmp/np/`
- `RAGOXIDE_TEST_LLAMA_SERVER_DIR=…/b14/target/macos-bundle/llama-server` (darin direkt `llama-server` und `LICENSE`)
- `RAGOXIDE_TEST_APP_MODELS_DIR=/tmp/np/models` (leer)
- Wächter vorher mit `cargo build -p kb-llm --bin kb-llm-watchdog` gebaut.

| Lauf | Ergebnis |
|---|---|
| kb-llm: `cargo test -p kb-llm --test real_server real_token_counts -- --nocapture` | Serverprüfung bestanden. Abbruch danach erwartet: „the model of Fast with drafter is required in /tmp/np/models“ (`real_server.rs:58`, nach `verify_server` in `:50`) |
| Gegenprobe kb-llm, Variable auf leeren Ordner | „/tmp/np/leer/llama-server cannot be read: no file“ (`:50`), also scheitert die Serverprüfung wirklich |
| kb-rag: `cargo test -p kb-rag --test real_models -- --nocapture` (3 Tests) | Wächter gefunden, Serverprüfung bestanden. Abbruch danach erwartet an der ersten Modelldatei: „/tmp/np/models/embeddinggemma-2/onnx/model_q8_acc4.onnx cannot be read: no file“ (`verify` prüft erst den Server, dann die Modelle, `real/mod.rs:96-99`) |
| Gegenprobe kb-rag, Variable auf leeren Ordner | „/tmp/np/leer/llama-server cannot be read: no file (RAGOXIDE_TEST_LLAMA_SERVER_DIR must name the folder of llama-server)“ |

Prozesse: Es wurde kein Server gestartet, weil alle Läufe vor dem Start endeten. `pgrep -fl "llama-server|kb-llm-watchdog"` gab davor und danach Exit 1. `/tmp/np` ist entfernt.

Nicht geprüft: Läufe mit echten Modellen (B17).

## 4. Nur Doku und Kommentare: PASS

`git diff --stat main...mac-docs-llama` zeigt 8 Dateien, +23/−19:

- `docs/abnahme-kb-rag.md`, `docs/todo.md`
- `kb-llm/BERICHT.md`, `kb-llm/README.md`, `kb-rag/BERICHT.md`, `kb-rag/README.md`
- `kb-llm/tests/common/real.rs`, `kb-rag/tests/real/mod.rs`

In den beiden `.rs`-Dateien ändern sich nur `///`-Zeilen: Ein Filter auf geänderte Zeilen ohne `///` liefert nichts. Code-Verhalten bleibt unverändert. `cargo fmt --all --check` ist sauber.
