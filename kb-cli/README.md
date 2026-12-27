# kb-cli

Kommandozeile für die Wissensbasis ohne Oberfläche (Paket N, Spezifikation `docs/abnahme-kb-cli-eval.md`, ADR 0226 bis 0237): Ordner einlesen, suchen, fragen, Zustand ansehen. Für Menschen als Text, für Skripte als JSON. Alles läuft über die Fassade `kb_core::KnowledgeBase`. Werkzeug für Entwicklung und Fehlersuche; es liegt nicht im Installer, über eine Auslieferung entscheidet Phase 3 (ADR 0229).

## Aufbau und Verdrahtung

- **Bibliothek** (`src/lib.rs`): `kb_cli::run(args, Environment, &dyn Factory) -> u8`. Sie verdrahtet nichts selbst. Eine `Factory` baut zu einer `BuildRequest` (`--data-dir`, Befehl, Ordner von `ingest`) eine `KnowledgeBase`; Fehler beim Bauen kommen so in der Bibliothek an und setzen den Exit-Code. Ausgabe über die Schreiber einer `Console` (stdout, stderr und ob stderr ein Terminal ist), Abbruch über ein `CancellationToken`. Die Ausgabe schreibt ein eigener Thread hinter einem Kanal; die Rückrufe beim Einlesen geben nur in diesen Kanal weiter und warten nie auf den Leser. Die Bibliothek startet keine Laufzeit und ruft kein `block_on`.
- **Programm** (`src/main.rs`, nur mit dem Feature `mock`, das nicht Standard ist): In Phase 1 baut es die Wissensbasis aus den Mocks von `kb-core` nach dem Vorbild `app/src/mock.rs` (ADR 0226, ADR 0228). Die Daten liegen nur im Speicher des Prozesses. Vor `search`, `ask` und `status` liest es die sieben Testdokumente aus `C:\Ablage` ein wie `seeded_backend`, vor `ingest` nicht. Für `ingest` trägt es die Dateien der angegebenen Ordner in `MockFiles` ein; geparst werden nur die Dateinamen der Testdokumente, andere Dateien enden als `failed` mit `parse`.
- **Phase 2:** Die Fabrik kommt aus dem gemeinsamen Crate der Verdrahtung für App, MCP-Server, Kommandozeile und Messung (ADR 0226); dann ist `--data-dir` Pflicht.

```powershell
cargo run -p kb-cli --features mock -- search "Prüffristen" --limit 3
cargo build -p kb-cli --features mock   # Programm unter target\debug\kb-cli.exe
```

```zsh
cargo run -p kb-cli --features mock -- search "Prüffristen" --limit 3
cargo build -p kb-cli --features mock   # Programm unter target/debug/kb-cli
```

Unter macOS liegen die Testdokumente der Mocks in `/Ablage` statt `C:\Ablage` (`kb_core::mock::fixtures::fixture_path`, ADR 0298); die Ausgaben unten sind in Windows-Form, unter macOS steht dort `/Ablage/…`. Hinweise zu zsh unter „zsh unter macOS“.

Ohne das Feature baut `cargo build -p kb-cli` nur die Bibliothek.

## Befehle

Gemeinsame Optionen, vor oder nach dem Befehl:

| Option | Bedeutung |
|---|---|
| `--data-dir <ordner>` | Datenordner der Wissensbasis, geht an die Fabrik (ADR 0229) |
| `--json` | eine JSON-Zeile je Objekt auf stdout statt Text (ADR 0230) |
| `--output <datei>` | stdout in diese Datei schreiben, UTF-8 ohne BOM, Zeilenende LF; atomar, siehe „Ausgabedatei“ |

### `ingest <ordner>... [--mode normal|retry-failed|full]`

Macht jeden Ordner gegen das aktuelle Verzeichnis absolut, meldet ihn mit `add_folder` an und gleicht die Bibliothek mit einem einzigen `sync` ab (Standard `normal`; `retry-failed` versucht fehlgeschlagene Dateien erneut, `full` vergleicht alle Dateien über den Inhalt). Je Datei eine Zeile beim Endzustand, Ordnerereignisse, am Ende Zähler und Dauer.

```powershell
kb-cli ingest C:\Ablage .\weitere
```

```zsh
kb-cli ingest /Ablage ./weitere
```

```text
folder available    C:\Ablage
indexed    C:\Ablage\budget.xlsx (2 chunks)
indexed    C:\Ablage\faq.html (2 chunks)
failed     C:\Ablage\kaputt.pdf: parse: no mock document for kaputt.pdf
folder unavailable  C:\Fehlt: not_found: folder does not exist: C:\Fehlt
indexed 7, unchanged 0, removed 0, failed 1, folders unavailable 1 in 0.01 s
```

**`ingest` meldet Ordner dauerhaft an (W10):** Die Bibliothek ist ein Spiegel der überwachten Ordner. Ein zweites `ingest` mit einem anderen Ordner lässt den ersten in der Bibliothek; einen Befehl zum Abmelden gibt es nicht (in der App: Einstellungen). Über die Mocks gilt das nur bis zum Ende des Prozesses.

### `search <text> [--limit n] [--mode hybrid|vector|full-text] [--document <id>]...`

`KnowledgeBase::search` mit genau diesen Werten (`--limit` 1 bis 100, Standard 10; `--document` beliebig oft). Je Treffer Rang, Datei, Fundstelle, `retrieval_score`, `vector_score`, `rerank_score` (`-` ohne Wert), darunter der Überschriftenpfad mit „ > “ und die ersten 200 Zeichen des Texts. Fundstellen: `page 3` (PDF, Bild), `slide 2` bzw. `slide 2 (notes)`, `sheet Budget B3:D5` (A1-Schreibweise, aus dem 0-basierten `CellRange` umgerechnet), `paragraph 6`.

```powershell
kb-cli search "Prüffristen" --limit 2 --mode hybrid
```

```zsh
kb-cli search "Prüffristen" --limit 2 --mode hybrid
```

```text
1. pruefordnung.pdf | page 1, page 2 | retrieval 0.0068 | vector 0.0000 | rerank 1.0000
   Prüfordnung für Kühl- und Gefriergeräte > § 2 Prüffristen
   Jedes Gerät wird mindestens einmal jährlich geprüft. …
2. onboarding.docx | paragraph 6 | retrieval 0.0082 | vector 0.4588 | rerank 0.0000
   Onboarding Guide > Travel Expenses
   Travel expenses are reimbursed within 30 days if you submit the original receipts.
```

### `ask <frage> [--level fast|balanced|thorough]`

`KnowledgeBase::ask` ohne Chat (Standard `fast`). Es wird kein Chat gespeichert und die Einstellung `answer_level` nicht geändert. Die Frage kommt nur als Argument, nie über stdin; Folgefragen gibt es nicht (ohne Chat kein Verlauf).

```powershell
kb-cli ask "Wie oft wird ein Gerät geprüft?" --level balanced
```

```zsh
kb-cli ask 'Wie oft wird ein Gerät geprüft?' --level balanced
```

stdout nach `Done`:

```text
Jedes Gerät wird mindestens einmal jährlich geprüft [1]. Nach einem Mangel folgt die erneute Prüfung innerhalb von vier Wochen [2].

Sources:
[1] schulung.pptx, slide 2 (notes)
[2] pruefordnung.pdf, page 1, page 2
```

Ohne passende Quelle steht dort nur der feste Hinweis (`Keine passenden Quellen gefunden.` bei `ui_language` Deutsch), Exit-Code 0. Bei Abbruch oder Fehler folgt dem geprüften Teiltext `Outcome: cancelled` bzw. `Outcome: failed (generator): …`.

### `status`

Überwachte Ordner und Ausschlüsse aus den Einstellungen, Zahl der Dokumente je Zustand und die fehlgeschlagenen mit Kategorie und Meldung.

```text
Watched folders:
  C:\Ablage
Excluded:
  (none)
Documents: 8 (queued 0, indexed 7, failed 1)
Failed:
  C:\Ablage\kaputt.pdf: parse: no mock document for kaputt.pdf
```

## stdout und stderr (F-N3)

- **stdout** trägt nur das geprüfte Ergebnis: bei `ask` erst nach `Done` den Text aus `Done.text` mit den zitierten Quellen. Mit `--json` nur JSON.
- **stderr** trägt Hinweise (`note: …`), Fehler (`error: <kategorie>: <meldung>`), bei `ask` die Phasen (`[searching]`, `[sources: 2]`, `[reading sources 56/113]`, `[writing]`) und, nur wenn stderr ein Terminal ist, den laufenden Text aus den `Delta`s mit rohen Marken (`[1, 3]`). Ein Skript, das stderr umleitet, sieht den laufenden Text also nicht.
- Texte des Programms sind englisch (Werkzeug für die Entwicklung, die Meldungen des Vertrags sind englisch).

## Zitatnummern

`kb-cli` zeigt die Nummern so, wie der Vertrag sie liefert: Nummer = Stelle in `Sources` (I-10). Der geprüfte Text schreibt `[1, 3]` als `[1][3]` und entfernt Marken ohne Quelle; Lücken wie `[2][5]` bleiben sichtbar. Die fortlaufende Nummerierung der Anzeige ist Sache der Oberfläche (Paket K).

## JSON (ADR 0230)

Mit `--json` ist jede Zeile auf stdout ein JSON-Objekt mit dem Feld `kind`; die eingebetteten Werte haben die Serde-Form der Typen aus `kb-core` (`IngestEvent`, `ScopeEvent`, `SearchHit`, `DocumentRecord`, `AnswerEvent`). Ein Fehler ist die letzte Zeile (`kind: error`), zusätzlich zur Meldung auf stderr und zum Exit-Code. Mit `--output` steht ein Fehler nur auf stderr, weil die Datei dann unverändert bleibt (siehe „Ausgabedatei“).

| Befehl | Zeilen |
|---|---|
| `ingest` | je Ereignis `scope` bzw. `ingest` in der Reihenfolge der Ereignisse, dann `summary`. Seit `kb-core` Fassung 15 (ADR 0328) tragen die laufenden Stufen `progress` (`null` oder `{done, total, unit}` in `pages` bzw. `chunks`) und jedes Ereignis `size_bytes`; `parsing` und `embedding` kommen je Datei mehrmals (gedrosselt, höchstens etwa viermal je Sekunde), und eine Datei, die sich beim Lesen geändert hat, beginnt wieder mit `parsing`. |
| `search` | genau eine Zeile `hits` |
| `ask` | je `AnswerEvent` eine Zeile `answer` (Deltas mit rohen Marken, `Done` mit geprüftem Text), dann `summary` |
| `status` | genau eine Zeile `status` |

```json
{"event":{"folder":"C:\\Ablage","type":"folder_available"},"kind":"scope"}
{"event":{"completed":3,"path":"C:\\Ablage\\pruefordnung.pdf","size_bytes":1000,"status":{"progress":null,"type":"parsing"},"total":7},"kind":"ingest"}
{"event":{"completed":3,"path":"C:\\Ablage\\pruefordnung.pdf","size_bytes":1000,"status":{"progress":{"done":2,"total":2,"unit":"pages"},"type":"parsing"},"total":7},"kind":"ingest"}
{"event":{"completed":7,"path":"C:\\Ablage\\wartung-scan.png","size_bytes":1000,"status":{"chunks":1,"document_id":"doc-wartung-scan","type":"indexed"},"total":7},"kind":"ingest"}
{"counts":{"failed":0,"indexed":7,"removed":0,"unchanged":0},"duration_ms":5,"folders_unavailable":0,"kind":"summary"}
```

```json
{"hits":[{"chunk":{"id":"doc-pruefordnung#1","language":"de","provenance":{…},"text":"Jedes Gerät …"},"rerank_score":1.0,"retrieval_score":0.0068,"vector_score":0.0}],"kind":"hits"}
```

```json
{"event":{"phase":"searching","progress":null,"type":"status"},"kind":"answer"}
{"event":{"text":"geprüft ","type":"delta"},"kind":"answer"}
{"event":{"answer":{"citations":[…],"text":"…"},"type":"done"},"kind":"answer"}
{"citations":2,"duration_ms":3,"kind":"summary","no_sources":false,"outcome":{"type":"complete"}}
```

```json
{"counts":{"failed":0,"indexed":7,"queued":0},"documents":[…],"excluded":[],"kind":"status","watched_folders":["C:\\Ablage"]}
```

```json
{"category":"invalid_input","kind":"error","message":"the query text is empty"}
```

## Kodierung in PowerShell

Das Programm schreibt UTF-8. In die Konsole schreibt Rust über die UTF-16-Schnittstelle, Umlaute erscheinen richtig. Windows PowerShell 5.1 kodiert die Ausgabe eines Programms beim Umleiten mit `>` oder in einer Pipeline aber nach eigener Kodierung um. Für Dateien und Skripte deshalb `--output` verwenden:

```powershell
kb-cli search "Prüffristen" --json --output treffer.jsonl
Get-Content treffer.jsonl -Encoding UTF8 | ForEach-Object { $_ | ConvertFrom-Json }
```

Eine Pipe, deren Leser früh schließt (`kb-cli search x | Select-Object -First 1`), beendet das Programm ruhig mit Exit-Code 0, ohne Panik und ohne weitere Ausgabe; laufende Arbeit wird über das Token beendet.

## zsh unter macOS

Das Programm schreibt UTF-8, das Terminal von macOS und zsh lesen UTF-8; Umleiten mit `>` und Pipes ändern die Kodierung nicht, `--output` ist dort nur für das atomare Schreiben nötig (siehe „Ausgabedatei“). `jq` liegt ab macOS 15 bei (`/usr/bin/jq`).

```zsh
kb-cli status --json | jq .counts
kb-cli search "Prüffristen" --json --output treffer.jsonl
jq -r '.hits[].chunk.id' treffer.jsonl
kb-cli search "Prüffristen" | head -n 1; echo $pipestatus   # 0 0
```

- **Anführungszeichen:** zsh deutet `?`, `*` und `[…]` in Wörtern ohne Anführungszeichen als Muster und bricht mit `no matches found` ab, bevor `kb-cli` startet. Fragen und Suchtexte daher in Anführungszeichen setzen, mit `!` oder `$` darin in einfache (`'Was kostet $x?'`).
- **Exit-Code:** `echo $?` nach dem Befehl, in einer Pipeline `echo $pipestatus` (ein Wert je Glied).
- Eine Pipe, deren Leser früh schließt (`| head -n 1`), beendet das Programm wie unter Windows ruhig mit Exit-Code 0. Strg+C wirkt wie dort (Exit-Code 130).

## Ausgabedatei (F-N5)

`--output` prüft zuerst die Eingaben (leerer Text, Werte der Optionen) und öffnet erst danach die Ausgabe. Geschrieben wird in eine temporäre Datei im selben Ordner (`.<name>.<pid>.tmp`), die erst am Ende an die Stelle der Zieldatei umbenannt wird, und zwar nur bei Exit-Code 0 oder 3, also wenn ein Ergebnis vorliegt. Bei falscher Bedienung, einem Fehler des Aufrufs oder beim Bauen und nach einem Abbruch wird die temporäre Datei gelöscht; eine vorhandene Datei behält ihren alten Inhalt vollständig. Ein zweites Strg+C beendet den Prozess sofort, dann kann die temporäre Datei liegen bleiben, die Zieldatei bleibt aber unberührt.

## Exit-Codes (F-N4)

| Code | Bedeutung |
|---|---|
| 0 | Erfolg, auch wenn der Leser die Pipe schließt |
| 1 | Fehler des Aufrufs oder beim Bauen der Wissensbasis (Datenordner in Benutzung, fehlende Modelle, `model_missing` vor dem Strom, Fehler des Speichers) |
| 2 | falsche Bedienung: unbekannte Option, ungültiger Wert, leerer Text, `--limit 0` oder `101`, jedes `Error::Config` der Fabrik |
| 3 | abgeschlossen mit Fehlern im Einzelnen: `ingest` mit einer Datei `failed` oder einem nicht verfügbaren Ordner, `ask` mit Ausgang `failed` |
| 130 | abgebrochen (Strg+C), auch nach dem zweiten Strg+C |

## Abbruch (F-N5)

Strg+C löst das Token aus, in jeder Phase: beim Bauen der Wissensbasis, während `search`, während `ask` (Warten, Suchen, Lesen der Quellen, Schreiben) und während `ingest`. `ask` gibt danach den bis dahin geprüften Text mit `Outcome: cancelled` aus; `ingest` meldet `ingest cancelled` und schreibt danach nichts mehr. Exit-Code 130. Ein zweites Strg+C beendet den Prozess sofort mit 130 ohne weitere Ausgabe.

## Datenordner und laufende App (ADR 0122, ADR 0229)

- `--data-dir` geht unverändert (absolut gemacht) an die Fabrik. Einen Standard, der auf den Datenordner der App zeigt, gibt es nicht. Mit der echten Kette (Phase 2) ist die Option Pflicht.
- Über die Mocks liegen die Daten nur im Speicher; das Programm sagt das auf stderr (`note: no --data-dir: the knowledge base is kept in memory only …`), mit `--data-dir` sagt es, dass der Ordner nicht benutzt wird.
- Die Datenbank kann nur ein Prozess öffnen. Läuft die App, scheitert das Öffnen ihres Datenordners; `kb-cli` erkennt das an der Fehlerart `ResourceBusy` (`kb-core` Fassung 13, ADR 0280), endet mit Exit-Code 1 und weist auf die laufende App und `--data-dir` hin. Für Versuche einen eigenen Ordner nehmen, damit die Bibliothek des Nutzers unberührt bleibt.
- Fehlen beim Bauen Modelle, nennt die Meldung die fehlenden Rollen (Exit-Code 1).

## Grenzen

- keine Folgefragen und keine Chats, kein „Erneut fragen“;
- keine Eingabe über stdin;
- keine Modellverwaltung (Bereitstellen, Fehlende, Hardware): nicht in der Fassade;
- kein Abmelden von Ordnern;
- über die Mocks: Daten nur im Speicher, nur die sieben Testdokumente sind lesbar, feste Antwort des Mock-Modells.

## Tests

`cargo test -p kb-cli --all-features`. Die Tests laufen über die Bibliothek gegen die Mocks aus `kb-core` und eigene Testdoubles (`tests/common/mod.rs`: langsamer und geschlossener Schreiber, aufzeichnender `Answerer`, Generator „erstes Wort, dann Tor“, Embedder ohne Ende, scheiternder Speicher, scheiternde und wartende Fabrik).

## Abhängigkeiten

| Crate | Version | Zweck | Lizenz |
|---|---|---|---|
| `kb-core` | Workspace | Fassade, Vertrag; Mocks nur in Tests und im Programm (`mock`) | Workspace |
| `clap` | =4.6.10 | Kommandozeile, Exit-Code 2 bei Bedienfehlern | MIT OR Apache-2.0 |
| `futures` | Workspace (Lock) | Einmal-Kanal des Ausgabe-Threads, Ströme | MIT OR Apache-2.0 |
| `serde`, `serde_json` | Workspace (Lock) | JSON-Zeilen mit den Serde-Formen von `kb-core` | MIT OR Apache-2.0 |
| `tokio` | =1.54.1 | Laufzeit und Strg+C des Programms (die Bibliothek startet keine) | MIT |
| `tempfile` (Test) | =3.27.0 | temporäre Ordner für `--output` | MIT OR Apache-2.0 |
