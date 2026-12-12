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

---

## Zweiter Durchgang (2026-12-11)

- Datum: 2026-12-11
- Commit/Bereich: Worktree `paket-l-ui-library`, Basis `bb7257b`, nicht committet (19 geänderte, 38 neue Dateien; 57 Einträge in `git status`)
- Spezifikation: `docs/abnahme-ui-library.md`, Fassung 3 (L01 bis L57)
- Gesamtergebnis: **PASS**. Kein Kriterium ist FAIL.
- Einschränkungen:
  - L33: Desktop-App NICHT TESTBAR.
  - L45: `cargo test --workspace` nicht ausgeführt.
  - V1 ist für den genannten Test erledigt. Unter starker künstlicher Last bleibt eine Restbeobachtung in `App.test.ts` (N1), die sich L nicht nachweisen lässt.

**Arbeitsweise:**
- Alle Läufe fanden in eigenen Kopien statt: Kopie des Worktrees, zweite und dritte Kopie für Gegenproben und Vergleiche, Basis per `git archive bb7257b`.
- Im Worktree habe ich nur `git diff`/`status` lesend ausgeführt.
- Prüfsumme vorher und nachher über 580 Dateien: byte-gleich. Das Haupt-Repo ist sauber.
- Die Kopien habe ich am Ende gelöscht.

### Kriterien

| ID | Urteil | Beleg |
|---|---|---|
| L01 | PASS | „L01 …“ in `boundaries.test.ts` und `Library.test.ts` grün. „the library gets the full width …“ unverändert grün (375/375). Bilder: Einrichtung höchstens 900 px |
| L02 | PASS | `pnpm lint` ohne Meldung. „L02 L50 …“ grün in beiden Bereichen |
| L03 | PASS | „L03 …“ in beiden Bereichen grün. Gegenproben aus Durchgang 1 (M22/M39). Diff an Befehlen unverändert |
| L04 | PASS | Tests „L04 …“ in beiden Bereichen grün |
| L05 | PASS | Tests „L05 …“ grün |
| L06 | PASS | Unit- und e2e-Test „L06“ grün |
| L07 | PASS | Gegenprobe R05 (erster Knopf ruft `remove_folder`) und R06 (Zahl mit Verschachtelten) → beide rot |
| L08 | PASS | „L08 …“ und „L08 L29 …“ grün, e2e „L08“ in 21 Läufen grün |
| L09 | PASS | Testlücke aus Durchgang 1 geschlossen: Gegenprobe P06 (`acknowledge()` ohne Pfad) → „L09 two removed exclusions …“ rot |
| L10 | PASS | „L10 …“ grün |
| L11 | PASS | „L11 …“ grün |
| L12 | PASS | „L12 …“ grün |
| L13 | PASS | „L13 …“ grün. Messung: höchstens 291 ms in 20 Läufen unter Last, 119 ms ohne Last. Lücke zu NFD in den Daten siehe N3 |
| L14 | PASS | Gegenprobe R07 (keine Zeile „Rückgängig“) und R08 (Nachfrage vor `exclude`) → beide rot |
| L15 | PASS | „L15 …“ grün |
| L16 | PASS | Gegenprobe R09 (`role="alert"` an der Fehlerzeile) → rot |
| L17 | PASS | „L17 …“ grün. Bilder: „Schritt 3 von 3“, Kacheln |
| L18 | PASS | „L18 …“ grün |
| L19 | PASS | Gegenprobe P14 (`queueMicrotask(() => void download())` beim Einbinden) → „L19 step 2 …“ rot |
| L20 | PASS | Gegenprobe R01 (`blocked` immer false) und R02 (`blocked = tooLittle`) → beide rot |
| L21 | PASS | Gegenprobe R03 (`aria-valuenow` + 1) und R04 (Mock beginnt Teil-Dateien bei 0) → beide rot. Bild „Angehalten bei 1 %“ |
| L22 | PASS | 7 Tests „L22 …“ grün, e2e für 4 Szenarien grün. Gegenprobe S07 (`wayOf` immer `download`) → rot |
| L23 | PASS | Gegenprobe S05 (`cancelProvide` vor dem Paket entfernt) → „L23 L57 (e)“ rot. e2e `package-without-thorough` grün |
| L24 | PASS | „L24 …“ grün. Kachel 3 „aktuell“ bei `offline-installed` bleibt laut Entscheidung des Projektmanagers |
| L25 | PASS | „L25 …“ grün |
| L26 | PASS | Gegenprobe R11 (nur das geänderte Feld) → rot |
| L27 | PASS | „L27 …“ grün |
| L28 | PASS | „L28 …“ grün |
| L29 | PASS | „L29 …“ grün. K5 erledigt: Gegenproben P07 (`isFailed` ohne Ausnahme) und P08 (Ordner mit `cancelled` als Fehler) → beide rot |
| L30 | PASS | V2 erledigt: P01–P04 rot. Wächter in 115 + 20×44 Browser-Tests ohne Fund, eigene Probe des Wächters siehe K2 |
| L31 | PASS | „L31 …“ in beiden Bereichen grün |
| L32 | PASS | Gegenprobe R10 (`{@html row.name}`) → rot |
| L33 | PASS (Bundle/Browser), Desktop-App NICHT TESTBAR | Prüfwerte siehe unten. Kein Fremdursprung im Wächter. App nicht gebaut |
| L34 | PASS | „L34 …“ und „L14 L34 L35 …“ grün |
| L35 | PASS | K6/K7 umgesetzt: P09, P11, P13 rot. Lücke P10 siehe N2 |
| L36 | PASS | e2e-Matrix (3 Breiten × hell/dunkel × de/en) grün. Probe E: Filterknopf ≥ 44 px |
| L37 | PASS | „L37 L54 …“ grün in beiden Bereichen |
| L38 | PASS | e2e-Matrix grün. Bilder 560 px dunkel/en und 1440 px hell/de angesehen, nichts abgeschnitten |
| L39 | PASS | Eigene Prüfung: library 113/113 und settings 154/154 gleiche Schlüssel, keine leeren, keine ungenutzten. „L39 …“ und `shell/i18n.test.ts` grün |
| L40 | PASS | Jede ID L03–L32 hat einen Komponententest. READMEs um die neuen Tests ergänzt |
| L41 | PASS | 44 Browser-Tests von L, alle verlangten Abläufe vorhanden |
| L42 | PASS | Alle 10 Pflichtregeln selbst gebrochen, alle 10 Tests rot (R01–R11, P14) |
| L43 | PASS | Siehe „Umfang“ |
| L44 | PASS | `package.json`/`pnpm-lock.yaml` unverändert. `pnpm install --frozen-lockfile` → „Done“ |
| L45 | PASS (UI), cargo NICHT TESTBAR | Zahlen unten. Kein Rust, kein `bindings.ts`, kein `app/` im Diff |
| L46 | PASS | Beide READMEs mit allen Abschnitten. Nacharbeit dort eingetragen |
| L47 | PASS | 60 geänderte/neue Dateien: kein BOM, kein CR, gültiges UTF-8. Keine Benutzer- oder Temp-Pfade, keine Werkzeughinweise, keine fremden URLs in geänderten Zeilen |
| L48 | PASS | BERICHT mit Abschnitt „Nacharbeit nach dem ersten Prüfdurchgang“. Zahlen bestätigt (375 Tests, 115 e2e). K4 dort nicht erwähnt |
| L49 | PASS | „L49 …“ grün. Bilder 16/20 px hell/dunkel neu erzeugt und angesehen: alle 10 erkennbar, `more` drei Punkte, `stop` gefüllt (`arrow`/`send` fast gleich, von K vorgegeben) |
| L50 | PASS | Gegenprobe S03 (ohne `resetSetup`) → rot |
| L51 | PASS | „L51 …“ grün. K1 erledigt: P05 (immer `trim()`) → „L55 without a word …“ rot |
| L52 | PASS | Gegenprobe S04 (Text zitiert auch `[2]`) → rot |
| L53 | PASS | Gegenprobe S02 (`paused` beim neuen `provide` nicht geleert) → „L53 (a) … (c)“ rot |
| L54 | PASS | „L54 …“ grün. Token und Kommentar im Diff |
| L55 | PASS | `git diff bb7257b -- ui/chat` leer. `mock.test.ts` nur Zusätze (+139/−0). Alle K-Tests grün (Ausreißer KC20 siehe N1) |
| L56 | PASS | Siehe „Umfang“ |
| L57 | PASS | Gegenprobe S01 (Prüfung entfernt) → „L57 (b)“ rot. Die 5 bestehenden Aufrufer grün |

### Stand V1, V2, K1–K8, L09

- **V1 erledigt (für den genannten Test), mit Restbeobachtung N1.**
  - `ModelsStep` liest nur abgeleitete Grundwerte, `FolderStep` hält die Zustimmung abgeleitet. Dazu ein Zeitlimit von 5 s am Warteschritt „Alle Modelle sind bereit.“. Das liegt im Test der Ausnahme nach ADR 0178 und schwächt keine Zusicherung ab.
  - Last: 12 Rechen-Threads, dazu parallel die Browser-Tests von L in Schleife und weitere Vitest-Läufe.
  - „without models …“ war in **0 von 72** Läufen mit L rot, auch in **0 von 15** Läufen mit zurückgenommenem Zeitlimit.
  - Unter Last ist der Test aber weiter etwa doppelt so langsam wie auf der Basis:

    | Variante | Median | Höchstwert |
    |---|---|---|
    | L wie gebaut | 779 ms | 2.264 ms |
    | L ohne Zeitlimit | 780 ms | 987 ms |
    | Basis | 388 ms | 552 ms |

  - Das Zeitlimit ist also die Reserve für Spitzen.
- **V2 erledigt.** Tests für den Doppelklick auf „Abmelden“ und „Integrität prüfen“ mit zurückgehaltenem Befehl sind vorhanden.
  - P01: nur die Sperre in `remove` entfernt (`disabled` bleibt) → rot.
  - P02: Sperre und `disabled` entfernt → rot.
  - P03: Sperre in `integrity.start` entfernt → rot.
  - P04: Sperre und `disabled` entfernt → rot.
- **K1 erledigt.** P05 → rot.
- **K2 erledigt.** Eigene Proben mit dem Wächter aus `library/e2e/checks.ts`:
  - Echte 404 am eigenen Ursprung → Test rot, Antwort und Konsolenmeldung mit Adresse.
  - Abgebrochene Anfrage am eigenen Ursprung (`net::ERR_FAILED`) → rot.
  - `console.error` → rot.
  - Eine Probe mit `/zz-missing.png` und `Accept: */*` war ungültig: Der Dev-Server liefert dort per Rückfall 200.
- **K3/L09 erledigt.** P06 → rot.
- **K4 nicht bearbeitet und im BERICHT nicht erwähnt.** Weiter abgesichert durch den Hüllentest: Gegenprobe M05 (`done: 0` statt `partialBytes`) lässt „L21“ grün und macht „a resumed download starts at the bytes it had …“ rot.
- **K5 erledigt.** P07/P08 → rot.
- **K6 erledigt.**
  - Ende der Integritätsprüfung nach Abbruch: P09 → rot.
  - Ansage nach gescheiterter Übernahme eines Pakets: P11 → rot.
  - Überschrift „Übernahme unterbrochen“: P12 → 3 Tests rot.
  - Die Ansage nach einer gescheiterten Integritätsprüfung ist ungetestet, siehe N2.
- **K7 erledigt.** Dauerhafte Live-Region in der Bibliothek: P13 (Region leer) → „L14 L34 L35 …“ rot.
- **K8 erledigt.** G1 im BERICHT ist jetzt der Bruch mit `queueMicrotask`. P14 → rot, kein Hängen.

### Gegenproben (in der zweiten Kopie, danach per Git zurückgesetzt)

| Nr | Regel | Bruch | Ergebnis |
|---|---|---|---|
| P01/P02 | L30 Abmelden einmal | Sperre (und `disabled`) weg | rot / rot |
| P03/P04 | L30 Integrität einmal | Sperre (und `disabled`) weg | rot / rot |
| P05 | K1 | immer `trim()` | rot |
| P06 | L09 | `acknowledge()` ohne Pfad | rot |
| P07/P08 | L29 `cancelled` | Datei bzw. Ordner als Fehler | rot / rot |
| P09 | L35 Ende Integrität | Ansage nur bei Erfolg | rot |
| P10 | L35 Ende Integrität bei Fehler | nur Fehlerzweig der Ansage weg | **grün (Lücke N2)** |
| P11 | L35 Paket gescheitert | Ansage weg | rot |
| P12 | K6 Überschrift | immer „Download unterbrochen“ | rot (3 Tests) |
| P13 | L35 „Rückgängig“ | Live-Region leer | rot |
| P14 | L19 | Download beim Einbinden | rot |
| R01/R02 | L20 | `blocked` false / `= tooLittle` | rot / rot |
| R03/R04 | L21 | Balken + 1 / Teil-Datei ab 0 | rot / rot |
| R05/R06 | L07 | sofort `remove_folder` / Zahl mit Verschachtelten | rot / rot |
| R07/R08 | L14 | kein „Rückgängig“ / Nachfrage | rot / rot |
| R09 | L16 | `role="alert"` | rot |
| R10 | L32 | `{@html}` | rot |
| R11 | L26 | nur ein Feld | rot |
| S01 | L57 (b) | Prüfung entfernt | rot |
| S02 | L53 (c) | `paused` bleibt | rot |
| S03 | L50 | ohne `resetSetup` | rot |
| S04 | L52 | zitiert `[2]` | rot |
| S05 | L23/L57 (e) | `cancelProvide` vorher entfernt | rot |
| S06 | L13 NFC | `normalize` nur auf Seite der Daten entfernt | **grün (Lücke N3)** |
| S07 | L22 Weg | `wayOf` immer `download` | rot |
| M05 | K4 | Hülle zählt Teil-Datei nicht | L21 grün, Hüllentest rot |
| V1-C | V1 | Zeitlimit 5 s zurückgenommen, 15 Läufe unter Last | 0/15 rot für „without models …“ |

### Prüfbefehle (in `ui/` der Kopie)

- **`pnpm install --frozen-lockfile`:** „Done in 3.6s“.
- **`pnpm lint`:** ESLint ohne Meldung, „All matched files use Prettier code style!“.
- **`pnpm check`:** „COMPLETED 427 FILES 0 ERRORS 0 WARNINGS 0 FILES_WITH_PROBLEMS“.
- **`pnpm test` ohne Last:** „Test Files 22 passed (22)“, „Tests 375 passed (375)“, keine Warnung.
  - Davon L-Dateien (`library settings shell/extensions.test.ts api/mock/mock.test.ts`): 158.
  - Shell 78, chat+api 195.
- **`pnpm build`:** „✓ built“, `index-*.js` 348,56 kB (gzip 107,75), 0 Warnungen.
  - `eval(` 0, `new Function` 0, `insertAdjacentHTML` 0, `outerHTML` 0.
  - `innerHTML` 2 (Laufzeit von Svelte).
  - Ein `<script type=module src>`.
- **`CI=1 pnpm e2e` ohne Last:** „115 passed (5.8m)“. `frame.spec.ts:330` war nicht rot, keine Wiederholung nötig.
- **Browser-Tests von L unter Last:** 20 Läufe, jeder „44 passed“.
- **Vitest unter Last** (Zahlen zu V1):
  - `App.test.ts library settings`: 20 Läufe, 19 grün, 1 rot (Lauf 7, siehe N1).
  - Verschränkt nur `App.test.ts`:
    - L: 15/15 grün.
    - Basis: 14/14 grün (ein Basislauf ohne Testdaten nicht gezählt).
    - L ohne Zeitlimit: 14/15 grün (1 rot, siehe N1).
    - Dazu 4 weitere L-Läufe: 4/4 grün.
  - Gesamtsuite: 12 Läufe, 11/12 grün (1 rot: K-Test KC20, siehe N1).
  - Verschränkt ohne Lastgenerator, mit Browser-Schleife: Basis 6/6, L 6/6 grün (375/375).
  - Library- und Settings-Tests: in allen 38 Läufen, die sie enthielten, ohne Fehlschlag.

### Umfang (L43, L56, zeilenweise gegen `git diff bb7257b` und unversionierte Dateien)

- `git diff bb7257b --stat` über `ui/chat`, `app`, `kb-core`, `ui/scripts`, `ui/package.json`, `ui/pnpm-lock.yaml`, die Konfigurationsdateien, `ui/viewer`, `ui/api/{bindings,backend,tauri,index}.ts`, `.github`, `docs`, `Cargo.*` ist leer.
- Außerhalb von `ui/library/` und `ui/settings/` sind nur diese Dateien geändert oder neu: `ui/README.md`, `ui/api/mock/{data,index,mock.test}.ts`, `ui/e2e/frame.spec.ts`, `ui/shell/{App.test.ts,Icon.svelte,index.ts,setup.svelte.ts,tokens.css}` sowie neu `ui/shell/{extensions.test.ts,reset.ts}`.
- `Icon.svelte`, `index.ts`, `reset.ts`, `tokens.css`, `setup.svelte.ts` (`paused` in Variable, Typ, `level()`, `refresh`, `provide`, `cancelProvide`, `resetSetup`; `provideFromPackage` mit Kommentar), `mock/index.ts` und `data.ts`: Zeile für Zeile innerhalb der Ausnahme. Gegenüber Durchgang 1 ist nur der Satz für die gespeicherte Frage in `run` neu (K1).
- `ui/README.md`: Nach dem Wortdiff genau die erlaubten Stellen, nämlich:
  - Zeile `offline_package_levels`;
  - Absatz „Offline-Paket für alle Stufen“;
  - Zeile `setup.level` mit `paused`;
  - Zeile `t`/`Icon`;
  - neue Zeile `resetShell`/`startStatus`;
  - Satz unter „Schriften“;
  - zwei Zeilen Steuerwörter.
- `App.test.ts` (+8/−5) und `frame.spec.ts` (+7/−4): Änderungen nur in Tests der Ausnahme nach ADR 0178.
  - Neu gegenüber Durchgang 1 ist nur das Zeitlimit `{ timeout: 5000 }` mit Kommentar am Warteschritt in „without models …“. Die Zusicherung bleibt.

### Neue Befunde

- **N1 (Restbeobachtung zu V1, kein Blocker):**
  - Unter starker künstlicher Last war `App.test.ts` in 2 von 72 Läufen mit L-Code rot, auf der Basis in 0 von 20.
    - Lauf 7: „a failed download shows in the status bar …“ (3,2 s) und „a download after an earlier one … (S08)“ (Testzeit 5 s überschritten, 5,2 s).
    - Ein Lauf der Variante ohne Zeitlimit: „a failed download …“ (1,2 s).
  - Beide Male hing das System: Im selben Lauf brauchten andere Tests 4,4 s bzw. 5,2 s.
  - Die Medianzeiten dieser beiden Tests sind in L nicht höher als auf der Basis (233 zu 234 ms, 885 zu 972 ms).
  - Statistisch ist das nicht L zuzuordnen.
  - Vorschlag: „a failed download …“ ist ein von L geänderter Test der Ausnahme und wartet nach den zusätzlichen Schritten mit der Standardzeit von 1 s. Dort wäre dasselbe Zeitlimit wie bei V1 vertretbar.
  - Zusätzlich war einmal der K-Test `chat/Chat.test.ts` „KC20 …“ unter Last rot (1 von 18 Gesamtläufen). `ui/chat` ist unverändert, Basis 0 von 6. Nicht L zuzuordnen.
- **N2 (Testlücke L35):** Die Ansage nach einer *gescheiterten* Integritätsprüfung ist ungetestet (P10 grün). Der Code ist vorhanden (`Integrity.svelte`).
- **N3 (Testlücke L13):** Kein Test hat NFD in den Daten. Die Tests suchen nur mit NFD in der Anfrage. Eine eigene Probe mit NFD im Pfad und Anfrage in NFC findet den Eintrag, das Verhalten stimmt also. S06 bleibt aber grün.
- **N4 (Testlücke, Verhalten geprüft):** „weitere zeigen“ ist in keinem Test von L belegt. Die Begrenzung liegt bei 100 Zeilen je Gruppe ohne Suche und rund 300 mit Suche. Sie steht in `library/README.md` unter „Bekannte Grenzen“ und ist das Mittel für L13. Eigene Browser-Probe: 250 Dokumente in einer offenen Gruppe → 100, nach „150 weitere Dokumente zeigen“ 200, nach „50 weitere …“ 250, danach kein Knopf mehr.
- **N5:** K4 fehlt im Abschnitt „Nacharbeit“ des BERICHT (siehe oben, inhaltlich unverändert abgesichert).

### Nicht geprüft

- Desktop-App mit CSP und `cargo test --workspace`. Der Diff enthält kein Rust, kein `bindings.ts` und kein `app/`.
- Bildschirmleser: Die Live-Regionen sind nur im DOM geprüft.
- Echte Skalierung 150 %, `forced-colors`, Touch, macOS.
- Nativer Ordnerdialog, echte Downloads und Pakete.
- Kontrast nur über die e2e-Messung und durch Ansehen der Bilder.
- Die Ursache für das Zurücknehmen der Änderungen in den Komponenten zu V1: Der Stand vor der Nacharbeit liegt nicht vor. Geprüft ist nur das Zurücknehmen des Zeitlimits (V1-C).

---

## Dritter Durchgang (2026-12-11)

- Bereich: Worktree `paket-l-ui-library`, Basis `bb7257b`, nicht committet. Geprüft ist nur die Nacharbeit zu den Befunden N1 bis N5 aus dem zweiten Durchgang.
- Gesamtergebnis: **PASS**. N1 bis N5 sind erledigt, der Programmcode ist unverändert, und alle Gegenproben sind rot.
- Arbeitsweise:
  - Alle Läufe fanden in eigenen Kopien statt; die Kopien sind danach gelöscht.
  - Im Worktree habe ich nur lesend gearbeitet: seit Beginn dieses Durchgangs keine Datei mit neuerer Änderungszeit, `git status` weiter 57 Einträge.
  - Im Haupt-Repo ist nur `docs/pruefung/ui-library.md` geändert. Das stammt vom Anhängen der Prüfberichte, nicht von mir.

### Umfang der Nacharbeit (Vergleich mit dem Stand aus Durchgang 2)

- **Seit Durchgang 2 geänderte Dateien** (nach Änderungszeit):
  - die Testdateien `ui/shell/App.test.ts`, `ui/library/Library.test.ts` und `ui/settings/Settings.test.ts`;
  - die Doku `ui/library/BERICHT.md`, `ui/library/README.md` und `ui/settings/README.md`;
  - dazu `ui/library/DocumentList.svelte`, `ui/library/model.ts` und `ui/settings/Integrity.svelte`, bei denen sich nur die Änderungszeit geändert hat (vermutlich durch die zurückgesetzten Gegenproben Q1 bis Q5).
- **Belege, dass kein Programmcode geändert ist:**
  - Der Build ergibt dieselben Bundle-Dateien wie in Durchgang 2, Hash im Namen gleich: `index-DDTJQGhy.js` (348,56 kB) und `index-CDZ9bvaW.css` (61,42 kB).
  - Die drei Komponenten haben dieselben Zeilenzahlen (347, 248, 129).
  - Die Diff-Zahlen aller versionierten Komponenten sind gleich (`Library.svelte` 595, `Settings.svelte` 220, `Setup.svelte` 221, `setup.svelte.ts` 53, Sprachdateien 149/186).
- **Zuwachs gegenüber Durchgang 2:**
  - `Library.test.ts`: +49 Zeilen.
  - `Settings.test.ts`: +25 Zeilen.
  - `App.test.ts`: +7/−1, nur der Hunk in „a failed download shows in the status bar and leads to the setup“.

### Stand N1–N5

- **N1 erledigt.** Das Warten auf den Knopf „Modell-Download unterbrochen“ hat jetzt `{ timeout: 5000 }` und einen Kommentar. Beide Zusicherungen bleiben unverändert: Der Knopf erscheint in der Statusleiste, und `setup.downloadError.kind` ist `network`. Die Änderung liegt in einem Test der Ausnahme nach ADR 0178.
- **N2 erledigt.** Der neue Test „L28 L35 a failed check: sentence with details, and its end is announced“ prüft:
  - den sichtbaren Satz;
  - die Ansage in der Region `role="status"` der Prüfung;
  - den technischen Text hinter „Details“;
  - dass der Knopf danach wieder bedienbar ist.
- **N3 erledigt.** Der neue Test „L13 names and paths in NFD are found by a search in NFC“ hat NFD in den Daten: „Grüße“ im Namen, „März“ im Pfad. Er sucht in NFC und mit anderer Groß- und Kleinschreibung und erwartet je genau eine Zeile.
- **N4 erledigt.** Der neue Test „L13 a large group shows 100 rows; „weitere zeigen“ adds 100 at a time until all are there“ prüft 250 Dokumente in einer Gruppe:
  - erst 100 Zeilen und „150 weitere Dokumente zeigen“;
  - nach dem Klick 200 Zeilen und „50 weitere …“;
  - danach 250 Zeilen und kein Knopf mehr, die letzte Datei ist sichtbar.
- **N5 erledigt.**
  - Der BERICHT trägt K4 unter „Nacharbeit nach dem ersten Prüfdurchgang“ nach (kein Code geändert, abgesichert über den Hüllentest) und hat einen neuen Abschnitt „Nacharbeit nach dem zweiten Prüfdurchgang“ mit N1 bis N5, den Gegenproben Q1 bis Q5 und den Zahlen.
  - In den READMEs stehen die neuen Tests in der Zuordnung (L13, L35) und in den Gegenproben.
  - Kleinigkeit: Die Kürzel N1 bis N7 benennen im BERICHT schon die Gegenproben des Baus aus der ersten Nacharbeit. Jetzt stehen N1 bis N5 dort ein zweites Mal für die Befunde der Prüfung. Das ist inhaltlich richtig, kann aber verwechselt werden.

### Gegenproben (in der Kopie, danach per Git zurückgesetzt)

| Nr | Regel | Bruch | Ergebnis |
|---|---|---|---|
| P10 | L35, Ende der Prüfung nach Fehler | nur den Fehlerzweig der Ansage in `Integrity.svelte` entfernt | rot: „L28 L35 a failed check …“ (vorher grün) |
| S06 | L13, NFD in den Daten | `normalize("NFC")` nur im Suchtext der Zeile (`model.ts`) entfernt | rot: „L13 names and paths in NFD …“ (vorher grün) |
| S06b | L13, Pfadschlüssel und Suchtext | `normalize("NFC")` an beiden Stellen in `model.ts` entfernt | rot: 2 Tests („L13 names and paths in NFD …“, `model.test.ts` „paths compare …“) |
| W1 | „weitere zeigen“ lädt nach | Klick erhöht die Zahl der Zeilen nicht | rot: „L13 a large group …“ (100 statt 200 Zeilen) |
| W2 | „weitere zeigen“ vorhanden | Knopf nie gezeigt | rot: „L13 a large group …“ |

### Zahlen (in `ui/` der Kopie)

- **`pnpm lint`:** ESLint ohne Meldung, „All matched files use Prettier code style!“.
- **`pnpm check`:** „COMPLETED 427 FILES 0 ERRORS 0 WARNINGS 0 FILES_WITH_PROBLEMS“.
- **`pnpm test`:** „Test Files 22 passed (22)“, „Tests 378 passed (378)“, keine Warnung. Das bestätigt die Angabe des Baus.
- **`pnpm build`:** wie oben, Bundle gleich Durchgang 2.
- **Unter Last** (wie in Durchgang 2: 12 Rechen-Threads, die Browser-Tests von L in Schleife, dazu ein zweiter Vitest-Strom):
  - `App.test.ts` mit library und settings: **20 von 20 Läufen grün** (149/149).
  - Zusätzlich `App.test.ts` allein: **19 von 19 grün**.
  - Browser-Tests von L im selben Zeitraum: 4 Läufe, jeder „44 passed“.
- **Laufzeiten unter Last** (alle 39 Läufe ohne Fehlschlag):

  | Test | Median | Höchstwert |
  |---|---|---|
  | „a failed download …“ | 334 bzw. 248 ms | 755 ms |
  | „without models …“ | 1.059 bzw. 776 ms | 1.727 ms |

### Nicht geprüft

- Den vollen e2e-Lauf habe ich nicht wiederholt. Er ist durch die Nacharbeit nicht berührt: Es gibt keine Änderung an e2e-Dateien oder Programmcode, und das Bundle ist gleich.
- Desktop-App und `cargo test --workspace` wie in den Durchgängen vorher nicht geprüft.
