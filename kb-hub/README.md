# kb-hub

Modellverwaltung (Paket D, implementiert `kb_core::ModelHub`): erkennt die Hardware, nennt Modellordner und freien Platz und stellt die Modelle einer Hardware- und Antwortstufe bereit, vorgefunden, aus einem Offline-Paket kopiert oder heruntergeladen, fortsetzbar und unter ihrem Zielnamen nur mit passender SHA-256. Spezifikation: `docs/abnahme-kb-hub.md`.

## Konstruktion (F-D1)

`LocalModelHub::new(manifest, models_dir)` nimmt das `ModelManifest` und den Modellordner. Der Konstruktor ruft `ModelManifest::validate` auf (Fehler: `Error::Config`), nimmt den Ordner in jeder absoluten Form (mit `/`, Leerzeichen, abschließendem Trenner, `\\?\`, kleinem Laufwerksbuchstaben) und bringt ihn in die Form von `canonical_path`; ein relativer Ordner ist `Error::InvalidInput`. Er legt nichts an. Das Paket liest selbst keine Umgebungsvariable und kennt keinen eingebauten Pfad, keinen Host, keinen Modell- oder Dateinamen und keine Prüfsumme; jede Adresse kommt unverändert aus `ModelFile::url`, jede Prüfsumme und Größe aus `models.toml`.

Alle Methoden mit Ein- und Ausgabe laufen in einer Tokio-Laufzeit des Aufrufers: Dateiarbeit (Hashen, Kopieren, Schreiben, freier Platz während `provide`) geht auf deren Thread-Pool für blockierende Arbeit, Downloads über `reqwest`. Das Paket startet keine eigene Laufzeit. `hardware()` und `storage()` sind synchron wie im Vertrag und brauchen wenige Millisekunden.

Eine Übertragung endet innerhalb einer Sekunde, sobald kein Aufruf mehr auf sie wartet. Jeder Aufruf leiht den Hub aus; wird der Hub freigegeben, wartet also kein Aufruf mehr, und nach dieser Sekunde schreibt nichts mehr in den Modellordner. Ein eigenes Abbrechen beim Freigeben gibt es deshalb nicht.

## Hardware (F-D2)

`total_ram_bytes` ist der vom Betriebssystem gemeldete physische Speicher (`ullTotalPhys` von `GlobalMemoryStatusEx`, derselbe Wert wie `TotalPhysicalMemory` von `Win32_ComputerSystem`), nicht der eingebaute. `logical_cpus` ist die Zahl der logischen Prozessoren des Systems (`dwNumberOfProcessors`, wie `NUMBER_OF_PROCESSORS`), nicht durch die Affinität des Prozesses begrenzt. Beides über `sysinfo`. Auf macOS ist `total_ram_bytes` `hw.memsize` (gemeinsamer Speicher von CPU und GPU) und `logical_cpus` `hw.logicalcpu`, eine Erkennung der GPU gibt es nicht (F-D2-mac). Die Stufe bildet allein `HardwareTier::from_total_ram`; das Paket hat keine eigene Schwelle und keine Einstellung, die sie hochsetzt. `provide` und `missing` arbeiten für beide Stufen auf jeder Hardware.

## Freier Platz (F-D3)

`storage()` liefert den Modellordner in der Form von `canonical_path` und als `free_bytes` den Platz, den der aufrufende Benutzer auf dem Laufwerk schreiben darf (mit Kontingent: `lpFreeBytesAvailableToCaller` von `GetDiskFreeSpaceExW`, über `fs4`; unter unix `f_bavail` von `statvfs`). Gibt es den Ordner noch nicht, gilt der nächste vorhandene übergeordnete Ordner. `storage()` legt nichts an.

Vor dem ersten Kopieren oder Laden summiert `provide` die bekannten Restgrößen (`size_bytes` minus vorhandener Teil) der Dateien mit Prüfsumme, die unter ihrem Zielnamen fehlen; übersteigt das den freien Platz, endet es mit `StorageFull`, ohne etwas zu schreiben (F-D8). Die Meldung nennt benötigten und freien Platz.

## Arbeitsordner und Teil-Dateien (F-D4)

Teil-Dateien und der Zwischenspeicher der Prüfsummen liegen im Modellordner im Arbeitsordner `partial files`. Der Name enthält ein Leerzeichen und kann deshalb keine `id` sein. Eine Teil-Datei liegt dort unter `<id>/<path>`, ihre erwartete Prüfsumme daneben in `<path> sha256`. Fertige Dateien liegen unter `<Modellordner>/<id>/<path>`. Eine Datei wird erst nach passender Prüfsumme in einem Schritt dorthin verschoben (gleiches Laufwerk, `MoveFileEx`); unter dem Zielnamen liegt also nie eine unvollständige Datei. Vor dem Verschieben wird die Teil-Datei auf die Platte geschrieben (`FlushFileBuffers`). Ein Freigabefehler beim Verschieben oder Löschen (Virenscanner, laufendes `llama-server`) wird bis zu 2 s wiederholt, dann `ResourceBusy` bei Freigabe- oder Sperrverletzung und `Io` bei verweigertem Zugriff (ADR 0280, 0287).

Nach dem Bereitstellen liegt zu den Dateien nichts mehr im Arbeitsordner; leere Unterordner werden entfernt.

## Zwischenspeicher der Prüfsummen (F-D5)

`partial files/checksums.json` hält je Datei `<id>/<path>` Größe, Änderungszeit (Nanosekunden) und die geprüfte SHA-256. Ein Eintrag gilt nur, wenn alle drei zur Datei und zur erwarteten Prüfsumme passen; gespeichert werden nur passende Ergebnisse. Fehlt die Datei oder ist sie beschädigt, wird neu gehasht, ohne Fehler. Geschrieben wird sie über eine temporäre Datei im Arbeitsordner und Umbenennen. `missing` schreibt außer diesem Zwischenspeicher nichts. Über unveränderte Dateien lesen ein zweites `missing` und `provide` keinen Dateiinhalt, auch in einer neuen Instanz.

Gehasht wird mit SHA-256 aus `aws-lc-rs` (auch beim Kopieren und Laden fortlaufend über die geschriebenen Bytes, beim Fortsetzen zuerst über den vorhandenen Teil, F-D12). `sha2` wäre gleichwertig, hasht im Entwicklungsprofil ohne Optimierung aber nur rund 17 MB/s, `aws-lc-rs` dort rund 500 MB/s; `aws-lc-rs` ist über `rustls` ohnehin im Baum.

## Reihenfolge und Ereignisse (F-D13)

`provide` stellt die Modelle aus `ModelManifest::models_for(tier, level)` nacheinander in dieser Reihenfolge bereit (Rollen nach `ModelRole::PROVIDE_ORDER`, das schnelle Antwortmodell vor dem der Stufe), Datei für Datei, und liefert je Modell ein `ResolvedModel` mit `dir = <Modellordner>/<id>`. Je Datei kommt zuerst `Verifying`, dann bei Bedarf `Copying` oder `Downloading`, zuletzt genau ein `Ready`; ein Ereignis zu einer späteren Datei kommt nie vor dem `Ready` der früheren.

Das erste `Copying` oder `Downloading` einer Datei nennt den schon vorhandenen Teil als `done_bytes`. Während einer Übertragung kommt in jeder Sekunde, in der Bytes ankommen, mindestens ein Ereignis (empfangene Bytes werden spätestens nach 250 ms geschrieben) und nie mehr als zwanzig je Sekunde. Kommen keine Bytes (angehaltener Server, Pause vor einer automatischen Fortsetzung), kommt kein Ereignis, auch keine Wiederholung ohne Fortschritt. `done_bytes` sinkt innerhalb eines Aufrufs nicht, außer wenn ein Server die Fortsetzung verweigert und von vorn sendet (dann einmal 0). `done_bytes` zählt Bytes auf der Platte. Der Rückruf wird nur aus dem Future des Aufrufs gerufen, nie unter einer Sperre, und nach der Rückkehr des Aufrufs nie mehr. Endet eine Übertragung, bevor der Aufruf ihren Fortschritt gelesen hat (kleine Datei, ausgelasteter Executor), meldet er vor `Ready` noch den letzten Stand; das erste `Copying`/`Downloading` mit dem vorhandenen Teil geht so nicht verloren. Beginnt eine Kopie von vorn, weil die Teil-Datei länger ist als die Datei der Quelle, gilt das wie beim Download als Neubeginn (einmal 0, ein danach beitretender Aufruf beginnt bei 0).

**Abweichungen vom Mock (`MockModelHub`):**

- `Verifying` kommt wie beim Mock für jede Datei, auch für eine, die noch nicht da ist; der Wortlaut von `ModelFileStatus::Verifying` nennt nur vorgefundene Dateien (Kandidat für einen Änderungsantrag, F-D18 (5)).
- Der Mock meldet eine Teil-Datei als halbe Datei und genau ein `Copying`/`Downloading` je Datei; das Paket meldet den echten Teil und laufend Fortschritt.
- Der Mock entscheidet zwischen `Copying` und `Downloading` nur danach, ob `source` gesetzt ist; das Paket kopiert, was in der Quelle liegt, und lädt den Rest.
- Der Mock berührt keine Dateien, kennt keine Prüfsummen und keine Netzfehler.
- Gleich sind die Listen der `ResolvedModel` (bis auf den Modellordner), die Listen von `missing`, die Fehlerkategorien und die Folge der `Ready` je Aufruf (Test `tests/mock_compare.rs`).

## Gleichzeitige Aufrufe

Überschneiden sich Aufrufe (Einrichtung mit `Fast`, gleichzeitig Wahl einer höheren Stufe), wird jede Datei einmal geholt: Je Datei läuft ein Ladeauftrag als eigene Task, auf den alle Aufrufe warten, die die Datei brauchen; jeder meldet seinen Fortschritt. Bricht ein Aufruf ab, endet nur er. Wartet kein Aufruf mehr, endet der Ladeauftrag innerhalb einer Sekunde, schreibt die schon empfangenen Bytes und lässt die Teil-Datei für den nächsten Aufruf. Den Weg (Kopie oder Download) bestimmt der Aufruf, der den Auftrag startet. Ein fallen gelassenes Future wirkt wie ein Abbruch.

## Zwei Prozesse (F-D16)

Während ein Prozess eine Datei holt, hält er die Teil-Datei exklusiv geöffnet (Freigabemodus 0). Ein zweiter Prozess, der dieselbe Datei holen will, wartet bis zu 2 s und endet dann mit `Error::ResourceBusy` („the file is being fetched by another process“, ADR 0280), ohne die Teil-Datei zu verändern. Die Sperre endet mit dem Prozess, auch nach einem harten Abbruch.

Unter macOS (und anderen unix-Systemen) sperrt das Paket die Teil-Datei nach dem Öffnen mit `std::fs::File::try_lock` (`flock`, exklusiv, ohne Warten; F-D16-mac). Die Sperre gilt je geöffneter Datei, also auch gegen einen zweiten Aufruf im selben Prozess, und endet mit dem Prozess, auch nach `kill -9`. Eine gehaltene Sperre ergibt wie unter Windows nach bis zu 2 s `ResourceBusy`. Ein Dateisystem ohne `flock` (manche Netzlaufwerke) ergibt beim Öffnen der Teil-Datei `Io`.

## Fehlerkategorien (F-D7)

| Fall | Kategorie | automatisch fortgesetzt |
|---|---|---|
| abgelehnte Verbindung, Fehler der Namensauflösung, Abbruch der Übertragung, Zeitüberschreitung (Verbindungsaufbau, Lesepause) | `Network` | ja |
| HTTP 5xx, 429 | `Network` | ja |
| übrige HTTP 4xx (auch 401, 403, 407), Weiterleitung auf `http://`, mehr als 10 Weiterleitungen, TLS-Fehler (auch nicht vertrauenswürdiges Zertifikat), Fehler des Proxys | `Network` | nein |
| mehr Bytes, als `Content-Range` angekündigt hat | `Network` | nein |
| HTTP 404, 410 (die Quelle hat die Datei nicht, `models.toml` ist falsch) | `Model`, Teil-Datei gelöscht | nein |
| Datei ohne `sha256`, fehlende Datei ohne vollständige Quelle, Pfad zu lang | `Model` | – |
| volle Platte (Windows-Fehler 112 und 39, unter unix `ENOSPC` und `EDQUOT`; die Windows-Nummern zählen dort nicht) | `StorageFull` | nein |
| Datei von einem anderen Programm oder Prozess gehalten (Freigabe- oder Sperrverletzung, Windows-Fehler 32 und 33), auch die Teil-Datei eines anderen Prozesses (ADR 0280, 0287); unter unix die Sperre der Teil-Datei (`WouldBlock`) | `ResourceBusy` | nein |
| andere Schreib- und Lesefehler, verweigerter Zugriff (Windows-Fehler 5), beschädigte Datei nicht löschbar ohne Freigabefehler | `Io` | nein |
| falsche Prüfsumme nach Download oder Kopie | `ChecksumMismatch`, Teil-Datei gelöscht | nein |
| Stufe, die die Hardware-Stufe nicht anbietet | `InvalidInput` | – |

Meldungen nennen `id`, Datei, Host und, wo es einen gibt, den HTTP-Status. Sie enthalten keine Adresse nach einer Weiterleitung (signierte CDN-Adressen tragen Schlüssel) und keine Dateiinhalte. TLS- und Proxy-Fehler erkennt das Paket am Typ `rustls::Error` in der Fehlerkette bzw. am Text „tunnel error“ von `hyper-util`.

## Zeiten (F-D9) und verkürzbare Zeiten für Tests (F-D1)

Verbindungsaufbau höchstens 30 s, eine Lesepause ohne Daten höchstens 60 s, keine Obergrenze für die ganze Übertragung (`Timings::STANDARD`). Danach setzt `provide` nach ADR 0168 bis zu dreimal selbst fort, nach 2, 8 und 30 s, also bis zu vier Anfragen je Datei, und endet dann mit `Network`; die Teil-Datei bleibt. Während einer Pause kommt kein Ereignis, ein Abbruch wirkt auch in der Pause sofort.

Kürzere Zeiten gibt es nur über das Testmittel `LocalModelHub::with_test_options` mit `TestOptions::timings`; die App nutzt `LocalModelHub::new`. `LocalModelHub::timings()` zeigt die verwendeten Werte.

## Pfadlänge (F-D6)

Der ganze Zielpfad und der ganze Pfad der Teil-Datei haben höchstens 259 Zeichen (UTF-16-Einheiten), weil Modell-Laufzeiten, `llama-server` und der Parser die Dateien über Win32-Pfade öffnen. Darüber endet `provide` vor jedem Schreiben und Laden mit `Error::Model`, der die Datei nennt. Der Pfad der Teil-Datei ist der längere (`partial files` kommt dazu). Pfade werden nur mit `Path::join` aus den Teilen von `models.toml` gebildet und liegen nachweislich unter dem Modellordner.

## Beschädigte Datei im Modellordner (F-D14) und in der Quelle (ADR 0167)

Passt eine Datei unter dem Zielnamen nicht zu ihrer Prüfsumme, wird sie gelöscht, bevor neu geholt wird; scheitert das Löschen, endet `provide` mit `Io`, der die Datei nennt. Hat sie keine vollständige Quelle und liegt nicht in `source`, endet `provide` mit `Model`, und unter dem Zielnamen liegt nichts.

Eine Datei in `source` mit falscher Prüfsumme ergibt `ChecksumMismatch`; die Meldung nennt `id`, Datei und den Pfad in der Quelle („in the offline package“). Die Teil-Datei ist gelöscht, unter dem Zielnamen liegt nichts, und die Datei wird nicht geladen, auch nicht automatisch. Ein späterer Aufruf ohne `source` lädt sie vom Netz, einer mit derselben Quelle endet wieder so.

## Offline-Paket

Mit `source` (jede absolute Form) wird eine dort unter `<source>/<id>/<path>` liegende Datei kopiert (`Copying`), dabei gehasht und erst nach passender Prüfsumme bereitgestellt. Die Quelle wird nur lesend geöffnet und bleibt unverändert (Inhalt, Änderungszeit, Attribute); eine schreibgeschützte Quelle funktioniert. Fehlt eine Datei in der Quelle, wird sie geladen (`Downloading`). Nach ADR 0076 und 0184 prüft die App vorher, welche Stufen vollständig in der Quelle liegen, und ruft `provide` mit `source` nur für diese; das Paket selbst kennt keinen Modus „nur kopieren“.

## Fortsetzen

Nach einem Abbruch, nach `Network`, `StorageFull` und Ein-/Ausgabefehlern bleibt die Teil-Datei. Ein späterer Aufruf setzt sie fort, gleich ob er kopiert oder lädt: eine Kopie ab der Länge des Teils, ein Download mit `Range: bytes=<Länge>-` an die ursprüngliche Adresse (die Weiterleitung wird neu befolgt, `Range` geht mit). Nur `206` mit passendem `Content-Range` ist eine Fortsetzung; antwortet der Server mit `200` und dem ganzen Inhalt, beginnt die Teil-Datei von vorn, ohne doppelte Bytes. Antwortet er mit `416`, ist die Teil-Datei womöglich vollständig (Abbruch zwischen letztem Byte und Verschieben): Passt ihre Prüfsumme, wird sie verschoben, sonst einmal von vorn geladen. Nach `ChecksumMismatch` und `Model` ist die Teil-Datei gelöscht.

## Verwaiste Teil-Dateien (F-D15)

Vor dem Holen entfernt `provide` Teil-Dateien zu Dateien, die nicht mehr in `models.toml` stehen (gemeint: in keinem `models_for` einer Stufe), oder deren erwartete Prüfsumme (`<path> sha256` daneben) nicht mehr passt, und erwartete Prüfsummen ohne Teil-Datei. Fertige Dateien unter Zielnamen bleiben unberührt; Modelle löschen ist eine spätere Welle (ADR 0140). Teil-Dateien, die ein anderer Prozess offen hält, bleiben: unter Windows scheitert das Löschen, unter unix prüft das Paket vorher die Sperre (F-D16-mac).

## Weiterleitungen und HTTPS

Geladen wird nur von `ModelFile::url` und nur über HTTPS. Weiterleitungen werden bis zu zehnmal gefolgt, auch auf einen anderen Host (Hugging Face zum CDN, GitHub zu `objects.githubusercontent.com`); eine Weiterleitung auf `http://` ist `Network`.

## Grenze bei überzähligen Bytes (D31)

Sendet ein Server mehr Bytes, als `Content-Range` angekündigt hat, endet die Übertragung mit `Network`, und die überzähligen Bytes landen nicht in der Teil-Datei. Mehr Bytes als `Content-Length` kommen bei HTTP/1.1 gar nicht an: `hyper` liest genau `Content-Length` Bytes, der Rest gehört nicht zur Antwort (der Test belegt, dass er nicht in der Teil-Datei landet). Ohne Ankündigung zieht das Paket keine Grenze aus `size_bytes`, weil der Rustdoc von `ModelFile` die Größe als Prüfmittel ausschließt; ein endloser Strom endet dann mit `StorageFull`, und die Teil-Datei bleibt.

## Proxy und Zertifikate (ADR 0166)

Das ist die Voreinstellung von `reqwest` 0.13.5 mit den Features `rustls` und `system-proxy`, ohne eigenen Code im Paket:

- Zertifikate prüft `rustls-platform-verifier` über den Windows-Zertifikatspeicher (`CertGetCertificateChain`), so gilt auch ein eigenes Stammzertifikat eines Firmennetzes. Die Prüfung ist nie abgeschaltet, auch nicht in der Testnaht (dort kommt nur ein Test-Stammzertifikat hinzu).
- Proxy: zuerst `HTTPS_PROXY`/`https_proxy`, `ALL_PROXY`/`all_proxy` und `NO_PROXY`/`no_proxy` des Prozesses; sind sie nicht gesetzt, der in Windows fest eingetragene Proxy (`HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings`: `ProxyEnable`, `ProxyServer`, `ProxyOverride`; Code in `hyper-util`, `client::proxy::matcher`).
- PAC-Dateien, automatische Proxy-Erkennung und eine Proxy-Anmeldung über Windows gibt es nicht; solche Netze nutzen das Offline-Paket.

Auf macOS (F-D1-mac) prüft `rustls-platform-verifier` die Zertifikate über `Security.framework` mit den Stammzertifikaten und Vertrauenseinstellungen des Schlüsselbunds. Den Proxy liest `hyper-util` (`client::proxy::matcher`, `mac::with_system`) über `SCDynamicStoreCopyProxies` aus den Netzwerkeinstellungen, nur die fest eingetragenen Web-Proxys (HTTP und HTTPS, Server und Port); Umgebungsvariablen gehen vor. Die Ausnahmeliste der Netzwerkeinstellungen („Proxy-Einstellungen umgehen“), SOCKS, PAC und automatische Erkennung liest `hyper-util` auf macOS nicht; Ausnahmen gehen dort nur über `NO_PROXY`.

## Testnaht (F-D10)

`TestOptions::network` (`TestNetwork`) ist das Testmittel, mit dem Tests gegen einen lokalen HTTPS-Server im Test laufen. Der Weg im Code ist derselbe wie in der App bis auf drei Stellen: die Namensauflösung (`TestNetwork::lookup` statt des Systems; `None` simuliert einen Fehler der Namensauflösung), zusätzliche Stammzertifikate (`extra_root_certificates_pem`, zusätzlich zum Windows-Speicher) und der Proxy (`TestProxy::None`, `System` wie in der App oder eine feste Adresse). HTTPS, Weiterleitungen, `Range`, Zeitgrenzen und Zertifikatsprüfung laufen echt. Das Testmittel `TestOptions::follow_delay` lässt einen Aufruf den Fortschritt eines Ladeauftrags erst nach einer Wartezeit lesen, wie bei ausgelastetem Executor; damit prüfen Tests ohne Last, dass auch eine schon beendete Übertragung ihr erstes Ereignis meldet. Ein weiteres Testmittel, `TestOptions::write_fault` (`WriteFault`), lässt das Schreiben einer Teil-Datei ab einem Byte mit einem Fehlercode des Betriebssystems scheitern (volle Platte: Windows 112 und 39, unix `ENOSPC` und `EDQUOT`). `LocalModelHub::checksum_bytes_read` zählt die zum Prüfen gelesenen Bytes. Die App nutzt nichts davon.

Der lokale Server der Tests (`tests/support/mod.rs`) kann Weiterleitungen, `Range`, Abbrüche nach n Bytes, Pausen, Drosselung, falsche Bytes, überzählige Bytes, endlose Ströme und HTTP-Fehler und zählt die Anfragen je Datei. Er stellt ein Zertifikat einer zur Laufzeit erzeugten Test-Zertifizierungsstelle aus; die Tests laufen ohne Netz.

## Tests mit Netz und echten Dateien (F-D11)

`tests/real.rs`, nur auf Anforderung, sonst melden die Tests sichtbar „skipped“ mit dem Namen der Variable:

- `RAGOXIDE_TEST_NETWORK=1`: lädt `tokenizer.json` von `bge-reranker-v2-m3` (17.098.273 Byte) über die echte Adresse von Hugging Face mit Weiterleitung, bricht nach rund 5 MB ab, setzt fort und prüft die Prüfsumme.
- `RAGOXIDE_TEST_APP_MODELS_DIR=<Ordner>`: prüft die dort liegenden Dateien (Aufbau `<id>/<path>`) mit dem echten `models.toml` als vorbefüllten Ordner. Der Test legt in einem eigenen temporären Ordner feste Verknüpfungen (auf einem anderen Laufwerk Kopien) an und arbeitet nur darauf; vor und nach dem Test sind Liste, Größen und Änderungszeiten im gemeinsamen Ordner gleich. In diesen Ordner schreibt das Paket nie.
- `RAGOXIDE_TEST_RELEASE_DOWNLOAD=1` (D51, führt der Prüfer aus): lädt die Grundausstattung mit dem echten `models.toml` über die echten Hosts in den festen Ordner `ragoxide-d51-models` im Temp-Ordner des Systems (`%TEMP%\ragoxide-d51-models`, auf macOS unter `$TMPDIR`; der Test leert ihn vorher, nennt ihn in der Ausgabe und lässt ihn danach als Modellordner für andere Pakete, etwa C40, stehen), mit einem Abbruch mitten in einer Datei und Fortsetzen, und prüft danach, dass ein zweiter Aufruf nichts lädt. Voraussetzung ist das Release `models-1` mit Tags, Quellen und Prüfsummen in `models.toml` (ADR 0162).

Messprogramm (D45): `cargo run --release -p kb-hub --example measure-hub -- <Arbeitsordner> [<Modellordner>]`. Ohne Arbeitsordner endet es mit Code 2 und nennt den Aufruf. Der Kopf nennt Datum, Prozessor, Maschine, freien Speicher, die CPU-Last über 5 s und als Fremdlast andere Modellserver (`llama-server`, Ollama) mit ihrem residenten Speicher. Das Wachstum des Speichers ist unter Windows der private Speicher, sonst der residente (unter macOS sagt die virtuelle Größe nichts). macOS (zsh): `cargo run --release --locked -p kb-hub --example measure-hub -- ~/ragoxide-mess/hub ~/ragoxide-mess/app-models` (rund 4 GB frei im Arbeitsordner).

## Abhängigkeiten

| Crate | Version | Zweck | Lizenz |
|---|---|---|---|
| `kb-core` | Workspace | Vertrag | FSL-1.1-ALv2 (eigen) |
| `async-trait`, `futures`, `serde`, `serde_json`, `tokio-util` | Workspace | Trait, geteilte Futures, Zwischenspeicher als JSON, Abbruch | MIT OR Apache-2.0 |
| `reqwest` | =0.13.5 | HTTP-Client, Features `rustls` (TLS mit `rustls`, Krypto `aws-lc-rs`, Prüfung über `rustls-platform-verifier`) und `system-proxy` | MIT OR Apache-2.0 |
| `rustls` | =0.23.46 | nur um TLS-Fehler in der Fehlerkette am Typ zu erkennen (schon im Baum) | Apache-2.0 OR ISC OR MIT |
| `aws-lc-rs` | =1.19.0 | SHA-256 (schon im Baum über `rustls`) | ISC AND (Apache-2.0 OR ISC) |
| `sysinfo` | =0.40.4 | Speicher und logische Prozessoren | MIT |
| `fs4` | =1.1.0 | freier Platz für den Benutzer (`GetDiskFreeSpaceExW`) | MIT OR Apache-2.0 |
| `tokio` | =1.54.1 | Thread-Pool für blockierende Arbeit, Zeitgeber, Kanäle (wie `kb-store`) | MIT |

Nur für Tests: `kb-core` mit `mock`, `tempfile` =3.27.0 (MIT OR Apache-2.0), `tokio` mit Laufzeit und Netz, `tokio-rustls` =0.26.6 (MIT OR Apache-2.0, TLS des lokalen Servers), `rcgen` =0.14.10 (MIT OR Apache-2.0, Test-Zertifikate), `memory-stats` =1.2.0 (MIT OR Apache-2.0, privater Speicher für D42).

Krypto-Bibliothek ist `aws-lc-sys` 0.47.0 (ISC, Apache-2.0, MIT, BSD-3-Clause, MIT-0). Der Bau unter Windows braucht dafür einen C-Compiler (MSVC-Buildtools, wie für andere Crates des Workspace); NASM und CMake sind nicht nötig, weil `rustls` das Feature `prebuilt-nasm` setzt (vorgebaute Objektdateien).

## Bekannte Grenzen

- **Offene Quellen in `models.toml`:** Bis zum Release `models-1` haben die Parser-Modelle weder Quelle noch Prüfsumme, `onnx/model_q8_acc4.onnx` und `model_int8.onnx` keinen Tag. `provide(…, Fast, …)` mit dem echten Manifest endet deshalb an der ersten Parser-Datei mit `Error::Model` (D16, D17); `missing` nennt diese Dateien.
- `Verifying` hat keinen Fortschritt: Eine Datei von 7 GB zu hashen dauert Sekunden ohne Ereignis; danach greift der Zwischenspeicher.
- Ein verlorenes Update des Zwischenspeichers bei zwei Prozessen kostet nur ein erneutes Hashen.
- Die Proxy-Anmeldung, PAC-Dateien und TLS-Prüfung in echten Firmennetzen sind nicht getestet (siehe `BERICHT.md`).
- Die Suche nach den Wörtern aus D04 findet in `src/net.rs` den Trait `reqwest::dns::Resolve` und seine Methode `resolve`; deren Namen gibt `reqwest` vor, sie gehören zur Testnaht und bilden keine Adresse.
