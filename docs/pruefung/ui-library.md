# Prüfbericht Paket L (Bibliothek, Ersteinrichtung, Einstellungen, Erweiterungen der Hülle)

## Erster Durchgang (2026-12-05)

- Datum: 2026-12-05
- Commit/Bereich: Worktree `paket-l-ui-library`, Basis main bb7257b, nicht committet (19 geänderte, 38 neue Dateien)
- Spezifikation: `docs/abnahme-ui-library.md`, Fassung 3 (L01 bis L57)
- Gesamtergebnis: **PASS**. Kein Kriterium ist FAIL. Es gibt Einschränkungen: Vorschlag V1 (ein gemeinsamer Test wackelt unter Last), L45 nur für den UI-Teil geprüft (cargo nicht ausgeführt), L33 in der Desktop-App NICHT TESTBAR.

Arbeitsweise: Alle Läufe liefen in eigenen Kopien außerhalb des Worktrees, eine vom Worktree (`l1-copy`) und eine von main (`l1-main`, per `git archive main`). Der Worktree ist danach byte-gleich: sha256 über 574 Dateien vorher und nachher, `cmp` ohne Unterschied. Im Worktree habe ich nichts ausgeführt.

## Kriterien

| ID | Kriterium | Ergebnis | Nachweis |
|---|---|---|---|
| L01 | drei Plätze, keine Props, Bibliothek volle Breite | PASS | `boundaries.test.ts` „L01 …“ grün. „the library gets the full width …“ unverändert grün (`pnpm test` 370/370). Bildschirmfotos: Einstellungen und Einrichtung höchstens 900 px, Bibliothek volle Breite |
| L02 | nur `$api`/`$shell`, keine Querimporte | PASS | `pnpm lint` ohne Meldung. Eigene Suche: Importe aus `library`/`settings` nur `$api`, `$shell`, eigene Dateien und eigene `i18n` (in den e2e-Specs). Gegenprobe des Baus G22 |
| L03 | nur Vertragsbefehle und -ereignisse, Abos enden | PASS | Suche: `backend.api.*` nur Vertragsbefehle, Ereignisse nur `ingest_progress`, `scope_changed`, `settings_changed`. Gegenproben M22 und M39 (Aufräumen entfernt) → „L03 …“ rot |
| L04 | Ordner nur über Dialog, `null` ändert nichts, Ablehnung als Satz | PASS | Tests „L04 …“ grün. Gegenprobe M34 (`start` ≠ null) → rot |
| L05 | Ordnerkarten, Zustände, „Liest ein: x von y“ | PASS | Tests „L05 …“. Eigenes Bild `ingesting` 960 px: „Liest ein: 7 von 7“ und „0 von 5 Dateien“ mit Balken |
| L06 | Warnkarte nicht erreichbar, „Erneut prüfen“ mit `normal` | PASS | Unit und e2e „L06 …“ grün. Gegenprobe M32 (`full` statt `normal`) → rot. Bildschirmfotos hell/dunkel, de/en |
| L07 | Abmelden mit Nachfrage in der Karte, Zahl ohne verschachtelte | PASS | Gegenproben M06 (sofort `remove_folder`) und M07 (Zahl mit Verschachtelten) → beide rot. Browser-Probe: Doppelklick auf „Abmelden“ ergibt 1× `remove_folder` |
| L08 | „Fehlgeschlagen (n)“, `io`-Satz mit „Immer auf diesem Gerät behalten“ | PASS | Tests „L08 …“, „L08 L29 …“ (Stub `io`/online). e2e „L08“ grün |
| L09 | „Ausgeschlossen“, „Wieder aufnehmen“, Hinweise mit „Verstanden“ | PASS | Test „L09 …“ grün. Code ruft `acknowledge(path)`. Testlücke: Gegenprobe M29 (`acknowledge()` ohne Pfad) bleibt grün, siehe K3 |
| L10 | einklappbar, Probleme offen, leer und Ladezustand | PASS | Tests „L10 …“, „L01 …“. Gegenprobe M38 (Ladezustand zeigt „Noch keine Dokumente“) → rot |
| L11 | Gruppen, gesunde eingeklappt | PASS | Tests „L11 …“. Eigenes Bild: `\\nas\Archiv` eingeklappt mit „5 Dokumente, alle eingelesen“ |
| L12 | Zeile: Name, Pfad als Beschreibung, Zustand mit Stufe | PASS | Test „L12 …“. Gegenprobe M40 (Stufe ignoriert) → rot. Bild: „Liest ein: wird zerlegt“ |
| L13 | Suche/Filter, NFC/NFD, ≤ 500 ms bei 10.000 | PASS | Test „L13 …“. Gegenprobe M23 (ohne NFC) → rot. e2e-Messung, Höchstwerte je Lauf: 136, 273 (unter Vitest-Last), 322/285/320 ms (3× wiederholt unter Last). Abweichung beim Messweg (Stub statt `addFile`+`sync`) bewertet unter „Abweichungen des Baus“ |
| L14 | Ausschließen sofort, „Rückgängig“, Unterordner mit Zahl | PASS | Gegenproben M08 (keine Zeile „Rückgängig“) und M09 (`confirm` davor) → beide rot. Browser-Probe: Fokus nach dem Ausschließen per Enter und per Maus auf „Rückgängig“ |
| L15 | `evidence.open(...)`, öffnen/zeigen, `not_found` an der Zeile | PASS | Test „L15 …“. Gegenprobe M30 (`contentHash: null`) → rot |
| L16 | keine Zusatzmeldung bei neuem Fehler | PASS | Gegenprobe M10 (`role="alert"`) → „L16 …“ rot |
| L17 | drei Kacheln, `reportStep` | PASS | Test „L17 …“. Bilder: Eintrag „Schritt 1 von 3“, „1/3“, „2/3“ |
| L18 | Schritt 1, Warnkarte, „Trotzdem mit „Schnell“ einrichten“ | PASS | Tests „L18 …“. Gegenprobe M35 → rot. Eigenes Bild `weak-machine` dunkel/en: Warnkarte mit Überschrift, kein Schalter |
| L19 | Modellliste, kein Download vor Klick | PASS | Gegenprobe M01b (Download einmal beim Einbinden) → „L19 step 2 …“ rot. Bild: Liste in Reihenfolge mit Rolle und Größe |
| L20 | Sperre nur bei bekannten Größen | PASS | Gegenproben M02 (`blocked` false) und M03 (`blocked = tooLittle`) → jeweils rot. Eigenes Bild `download-disk-full`: „Es fehlen mindestens 1,5 GB“, Knopf bedienbar |
| L21 | Balken = `level("fast").progress`, Anhalten/Fortsetzen | PASS | Gegenproben M04 (Wert +1) und M41 (Mock beginnt Teil-Dateien bei 0) → beide rot. M05 (Hülle zählt Teil-Datei beim Neustart nicht) bleibt im L21-Test grün, wird aber in `shell/App.test.ts` „a resumed download starts at the bytes it had …“ rot. Die Regel ist also abgesichert, siehe K4 |
| L22 | Fehlertexte je Kategorie, keine Schleife beim Paket | PASS | 7 Tests „L22 …“, e2e „L22 the message for …“ für 4 Szenarien. Gegenproben M19 (`wayOf` immer `download`) und M37 (Hauptknopf übernimmt dasselbe Paket) → beide rot |
| L23 | Offline-Paket, Frage vor Nachladen, `cancelProvide` vorher | PASS | Gegenproben M20 (Frage übersprungen) und M21 (`cancelProvide` entfernt) → beide rot. e2e `package-without-thorough` grün |
| L24 | Schritt 3, „Fertig“, `offline-installed` | PASS | Tests „L24 …“. Gegenprobe M36 (ohne `setup.complete()`) → rot. Zur Kachel 3 („aktuell“ statt „offen“) siehe Offene Frage 2 |
| L25 | Verlassen und Rückkehr | PASS | Test „L25 …“ (Download, angehalten, Fehler) grün |
| L26 | Sprache/Farbschema, beide Felder, schnelle Wechsel | PASS | Gegenprobe M12 (nur ein Feld) → rot. Browser-Probe: Pfeiltaste auf dem Optionsfeld wechselt sofort auf Englisch |
| L27 | „Erweitert“ nur Anzeige, Fehler je Stufe | PASS | Tests „L27 …“. Eigene Bilder 1440 dunkel/de und 560 hell/en |
| L28 | Integrität prüfen mit `full`, Abbrechen, Zusammenfassung | PASS | Gegenprobe M33 (`normal`) → rot. Code: Sperre über `integrityOp` vor dem ersten `await` |
| L29 | jede Kategorie ein Satz de/en | PASS | Tests „L29 …“ (Datei, Ordner, Download, alle 17 Kinds). Zur Kategorie `cancelled` an einer Datei siehe K5 |
| L30 | Ablehnung an der Stelle, Doppelklicks einmal | PASS | Unit „L30 …“ (Erneut prüfen, Herunterladen), e2e „L08“ (Erneut versuchen). Gegenprobe M28b ist unit grün, aber e2e rot („retry_failed“ 2×). Konsole in allen L-Browser-Tests ohne Fehler (Wächter). Testlücke bei Abmelden und Integrität, siehe K3 |
| L31 | unerwartete Daten | PASS | Tests „L31 …“ in beiden Bereichen grün |
| L32 | kein HTML | PASS | Suche: kein `@html`/`innerHTML` in L. Gegenprobe M11 (`{@html row.name}`) → rot |
| L33 | CSP: Bundle ohne eval, keine fremden Anfragen | PASS (Bundle/Browser); Desktop-App NICHT TESTBAR | `pnpm build`: `eval(` 0, `new Function` 0, `innerHTML` 2 (Svelte-Laufzeit, nicht aus L). Ein `<script type=module src>`. Wächter gegen fremde Ursprünge in allen L-e2e grün, eigene Probe ebenso. App nicht gebaut |
| L34 | Tastatur | PASS | Eigene Probe: Menü öffnet mit Enter/Leertaste, Fokus auf dem ersten Eintrag, Pfeile mit Umlauf, End, Escape gibt den Fokus an „Aktionen für budget.xlsx“ zurück. Fokusring `solid 2px` sichtbar (Bild). Schmal: Stand vor Liste |
| L35 | höfliche Ansagen | PASS | Gegenprobe M31 → rot. Zur fehlenden Ansage beim Abbruch der Prüfung siehe K6 |
| L36 | 44 px, Kontrast hell/dunkel | PASS | e2e-Matrix 3 Breiten × hell/dunkel × de/en, Messung je Zustand grün. Eigene Probe: keine Bedienelemente < 44 px in 14 eigenen Zuständen |
| L37 | nur Tokens | PASS | Suche: px/rem nur in Kommentaren, keine Farbwerte, `font-family` nur `var(--font-mono)`. Gegenprobe des Baus G23 |
| L38 | alles sichtbar, keine waagrechte Scrollleiste | PASS | e2e-Matrix grün. Eigene Probe: Seite und `main` mit 0 px Überlauf. Bilder mit 255-Zeichen-Name, Pfad > 260 Zeichen, UNC, NFD |
| L39 | Texte in i18n, en vollständig | PASS | `boundaries.test.ts` „L39 …“, Tests „L39 …“, `shell/i18n.test.ts` grün. Bilder en ohne deutsche Reste |
| L40 | Komponententest je L03–L32, Zuordnung | PASS | Testnamen geprüft: jede ID von L03 bis L32 kommt vor. Zuordnung in beiden READMEs |
| L41 | Browser-Tests-Umfang | PASS | 44 L-Tests: Ablauf von first-run bis „Fertig“, Anhalten/Fortsetzen, 4 Meldungen aus L22 plus Paket, weak-machine, Ordner, nicht erreichbar, Erneut versuchen, Sprache, Integrität, Matrix |
| L42 | Gegenproben in den READMEs | PASS | Alle 10 Pflichtregeln stehen in den READMEs. Eigene Ausführung: alle 10 rot (Tabelle unten) |
| L43 | Diff nur in erlaubten Stellen | PASS | `git diff main --stat -- ui/chat app kb-core ui/scripts ui/package.json ui/pnpm-lock.yaml ui/*.ts ui/*.js ui/*.json ui/index.html` ist leer. Zeilenweise Prüfung siehe „Diff und Umfang“ |
| L44 | keine npm-Abhängigkeit | PASS | `package.json`/`pnpm-lock.yaml` unverändert. `pnpm install --frozen-lockfile` → „Done“ |
| L45 | Prüfbefehle grün | PASS (UI); cargo NICHT TESTBAR | lint, check, test, build, e2e ohne Fehler und Warnung (Zahlen unten). `cargo test --workspace` nicht ausgeführt. Der Diff enthält keine Rust-Datei und weder `bindings.ts` noch `app/` |
| L46 | READMEs vollständig | PASS | Beide enthalten Aufbau, Befehle/Ereignisse/Hülle, Zustände im Mock, L40- und L42-Zuordnung, Abweichungen, Grenzen |
| L47 | englische Bezeichner, keine Pfade/Werkzeuge, UTF-8/LF | PASS | Alle geänderten und neuen Dateien: kein BOM, kein CR, gültiges UTF-8. Keine Benutzer-, Temp- oder Sitzungspfade (nur Mock-Beispiele), keine Werkzeug- oder Assistentennamen, keine URLs außer `example.org` und `localhost` |
| L48 | BERICHT.md vollständig | PASS | Alle verlangten Abschnitte vorhanden. Meine Zahlen bestätigen die im BERICHT (427 Dateien, 370 Tests, 115 e2e, Bundle 347,8 kB) |
| L49 | Symbole | PASS | Tests „L49 …“. Gegenproben M17 (alter Pfad geändert) und M18 (`stop` übernimmt `strokeWidth`) → beide rot. Pfade gleich `ui/chat/ChatIcon.svelte`. Bilder 16/20 px hell/dunkel geprüft: alle 10 erkennbar, `more` drei Punkte, `stop` gefüllt. `arrow` und `send` fast gleich, das ist von K vorgegeben |
| L50 | `resetShell`/`startStatus` | PASS | Gegenprobe M14 (ohne `resetSetup`) → rot. Suche: nur Tests und `testkit.*` rufen `resetShell` |
| L51 | `mock:markdown` | PASS | Gegenprobe M24 (Wort bleibt in der gespeicherten Frage) → 3 Tests rot. README-Zeile vorhanden. Siehe K1 |
| L52 | `mock:citation-gap` | PASS | Gegenprobe M15 (Text zitiert auch `[2]`) → rot |
| L53 | `paused` (a)–(h) | PASS | Gegenproben M13 (c: bleibt beim neuen `provide` stehen), M26 (h: ohne 0/0-Ersatz) und M27 (e: setzt alle Stufen) → jeweils rot. Code-Review aller Pflegestellen siehe unten |
| L54 | `--font-mono` | PASS | Gegenprobe M25 (Token entfernt) → rot. Fontliste unverändert (Test). „Details“ in Bildern in fester Breite und umbrechend |
| L55 | Hülle bricht nicht, K läuft | PASS | `git diff main -- ui/chat` leer. Alle K-Tests (unit und `chat/e2e`) in 2 Gesamtläufen grün. `mock.test.ts` nur Zusätze (+132/−0). Exporte nur ergänzt. Siehe V1 und K1 |
| L56 | Stellen außerhalb zeilenweise | PASS | siehe „Diff und Umfang“ |
| L57 | `provideFromPackage` kopiert nur | PASS | Tests (a)–(d) in `extensions.test.ts`, (e) in `Setup.test.ts`. Gegenprobe M16 (Rückkehr mit `[]` entfernt) → (b) rot. Die 5 bestehenden Aufrufer unverändert und grün |

## Diff und Umfang (L43, L56, zeilenweise gegen `git diff main`)

- **`ui/shell/Icon.svelte`:** nur neue `ICONS`-Einträge mit Kommentar und Markup-Zweige für `stop` (rect x6 y6 12×12 rx1) und `more` (3 Kreise r1,5 bei cx 5/12/19). Das `svg` und seine Attribute sind unverändert. Erlaubt.
- **`ui/shell/index.ts`:** Kommentar sowie 2 Exporte (`resetShell`, `startStatus`). **Neu `ui/shell/reset.ts`:** ruft die 4 Rücksetzfunktionen. Erlaubt.
- **`ui/shell/setup.svelte.ts`:**
  - Neue Zustandsvariable `paused` und `LevelStatus.paused` mit Kommentar.
  - `level()` liefert `paused` mit.
  - `refresh` leert `paused` bei bereiten Stufen.
  - `provide` leert beim Fehler und beim Start.
  - `cancelProvide` merkt den Fortschritt vor dem Abbruch (sonst 0/0/0) und setzt `paused` nur, wenn nichts mehr läuft, kein Fehler steht und die Stufe nicht bereit ist.
  - `resetSetup` leert.
  - `provideFromPackage(folder, options)` mit Rückkehr `[]` ohne `fast` und ohne `downloadMissing`, Kommentar mit der Lücke aus ADR 0184.

  Sonst ist keine Zeile berührt. Erlaubt. Inhaltlich geprüft: `cancelProvide` ohne laufenden Download kehrt früh zurück (`done` ist `null`), ändert also nichts.
- **`ui/shell/tokens.css`:** Kommentar und Token. Erlaubt.
- **`ui/api/mock/index.ts`:** 2 Importe, Erweiterung von `ANSWER_FLAGS`, neue Konstante `FIXED_ANSWER_FLAGS`, Textwahl an der Stelle von früher `:1062-1063`, in `run` die gespeicherte Frage ohne die 2 Wörter. Erlaubt („Erkennen und Auswerten“, von L51 verlangt). Die Nebenwirkung `.trim()` steht unter K1.
- **`ui/api/mock/data.ts`:** 2 Konstanten. **`mock.test.ts`:** +132/−0. Erlaubt.
- **`ui/README.md`:** genau die Zeile `offline_package_levels`, der Absatz „Offline-Paket für alle Stufen“, die Zeile `setup.level` (`paused`), die Zeile `t`/`Icon` (Namen), eine neue Zeile `resetShell`/`startStatus`, ein Satz unter „Schriften“ und 2 Zeilen Steuerwörter. Erlaubt.
- **`ui/shell/App.test.ts` (+6/−4) und `ui/e2e/frame.spec.ts` (+7/−4):** Änderungen nur in den Tests „without models …“, „the setup entry sits on top …“, „a failed download …“, „without the answer model …“, „rendered states …“, „after the setup …“ und „Ausgewogen while …“, alle in der Liste nach ADR 0178.
  - Geändert sind nur Bedienschritte („Weiter“, `/GB herunterladen$/`) und die Schrittnummer („Schritt 1 von 3“ bzw. „1/3“ statt 2, „Schritt 3 von 3 · \d+ %“ statt 2).
  - Die Schrittnummer kommt von L nach der Festlegung „Schritte der Einrichtung“.
  - Keine Zusicherung zu Hülle, Statusleiste oder Fortschritt ist abgeschwächt.

## Gegenproben (in `l1-copy`, je Datei danach aus dem Worktree zurückkopiert, Kopie danach wieder gleich dem Worktree)

| Nr | Regel | Bruch | Test | Ergebnis |
|---|---|---|---|---|
| M01b | L19 kein Download vor Zustimmung | `queueMicrotask(() => void download())` in ModelsStep | Setup „L19 step 2“ | rot |
| M02 | L20 Sperre | `blocked` immer false | „L20 all sizes known“ | rot |
| M03 | L20 keine Sperre bei unbekannter Größe | `blocked = tooLittle` | „L20 unknown size“ | rot |
| M04 | L21 Balken = progress | `aria-valuenow` +1 | „L21“ | rot |
| M41 | L21 Fortsetzen (Mock) | Teil-Dateien starten bei 0 | „L21“ | rot |
| M05 | L21 Fortsetzen (Anzeige der Hülle) | `done: partialBytes ?? 0` → `0` | L21 grün; Gesamtsuite: App.test „a resumed download …“ | rot (nicht durch L-Test) |
| M06 | L07 Abmelden erst nach Bestätigung | `remove()` in `ask()` | „L07 Abmelden asks“ | rot |
| M07 | L07 Zahl ohne Verschachtelte | `others = []` | „L07 the number …“ | rot |
| M08 | L14 „Rückgängig“ | `undo` nie gesetzt | „L14 L34 L35 …“ | rot |
| M09 | L14 ohne Nachfrage | `confirm()` vor `exclude` | „L14 L34 L35 …“ | rot |
| M10 | L16 keine Meldung | `role="alert"` an Fehlerzeile | „L16“ | rot |
| M11 | L32 kein HTML | `{@html row.name}` | „L32“ | rot |
| M12 | L26 beide Felder | nur geändertes Feld | „L26 a choice …“ | rot |
| M13 | L53(c) | Leeren beim Start entfernt | „L53 (a) … (c)“ | rot |
| M14 | L50 | `resetSetup()` entfernt | „L50 resetShell …“ | rot |
| M15 | L52 | Text zitiert `[2]` | „L52 …“ | rot |
| M16 | L57(b) | Rückkehr mit `[]` entfernt | „L57 (b)“ | rot |
| M17 | L49 alte Symbole | Pfad `plus` geändert | „L49 the twelve …“ | rot |
| M18 | L49 `stop` ohne Strich | `stroke-width={strokeWidth}` | „L49 …“ (2 Tests) | rot |
| M19 | L22 Weg auf Modulebene | `wayOf` immer `download` | „L22 the way is kept …“ | rot |
| M20 | L23 Frage | Bedingung `false` | „L23 without the base …“ | rot |
| M21 | L23/L57(e) | `cancelProvide`-Schleife entfernt | „L23 L57 (e)“ | rot |
| M22/M39 | L03 Abos enden | Aufräumen entfernt (library/settings) | „L03 …“ | rot/rot |
| M23 | L13 NFC/NFD | ohne `normalize` | „L13“ | rot |
| M24 | L51 Wort nicht gespeichert | `saved = question` | „L51 …“ (3) | rot |
| M25 | L54 Token | entfernt | „L54“ | rot |
| M26 | L53(h) | ohne 0/0-Ersatz | „L53 (h)“ (2) | rot |
| M27 | L53(e) | `paused` für alle Stufen | „L53 (e)“ | rot |
| M28b | L30 Doppelklick „Erneut versuchen“ | Sperre und `disabled` weg | unit „L30“ grün; e2e „L08“ | rot (e2e) |
| M29 | L09 `acknowledge(path)` | `acknowledge()` | „L09“ | **grün (Testlücke, K3)** |
| M30 | L15 | `contentHash: null` | „L15“ | rot |
| M31 | L35 | Ansage „angehalten“ entfernt | „L35“ | rot |
| M32 | L06 | `full` statt `normal` | „L06“ | rot |
| M33 | L28 | `normal` statt `full` | „L28“ | rot |
| M34 | L04 | `start` ≠ null | „L04 L05“ | rot |
| M35 | L18 | Knopf „Weiter“ statt „Trotzdem …“ | „L18 below …“ | rot |
| M36 | L24 | ohne `setup.complete()` | „L24 …“ | rot |
| M37 | L22 keine Schleife | Hauptknopf übernimmt dasselbe Paket | „L22 L23 damaged …“ | rot |
| M38 | L10 Ladezustand | zeigt „Noch keine Dokumente“ | „L01 …“ | rot |
| M40 | L12 Stufe | Stufe ignoriert | „L12“ | rot |

Hinweis zu G1 im BERICHT: Der dort genannte Bruch `$effect(() => void download())` erzeugt eine Endlosschleife (`effect_update_depth_exceeded`). Der Test wird nicht über die Zusicherung rot, Vitest hing bei mir. M01b belegt die Regel sauber.

## Prüfbefehle (in `ui/` der Kopie)

- **`pnpm install --frozen-lockfile`:** „Done in 4.2s“.
- **`pnpm lint`:** ESLint ohne Meldung, „All matched files use Prettier code style!“.
- **`pnpm check`:** „COMPLETED 427 FILES 0 ERRORS 0 WARNINGS 0 FILES_WITH_PROBLEMS“.
- **`pnpm test`** (Basis main: 16 Dateien, 252/252):
  - ohne Zusatzlast 2×: „Test Files 22 passed“, „Tests 370 passed (370)“, keine Warnungen;
  - unter Last 5×, davon 3× „1 failed | 369 passed“, siehe V1.
- **`pnpm build`:** „✓ built“, `index-*.js` 347,88 kB (gzip 107,59), 0 Warnungen.
- **`CI=1 pnpm e2e`:**
  - Lauf 1: „115 passed (5.9m)“;
  - Lauf 2 parallel zu Vitest-Läufen: „115 passed (6.2m)“;
  - nur L, `--repeat-each=3`, parallel zu Vitest: „132 passed (2.4m)“.

## Zeitabhängige Tests

- **L13** (Grenze 500 ms): Höchstwerte 136 (ohne Last), 273, 322, 285 und 320 ms (unter Last). In 5 Läufen nie über 300 ms bei Suche, „clear the search“ und Filter. Kein Fehlschlag.
- **„Rückgängig“ 10 s:** mit Fake-Timern (`UndoBar.test.ts`), in allen Läufen grün.
- **`shell/App.test.ts` „without models the setup opens …“ (Test der Ausnahme ADR 0178), siehe V1:**
  - Unter Last (e2e parallel zur Vitest-Gesamtsuite) 3 von 5 Läufen rot an `App.test.ts:112` `findByText("Alle Modelle sind bereit.")`, Standardzeit 1000 ms.
  - main unter gleicher Last 3 von 3 grün.
  - Ohne Last 10/10 grün (`--repeats=9`).
  - Laufzeit des Tests allein: main 590–640 ms, mit L 965–984 ms. Das liegt nah an der 1-s-Grenze.

## Sicherheit

- **Kein HTML aus Backend-Text:** Suche ohne Fund. Gegenprobe M11 ist rot. Test mit `<img onerror>`/`<script>` grün.
- **Keine Anfragen an fremde Ursprünge:** in allen L-Browser-Tests (Wächter) und in meinen eigenen Proben. Das Bundle enthält kein `eval` und kein `new Function`.
- **Keine Geheimnisse, Benutzer- oder Temp-Pfade** in Code, README oder BERICHT.
- **Ordnerwahl nur über `pick_folder` für den jeweiligen Zweck.** `provideFromPackage` lädt ohne Zustimmung nichts mehr (L57 b, Gegenprobe M16).

## Regressionen

- **Vitest:** main 252/252. Mit L 370/370. Die 252 bestehenden sind mit Ausnahme der 2 ersetzten Platzhaltertests von L weiter enthalten und grün. Einzige Auffälligkeit ist V1 unter Last.
- **Playwright:** 115/115 in beiden Gesamtläufen, darunter alle Tests von K und der Hülle.
- Vorab rote Tests auf main: keine.

## Bewertung der vom Bau genannten Abweichungen

1. **L13 mit Stub statt `addFile`+`sync`:** vertretbar. Gemessen wird dasselbe, nämlich Filter und Suche über 10.000 Datensätze im Browser. Der verlangte Weg braucht im Browser rund 27 min, weil sich der Takt des Mocks dort nicht setzen lässt. Der Änderungsantrag `?mock-tick` ist richtig adressiert. Kein FAIL.
2. **Konsolen-Wächter lässt den favicon-404 zu:** vertretbar, aber mit kleiner Lücke (K2). Fallen keine anderen Antworten ≥ 400 an, verwirft der Wächter *alle* Konsolenmeldungen „Failed to load resource“. Ein Netzfehler ohne Antwort (`net::ERR_*`) auf demselben Ursprung bliebe so unbemerkt.
3. **`testkit.ts` als Testdatei:** vertretbar. Kein App-Code importiert es (das prüft „L50 only tests call resetShell“). Importe gehen nur über `$api`/`$shell`.
4. **`offline_package_levels` bei jeder Paketwahl:** vertretbar. Die Liste wird auch für die Regel aus L23 gebraucht („beendet laufende Downloads der Stufen, die das Paket enthält“). Der Aufruf liest nur. Dem Wortlaut („direkt nur für die Frage“) entspricht er nicht ganz, siehe Offene Frage 3.

## Blocker

- Keine.

## Vorschläge

- **V1 (vor dem Merge empfohlen):** `App.test.ts` „without models …“ wackelt mit L unter Last (3/5 rot, main 0/3). Die Ursache ist das langsamere Rendern der echten Einrichtung während des Downloads: der Test braucht allein rund 970 ms bei 1000 ms Standardzeit von `findByText`. Zwei Wege:
  - im Test nach ADR 0178 ein längeres `{ timeout }` an diesem Schritt, was keine Zusicherung abschwächt;
  - oder das Rendern von `ModelsStep` je `model_progress` entlasten, etwa die Maps `missing`/`done` und `modelState` nicht je Ereignis neu bilden.

  Ob das als Blocker zählt, entscheidet der Projektmanager (in ui-chat galt ein wackelnder Test als Blocker). Hier tritt es nur unter paralleler Zusatzlast auf.
- **V2:** Tests für den Doppelklick auf „Abmelden“ und „Integrität prüfen“ ergänzen (L30 nennt beide). Die Sperren im Code sind vorhanden. Die Browser-Probe ergibt 1× `remove_folder`. Bei der Integritätsprüfung endet `sync` im Mock nach rund 7 ms, ein Doppelklick lässt sich dort nicht als gleichzeitig belegen.

## Kleinigkeiten

- **K1 (Mock):** `run` speichert jede Frage jetzt getrimmt, auch ohne die neuen Steuerwörter. Gleiche Probe gegen die gespeicherte Frage:
  - main speichert „  Wie oft …  “, L speichert „Wie oft …“;
  - eine Frage nur aus „mock:markdown“ wird weiter mit dem Wort gespeichert (`|| question`).

  In der Oberfläche ist das nicht sichtbar, weil K vor `ask` trimmt. Es weicht aber von „ohne die beiden Wörter wie vorher“ ab. Vorschlag: nur ersetzen, wenn ein festes Steuerwort vorkommt.
- **K2:** Konsolen-Wächter in `library/e2e/checks.ts` und `settings/e2e/checks.ts` (siehe Abweichung 2). Besser `requestfailed` mitprotokollieren oder die URL der Konsolenmeldung abgleichen.
- **K3:** Testlücke L09: `acknowledge()` ohne Pfad bleibt grün (M29). Ein Test mit 2 entfernten Ausschlüssen würde es belegen.
- **K4:** Der L21-Test erfasst einen Neustart der Anzeige bei 0 in der Hülle nicht (M05). Abgesichert ist das durch den Hüllentest „a resumed download starts at the bytes it had …“. Der README-Eintrag „Fortsetzen statt Neubeginn“ belegt nur den Bruch im Mock.
- **K5:** Eine Datei mit `failed { kind: "cancelled" }` erschiene unter „Fehlgeschlagen“, mit dem Text „Das Einlesen wurde unterbrochen …“. Nach dem Vertrag kommt das kaum vor; L29 sagt „`cancelled` wird nie als Fehler gezeigt“.
- **K6:** L35: Das Ende von „Integrität prüfen“ wird nur bei Erfolg angesagt, nicht nach Abbruch oder Fehler. Die Schlüssel `settings.package.announce.done/failed` sind unbenutzt. Die Überschrift „Download unterbrochen“ steht auch über dem Fehler beim Kopieren eines Pakets.
- **K7:** `UndoBar` wird mit `role="status"` samt Inhalt neu eingefügt. Manche Bildschirmleser sagen frisch eingefügte Live-Regionen nicht an, eine dauerhaft vorhandene Region wäre robuster. Nicht mit Bildschirmleser geprüft.
- **K8:** BERICHT G1, siehe oben (Bruch per `$effect` hängt, statt rot zu werden).

## Nicht geprüft

- Desktop-App (CSP in Tauri) und `cargo test --workspace`. Es gibt keine Rust-Änderung, also kein Lauf.
- Bildschirmleser (NVDA/Narrator), echte Windows-Skalierung 150 %, `forced-colors`, Touch, macOS.
- Nativer Ordnerdialog, echte Downloads und echte Offline-Pakete (nur Mock).
- Kontrast habe ich nur über die e2e-Messung des Baus und durch Ansehen der Bilder bewertet, nicht pixelgenau selbst gemessen.

## Offene Fragen

1. V1: Blocker oder Vorschlag? Der Test wackelt nur unter paralleler Zusatzlast.
2. L24 sagt für `offline-installed` „Schritt 3 ist offen“. Die Kachel zeigt „aktuell“, nach L17 ein eigener Zustand. Gemeint ist wohl „noch zu tun und angezeigt“, dann passt die Umsetzung. Bei wörtlicher Lesart müsste die Kachel „offen“ zeigen.
3. Contract „`offline_package_levels` direkt nur für die Frage“: L ruft es bei jeder Paketwahl, auch bei bereiter Grundausstattung, weil die Liste für das Beenden laufender Downloads gebraucht wird. Ist das im Sinne von ADR 0181?
