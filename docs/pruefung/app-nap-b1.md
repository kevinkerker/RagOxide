# Prüfbericht B1: Aktivität gegen App Nap

- **Datum:** 2026-12-26, 22:30 bis 23:30
- **Gegenstand:** Branch `mac-reload-speed` bei `14573c7`: `app/src/activity.rs` (`Activity`, `AwakeAnswerer`, `AwakeIngestor`), Haken in `app/src/lazy.rs` (`Slot::hold`), Verdrahtung in `app/src/wiring.rs`, Tests `app/tests/app_nap.rs`, ADR 0324 (vorgeschlagen), Nacharbeit B1 in `app/BERICHT.md`, `app/README.md`, `docs/todo.md`.
- **Maßstab:** F-O3, F-O19, O47, O48 bzw. O48-mac (`docs/abnahme-app.md`); ADR 0078, 0207, 0245, 0324; Lizenzliste in `deny.toml`. Hintergrund: Befund B1 in `docs/pruefung/messung-b17-m6-pruefung-2.md` (Branch `mac-messung-b17`).
- **Prüfer:** unabhängig nach ADR 0011, hat nicht gebaut und nichts korrigiert.
- **Hinweis des Koordinators (während der Prüfung):** Der Inhaber hat entschieden: App Nap wird über eine Aktivität während der Arbeit verhindert (ADR 0324, wird nach dem Merge „angenommen“). Der Status „vorgeschlagen“ im Branch ist deshalb kein Befund. Den Speicher nach dem Entladen nimmt er hin (ADR 0325 auf `main`). Der Speicherteil ist deshalb nur darauf geprüft, ob die Begründung trägt.
- **Belege:** `~/ragoxide-mess/b1-pruefung/`, darin `pb1-neu.log` (Messung), `pb1-neu-ingest.log` (Einlesen), `pb1.py` und `pb1ingest.py` (Skripte), `neg.sh` und `neg.log` (Gegenproben), `checks.txt` (fmt, clippy, Tests, cargo-deny).

## Gesamturteil

**PASS**, mit Hinweisen H1 bis H6. Kein FAIL.

Die Behebung wirkt in der gebauten App. Bei ausgeblendetem Fenster schläft die App im Leerlauf weiter (alle Threads Priorität 4). Eine Suche über MCP hebt die Drosselung auf: warm nach 150 s Leerlauf 1,48 s, erste Suche nach dem Entladen 2,14 bzw. 2,17 s. Vor der Behebung waren es 15,7 s bzw. rund 19,7 s (B17 und Nacharbeit). Der Wächter ist korrekt. Die Tests fallen bei sieben von acht Gegenproben rot aus. Die achte zeigt eine Lücke im Test (H1), die meine Messung schließt.

## Urteil je Punkt

| Punkt | Urteil | Begründung, Reproduktion |
|---|---|---|
| 1 Korrektheit des Wächters | **PASS** | Siehe Abschnitt 1. Zähler und Thread hängen unter einem Mutex. Das Ende ist auch bei Abbruch, Panic, gedropptem Strom und Fehlern sicher (RAII). Es gibt einen Thread je Arbeitsphase und keinen je `Activity`. Auf dem Executor wartet nichts blockierend. Im Leerlauf läuft keine Aktivität (gemessen). Die Windows-Fassung ist ein No-op, per Code gelesen und als Stellvertreter-Crate für `x86_64-pc-windows-msvc` mit clippy übersetzt. Ein `cargo check` der App für Windows ist NICHT TESTBAR, siehe unten. |
| 2 Abdeckung | **PASS** mit H2 | Suche und Frage laufen über Oberfläche und MCP durch dieselbe `KnowledgeBase` mit `AwakeAnswerer`. Abgleich und Modellarbeit (Parser, Chunker, Embedder, Reranker, auch aus `watch`) sind ebenfalls erfasst. Es bleiben Lücken ohne Aktivität (H2). Das Einlesen bei ausgeblendetem Fenster ist trotzdem nicht gedrosselt: gemessen 5,3 s gegen 7,5 s bei sichtbarem Fenster. |
| 3 Tests und Gegenprobe | **PASS** mit H1 | 3 von 3 grün. Gegenproben M1 bis M8 im Wegwerf-Worktree: sieben rot, M5 grün (H1). |
| 4 Eigene Messung | **PASS** | Siehe Abschnitt 4. Die Werte stimmen mit denen des Entwicklers auf rund 0,05 s überein. |
| 5 Speicheraussage, ADR, Doku | **PASS** mit H3 und H4 | Die Begründung „Allokator behält freigegebenen Speicher“ trägt. Mein `vmmap` der App bestätigt sie (Abschnitt 5). ADR 0324 hat vier Optionen und Folgen. In der Doku gibt es Kleinigkeiten (H3, H4). |
| 6 fmt, clippy, Tests | **PASS** | `cargo fmt --all --check` ist sauber. `cargo clippy --workspace --all-targets --locked -- -D warnings` ist sauber, ebenso mit `--all-features`. `cargo test --workspace --locked --no-fail-fast` (TMPDIR=/tmp/prb1): 1.128 bestanden, 0 fehlgeschlagen, 4 ignoriert. |
| Lizenzen | **PASS** | `objc2-foundation` 0.3.2 und `block2` 0.6.2 stehen laut `Cargo.toml` der Crates unter MIT, das in `allow` steht. Beide sind nur für macOS eingebunden (`cargo tree --target x86_64-pc-windows-msvc -i …`: nicht enthalten). Das Lockfile wächst nur um zwei Kanten. `cargo deny check licenses bans sources` (0.22.3, lokal): „bans ok, licenses ok, sources ok“, dieselben Doppelversionswarnungen wie auf `main` und keine neue. |

### Kriterien

| Kriterium | Urteil | Begründung |
|---|---|---|
| F-O3 | **PASS** | Laden bei erster Nutzung unverändert (`acquire`, `spawn_blocking`). Die Aktivität beginnt vor dem Laden (`hold` vor `acquire`), Test `loading_and_using_the_models…`. |
| F-O19 | **PASS** | Das Entladen läuft unverändert: Footprint 2,2 GB auf 0,5 bis 0,64 GB, das nächste Laden ist in der Messung sichtbar. Das Ende der Aktivität kommt im `UseGuard` vor `last_used` und `busy`, die Leerlaufzeit ändert sich nicht. Das Fallenlassen hält keine Aktivität. Das ist richtig, denn die App darf dann schlafen. |
| O47 | **PASS** | `tests/lazy.rs` und `app_nap.rs` sind grün, auch auf einer Laufzeit mit einem Thread. `Activity::begin` startet unter einem std-Mutex höchstens einen OS-Thread, `Drop` nimmt den Mutex kurz. Der Aktivitäts-Thread hält ihn nur zum Prüfen, denn `Condvar::wait` gibt ihn frei. Es gibt kein Warten auf einem Executor-Thread. |
| O48-mac (2), Stichprobe | **PASS** (Messkriterium, nicht bindend) | Warm 1,47 bis 1,52 s, erste Suche nach dem Entladen 2,14 und 2,17 s. Das Laden kostet rund 0,65 s. Der Abstand zu den 10 s aus ADR 0078 ist groß. Es sind je zwei Werte statt zehn; bindend misst Phase 2. |
| ADR 0207 | **PASS** | Im Diff gibt es kein `unsafe`. Der Workspace-Lint `unsafe_code = "deny"` greift weiter (clippy sauber). Nachgeprüft: In `objc2-foundation` 0.3.2 ist `endActivity` `pub unsafe fn`, `performActivityWithOptions_reason_usingBlock` ist sicher. Die Begründung für die Abweichung trägt. |
| ADR 0245 | **PASS** | 5 Minuten und Entladen unverändert. Die Folge „erste Suche nach dem Entladen wartet auf das Laden“ ist mit 2,1 s jetzt so klein wie angenommen. |
| ADR 0324 | **PASS** | Kontext mit Belegen, vier Optionen (Info.plist, Aktivität, QoS, nichts tun), Entscheidung mit begründeter Abweichung im Mittel, Folgen (Dateien, Abhängigkeiten, Test, `llama-server` nicht gemessen, Speicher, Windows). Status „vorgeschlagen“ ist laut Koordinator kein Befund. |

## 1. Wächter im Einzelnen (Code gelesen)

- **Zähler-Rennen:** `wanted`, `thread` und `active` liegen in einem `Mutex<Demand>`. Endet die letzte `Activity`, während der Thread noch nicht im Block ist, sieht der Block `wanted == 0` und endet sofort. Ein `begin` in diesem Fenster findet `thread == true` und startet keinen zweiten Thread. Der Block sieht dann `wanted > 0` und wartet. Der Thread setzt `thread = false` unter demselben Lock, mit dem er das Ende feststellt. Ein `begin` danach startet einen neuen Thread. Zwei Systemaktivitäten überlappen höchstens kurz, und das schadet nicht. Ein verlorenes Wecken ist nicht möglich: Prüfen und `wait` laufen unter dem Lock, die Schleife prüft nach jedem Aufwachen neu.
- **Ende nach der letzten Arbeit:** Das Ende hängt an `Drop`, gilt also auch bei Fehlerpfad (`?` in `ask`), Abbruch (gedroppte Future), Panic (Unwind ruft `Drop`, Vergiftung wird mit `PoisonError::into_inner` übergangen) und gedropptem Antwortstrom (die `map`-Closure besitzt die `Activity`). Gegenproben M6 und M8 zeigen, dass ein fehlendes Wecken oder Herunterzählen rot wird.
- **Kein Thread-Leck:** Es gibt einen Thread je Phase mit `wanted > 0`. Er endet, wenn der Zähler auf 0 fällt. Schlägt `spawn` fehl, wird `thread` zurückgesetzt und das nächste `begin` versucht es neu.
- **Leerlauf:** In der Messung liefen während 30 Proben im Leerlauf alle Threads mit Priorität 4 bei 0 % CPU (Abschnitt 4). Die App schläft also weiter.
- **Nicht-macOS:** `Activity` ist dort ein leerer Typ mit leerem `Drop`, `wanted()` gibt 0 zurück, `active()` gibt `false` zurück. Die Hüllen rufen nur weiter. `cargo check -p ragoxide-app --target x86_64-pc-windows-msvc` ist **NICHT TESTBAR**: Das Target ist installiert, aber C-Abhängigkeiten (`aws-lc-sys`, `zstd-sys`) lassen sich ohne MSVC-Header auf dem Mac nicht übersetzen. Ersatzweise habe ich `activity.rs` unverändert in eine Stellvertreter-Crate mit `kb-core` und denselben Abhängigkeiten gelegt. `cargo clippy --target x86_64-pc-windows-msvc --all-targets -- -D warnings` lief dort sauber, ebenso für macOS. Die Änderungen in `lazy.rs` und `wiring.rs` sind plattformunabhängig. Die CI unter Windows bleibt der eigentliche Beleg.

## 2. Abdeckung

Erfasst:

- Suche und Frage der Oberfläche (`Backend::search`, `ask`, `ask_again`) und über MCP (`kb-mcp/src/tools.rs`: `kb.search`, `kb.ask`). Beide gehen über dieselbe `KnowledgeBase`, deren Answerer in `wiring.rs` mit `AwakeAnswerer` umhüllt ist. Die Frage hält die Aktivität, bis `Backend::forward` bzw. das MCP-Werkzeug den Strom zu Ende gelesen und fallen gelassen hat. Das deckt auch den Start von `llama-server` und die Generierung ab.
- Abgleich (`Backend::sync`) über `AwakeIngestor`.
- Einlesen aus `watch` (auch der erste Durchlauf beim Start und nach `add_folder`): `IngestionParser::parse` (Parser-Worker), `LazyChunker::chunk` und das Einbetten halten `UseGuard` und damit eine Aktivität.

Lücken ohne Aktivität (H2):

- Im Einlesen aus `watch` laufen das Hashen jeder Datei (`process.rs`, vor `parse`), das Schreiben in Index und Speicher (nach dem Einbetten) und die Prüfung der Ordner ohne Aktivität. Zwischen Parser, Chunker und Einbetten fällt der Zähler kurz auf 0, wenn keine andere Arbeit läuft. Dann endet die Systemaktivität womöglich, und beim nächsten Schritt startet ein neuer Thread.
- Download und Bereitstellen von Modellen (`ModelHub`, Prüfsummen über mehrere GB) und der Neuaufbau des Index beim Start halten keine Aktivität. Beim Start ist das Fenster in der Regel sichtbar.
- Die Annahme einer MCP-Anfrage selbst läuft noch gedrosselt. In der Messung machte das keinen messbaren Unterschied: 1,48 s gegen 1,47 s direkt danach.

Wirkung gemessen: Eine PDF (300 KB, 29 Abschnitte) wurde nach 150 s Leerlauf bei ausgeblendetem Fenster in 5,3 s eingelesen, mit sichtbarem Fenster in 7,5 s (inklusive erstem Laden des Embedders). Während der Arbeit lief die App mit Priorität 20 statt 4. Für ein einzelnes Dokument greift die Abdeckung also. Ein großes Ersteinlesen mit vielen großen Dateien bei verdecktem Fenster ist nicht gemessen.

## 3. Tests und Gegenproben

`cargo test -p ragoxide-app --test app_nap`: 3 bestanden. Gegenproben in einem Wegwerf-Worktree (`RagOxide-wt/prb1neg`, inzwischen entfernt), je eine Mutation, dann derselbe Test (`neg.sh`, `neg.log`):

| Mutation | Ergebnis |
|---|---|
| M1 `Slot::hold` ohne `Activity` | rot (`loading_and_using_the_models…`) |
| M2 `search` ohne Aktivität | rot („search without activity“) |
| M3 `ask`: Aktivität endet vor dem Strom | rot („answer without activity“) |
| M4 `sync` ohne Aktivität | rot („synchronisation without activity“) |
| M5 Block läuft direkt, ohne `performActivityWithOptions` | **grün** (H1) |
| M6 `Drop` weckt den Thread nicht | rot (zwei Tests: „the system activity did not end“) |
| M7 `watch` hält eine Aktivität | rot („watching holds an activity“) |
| M8 `Drop` zählt nicht herunter | rot (alle drei) |

## 4. Eigene Messung

Ablauf:

- **Bau:** `cargo build --release -p ragoxide-app --locked --features tauri/custom-protocol` im Worktree bei `14573c7`. Diese Feature-Wahl entspricht dem Fingerabdruck des Entwicklerbaus.
- **Bundle:** eine Kopie des Bundles von `main` (`~/ragoxide-mess/b1/RagOxide-old.app`), darin nur `ragoxide` ersetzt, ad-hoc signiert. `kb-parse-worker` und `ragoxide-mcp` ändern sich durch den Branch nicht.
- **Daten:** APFS-Klon von `~/ragoxide-mess/o2/home` unter `/tmp/pb1/h` mit 1.019 Dokumenten. Im Klon ist zusätzlich der überwachte Ordner `/private/tmp/pb1/drop` eingetragen. Das Original ist unverändert.
- **Steuerung:** eigenes `HOME`, `TMPDIR=/tmp/pb1/t/`. Das Fenster wurde 6 s nach dem Start über die eigene PID ausgeblendet (`NSRunningApplication … ProcessIdentifier`) und am Ende so beendet.
- **Messung:** Suche über `ragoxide-mcp` (`search`, 8 Treffer, Reranking von 20 Kandidaten). Thread-Prioritäten mit `ps -M`: alle 30 s im Leerlauf und alle 0,4 s während jeder Suche.
- **Bedingungen:** keine laufende VM (`tart list`), 1-Minuten-Last zu Beginn 3,23, am Ende 2,11.
- **Abgebrochener erster Lauf:** Ein erster Lauf um 22:55 wurde nach der ersten Suche abgebrochen, weil das Skript die Prioritäten falsch auslas. Der Klon wurde danach neu angelegt.

| | Prüfer (neu) | Entwickler (neu) | vor der Behebung (Entwickler, „alt“) |
|---|---|---|---|
| erste Suche nach dem Start | 2,24 s | 2,27 s | 2,14 s |
| warme Suche direkt danach | 1,48 s | 1,44 s | 1,44 s |
| warme Suche nach Leerlauf, Modelle geladen | 1,48 s (150 s), 1,47 s danach | 1,48 s (60 s) | 15,67 s |
| erste Suche nach dem Entladen | 2,14 / 2,17 s | 2,09 / 2,09 / 2,11 s | 19,10 / 19,73 / 19,89 s |
| warme Suche nach dem Entladen | 1,51 / 1,52 s | 1,44 s | 14,99 bis 15,70 s |
| Prioritäten im Leerlauf | ab 30 s nach der Nutzung alle 4, 0 % CPU (alle Proben) | alle 4 | alle 4 |
| Prioritäten während einer Suche | 54 bis 62 Threads mit 20 (eine Probe vor dem Start der Arbeit: 4) | 31 bzw. 20 | 4 |
| direkt nach einer Suche | wieder alle 4, noch 323 bis 564 % CPU (ONNX-Threads laufen aus) | 4 | 4 |

Die Behebung wirkt wie beschrieben. Bei sichtbarem Fenster laufen die Threads mit 31, während der Aktivität im ausgeblendeten Fenster mit 20. Die Suche ist trotzdem gleich schnell (H5, nur Beobachtung).

Speicher (`phys_footprint`): vor dem ersten Laden 194,1 MB, nach der Nutzung 2.233 MB, nach dem Entladen 495,1 MB und 642,0 MB. Das deckt sich mit den 541 bis 677 MB des Entwicklers.

## 5. Speicheraussage

Geprüft habe ich nur, ob die Begründung trägt, nicht einen Fix (ADR 0325). `vmmap -summary` gegen die App nach dem zweiten Entladen (Footprint 612,3 MB):

- `DefaultMallocZone`: 961 MB resident, davon 174 MB belegt („ALLOCATED“), Fragmentierung 71 %.
- Regionen „Malloc Small (empty)“ 619 MB resident (317 MB dirty), „Malloc Large (empty)“ 394,5 MB resident und dirty.

Das sind leere, freigegebene Regionen von libmalloc. Die Begründung des Entwicklers trägt: Nach dem Entladen lebt kein großes Objekt mehr, der Allokator behält den Speicher. In der App sind 174 MB belegt statt 9,8 MB im Programm ohne Fenster. Das ist der übrige Zustand der App (Speicher, Index, Tokenizer usw.) und ändert die Aussage nicht.

Die Rohwerte des Entwicklers (`b1-cli-memory.txt`) passen nicht ganz zu den Footprints: Runde 1 hat 105 MB dirty in der Zone bei 440 MB Footprint, Runden 2 und 3 haben 621 MB dirty bei 456 MB Footprint. Die Regionstabelle ist dort nicht mitgeschrieben. Die Zahlen „622 MB resident, 9,8 MB belegt“ stimmen, sie zeigen aber nicht allein, woraus der Footprint besteht. Mein `vmmap` mit Regionen schließt diese Lücke (H3).

## Hinweise

- **H1 Test belegt die Systemaktivität nicht:** `active` wird im Block gesetzt. Läuft der Block ohne `performActivityWithOptions` (Gegenprobe M5), bleiben alle drei Tests grün. Die Aussage in `app/BERICHT.md`, das „belegt also, dass `NSProcessInfo` den Block ausführt“, trifft daher nicht zu. Dass die Aktivität wirkt, belegt nur die Messung mit der gebauten App (Abschnitt 4). Vorschlag: Diese Grenze im Bericht nennen. Ein Test der Wirkung bräuchte die App-Nap-Umgebung und ist wohl kein Unit-Test.
- **H2 Lücken in der Abdeckung** (Abschnitt 2): Hashen, Schreiben in Index und Speicher und die Pausen zwischen den Schritten im Einlesen aus `watch` laufen ohne Aktivität, ebenso Modell-Download und Bereitstellen. Für ein Dokument gemessen ohne Wirkung; ein großes Ersteinlesen oder ein Download bei verdecktem Fenster ist nicht gemessen. Vorschlag: im ADR unter Folgen nennen oder eine Aktivität je Einlese-Durchlauf bzw. Download halten.
- **H3 Doku-Verweise:** ADR 0324 und `app/BERICHT.md` verweisen auf `docs/pruefung/messung-b17-m6.md`. Diese Datei gibt es nur im Branch `mac-messung-b17`, nicht auf `main` und nicht in diesem Branch. Beim Prüfbericht `-pruefung-2` steht der Branch dabei, hier nicht. `app/BERICHT.md` sagt „`cargo deny` läuft nur in der CI (Windows)“, lokal ist es installiert und läuft sauber (siehe Lizenzen). Zur Speicherbegründung siehe Abschnitt 5.
- **H4 `docs/todo.md` nach dem Merge:** Der Branch fügt unter „Wartet auf dich“ einen neuen B1-Eintrag hinzu. Auf `main` steht seit `0156fa2` schon ein B1-Eintrag („in Arbeit im Branch `mac-reload-speed`“, Zeile 26). Der Merge ist konfliktfrei (`git merge-tree`), danach stünden aber zwei B1-Einträge da, der alte mit „Muss vor dem Mac-Release behoben sein“. Der neue Eintrag nennt außerdem „Entscheidung nach der Messung in Phase 2“ zum Speicher; das hat ADR 0325 überholt. Beim Merge zusammenführen.
- **H5 Priorität 20 statt 31:** Mit der Aktivität laufen die Threads bei ausgeblendetem Fenster mit Priorität 20. Die Dauer der Suche entspricht dem sichtbaren Fenster. Nur Beobachtung, kein Handlungsbedarf.
- **H6 `#[must_use]` fehlt an `Activity::begin`:** Ein Aufruf `Activity::begin();` ohne Bindung beendet die Aktivität sofort und fällt nicht auf (clippy pedantic meldet `must_use_candidate`, der Workspace prüft pedantic nicht). Alle heutigen Aufrufe binden den Wert. Vorschlag für später.

## Nicht geprüft

- `cargo check` bzw. clippy der App für Windows: Die C-Abhängigkeiten lassen sich auf dem Mac nicht übersetzen. Ersatz war die Stellvertreter-Crate; der Beleg bleibt die Windows-CI.
- Frage mit echtem `llama-server` bei ausgeblendetem Fenster: Ob App Nap den Kindprozess drosselt, ist nicht gemessen (wie im ADR). Die Aktivität der App wird während der Antwort gehalten, das ist per Code und Test belegt.
- Prioritäten des `kb-parse-worker`: Das Skript hat den kurzlebigen Prozess in den Proben im Abstand von 0,4 s nicht erfasst. Die Dauer des Einlesens zeigt keine Drosselung.
- Großes Ersteinlesen und Modell-Download bei verdecktem Fenster (H2).
- Laststand beim Einlese-Lauf: Der Kontrolllauf für das Einlesen startete bei einer 1-Minuten-Last von 5,23, über der Schwelle von 4; am Ende lag sie bei 8,24, durch fremde Prozesse. Die Zeiten dort (5,3 s und 7,5 s) sind deshalb nur qualitativ. Die Hauptmessung (Abschnitt 4) lief unter der Schwelle. Ein erster Einlese-Versuch in der Hauptmessung zählte wegen eines Fehlers im Skript (falscher Ausschnitt der Dokumentliste) nicht. Das Dokument war eingelesen, die Zeit ist nicht verwertbar.
- O48-mac mit je zehn Werten: nur je zwei Werte als Stichprobe.

## Aufgeräumt

Wegwerf-Worktree `RagOxide-wt/prb1neg` entfernt, `/tmp/pb1` (Klon, Bundle-Kopie) und `/tmp/prb1` gelöscht, die Stellvertreter-Crate im Scratchpad gelöscht. Es laufen keine eigenen Prozesse mehr. Die Rohdaten liegen in `~/ragoxide-mess/b1-pruefung/`.
