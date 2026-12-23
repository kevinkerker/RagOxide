# Plan Mac-Release

Stand 2026-12-22, `main` bei `53b7004`. Grundlage: ADR 0300 (macOS zuerst bis zum Release), ADR 0301 (Antwortmodell mit Metal), ADR 0302 (ad-hoc signiertes DMG), dazu ADR 0298. Die macOS-Fassungen der Kriterien stehen in den Abnahmen unter `docs/abnahme-*.md` mit dem Zusatz `-mac`. Der Code wurde dafür nur gelesen; Zeilenangaben beziehen sich auf diesen Stand.

Paket I (`kb-rag`, Branch `paket-i-kb-rag`) und Paket O (`app/`, Branch `paket-o-app`, Stufe 1 Verdrahtung) werden parallel gebaut und sind nicht auf `main`. Der Plan setzt auf ihnen auf und ändert ihren laufenden Auftrag nicht.

## Übersicht der Kriterien

(a) = reine Windows-Eigenheit, bis zur Phase Windows „ZURÜCKGESTELLT (Windows, ADR 0300)“. (b) = Kriterium mit macOS-Fassung. Neue Kriterien nur für macOS stehen in Klammern.

| Abnahme | (a) | (b) | Bemerkung |
| --- | --- | --- | --- |
| `abnahme-app.md` (O) | 8 | 33 (+1) | MSI, WebView2, Visual-C++-Laufzeit zurückgestellt; DMG, Bundle, Beenden, Gatekeeper neu; neu O53-mac (Menü) |
| `abnahme-kb-llm.md` (F) | 2 | 12 | Metal, Archiv je Plattform, Ende des Servers ohne Job-Objekt |
| `abnahme-kb-hub.md` (D) | 0 | 10 | Sperre der Teil-Datei, Fehlercodes, Hardware, Schlüsselbund |
| `abnahme-kb-mcp.md` (J) | 0 | 9 | Unix-Socket statt Named Pipe, Rechte, UID des Gegenübers |
| `abnahme-kb-ingest.md` (H) | 2 | 6 | versteckt, „dataless“, FSEvents; Junctions zurückgestellt |
| `abnahme-kb-cli-eval.md` (N) | 1 | 4 | |
| `abnahme-kb-parse.md` (A) | 0 | 3 (+1) | Worker-Ende, neu A70-mac (Aufräumen) |
| `abnahme-kb-core.md` | 2 | 3 | K49-mac, K54-mac brauchen eine neue Fassung von `kb-core` |
| `abnahme-kb-models.md` (C) | 0 | 3 | |
| `abnahme-kb-rag.md` (I) | 0 | 3 | |
| `abnahme-kb-index.md` (E) | 0 | 2 | |
| `abnahme-schnittstelle.md` | 0 | 2 | |
| `abnahme-ui-chat.md` (K) | 1 | 1 | WebKit |
| `abnahme-kb-store.md` (G) | 0 | 1 | |
| `abnahme-tor-1.md` | 0 | 1 | |
| `abnahme-ui-library.md` (L) | 0 | 1 | WebKit |
| `abnahme-ui-viewer.md` (M) | 0 | 1 | WebKit |
| `abnahme-kb-chunk.md` (B) | 0 | 0 | plattformneutral, unverändert |
| **Summe** | **16** | **95 (+2)** | |

## Was heute fehlt (Code-Check)

| Bereich | Stand auf macOS | Stelle |
| --- | --- | --- |
| Kanal `kb-mcp` | fehlt: kein Socket, `open_link` gibt immer `None`, das Programm antwortet stets `unavailable`; `pipe_name()` liefert ohne `cfg` einen Windows-Namen | `kb-mcp/src/lib.rs:19-22`, `:92-116`; `bridge.rs:63-71`, `:121-124` |
| Ende von `llama-server` | nur `kill_on_drop` und `start_kill`; nach hartem Abbruch der App läuft der Server als Waise weiter | `kb-llm/src/server.rs:131-133`, `:378-446` |
| Metal | `-ngl 0` und `-ngld 0` fest eingebaut | `kb-llm/src/server.rs:42-71` |
| Archiv je Plattform | nur `llama-b12359-bin-win-cpu-x64.zip` in `models.toml`, keine Wahl nach Plattform | `models.toml:52-86`; `kb-llm/src/config.rs:29-31` |
| Ende des Workers | nur `kill_on_drop`; nach hartem Abbruch bleibt er (auch unter Windows, dort fängt das Job-Objekt der App nach F-O10 das ab) | `kb-parse/src/parser.rs:254`, `:275-278`, `:312-314` |
| Aufräumen alter Arbeitsordner | unter unix abgeschaltet | `kb-parse/src/parser.rs:444-470` |
| Sperre der Teil-Datei | `open_exclusive` sperrt unter unix nicht, `is_held` immer `false` | `kb-hub/src/files.rs:149-160`, `:261-281`; `errors.rs:33-46` |
| Sperre der Datenbank | vorhanden, plattformneutral über SQLite | `kb-store/src/open.rs:105`, `:116` |
| Versteckt, System, nur online | auf macOS nie erkannt (Attribute = 0); Punktdateien werden gelesen, iCloud-Dateien beim Lesen heruntergeladen | `kb-ingest/src/fs.rs:51`, `:81-91`, `:218-219` |
| Wurzel eines Volumes | Produktfunktion erkennt nur `/`, `/Volumes/<Name>` nur der Mock | `kb-ingest/src/fs.rs:272-274`; `kb-core/src/mock/files.rs:445-457` |
| Hardware | RAM und CPU über `sysinfo` vorhanden | `kb-hub/src/system.rs:13-41` |
| Beenden, Abmelden | fehlt auf beiden Plattformen (Teil von O) | `app/src/lib.rs:40-74` |
| Bundle, DMG, Signatur | fehlt: `"bundle": { "active": false }` (Teil von O) | `app/tauri.conf.json:27-36` |
| Datenordner | plattformneutral über `app_local_data_dir()` | `app/src/lib.rs:58` |
| CI | nur `windows-latest` | `.github/workflows/ci.yml:16`, `:55` |

Hinweise ohne eigenes Kriterium, beim Bau mitnehmen: `kb-ingest/src/fs.rs:282` prüft `raw_os_error() == Some(3)` ohne `cfg` (unter unix `ESRCH`); die Erkennung von Netzpfaden (heute UNC und `//`, `kb-ingest/src/fs.rs:181-192`, `kb-index/src/index.rs:102-118`) greift auf macOS nicht für SMB- oder NFS-Freigaben unter `/Volumes`; die Grenze von 259 Zeichen in `kb-hub/src/layout.rs:18-20` gilt auch auf macOS (unschädlich, bleibt); `kb-llm/examples/measure.rs:91` nutzt `tasklist`.

## Bau-Nacharbeiten

Umfang: S bis etwa ein halber Tag eines Bau-Agenten mit Prüfung, M ein bis zwei Tage, L mehr.

| Nr. | Paket | Was | Kriterien | Umfang | hängt an |
| --- | --- | --- | --- | --- | --- |
| B1 | CI | Job auf `macos-latest` für Rust (fmt, clippy, test) und UI (lint, check, test, build, e2e); `cargo-deny` auf einer Plattform | K03-mac, S14-mac, alle CI-Kriterien `-mac` | S | – |
| B2 | D `kb-hub` | Sperre der Teil-Datei über `File::try_lock`, `is_held` unter unix; `ENOSPC`/`EDQUOT` als `StorageFull`; Tests für Hardware (`sysctl`), Schreibweisen, Schlüsselbund | F-D1/2/7/16-mac, D07/08/28/35/39/46-mac | S | – |
| B3 | A `kb-parse` | Aufräumen alter Arbeitsordner unter unix mit `File::try_lock` an der Markerdatei | A70-mac | S | – |
| B4 | A `kb-parse` | Worker endet nach hartem Abbruch des Aufrufers | A06-mac, F-O10-mac | S–M | M1 |
| B5 | `models.toml` | macOS-arm64-Archiv von `b12359` mit Prüfsummen des Archivs und der genutzten Dateien | F-F12-mac, F-O7-mac | S | M2 (Projektmanager mit Freigabe) |
| B6 | F `kb-llm` | Metal-Schalter nach F-F2-mac, Wahl des Archivs nach Plattform, Server endet ohne Job-Objekt, README | F-F1/2/4/9/12-mac, F03/09/30/40/41/44-mac | M | M1, M2, B5 |
| B7 | `kb-core` | neue Fassung: Merkmal „versteckt“ und „dataless“ für macOS im Vertrag und in `MockFiles` | K49-mac, K54-mac | S | M4, Freigabe des Inhabers |
| B8 | H `kb-ingest` | versteckt und „dataless“ über `st_flags` ohne `unsafe`, Kennzeichen „neu durchsuchen“ von FSEvents, Wurzel `/Volumes/<Name>`, Tests der Schreibweisen | F9/F13-mac, H06/42/43/44-mac | M | B7 |
| B9 | J `kb-mcp` | Unix-Socket mit Ordner `0700`, Socket `0600`, Längenprüfung, verwaiste Datei, UID-Prüfung beider Seiten über `peer_cred`, `pipe_name` nur Windows | F-J1/15/17-mac, J21/34/44/45/48-mac | M | M3 |
| B10 | C, E, G, N | Tests und Berichte nach den `-mac`-Kriterien (Schreibweisen, Netzprobe mit `lsof`, Suche nach `/Users/` und `USER`, README mit zsh) | C07-mac, E60-mac, G09-mac, N28/N39-mac | S | – |
| B11 | I `kb-rag` | Testmittel auf das Mac-Archiv, Messprotokoll mit Metal | F-I12-mac, I45-mac, I48-mac | S | Merge von I, B6 |
| B12 | O `app/` | Paketierung für macOS: Bundle (`app`, `dmg`, ad-hoc), `llama-server` mit Bibliotheken und `@rpath` im Bundle, `kb-parse-worker` (in Stufe 2 `ragoxide-mcp`) neben der Programmdatei, Hinweisdatei, Mindestversion, Release-Workflow auf `macos-latest` | F-O7/11/12-mac, O21/22/23/25/29/30/33/41-mac | L | Stufe 1 von O, B5, B6, M7 |
| B13 | O `app/` | Beenden über ⌘Q und Menü, letztes Fenster, Abmelden (`RunEvent::ExitRequested`), Einzelinstanz, Menü „Bearbeiten“, Pfade | F-O5/6/9/10-mac, O11/15/16/17/18/53-mac | M | B4, B6, M9 |
| B14 | O `app/` | Smoke-Test-Skript und Umgebung, Probe Gatekeeper, Aktualisieren, Zurück, Entfernen, Netzmitschnitt | F-O13-mac, O26/27/28/31/35/38/46-mac | M | B12, M6 |
| B15 | Doku | Gatekeeper-Hinweis im README des Repos, in `app/README.md` und in den Hinweisen zum Release; Abschnitt macOS im Handbuch-Teil | O43-mac | S | B12 |
| B16 | K, L, M | E2E zusätzlich in WebKit von Playwright, Abweichungen beheben, Sichtung in der Desktop-App | KC68-mac, L41-mac, M60-mac, S04-mac | M (Unbekannte: Abweichungen von WebKit) | B1, M5 |
| B17 | alle | Messungen auf dem Referenzgerät (Abschnitt unten) | F38-mac, C28-mac, F-A3-mac, J04-mac, I45-mac, O19/O20/O48-mac | M | B6, B11, B13 |
| B18 | Prüfung | Nachprüfung der schon abgenommenen Pakete auf macOS | alle `-mac` | M | M10 |

Voraussetzungen außerhalb der Pakete, schon in `docs/todo.md`: Release `models-1` und öffentliches Repo (ADR 0079, ADR 0162), sonst ist die Grundausstattung im Smoke-Test nicht bereitstellbar.

## Reihenfolge bis zum Mac-Release

1. **Entscheidungen** M1 bis M4, M7 und M9 (unten). Sie blockieren B4, B5, B6, B7, B9, B12 und B13. M5, M6, M8 und M10 können später kommen.
2. **B1 CI** sofort: Sie macht die Lücken sichtbar und hält die Windows-CI daneben grün (ADR 0300). Läuft ohne Bau-Agent der Pakete.
3. **Kleine Nacharbeiten ohne Entscheidung** (B2, B3, B10), sobald neben I und O Platz für einen Agenten ist; I und O laufen schon, die Regel für parallele Agenten gilt (ADR 0108, ADR 0187), sonst nach dem Ende von I.
4. **Nach dem Merge von I:** B5 und B6 zusammen, B4 im selben Auftrag (derselbe Mechanismus nach M1), danach B11.
5. **B7 `kb-core`** mit Freigabe, danach B8 `kb-ingest`.
6. **B9 `kb-mcp`** vor Stufe 2 von O (die App öffnet den Kanal erst dort).
7. **Nach Stufe 1 von O:** B12 und B13 als Nacharbeit von O, danach B14 und B15. B16 parallel zu B12.
8. **Stufe 2 von O** (Einlesen H und Antworten I verdrahtet) mit den `-mac`-Kriterien in derselben Prüfung.
9. **B17 Messungen** und **B18 Nachprüfung**, dann Abnahme nach O46-mac, Entwurf des Release mit DMG; veröffentlicht wird von Hand durch den Inhaber.

## Messungen auf dem Referenzgerät

MacBook Pro M6, 32 GB (ADR 0300), Antwortmodell mit Metal (ADR 0301). Gilt als Liste nach T07-mac.

- `llama-server` je Stufe: Ladezeit, Zeit bis zum ersten Text, Token je Sekunde bei rund 1.000 und 3.500 Token, Wechsel, Speicherbedarf und Belegung durch Metal, alle Schichten auf der GPU (F38-mac).
- Embedder und Reranker: `embed_query` unter Last, Reranking von 20 Kandidaten (C28-mac; Zielwert 10 s bis zur Quellenliste, ADR 0078).
- Antwort über I: Zeit bis zur Quellenliste und bis zum ersten Wort bei acht Quellen (I45-mac; 10 s und 60 s, ADR 0078, ADR 0083).
- Parser: Sekunden je Seite, Speicherspitze des Workers (F-A3-mac).
- MCP: J04 mit gemessener Fremdlast (J04-mac).
- App: Leerlauf nach dem Entladen gegen 500 MB, Start bis Fenster, Entladen und erneutes Laden (O19-mac, O20-mac, O48-mac).
- Summe von Antwortmodell, Embedder und Reranker je Stufe im gemeinsamen Speicher gegen die Stufen (ADR 0055, 0063, 0301) und gegen 16 GB (M8).

## Offene Fragen für den Inhaber

Stand 2026-12-22, Nachtsession: M1 bis M3 und M5 bis M10 sind mit der Empfehlung als ADR 0303 bis 0311 (Status „vorgeschlagen“) angelegt, damit der Bau weiterläuft; M4 hat der Inhaber am 2026-12-23 entschieden (ADR 0313, mit Freigabe der Fassung von `kb-core`).

**M1 Ende der Kindprozesse ohne Job-Objekt** (`kb-llm`, `kb-parse`; F-F4-mac, A06-mac, F-O10-mac). macOS kennt kein Job-Objekt und kein Signal beim Tod des Elternprozesses.
1. **Wächter über stdin (Empfehlung):** Ein Kind endet, wenn seine stdin-Verbindung zur App endet; das schließt das Betriebssystem auch nach `kill -9`. `kb-parse-worker` kann das selbst, für `llama-server` (beobachtet stdin nicht) startet `kb-llm` einen kleinen eigenen Wächter, der den Server startet und beendet. Ohne `unsafe`, plattformneutral; ein Programm mehr im Bundle.
2. Wächter-Thread mit `kqueue` auf das Ende der App: genau, aber `unsafe` oder ein weiteres Crate.
3. Aufräumen beim nächsten Start (Prozessgruppe oder PID-Datei): einfach, aber bis dahin hält ein verwaister Server bis zu 8 GB.
4. Lücke annehmen und dokumentieren.

**M2 Mac-Archiv in `models.toml`** (F-F12-mac, B5). Das Schema kennt keine Plattform.
1. **Zweiter Eintrag unter `runtimes` mit eigener `id` (etwa `llama-server-macos-arm64`), Wahl über eine Zuordnung Plattform → `id` in `kb-llm` (Empfehlung):** kein neues Schema, `kb-core` bleibt gesperrt.
2. Feld `platform` an Laufzeit oder Datei, Schema 6: sauberer, braucht eine Fassung von `kb-core` mit Freigabe.
3. Die Dateien des Mac-Archivs im selben Eintrag, Wahl über den Archivnamen: kein Schema, aber Namensmuster im Code (gegen den Gedanken von F04 und O04).

**M3 Ort des MCP-Sockets** (F-J1-mac). Socket-Pfade sind auf macOS auf 104 Byte begrenzt.
1. **Unterordner im Datenordner der App mit kurzem Namen, etwa `~/Library/Application Support/<identifier>/mcp/mcp.sock` (Empfehlung):** fester Ort je Benutzer, unabhängig von der Umgebung des Clients; reicht für Benutzernamen bis rund 40 Zeichen, darüber klarer Fehler.
2. Temp-Ordner des Benutzers (`$TMPDIR`): kurz, aber ein Client mit eigener Umgebung oder Sandbox sieht womöglich einen anderen.
3. `/tmp/ragoxide-<uid>/`: kurz, aber gemeinsamer Ort, auf dem ein anderer Benutzer den Ordner vorher anlegen kann (Prüfung von Besitz und Rechten zwingend).

**M4 Was auf macOS als versteckt gilt** (H43-mac, K49-mac; braucht eine neue Fassung von `kb-core`).
1. **Punkt am Namensanfang oder Kennzeichen `UF_HIDDEN`, wie der Finder (Empfehlung):** `.git`, `.DS_Store`, versteckte Ordner bleiben draußen.
2. Nur `UF_HIDDEN`: Punktordner wie `.git` würden gelesen.
3. Nur Punkt am Namensanfang.
Zusatzfrage: Pakete (Ordner, die der Finder als Datei zeigt, etwa `.photoslibrary`, `.app`): **überspringen wie versteckt (Empfehlung; sonst liest H etwa eine Fotomediathek mit Tausenden Bildern ein)** oder wie Ordner lesen.

**M5 Umfang der Prüfung in WebKit** (KC68-mac, L41-mac, M60-mac). Die Desktop-App nutzt auf macOS WKWebView, geprüft wurde bisher in Chromium.
1. **Ganze E2E-Suite zusätzlich in WebKit von Playwright in der CI auf macOS (Empfehlung).**
2. Je Bereich eine kleine Teilmenge in WebKit, der Rest in Chromium.
3. Nur Sichtung in der gebauten Desktop-App.

**M6 Smoke-Test-Umgebung auf macOS** (F-O13-mac).
1. **macOS-VM auf dem Referenzgerät (etwa Tart oder UTM), je Lauf frisch, Netz abschaltbar (Empfehlung).**
2. Ein zweites, frisches Benutzerkonto auf dem Referenzgerät: schnell, aber nicht leer (Systembibliotheken, Homebrew sichtbar).
3. CI-Runner `macos-latest`: leer, aber ohne Bildschirm; die Probe von Gatekeeper geht dort kaum.

**M7 Mindestversion von macOS** (F-O11-mac).
1. **macOS 14 oder die höhere Mindestversion des llama.cpp-Builds (Empfehlung).**
2. macOS 13.
3. macOS 15.

**M8 Stufe 16 GB ohne 16-GB-Mac** (ADR 0300: Stufengrenzen bleiben). Auf Apple Silicon teilen sich CPU und GPU den Speicher, und Metal begrenzt nach eigener Kenntnis die Arbeitsmenge der GPU auf rund zwei Drittel bis drei Viertel des Speichers.
1. **Auf dem M6 messen, für 16 GB rechnen und die Grenze der GPU einrechnen; zusätzlich Option 3 als Probe (Empfehlung).**
2. Einen 16-GB-Mac leihen oder beschaffen.
3. Auf dem M6 die Grenze für den GPU-Speicher absenken (nach eigener Kenntnis `sysctl iogpu.wired_limit_mb`), um 16 GB nachzustellen.
4. Mac-Release erst ab 24 GB unterstützen.

**M9 Schließen des letzten Fensters** (F-O9-mac).
1. **Die App endet, wie unter Windows; Modellspeicher wird frei (Empfehlung).**
2. Die App bleibt im Dock wie bei Mac-Apps üblich, der MCP-Kanal bleibt offen; Beenden nur mit ⌘Q.
3. Wie 2, aber Modelle werden beim Schließen entladen.

**M10 Nachprüfung abgenommener Pakete** (B18).
1. **Je Paket ein kurzer unabhängiger Durchgang über die `-mac`-Kriterien und ein voller Testlauf auf macOS (Empfehlung).**
2. Voller Prüfdurchgang je Paket auf macOS.
3. Keine eigenen Durchgänge, nur Ende-zu-Ende über O (O38-mac, O39).
