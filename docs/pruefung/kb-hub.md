# Prüfbericht kb-hub (Paket D)

## Erster Durchgang (2026-12-05)

- Datum: 2026-12-05
- Gegenstand: Worktree `paket-d-kb-hub`, Basis `main` `bb7257b`, nicht committet (3 geänderte und 21 neue Dateien)
- Spezifikation: `docs/abnahme-kb-hub.md`, Fassung 2
- **Gesamtergebnis: FAIL.** Zwei Kriterien sind verletzt, beide lassen sich in wenigen Zeilen beheben: D44 (das „übersprungen“ ist nicht sichtbar) und D50 (Hinweis auf ein Arbeitswerkzeug im Bericht). D51 ist NICHT TESTBAR, weil das Release `models-1` fehlt. Nach der Spezifikation ist das Paket damit ohnehin noch nicht abnahmefähig. Alle anderen Kriterien sind PASS. Bei D03 und D46 bleibt der Teil, der nur in der CI läuft, ungeprüft.

### Kriterien

| ID | Ergebnis | Nachweis |
|---|---|---|
| D01 | PASS | `git status` und `git diff --stat main` zeigen nur `kb-hub/` und `Cargo.lock`. Im Lock kommen 33 Pakete dazu, und keine bestehende Version ändert sich. Dazu kommen Verweise mit Versionsangabe (`core-foundation`, `untrusted`, `jni`, `synstructure`) und eine nicht berichtete Umstellung: Bei `cssparser-macros 0.7.1` steht jetzt `syn 3.0.10` statt `syn 2.0.119`. Die Anforderung `>=2,<4` erlaubt das. Ein Gegenversuch (Lock von `main` neu aufgelöst) ergibt dieselbe Umstellung. Sie folgt also aus den neuen Abhängigkeiten, fehlt aber in der Liste in BERICHT.md:156-158 (Kleinigkeit). |
| D02 | PASS | `kb-hub/Cargo.toml`: Aus dem Workspace kommt nur `kb-core`, `mock` steht nur unter `[dev-dependencies]`. |
| D03 | PASS, Teil `cargo deny` NICHT TESTBAR | Alle direkten Abhängigkeiten sind mit `=` gepinnt (Workspace-Abhängigkeiten wie im Projekt üblich). Die Lizenzen aller neuen Pakete aus dem Registry-Cache (u. a. aws-lc-sys: ISC, Apache-2.0, MIT, BSD-3-Clause, MIT-0; webpki-root-certs: CDLA-Permissive-2.0) stehen alle in `allow`. `reqwest =0.13.5` mit `rustls` und `system-proxy`. Der Bericht nennt TLS-Anbieter, Krypto-Bibliothek und den Bedarf beim Bau. `cargo deny` ist lokal nicht installiert. |
| D04 | PASS mit Anmerkung | Die Wortsuche trifft nur `net.rs:72-73`: den Trait `reqwest::dns::Resolve` mit seiner Methode `resolve`. Den Namen gibt reqwest vor, auch die Alternative `ClientBuilder::resolve*` enthält das Wort. Das ist kein Host und keine Adresse. Keine 40- oder 64-stelligen Hexfolgen. Die Adresse kommt nur über `layout.rs:71` (`file.url()`) zu `net.rs:256` (`client.get(self.url)`). Die Anmerkung des Bau-Agenten ist berechtigt. |
| D05 | PASS | `concurrency.rs:559-652` (Laufzeit mit einem Thread, je 1 GB). Gegenprobe des Bau-Agenten. 10/10 grün unter Last. |
| D06 | PASS | Kein `unsafe` im Paket, kein `Runtime`/`block_on` in `src` (Suche). Workspace-Lint `unsafe_code = "deny"`. |
| D07 | PASS | `construct.rs:25-49`. Eigene Gegenprüfung: CIM `TotalPhysicalMemory` 33896677376, `NUMBER_OF_PROCESSORS` 22, der Test vergleicht auf Gleichheit, Dauer ≤ 100 ms. 10/10 unter Last. |
| D08 | PASS | `construct.rs:51-130`: fünf Schreibweisen, `Get-PSDrive` mit ±100 MB, Elternordner, nichts angelegt, relativ gibt `InvalidInput`. |
| D09 | PASS | `construct.rs:92-116` (`Config`, auch für die ids `..`, `a/b`, `CON` und mit Leerraum). `lib.rs:130` nutzt nur `models_for`. `provide.rs:225-300`. |
| D10 | PASS | `provide.rs:23-78` |
| D11 | PASS (Randfall unter Vorschläge) | `provide.rs:80-150`, `concurrency.rs:42-119` (50 MB gedrosselt, ≤ 20 je Sekunde, steigend, bei Stillstand kein Ereignis). Gegenprobe G19 (`MIN_GAP` 0) ergibt 22 Ereignisse je Sekunde: rot. |
| D12 | PASS | `provide.rs:152-223` |
| D13 | PASS | `provide.rs:225-273` |
| D14 | PASS | `provide.rs:302-350` (auch ohne Server) |
| D15 | PASS | `provide.rs:352-410`. Gegenprobe G13 (ohne Löschen): rot. |
| D16 | PASS | `provide.rs:412-446`. Dazu `:488-527` mit dem echten `models.toml`: Der Test endet an der ersten Parser-Datei mit 0 Verbindungen. Der Zweig „übersprungen“ (`:502`) ist heute nicht aktiv, hätte aber dieselbe Schwäche wie D44. |
| D17 | PASS | `provide.rs:448-483` |
| D18 | PASS | `provide.rs:652-749` (1,1 GB, 0 Bytes gelesen, < 100 ms, auch in neuer Instanz). Gegenproben G06 und G23: rot. |
| D19 | PASS | `offline.rs:54-114`. Eigener Probetest in einer Kopie: Auch Ordner (Zeit, Schreibschutz) bleiben gleich, keine Anfrage. |
| D20 | PASS | `offline.rs:116-144`, README:92 (ADR 0076/0184). |
| D21 | PASS | `offline.rs:146-182`, `jobs.rs:372-378` |
| D22 | PASS | `offline.rs:218-274` |
| D23 | PASS | `download.rs:66-142` |
| D24 | PASS mit Anmerkung | `download.rs:144-291`. Nach `StorageFull` überträgt der Server die Datei einmal plus 1 Byte (`SIZE + 1`). Das ist nicht vermeidbar: Bytes, die schon empfangen sind, aber nicht geschrieben werden können, muss der Client neu holen. Bei echter voller Platte sind es bis zu ein Puffer (1 MiB). Die Anmerkung ist berechtigt. |
| D25 | PASS | `download.rs:293-328` |
| D26 | PASS | `download.rs:330-364`. Gegenprobe G05: rot. |
| D27 | PASS | `download.rs:366-413`. Gegenprobe G01 (Teil-Datei = Zielpfad): rot. |
| D28 | PASS | `download.rs:415-626` (alle Fälle mit Zählung). Gegenproben G14 (403 fortgesetzt) und G21 (nur eine Fortsetzung): rot. |
| D29 | PASS | `provide.rs:569-601`. Gegenprobe G16: rot. |
| D30 | PASS | `provide.rs:603-650`, `layout.rs:97-118`. `validate` verbietet `..`. Gegenprobe G17: rot. |
| D31 | PASS mit Anmerkung | Zu viele Bytes nach `Content-Range` ergeben `Network`, die Teil-Datei ist genau so groß wie angekündigt (`net.rs:381-411`). Ein endloser Strom ergibt `StorageFull`. Bei `Content-Length` liest hyper unter HTTP/1.1 genau so viele Bytes, der Überschuss ist für den Client nicht sichtbar. Das Ergebnis ist dann `Ok` mit richtiger Datei, nicht `Network`. Die Anmerkung ist berechtigt. Gegenprobe G15: rot. |
| D32 | PASS | `concurrency.rs:121-310` |
| D33 | PASS | `concurrency.rs:312-495`. Gegenproben G08 (keine geteilten Aufträge) und G09b (Abbruch stoppt alle): rot. |
| D34 | PASS | `process.rs:191-250` |
| D35 | PASS | `process.rs:252-329`. Gegenprobe G18 (`share_mode(7)`): rot. |
| D36 | PASS | `concurrency.rs:497-557`. Gegenprobe G11 (ohne `shutdown.cancel()` in `Drop`, `lib.rs:156-160`) bleibt grün. Das Verhalten hält trotzdem, weil ein Auftrag ohne wartenden Aufruf endet und der Hub nicht freigegeben werden kann, solange `provide` läuft. Das Abbrechen in `Drop` ist also wirkungslos. |
| D37 | PASS | `provide.rs:529-567` |
| D38 | PASS | `mock_compare.rs:180-269` |
| D39 | PASS (echte Firmennetze nicht geprüft) | `download.rs:716-781`, `process.rs:366-399`. Im Quelltext von reqwest prüft `client.rs:759-771` über `rustls_platform_verifier` (Testnaht: `new_with_extra_roots`). hyper-util 0.1.21 liest `ProxyEnable`, `ProxyServer` und `ProxyOverride` (`matcher.rs:704-718`). Gegenprobe G04 (`tls_danger_accept_invalid_certs(true)`): rot. |
| D40 | PASS | `download.rs:785-882`. Gegenprobe G22 (Pause nicht abbrechbar): rot. |
| D41 | PASS (Abtastung) | Siehe „Sicherheit“: 431 Abtastungen, 9 Testprogramme, als Gegenstelle nur `127.0.0.1` und `0.0.0.0`. |
| D42 | PASS | `memory.rs` (Grenze 100 MB), 10/10 unter Last. Den Wert selbst habe ich nicht ausgelesen. |
| D43 | PASS | `process.rs:331-364`. Der Temp-Ordner ist vor und nach meinen Läufen gleich (ohne die abgebrochenen Läufe, siehe Aufräumen). Meldungen siehe Sicherheit. |
| D44 | **FAIL** | Mit beiden Variablen (`--nocapture`) bestanden: HTTP 302 zu `us.aws.cdn.hf.co`, Abbruch bei 5.423.104 Byte, Fortsetzen, Prüfsumme richtig, 17.098.273 Byte in 2,57 s (6,7 MB/s). Im gemeinsamen Ordner `missing` Fast/Balanced/Thorough beim ersten Lauf 2,9/3,9/6,3 s, mit Zwischenspeicher 0,4/0,5/1,1 ms, 16,8 GB gehasht. Der gemeinsame Ordner ist danach gleich (24 Einträge: Namen, Größen, Änderungszeiten und Zahl der Verknüpfungen, vorher und nachher sowie am Ende verglichen). **Reproduktion des Fehlers:** `cargo test -p kb-hub` ohne Variablen. Erwartet: drei sichtbare Zeilen „übersprungen“ mit dem Namen der Variable (F-D11, so wie `kb-parse` mit `writeln!(std::io::stderr(), …)`). Tatsächlich: `the_shared_model_folder… ok`, `the_base_equipment… ok`, `the_reranker_tokenizer… ok`, ohne Hinweis. `real.rs:30-38` nutzt `eprintln!`, und das verschluckt der Testlauf. Die Aussage in BERICHT.md:98 stimmt nur mit `--nocapture`. |
| D45 | PASS (nicht nachgemessen) | Messwerte und Rechner in BERICHT.md:108-121, Programm `measure-hub` vorhanden (baut unter clippy `--all-targets`). |
| D46 | PASS, Teil CI NICHT TESTBAR | Siehe Prüfbefehle. |
| D47 | PASS | Alle neun Kernregeln aus D47 habe ich selbst gegengeprobt, alle rot (Tabelle unten). |
| D48 | PASS | Das README deckt alle geforderten Punkte ab, auch die Grenze aus D31 und die offenen Quellen. |
| D49 | PASS (Kleinigkeiten) | Alle Abschnitte vorhanden. Es fehlen die `syn`-Umstellung im Lock (D01), und „skipped“ ist nicht sichtbar (D44). |
| D50 | **FAIL** | Englisch, dokumentiert (`missing_docs`, `cargo doc -D warnings` grün), UTF-8 ohne BOM, LF (alle 24 Dateien geprüft), keine Benutzerpfade. **Reproduktion:** `kb-hub/BERICHT.md:110` und `:137` nennen namentlich einen Hintergrunddienst eines KI-Werkzeugs als Fremdlast. Erwartet: kein Hinweis auf Arbeitswerkzeuge oder KI-Assistenten. Dazu nennt `:208` einen „Sitzungs-Arbeitsordner“. Vorschlag: „Fremdlast: 28 Python-Hintergrundprozesse je auf einem vollen Kern“. Die Testordner werden auch nach einem Panic entfernt (in 100 meiner Läufe mit Fehlschlägen blieb keiner liegen). |
| D51 | NICHT TESTBAR | Das Release `models-1` fehlt, die Variable habe ich nicht gesetzt. Der Test (`real.rs:238-335`) lädt in den festen Ordner, wie vom Projektmanager festgelegt. |

### Diff und Umfang

- Alle 24 Dateien Zeile für Zeile gelesen. Umfang: nur `kb-hub/` und `Cargo.lock` (D01). Keine Änderung an `kb-core`, `deny.toml`, `models.toml`, `.github`.
- Beispiel `measure-hub` über `[[example]]` mit Begründung. `cargo test --workspace --no-run` zeigt 0 Zeilen „collision“.
- Keine Benutzer-, Temp- oder Sitzungspfade im Code. Die Werkzeughinweise stehen nur im Bericht (D50).
- Unaufgeforderte Extras: keine. `TestProxy::System` und `checksum_bytes_read` sind als Testmittel benannt und dienen D39 bzw. D18.
- Zur Wahl von `aws-lc-rs` statt `sha2`: Ich halte sie für vertretbar. `aws-lc-rs` ist durch die TLS-Wahl nach ADR 0166 ohnehin im Baum, die Lizenz ist erlaubt und steht im Bericht. `[profile.dev]` darf das Paket nicht ändern, und `sha2` braucht im Entwicklungsprofil für die vorgeschriebenen 1–2-GB-Tests Minuten. Nachteil: Im Workspace gibt es damit zwei SHA-256-Implementierungen.

### Sicherheit

- **TLS:** Die Prüfung läuft über den Windows-Speicher (`rustls-platform-verifier`). Kein `danger_*` in `src` (Suche). Die Testnaht fügt nur Stammzertifikate hinzu (`net.rs:44-62`). G04 zeigt, dass der Test eine abgeschaltete Prüfung erkennt.
- **Nur HTTPS:** `https_only(true)`, Redirect-Policy mit höchstens 10 Weiterleitungen und ohne `http://` (`net.rs:29-43`).
- **Prüfsumme vor dem Verschieben:** `jobs.rs:371-378` und `:410-424` vor `move_into_place` (`:428-441`), `finish` mit `sync_data`. G02: rot.
- **Nie unter dem Zielnamen:** Teil-Datei in `partial files/<id>/<path>` (`layout.rs:73`). G01: rot.
- **Keine Telemetrie:** Die einzige Anfrage ist `client.get(self.url)` mit der URL aus `models.toml`.
- **D41:** Abtastung mit `Get-NetTCPConnection` und `Get-NetUDPEndpoint` alle ~200 ms während 2×5 vollständiger Läufe. 431 Abtastungen mit Testprozessen, 9 Testprogramme gesehen. Gegenstellen nur `127.0.0.1` (Established, SynSent, CloseWait, FinWait2) und `0.0.0.0` (Listen, Bound). Grenze: Sehr kurze Verbindungen können zwischen zwei Abtastungen fallen.
- **Geheimnisse:** Ein eigener Probetest leitet auf eine CDN-Adresse mit `X-Amz-Signature=…&token=…` um, bei Abbruch, 403, 500, 404, `http://` und Lesepause. Keine Meldung enthält die Zieladresse oder die Schlüssel (`without_url`, `net.rs:151`). Das Paket liest keine Umgebungsvariable.

### Gegenproben

Alle in einer Kopie außerhalb des Worktrees. Nach jeder Probe wurde der Stand zurückgesetzt und per `sha256sum -c` über `kb-hub/src` geprüft, jedes Mal OK. Der Worktree ist am Ende byte-gleich (24 Dateien, `sha256sum -c`), und `git status` ist unverändert.

| # | Mutation | Test | Ergebnis |
|---|---|---|---|
| G01 | Teil-Datei = Zielpfad | `a_partial_download_never_lies…` | rot |
| G02 | Prüfsumme immer passend | `wrong_bytes_are_checksum_mismatch…` | rot |
| G03 | kein `Range` | `a_cancelled_download_resumes_with_range…` | rot |
| G04 | Zertifikatsprüfung aus | `a_server_with_an_untrusted_certificate…` | rot |
| G05 | kein Löschen nach Mismatch | `wrong_bytes…` | rot |
| G06 | Zwischenspeicher ohne Größe/Zeit | `the_checksum_cache_avoids…` | rot |
| G07 | erstes Ereignis 0 | `a_cancelled_download_resumes…` | rot |
| G08 | kein gemeinsames Laden | `overlapping_calls_share…` | rot |
| G09b | Abbruch stoppt alle Aufträge | `overlapping_calls_share…` | rot |
| G10 | Reihenfolge umgekehrt | `events_come_file_by_file…` | rot |
| G11 | `Drop` ohne Abbruch | `dropping_the_hub…` | **grün** (siehe D36) |
| G13 | beschädigte Datei nicht gelöscht | `a_damaged_file_without_a_source…` | rot |
| G14 | 403 wird fortgesetzt | `http_403…` | rot |
| G15 | keine Grenze bei `Content-Range` | `more_bytes_than_the_content_range…` | rot |
| G16 | keine Vorabprüfung des Platzes | `too_little_free_space…` | rot |
| G17 | keine Pfadlängenprüfung | `a_path_longer_than_259…` | rot |
| G18 | Teil-Datei geteilt geöffnet | `a_file_fetched_by_another_process…` | rot |
| G19 | `MIN_GAP` 0 | `progress_comes_every_second…` | rot |
| G21 | nur eine Fortsetzung | `http_500…` | rot |
| G22 | Pause nicht abbrechbar | `resumes_wait_their_pauses…` | rot |
| G23 | Zwischenspeicher nie gespeichert | `the_checksum_cache…` | rot |

### Prüfbefehle

Alle mit `CARGO_BUILD_JOBS=6`. Fremdlast während aller Läufe: CPU-Last 98–100 % durch rund 23 Python-Hintergrundprozesse. Parallel lief der Prüfer von Paket C mit Messschleifen.

| Befehl | Ergebnis |
|---|---|
| `cargo fmt --all --check` | Exit 0, ohne Ausgabe |
| `cargo clippy --workspace --all-targets --all-features -- -D warnings` | Exit 0, keine Warnung (7 s, Artefakte aktuell) |
| `RUSTDOCFLAGS=-D warnings cargo doc -p kb-hub --no-deps` | Exit 0 |
| `cargo test -p kb-hub` ohne Variablen | 74 bestanden, 0 fehlgeschlagen, 0 ignoriert (65 s). Kein „skipped“ sichtbar (D44). |
| `cargo test -p kb-hub` mit `RAGOXIDE_TEST_NETWORK=1` und `RAGOXIDE_TEST_APP_MODELS_DIR` | 74 bestanden, 0 fehlgeschlagen (71 s), `real.rs` 3/3 (Werte bei D44) |
| `cargo test --workspace --no-fail-fast` | Exit 0: 75 Testprogramme, 567 bestanden, 0 fehlgeschlagen, 3 ignoriert (nicht in `kb-hub`), 544 s |
| `cargo test --workspace --no-run 2>&1 \| grep -i collision` | leer |

**Regressionen:** Kein Test im Workspace ist rot. Es gab keine Vorab-Fehler. Die Zahlen stimmen mit dem Bericht überein (567/0/3).

### Zeitabhängige Tests

- **Last:** Alle 10 Testprogramme liefen 5-mal in zwei parallelen Strömen, also 100 Programmläufe. Die mittlere CPU-Last lag bei 98,8 %, dazu Plattenlast aus beiden Strömen (je bis zu 6 GB im Speichertest).
- **Ergebnisse je Programm:** concurrency 10/10, download 10/10, memory 10/10, mock_compare 10/10, real 10/10, kb_hub 10/10, construct 9/10, provide 9/10, process 7/10, offline 5/10.
- **Ursache der Fehlschläge:** Fast alle Fehlschläge sind genaue Zählungen der Anfragen, die 2 statt 1 ergeben: `offline.rs:141` und `:180`, `provide.rs:374`, `process.rs:360`. Diese Tests laufen mit `quick()`, also mit 2 s Lesepause (`support/mod.rs:1039-1049`). Unter Plattenstau greift eine automatische Fortsetzung, das Ergebnis ist trotzdem richtig. Der Fehlschlag in `construct.rs:73` (Abweichung 500 MB beim freien Platz) entsteht durch den zweiten Strom, der gleichzeitig GB-Dateien schreibt.
- **Allein:** offline, provide und process liefen je 8-mal ohne zweiten Strom: 24/24 grün.
- **CI:** Dort laufen die Programme nacheinander. Das Risiko schätze ich als gering, aber nicht null. Am ehesten kippen die Zählungen mit `quick()`, wenn eine 400-MB-Kopie (`offline.rs`) oder ein Virenscanner die Platte länger als 2 s blockiert. Die Schwellen bei 1 s und 100 ms (Abbruch, Zwischenspeicher, `hardware`) blieben in allen 100 Läufen grün.

### Blocker, Vorschläge, Kleinigkeiten

**Blocker**
1. D44/F-D11: Das „übersprungen“ sichtbar ausgeben, zum Beispiel mit `writeln!(std::io::stderr(), …)` wie `kb-parse`. Das gilt für `real.rs:34` und für `provide.rs:502`.
2. D50: Den Werkzeugnamen und den Sitzungsordner aus BERICHT.md:110, :137 und :208 entfernen.
3. D51: Das Release `models-1` fehlt (extern, Inhaber und Projektmanager).

**Vorschläge**
1. Tests mit genauer Zählung der Anfragen (`offline.rs:141` und `:180`, `provide.rs:374`, `process.rs:360`) mit längerer Lesepause laufen lassen, zum Beispiel `patient()` oder ein eigenes `quick()` mit 10 s.
2. Randfall F-D13: Antwortet der Server auf `Range` mit 200 und tritt danach ein zweiter Aufruf bei, meldet dieser zuerst den alten Teil und dann weniger, ohne einmal 0 zu melden. Ursache: `start` wird nur beim Wechsel der Art gesetzt (`jobs.rs:274-276`), `begin` meldet `now.start` (`jobs.rs:214-222`). Reproduktion als Probetest:
   - 30 MB, erste Anfrage hält bei 2 MiB an, Abbruch.
   - Neuer Aufruf, der Server ignoriert `Range` und drosselt auf 4 MiB/s.
   - Bei rund 1 MB auf der Platte tritt ein zweiter Aufruf bei. Er meldet `[2097152, 983040, 2162688, …]`.
3. Das Abbrechen in `Drop` (`lib.rs:156-160`) ist wirkungslos (G11). Entweder entfernen oder einen Fall testen, in dem es wirkt.
4. `real.rs`: Im Netz-Test zusätzlich prüfen, dass `done_bytes` nicht auf 0 fällt. So belegt der Test, dass Hugging Face `Range` wirklich mit 206 bedient.

**Kleinigkeiten**
1. Die `syn`-Umstellung bei `cssparser-macros` im Bericht nennen (D01, D49).
2. Die Anmerkungen zu D04, D24 und D31 sind berechtigt. Bei D31 ist der Teil zu `Content-Length` und bei D24 der Teil „genau einmal nach `StorageFull`“ so nicht erfüllbar (siehe Offene Fragen).

### Was nicht geprüft wurde

- D51 (Release fehlt).
- `cargo deny check` (lokal nicht installiert) und die CI auf `windows-latest`.
- Proxy aus der Windows-Registry, PAC-Dateien, TLS mit Firmen-Stammzertifikat und echte volle Platte: nur über Quelltext und Testmittel geprüft.
- D45: Die Messwerte habe ich nicht im Release-Bau nachgemessen. Den Wert aus D42 habe ich nicht ausgelesen, nur die Grenze im Test.
- D47: Nicht jeder einzelne Satz des Rustdoc ist einem Test zugeordnet, nur die Kernregeln und die Kriterien.

### Offene Fragen

1. D31: Gilt „mehr als `Content-Length` ergibt `Network`“ als erfüllt, wenn HTTP/1.1 den Überschuss gar nicht zustellt?
2. D24: Gilt „genau einmal“ nach `StorageFull` als erfüllt, wenn nur die nicht schreibbaren Bytes doppelt übertragen werden?
3. D04: Gilt der Treffer `resolve` (Trait-Name von reqwest) als Fehlalarm der Suche?
4. F-D13: Fordert „(dann einmal 0)“ zwingend den Wert 0 auch für einen Aufruf, der erst nach dem Neubeginn beitritt?

## Zweiter Durchgang (2026-12-05)

- Gegenstand: Worktree `paket-d-kb-hub`, Basis `main` `bb7257b`, nicht committet (3 geänderte und 20 neue Dateien unter `kb-hub/`, dazu `Cargo.lock`)
- Spezifikation: `docs/abnahme-kb-hub.md`, Fassung 2
- **Gesamtergebnis: FAIL.** Alle Befunde des ersten Durchgangs sind behoben: D44 und D50 sind jetzt PASS, F-D13 beim Beitritt nach einem Neubeginn ist behoben, das Abbrechen in `Drop` ist ehrlich entfernt, und D36 hält weiter. Neu ist ein Befund aus den Lastläufen: Unter voller CPU-Last meldet eine kopierte Datei manchmal nur `[Verifying, Ready]`, also ohne `Copying` (D11, F-D13). Der Fehler lässt sich wiederholt hervorrufen, die Ursache ist durch eine Gegenprobe belegt. Er stammt nicht aus der Nacharbeit: Die Funktion `follow` in `jobs.rs` ist seit dem Stand vor dem ersten Durchgang unverändert. D51 bleibt NICHT TESTBAR.

### Befunde des ersten Durchgangs

| Befund | Ergebnis | Nachweis |
|---|---|---|
| Blocker D44: „übersprungen“ ohne `--nocapture` unsichtbar | **behoben** | `cargo test -p kb-hub` ohne Variablen zeigt `skipped: RAGOXIDE_TEST_RELEASE_DOWNLOAD is not set`, `… APP_MODELS_DIR …`, `… NETWORK …`. `tests/support::notice` schreibt mit `writeln!(std::io::stderr(), …)`, genutzt in `real.rs:34` und für D16 in `provide.rs:502`. Gegenprobe M3 (`eprintln!`): Die Zeilen fehlen wieder. |
| Blocker D50: Werkzeugname und Sitzungsordner in BERICHT.md | **behoben** | Suche in allen 23 Dateien des Pakets nach Namen von KI-Werkzeugen, „Agent“, „Assistent“, Benutzer-, Temp-, Sitzungs- und Cloud-Pfaden, Laufwerkspfaden: kein Treffer. Als Fremdlast steht jetzt „28 Python-Hintergrundprozesse“ da, zum Ablageort nur „Hilfsdateien liegen außerhalb des Repos“. `%TEMP%\ragoxide-d51-models` (README:130, BERICHT:123 und :218) ist der Ordner, den D51 verlangt, und kein lokaler Pfad. UTF-8 ohne BOM und LF in allen 23 Dateien, byteweise geprüft. |
| Vorschlag F-D13: Beitritt nach Neubeginn meldet nicht zuerst 0 | **behoben** | `jobs.rs:282-286` setzt `start` bei einem Neubeginn auf 0. Dazu kommt der neue Test `download.rs:884-984`. Eigene Gegenprobe siehe unten (P1, M1). |
| Vorschlag: genau zählende Tests mit zu kurzer Lesepause | **umgesetzt, wirksam** | `quick()` hat jetzt 10 s Lesepause (`support/mod.rs:1041-1051`). Unter Last 0 Fehlschläge an `offline.rs:141/180`, `provide.rs:374` und `process.rs:360` in 30 Läufen; im ersten Durchgang waren es 9 von 30. Die Testsuite wird nicht langsamer: 67 s, im ersten Durchgang 65 s, `download` 8,6 s. Kein Test wartet auf die 10 s. Der Test der Lesepause (`download.rs:518-544`) setzt seine eigenen 500 ms und bleibt wirksam (4 Anfragen, `Network`). Die Tests mit angehaltenem Server nutzen `patient()`. |
| Vorschlag G11: wirkungsloses Abbrechen in `Drop` | **entfernt, D36 hält** | `Drop` und das Feld `shutdown` sind entfernt. Aufträge und `missing` nutzen eigene Tokens mit Drop-Guard (`jobs.rs:82`, `:100`, `lib.rs:293`). Gegenprobe M2 (Drop-Guard ohne Abbruch): `dropping_the_hub…` wird rot. Die Rustdoc von `LocalModelHub` (`lib.rs:42-46`) und README:11 beschreiben das tatsächliche Verhalten: Ein Auftrag endet, sobald niemand mehr wartet, und jeder Aufruf leiht den Hub aus. Das ist ehrlich. |
| Vorschlag: real.rs ohne Prüfung auf Fortsetzen mit 206 | **umgesetzt** | `real.rs:156-163`: `done_bytes` ist nie kleiner als der Teil und steigt. Mit Netz bestanden. Nicht gegengeprobt (das ginge nur mit verändertem Server). |
| Kleinigkeit: syn-Umstellung im Bericht | **behoben** | BERICHT.md:175 |
| Offene Fragen D04, D24, D31, F-D13 | unverändert offen für den Inhaber | Die Frage zu F-D13 ist durch die Behebung erledigt. |

### Berührte Kriterien

| ID | Ergebnis | Nachweis |
|---|---|---|
| D11 | **FAIL (neu)** | Siehe Blocker 1. Unter CPU-Last fehlt bei einer kopierten Datei das `Copying` zwischen `Verifying` und `Ready`. |
| D19 | PASS mit Einschränkung | Kopie, Quelle unverändert, keine Anfrage: in allen Läufen erfüllt. Der Test `offline.rs:54-114` scheitert unter Last aber an `:82` („9 statt 10“ Copying-Ereignisse). Die Ursache ist dieselbe wie bei D11. |
| D22, D24 | PASS (alle Läufe grün) | Aus dem Code folgt: Dieselbe Wettlaufsituation kann bei einer kleinen Restdatei auch das erste `Copying`/`Downloading` mit dem Teil verschlucken. Nicht reproduziert. |
| D32, D33, D36 | PASS | `concurrency` 8/8 grün. M2 macht 4 Tests rot: D36 `dropping_the_hub…:546`, D33 `when_the_last_waiting_call…:476`, D32 `a_dropped_future…:291` und `a_cancel_ends…:221`. |
| D44 | PASS | Mit `RAGOXIDE_TEST_NETWORK=1` und `RAGOXIDE_TEST_APP_MODELS_DIR`: HTTP 302 zu `us.aws.cdn.hf.co`, Abbruch und Fortsetzen bei 5.365.385 Byte, 17.098.273 Byte in 2,46 s (7,0 MB/s), Prüfsumme richtig. Gemeinsamer Ordner: `missing` Fast/Balanced/Thorough 2,93/3,47/5,24 s, mit Zwischenspeicher 0,46/0,90/0,90 ms, 16.799.835.753 Byte gehasht, keine Namensauflösung. Der Ordner ist vorher und nachher gleich (24 Einträge: Name, Größe, Änderungszeit, Zahl der Verknüpfungen). Ohne Variablen sind die drei Zeilen „skipped“ sichtbar. |
| D46 | PASS, Teil CI NICHT TESTBAR | Siehe Prüfbefehle. Workspace-Tests nicht gelaufen (vereinbart). |
| D47 | PASS | Die neue Regel (Beitritt nach Neubeginn) hat einen Test und eine Gegenprobe (BERICHT:94, von mir bestätigt mit M1). |
| D48 | PASS | README:11 (Freigeben), :39 (Ereignisse, „dann einmal 0“), :126 („skipped“) |
| D49 | PASS (Kleinigkeit) | Nacharbeit, Läufe und syn-Umstellung stehen drin. BERICHT:30 nennt noch „73 Tests … plus ein Modultest“, tatsächlich sind es 74 plus 1. |
| D50 | PASS | Siehe Befundtabelle |
| D51 | NICHT TESTBAR | Das Release `models-1` fehlt, die Variable habe ich nicht gesetzt. |

### Gegenproben

Alle in einer eigenen, neu angelegten Kopie mit eigenem Zielordner. Nach jeder Mutation habe ich zurückgesetzt und per `sha256sum -c` gegen den Stand des Worktrees geprüft, jedes Mal OK.

| # | Änderung | Test | Ergebnis |
|---|---|---|---|
| P1 | Eigener Probetest zu F-D13, ohne Mutation: 8 MiB, Teil 2 MiB. Der Server ignoriert `Range`, liefert den Kopf erst nach 1,5 s und drosselt auf 2 MiB/s. B tritt vor dem Neubeginn bei, C danach (≥ 1 MiB auf der Platte). | eigener Test | grün. A und B: `[2097152, 0, 589824, 1114112, …]` mit genau einem Abfall, und zwar auf 0. C: `[0, 1114112, 1622016, …]`, steigend. |
| M1 | `t.start = 0` bei Neubeginn entfernt (`jobs.rs:285`) | `a_call_joining_after_the_file_started_over…` und P1 | beide **rot**. Der Bau-Test meldet `[2097152, 524288, 1114112, …]`, P1 bei C `[2097152, 1114112, …]`. |
| M2 | Drop-Guard ohne Abbruch (`jobs.rs:100`: `let _guard = token;`) | `concurrency` | **rot**, 4 von 8 (D32, D33, D36) |
| M3 | `notice` über `eprintln!` | `real` ohne Variablen | Die Zeilen „skipped“ fehlen. Das belegt, dass die Umstellung auf `writeln!` nötig ist. |
| P2 | Eigener Probetest: 40 Runden `provide` mit Offline-Paket in jeweils leeren Ordner, für jede Datei wird ein `Copying` verlangt | eigener Test | Ohne Last grün (1 Lauf). Unter 100 % CPU-Last **rot in 3 von 4 Läufen**, z. B. `embed-test/tokenizer.json copied without Copying: [Verifying, Ready]`, `ocr-det-test/det.onnx …`, `embed-test/onnx/model.onnx …`. |
| M4 | Ursachenprobe zu P2: Im Zweig `result = &mut job` von `follow` vor der Rückkehr den letzten Zustand an `reporter.consider` geben | P2 unter gleicher Last | grün in 3 von 3 Läufen. Der Vergleichslauf ohne die Änderung direkt danach: rot in 2 von 3. |

### Prüfbefehle

Alle mit `CARGO_BUILD_JOBS=6`.

| Befehl | Ergebnis |
|---|---|
| `cargo fmt --all --check` | Exit 0, ohne Ausgabe |
| `cargo clippy --workspace --all-targets --all-features -- -D warnings` | Exit 0, 0 Warnungen (4 s, Artefakte aktuell) |
| `RUSTDOCFLAGS=-D warnings cargo doc -p kb-hub --no-deps` | Exit 0 im Worktree. Zusätzlich frisch gebaut in der Kopie: Exit 0, 19 s. |
| `cargo test -p kb-hub` ohne Variablen | Exit 0: 75 bestanden, 0 fehlgeschlagen, 0 ignoriert (Modultest 1, concurrency 8, construct 5, download 32, memory 1, mock_compare 1, offline 4, process 5, provide 15, real 3), 67 s, drei Zeilen „skipped“ sichtbar |
| `cargo test -p kb-hub` mit `RAGOXIDE_TEST_NETWORK=1` und `RAGOXIDE_TEST_APP_MODELS_DIR` | Exit 0: 75 bestanden, 0 fehlgeschlagen, 68 s. Messwerte bei D44, gemeinsamer Ordner unverändert. |
| Last, Runde 1: offline, provide, process je 5-mal, zweiter Strom mit concurrency, memory und download in Schleife, CPU im Mittel etwa 32 % | offline 5/5, provide 5/5, process 5/5. Zweiter Strom 5/5 grün. |
| Last, Runde 2: wie Runde 1, dazu 20 CPU-Lastprozesse, CPU 100 % in allen Abtastungen | offline **3/5** (2-mal `offline.rs:82`: 9 statt 10, Ursache siehe Blocker 1), provide 5/5, process 5/5. Zweiter Strom 6/6 grün. |
| Summe unter Last | offline 8/10, provide 10/10, process 10/10. Kein Fehlschlag mehr bei den genauen Zählungen. |

Regressionen durch die Nacharbeit: keine. Der Fehlschlag bei `offline.rs:82` liegt in Code, den die Nacharbeit nicht berührt hat (siehe Gesamtergebnis). Den Diff seit dem ersten Durchgang habe ich ganz gelesen: `jobs.rs`, `lib.rs`, die geänderten Stellen in `support/mod.rs`, `real.rs`, `provide.rs` und `download.rs` (neuer Test), README und BERICHT. Die übrigen Quelldateien (`cache`, `errors`, `files`, `layout`, `net`, `options`, `system`) sind laut Prüfsumme unverändert. Unaufgeforderte Extras: keine.

### Blocker, Vorschläge, Kleinigkeiten

**Blocker**
1. **D11 / F-D13 (neu, schon vor der Nacharbeit vorhanden):** `jobs::follow` (`jobs.rs:141-159`) wartet mit `biased` zuerst auf das Ende des Auftrags und erst danach auf Fortschritt. Ist eine kleine Datei fertig kopiert oder geladen, bevor der Aufruf wieder an der Reihe ist, sind beide Zweige bereit. Gewählt wird das Ende des Auftrags, und das erste `Copying`/`Downloading` geht verloren.
   - Reproduktion: Probetest P2 (40 Runden `provide(Supported, Fast, Some(paket))` mit `standard_models()` in jeweils leeren Ordner) unter 100 % CPU-Last.
   - Erwartet: für jede Datei `Verifying`, `Copying{…}`, `Ready`.
   - Tatsächlich, z. B.: `embed-test/tokenizer.json: [Verifying, Ready]`. Ebenso `offline.rs:82` in 2 von 5 Läufen unter Last.
   - Behebungsweg laut M4: vor der Rückkehr den zuletzt veröffentlichten Zustand noch melden (dann 0 von 3 Läufen rot).
2. **D51:** Das Release `models-1` fehlt (extern).

**Vorschläge**
1. Nach der Behebung von Blocker 1 einen Test ergänzen, der das fehlende Ereignis gezielt erzwingt (Auftrag endet vor dem ersten Abfragen des Fortschritts) und nicht auf Last angewiesen ist.

**Kleinigkeiten**
1. BERICHT.md:30 nennt noch „73 Tests in 9 Testdateien“, tatsächlich sind es 74 plus der Modultest.
2. Nur aus dem Code, nicht reproduziert: Ist bei einer Kopie die Teil-Datei länger als die Quelle, beginnt `copy_from` von vorn und meldet `report(0)` ohne Neubeginn-Kennzeichen (`files.rs:368-371`). Der Startwert bleibt dann beim alten Teil. Ein Aufruf, der danach beitritt, meldet zuerst den alten Teil und dann weniger. Der Fall ist selten: Er tritt nur bei einer Quelle mit falscher Größe auf.

### Was nicht geprüft wurde

- D51 (Release fehlt, Variable nicht gesetzt).
- `cargo test --workspace` (folgt in der Integrationsprobe), `cargo deny check` (lokal nicht installiert), CI auf `windows-latest`.
- Die neue 206-Prüfung in `real.rs` ist nur im echten Lauf grün, ohne Gegenprobe.
- D22 und D24 unter Last nicht gezielt nachgestellt (siehe Tabelle, gleiche Ursache wie Blocker 1 möglich).
- Messwerte (D45) nicht nachgemessen, Netzabtastung (D41) nicht wiederholt.

## Dritter Durchgang (2026-12-05)

- Gegenstand: Worktree `paket-d-kb-hub`, Basis `main` `bb7257b`, nicht committet. Seit dem zweiten Durchgang haben sich 9 Dateien geändert, laut Prüfsumme: `src/jobs.rs`, `src/lib.rs`, `src/files.rs`, `src/options.rs`, `tests/offline.rs`, `tests/real.rs`, `tests/support/mod.rs`, `README.md`, `BERICHT.md`.
- Spezifikation: `docs/abnahme-kb-hub.md`, Fassung 2
- **Gesamtergebnis: PASS für alle prüfbaren Kriterien. D51 bleibt NICHT TESTBAR, das Paket ist damit nach der Spezifikation noch nicht abnahmefähig.** Blocker 1 (D11, F-D13) ist behoben und Kleinigkeit 2 (Neubeginn einer Kopie) auch. Der neue Test erkennt den Fehler ohne Last zuverlässig. Ich habe keine Regression gefunden.

### Befunde des zweiten Durchgangs

| Befund | Ergebnis | Nachweis |
|---|---|---|
| Blocker 1: D11, F-D13. Unter Last fehlte bei kleinen Dateien `Copying`/`Downloading` | **behoben** | `jobs.rs:155-160`: Endet der Auftrag, geht der zuletzt veröffentlichte Zustand noch an `reporter.consider`, bevor `follow` zurückkehrt. Den Anfangszustand liefert jetzt `mark_changed` (`:146`). Mein Probetest P2 (Kopie) und neu P3 (Download), je 40 Runden: unter 100 % CPU **5 von 5 Läufen grün**, ohne Last 1 von 1 grün. Im zweiten Durchgang war P2 unter Last in 3 von 4 Läufen rot. P2 und P3 verlangen zusätzlich, dass das erste Transfer-Ereignis `done_bytes` 0 nennt. |
| Kleinigkeit 2: Neubeginn einer Kopie bei zu langer Teil-Datei | **behoben** | `files.rs:369-371`: `report(0, true)`. Der `Publisher` setzt damit `restarts` hoch und `start` auf 0. Neuer Test `offline.rs:374-…`. Gegenprobe M7: rot. |
| Kleinigkeit 1: veraltete Testzahl in BERICHT.md | **behoben** | BERICHT:12 und :43 nennen 76 + 1 = 77, gemessen sind 77. |
| Vorschlag 1: deterministischer Test ohne Last | **umgesetzt, wirksam** | `offline.rs:303-372` mit `follow_delay` 200 ms: Kopie und Download, frisch und fortgesetzt (Teil 200.000 Byte, D22/D24). Gegenprobe M5: ohne Last **rot in 6 von 6 Läufen**. |

### Testmittel `follow_delay`

| Prüfpunkt | Ergebnis |
|---|---|
| Kein Einfluss im Normalbetrieb | `LocalModelHub::new` ruft `with_test_options(…, TestOptions::default())` auf (`lib.rs:78-79`), dort ist `follow_delay` `None`. Mit `None` überspringt `follow` die Wartezeit (`jobs.rs:147-149`). `mark_changed` und ein Lesen danach entsprechen dem früheren `borrow_and_update` mit `consider`. Das Messprogramm nutzt `..TestOptions::default()`. Außerhalb von `kb-hub` baut niemand `TestOptions` (Suche im Workspace). |
| Dokumentiert und als Testmittel abgegrenzt | Der Rustdoc des Felds (`options.rs:108-112`) steht unter dem Typ „Test tool: options for `with_test_options`“. Dazu kommen der Rustdoc von `follow` (`jobs.rs:125-130`) und README:120 („Das Testmittel `TestOptions::follow_delay` …; Die App nutzt nichts davon“). |
| Nicht im öffentlichen Verhalten | Ja: nur ein öffentliches Feld des Testmittel-Typs, kein Einfluss auf `ModelHub`. |

### Berührte Kriterien

| ID | Ergebnis | Nachweis |
|---|---|---|
| D11 | **PASS** | P2/P3 unter Last 5/5 grün. `offline` unter Last 5/5 grün (im zweiten Durchgang 3/5). `provide.rs::events_come_file_by_file…` grün. |
| D11, Grenze 20 Ereignisse je Sekunde | PASS | Der neue Zweig am Auftragsende nutzt `consider`: Ein Fortschritt innerhalb von 50 ms setzt nur `pending` und sendet nichts. Ohne Lücke senden nur `begin` und ein Neubeginn, je einmal. `concurrency.rs::progress_comes_every_second_at_most_twenty_times…` grün in 2 Läufen ohne Last und 2 Läufen im zweiten Strom unter Last. |
| D19 | PASS | `offline.rs:54-114` unter Last 5/5 grün (im zweiten Durchgang an `:82` rot) |
| D22, D24 | PASS | Der neue Test prüft das erste Ereignis mit dem Teil auch bei einem Auftrag, der fertig ist, bevor der Aufruf hinsieht, für Kopie und Download. `download` 5/5 unter Last, `offline.rs::a_cancelled_copy_resumes…` grün. |
| D32, D33, D36 | PASS | `concurrency` 8/8 in allen Läufen |
| D44 | PASS | Ohne Variablen sind die drei Zeilen „skipped“ sichtbar. Mit beiden Variablen: HTTP 302 zu `us.aws.cdn.hf.co`, Fortsetzen bei 5.028.020 Byte, 17.098.273 Byte in 9,55 s (1,8 MB/s; diesmal langsameres Netz). `missing` 3,02/4,04/5,76 s, mit Zwischenspeicher 0,44/0,80/2,52 ms. 16.799.835.753 Byte gehasht. Gemeinsamer Ordner vorher und nachher gleich (24 Einträge: Name, Größe, Änderungszeit, Zahl der Verknüpfungen). |
| D46 | PASS, Teil CI NICHT TESTBAR | Siehe Prüfbefehle |
| D47 | PASS | Beide neuen Regeln haben je einen Test und eine Gegenprobe (BERICHT:10-11, von mir bestätigt mit M5 und M7). |
| D48, D49 | PASS | README:120 und BERICHT:5-16 beschreiben die Nacharbeit zutreffend, auch die Grenze, dass ein Fortschritt innerhalb von 50 ms nicht nachgeholt wird. |
| D50 | PASS | Suche in allen 23 Dateien nach Namen von KI-Werkzeugen, „Agent“, „Assistent“, Benutzer-, Temp-, Sitzungs- und Cloud-Pfaden sowie Laufwerkspfaden: kein Treffer (nur `http://`-Adressen in Tests und Doku). UTF-8 ohne BOM und LF in allen 23 Dateien, byteweise geprüft. Neue öffentliche Elemente sind dokumentiert, `cargo doc` frisch gebaut ohne Warnung. |
| D51 | NICHT TESTBAR | Das Release `models-1` fehlt, die Variable habe ich nicht gesetzt. |

### Gegenproben

In einer neuen, eigenen Kopie mit eigenem Zielordner. Nach jeder Mutation zurückgesetzt und per `sha256sum -c` über `kb-hub/src` bestätigt, danach neu gebaut.

| # | Änderung | Test | Ergebnis |
|---|---|---|---|
| M5 | Im Zweig `result = &mut job` von `follow` die zwei neuen Zeilen entfernt (`jobs.rs:158-159`) | `a_fetch_that_ends_before_its_caller_looks…`, ohne Last | **rot 6/6**: `layout-test/layout.onnx (true): [Verifying, Ready]` |
| M7 | `copy_from` meldet den Neubeginn ohne Kennzeichen: `report(0, false)` | `a_part_longer_than_the_package_file…` | **rot 3/3**: Der Beitretende meldet `[210763776, 60817408, …]` |
| P2 | Eigener Probetest: 40 Runden Kopie aus dem Paket, erstes Ereignis muss `Copying{0}` sein | unveränderter Code, 100 % CPU | grün 5/5 |
| P3 | Eigener Probetest: 40 Runden Download, erstes Ereignis muss `Downloading{0}` sein | unveränderter Code, 100 % CPU | grün 5/5 |
| Kontrolle | unveränderter Code, `offline` ohne Last | 3 Läufe | 6/6 grün je Lauf |

### Prüfbefehle

Alle mit `CARGO_BUILD_JOBS=6`.

| Befehl | Ergebnis |
|---|---|
| `cargo fmt --all --check` | Exit 0, ohne Ausgabe |
| `cargo clippy --workspace --all-targets --all-features -- -D warnings` | Exit 0, 0 Warnungen (3 s, Artefakte aktuell) |
| `RUSTDOCFLAGS=-D warnings cargo doc -p kb-hub --no-deps` | Exit 0, neu dokumentiert, 0 Warnungen |
| `cargo test -p kb-hub` ohne Variablen | Exit 0: **77 bestanden**, 0 fehlgeschlagen, 0 ignoriert (Modultest 1, concurrency 8, construct 5, download 32, memory 1, mock_compare 1, offline 6, process 5, provide 15, real 3), 62 s |
| `cargo test -p kb-hub` mit `RAGOXIDE_TEST_NETWORK=1` und `RAGOXIDE_TEST_APP_MODELS_DIR` | Exit 0: 77 bestanden, 0 fehlgeschlagen, 76 s. Werte bei D44. |
| Last: offline, provide, download je 5-mal; zweiter Strom concurrency, memory, process in Schleife; dazu 20 CPU-Lastprozesse, CPU 100 % in allen 13 Abtastungen | offline **5/5** (je 6 bestanden), provide **5/5** (je 15), download **5/5** (je 32). Zweiter Strom 5/5 grün. |

Regressionen: keine. Den Diff seit dem zweiten Durchgang habe ich ganz gelesen: `jobs.rs`, `lib.rs`, `files.rs`, `options.rs`, `support/mod.rs` (nur `follow_delay: None`), `real.rs` (nur `follow_delay: None`), die zwei neuen Tests in `offline.rs` und die Abschnitte in README und BERICHT. Unaufgeforderte Extras: keine, `follow_delay` dient dem Test zu Vorschlag 1.

### Blocker, Vorschläge, Kleinigkeiten

**Blocker**
1. D51: Das Release `models-1` fehlt (extern, Inhaber und Projektmanager).

**Vorschläge**: keine.

**Kleinigkeiten**
1. Die Wartezeit aus `follow_delay` (`jobs.rs:147-149`) lässt sich nicht abbrechen. Ein Abbruch in dieser Zeit wirkt erst danach. Das betrifft nur das Testmittel, nicht die App.
2. `offline.rs::a_part_longer…` verlangt, dass der erste Aufruf zuerst den alten Teil (210.763.776) meldet. F-D13 ließe auch einen Beginn bei 0 zu, wenn der Aufruf erst nach dem Neubeginn hinsieht. Unter Last war der Test 5/5 grün, im Normalbetrieb 4/4 grün. Ein Risiko für Fehlalarme sehe ich nur theoretisch.
3. Offen für den Inhaber bleiben unverändert die Anmerkungen zu D04, D24 und D31.

### Was nicht geprüft wurde

- D51 (Release fehlt, Variable nicht gesetzt).
- `cargo test --workspace` (folgt in der Integrationsprobe), `cargo deny check` (lokal nicht installiert), CI auf `windows-latest`.
- `construct`, `memory`, `mock_compare` und `real` liefen unter Last nicht eigens, nur in den Normalläufen (grün). `process` lief unter Last nur im zweiten Strom (5/5 grün).
- Messwerte (D45) nicht nachgemessen, Netzabtastung (D41) nicht wiederholt.

---

## Vierter Durchgang (2026-12-05)

- Gegenstand: Worktree `paket-d-kb-hub`, Basis `main` `bb7257b`, nicht committet
- Spezifikation: `docs/abnahme-kb-hub.md`, Fassung 2
- **Gesamtergebnis: PASS für alle prüfbaren Kriterien. D51 bleibt NICHT TESTBAR, das Paket ist damit nach der Spezifikation noch nicht abnahmefähig.** Der wackelnde Test ist jetzt stabil und prüft F-D13 und D25 strenger als vorher. Die Gegenprobe macht ihn rot.

### Prüfpunkte

| Prüfpunkt | Ergebnis | Nachweis |
|---|---|---|
| Diff seit dem dritten Durchgang | nur die zwei genannten Dateien | Prüfsummen gegen den Stand des dritten Durchgangs: nur `kb-hub/tests/download.rs` und `kb-hub/BERICHT.md` weichen ab, die übrigen 23 Dateien sind gleich. `git status` unverändert. |
| Test prüft die Regel weiter | PASS | `download.rs:293-351`: Der Server hält bei 1.500.000 Byte an, bis der Aufruf diesen Stand gemeldet hat. Dann sendet er ein Byte und bricht ab. Die Fortsetzung mit `bytes=1500001-` beantwortet er mit 200. Geprüft wird jetzt „genau ein Abfall, und zwar auf 0“, dazu richtige Prüfsumme und `Range` der zweiten Anfrage. |
| Gegenprobe M8 (in eigener Kopie): Meldung des Neubeginns `self.progress.report(0, total, true)` in `net.rs:314` entfernt | **rot 3/3** | `[0, 1351680, 1500000, 1500001]` und `[0, 1245184, 1500000, 1500001]`: kein Abfall (`left: 0, right: 1`). Danach zurückgesetzt, `sha256sum -c` über `kb-hub/src` OK. |
| Test allein, ohne Last | **20/20 grün** | Der Bericht zur Integrationsprobe nannte vorher allein 6 von 10 rot. |
| `download` unter 100 % CPU-Last (20 Lastprozesse) | **5/5 grün** (je 32 bestanden), dazu der Test einzeln 10/10 grün unter Last | |
| `cargo test -p kb-hub` ohne Variablen | Exit 0: **77 bestanden**, 0 fehlgeschlagen, 0 ignoriert, 65 s, drei Zeilen „skipped“ sichtbar | |
| Zusätzlich: `cargo fmt --all --check`, `cargo clippy -p kb-hub --all-targets --all-features -- -D warnings` | beide Exit 0, keine Warnung | |
| BERICHT.md und download.rs ohne Pfade und Werkzeugnamen | PASS | Suche nach Namen von KI-Werkzeugen, „Agent“, Benutzer-, Temp-, Sitzungs- und Laufwerkspfaden: kein Treffer (nur `http://`-Testadressen). Beide Dateien UTF-8 ohne BOM mit LF. |

### Berührte Kriterien

| ID | Ergebnis |
|---|---|
| D25 | PASS: Ergebnis richtig, Neubeginn ohne doppelte Bytes, `done_bytes` fällt genau einmal auf 0 |
| D11 / F-D13 („dann einmal 0“) | PASS (Gegenprobe M8 rot) |
| D46 (lokaler Teil), D47, D49, D50 | PASS |
| D51 | NICHT TESTBAR (Release `models-1` fehlt) |

### Blocker, Vorschläge, Kleinigkeiten

**Blocker:** nur D51, extern (Release `models-1`).

**Kleinigkeiten**
1. In BERICHT.md:7 bricht der Satz am Ende ab („Läufe: … `cargo test -p kb-hub`“). Das Ergebnis des Laufs fehlt.

### Was nicht geprüft wurde

- D51, `cargo test --workspace`, `cargo deny check`, CI. Der Test mit Netz und gemeinsamem Ordner lief diesmal nicht, weil weder Code noch Testmittel dafür geändert wurden.

---
