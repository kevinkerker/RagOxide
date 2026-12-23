# Prüfbericht Paket H (Einlesen, kb-ingest)

## Erster Durchgang (2026-12-11)

- Commit/Bereich: Branch `paket-h-kb-ingest`, Basis `f868d7f`, Änderungen uncommittet (Stand Worktree 2026-12-11)
- Spezifikation: `docs/abnahme-kb-ingest.md` Fassung 4 (H01–H56, F1–F14), mit `docs/abnahme-kb-core.md` Fassung 12 (auf `main`)
- Geprüft wurde in einer eigenen Kopie des Worktrees mit eigenem Zielordner und `CARGO_BUILD_JOBS=6`. Im Worktree selbst habe ich nichts geändert (`git status` ist vorher und nachher gleich).

### Gesamturteil: FAIL

Es gibt zwei Blocker. Beide habe ich mit eigenen Tests reproduziert.

- **B1 (F3, H33):** Das Aufräumen nach einem Abbruch oder Fehler löscht Chunks und Inhalt, solange der Datensatz noch `Indexed` mit Hash ist. Danach gibt es Datensätze `Indexed` ohne Chunks, und weder der nächste Lauf noch `Full` repariert das.
- **B2 (H45, F13):** Die Prüfung „Junction oder Link“ öffnet den Analysepunkt ohne Freigabe für andere. Hält ein anderer Lauf oder ein anderes Programm die Junction gerade offen, gilt sie als symbolischer Link. Dann werden alle Dokumente dahinter entfernt.

Alle übrigen Kriterien sind PASS. Der Teil „echter Cloud-Platzhalter“ von H44 ist NICHT TESTBAR.

### Kriterien

| Nr | Urteil | Beleg |
|---|---|---|
| H01 | PASS | `contract::h01_…` grün; kein `env::var` und kein fester Pfad in `src/` (grep); `with_*` nach F1 |
| H02 | PASS | Siehe „Umfang und Abhängigkeiten“. Versionen fest (`=`), `mock` nur in den dev-dependencies. Lizenzen aus `cargo metadata` stehen alle in `allow` von `deny.toml`. `cargo tree -p kb-ingest -e normal --target all` enthält kein HTTP, TLS oder Netz. `mio` kommt nur unter Linux/BSD, mit den Features `os-poll`, `os-ext` und `log`, ohne `net`. |
| H03 | PASS | Gegenüber `f868d7f` ist außer `kb-ingest/` nur `Cargo.lock` geändert (+84 Zeilen). `kb-core` hat gegenüber Basis und `main` keinen Diff. Hinweis siehe V7. |
| H04 | PASS | fmt, clippy, doc und test sauber (Zahlen unten); kein `unsafe`; `missing_docs` über die Workspace-Lints |
| H05 | PASS | Alle 99 Integrationstests einzeln grün. Die Tests über 10 s tragen alle `_slow`: h47 21,2 s, h32 12,5 s, h38 (5.000 Dateien) 10,8 s; h46 braucht 9,6 s. Nach allen Läufen, auch meinen eigenen und den Lastläufen, liegt kein `kb-ingest-test-*` im Temp-Ordner. |
| H06 | PASS | `scope::h06_…` grün |
| H07 | PASS | `scope::h07_…` (3) grün; `Io` echt über `icacls` getestet |
| H08 | PASS | `scope::h08_…` (2) grün |
| H09 | PASS | `scope::h09_…` grün; Gegenprobe M08 rot |
| H10 | PASS | `scope::h10_…` grün: Ordner wird über `update_settings` mit `Settings::add_folder` angemeldet, `save_settings` kommt nicht vor |
| H11 | PASS | `scope::h11_…` (3) grün |
| H12 | PASS | `scope::h12_…` grün; Gegenprobe M07 rot |
| H13 | PASS | `scope::h13_…` grün |
| H14 | PASS | `process::h14_…` (3) grün; Gegenprobe M18 rot |
| H15 | PASS | `process::h15_…` grün; Gegenprobe Nr. 1 des Baus nachgefahren, rot |
| H16 | PASS | `process::h16_…` grün |
| H17 | PASS | `process::h17_…` grün |
| H18 | PASS | `process::h18_…` (2) grün |
| H19 | PASS | `process::h19_…` grün |
| H20 | PASS | `process::h20_…` grün |
| H21 | PASS | `process::h21_…` grün; Gegenprobe M16 rot |
| H22 | PASS | `process::h22_…` (3) grün; Gegenprobe M10 rot. Zu `InvalidInput` aus `upsert_document` siehe Offene Frage O1. |
| H23 | PASS | `process::h23_…` (5) grün; Gegenproben M01 und M11 rot |
| H24 | PASS | `process::h24_…` grün |
| H25 | PASS | `progress::h25_h26_…` grün; Gegenprobe M09 rot |
| H26 | PASS | `progress::h26_…` grün |
| H27 | PASS | `progress::h27_…` grün |
| H28 | PASS | `progress::h28_…` (2) grün. Eigener Fall P5: Zwei Läufe teilen eine Datei, einer wird abgebrochen. Er kehrt nach 0,3 ms mit `Cancelled` zurück, der andere bekommt `Indexed`, und der Parser läuft einmal. Testlücke siehe V4. Folge von B2 bei überlappenden Läufen mit Junctions: siehe H45. |
| H29 | PASS | `progress::h29_…` grün |
| H30 | PASS | `cancel::h30_…` grün |
| H31 | PASS | `cancel::h31_…` (3) grün, ohne Last 3 von 3. Abbruch bis Rückkehr: 0,17–0,26 ms. Der Testfall „Hashen“ ist unter Last nicht robust (V3). |
| H32 | PASS | `cancel::h32_…` (2) grün |
| H33 | **FAIL** | Der Test des Baus ist grün und die Gegenprobe Nr. 9 des Baus rot. Ein Schnitt beim Aufräumen nach einem Abbruch hinterlässt aber I1 verletzt, und die Erholung gelingt nicht (B1, Reproduktion A). |
| H34 | PASS | `watch::h34_…` grün. Dass der erste Abgleich von `watch` Schritt 2 ausführt, belegt P9: Der Ausschluss wurde gestrichen. Einen Test dafür gibt es nicht (M15 blieb grün, V4). |
| H35 | PASS | `watch::h35_…` grün |
| H36 | PASS | `watch::h36_…` grün |
| H37 | PASS | `watch::h37_…` grün; Gegenprobe M13 rot |
| H38 | PASS | `watch::h38_…` (2) grün ohne Last. Unter Last ist der Test mit den Teilstücken nicht robust (V2). |
| H39 | PASS | `watch::h39_…` grün. Ende nach dem Abbruch: 0,5–0,74 ms, auch unter Last. |
| H40 | PASS | `watch::h40_…` grün. Eigener Fall P7: Scheitert `settings()` beim Start, endet `watch` mit `Store`. |
| H41 | PASS | `watch::h41_…` grün |
| H42 | PASS | `scope::h42_…` grün |
| H43 | PASS | `special::h43_…` (5) grün; Gegenproben M03, M04 und M17 rot. Eigener Fall P4: Eine Junction wird versteckt und ihr Ziel gelöscht. Ihre Dokumente gehen, die einer Junction mit nur fehlendem Ziel bleiben. |
| H44 | PASS | `special::h44_…` (3) und der Einheitentest für die drei Attribute sind grün; Gegenprobe M02 rot. Teil „echter Platzhalter“: NICHT TESTBAR (siehe „Nicht geprüft“). |
| H45 | **FAIL** | Die 18 Fälle des Baus sind grün, die eigenen Fälle P3 und P4 ebenso. Die Unterscheidung von Junction und Link scheitert aber, sobald die Junction gleichzeitig geöffnet ist (B2, Reproduktionen C und D). |
| H46 | PASS | Ohne Zusatzlast 3 von 3 grün: Lücken 23,8–33,9 ms, Leerlauf 24,1–30,8 ms. Das Paket blockiert nicht. Der Test ist unter Last nicht robust (V1). |
| H47 | PASS | `executor::h47_…` grün |
| H48 | PASS | `executor::h48_…` (2) grün; in `src/` keine Aufrufe, die Dateien schreiben, anlegen, umbenennen oder löschen (grep) |
| H49 | PASS | `mock_parity::h49_…` grün |
| H50 | PASS | Beide Zuordnungstabellen im README sind vollständig; jeder der 25 genannten Mock-Tests und K49–K54 hat ein Gegenstück |
| H51 | PASS | Das README nennt 15 Gegenproben. Nr. 1, 8 und 9 habe ich selbst nachgefahren, alle rot. |
| H52 | PASS | Alle verlangten Abschnitte sind vorhanden. Zwei Sätze werden durch B1 falsch (V7). |
| H53 | PASS | grep ohne Treffer auf Werkzeug- oder Herstellernamen, Benutzer- oder Temp-Pfade; alle Dateien UTF-8 ohne BOM mit LF (geprüft) |
| H54 | PASS | `BERICHT.md` liegt mit allen verlangten Abschnitten vor (Korrekturbedarf V7) |
| H55 | PASS | `kb-core` unverändert; Fassung 12 ist auf `main` |
| H56 | PASS | Der Bericht nennt Prozessor, Datum, Debug- und Release-Werte. Nachgemessen habe ich nicht. |

### Festlegungen

| Nr | Urteil | Beleg |
|---|---|---|
| F1 | PASS | `contract::f1_…`; Gegenprobe M14 (60 → 61 s) rot |
| F2 | PASS | `h22_…` (3). Offene Frage O1. |
| F3 | **FAIL** | `process.rs`, `Work::after_cancel` arbeitet in der Reihenfolge `Index::delete_document` → `Store::delete_document` → `upsert(Queued)`. Aufgerufen wird es auch, wenn der Datensatz noch `Indexed` mit Hash ist: bei einem Abbruch während Stat oder Hash einer eingelesenen Datei und im Fehlerzweig von `process()`. Das verletzt „Vor jedem Eingriff in Index oder gespeicherten Inhalt … steht sein Datensatz auf `Queued` ohne Hash“ (B1). |
| F4 | PASS | `h23_…changing…`; Gegenprobe M01 rot |
| F5 | PASS | `h23_…vanishing…` |
| F6 | PASS | `scope::f6_…` |
| F7 | PASS | `scope::f7_…` |
| F8 | PASS | `h38_…pieces…`; Standardwert 2 s in `f1_…` |
| F9 | PASS | `h41_…` über `pause_reports`. Ein echter Überlauf ist NICHT TESTBAR. Wird ein Ordner gelöscht und neu angelegt, bleibt die Überwachung bis zum stündlichen Abgleich tot (P8). Das steht als bekannte Grenze im README (V6). |
| F10 | PASS | `tokio =1.54.1` wie in `kb-store`; `notify =9.0.0` |
| F11 | PASS | `h23_…panicking…`; Gegenprobe M11 rot |
| F12 | PASS | `h31_…` für Parser, Chunker und Embedder |
| F13 | **FAIL** (Teil Junction-Prüfung) | Dateien öffnet H mit der Standardfreigabe. Die Prüfung `fs::is_junction` nutzt aber `junction::get_target` (Crate `junction` 2.1.0, `open_reparse_point`), und das öffnet mit `GENERIC_READ` und `share_mode(0)`. Gleiche Ursache wie B2. |
| F14 | PASS | Messwerte ohne Zielwert im Bericht |

### Befunde

**Blocker B1 (F3, H33): Datensatz `Indexed` ohne Chunks nach einem Abbruch oder Speicherfehler**

- **Reproduktion A (Schnitt beim Aufräumen nach einem Abbruch):**
  - Ausgangslage: Testordner mit `W\pruefordnung.pdf` (300 MB über `set_len`), überwacht ist `W`. Ein `sync` ergibt `Indexed { chunks: 4 }`.
  - Aktion: Alle Bausteine laufen durch die `Hooks` der Testhilfe. Schnitt nach dem ersten Aufruf von `Index::delete_document` (Hülle kehrt nach dem Schreiben nicht zurück). Dann `sync(Full)`, Abbruch des Tokens nach 700 ms, also während des Hashens. Sobald der Schnitt erreicht ist, wird das Future fallen gelassen.
  - Erwartet: Datensatz `Queued` ohne Hash (F3, I1); danach bringt ein neuer Ingestor die Bibliothek in den Stand eines Laufs ohne Schnitt.
  - Tatsächlich: Der Datensatz ist `Indexed { chunks: 4 }` mit Hash, im Index liegen 0 Chunks; `invariants` meldet „has 0 chunks, record says 4“. Der nächste `sync` über einen neuen Ingestor ergibt `Unchanged` mit weiterhin 0 Chunks. Das Dokument ist dauerhaft nicht mehr durchsuchbar.
- **Reproduktion B (ohne Schnitt, nur volle Platte):**
  - Ausgangslage: `W\faq.html` ist eingelesen (2 Chunks). Nur die Änderungszeit wird um 120 s versetzt, der Inhalt bleibt gleich.
  - Aktion: Jeder `upsert_document` und jeder `Store::delete_document` scheitert mit `Error::StorageFull`. Dann `sync(Normal)`; er endet korrekt mit `Err(StorageFull)`.
  - Erwartet: Chunks unberührt, solange der Datensatz `Indexed` ist.
  - Tatsächlich: Datensatz `Indexed { chunks: 2 }` mit Hash, 0 Chunks. Bei wieder funktionierendem Speicher ergeben `sync(Normal)` und `sync(Full)` beide `Unchanged`, die Chunks bleiben bei 0. `Full` kann das nicht finden, weil der Hash gleich ist.
- **Ursache:** Reihenfolge in `after_cancel` (siehe F3).
- **Vorschlag:** Wie in `fail()` zuerst `upsert(Queued, None)`, dann löschen, zuletzt wieder `upsert(Queued)`. Scheitert der erste Upsert, Index und Inhalt nicht anfassen. H33 um einen Lauf mit Abbruch während des Hashens einer eingelesenen Datei und um einen Speicherfehler beim Nachtragen von Größe und Zeit erweitern.

**Blocker B2 (H45, F13): Junction gilt als symbolischer Link, sobald sie gleichzeitig geöffnet ist**

- **Reproduktion C (ein anderes Programm hält die Junction offen):**
  - Ausgangslage: `D\X\a.md`, Junction `W\j → D\X`, überwacht ist `W`. Ein `sync` liest `W\j\a.md` ein.
  - Aktion: `W\j` öffnen mit `OpenOptions::new().read(true).custom_flags(FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS)` (Standardfreigabe) und offen halten, dann `sync`.
  - Erwartet: nichts entfernt.
  - Tatsächlich: Ergebnis `Removed` für `W\j\a.md`; Datensatz, Inhalt und Chunks sind weg.
- **Reproduktion D (zwei eigene Läufe zugleich):**
  - Ausgangslage: 20 Junctions `W\jN → D\XN` mit je einer Datei, alle eingelesen.
  - Aktion: 40-mal zwei `sync(Normal)` zugleich über denselben Ingestor (`futures::join!`).
  - Ergebnis: 27 Ergebnisse `Removed`. Dieselbe Folge mit `Normal` und `Full` zugleich, 20-mal: 5 `Removed`. Gegenprobe mit gewöhnlichen Unterordnern statt Junctions: 0 `Removed`.
- **Folgen:** Das ist der Fall aus H28 (ein `sync` während `watch`). Entfernte Dokumente fehlen, bis ein späterer Lauf sie neu einliest. Läuft danach nur `watch`, kann das bis zum stündlichen Abgleich dauern.
- **Ursache:** `share_mode(0)` in `junction::get_target`. Jeder Fehler der Prüfung führt in `fs::list` zu `EntryKind::Symlink`.
- **Vorschlag:** Einen Fehler der Prüfung, insbesondere `ERROR_SHARING_VIOLATION` (32), wie ein nicht lesbares Verzeichnis behandeln (Dokumente bleiben), statt ihn als Link zu werten. Dazu ein kurzes Wiederholen oder ein Weg ohne exklusives Öffnen. Die Fälle C und D als Tests aufnehmen.

**Vorschläge**

- **V1 (H46, Robustheit in der CI):**
  - Unter Volllast lag schon der Vergleichsticker ohne jede Arbeit bei 53,1 und 55,4 ms, also über der Grenze von 50 ms. In 2 von 3 Lastrunden wurde der Test deshalb rot.
  - Die Lücken mit Arbeit lagen in etwa auf dem Vergleichswert (Auflisten bis 85,1 ms in einer Runde). Ohne Zusatzlast: 23,8–33,9 ms.
  - Der Fehlschlag mit 51,3 ms, den der Bau meldet, liegt also an der Maschine, nicht am Paket. Für die CI ist der Test so nicht robust.
  - Empfehlung: gegen die Vergleichszeile prüfen (etwa Lücke ≤ Leerlauf + 25 ms) oder das Beste aus drei Messungen werten. Das ändert den Wortlaut von H46 und braucht deshalb eine Entscheidung des Inhabers.
- **V2 (Test h38 mit Teilstücken):**
  - Der Test kürzt die Ruhezeit auf 300 ms. Unter Last war er in allen drei Lastrunden rot (2 Parser-Aufrufe statt 1).
  - Bei Nachläufen unter Last war er 5 von 5 und 3 von 3 grün. Eine eigene Messsonde zeigte Lücken beim Schreiben bis 345 ms, also mehr als die Ruhezeit des Tests.
  - Das ist ein Testproblem. Im Test sollte die Ruhezeit mindestens 1 s betragen.
- **V3 (Test h31, Teil „Hashen“):**
  - Der Test bricht nach festen 150 ms ab. Unter Last war das in 2 von 3 Runden vor dem Hashen: Es gibt keinen Datensatz, und `unwrap` scheitert in `cancel.rs:250`.
  - Besser erst abbrechen, wenn das Hashen nachweislich läuft.
- **V4 (Testlücken):**
  - **M15:** Schritt 2 im ersten Abgleich von `watch` wird nicht getestet (das Verhalten stimmt, siehe P9).
  - **M12:** Kein Test unterscheidet, ob sich ein `Full`-Lauf an einen laufenden Auftrag ohne `Full` anhängen darf.
  - **M06:** Die Ausschluss-Regel in `decide` ist doppelt abgesichert, ohne sichtbaren Unterschied. Das ist kein Mangel.
- **V5 (P9, zur Entscheidung):** `watch` streicht in seinem ersten Abgleich einen veralteten Ausschluss aus den Einstellungen, behält ihn aber in seinem eigenen Umfang. Eine danach angelegte Datei an diesem Pfad liest das laufende `watch` nicht ein, obwohl die Oberfläche keinen Ausschluss mehr zeigt. Das ist vertragsgemäß (Auslegung 2). Alternative: nach dem ersten Abgleich mit den aktualisierten Einstellungen weiterarbeiten.
- **V6 (P8):** Wird ein überwachter Ordner innerhalb einer Prüfminute gelöscht und neu angelegt, wird eine neue Datei darin bis zum stündlichen Abgleich nicht eingelesen. Das ist im README als Grenze genannt und nach ADR 0177 zulässig. Günstig wäre, die Überwachung bei jeder Ordnerprüfung neu aufzusetzen.
- **V7 (Bericht und README):**
  - Die Änderung an `Cargo.lock` enthält außerdem die neue Abhängigkeit `log` im Eintrag von `mio` (Feature über `notify`). Der Bericht nennt sie nicht ausdrücklich.
  - Nach der Behebung von B1 sind diese Sätze anzupassen: „Das Ergebnis eines abgeschnittenen Laufs repariert der nächste Lauf (H33)“ im README und die Aussage, ein `Indexed`-Datensatz stehe immer mit Chunks.
- **V8 (Hinweis):** Das Crate `junction` versucht bei `PermissionDenied`, im Token des Prozesses `SeCreateSymbolicLinkPrivilege` zu aktivieren. Das ist harmlos, wirkt aber auf den ganzen Prozess.

### Gegenproben

17 eigene Brüche an Stellen, die der Bau nicht gebrochen hat. Jede Änderung an einer Stelle, danach `cargo test -p kb-ingest --test <datei> <filter>`, danach Quelle wiederhergestellt; nach allen Gegenproben ist `src/` byteweise gleich dem Worktree.

| Nr | Bruch | Ergebnis |
|---|---|---|
| M01 | F4: Prüfung „Datei hat sich geändert“ abgeschaltet | rot: `h23_a_file_changing_…` |
| M02 | `FILE_ATTRIBUTE_OFFLINE` nicht als „nur online“ erkannt | rot: drei `h44_…` |
| M03 | Attribut „versteckt“ nicht übergangen | rot: `h43_1_…` |
| M04 | Präfix `~$` durch `~~` ersetzt | rot: `h43_1_…` |
| M06 | Regel „Ziel im Ausschluss“ in `decide` entfernt | grün (doppelt abgesichert über `covered`, kein sichtbarer Unterschied) |
| M07 | Nicht lesbarer Unterordner als übergangen statt nicht lesbar | rot: `h12_…` |
| M08 | Ausschluss ohne lesbaren Elternordner gestrichen | rot: `h09_…` |
| M09 | `completed` zählt auch Stufen | rot: `h25_h26_…` |
| M10 | Falsche Zahl von Vektoren nicht erkannt | rot: `h22_errors_of_parser_…` |
| M11 | Panic mit Kategorie `Io` statt der des Bausteins | rot: `h23_a_panicking_…` |
| M12 | Auftrag ohne `Full` gilt auch für einen `Full`-Lauf | grün (Testlücke, V4) |
| M13 | Wieder verfügbarer Ordner in `watch` nicht sofort abgeglichen | rot: `h37_…` |
| M14 | Prüfabstand 61 s statt 60 s | rot: `f1_…` |
| M15 | `watch` streicht im ersten Abgleich keine Ausschlüsse | grün (Testlücke, V4) |
| M16 | `RetryFailed` wie `Normal` | rot: `h21_…` |
| M17 | Übergangener Eintrag zählt nicht als fehlend (K53) | rot: `h43_3_…` |
| M18 | Kennungskollision nicht erkannt | rot: `h14_a_taken_…` |

14 von 17 rot, die drei grünen sind oben erklärt. Gegenproben des Baus nachgefahren: Nr. 1 (Größe in der Abkürzung) rot `h15_unchanged_size_…`, Nr. 8 (`after_cancel` ohne Löschen im Index) rot `h31_a_cancel_inside_…`, Nr. 9 (`Queued` vor dem Parser entfernt) rot `h33_…`. Eine Gegenprobe für den Laufwerksstamm habe ich bewusst nicht ausgeführt: Ohne die Regel würde der Test ganz `C:\` durchlaufen und einlesen.

### Eigene Prüffälle

Eigene Testdatei in der Prüfkopie, nicht Teil des Pakets.

| Fall | Ergebnis |
|---|---|
| P1 Schnitt beim Aufräumen nach einem Abbruch während des Hashens (`Full`) | FAIL, B1 Reproduktion A |
| P2 Volle Platte beim Nachhashen einer eingelesenen Datei | FAIL, B1 Reproduktion B |
| P3 Ziel der Runde 2 unter einem nicht lesbaren bzw. versteckten Ordner eines betretenen Ziels, auch tiefer (Klarstellung zu K50) | PASS |
| P4 Junction versteckt und Ziel gelöscht: das Übergehen geht vor; eine Junction mit nur fehlendem Ziel behält ihre Dokumente | PASS |
| P5 Zwei Läufe teilen eine Datei, einer wird abgebrochen | PASS (0,3 ms, 1 Parser-Aufruf, `Indexed`) |
| P6 `watch` mit Token, das vor dem Start abgebrochen ist | PASS (`Ok(())`, keine Änderung, keine Ereignisse) |
| P7 `watch`, wenn `Store::settings` scheitert | PASS (`Err(Store)`) |
| P8 Überwachter Ordner gelöscht und neu angelegt | Beobachtung V6 (neue Datei nach 8 s nicht eingelesen) |
| P9 Von `watch` gestrichener Ausschluss | Beobachtung V5 (gestrichen, zählt aber im laufenden `watch` weiter) |
| P10 `InvalidInput` aus `upsert_document` | Beobachtung O1 (Fehler des Aufrufs) |
| P11 Junction von einem anderen Programm offen gehalten | FAIL, B2 Reproduktion C |
| P12, P14 Zwei Läufe zugleich über Junctions | FAIL, B2 Reproduktion D (27 von 80, 5 von 40) |
| P13 Gegenprobe zu P12 mit gewöhnlichen Ordnern | PASS (0 `Removed`) |
| P15 Messsonde zu H38 unter Last | Lücken beim Schreiben bis 345 ms (V2) |

### Prüfbefehle mit Zahlen

| Befehl | Ergebnis |
|---|---|
| `cargo fmt --all --check` | Exit 0 |
| `cargo clippy --workspace --all-targets --all-features -- -D warnings` | Exit 0, 0 Warnungen |
| `cargo test --workspace --no-fail-fast` | 634 bestanden, 3 fehlgeschlagen, 4 ignoriert |
| `cargo test -p kb-ingest` | 104 bestanden (6 Einheitentests; Integration: cancel 7, contract 2, executor 4, mock_parity 1, process 21, progress 6, scope 16, special 32, watch 9), 1 ignoriert (`h56_measurements`) |
| `RUSTDOCFLAGS="-D warnings" cargo doc -p kb-ingest --no-deps` | Exit 0, 0 Warnungen |
| `cargo check --workspace --all-targets --locked` | Exit 0 |
| Einzelzeiten der 99 Integrationstests, ohne Last | alle grün, zusammen 91,7 s |

Zu den 3 Fehlschlägen im Workspace:

- **Welche Tests:** `kb-index`, `tests/lifecycle.rs`: `damaged_or_foreign_files_are_an_index_error`, `verbatim_unc_paths_and_files_are_rejected` und `a_folder_without_metadata_is_only_reused_when_it_is_an_empty_own_table`.
- **Ursache:** die Umgebung der Prüfkopie. Ihr Zielordner steht mit `/` als Trenner, deshalb hat `CARGO_TARGET_TMPDIR` gemischte Trenner, und der Pfadvergleich in der Fehlermeldung schlägt fehl.
- **Keine Regression:** `kb-index` ist im Diff unverändert und hängt nicht von `kb-ingest` ab. Mit diesen drei Tests ergibt sich die Zahl 637 aus dem Bericht.

### Lastläufe

Drei Runden der Testdateien `watch`, `progress`, `cancel` und `executor` im Debug-Bau. Dazu liefen 20 Prozesse in Dauerschleife auf 22 logischen Prozessoren, und parallel arbeitete ein weiterer Agent.

| Runde | watch | progress | cancel | executor |
|---|---|---|---|---|
| 1 | 8/9 (h38 Teilstücke: 2 statt 1) | 6/6 | 6/7 (h31 Hashen: kein Datensatz) | 3/4, H46: Auflisten 85,1 / Hashen 64,6 / watch 54,9 ms, Leerlauf 53,1 ms |
| 2 | 8/9 (ebenso) | 6/6 | 7/7 | 3/4, H46: 55,5 / 65,0 / 50,4 ms, Leerlauf 55,4 ms |
| 3 | 8/9 (ebenso) | 6/6 | 6/7 (ebenso) | 4/4, H46: 44,2 / 49,1 / 43,3 ms, Leerlauf 38,2 ms |

Weitere Messwerte unter Last:

- H31, Abbruch bis Rückkehr: 0,20–0,26 ms bei den Bausteinen, 0,11 ms beim Hashen, 0,012–0,020 ms beim Auflisten.
- H34, neue Datei eingelesen: 386–425 ms bei 200 ms Ruhezeit.
- H39, Ende von `watch` nach dem Abbruch: 0,5–0,74 ms.

Nachläufe:

- **Ohne Zusatzlast**, je dreimal h46, h38 (Teilstücke) und h31 (Hashen): alle grün.
- **h38 (Teilstücke) unter Last einzeln:** 5 von 5 grün.
- **Testdatei `watch` unter Last zusammen mit der Messsonde:** 3 von 3 grün.

Bewertung:

- Kein Fehlschlag unter Last geht auf das Paket zurück.
- Bei H46 lag der Vergleichswert ohne Arbeit selbst über der Grenze.
- Bei h38 und h31 sind die Annahmen der Tests über die Zeit unter Last nicht haltbar.
- Für die CI sind diese drei Tests nicht robust genug (V1 bis V3).

### Umfang und Abhängigkeiten

- **`git status`:** geändert `Cargo.lock`, `kb-ingest/Cargo.toml` und `kb-ingest/src/lib.rs`. Neu: `kb-ingest/BERICHT.md`, `README.md`, `src/{fs,pass,process,queue,survey,util,watch}.rs` und `tests/`.
- **Nichts außerhalb der erlaubten Pfade:** `git diff f868d7f --stat -- . ':!kb-ingest'` zeigt nur `Cargo.lock` (+84 Zeilen).
- **`Cargo.lock`:**
  - Neue Pakete: `notify` 9.0.0 (CC0-1.0), `notify-types` 2.3.1 (MIT OR Apache-2.0), `junction` 2.1.0 (MIT), `inotify` 0.11.5 und `inotify-sys` 0.1.8 (ISC), `kqueue` 1.2.1 und `kqueue-sys` 1.1.2 (MIT).
  - Geänderte Einträge: die Abhängigkeiten von `kb-ingest`, außerdem `mio` mit der zusätzlichen Abhängigkeit `log`.
  - Alle Lizenzen stehen in `allow`.
- **Feste Versionen:** `tokio =1.54.1`, `futures =0.3.34`, `notify =9.0.0`, `junction =2.1.0`, `tempfile =3.27.0` (nur Tests).
- **Nicht verlangte Extras:** keine. Das Feature `test-support` mit `with_document_ids`, `pause_reports` und `hashed_files` deckt die Testhilfen, die H14, H41 und H15 verlangen.
- **Sicherheit:** Fehlertexte nennen nur den Pfad (H24 grün), Geheimnisse gibt es im Paket keine. Zum Crate `junction` siehe V8.

### Auslegungen und Änderungsantrag

- **Auslegungen 1 bis 13 des Berichts:** alle vertretbar. 1 verhält sich wie der Mock. 2 und 3 passen zu „A running `watch` keeps the scope it started with“; die Folge von 2 steht in V5. 9 (`FastStore` nur für H38 und H56) ist als Testhilfe zulässig. 10 trifft den Zweck von H38. 11 und 12 nutzen den Spielraum der Spezifikation für eine Testhilfe zur Erkennung. 13 ist nötig für H02.
- **Kandidat 1 (Index nach `path_key` im `MockStore`):** sinnvoll und nur der Mock, ohne Änderung am Vertrag. Weil `kb-core` gesperrt ist, wäre es aber ein eigenes kleines Paket. Niedrige Priorität.
- **Kandidat 2 (Rustdoc von `Ingestor::watch`, „excluded and re-included“):** Ich stimme zu, den Satz zu streichen oder auf den Neustart zu verweisen. Es ist nur Rustdoc; die Spezifikation nennt die Stelle schon als Stolperstein.
- **Zusätzlich:** Ein Änderungsantrag an die Spezifikation zu H46 (V1), falls der Test in der CI laufen soll.

### Offene Fragen

- **O1 (F2):** `InvalidInput` aus `Store::upsert_document` beendet bei H den Aufruf (P10: `Err(InvalidInput("rejected"))`). F2 nimmt `InvalidInput` „zu den Daten genau eines Dokuments“ aus, mit dem Beispiel einer nicht endlichen Box (betrifft `save_content` und `Index::add`). Soll ein Datensatz, den der Speicher ablehnt, ein Fehler der Datei sein oder ein Fehler des Aufrufs?

### Nicht geprüft

- **H44, echter Cloud-Platzhalter:** NICHT TESTBAR. Im Testrahmen gibt es keinen Cloud-Dienst; belegt ist der Fall über `attrib +O` und den Einheitentest.
- **Laufwerksstamm als überwachter Ordner und echt eingehängtes Laufwerk:** nicht getestet. Das bräuchte Adminrechte bzw. Zugriff außerhalb der Testordner; belegt ist es über die Junction auf den Volume-GUID-Pfad.
- **Netzlaufwerke, FAT, Ruhezustand, echter Überlauf der Windows-Überwachung:** nicht prüfbar.
- **macOS und Linux:** nicht gebaut (ADR 0056).
- **`cargo deny check`:** lokal nicht installiert; die Lizenzen stammen aus `cargo metadata`.
- **H56:** Messwerte nicht nachgemessen, kein Release-Bau; geprüft habe ich nur, was der Bericht enthält.
- **Die 3 Fehlschläge in `kb-index`:** nicht mit anderer Schreibweise des Zielordners wiederholt, das hätte einen vollständigen Neubau gebraucht.
- **Gegenproben:** keine für den Laufwerksstamm (siehe oben).
- **Aufgeräumt:** Der eigene Zielordner und die Prüfkopie sind gelöscht. Es laufen keine eigenen Lastprozesse mehr, und es liegen keine Testordner im Temp-Ordner.

---

## Zweiter Durchgang (2026-12-12)

- Stand: Branch `paket-h-kb-ingest`, Basis `f868d7f`. Geprüft wurde der nicht committete Arbeitsstand nach der Nacharbeit; `git status` zeigt dieselben 13 Einträge wie im ersten Durchgang.
- Grundlage: `docs/abnahme-kb-ingest.md` Fassung 4 und `kb-ingest/BERICHT.md`, Abschnitt „Nacharbeit nach dem ersten Prüfdurchgang“.
- Vorgehen: eigene Kopie des Worktrees mit eigenem Zielordner, `CARGO_BUILD_JOBS=6`. Im Worktree wurde nichts geändert. Eigene Testdateien und Gegenproben liefen nur in der Kopie. Danach war die Kopie per `diff -rq` wieder gleich dem Worktree.

### Gesamturteil: FAIL

- **B1 ist behoben.** Ich habe jeden Schnitt im Aufräumen nach einem Abbruch geprüft, ebenso beim Entfernen und nach einem Fehler: I1 und I2 halten überall, und ein neuer Ingestor stellt den Stand wieder her.
- **B2 ist im Paket entschärft.** Ein Dokumentverlust durch eine gleichzeitig geöffnete Junction lässt sich nicht mehr herbeiführen, auch nicht über 200 Doppelläufe, unter Last oder bei sekundenlang gehaltener Junction. Offen bleibt ein Restpunkt, über den der Inhaber entscheidet: Das Paket öffnet den Analysepunkt weiterhin kurz exklusiv (F13).
- **Neuer Blocker B3 (H31, F12, Vertrag „State after a cancel“):** Bei einem Abbruch werden auch Dateien zurückgesetzt, die beim Abbruch noch gar nicht begonnen waren. Das ist deterministisch reproduzierbar (5 von 5 Läufen).
- **Weitere Befunde:** Die Testlücken N01, N02, N05, N09 und N11 sowie die geringen Befunde N1 und N2 werden nicht nachgebessert, sie stehen unter „Neue Befunde“ zur Kenntnis.

### Kriterien mit geändertem Urteil oder geändertem Nachweis

| ID | Urteil | Nachweis |
|---|---|---|
| H31 | **FAIL** (vorher PASS) | Siehe B3. Eigener Fall R17: Ein Lauf mit `Full` wird abgebrochen, während zwei Dateien zu 300 MB gehasht werden. Zwei kleine Dateien, deren Hashen nie begonnen hatte, stehen danach auf `Queued` ohne Hash und haben 0 Chunks, vorher waren sie `Indexed` mit 2 Chunks. Das Ergebnis tritt in 5 von 5 Läufen auf. Die Abbruchzeiten bleiben gut: unter Last 108 bis 413 µs, ohne Last 0,21 bis 0,24 ms. Der Testfall „Hashen“ war jetzt unter Last in 3 von 3 Runden grün (V3). |
| F12 | **FAIL** (vorher PASS) | B3: Aufgeräumt wird nicht nur die Datei in Arbeit, sondern auch Dateien, die noch nicht begonnen waren. |
| H33 | PASS (vorher FAIL) | Die Tests des Baus `h33_a_cut_while_cleaning_up_…` und `h33_a_full_disk_…` sind grün. Eigener Fall R1 schneidet an 8 Stellen von `after_cancel`, je vor und nach `upsert` 1 und 2, `Index::delete_document` und `Store::delete_document`. Alle Schnitte wurden erreicht, I1 und I2 gelten sofort, und der nächste Lauf ergibt wieder 4 von 4 Chunks. Eigener Fall R2 schneidet 20-mal in `remove` und `fail`, jedes Mal ohne Verletzung. Reproduktion A (P1): `Queued` ohne Hash, 0 Treffer, der nächste Lauf ergibt `Indexed` mit 4 Chunks. Reproduktion B (P2): `Indexed` mit 2 Chunks bleibt, die Folgeläufe ergeben `Unchanged`. |
| F3 | PASS (vorher FAIL) | `after_cancel` arbeitet jetzt in der Reihenfolge `upsert(Queued)` → Index → Inhalt → `upsert(Queued)`. Ich habe nach weiteren Aufräumwegen gesucht und alle Schreibstellen in `process.rs` durchgesehen: `remove`, `fail`, `ingest` und `after_cancel` setzen alle zuerst `Queued`. Der Weg „gleicher Hash“ schreibt nur Größe und Zeit, Index und Inhalt bleiben unberührt. Einen weiteren Weg mit dem Risiko aus B1 gibt es nicht. |
| H45 | PASS (vorher FAIL) | Die 34 Fälle in `special` sind grün, darunter die neuen Fälle `h45_a_junction_held_open_…` und `h45_two_runs_at_once_…`. Alle eigenen Fälle bestätigen, dass kein Dokument mehr entfernt wird, einzeln unter „Zahlen“. Grenze siehe N1. |
| F13 | **FAIL, gering** (Teil Junction-Prüfung, Urteil unverändert, Nachweis neu) | Der Analysepunkt wird weiter ohne Freigabe für andere geöffnet, bis zu sechsmal. Ein anderes Programm, das die Junction selbst öffnet oder löscht, scheitert in seltenen Fällen mit einer Freigabeverletzung. R9: 99 von 42.939 Öffnungen scheiterten (0,23 %). R13: 3 von 2.526 Löschversuchen scheiterten. Lesen und Auflisten durch die Junction wurden nie behindert (R14: 0 Fehler bei 6.774 Versuchen). Wird zu PASS, wenn der Inhaber den Restpunkt annimmt. |
| H28 | PASS (Nachweis neu) | Neuer Test `h28_a_full_run_does_not_take_the_outcome_of_a_job_without_full` ist grün. Gegenprobe M12 ist jetzt rot, im ersten Durchgang war sie grün. |
| H34 | PASS (Nachweis neu) | Neuer Test `h34_the_first_pass_of_watch_drops_stale_exclusions` ist grün. Gegenprobe M15 ist jetzt rot, im ersten Durchgang war sie grün. |
| H37, F9 | PASS (Nachweis neu, V6) | `h37_a_folder_deleted_and_created_anew_…` ist grün, Gegenprobe des Baus Nr. 21 rot. R10: Ordner sofort neu angelegt, die Datei darin ist nach 0,45 s gelesen. R15: Die Datei liegt schon im neuen Ordner, bevor er überwacht wird, und wird trotzdem gelesen, in 5 von 5 Läufen. R11b: Ordner getauscht, erkannt nach 1,97 s bei einer Prüfung alle 2 s. P8 (Pause von 1,5 s vor dem Neuanlegen, Wartezeit 8 s) bleibt rot. R12 zeigt den Grund: Erkannt wird erst bei der nächsten Ordnerprüfung, mit Standardwert nach 59,98 s, mit 2 s nach 2,48 s. Das liegt innerhalb der Spezifikation, siehe N2. |
| H38 | PASS (Urteil unverändert, Nachweis neu, V2 nur teilweise) | Allein unter Last war `h38_a_file_written_in_pieces_…` in 5 von 5 Läufen grün; der eigene Fall R19 hat 6 von 6 Mal genau einmal geparst, bei Schreibpausen bis 446 ms. Läuft der Test im selben Prozess wie `h38_five_thousand_…`, ist er unter Last weiter rot: in Lastrunde 3 sowie in 3 von 5, 3 von 3 und 2 von 3 Wiederholungen (zweimal geparst). Das ist eine Schwäche des Testaufbaus; einen Fehler des Pakets konnte ich nicht nachweisen. |
| H46 | PASS ohne Last (Urteil unverändert) | Siehe Zahlen. Unter Last war der Test in 3 von 3 Runden rot. Schon die Lücke ohne Arbeit lag dabei bei 115,2, 48,4 und 46,5 ms (V1). |

### Stand B1, B2, V1 bis V8, O1

- **B1: behoben.** Nachweise unter H33 und F3. Die Gegenproben zur alten Reihenfolge (N07, Nr. 16 des Baus) machen die Tests des Baus und den eigenen Fall R1 rot.
- **B2: im Paket behoben, Restpunkt offen.**
  - Repro C (P11, R3): Die Junction wird während des ganzen Laufs offen gehalten. Nichts wird entfernt und kein Ergebnis gemeldet. Der Lauf dauert dadurch 66 ms, das sind die sechs Wiederholungen.
  - Repro D: 0 statt 27 Entfernungen (P12), 0 statt 5 (P14). R8 mit 200 Doppelläufen: 0 entfernt, 0 neu eingelesen; unter Last 3-mal wiederholt, jedes Mal grün.
  - Wird die Junction länger offen gehalten als die Wiederholungen dauern, gilt sie als nicht lesbar: Dokumente bleiben, Neues darunter wird nicht gelesen, und es gibt keine Meldung (R3, R4b, R7). Nach der Freigabe wird alles gelesen, auch unter `watch` (R7). Ist die Junction versteckt, geht das Übergehen weiterhin vor und die Dokumente werden entfernt (R5, K53).
  - Eine Junction, deren eigene ACL das Lesen verbietet, gilt ebenfalls als nicht lesbar, die Dokumente bleiben (R16).
  - Restpunkt: das exklusive Öffnen, siehe F13.
- **V1: offen** (Inhaber).
- **V2: teilweise**, siehe H38.
- **V3: behoben.**
- **V4: behoben** (M12 und M15 jetzt rot).
- **V5: offen** (Inhaber). P9 unverändert: Der gestrichene Ausschluss gilt im laufenden `watch` weiter.
- **V6: behoben, mit Grenze**, siehe N2.
- **V7: erledigt.** Die README nennt den Aufräumweg in F3 und `log` im Eintrag `mio`.
- **V8: offen** (Hinweis). Nicht erneut geprüft.
- **O1: offen** (Inhaber). P10 unverändert: `Err(InvalidInput)` beendet den Aufruf.

### Gegenproben

Jeweils eine Stelle in der Kopie geändert und danach wiederhergestellt.

| Nr. | Bruch | Ziel | Ergebnis |
|---|---|---|---|
| N01 (neu) | Bei einer Freigabeverletzung keine Wiederholung | `special h45_`, eigener R8 | **grün**, Lücke: Wiederholung ungetestet. Folge nur verspätetes Lesen, kein Verlust |
| N02 (neu) | Jeder andere Fehler gilt als Symlink | `special h45_` | **grün**, Lücke. Eigener R16 rot: Dokumente entfernt |
| N03 (neu) | Nach der letzten Wiederholung Symlink | `special h45_` | rot (`h45_a_junction_held_open_…`) |
| N04 (neu) | `Unknown` nicht als nicht lesbar | `special h45_` | rot (`h45_a_junction_held_open_…`) |
| N05 (neu) | `Unknown` vor den Übergeh-Regeln | `special h45_` | **grün**, Lücke. Eigener R5 rot |
| N06 (neu) | `after_cancel` ohne zweites `upsert(Queued)` | `cancel` | rot (`h31_…` zweimal) |
| N07 (= Bau 16) | erstes `upsert(Queued)` in `after_cancel` entfernt | `cancel h33_`, eigener R1 | rot, auch R1 |
| N08 (= Bau 21) | Erstellungszeit nicht verglichen | `watch h37_` | rot |
| N09 (neu) | neu eingerichtete Überwachung ohne sofortigen Abgleich | `watch h37_`, eigener R15 | **grün**, Lücke. Eigener R12 rot: Datei nach 77 s nicht gelesen |
| N10 (neu) | Erkennung „kein Mount Point“ kaputt | `special h45_` | rot (`h45_07_…`) |
| N11 (neu) | `after_cancel` auch ohne `touched` | `cancel` | **grün**, Lücke. R17 trennt nicht, er ist wegen B3 schon ohne Bruch rot |
| N12 (neu) | `remove` ohne `upsert(Queued)` | eigener R2 | rot |
| M12 (= Bau 20) | laufender Auftrag ohne `Full` gilt für `Full` | `progress h28` | rot |
| M15 (= Bau 19) | erster Abgleich von `watch` ohne Schritt 2 | `watch h34_` | rot |
| Bau 8 | `Index::delete_document` in `after_cancel` entfernt | `cancel` | rot |
| Bau 9 | `upsert(Queued)` vor dem Parser entfernt | `cancel h33_` | rot |
| Z01 (Diagnose) | Prüfung des Job-Tokens direkt nach dem Platz | eigener R17 | weiter rot, siehe B3 |

### Zahlen

- **Werkzeuge:** `cargo fmt --all --check` Exit 0. `cargo clippy --workspace --all-targets -- -D warnings` Exit 0, 0 Warnungen. `cargo doc --workspace --no-deps` mit `RUSTDOCFLAGS=-D warnings` Exit 0. `cargo check --workspace --all-targets --locked` Exit 0.
- **Workspace:** `cargo test --workspace --no-fail-fast` ergibt 644 bestanden, 0 rot, 4 ignoriert. Im ersten Durchgang waren es 634, 3 und 4. Die 3 umgebungsbedingten Fehler in `kb-index` treten mit einem Zielpfad in Windows-Schreibweise nicht mehr auf.
- **`kb-ingest`:** 111 bestanden, 1 ignoriert, vorher 104 und 1. Hinzu kommen 7 neue Tests.
- **Einzelläufe:** Jeder der 106 aufgelisteten Integrationstests lief allein, 105 davon tatsächlich, H56 ist ignoriert. Alle grün, zusammen 91,7 s. Über 10 s lagen `h32_…_slow` mit 10,0 s und `h47_…_slow` mit 19,4 s.
- **H46 ohne Last** (3 Läufe, in ms):

| Abschnitt | Lauf 1 | Lauf 2 | Lauf 3 |
|---|---|---|---|
| Auflisten | 23,7 | 26,2 | 23,9 |
| Hashen | 28,3 | 25,3 | 39,7 |
| `watch` | 25,7 | 25,5 | 32,9 |
| Leerlauf | 27,6 | 24,4 | 27,6 |

- **Last:** 3 Runden mit 20 Dauerprozessen. Parallel arbeiteten zwei weitere Agenten auf der Maschine, die Last lag also höher als im ersten Durchgang.

| Testdatei | Dauer der Runden | Ergebnis |
|---|---|---|
| `watch` | 52, 26 und 21 s | Runde 1: `h36_…` und `h39_…` rot (Wartezeit 15 s überschritten, in 8 weiteren Läufen unter Last nicht wiederholbar). Runde 3: `h38_…_in_pieces` rot |
| `progress` | 11, 9 und 7 s | grün |
| `cancel` | 40, 23 und 26 s | grün |
| `executor` | 50, 43 und 48 s | H46 rot 3 von 3 |

  - H46 unter Last (Lücken in ms):

| Abschnitt | Runde 1 | Runde 2 | Runde 3 |
|---|---|---|---|
| Auflisten | 66,4 | 56,0 | 51,4 |
| Hashen | 97,3 | 53,0 | 77,2 |
| `watch` | 118,7 | 53,8 | 41,6 |
| Leerlauf | 115,2 | 48,4 | 46,5 |

  - H31 unter Last: Abbruch bis Rückkehr beim Hashen 108 bis 176 µs, beim Parser 292 bis 347 µs.
  - H39: `watch` endete 545 bis 611 µs nach dem Abbruch.
  - H38 mit 5.000 Dateien: alle gelesen nach 15,5 bis 16,4 s; das Schreiben dauerte 3,4 bis 3,6 s.
  - H37 Ordner neu angelegt: Datei gelesen nach 440 bis 590 ms.
  - H34: neue Datei nach 426 bis 436 ms eingelesen.
- **Junctions:**
  - P12: 0 Entfernungen (erster Durchgang 27), P14: 0 (erster Durchgang 5), P13 (Kontrolle mit normalen Ordnern): 0.
  - R8: 200 Doppelläufe in 2,9 s, 0 entfernt.
  - R9, R13, R14: siehe F13.
- **Testordner:** Danach lag kein `kb-ingest-test-*` mehr im Temp-Ordner. Die eigene Kopie und der Zielordner (12 GB) sind gelöscht.

### Neue Befunde

**B3 (Blocker; H31, F12, Vertrag „State after a cancel“): Bei einem Abbruch werden Dateien zurückgesetzt, die noch nicht begonnen waren.**

- **Reproduktion (R17):**
  1. Den Ordner W mit `a1.pdf` und `a2.pdf` (je 300 MB, `set_len`) sowie `z0.md` bis `z3.md` anlegen, dazu `FormatParser`.
  2. Einen Lauf ausführen: alles `Indexed`.
  3. `sync(Full)` starten. Abbrechen 50 ms, nachdem das zweite Hashen begonnen hat.
- **Erwartet:** Nur die Dateien in Arbeit (`a1`, `a2`) stehen auf `Queued`, `z0` bis `z3` bleiben `Indexed` mit Chunks.
- **Tatsächlich, in 5 von 5 Läufen:** `z0` und `z1` stehen auf `Queued` ohne Hash, mit 0 Chunks und ohne Inhalt, obwohl im abgebrochenen Lauf nur 2 Hashvorgänge begonnen hatten. Das Protokoll der Aufrufe (R18) zeigt für `z0` und `z1` jeweils `upsert(Queued)` → `IndexDelete` → `StoreDelete` → `upsert(Queued)`.
- **Ursache:** In einer Diagnose mit Zeitstempeln, nur in der Kopie, wird `z0` 1 ms nach dem Abbruch zu `touched` und danach aufgeräumt.
  - `queue::drive` fragt in `select(&mut future, waiting)` zuerst den Auftrag ab und erst danach den Abbruch des Laufs.
  - Das Job-Token wird erst in `give_up` abgebrochen.
  - Ein Auftrag, der auf einen der beiden Plätze wartet, bekommt deshalb den Platz, den der abgebrochene Auftrag freigibt. Er setzt `touched` und wird anschließend wie eine Datei in Arbeit aufgeräumt.
  - Eine Prüfung des Job-Tokens direkt nach dem Platz hilft nicht (Z01), weil dieses Token zu dem Zeitpunkt noch nicht abgebrochen ist.
- **Folge:** Mit jedem Abbruch fallen weitere eingelesene Dokumente bis zum nächsten Lauf aus der Suche, hier zwei. Bei `Full` trifft das auch unveränderte Dateien. Der Satz der README „Nach einem Abbruch steht die Datei in Arbeit auf `Queued` …“ trifft so nicht zu.
- **Testlücke:** Kein Test des Baus deckt das ab (N11 grün). Ob B3 schon im ersten Durchgang bestand, ist nicht festgestellt.

**Weitere Befunde:**

- **N1 (gering; H45, K50):** Wird die Junction mit dem kleinsten `path_key` offen gehalten (Art unbekannt), folgt der Lauf der nächsten Junction zum selben Ziel.
  - Die Dateien des Ziels werden für diesen Lauf unter dem zweiten Pfad zusätzlich eingelesen. Nach der Freigabe entfernt der nächste Lauf sie wieder (R6: `W\b\a.md` erst eingelesen, dann `Removed`).
  - Daten gehen nicht verloren, es bleibt aber eine Dopplung auf Zeit. Die README nennt diesen Fall nicht.
- **N2 (gering; V6, README):** Wird ein überwachter Ordner mit einer Pause gelöscht und neu angelegt, erkennt `watch` das erst bei der nächsten Ordnerprüfung, also bis zu 60 s später (R12). Die README sagt „vor jedem Schritt der Schleife … sofort abgeglichen“, nennt diese Obergrenze aber nicht.
  - Außerdem haben nacheinander angelegte Ordner oft dieselbe Erstellungszeit: In einer Messung hatten 42 von 50 Paaren dieselbe.
  - Ein Ordner, der im selben Zeittakt entstand wie der ursprüngliche und an dessen Stelle umbenannt wird, wird deshalb nicht erkannt. In R11 blieb er auch nach 10 s ungelesen. Wird er 100 ms später angelegt, klappt es (R11b). Das ist praxisfern.
- **N3 (Testlücken):** N01, N02, N05, N09 und N11 bleiben mit den Tests des Baus grün, siehe Gegenproben. N02, N05 und N09 fangen nur die eigenen Fälle R16, R5 und R12.
- **N4 (Testaufbau, V2):** `h38_…_in_pieces` ist unter Last nur dann rot, wenn `h38_five_thousand_…` im selben Prozess läuft.

### Offene Fragen an den Inhaber

1. **B2, Restpunkt (F13):** Wird das kurze exklusive Öffnen des Analysepunkts hingenommen? Dann wird F13 zu PASS. Andernfalls braucht es eine begründete `unsafe`-Ausnahme oder ein neues Crate nach ADR-Prüfung.
2. **B3:** Soll der Vertrag ausdrücklich festhalten, dass nicht begonnene Dateien nach einem Abbruch unverändert bleiben? Der Wortlaut legt das nahe; der Mock arbeitet ohnehin der Reihe nach.
3. **N1:** Soll eine Junction, deren Art unbekannt ist, ihr Ziel für die anderen Junctions der Runde blockieren?
4. **N2:** Reichen 60 s als Obergrenze für einen gelöschten und neu angelegten überwachten Ordner? Dann sollte die README die Grenze nennen.
5. **V1:** Wortlaut von H46. Die Lücke ohne Arbeit lag unter Last selbst schon bei 46 bis 115 ms.
6. **V5, O1, V8:** unverändert offen.

### Nicht geprüft

- **V8 (Rechte im Prozesstoken):** Ob `junction` bei `PermissionDenied` ein Recht aktiviert, habe ich nicht erneut geprüft. R16 löst `PermissionDenied` aus, das Token habe ich dabei nicht untersucht.
- **B3 unter `watch` und bei neuen Dateien:** Nur mit `sync(Full)` nachgewiesen. Ob B3 unter `watch` und bei neuen Dateien (Datensatz `Queued` für nie begonnene Dateien) ebenso auftritt, ist nicht geprüft.
- **macOS, Linux, Netzlaufwerke, FAT, Ruhezustand:** wie im ersten Durchgang nicht geprüft.
- **`cargo deny`:** nicht installiert.
- **`Cargo.lock`:** Gegenüber `f868d7f` nur +84 Zeilen; Paketliste und der neue Eintrag `log` bei `mio` sind gleich wie im ersten Durchgang. Ein Byte-Vergleich war nicht möglich, weil die Kopie des ersten Durchgangs gelöscht ist.
- **`kb-core`:** ohne Diff gegenüber `main` und `f868d7f`.

---

## Dritter Durchgang (2026-12-12)

- **Stand:** Branch `paket-h-kb-ingest`, nicht committeter Arbeitsstand auf der Basis `f868d7f`. `git status` zeigt dieselben 13 Einträge wie im zweiten Durchgang.
- **Grundlage:** `docs/abnahme-kb-ingest.md` Fassung 4 und `kb-ingest/BERICHT.md`, Abschnitt „Nacharbeit nach dem zweiten Prüfdurchgang“.
- **Vorgehen:**
  - Eigene Kopie mit eigenem Zielordner, `CARGO_BUILD_JOBS=6`.
  - Eigene Tests und Gegenproben liefen nur in der Kopie. Danach war sie per `diff -rq` gleich dem Worktree.
  - Auf der Maschine arbeiteten parallel weitere Agenten. Die CPU-Last ohne meine Last lag bei etwa 62 %.

### Gesamturteil: FAIL

- **B3 ist an der Wurzel behoben.** Nachgewiesen für `Full`, `Normal`, `RetryFailed`, neue Dateien, Abbruch in Parser, Chunker und Embedder, `watch`, zwei Läufe gleichzeitig und einen Speicher, der beim Schreiben die Kontrolle abgibt (Details unter „Neue Befunde“, N5). Das gilt auch unter Last.
- **Neuer Blocker B4 (H04):** Der neue Test `special::h45_a_junction_held_open_for_a_moment_is_read_after_a_retry` hängt von der Last ab und ist dann rot. Damit ist `cargo test` nicht verlässlich grün. Der Code verhält sich dabei richtig.
- **Neuer Befund N5 (mittel, offene Frage):** Ein Fehler des Speichers bei einer Datei lässt eine nur wartende Datei noch anlaufen, die danach zurückgesetzt wird. Das ist derselbe Mechanismus wie bei B3, nur ausgelöst durch einen Fehler statt einen Abbruch.

### Kriterien mit geändertem Urteil oder geändertem Nachweis

| ID | Urteil | Nachweis |
|---|---|---|
| H31 | PASS (vorher FAIL) | Die neuen Tests `cancel::h31_a_cancel_leaves_files_not_yet_begun_…` und `h31_cancelling_watch_leaves_files_not_yet_begun_…` liefen je 10 von 10 ohne und mit Last grün. Eigener Fall S1 (= R17 mit 2 × 300 MB, `Full`): 10 von 10 grün ohne Last und 10 von 10 unter Last. Danach haben genau 2 Hashvorgänge begonnen, die kleinen Dateien sind unverändert, die großen stehen auf `Queued`, und vom Abbruch bis zur Rückkehr vergehen 0,69 bis 0,83 ms. Dazu kommen die Varianten S2 bis S8, siehe „Stand B3“. Abbruchzeiten unter Last: siehe Zahlen. |
| F12 | PASS (vorher FAIL) | Nach dem Abbruch wird nur noch die Datei in Arbeit aufgeräumt (S1 bis S8). |
| H04 | **FAIL** (vorher PASS) | B4. `cargo fmt`, `clippy --all-features -D warnings`, `doc` und `check --locked` sind sauber; `cargo test --workspace` war in einem Lauf grün. Mein erster Lauf von `cargo test -p kb-ingest` endete aber rot, wegen des neuen Tests in `special`. Unter Last war er in 3 von 3 Runden rot. |
| H45 | PASS (Nachweis neu) | Die neuen Tests zu N02 und N05 erkennen ihre Gegenproben. Den Test zu N01 betrifft B4: Er erkennt seine Gegenprobe, ist aber auch ohne sie zeitweise rot. |
| H37, F9 | PASS (Nachweis neu) | `watch::h37_a_folder_created_anew_with_a_file_…` erkennt die Gegenprobe N09 (rot). Unter Last war er in 3 von 3 Runden grün. |
| H38 | PASS (Nachweis neu, N4) | `watch_pieces` lief unter Last 3 von 3 Runden grün, im eigenen Prozess. |
| H46 | PASS ohne Last (Urteil unverändert) | Ohne Zusatzlast waren die Lücken 24,7 bis 33,9 ms. Unter Last 3 von 3 Runden rot, wobei schon die Lücke ohne Arbeit 52 bis 75 ms betrug (V1). |
| H52 | PASS (Nachweis neu) | Die README nennt die Obergrenze von 60 s und die Grenze bei gleicher Erstellungszeit (N2) sowie die Dopplung bei gesperrter Junction (N1, unter „Bekannte Grenzen“). |

### Stand B3, N1 bis N4

- **B3: behoben.** Beide Änderungen sind nötig, das zeigen die Gegenproben:
  - Ohne die Prüfung des Tokens vor `touched` (N13) werden die Tests rot, obwohl `drive` geändert ist.
  - Ohne die geänderte Reihenfolge in `drive` (N14) werden sie ebenfalls rot, obwohl die Prüfung des Tokens bleibt.
  - Die eigenen Varianten S1 bis S8 sind grün, jede unter Last dreimal wiederholt:

| Fall | Ergebnis |
|---|---|
| S2 `Normal` mit geänderten kleinen Dateien | Die alte eingelesene Fassung bleibt, der nächste Lauf liest neu ein. |
| S3 neue Dateien | Kein Datensatz für wartende neue Dateien, auch wenn alles neu ist. |
| S4 `RetryFailed` | Die Dateien `Failed` bleiben `Failed` mit Meldung. |
| S5 Abbruch während Parser, Chunker oder Embedder | Wartende geänderte Dateien unverändert; Rückkehr 0,63 bis 1,68 ms. |
| S6 `watch`, erster Durchgang | Geänderte Dateien unverändert, keine neue Datei mit Datensatz; Ende nach 0,74 bis 1,27 ms. |
| S7 zwei Läufe (`Full` abgebrochen, `Normal` läuft) | Der andere Lauf bekommt alle 6 Dateien, I1 und I2 gelten. |
| S8 Speicher mit 30 ms je Schreibvorgang | Kleine Dateien unverändert; Rückkehr 136 bis 202 ms. |

  - Einen weiteren Weg, auf dem nicht begonnene Dateien bei einem **Abbruch** aufgeräumt werden, habe ich nicht gefunden. Beim **Fehler des Aufrufs** gibt es einen, siehe N5.
- **N1:** Nur dokumentiert, das Verhalten ist unverändert. Bleibt Entscheidung des Inhabers.
- **N2:** Dokumentiert, erledigt.
- **N3:** Die neuen Tests des Baus erkennen jetzt N01, N02, N05, N09 und N11 (alle rot). Der Test zu N01 ist aber lastabhängig, siehe B4.
- **N4:** Erledigt (`tests/watch_pieces.rs`).

### Gegenproben

Jeweils eine Stelle in der Kopie geändert und danach wiederhergestellt.

| Nr. | Bruch | Ziel | Ergebnis |
|---|---|---|---|
| N01 | keine Wiederholung bei Freigabeverletzung | `h45_a_junction_held_open_for_a_moment_…` | rot |
| N02 | jeder andere Fehler gilt als Symlink | `h45_a_junction_that_cannot_be_opened_…` | rot |
| N05 | `Unknown` vor den Übergeh-Regeln | `h45_a_hidden_junction_held_open_…` | rot |
| N09 | neu eingerichtete Überwachung ohne sofortigen Abgleich | `h37_a_folder_created_anew_with_a_file_…` | rot |
| N11 | `after_cancel` ohne Bedingung `touched` | beide B3-Tests | rot |
| N13 (neu) | Prüfung des Job-Tokens vor `touched` entfernt, `drive` bleibt behoben | beide B3-Tests; eigene S1, S6, S8 | rot (S5 grün) |
| N14 (neu) | `drive`, Hauptschleife: wieder zuerst den Auftrag abfragen | beide B3-Tests; eigene S1, S6, S8 | rot (S5 grün) |
| N15 (neu) | `drive`, innere Schleife ohne Stufen: Auftrag zuerst | eigene S1, S5, S8 | grün. Der Zweig greift erst, wenn der Auftrag keine Stufen mehr meldet; die Reihenfolge ist dort ohne Folge. |
| N16 (neu) | Der letzte Interessent bricht das Job-Token nicht ab | `cancel` | rot. Mehrere Tests (B3, `h33_…`, `h31_…_512_mb`) scheiterten, der Lauf hing danach und wurde nach 17,5 min abgebrochen. |
| N17 (neu) | Wiederholungen 6 → 2 | `h45_a_junction_held_open_for_a_moment_…` | rot |
| N18 (neu) | `Queue::run` ohne Abbruchprüfung am Schleifenbeginn | `cancel` | grün. Die Prüfung ist neben der neuen `drive` überflüssig, das ist keine Lücke. |

### Zahlen

- **Werkzeuge:** `cargo fmt --all --check` Exit 0. `cargo clippy --workspace --all-targets --all-features -- -D warnings` Exit 0, 0 Warnungen. `cargo doc --workspace --no-deps` mit `RUSTDOCFLAGS=-D warnings` Exit 0. `cargo check --workspace --all-targets --locked` Exit 0.
- **Workspace:** `cargo test --workspace --no-fail-fast` ergibt 650 bestanden, 0 rot, 4 ignoriert (ein Lauf).
- **`kb-ingest`:** 117 Tests, 1 ignoriert. Die Zahl stimmt: 6 Einheitentests sowie 11, 2, 4, 1, 21, 7, 16, 37, 11 und 1 je Testdatei.
- **Einzelläufe:** Alle 112 aufgelisteten Integrationstests liefen einzeln grün, 136,1 s, H56 ist ignoriert. Über 10 s lagen `h32_…_slow` mit 11,8 s, `h47_…_slow` mit 22,3 s und `h38_five_thousand_…_slow` mit 22,8 s.
  - Ein früherer Einzellauf direkt nach den Gegenproben nutzte noch Testbinärdateien mit eingebautem Bruch. Ich habe ihn verworfen und nach einem Neubau wiederholt.
- **Test zu N01 (B4):**

| Bedingung | rot |
|---|---|
| bei höherer Fremdlast: allein | 4 von 30 |
| bei höherer Fremdlast: ganze Datei `special` | 8 von 10 |
| bei geringerer Fremdlast: allein | 0 von 30 |
| bei geringerer Fremdlast: ganze Datei `special` | 2 von 10 |
| unter 20 Lastprozessen | 3 von 3 Runden |

- **Diagnose zu B4 (S10, 30 Runden):** Die beiden Fehlschläge fielen mit Haltezeiten von 64,7 und 73,3 ms statt 15 ms zusammen. Der Thread, der den Handle freigibt, kam zu spät, und die Wiederholungen von etwa 63 ms waren erschöpft. Die Junction gilt dann als unbekannt, die Dokumente bleiben; das ist das gewollte Verhalten.
- **Last:** 3 Runden mit 20 Dauerprozessen über `watch`, `watch_pieces`, `progress`, `cancel`, `executor` und `special`.

| Testdatei | Dauer der Runden | Ergebnis |
|---|---|---|
| `watch` | 26, 32 und 34 s | grün |
| `watch_pieces` | – | grün |
| `progress` | – | grün |
| `cancel` | 28, 38 und 29 s | grün |
| `executor` | 47, 74 und 49 s | H46 rot 3 von 3 |
| `special` | – | Test zu N01 rot 3 von 3 |

  - H31, Abbruch bis Rückkehr:

| Stelle | Zeit |
|---|---|
| Parser | 371 bis 394 µs |
| Hashen | 133 bis 167 µs |
| Chunker | 294 bis 304 µs |
| Embedder | 335 bis 376 µs |
| Auflisten | 23 bis 25 µs |
| nicht begonnene Dateien (`sync`) | 602 bis 724 µs |
| nicht begonnene Dateien (`watch`, Ende) | 0,77 bis 1,30 ms |

  - H39: `watch` endete 0,50 bis 1,04 ms nach dem Abbruch.
  - H37: Datei im neu angelegten Ordner nach 424 bis 487 ms gelesen; nach einer Pause 34 bis 93 µs nach der anderen Meldung.
  - H38 mit 5.000 Dateien: gelesen nach 22,3, 27,7 und 30,6 s; das Schreiben dauerte 3,1 bis 4,0 s.
  - H46 unter Last, längste Lücke in ms:

| Abschnitt | Runde 1 | Runde 2 | Runde 3 |
|---|---|---|---|
| Auflisten | 52,1 | 48,3 | 43,6 |
| Hashen | 65,7 | 76,1 | 55,5 |
| `watch` | 52,7 | 63,2 | 51,3 |
| Leerlauf | 69,0 | 74,6 | 52,0 |

  - H46 ohne Zusatzlast: Auflisten 24,7 bis 28,2 ms, Hashen 26,1 bis 26,9 ms, `watch` 25,9 bis 33,9 ms, Leerlauf 29,7 bis 32,1 ms.
- **Umfang:** Gegenüber `f868d7f` ist `Cargo.lock` weiter nur um 84 Zeilen gewachsen, mit denselben neuen Paketen. `kb-core` ist ohne Diff.
- **Aufräumen:**
  - Durch das Abbrechen des hängenden Laufs bei Gegenprobe N16 blieb ein Testordner `kb-ingest-test-*` im Temp-Ordner zurück. Ich habe ihn gelöscht; danach liegt dort keiner mehr.
  - Eigene Kopie und Zielordner (12 GB) sind gelöscht.

### Neue Befunde

**B4 (Blocker, H04): Der neue Test zu N01 hängt von der Last ab.**

- **Reproduktion:** Die ganze Datei `special` zehnmal laufen lassen, während andere Prozesse rechnen (hier weitere Agenten, CPU etwa 60 %).
- **Ergebnis:** `h45_a_junction_held_open_for_a_moment_is_read_after_a_retry` ist in 2 bis 8 von 10 Läufen rot, mit der Meldung `round N: []`. Unter 20 Lastprozessen ist er immer rot.
- **Ursache:** Die Haltezeit von 15 ms wird über einen eigenen Thread mit `sleep` beendet. Kommt dieser Thread spät an die Reihe, dauert das Halten mehr als die etwa 63 ms der Wiederholungen (gemessen 64,7 und 73,3 ms). Der Lauf findet die neue Datei dann richtigerweise nicht.
- **Folge:** `cargo test --workspace` ist auf einer belasteten Maschine, etwa in der CI, nicht verlässlich grün. Zu beheben ist der Testaufbau, nicht das Paket.
  - Möglicher Ansatz für den Bau, nicht geprüft: die Freigabe an einen Zeitpunkt im Lauf koppeln, etwa über einen Haken beim ersten Versuch, statt an eine Wartezeit.
  - Gegenprobe N17 zeigt, dass der Test die Wiederholung grundsätzlich prüft.

**N5 (mittel; F2 und H22, offene Frage): Nach einem Fehler des Speichers bei einer Datei wird eine Datei zurückgesetzt, die beim Fehler nur wartete.**

- **Reproduktion (S9):**
  1. Den Ordner W mit `a1.pdf` (300 MB), `e0.md` und `z0.md` bis `z3.md` anlegen, alles eingelesen.
  2. Den Speicher so einrichten, dass jeder Schreibvorgang 30 ms dauert und dabei die Kontrolle abgibt, wie ein echter.
  3. Alle Dateien ändern. `upsert_document` für `e0.md` liefert `Error::Store`.
  4. `sync(Normal)` starten.
- **Erwartet:** Der Aufruf endet mit `Store`, die nur wartenden kleinen Dateien behalten ihre eingelesene Fassung.
- **Tatsächlich, 5 von 5 Läufen:** `z0.md` beginnt, nachdem `e0` gescheitert ist (`z0.md: Queued`), und wird danach mit `upsert(Queued)`, `IndexDelete` und `upsert(Queued)` zurückgesetzt. Mit dem Mock-Speicher ohne Wartezeit tritt das nicht auf (S11: unverändert in 3 von 3).
- **Ursache (Codelesung):**
  - Bei einem Fehler des Aufrufs gibt der scheiternde Auftrag seinen Platz frei, wenn `run()` zurückkehrt.
  - Danach räumt er noch auf (`after_cancel`). `stop.cancel()` in `pass.rs` kommt erst, wenn sein Ergebnis vorliegt.
  - Gibt der Speicher beim Aufräumen die Kontrolle ab, nimmt ein wartender Auftrag den Platz mit noch gültigem Token.
- **Folge:** Ein weiteres eingelesenes Dokument ist bis zum nächsten Lauf nicht durchsuchbar. Das tritt nur auf, wenn der Fehler eine einzelne Datei trifft. Ein durchgehend kaputter Speicher lässt schon das erste `upsert(Queued)` der wartenden Datei scheitern.

### Offene Fragen an den Inhaber

1. **N5:** Gilt eine Datei, die nach dem Fehler einer anderen Datei, aber vor dem Ende des Aufrufs beginnt, als „Datei in Arbeit“ (F2)? Falls nicht, müsste der Lauf bei einem Fehler des Aufrufs stoppen, bevor der scheiternde Auftrag aufräumt.
2. **N1:** Soll eine Junction, deren Art unbekannt ist, ihr Ziel für die anderen Junctions der Runde sperren? Die Empfehlung des Baus steht im Bericht.
3. **B2, Restpunkt (F13):** kurzes exklusives Öffnen des Analysepunkts, unverändert offen.
4. **V1** (Wortlaut von H46), **V5**, **O1** und **V8:** unverändert offen.

### Nicht geprüft

- **N5:** nicht mit dem echten `kb-store` nachgestellt, nur mit einem verzögernden Speicher.
- **Wie aus Durchgang 2:** macOS, Linux, Netzlaufwerke, FAT, Ruhezustand und `cargo deny` sind weiterhin nicht geprüft.

---

## Vierter Durchgang (2026-12-12)

- Datum: 2026-12-12
- Bereich: Worktree `paket-h-kb-ingest` auf Basis `f868d7f`, nicht committet, 13 Einträge in `git status`. Stand nach dem Abschnitt „Nacharbeit nach dem dritten Prüfdurchgang“ in `kb-ingest/BERICHT.md`.
- Prüfweg: Ich habe auf einer eigenen Kopie gearbeitet. Die Kopie stimmte vor dem Löschen in `src` und `tests` mit dem Worktree überein (`diff -rq` ohne Unterschied). Den Worktree habe ich nicht verändert (vorher und nachher 13 Einträge).
- Gesamtergebnis: **FAIL, nur formal.** B4 und N5 sind behoben, und beim Bau liegt kein Blocker mehr. Offen bleibt F13 (Rest von B2), bis der Owner entscheidet. Für den Rest von N5 bei zwei gleichzeitigen Läufen braucht es ebenfalls eine Entscheidung des Owners (siehe Offene Fragen). Wenn der Owner F13 und N5 wie empfohlen entscheidet, ist das Ergebnis PASS.

### Geänderte Kriterien

| ID | Kriterium | Ergebnis | Nachweis |
|---|---|---|---|
| H04 / B4 | Junction-Art bei einer Sperre (Test N01) | PASS | Die ganze Datei `special` lief 10× unter Fremdlast (anderer Prüfer baute parallel): 10/10 grün. Der Einzeltest lief 30/30 grün. Unter 20 eigenen Lastprozessen lief `special` 10/10 und der Einzeltest 20/20 grün, in den Lastrunden 3/3. Die Gegenproben N01, N17 und P05 werden rot (siehe Tabelle). |
| H04 / Trennung | Der Test-Hook liefert nicht mit aus | PASS | `cargo doc -p kb-ingest` ohne Feature: weder `on_sharing_violation` noch `hashes_started` erscheinen. Im Lib-Build ist das Feature-Set leer. Kein anderes Crate hängt von `kb-ingest` ab. Der Hook steht hinter `#[cfg(all(windows, feature = "test-support"))]`, der Aufruf in `link_kind` hinter `#[cfg(feature = "test-support")]`. |
| F2 / H22 / N5 | Nach dem Store- oder Index-Fehler einer Datei beginnt keine wartende Datei mehr | PASS (ein Lauf) | Eigener Test T1: Fehler bei `upsert` (Queued), `save_content`, `Index::add` (`Error::Index`) und `upsert` (Indexed), jeweils mit `write_delay`, also einem Store, der die Kontrolle abgibt. An allen 4 Stellen: 2 Hashes (a1 und e0), 0 Schreibvorgänge für z0..z3, kleine Dateien unverändert, Rückgabe Err der jeweiligen Art. S9 aus Durchgang 3 ist jetzt unverändert. Gegenproben P01, P01b, P02, P03 und P07b werden rot. |
| F2 / N5, zwei Läufe | Wie oben, aber mit zwei gleichzeitigen `sync(Normal)` auf demselben Job | Rest (kein PASS, kein Blocker) | Eigener Test T2, 6 Runden mit dem zweiten Lauf sofort oder nach 20 ms: in 6/6 Runden wurden 1–2 kleine Dateien zurückgesetzt. Beide Aufrufe liefern `Err(Store)`, I1 und I2 halten. Dies ist der vom Bau genannte Rest. Bewertung unter „Status N5“. |

Alle übrigen Kriterien sind gegenüber dem dritten Durchgang unverändert.

### Status B4

**Behoben.** Der neue Test ist deterministisch. Er gibt das Handle beim 5. Fehlversuch frei, statt auf die Zeit zu setzen, und prüft, dass der Hook genau 5× aufgerufen wurde. Unter Last ist er stabil (Zahlen oben). Die Produktion ist sauber vom Hook getrennt.

### Status N5

**Für einen Lauf behoben.** `halt.fail()` stoppt die Kollegen, bevor aufgeräumt wird. Der Pfad ist an allen 4 Schreibstellen nachgewiesen, Index eingeschlossen.

**Rest bei zwei Läufen:** Ich halte ihn für vertretbar und nicht für einen Blocker. Gründe:
- Er tritt nur auf, wenn alle drei Bedingungen zusammenkommen: zwei Läufe gleichzeitig auf demselben Job (praktisch `watch` + `sync`, das Szenario von H28), ein Store-Fehler bei einer einzelnen Datei und ein Store, der die Kontrolle abgibt.
- Die Invarianten halten. Die betroffenen Dateien sind danach `Queued` ohne Hash, Chunks und Inhalt, sie werden also beim nächsten Lauf nachgeholt. Es gehen keine Daten verloren.
- Ob dieser Zustand erlaubt ist, hängt an der offenen Frage, wie F2 zu lesen ist (N5 unter Offene Fragen).

### Gegenproben (je eine Mutation, Quelle danach wiederhergestellt)

| ID | Mutation | Erwartet | Ergebnis |
|---|---|---|---|
| N01 | Das Junction-Ziel wird bei einer Sperre nicht wiederholt gelesen | rot | rot (`special`) |
| N17 | Eine Sperre zählt sofort als `Unknown` | rot | rot |
| P05 | `LINK_ATTEMPTS` 6 → 5 | rot (der Test gibt erst beim 5. Versuch frei) | rot |
| P06 | `LINK_ATTEMPTS` 6 → 7 | grün (Kontrolle) | grün |
| P01 | `halt.fail()` im Fehlerzweig entfernt | rot | rot (h22 und T1) |
| P01b | `fail()` setzt nur den Fehler und ruft kein `stop.cancel()` auf | rot | rot |
| P02 | Aufräumen vor `halt.fail()` | rot | rot (T1) |
| P03 | Keine Token-Prüfung vor `touched` | rot | rot |
| P04 | `.or_else(\|\| halt.error())` entfernt | rot | **grün in der Suite** (Lücke, siehe neue Befunde). Mein T2 zeigt den Fehler: in 6/6 Runden liefert ein Lauf `Err(Cancelled)`, obwohl niemand abgebrochen hat. |
| P04b | `halt.error()` liefert immer `None` | rot | grün in der Suite (gleiche Lücke) |
| P04c | Wie P04, mit Ausgabe in T2 | sichtbar | `Cancelled` statt `Store` in 6/6 Runden |
| P07 | `fail()` nur bei Store-Fehlern, nicht bei Index-Fehlern | rot | **grün im Test h22 des Baus**, rot in meinem T1 bei `Index::add` |
| P07b | `fail()` nur bei `upsert` | rot | rot |

Eigene neue Gegenproben in diesem Durchgang: P01b, P02, P03, P04, P04b, P04c, P05, P06, P07 und P07b (10). N01 und N17 sind aus früheren Durchgängen wiederholt.

### Zahlen

**Prüfbefehle und Suiten:**
- `cargo test --workspace`: 651 grün, 0 rot, 4 ignoriert. Das deckt sich mit der Angabe des Baus.
- Clippy (`-D warnings`), `cargo doc` und `--locked`: alle sauber.
- `cargo test -p kb-ingest` unter Fremdlast: einmal rot, H46 mit 50,19 ms (V1). Allein 5× grün mit 23,7–32,4 ms.
- Alle 113 kb-ingest-Tests einzeln: grün, 207,9 s.

**Lastrunden** mit 20 Lastprozessen, 3 Runden je Testdatei:

| Testdatei | Runde 1 | Runde 2 | Runde 3 |
|---|---|---|---|
| `watch` | 35 s, grün | 31 s, grün | 28 s, h36 und h39 rot |
| `watch_pieces`, `progress`, `special`, `process` | grün | grün | grün |
| `cancel` | 28 s, grün | 33 s, grün | 36 s, grün |
| `executor` | 59 s, grün | 61 s, H46 rot | 64 s, H46 rot |

H46, Lücken in ms je Runde:

| Phase | Runde 1 | Runde 2 | Runde 3 |
|---|---|---|---|
| Auflisten | 37,4 | 54,1 | 66,1 |
| Hashen | 47,7 | 54,3 | 42,3 |
| watch | 39,1 | 97,4 | 44,2 |
| Leerlauf | 48,9 | 71,3 | 74,3 |

**H31 unter Last**, Zeit vom Abbruch bis zur Rückkehr:

| Stelle | Zeit |
|---|---|
| Hashen | 156–223 µs |
| Parser | 306–418 µs |
| Chunker | 332–382 µs |
| Embedder | 344–392 µs |
| Auflisten | 17,7–23,3 µs |
| Nicht begonnene Dateien (`sync`) | 662–714 µs |
| Nicht begonnene Dateien (`watch`) | 899–961 µs |

**Weitere Zeiten unter Last:**
- H39: 0,63–2,02 ms.
- H37: 475–488 ms, nach einer Pause 34–140 µs.
- H38: 5000 Dateien in 3,24–3,41 s geschrieben, nach 20,2–27,6 s gelesen.

**Regressionen:**
- S1 und S3–S8 aus früheren Durchgängen: grün bzw. unverändert.
- S9: behoben (siehe oben).
- H28 (Fortschritt bei gleichzeitigem `watch` + `sync`): grün.
- Abbruch-Latenz: unauffällig.
- Durch diesen Diff ist keine Regression entstanden.

### Neue Befunde

- **NB1 (Testlücke, kein Blocker):** Kein Test der Suite prüft, dass `pass.rs` den Fehler aus `Halt` übernimmt (`error.or_else(|| halt.error())`). Ohne diese Zeile liefert einer von zwei gleichzeitigen Läufen `Err(Cancelled)`, obwohl niemand abgebrochen hat. Das verstößt gegen F2, weil der Aufrufer den Store-Fehler nicht sieht.
  - Reproduktion: Zeile entfernen (P04), dann zwei `sync(Normal)` gleichzeitig mit Store-Fehler bei einer Datei und `write_delay`.
  - Erwartet: beide `Err(Store)`.
  - Tatsächlich: einer `Err(Cancelled)`, in 6/6 Runden.
  - Empfehlung: einen Test nach dem Muster von T2 aufnehmen, der auf `Err(Store)` für beide Aufrufe prüft.
- **NB2 (Testlücke, kein Blocker):** h22 deckt nur Store-Fehler ab. Wird `fail()` bei Index-Fehlern weggelassen (P07), bleibt die Suite grün. Empfehlung: h22 um einen Fall mit `Index::add` erweitern.
- **NB3 (Zeitgrenze unter Last):** h36 und h39 laufen unter 20 Lastprozessen gelegentlich in das `wait_for`-Limit von 15 s nach einem Neustart von `watch` (watch.rs:140 und :351). Das geschah in Durchgang 2, Runde 1, und in Durchgang 4, Runde 3, also in 2 von 9 Lastrunden über die Durchgänge 2–4. Ohne Last ist es nie aufgetreten. Es ist kein Fehler im Verhalten, die Ursache ist das Zeitlimit des Tests. Empfehlung: zusammen mit V1 entscheiden, wie viel Last die Zeittests aushalten müssen.

### Nicht geprüft

- N5 mit dem echten `kb-store`, weil die Store-Fehler nur über den Mock auslösbar sind.
- T2 nur mit zwei `sync`, nicht mit `watch` + `sync`. Das Ergebnis lässt sich übertragen, ich habe es aber nicht gemessen.
- macOS, Linux, Netzlaufwerke, FAT und Ruhezustand: keine Umgebung vorhanden.
- `cargo deny`: in diesem Durchgang nicht erneut ausgeführt. Am Lockfile hat sich gegenüber Durchgang 3 nichts geändert.

### Offene Fragen an den Owner (alle noch offenen Punkte aus allen Durchgängen)

- **F13 (Rest von B2):** Die Junction-Art wird ohne `unsafe` nur über `junction::get_target` mit Share-Mode 0 gelesen, mit Wiederholungen bei einer Sperre. Restrisiko: Hält ein anderer Prozess die Junction länger offen, gilt sie als `Unknown`, und die Dokumente bleiben stehen. Empfehlung: den Rest so annehmen und in einem ADR festhalten. Eine eng begründete `unsafe`-Ausnahme lohnt sich nur, wenn Sperren im Betrieb tatsächlich auftreten.
- **V1 (H46 unter Last):** Die absolute Grenze ist unter Fremdlast nicht stabil (bis 97 ms). Empfehlung: H46 relativ zur Leerlauf-Lücke derselben Messung formulieren, z. B. höchstens das Doppelte des Leerlaufs. Dabei die Zeitgrenzen von h36 und h39 mit festlegen (NB3).
- **V5:** Die Einstellungen werden nach dem ersten Durchlauf nicht neu gelesen. Empfehlung: Neu lesen, und zwar beim nächsten Durchlauf und nicht mitten im Lauf. In der Spec festschreiben.
- **O1:** Unklar ist, ob ein Lesefehler einer einzelnen Datei während eines Laufs als Dateifehler zählt oder den Aufruf beendet. Empfehlung: als Dateifehler zählen und F2 entsprechend präzisieren (nur Store- und Index-Fehler beenden den Aufruf).
- **V8:** Wird bei F13 der `unsafe`-Weg gewählt, ist die Abhängigkeit `junction` überflüssig. Empfehlung: in diesem Fall entfernen, sonst behalten.
- **N1:** Eine `Unknown`-Junction sperrt ihr Ziel bisher nicht für andere Einträge. Empfehlung: das Ziel sperren, damit die Dokumente darunter nicht durch einen zweiten Pfad doppelt erfasst oder gelöscht werden.
- **N5:** Es ist offen, wie F2 zu lesen ist: Beendet ein Store-Fehler den eigenen Aufruf oder alle laufenden Aufrufe auf demselben Job? Empfehlung: Nur den eigenen Aufruf. Der Rest bei zwei Läufen (1–2 Dateien wieder `Queued`, Invarianten gewahrt) ist dann zulässig und wird im ADR erwähnt. Sonst braucht es einen Halt je Job statt je Lauf, und das wäre ein neuer Bauauftrag.
- **NB1 und NB2:** Empfehlung: beide Tests nachziehen, ein kleiner Auftrag an den Bau ohne Änderung der Logik.
- **H38 „innerhalb von 2 s“:** Gemessen sind 20–28 s zum Lesen von 5000 Dateien unter Last. Empfehlung: nach Auslegung 10 auf den Beginn der Verarbeitung beziehen, nicht auf das Ende, und so in der Spec festschreiben.
- **kb-core-Kandidaten aus BERICHT.md** (Vertragsänderungen in kb-core): Empfehlung: in eine eigene kb-core-Fassung übernehmen, nicht in Paket H.
- **Basis-Branch:** Das Paket liegt auf `f868d7f` und ist nicht committet. Empfehlung: vor dem Merge auf das aktuelle `main` heben und die Suite erneut ausführen.

### Aufräumen

- Mein Prüfordner ist vollständig gelöscht, einschließlich der Kopie und des Build-Ziels (etwa 12 GB).
- In Temp sind keine Testordner `kb-ingest-test-*` übrig.
- Auf C: sind danach 55,9 GB frei. Während der Arbeit lag der freie Platz immer über 25 GB.
- Ich habe nichts committet und nichts gepusht.

## Fünfter Durchgang (2026-12-12)

- Datum: 2026-12-12
- Bereich: Worktree `paket-h-kb-ingest` auf Basis `f868d7f`, nicht committet, 13 Einträge in `git status`. Stand nach dem Abschnitt „Nacharbeit nach dem vierten Prüfdurchgang“ in `kb-ingest/BERICHT.md`.
- Umfang: nur NB1 und NB2 aus dem vierten Durchgang.
- Prüfweg: Ich habe auf einer eigenen Kopie gearbeitet. Die Kopie war vor dem Löschen mit dem Worktree identisch (`diff -rq` ohne Unterschied). Den Worktree habe ich nicht verändert.
- Gesamtergebnis: **PASS für NB1 und NB2.** Beide Testlücken sind geschlossen. Für das Paket insgesamt gilt weiter das Urteil aus Durchgang 4: FAIL, aber nur formal, bis der Owner F13 und N5 entschieden hat.

### Geänderte Kriterien

| ID | Kriterium | Ergebnis | Nachweis |
|---|---|---|---|
| H22 / F2, NB1 | Zwei Läufe auf demselben scheiternden Auftrag enden beide mit dem Fehler | PASS | `process::h22_two_runs_on_one_failing_job_both_end_with_the_error` ist grün (`cargo test -p kb-ingest`). Ohne die Übernahme des Fehlers aus `Halt` wird die Suite rot (P04, P04b). |
| H22 / F2, NB2 | Ein Index-Fehler hält den Lauf vor dem Aufräumen an | PASS | `process::h22_a_store_or_index_error_leaves_files_that_only_waited_as_they_were` ist grün. Wenn `fail()` nur bei Store-Fehlern läuft, wird die Suite rot (P07, P07c). |
| Trennung der Testhilfe | `jobs_joined` liefert nicht mit aus und ändert das Verhalten ohne Feature nicht | PASS | Nachweise im nächsten Abschnitt. |

### Testhilfe `jobs_joined` und `set_gate`

**Abgrenzung im Code:**
- `jobs_joined` steht nur in drei Stellen, alle hinter `#[cfg(feature = "test-support")]`:
  - das Feld `Queue::joined` (queue.rs:137),
  - das `fetch_add` im Zweig `joinable` von `drive` (queue.rs:192),
  - die Methode `FileIngestor::jobs_joined` (lib.rs:197).
- Außer dem atomaren Zähler hat die Hilfe keine Wirkung.
- `set_gate` liegt nur in `tests/common/mod.rs`. Das Tor gibt spätestens nach 30 s frei, ein Test kann daran also nicht hängen bleiben.

**Prüfbefehle:**
- `cargo doc -p kb-ingest --no-deps` (ohne Feature, `-D warnings`) ist sauber.
- In der erzeugten Doku kommt keiner der Namen `jobs_joined`, `hashes_started`, `on_sharing_violation` oder `pause_reports` vor (0 Dateien).
- `FileIngestor` zeigt dort nur `new`, `sync`, `watch`, `with_folder_check_interval`, `with_quiet_period` und `with_rescan_interval`.
- `cargo clippy -p kb-ingest --lib -- -D warnings` ohne Feature ist sauber. Ein ungenutzter Import (`Ordering`) wäre dabei aufgefallen.

**Vergleich mit Durchgang 4: nur Ersatznachweis.** Einen Schnappschuss des Stands von Durchgang 4 gibt es nicht mehr, weil der Prüfordner auftragsgemäß gelöscht wurde. Ein echter Diff war daher nicht möglich. Stattdessen:
- Die sechs Code-Ausschnitte, auf denen die Gegenproben aus Durchgang 4 beruhten, sind jeweils genau einmal und unverändert vorhanden. Das betrifft:
  - den Fehlerzweig in `process.rs` (`halt.fail` vor `after_cancel`),
  - `Halt::fail` mit `stop.cancel()`,
  - `error.or_else(|| halt.error())`,
  - in `fs.rs`: `LINK_ATTEMPTS = 6`, den Sharing-Violation-Zweig und den Hook-Aufruf.
- Der Fehlerzweig in `process.rs` (Zeilen 55–75) stimmt wörtlich mit dem Auszug aus Durchgang 4 überein.
- Die Fundstellen von `Halt` in `pass.rs` stehen auf denselben Zeilennummern wie in Durchgang 4 (74, 79, 365, 369, 385, 394, 416, 417).
- `Cargo.lock` und `kb-ingest/Cargo.toml` sind seit dem 2026-12-11 unverändert.

**Workspace-Lauf entfällt.** Kein anderes Crate hängt von `kb-ingest` ab (`cargo tree --workspace -i kb-ingest` zeigt nur das Paket selbst). Außerhalb der `cfg`-Blöcke habe ich keine Änderung am Produktionscode gefunden.

### Gegenproben (je eine Mutation, Quelle danach wiederhergestellt und gegen den Worktree verglichen)

| ID | Mutation | Lauf | Erwartet | Ergebnis |
|---|---|---|---|---|
| P04 | `error.or_else(\|\| halt.error())` → `error` | `cargo test -p kb-ingest --no-fail-fast` | rot | rot: `h22_two_runs_…` FAILED, process 22/1 |
| P04b | `Halt::error` liefert immer `None` (`.filter(\|_\| false)`) | ganze Suite | rot | rot: `h22_two_runs_…` FAILED |
| P07 | `fail()` nur bei `ErrorKind::Store` | ganze Suite | rot | rot: `h22_a_store_or_index_…` FAILED |
| P07c | `fail()` nur bei `Store \| StorageFull` (wie Gegenprobe 32 des Baus) | `--test process h22_` | rot | rot: `h22_a_store_or_index_…` |
| P01 | `halt.fail` entfernt | `--test process h22_` | rot | rot |
| P03 | `Halt::fail` ohne `stop.cancel()` | `--test process h22_` | rot | rot |
| P09 | `Halt::error` mit `clone` statt `take` | `--test process h22_` | grün (Kontrolle, ohne Wirkung) | grün |
| Q1 | Der Zähler `jobs_joined` zählt nicht | `--test process h22_two_runs` | rot (das Tor greift nicht) | rot nach 60 s: „the runs did not meet“ |
| Q2 | `joinable` immer `false`, kein Lauf kann sich an einen Auftrag anhängen | `--test process h22_two_runs` | rot | rot nach 120 s |

Q1 und Q2 zeigen: Der Test meldet es, wenn sich die beiden Läufe nicht treffen. Er bleibt in diesem Fall nicht still grün.

### Zahlen

**Prüfbefehle** (`CARGO_BUILD_JOBS=4`): alle sauber.
- `cargo fmt --all --check`
- `clippy -p kb-ingest --all-targets -D warnings`
- `clippy -p kb-ingest --lib -D warnings` ohne Feature
- `clippy --workspace --all-targets --all-features -D warnings`
- `doc` mit `-D warnings`
- `check --workspace --locked`

**`cargo test -p kb-ingest --no-fail-fast`:** 119 bestanden, 0 fehlgeschlagen, 1 ignoriert, über 12 Testbinaries. Das deckt sich mit der Angabe des Baus.

**Stabilität:**

| Lauf | `h22_two_runs_…` (NB1) | `h22_a_store_or_index_…` (NB2) |
|---|---|---|
| 10× unter Fremdlast (CPU 77 %, paralleler Bau) | 10/10 grün, 0,27–0,38 s | 10/10 grün, 4,28–4,99 s |
| 20× unter 20 Lastprozessen (CPU 100 %, 22 logische Kerne) | 20/20 grün, 0,55–1,49 s | 20/20 grün, 8,11–13,79 s |

Zusätzlich lief die ganze Testdatei `process` mit parallelen Tests 5× unter 20 Lastprozessen: 5/5 grün, 10,9–20,0 s.

### Status

- **NB1:** geschlossen.
- **NB2:** geschlossen.
- **Rest von N5** (zwei Läufe; eine kleine Datei wird wieder `Queued`): ausdrücklich nicht abgedeckt, wie im Bericht des Baus angegeben. Er bleibt eine Frage an den Owner.

### Neue Befunde

- Keine.

### Nicht geprüft

- **Echter Diff gegen den Stand von Durchgang 4:** nicht möglich, kein Schnappschuss vorhanden. Den Ersatznachweis beschreibt der Abschnitt „Testhilfe“.
- **Voller Workspace-Lauf:** entfallen. Kein anderes Crate hängt von `kb-ingest` ab, und Lockfile und Manifest sind unverändert.
- Alles, was Durchgang 4 unter „Nicht geprüft“ aufführt, gilt unverändert weiter.

### Offene Fragen an den Owner

- Unverändert, siehe die vollständige Liste im vierten Durchgang (F13, V1, V5, O1, V8, N1, N5, H38, kb-core-Kandidaten, Basis-Branch).
- NB1 und NB2 sind erledigt und fallen aus dieser Liste heraus.

### Aufräumen

- Mein Prüfordner des fünften Durchgangs ist samt Kopie und Build-Ziel gelöscht.
- Den Rest meines Prüfordners aus Durchgang 3 (nur Hilfsskripte, etwa 0,6 MB) habe ich ebenfalls gelöscht.
- In Temp liegen keine Testordner `kb-ingest-test-*`.
- Auf C: sind danach 63,6 GB frei. Der Platz lag während der Arbeit nie unter 25 GB.
- Ich habe nichts committet und nichts gepusht.

## Sechster Durchgang (2026-12-12)

- Datum: 2026-12-12
- Bereich: Worktree `paket-h-kb-ingest`, Basis e0ce09f, mit nicht committeter Nacharbeit: 10 geänderte Dateien (588 +, 72 −) und `tests/common/load.rs` neu.
- Prüfweg: eigene Kopie. Sie war vor dem Löschen mit dem Worktree identisch. Der Worktree ist unverändert (11 Einträge in `git status`).
- Spezifikation: `docs/abnahme-kb-ingest.md` Fassung 5, Stand f834427. Dazu ADR 0256 bis 0262, 0285, 0294 und 0295.
- Gesamtergebnis: **FAIL** (ein geringer Befund, B6-1). Alle übrigen Kriterien mit Bezug zu den neuen ADRs sind PASS.

### Kriterien mit geändertem Urteil oder neuem Nachweis

| ID | Kriterium | Ergebnis | Nachweis |
|---|---|---|---|
| F2/H22 (ADR 0260) | `InvalidInput` aus `upsert_document` ist ein Fehler der Datei, ohne Datensatz | **FAIL (gering)** | Die Tests des Baus sind grün (`h22_a_record_rejected_…`, `h22_a_rejected_first_record_…`). Mein Prüffall U1 ist rot, Reproduktion unter B6-1. |
| F2/H22 (ADR 0295) | Wird schon der erste `Queued` einer indexierten Datei abgelehnt, bleibt die alte Fassung | PASS | `h22_a_rejected_first_record_of_an_indexed_file_keeps_its_old_version` ist grün; Gegenprobe 40 macht ihn rot. |
| F2/H22 (ADR 0257) | Zwei Aufrufe am selben scheiternden Auftrag enden beide mit dem Fehler | PASS | `h22_two_runs_on_one_failing_job_both_end_with_the_error` ist grün. Das README nennt den Rest. |
| F2 (StorageFull) | Ein Fehler `StorageFull` aus `upsert` beendet den Aufruf | PASS | Eigener Prüffall U5 ist grün. |
| H22 (InvalidInput aus `save_content`/`Index::add`) | Die Datei bekommt einen Datensatz `Failed{InvalidInput}` und behält keine Chunks und keinen Inhalt | PASS | Eigener Prüffall U4: Datensatz `Failed{InvalidInput}`, I1 und I2 erfüllt. |
| H36 a (ADR 0261) | Der nächste Durchlauf von `watch` übernimmt geänderte Ausschlüsse ohne Neustart | PASS | `h36_a_…` ist grün, der nächste Durchlauf kam nach 4,53–4,61 s. Gegenprobe 37 macht ihn rot (nach 120 s). |
| H36 b | Nach einem Neustart gilt der neue Umfang sofort | PASS | `h36_b_…` ist grün. |
| V5 (ADR 0261) | Eine Datei an einem gestrichenen Ausschluss kommt mit dem nächsten Durchlauf | PASS | Eigener Prüffall U6: nicht innerhalb von 1,5 s (alter Umfang), eingelesen nach 4,99 s, also beim nächsten Durchlauf (Abstand im Test 5 s). |
| H38 (ADR 0262, 0285, 0294) | Die Verarbeitung beginnt höchstens 2 s nach dem Ende der Ruhezeit; alle 5.000 Dateien, keine doppelt | PASS | Ruhig: 29,5 ms, die Grenze wurde geprüft (gemessene Fremdlast 42 %). Unter Last: 45–75 ms, die Prüfung entfiel mit Vermerk (86–88 %). Gegenproben 38 und 38b machen den Test rot (2,98 s bzw. 3,88 s). |
| H39 | `watch` endet höchstens 1 s nach dem Abbruch und überlappt beim Neustart nicht | PASS (offene Frage zu 1 s) | Gemessen 0,72–0,85 ms, auch bei 91 % Last. |
| H45 (19) (ADR 0256, 0259) | Eine Junction unbekannter Art sperrt ihr Ziel | PASS | `special::h45_19_…` ist grün. Gegenprobe 36 und meine Varianten 35' und 36b machen ihn rot. |
| H46 (ADR 0258) | Lastregel bis 50 % | PASS | Ruhig: Lücken von 18,7/25,2/24,6 ms, geprüft bei 21 % Fremdlast. Unter Last: bis 61,8 ms, die Prüfung entfiel mit Vermerk (86–87 %). Gegenproben 39 und 39b machen den Test rot. |
| F13 (ADR 0256) | Der Rest bei gesperrten Junctions ist als bekannte Grenze dokumentiert | PASS | Das README nennt ihn als Grenze, mit 0,23 %. |
| H04 | Prüfbefehle | PASS | Siehe „Zahlen“. |
| H03, H53 | Diff nur in `kb-ingest/` und `Cargo.lock`; keine Pfade, keine Werkzeugnamen, LF, kein BOM | PASS | `git diff --stat main...` zeigt außerhalb von `kb-ingest/` nur `Cargo.lock`. Die Suche nach Benutzerpfaden und Werkzeugnamen ergab nichts, CR = 0. |

Alle übrigen Kriterien sind gegenüber den Durchgängen 1 bis 5 unverändert.

### Lastregel `tests/common/load.rs` gegen ADR 0258 und 0294

**Messung der Fremdlast:**
- Gemessen wird über die Rohzähler `Win32_PerfRawData_PerfOS_Processor` (`_Total`), einmal beim Start und einmal am Ende der Messung. Davon wird die CPU-Zeit des eigenen Prozesses geteilt durch die Zahl der Kerne abgezogen.
- Die Formel stimmt. Gegen den formatierten Zähler, sekündlich gemittelt, ergab sie 70,2/72,6 %, 90,9/90,5 %, 90,9/90,2 % und 90,9/89,0 %.
- Bei 91 % Gesamtlast meldeten die Tests 83–88 % Fremdlast. Die Differenz ist der eigene Anteil des Testprozesses.
- Ruhiger Rechner (Grundlast 3–8 %), h39 und h36 b einzeln: 4–18 %, die Grenzen wurden geprüft.
- Die ganze Datei `watch` auf einem ruhigen Rechner: 10–21 %. Ohne h38: 3–4 %. Die parallele Dateiflut von h38 erzeugt also Fremdlast, vermutlich über Virenscanner und Indexdienst. Das ist unkritisch.

**Weitere Prüfpunkte:**
- **Schwelle 50 %:** wie vorgegeben (`LOAD_LIMIT`). Gegenproben 38b und 39b mit Schwelle 101 % machen die Tests rot.
- **Vermerk:** „time check left out, load of other processes N % > 50 %“ mit allen gemessenen Zeiten, sichtbar mit `--nocapture`. Lässt sich die Last nicht messen, gelten die Grenzen.
- **Obergrenze gegen Hängen:** `HANG` 120 s je Wartestelle; H38 wartet höchstens 180 s; `stop_watch` hat ein Zeitlimit von 10 s. Das README nennt die Werte. Belegt durch Gegenprobe 37: rot nach 120,96 s, kein Hängen.
- **ADR 0294:** H38 läuft über `TimeChecks`. Der Bericht des Baus nennt die gemessene Auslastung (83–87 % bzw. 91 %), nicht nur die Zahl der Lastprozesse.

### Eigener Lastlauf mit voller Fremdlast

- Last: 22 Prozesse ohne gemeinsame Sperre. Jeder prüft die Uhr nur alle 2 Mio. Schritte und die Stopp-Datei nur alle 20 Mio. Schritte.
- Auslastung, über 60 s gemessen (Rohzähler / formatierter Zähler): 90,9/90,5 %, 90,9/90,2 % und 90,9/89,0 % in den drei Runden.
- Je Runde liefen `executor`, `watch` und `watch_pieces` mit `--nocapture`: 3/3 Runden grün, 109–111 s je Runde. In jeder Runde entfielen alle Zeitprüfungen mit Vermerk.
- Zum Vergleich eine Runde ohne eigene Last: grün in 55 s. Dabei liefen parallele Arbeiten eines anderen Agenten, die Gesamtlast lag bei 38,7 %. H46 und H38 wurden geprüft (21 % und 42 %); bei H36 und H39 entfiel die Prüfung (54–61 % gemessen).

Messwerte unter Last:

| Messwert | Wert |
|---|---|
| H46 längste Lücke: Auflisten / Hashen / `watch` / Leerlauf | 41–50 / 26–51 / 38–62 / 39–59 ms |
| H36 a, nächster Durchlauf | 4,53–4,61 s |
| H36 b, Neustart | bis 5,69 s |
| H39, erster Abgleich | bis 6,37 s |
| H39, Ende nach dem Abbruch | 0,72–0,85 ms |
| H38, erste Datei `Queued` nach dem Ende der Ruhezeit | 45–75 ms |
| H38, Durchsatz | 147–181 Dateien/s (ohne Last 312) |

Ein Hinweis zu meinen früheren Lastläufen in den Durchgängen 4 und 5: Mein Lastskript nutzte keine gemeinsame Sperre (Stopp-Datei statt `multiprocessing.Event`). In Durchgang 5 zeigte `LoadPercentage` 100 %. Der Nebenbefund aus ADR 0294 betrifft die Skripte des Baus.

### Gegenproben 33 bis 40 (selbst nachgestellt, Quelle danach wiederhergestellt und mit dem Worktree verglichen)

| Nr. | Bruch | Ergebnis |
|---|---|---|
| 33 | Zweig für `InvalidInput` in `process` greift nie (`if false`) | rot: `h22_a_record_rejected_…` und `h22_a_rejected_first_record_…` |
| 34 | `rejected` entfernt nie | rot: `h22_a_record_rejected_…` |
| 40 | `rejected` entfernt jeden vorhandenen Datensatz | rot: `h22_a_rejected_first_record_…` |
| 35' (eigene Form) | Ziel einer `Unknown`-Junction ist `None` (sie belegt nichts) | rot: `h45_19_…` |
| 36 | Gewinner unbekannter Art belegt sein Ziel nicht | rot: `h45_19_…` |
| 36b (eigene) | Belegung nur für genau dasselbe Ziel, nicht für Ziele darin (2 Stellen) | rot: `h45_19_…` |
| 37 | kein `reload` vor dem Abgleich nach F1 und F9 | rot: `h36_a_…` (nach 120 s) |
| 37b (eigene) | kein `reload` vor dem Abgleich eines wieder verfügbaren Ordners | **grün:** Testlücke, vom Bau selbst genannt |
| 38 | Ruhezeit zehnfach | rot: Beginn 2,98 s nach der Ruhezeit, bei 37 % Fremdlast |
| 38b | wie 38, dazu Schwelle 101 % | rot: 3,88 s |
| 39 | H46-Grenze 1 ms | rot, bei 15 % Fremdlast |
| 39b | wie 39, dazu Schwelle 101 % | rot, bei 38 % Fremdlast |

### Eigene Prüffälle

| Fall | Vorgehen | Ergebnis |
|---|---|---|
| U1 | Datei vorher `Failed{Parse}`, dann geändert; `upsert(Queued)` mit `InvalidInput` abgelehnt | **rot**, siehe B6-1 |
| U2 | Indexierte Datei, nur die Zeit geändert (gleicher Inhalt); `upsert` abgelehnt | Ergebnis `Failed{InvalidInput}`, Datensatz bleibt unverändert `Indexed`, I1 und I2 erfüllt. Gehört zu B6-1. |
| U3 | Datensatz `Queued` aus einem früheren Store-Fehler, dann `upsert(Queued)` abgelehnt | grün: kein Datensatz |
| U4 | `InvalidInput` aus `save_content` und aus `Index::add` | grün: Datensatz `Failed{InvalidInput}` |
| U5 | `StorageFull` aus `upsert` | grün: Aufruf endet mit `StorageFull` |
| U6 | V5: Datei an einem gestrichenen Ausschluss während `watch` | grün: eingelesen beim nächsten Durchlauf (4,99 s) |

### Befunde

**B6-1 (H22/F2, gering): Ein vorhandener Datensatz `Failed` bleibt, wenn der Speicher den Datensatz ablehnt.**

Reproduktion:
1. `single(&hooks)` aufbauen und zusätzlich die Datei `W\kaputt.md` anlegen.
2. `sync` ausführen: Ergebnis und Datensatz `Failed{Parse}`, Größe 22.
3. `lib.modify("W\kaputt.md")`.
4. Hook setzen: `Call::Upsert("kaputt.md", Queued)` liefert `Err(InvalidInput)`.
5. `try_sync(Normal)` ausführen.

- **Erwartet** (F2, H22; die Ausnahme nach ADR 0295 gilt nur für indexierte Dateien): Ergebnis `Failed{InvalidInput}`, kein Datensatz.
- **Tatsächlich:** Ergebnis `Failed{InvalidInput}`, aber der Datensatz bleibt `Failed{Parse, "parser error: no mock document for kaputt.md"}` mit der alten Größe 22. Das gleiche Bild im zweiten Lauf; I1 und I2 halten.
- **Ursache:** `Work::rejected` entfernt nur einen Datensatz `Queued`. In U2 bleibt aus demselben Grund bei der Abkürzung über den Hash ein `Indexed` stehen.
- Das README sagt pauschal: „behält keinen eigenen Datensatz“.
- **Praktische Bedeutung: sehr gering.** `kb-store` lehnt nach dem Bericht nur fremde Pfade, relative Pfade oder nicht speicherbare Datensätze ab.
- **Empfehlung:**
  - (a) ADR 0295 auf „ein vorhandener Datensatz, der nicht der eigene `Queued` dieses Auftrags ist, bleibt unverändert“ erweitern und das README korrigieren. Das ist die kleinste Lösung, und U2 wäre damit ebenfalls abgedeckt.
  - (b) Oder `rejected` entfernt auch einen Datensatz `Failed`. Das ist F3-sicher, weil ein `Failed` keine Chunks und keinen Inhalt hat.

**N6-1 (Testlücke, kein Blocker):** Das Neulesen der Einstellungen vor dem Abgleich eines wieder verfügbaren Ordners (ADR 0261) ist nicht getestet. Gegenprobe 37b bleibt grün. Der Code ist vorhanden (`state.reload` im Zweig `urgent`), und der Bau nennt die Lücke selbst. Empfehlung: einen Test nachziehen.

**N6-2 (Doku, kein Blocker):** README und Bericht stammen aus der Zeit vor f834427.
- README, Abschnitt „Zeitprüfungen unter Fremdlast“: H38 heißt dort noch „Ausweitung von ADR 0258“; jetzt gilt ADR 0294.
- `BERICHT.md`, „Offen“: H38 unter Last und die Grenze zu ADR 0260 stehen noch als offen; beide sind mit ADR 0294 und 0295 entschieden.

**N6-3 (Hinweis, nicht getestet):** Ein Eintrag der Art `Unknown` kann in Wirklichkeit ein symbolischer Link sein, der gerade gesperrt ist.
- Fall: Er hat den kleinsten `path_key` und dasselbe Ziel wie eine Junction.
- Folge: Er belegt das Ziel, die Junction wird übergangen, und ihre Dokumente würden für die Dauer der Sperre nach Teil e entfernt.
- ADR 0259 deckt das wörtlich ab (H kennt die Art nicht). Der Fall ist sehr selten; ich nenne ihn nur zur Kenntnis.

### Zahlen

**Prüfbefehle** (`CARGO_BUILD_JOBS=6`, `CARGO_TARGET_DIR` mit Backslashes):

| Befehl | Ergebnis |
|---|---|
| `cargo fmt --all --check` | sauber |
| `cargo build --workspace --locked` | sauber |
| `clippy --workspace --all-targets --all-features -D warnings` | sauber |
| `clippy -p kb-ingest -D warnings` (ohne Feature) | sauber |
| `RUSTDOCFLAGS=-D warnings cargo doc --workspace --no-deps` | sauber |
| `cargo deny check` | `advisories ok, bans ok, licenses ok, sources ok`; 87 Warnungen zu doppelten Versionen (Stufe `warn`) |

**`cargo test --workspace`** (wegen der Plattengrenze in Teilen gelaufen):
- **Hauptlauf bis vor `kb-store`:** 752 bestanden, 1 fehlgeschlagen, 2 ignoriert.
- **Der eine Fehlschlag:** `kb-hub` `provide::the_checksum_cache_avoids_hashing_again_and_survives_a_restart` (Zeitgrenze 100 ms, gemessen 365 ms). Er lief, während der Rechner durch andere Arbeit belastet war. Einzeln danach 3/3 grün. `kb-hub` ist von H unberührt, der Fehler stammt also nicht aus diesem Diff.
- **Einzeln nachgeholt:**
  - `cargo test -p kb-store`: 73 bestanden, 0 fehlgeschlagen, 2 ignoriert.
  - `cargo test -p ragoxide-app`: 29 bestanden, 0 fehlgeschlagen.
  - `cargo test --workspace --doc`: 0 Doc-Tests.
- **Summe:** 854 bestanden und 1 zeitbedingt rot, also 855 Tests (wie beim Bau), 4 ignoriert.

**`kb-ingest`:** 123 bestanden, 1 ignoriert. Aufteilung: Einheitentests 6, `cancel` 11, `contract` 2, `executor` 4 (+1 ignoriert), `mock_parity` 1, `process` 25, `progress` 7, `scope` 16, `special` 38, `watch` 12, `watch_pieces` 1.

### Regressionen

- Durch diesen Diff ist nichts rot geworden.
- Der Fehlschlag in `kb-hub` ist eine Zeitgrenze unter Fremdlast, außerhalb von H, einzeln grün.

### Offene Fragen an den Owner

- **B6-1:** die Ausnahme nach ADR 0295 erweitern (Empfehlung) oder einen Bau-Fix beauftragen.
- **H39, 1-s-Grenze:** Darf sie unter Fremdlast über 50 % entfallen? So ist es gebaut. ADR 0258 nennt für h36 und h39 nur die 15 s; die Spec sagt „Zeitprüfungen der Tests zu H36 und H39“.
  - Empfehlung: Die 1 s hart lassen, also nicht über `TimeChecks`. Sie hielt bei 91 % Last mit unter 1 ms.
- **N6-1:** Test für das Neulesen vor dem Abgleich eines wieder verfügbaren Ordners nachziehen.
- **N6-2:** README und Bericht an ADR 0294 und 0295 angleichen.
- **Unverändert aus früheren Durchgängen:**
  - Kandidaten an `kb-core` (bindet H nicht).
  - Abweichung vom Wortlaut „keeps the scope it started with“, bis `kb-core` Fassung 13 (K66) auf `main` ist.

### Nicht geprüft

- **N6-3**, Symlink als `Unknown`: Dafür bräuchte der Test einen symbolischen Link, der exklusiv offen gehalten wird.
- **Lastregel auf Rechnern mit wenigen Kernen:** Hier fällt der Mess-Overhead von PowerShell stärker ins Gewicht. Nur dieser Rechner mit 22 logischen Kernen ist geprüft.
- **H44 echter Cloud-Platzhalter, Netz- und FAT-Laufwerke, Ruhezustand, macOS und Linux:** wie in den früheren Durchgängen.

### Aufräumen

- Mein Prüfordner ist vollständig gelöscht, einschließlich der Kopie und des Targets (13 GB).
- In Temp liegen keine `kb-ingest-test-*`.
- Am Ende sind auf C: 51,8 GB frei.
- Ich habe nichts committet und nichts gepusht.

## Siebter Durchgang (2026-12-20)

- Datum: 2026-12-20
- Bereich: Branch `paket-h-kb-ingest`, HEAD 85db0c3. Neu seit dem sechsten Durchgang: c917ff3 (Nacharbeit nach dem 6. Durchgang, ADR 0297), b52c9af (Merge von `main` mit ADR 0298) und 85db0c3 (`kb-ingest` auf macOS bau- und testbar, ADR 0298).
- Rechner: MacBook (macOS, Apple Silicon, 12 Kerne), `CARGO_BUILD_JOBS=6`. Fremdlast durch einen Bau im Worktree `j` lief parallel. Unter Windows geprüft über die CI, Lauf 50617771885 auf 85db0c3.
- Prüfweg: Prüfbefehle im Worktree. Gegenproben in einer Kopie außerhalb des Repos (`git archive HEAD`, eigenes Target), danach gelöscht. Am Worktree habe ich außer diesem Bericht nichts geändert.
- Spezifikation: `docs/abnahme-kb-ingest.md` Fassung 5 mit den Ergänzungen vom 2026-12-19 (ADR 0297). Dazu ADR 0295, 0297 und 0298.
- Gesamtergebnis: **PASS**. B6-1, N6-1 und N6-2 sind erledigt. Der Mac-Abgleich ändert unter Windows nichts am Prüfumfang: 126 Tests von `kb-ingest` bestanden in der CI. Drei Hinweise ohne Blocker (N7-1 bis N7-3).

### Punkte des Auftrags

| Nr. | Punkt | Ergebnis | Nachweis |
|---|---|---|---|
| 1 | B6-1 behoben (F2/H22, ADR 0297), Fall U1 | PASS | `process::h22_a_rejected_record_also_removes_an_old_failed_record` stellt meine Reproduktion aus dem sechsten Durchgang Schritt für Schritt nach. Dazu gehören `W\kaputt.md` mit `Failed{Parse}`, `modify`, der Hook `Upsert("kaputt.md", Queued)` mit `Err(InvalidInput)` und zwei Läufe `try_sync(Normal)`. Geprüft wird: Ergebnis `Failed{InvalidInput}`, kein Datensatz, keine Chunks, kein Inhalt, die übrigen Dateien bleiben indexiert, I1 und I2 halten. Auf macOS grün, 5 von 5 Wiederholungen grün, unter Windows in der CI grün. |
| 1 | Fall U2 (nur die Zeit geändert, ADR 0295/0297) | PASS | `h22_a_rejected_first_record_of_an_indexed_file_keeps_its_old_version` hat jetzt den Fall `only_time` (mtime +60 s, gleicher Inhalt). Der Datensatz `Indexed` bleibt unverändert, Chunks und Inhalt bleiben, das Ergebnis ist `Failed{InvalidInput}`, in beiden Läufen. Das entspricht ADR 0297, Folgen, Punkt 2. |
| 1 | Gegenprobe 41: Fix rückgängig (`rejected` entfernt nur `Queued`) | PASS | **rot:** `h22_a_rejected_record_also_removes_an_old_failed_record`, process.rs:962 (`record … is_none`). Alle übrigen `h22_*` bleiben grün. |
| 1 | Gegenprobe 42: `rejected` entfernt auch `Indexed` | PASS | **rot:** `h22_a_rejected_first_record_of_an_indexed_file_keeps_its_old_version`, process.rs:911 |
| 1 | Gegenprobe 43: Prüfung auf eigenen `path_key` in `rejected` entfernt | Hinweis | **grün**, siehe N7-1 |
| 2 | N6-1: Neulesen vor dem Abgleich eines wieder verfügbaren Ordners (ADR 0261) | PASS | Neuer Test `watch::h36_c_a_folder_available_again_is_read_in_the_new_scope`, grün und 5 von 5 Wiederholungen grün. Gegenprobe 44 entfernt `state.reload()` im Zweig `urgent` und macht ihn **rot** (watch.rs:231, „new scope“). Damit ist Gegenprobe 37b aus dem sechsten Durchgang geschlossen. |
| 2 | N6-2: README und Bericht | PASS | Der README-Abschnitt „Zeitprüfungen unter Fremdlast“ nennt ADR 0258, 0294 und 0297. Die „Fehlerzuordnung“ führt die Fälle kein Datensatz, `Queued`, `Failed`, `Indexed` und fremder Datensatz einzeln auf. Unter „Offen“ im `BERICHT.md` stehen H38 (ADR 0294), H39 (ADR 0297) und die Grenze zu ADR 0260 (ADR 0295/0297) als entschieden. Die Zuordnung H22 nennt beide neuen Fälle. |
| 3 | Diff 85db0c3: `cfg(windows)` begründet | PASS | Siehe „Mac-Abgleich“ |
| 3 | Kein Test unter Windows verloren | PASS | In c917ff3 gibt es 126 `#[test]`, in 85db0c3 127. Der Abgleich der Testnamen zeigt nur einen Zugang, `fs::tests::volume_roots_in_windows_spellings_name_no_folder` (Einheitentest geteilt), und keinen Abgang. In der CI unter Windows: 126 bestanden, 1 ignoriert (H56). Aufteilung: Einheitentests 7, `cancel` 11, `contract` 2, `executor` 4 (+1), `mock_parity` 1, `process` 26, `progress` 7, `scope` 16, `special` 38, `watch` 13, `watch_pieces` 1. |
| 3 | Importe der Windows-Tests erhalten | PASS | `cargo clippy -p kb-ingest --all-targets --all-features --target x86_64-pc-windows-msvc --locked -- -D warnings` ist sauber (nach `touch` neu geprüft). In der CI sind `clippy --workspace --all-targets --all-features -D warnings` und alle Tests unter Windows grün. |
| 3 | Cargo.lock minimal, `cargo deny` | PASS | Siehe „Mac-Abgleich“. `cargo deny check` ist lokal nicht installiert. In der CI: `advisories ok, bans ok, licenses ok, sources ok`. |
| 3 | `cargo build --workspace --locked` | PASS | sauber |
| 4 | Prüfbefehle auf macOS | PASS | Siehe „Zahlen“ |
| 5 | CI unter Windows (Lauf 50617771885) | PASS | Beide Jobs sind `success`: „fmt, clippy, test, deny“ sowie „ui lint, typecheck, test, build, e2e“. `cargo test --workspace`: 924 bestanden, 0 fehlgeschlagen, 4 ignoriert. Der bekannte Flake in `kb-hub` trat nicht auf. |

### Mac-Abgleich (85db0c3), Diff gelesen

**Produktcode:** Unverändert. Nur `kb-ingest/Cargo.toml` hat einen neuen Abschnitt `[target.'cfg(target_os = "macos")'.dependencies]` für `notify` mit dem Feature `macos_fsevent`. Unter Windows wird der Abschnitt nicht ausgewertet.

**Einheitentests:**
- `fs::volume_roots_name_no_folder`: Die Fälle `C:\` und `C:\Daten` laufen jetzt plattformneutral über `fixture_path`. `\\?\C:\`, der Volume-GUID-Pfad und `\\server\share\x` stehen im neuen Test `volume_roots_in_windows_spellings_name_no_folder` unter `cfg(windows)`. Unter Windows ist `fixture_path` die Identität (`kb-core/src/mock/fixtures.rs`, `platform_form`). Damit bleiben alle fünf Zusicherungen unter Windows erhalten.
- `survey::key_within_…`: unter Windows identisch.

**`tests/common`:**
- `Lib::p` nutzt `fixture_path`; unter Windows ist das die Identität.
- `give_back` ist unter Windows wörtlich das alte `icacls /remove:d`.
- `deny` hat unter Windows denselben Code wie bisher, unter unix `chmod 000`.
- `junction` und `attrib` sind `cfg(windows)`, weil es sie nur dort gibt.
- `symlink_dir` und `symlink_file` sind unter Windows unverändert.
- Der Import `Command` steht unter `cfg(windows)` und wird nur dort genutzt.

**Integrationstests:**
- `#![cfg(windows)]` ist bei `cancel`, `executor`, `mock_parity`, `process`, `progress`, `scope`, `special`, `watch` und `watch_pieces` entfernt.
- Die Testkörper sind unter Windows unverändert:
  - H06: dieselben sieben Schreibweisen in derselben Reihenfolge.
  - H23: weiterhin `share_mode(0)` und `failing` mit beiden Dateien.
  - H24: weiterhin die Sperre per `share_mode`.
  - H43 (1): weiterhin alle vier übergangenen Dateien mit `attrib`.
  - H48: weiterhin Attribut und Junction.
  - `working_set` (H47): weiterhin `tasklist`.

**Nur unter Windows, 38 Tests, jeder begründet:**

| Gruppe | Tests | Begründung |
|---|---|---|
| `special` | 35 | Attribute (versteckt, System, „Offline“), Junctions, `mountvol`, offen gehaltene Analysepunkte, `icacls /L` am Link und ein Ordnername ohne gültiges Unicode |
| `scope` | 2 | F6: APFS lehnt Namen ohne gültiges UTF-8 ab. F7: APFS hält NFC und NFD für einen Namen. |
| Einheitentest | 1 | `\\?\`- und UNC-Schreibweisen |

Auf macOS laufen in `special` nur `h43_1` (nur die Sperrdatei `~$`), `h45_06` (symbolische Links) und `h45_a_new_file_never_takes_over_…`. Alle Beschränkungen betreffen Windows-Eigenheiten nach ADR 0298, Folgen. Keine trifft eine Regel, die auch auf macOS prüfbar wäre.

**Cargo.lock:**
- Gegenüber 85db0c3^ sind 12 Zeilen hinzugekommen, keine geändert oder entfernt:
  - das Paket `objc2-core-services` 0.3.2;
  - im Eintrag `notify` die Abhängigkeiten `objc2-core-foundation` (lag schon im Lock) und `objc2-core-services`.
- Das ist genau das, was `notify` 9.0.0 im Feature `macos_fsevent` verlangt (geprüft im `Cargo.toml` des Crates).
- `objc2-core-services` braucht mit den Features `std`, `libc` und `FSEvents` nur `libc` und `objc2-core-foundation`, wie eingetragen.
- Die Prüfsumme `583300ad…a0b` stimmt mit dem SHA-256 der Crate-Datei aus crates.io überein.
- `--locked` geht für macOS und für `x86_64-pc-windows-msvc` durch, `cargo metadata --locked` ist sauber.
- Die Lizenz `Zlib OR Apache-2.0 OR MIT` ist in `deny.toml` erlaubt.
- Gegenüber `main` ändert der Branch außerhalb von `kb-ingest/` nur `Cargo.lock`, und dort nur durch hinzugefügte Zeilen (+96).

### Zahlen

**Prüfbefehle (macOS, `CARGO_BUILD_JOBS=6`):**

| Befehl | Ergebnis |
|---|---|
| `cargo fmt --all --check` | sauber |
| `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings` | sauber |
| `cargo clippy -p kb-ingest --all-targets --all-features --target x86_64-pc-windows-msvc --locked -- -D warnings` | sauber |
| `cargo build --workspace --locked` | sauber |
| `cargo test -p kb-ingest --locked` | 88 bestanden, 0 fehlgeschlagen, 1 ignoriert. Aufteilung: Einheitentests 6, `cancel` 11, `contract` 2, `executor` 4 (+1), `mock_parity` 1, `process` 26, `progress` 7, `scope` 14, `special` 3, `watch` 13, `watch_pieces` 1. |
| `cargo test --workspace --locked --no-fail-fast` | 864 bestanden, 0 fehlgeschlagen, 4 ignoriert (gleich der Zahl des Baus) |
| `cargo deny check` | lokal nicht installiert, siehe CI |

Die bekannten Flakes (`kb-hub` `a_cancel_ends_hashing…` und `the_checksum_cache…`, `kb-llm` `idle_models…`) traten weder lokal noch in der CI auf. Eine Einzelwiederholung war deshalb nicht nötig.

**CI, Lauf 50617771885 (Windows, 85db0c3):**

| Schritt | Ergebnis |
|---|---|
| fmt, clippy, Bindings, `cargo test --workspace` | grün: 924 bestanden, 0 fehlgeschlagen, 4 ignoriert |
| `kb-ingest` | 126 bestanden, 1 ignoriert, darunter `h22_a_rejected_record_also_removes_an_old_failed_record`, `h22_a_rejected_first_record_…`, `h36_c_…` und beide `volume_roots_…` |
| `cargo deny check` | `advisories ok, bans ok, licenses ok, sources ok` |
| UI-Job (lint, typecheck, vitest, build, e2e) | grün |

### Befunde

**N7-1 (Hinweis, Testlücke, kein Blocker):** `Work::rejected` entfernt seit c917ff3 nur einen Datensatz, dessen `path_key` zum Auftrag gehört. Kein Test deckt diese Bedingung ab; Gegenprobe 43 entfernt sie, und alle 26 Tests in `process` bleiben grün.
- **Wirkung:** Ein fremder Datensatz unter derselben Kennung fängt schon `Work::run` ab (H14, process.rs:176), bevor `upsert` versucht wird. Die Bedingung greift also nur, wenn zwischen diesem Abfangen und der Ablehnung ein anderer Lauf einen fremden Datensatz schreibt.
- **Bewertung:** Sie ist eine sinnvolle Absicherung, die das README unter „Fremder Datensatz“ nennt. Kein Kriterium verlangt dafür einen eigenen Test.
- **Empfehlung:** optional einen Test mit einem Hook nachziehen.

**N7-2 (Hinweis):** Unter macOS misst `TimeChecks` die Fremdlast nicht. Die Zeitgrenzen gelten dort deshalb immer, wie bei nicht messbarer Last nach ADR 0258. Die Zeittests (H36 a/b/c, H38, H39, H46) waren trotz der parallelen Fremdlast aus dem Worktree `j` grün. Für die Abnahme zählt weiter Windows (ADR 0002, 0298).

**N7-3 (Doku, gering):** `BERICHT.md`, „Nicht geprüft“: „Windows nach dem Abgleich mit ADR 0298 … der Testlauf unter Windows steht aus“. Mit CI-Lauf 50617771885 ist das erledigt (126 bestanden). Der Satz kann beim Zusammenführen angepasst werden.

### Regressionen

Keine. Lokal (macOS) und in der CI (Windows) ist nichts rot.

### Offene Fragen an den Owner

Keine neuen. Unverändert aus früheren Durchgängen:
- Kandidaten an `kb-core` (binden H nicht).
- Abweichung vom Wortlaut „keeps the scope it started with“, bis `kb-core` Fassung 13 (K66) auf `main` ist.

### Nicht geprüft

- **Windows-Lauf auf eigener Hardware:** Unter Windows ist nur über die CI geprüft (`windows-latest`). Weggefallen sind dadurch:
  - die Lastläufe mit gemessener Fremdlast;
  - die Gegenproben unter Windows. Die Gegenproben 41 bis 44 liefen auf macOS; die betroffenen Tests laufen dort.
- **Windows-only-Tests auf dem Mac:** Die 38 Tests unter `cfg(windows)` liefen nur in der CI, dort grün.
- **`cargo deny` lokal:** nicht installiert, in der CI grün.
- **Unverändert aus früheren Durchgängen:** N6-3 (Symlink als `Unknown`), H44 mit echtem Cloud-Platzhalter, Netz- und FAT-Laufwerke, Ruhezustand, Linux.

### Aufräumen

- Kopie und Target der Gegenproben im Scratchpad (zusammen 361 MB) sind gelöscht.
- Im Temp-Ordner liegen keine `kb-ingest-test-*`.
- Im Worktree habe ich nur diesen Bericht committet. Ich habe nichts gepusht.

## Mac-Nacharbeit B8 (2026-12-23)

Unabhängige Prüfung (ADR 0011) von Branch `mac-ingest` bei b0b8e77 (848bf8f Anpassung der Abnahme, b0b8e77 Bau), Basis `main` a78b68d mit `kb-core` Fassung 14. Ich habe nichts gebaut und nichts korrigiert. Maßstab: `docs/abnahme-kb-ingest.md` in der Fassung dieses Branches (F9/F9-mac, F13-mac, H06-mac, H42-mac, H43-mac, H44-mac, H49, H50), ADR 0298, 0300, 0313 und 0314 (vorgeschlagen), Tabelle der Folgen in `docs/abnahme-kb-core.md`, Fassung 14. Rechner: MacBook M6, macOS 27.2, APFS, rustc 1.96.0.

### Urteil

**PASS.** Kein FAIL. Ein Kriterium ist teilweise NICHT TESTBAR (echter Platzhalter bei H44-mac). Hinweise siehe unten.

### Anpassung der Abnahme (848bf8f) gegen die Tabelle der Folgen

| Vorgabe der Tabelle (Zeile H, B8) | Umsetzung in 848bf8f | Urteil |
|---|---|---|
| H43-mac verweist auf K49-mac (Fassung 14) statt NICHT TESTBAR | Verweis auf K49-mac, ADR 0313 und 0314; der Satz zu NICHT TESTBAR entfällt | PASS |
| Pakete in Test (1) | „Paket-Ordner mit Dateien darin (je Endung der Liste)“ | PASS |
| ein überwachter Ordner, der ein Paket ist, in Test (2) | (2) nennt Punkt, `UF_HIDDEN`, Paket und „unter einem Punktordner“ | PASS (weiter als verlangt) |
| H44-mac verweist auf K54-mac | Verweis auf K54-mac und ADR 0313 | PASS |
| „Lesen“ nennt Fassung 14 | K49-mac, K54-mac, ADR 0313 und 0314 ergänzt | PASS |
| H50 nennt `k49_mac_*` | `k49_mac_1` bis `k49_mac_6` aus `kb-core/tests/scope_walk.rs` | PASS |
| H49 darf Testdateien mit Punkt tragen | Satz zu `MockFiles::dot_names_hidden` ergänzt | PASS |

Die Änderung betrifft nur diese sechs Zeilen und schwächt kein Kriterium ab. Zwei Zusätze gehen über die Tabelle hinaus, schwächen aber nichts:
- H43-mac verlangt zusätzlich Gegenproben (`.apps`, Datei mit Paket-Endung) und die Abweichung vom Vertrag im README (aus ADR 0314, Folgen).
- H44-mac nennt eine Grenze: Ein noch nicht geladener Ordner holt beim Auflisten die Namen vom Server. Das ist eine Offenlegung, keine Lockerung, denn der Vertrag regelt „nur online“ nur für Dateien. Den veralteten Satz „Heute erkennt H …“ hat 848bf8f zu Recht gestrichen.

Hinweis B8-1 zum Wortlaut von H43-mac (3): Dort steht jetzt nur noch „meldet sie `Removed`“. H43 (3) verlangt außerdem, dass Datensatz, Chunks und Inhalt entfernt sind. Der Vorsatz „Tests … wie H43“ deckt das ab, und `h43_mac_3_…` prüft es (`content` ist `None`, `hits_of` ist leer). Für den Inhalt ändert sich also nichts, nur der Wortlaut ist kürzer.

### Kriterien

| Kriterium | Urteil | Beleg |
|---|---|---|
| F9 (Windows) | PASS | `report_of` bildet dieselben Fälle ab wie der alte Block in `Watches::new` (Rescan-Kennzeichen, Fehler → `Rescan`; `Access` und Meldung ohne Pfad → nichts). In der CI unter Windows sind `f9_lost_events_…` und alle Tests in `watch` grün. |
| F9-mac | PASS (Ersatzbeleg) | Im Quelltext von `notify` 9.0.0 (`src/fsevent.rs:266-275`, `:1094-1100`) erzeugt `MustScanSubDirs` (auch mit `UserDropped` oder `KernelDropped`) ein `EventKind::Other` mit `Flag::Rescan`. `report_of` macht daraus `Report::Rescan`, `note` setzt dann `rescan`. Die Testhilfe `report_rescan` speist das Ereignis über dieselbe `report_of` ein, während die Meldungen angehalten sind. `f9_lost_events_compare_every_folder_at_once` war dreimal hintereinander grün (je 2,6 s). Gegenproben M6 und M7 (unten) machen die Tests rot. Ein echtes `MustScanSubDirs` lässt sich nicht gezielt auslösen. Der Ersatzbeleg reicht, weil der Weg von `notify` bis H bis auf die Quelle des Ereignisses derselbe ist. |
| F13-mac | PASS | Am Öffnen und Hashen hat sich nichts geändert. `junction` ist nur eine Abhängigkeit unter `cfg(windows)`. `h48_a_file_being_hashed_can_be_renamed_overwritten_and_deleted` und `h48_the_ingestor_changes_no_file` laufen auf macOS grün. |
| H06-mac | PASS | `h06_…` prüft auf macOS abschließendes `/`, `/./sub/..`, `/../Ördner/.`, Großschreibung und NFD: genau ein `FolderAvailable` und 2 Ergebnisse. Lokal grün. |
| H42-mac | PASS | `h42_…` enthält zusätzlich einen Namen mit 200 Zeichen und 227 Byte. Lokal und in der CI grün. |
| H43-mac (1) | PASS | `h43_mac_1_…` prüft Punktdatei, `.git`, `.DS_Store`, `UF_HIDDEN` an Ordner und Datei, alle 16 Endungen, `PHOTOSLIBRARY`/`Key` und `~$` sowie die Gegenproben `.apps`, `.app.alt` und `app`. Eigene Probe P1 auf APFS, siehe unten. |
| H43-mac (2) | PASS | `h43_mac_2_…` mit 4 `FolderAvailable`, alle `Indexed`. Eigene Probe P2 mit einer Wurzel, die zugleich Punktordner, Paket und `UF_HIDDEN` ist. |
| H43-mac (3) | PASS | `h43_mac_3_…` prüft eine Datei und einen Ordner mit `UF_HIDDEN`: `Removed`, Inhalt und Chunks weg, Datei auf der Platte unberührt, ohne Kennzeichen wieder `Indexed`. Mit `watch`: `h43_mac_a_file_made_hidden_leaves_while_watching`. |
| H43-mac, Gegenproben und README | PASS | Ein Ordner mit `.apps` und eine Datei mit Paket-Endung werden gelesen: `fs::tests::listing_reads_…` (`Datei.app` nicht versteckt), P1 (`Ordner.keynote`, `Ordner.pagesx`, `pages`, `Ende.app.d`). Das README nennt die Liste der 16 Endungen und die Abweichung vom Vertrag (Bundle-Bit, angemeldete Typen, `Projekt.app`). |
| H43-mac, Kennzeichen am Eintrag selbst | PASS | `DirEntry::metadata` folgt unter Unix keinem Link (lstat). P5: Ein Link `Link.app` auf einen gewöhnlichen Ordner und ein Link `Ordner` auf ein Paket werden beide übergangen. `chflags -h` in der Testhilfe. Kein `unsafe` (`unsafe_code = "deny"` im Workspace). |
| H44-mac, Entscheidung und Trait-Fälle | PASS | Die SDK-Werte habe ich selbst nachgesehen, unten. `dataless_follows_only_its_flag` prüft das Kennzeichen. Die drei `h44_…` laufen auf macOS über `mark_dataless` und decken neue Datei, `Unchanged`, `Full` gleich und geändert sowie `Failed`/`Queued` ab. Gegenprobe M4 macht alle drei rot. |
| H44-mac, echter Platzhalter | NICHT TESTBAR (teilweise ersetzt) | iCloud Drive ist angemeldet, aber leer. Echte dataless-Dateien liegen auf dem Rechner nur in File-Provider-Ordnern mit Daten von msquare oder Dritten, dort habe ich H nicht laufen lassen. Im privaten Nextcloud gibt es keine dataless-Datei mit unterstütztem Format. Ersatz: An einer echten dataless-Datei (Nextcloud, File Provider) habe ich mit einem eigenen Programm nur die Metadaten gelesen, wie es `fs.rs` tut (`symlink_metadata(..).st_flags()`). Ergebnis `0x40000060`, also `SF_DATALESS` gesetzt; die Datei war danach weiter `compressed,dataless`, beim Lesen der Metadaten wurde nichts geladen. |
| H44-mac, README-Grenze | PASS | „Grenze iCloud“ zum Ordner und „Grenze des Tests“ stehen im README. |
| H49 | PASS | `h49_the_same_sequence_gives_the_same_library_as_the_mock` auf macOS grün, mit der Vorgabe von `dot_names_hidden`. |
| H50 | PASS | Das README ordnet `k49_mac_1` bis `k49_mac_4` Tests zu. Für `k49_mac_5` (Junction) und `k49_mac_6` (Vorgabe des Mocks) steht dort begründet „keines“. Das ist vertretbar: `k49_mac_5` gibt es auf macOS nicht, und `k49_mac_6` betrifft nur den Mock. Die Gegenproben 42 bis 48 stehen im README. |
| ADR 0313 | PASS | Punkt oder `UF_HIDDEN`, Pakete übergangen, `system` außerhalb Windows immer `false`, dataless wird nicht geladen. |
| ADR 0314 | PASS, Hinweis B8-2 | Liste mit 16 Endungen, Vergleich ohne Groß- und Kleinschreibung (`eq_ignore_ascii_case`), nur Ordner, kein neues Crate. Das ADR ist „vorgeschlagen“. Nach der Regel der Abnahme gilt es erst nach Bestätigung durch den Inhaber, und H43-mac baut darauf. |
| ADR 0298 | PASS | Testdaten in Windows-Form über `fixture_path`. |
| ADR 0300 | PASS | Die Mac-Fassungen gelten neben Windows, Windows ist unverändert (nächste Zeile). |
| Windows unverändert | PASS | Am Code nachvollzogen: `hidden_and_system` und `content_online` werten unter Windows dieselben Attribute aus wie vorher. `is_volume_root` liefert unter Windows dasselbe (ohne Namensbestandteil `true`, sonst `false`). `is_not_found` prüft Fehler 3 weiter unter Windows. `report_of` entspricht dem alten Block. Die H44-Tests unter Windows nutzen weiter `attrib ±O`. `clippy -p kb-ingest --all-targets --target x86_64-pc-windows-msvc -D warnings` ist sauber. CI 51353466339 (Kopf b0b8e77, Windows) ist grün, darunter `h43_1/2/3`, die drei `h44_…`, `f9_…` und `only_online_follows_the_three_attributes`. |
| Testhilfen nicht im ausgelieferten Bau | PASS | `cargo tree -e features -p ragoxide-app` zeigt `kb-ingest` nur mit `feature "default"`, ohne `test-support`. `test-support` wird nur als Dev-Abhängigkeit von `kb-ingest` selbst eingeschaltet. `DATALESS`, `mark_dataless`, `report_rescan` und `reporters` gibt es nur unter `feature = "test-support"`, ohne das Feature ist `marked_dataless` eine Funktion, die immer `false` liefert. |
| Umfang | PASS | 848bf8f ändert nur `docs/abnahme-kb-ingest.md`, b0b8e77 nur `kb-ingest/`. `Cargo.lock` ist unverändert. |

SDK-Werte selbst nachgesehen in `/Library/Developer/CommandLineTools/SDKs/MacOSX.sdk/usr/include/sys/stat.h`: `UF_HIDDEN 0x00008000` (Zeile 330) und `SF_DATALESS 0x40000000` (Zeile 359). Beide stimmen mit den Konstanten in `fs.rs` überein.

### Eigene Probe auf APFS

Für die Probe habe ich den Branch per `git archive` nach `/tmp/p8-31961` kopiert, außerhalb des Repos. In der Kopie lag eine eigene Testdatei `kb-ingest/tests/probe.rs` mit dem Testgerüst `tests/common`, dazu `TMPDIR=/tmp/p8-31961/t` und ein eigenes Target. Alle sechs Proben sind grün:
- **P1:** Pakete in gemischter Schreibweise (`Musik.MusicLibrary`, `Code.XcodeProj`, `Lib.FRAMEWORK`, `Treiber.kExT`, `Doc.Rtfd`, `Film.TVLibrary`, `Song.LogicX`, `Work.XCWorkspace`), dazu `.venv`, `.DS_Store`, `.budget.xlsx`, ein Ordner und eine Datei mit `chflags hidden` und ein Paket `Paket.Bundle` tief unter einem sichtbaren Ordner. All das bleibt draußen. Gelesen werden `Ordner.keynote`, `Ordner.pagesx`, `pages`, `Ende.app.d` und `Tabelle.numbers.md`. Die Datei `Brief.pages` bekommt kein Ergebnis, weil ihr Format nicht unterstützt wird.
- **P2:** Der überwachte Ordner `.Fotos.PhotosLibrary` ist Punktordner, Paket und `UF_HIDDEN` zugleich. Er ergibt `FolderAvailable`, seine Datei wird gelesen. Darin bleiben `Innen.app`, `.cache` und ein `UF_HIDDEN`-Ordner draußen.
- **P3:** Während `watch` wird `Bericht` in `Bericht.Pages` umbenannt und zurück, ohne `sync`. Die Dateien werden `Removed`, unter dem Paketpfad gibt es kein Ereignis, nach dem Zurückbenennen sind alle drei wieder `Indexed`.
- **P4:** Während `watch` bekommt ein Ordner `UF_HIDDEN`: Seine Dateien (auch tiefer liegende) verlassen die Bibliothek. Eine Datei, die zu einem Punktnamen umbenannt wird, ebenso. Mit `nohidden` kommen die Dateien zurück.
- **P5:** Symbolische Links mit Paket-Endung und auf Pakete werden übergangen.
- **P6:** dataless über die Testhilfe: neue Datei `Failed { Io }` mit „only available online“, nicht gehasht; nach dem Aufheben `Indexed`.

### Eigene Gegenproben (Mutationen in der Kopie, danach zurückgesetzt)

| Nr. | Bruch | Rot |
|---|---|---|
| M1 | Paket-Endung auch an Dateien (`is_dir()` entfernt) | nur `fs::tests::listing_reads_…`; durchgängig nicht beobachtbar, weil keine Paket-Endung ein unterstütztes Format ist |
| M2 | `UF_HIDDEN` nicht ausgewertet | `listing_reads_…`, `h43_mac_1_…`, `h43_mac_3_…`, P1, P2, P4 |
| M3 | Punktregel aus | `listing_reads_…`, `h43_mac_1_…`, P1, P2, P4 |
| M4 | Testhilfe für dataless nicht ausgewertet | alle drei `h44_…`, P6 |
| M5 | Endung mit Groß- und Kleinschreibung verglichen | `package_names_follow_the_list`, `listing_reads_…`, `h43_mac_1_…`, P1, P3 |
| M6 | `need_rescan()` nicht erkannt | `watch::tests::lost_reports_compare_everything_again` |
| M7 | `Report::Rescan` in `note` verworfen | `f9_lost_events_compare_every_folder_at_once` |

Hinweis B8-3 (Testlücke, gering): Den Ausdruck `dataless(metadata.st_flags())` in `content_online` prüft kein Test. Entfernt man ihn, bleiben alle Tests grün, weil die Trait-Fälle über die Testhilfe laufen und der Einheitentest nur die reine Funktion `dataless` prüft. Das Kriterium verlangt genau diese Aufteilung, daher ist es kein FAIL. Mein Stat-Beleg an einer echten dataless-Datei (oben) zeigt, dass `st_flags` das Kennzeichen über die std-Schnittstelle liefert. Eine Zeile fehlt dem Beleg damit nicht.

### Prüfläufe

| Prüfung | Ergebnis |
|---|---|
| `cargo fmt --all --check` | sauber |
| `cargo clippy --workspace --all-targets -- -D warnings` | sauber |
| `cargo clippy -p kb-ingest --all-targets --target x86_64-pc-windows-msvc -- -D warnings` | sauber |
| `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps` | sauber |
| `cargo test --workspace --locked` (`TMPDIR=/tmp/p8-31961/tw`, andere Agenten liefen parallel) | 1097 bestanden, 0 fehlgeschlagen, 4 ignoriert, ohne Wiederholung |
| `f9_lost_…` und `h43_mac_a_file_made_hidden_…` einzeln, 3× | grün |
| CI 51353466339 (b0b8e77, Windows) | beide Jobs grün (fmt, clippy, test, deny; UI) |

### Hinweise

- **B8-1:** Wortlaut von H43-mac (3) ist kürzer, inhaltlich ohne Folgen (oben).
- **B8-2:** ADR 0314 ist „vorgeschlagen“. Die Paketerkennung und damit ein Teil von H43-mac gilt erst mit der Bestätigung durch den Inhaber.
- **B8-3:** Testlücke beim Lesen von `SF_DATALESS` aus den Metadaten (oben).
- **B8-4 (Doku, gering):** README und BERICHT nennen keinen Weg zu einem echten Platzhalter. Auf diesem Rechner gibt es dataless-Dateien in File-Provider-Ordnern (Nextcloud, Google Drive). Ein Test mit einem eigenen, unkritischen Ordner eines solchen Dienstes wäre möglich, falls der Inhaber das will.

### Nicht geprüft

- **H44-mac mit H über einer echten dataless-Datei:** nicht geprüft, Gründe oben.
- **Echtes FSEvents-`MustScanSubDirs`:** lässt sich nicht gezielt auslösen.
- **Gegenproben unter Windows:** keine, Windows ist nur über die CI geprüft.
- **`cargo deny` lokal:** nicht gelaufen, in der CI grün.

### Aufräumen

- `/tmp/p8-31961` (Kopie, Target, Temp-Ordner der Tests) ist gelöscht.
- Im Worktree habe ich nur diesen Bericht committet.
