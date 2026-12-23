# Bericht Paket L: Bibliothek, Ersteinrichtung, Einstellungen

Stand 2026-12-05, gebaut gegen `docs/abnahme-ui-library.md`, Fassung 3 (L01 bis L57), auf dem Stand von `main` bb7257b (kb-core Fassung 11 zusammengeführt). Das Dokument nennt noch 564a343; die zwölf Testnamen der Ausnahme nach ADR 0178 bestehen auf bb7257b unverändert (geprüft mit `grep` in `ui/shell/App.test.ts` und `ui/e2e/frame.spec.ts`). Die in L57 genannten Zeilen (`App.test.ts:610`, `:761`, `:1030`, `frame.spec.ts:553`, `progress.model.test.ts:352`, `setup.svelte.ts:484-497`, `mock/index.ts:1062-1063`, `:1307-1312`, `:1388-1398`) stimmen auf bb7257b.

## Was gebaut wurde

- **`ui/library`**: Bibliothek „Stand und Liste“. Links Ordnerkarten (Zustand mit Wort und Zeichen, „Liest ein: x von y Dateien“ mit Balken, Warnkarte bei nicht erreichbarem Ordner mit Kategoriesatz, „Details“ und „Erneut prüfen“, „Unterordner ausschließen …“, „Abmelden“ mit Nachfrage in der Karte), „Fehlgeschlagen (n)“ mit einem „Erneut versuchen“, „Ausgeschlossen (n)“ mit „Wieder aufnehmen“ und den Hinweisen auf entfernte Ausschlüsse. Rechts eine Liste aller Dokumente mit Suche, Filtern und Gruppen nach Ordner und Unterordner, Zeilenmenü „…“, „Rückgängig“ nach dem Ausschließen. Leere Bibliothek mit Erklärung, Ladezustand ohne „keine Dokumente“.
- **`ui/settings`**: Einrichtung in drei Schritten (Rechner mit Warnkarte unter der Mindestanforderung, Modelle mit Zustimmung, Platzprüfung nach ADR 0179, Fortschritt, Anhalten und Fortsetzen über `paused` der Hülle, Fehlertexte je Kategorie nach L22, Offline-Paket mit Frage vor dem Nachladen nach ADR 0181, erster Ordner, „Fertig, zur Bibliothek“) und Einstellungen („Darstellung“ mit Sprache und Farbschema, „Erweitert“ mit Rechner, Stufen nur zur Anzeige, Modellordner, Offline-Paket, „Integrität prüfen“).
- **Erweiterungen der Hülle (ADR 0148, 0182, 0184)**: zehn Symbole in `Icon`, `resetShell()` und `startStatus()` über `$shell`, `setup.level(level).paused`, `setup.provideFromPackage` kopiert ohne Zustimmung nur, Token `--font-mono`, Steuerwörter `mock:markdown` und `mock:citation-gap` im Mock-Backend, Doku in `ui/README.md`.

Aufbau, Zustände im Mock-Backend, Zuordnung Kriterium zu Test und Gegenproben je Verzeichnis: `ui/library/README.md`, `ui/settings/README.md`. Die Kriterien der Hülle (L49 bis L57) ordnet der Abschnitt „Änderungen außerhalb“ unten zu.

## Nacharbeit nach dem ersten Prüfdurchgang

Bezug: `docs/pruefung/ui-library.md`, erster Durchgang (PASS mit Nacharbeit). Entscheidungen des Projektmanagers: V1 als Blocker behandeln; Kachel 3 „aktuell“ bei `offline-installed` bleibt; `offline_package_levels` bei jeder Paketwahl bleibt.

- **V1, `shell/App.test.ts` „without models the setup opens …“ wackelte unter Last.** Ursache: `setup.level("fast")` ist bei jedem `model_progress` ein neues Objekt; die Einrichtung las daraus direkt im Markup, und Fortschrittstext, Zustand je Modell (`missing`, `done`, `modelState` je Zeile) und `consentGiven()` in mehreren Komponenten wurden je Ereignis neu ausgewertet. Behoben: `ModelsStep` liest nur noch abgeleitete Grundwerte (`downloading`, `shown` als Prozentzahl, `pausedAt`, `error`, die Modelle mit ankommenden Dateien als eine Zeichenkette `arriving`, daraus `states`); `FolderStep` hält die Zustimmung als abgeleiteten Wert; der Kopierfortschritt im Offline-Paket ist eine Prozentzahl. So aktualisiert sich ein Teil nur, wenn sich seine Anzeige ändert. Zusätzlich, nicht statt der Ursache, hat der Warteschritt auf „Alle Modelle sind bereit.“ im Test ein Zeitlimit von 5 s (Ausnahme nach ADR 0178: Schritt, der die Einrichtung bedient; keine Zusicherung geändert). Messung unter Last (Browser-Tests von L parallel zur Vitest-Gesamtsuite): vorher 6 Gesamtläufe, 4 rot, Laufzeit des Tests 1.200 bis 1.501 ms; nach der Änderung in den Komponenten (noch ohne Zeitlimit) 6 von 6 grün, 795 bis 1.082 ms; mit beidem 20 von 20 Gesamtläufen grün, 732 bis 2.044 ms (Median etwa 900 ms), parallel dazu 9 Läufe der Browser-Tests von L, alle „44 passed“. Ohne Last im Lauf der ganzen Datei 436 bis 502 ms, gefiltert allein 584 bis 606 ms (vorher 408 bis 444 bzw. 605 bis 637 ms auf diesem Rechner; die 965 ms der Prüfung stammen von dort). Unter Last bleibt der Test über 700 ms, weil dann vor allem die Takte des Mock-Downloads und die Hülle (Statusleiste, Eintrag „Einrichtung“) die Zeit bestimmen; deshalb zusätzlich das Zeitlimit.
- **V2:** Tests für den Doppelklick auf „Abmelden“ (zurückgehaltenes `remove_folder`) und auf „Integrität prüfen“ (zurückgehaltenes `sync`), beide belegen einen Aufruf während der erste läuft.
- **K1:** Das Mock verändert die gespeicherte Frage nur, wenn ein Wort einer festen Antwort darin steht; sonst wird sie unverändert gespeichert (Test „L55 without a word …“).
- **K2:** Der Wächter der Browser-Tests vergleicht die Adresse der Konsolenmeldung und erlaubt nur den 404 auf `http://localhost:5173/favicon.ico`; `requestfailed` und jede andere Antwort ab 400 zählen mit Adresse.
- **K3:** Test mit zwei entfernten Ausschlüssen; „Verstanden“ bestätigt nur den eigenen Pfad (`acknowledge_removed_exclusions` mit genau diesem Pfad).
- **K4:** Kein Code geändert. Der Test „L21 the bar follows …“ erfasst nicht, wenn die Hülle beim Fortsetzen die Teil-Datei nicht mitzählt und die Anzeige bei 0 neu beginnt (Gegenprobe M05 der Prüfung). Abgesichert ist das über den Hüllentest „a resumed download starts at the bytes it had …“ in `ui/shell/App.test.ts`, der bei diesem Bruch rot wird. Die Gegenprobe G5 („Fortsetzen statt Neubeginn“) belegt nur den Bruch im Mock.
- **K5:** Eine Datei mit `failed { kind: "cancelled" }` gilt als wartend (Filter „In Arbeit“, Zustand „Wartet“), nicht als Fehler; ein Ordner mit `unavailable` und `cancelled` als „Noch nicht geprüft“. Die Texte `fileError.cancelled` und `folders.error.cancelled` sind entfernt. Test „L29 a cancelled file or folder …“. Die Statusleiste der Hülle zählt solche Dateien weiter als Fehler (gehört der Hülle).
- **K6:** Das Ende von „Integrität prüfen“ wird auch nach Abbruch und Fehler angesagt. Die Schlüssel `settings.package.announce.done/failed` sind jetzt in einer dauerhaft vorhandenen Region des Offline-Pakets benutzt. Fehler beim Übernehmen eines Pakets tragen die Überschrift „Übernahme unterbrochen“ statt „Download unterbrochen“.
- **K7:** Die Bibliothek hat eine dauerhaft vorhandene Live-Region; sie sagt die Zeile „… ausgeschlossen“ an. Die Zeile selbst ist eine benannte Gruppe („Ausschluss rückgängig machen“) ohne eigene Live-Region.
- **K8:** G1 unten ist auf den Bruch umgestellt, der sauber rot wird (`queueMicrotask`, wie M01b).
- **Zu `offline_package_levels`:** L ruft den Befehl bei jeder Wahl eines Pakets genau einmal, nur lesend. Er dient der Frage vor dem Nachladen (ADR 0181) und, wenn die Grundausstattung schon bereitliegt, der Liste der Stufen im Paket, deren laufende Downloads vor der Übernahme zu beenden sind (L23); ohne sie würde `setup.provide` einen laufenden Download zurückgeben und den Ordner nicht beachten.

## Nacharbeit nach dem zweiten Prüfdurchgang

Bezug: `docs/pruefung/ui-library.md`, zweiter Durchgang (PASS), Abschnitt „Neue Befunde“. Stand 2026-12-11. Kein Code der Komponenten geändert, nur Tests und Doku.

- **N1:** `shell/App.test.ts` „a failed download shows in the status bar and leads to the setup“: Das Warten auf den Knopf „Modell-Download unterbrochen“ in der Statusleiste hat ein Zeitlimit von 5 s mit Kommentar, wie bei V1 (Ausnahme nach ADR 0178). Beide Zusicherungen (Knopf in der Statusleiste, `setup.downloadError.kind` gleich `network`) sind unverändert.
- **N2 (L35):** Neuer Test `settings/Settings.test.ts` „L28 L35 a failed check: sentence with details, and its end is announced“. `sync` scheitert mit einem `ApiError`; geprüft sind der sichtbare Satz, die Ansage in der Region der Prüfung, der technische Text hinter „Details“ und dass „Integrität prüfen“ danach wieder bedienbar ist.
- **N3 (L13):** Neuer Test `library/Library.test.ts` „L13 names and paths in NFD are found by a search in NFC“. Stub von `list_documents` mit „Grüße“ im Namen und „März“ im Pfad, beide in NFD; die Suche in NFC und anderer Schreibweise findet je genau die eine Zeile.
- **N4 (L13):** Neuer Test `library/Library.test.ts` „L13 a large group shows 100 rows; „weitere zeigen“ adds 100 at a time until all are there“. 250 Dokumente in einer Gruppe ohne Suche: 100 Zeilen und „150 weitere Dokumente zeigen“, nach dem Klick 200 und „50 weitere Dokumente zeigen“, danach 250 und kein Knopf mehr.
- **N5:** K4 oben im Abschnitt „Nacharbeit nach dem ersten Prüfdurchgang“ ergänzt; dieser Abschnitt neu. Die Zuordnung der Tests und die Gegenproben in `ui/library/README.md` und `ui/settings/README.md` sind um die neuen Tests ergänzt.

Gegenproben (mit einem Skript außerhalb des Repos, Datei danach zurückgesetzt und per Prüfsumme verglichen):

| Nr. | Regel                                                | Bruch                                                              | Test                                 | Ergebnis |
| --- | ---------------------------------------------------- | ------------------------------------------------------------------ | ------------------------------------ | -------- |
| Q1  | Ende der Prüfung auch nach Fehler angesagt (L35, N2) | nur den Fehlerzweig der Ansage in `Integrity.svelte` entfernt      | „L28 L35 a failed check …“           | rot      |
| Q2  | Suche findet NFD in den Daten (L13, N3)              | `normalize("NFC")` nur im Suchtext der Zeile (`model.ts`) entfernt | „L13 names and paths in NFD …“       | rot      |
| Q3  | höchstens 100 Zeilen je Gruppe ohne Suche (L13, N4)  | alle Zeilen der Gruppe gezeichnet (ohne `slice`)                   | „L13 a large group shows 100 rows …“ | rot      |
| Q4  | „weitere zeigen“ lädt nach (L13, N4)                 | Klick erhöht die Zahl der Zeilen nicht                             | „L13 a large group shows 100 rows …“ | rot      |
| Q5  | Schritt von 100 Zeilen (L13, N4)                     | `GROUP_ROWS` 300 statt 100                                         | „L13 a large group shows 100 rows …“ | rot      |

Prüfungen in `ui/`: `pnpm lint` ohne Meldung („All matched files use Prettier code style!“), `pnpm check` „COMPLETED 427 FILES 0 ERRORS 0 WARNINGS 0 FILES_WITH_PROBLEMS“, `pnpm test` „Test Files 22 passed (22)“, „Tests 378 passed (378)“ (3 neue Tests; `ui/library` jetzt 53, `ui/settings` 49). Die drei geänderten Testdateien (`library/Library.test.ts`, `settings/Settings.test.ts`, `shell/App.test.ts`) liefen unter künstlicher CPU-Last in zwei Serien von je 10 Läufen (Rechen-Threads im Hintergrund, zusammen rund 9 von 22 Kernen ausgelastet), jedes Mal „Tests 100 passed (100)“, 18 bis 25 s je Lauf. e2e nicht ausgeführt, weil keine Browser-Tests geändert sind.

## Prüfungen (in `ui/`, gesehene Ergebniszeilen)

| Befehl                           | vorher (bb7257b)                           | nachher                                                                                                                                                                                                                                                                       |
| -------------------------------- | ------------------------------------------ | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `pnpm install --frozen-lockfile` | –                                          | „Done“, keine Änderung an `package.json` und `pnpm-lock.yaml`                                                                                                                                                                                                                 |
| `pnpm lint`                      | ohne Meldung                               | ESLint ohne Meldung, „All matched files use Prettier code style!“                                                                                                                                                                                                             |
| `pnpm check`                     | „COMPLETED 386 FILES 0 ERRORS 0 WARNINGS“  | „COMPLETED 427 FILES 0 ERRORS 0 WARNINGS 0 FILES_WITH_PROBLEMS“                                                                                                                                                                                                               |
| `pnpm test`                      | „Test Files 16 passed“, „Tests 252 passed“ | „Test Files 22 passed (22)“, „Tests 375 passed (375)“ (125 neue Tests, die 2 Platzhaltertests von L ersetzt; `ui/library` 51, `ui/settings` 48, `shell/extensions.test.ts` 20, `api/mock/mock.test.ts` 6 neue zu 33 bestehenden); nach der zweiten Nacharbeit 378, siehe oben |
| `pnpm build`                     | –                                          | „✓ built“, `dist/assets/index-*.js` 347,7 kB (gzip 107,5 kB); kein `eval(` und kein `new Function` im Bundle; `innerHTML` nur zweimal in der Laufzeit von Svelte (Vorlagen), nicht aus L                                                                                      |
| `pnpm e2e` (`CI=1`, 2 Worker)    | „71 passed“                                | „115 passed“ (zuletzt zweimal, 6,0 und 5,7 min) (44 neu: 21 in `library/e2e`, 23 in `settings/e2e`)                                                                                                                                                                           |
| `cargo test --workspace`         | –                                          | nicht ausgeführt, siehe „Nicht geprüft“                                                                                                                                                                                                                                       |

Neue Tests fünfmal hintereinander: Komponententests (`vitest run library settings shell/extensions.test.ts api/mock/mock.test.ts`) zehnmal, jedes Mal „Tests 153 passed“. Browser-Tests von L zuerst neunmal mit zwei Fehlschlägen, beide im Messtest L13 (562 ms unter Last, siehe „Messwerte“); nach der Änderung sechsmal in Folge „44 passed“ (fünf Läufe nur L, einer im Gesamtlauf). Zeitabhängige Stellen warten auf Zustände (`waitFor`, `expect.poll`, `mock.modelFiles.hold`), nicht auf feste Zeiten; die Zeit von „Rückgängig“ prüft `UndoBar.test.ts` mit Fake-Timern.

Nach der Nacharbeit: Vitest-Gesamtsuite 20-mal unter Last (Browser-Tests von L parallel), jedes Mal „Tests 375 passed (375)“; Browser-Tests von L dabei 9-mal „44 passed“; danach der Gesamtlauf `pnpm e2e` (`CI=1`, 2 Worker) zweimal „115 passed“. `pnpm lint` und `pnpm check` (427 Dateien, 0 Fehler, 0 Warnungen) sauber, `pnpm build` ohne `eval` und `new Function`.

Die Tests von Paket K (`ui/chat/**/*.test.ts`, `ui/chat/e2e/`) und die bestehenden Tests der Hülle laufen unverändert grün; `git diff main -- ui/chat` ist leer.

## Messwerte „Große Bibliothek“ (L13)

10.000 Dokumente in 200 Unterordnern von `C:\Ablage`, davon 11 fehlgeschlagen, im installierten Edge (Playwright, 1440 × 900) auf dem Entwicklungsrechner, gemessen während die übrigen Browser-Tests von L im zweiten Worker liefen; Zeit vom Eingabe- bzw. Klickereignis bis nach Aktualisierung, Layout und nächstem Frame. Drei Läufe:

| Aktion                                             | Lauf 1 | Lauf 2 | Lauf 3 |
| -------------------------------------------------- | ------ | ------ | ------ |
| Suche nach einer Datei                             | 20     | 21     | 21     |
| Suche nach einem Unterordner (50 Treffer)          | 14     | 13     | 14     |
| Suche mit 10.000 Treffern (alle 200 Gruppen offen) | 63     | 64     | 63     |
| Suche ohne Treffer                                 | 7      | 10     | 8      |
| Suche leeren (Gruppen wieder eingeklappt)          | 92     | 107    | 95     |
| Filter „Fehler“                                    | 16     | 15     | 16     |
| Filter „Eingelesen“ (alle Gruppen offen)           | 76     | 71     | 71     |
| Filter „Alle“                                      | 79     | 83     | 93     |

Vorher zeichneten offene Gruppen beim Suchen zusammen bis zu 400 Zeilen, mindestens 5 je Gruppe; bei 200 offenen Gruppen also rund 1.000 Zeilen. Das lag ohne Last bei 213 ms (Suche) und 243 ms (Filter), unter Last einmal bei 562 ms und damit über der Grenze (einer von neun Läufen). Jetzt sind es zusammen höchstens 300 Zeilen, mindestens eine je offener Gruppe; „weitere zeigen“ bringt den Rest.

Alle unter 500 ms, ohne npm-Abhängigkeit. Abweichung vom Weg im Kriterium („`mock.disk.addFile`, dann `sync`“): Die Liste kommt aus einem Stub von `list_documents` mit denselben Datensätzen, weil der Abgleich des Mock-Backends im Browser je Datei vier Takte zu 40 ms braucht (10.000 Dateien rund 27 Minuten); `mockOptionsFromUrl` kennt keinen kürzeren Takt, und das Mock zu ändern ist außerhalb der Ausnahme.

## Bildschirmfotos (L38, L49)

Mit `SCREENSHOT_DIR=<ordner außerhalb des Repos> pnpm e2e` erzeugt (172 Bilder aus den Tests von L, dazu die des Rahmens und von K) und angesehen; sie liegen dem Bericht bei, nicht im Repo. Für die Fotos stellt `shot()` den Rahmen kurz auf die volle Höhe seines Inhalts (der Hauptbereich scrollt sonst selbst) und danach zurück.

Angesehen und geprüft:

- **Bibliothek** in 1440, 960 und 560 px, hell und dunkel, Deutsch und Englisch: Übersicht mit nicht erreichbarem Ordner, fehlgeschlagener Datei, einem Dateinamen aus 255 Zeichen ohne Leerzeichen (bricht in der Zeile um, Zustand und „…“ bleiben rechts), einem Pfad über 260 Zeichen (Gruppenkopf bricht um), dem Ordner „Übergabe März“ in NFD (als „Übergabe März“ dargestellt), einem UNC-Pfad `\\server-mit-langem-namen-fuer-die-pruefung\freigabe-mit-langem-namen\…` als Warnkarte; Nachfrage beim Abmelden; offenes Zeilenmenü (im Fenster, auch schmal, wo es über den Zeilen nach links aufgeht); Zeile „Rückgängig“; „Details“ offen in fester Breite; Suche ohne Treffer; leere Bibliothek. Schmal steht der Stand über der Liste.
- **Einrichtung**: Schritt 1 unter der Mindestanforderung (Warnkarte), Schritt 2 mit Warnung „Es fehlen mindestens 1,5 GB“, Download mit Balken und Zustand je Modell, angehalten mit der Frage zum unvollständigen Offline-Paket, Fehlerkarte `storage_full` mit „Für den Rest fehlen 0,2 GB“ und Details, Offline-Paket beim Kopieren und danach, beschädigte Datei im Paket, alle Meldungen aus L22, Schritt 3 mit Ordner und „Fertig“.
- **Einstellungen**: „Darstellung“, „Erweitert“ offen mit Stufen, Modellordner, Offline-Paket und abgeschlossener Prüfung „7 Dateien geprüft, 0 neu eingelesen.“
- **Symbole (L49)**: `library-icons-{16,20}px-{light,dark}.png`, je Bild alle zehn neuen Symbole mit Namen. Erkennbar: Warndreieck, Kreuz, Stift, drei gefüllte Punkte, Pfeil hoch und runter, Pfeil rechts, Senden, gefülltes Quadrat, Ordner mit Lasche. `arrow` und `send` sehen fast gleich aus (die Pfade von K unterscheiden sich nur in der Länge des Strichs); das ist vom Kriterium so verlangt.

Bei der Durchsicht gefunden und behoben: gefüllte Knöpfe hatten im dunklen Schema zu wenig Kontrast zum Grund (2,81:1 zum Rahmen, 2,27:1 zur Warnkarte; jetzt Rand in `--color-accent-text`); „mindestens 0,0 GB“ bei kleinen Modellen mit Dateien unbekannter Größe (jetzt „noch nicht bekannt“); eine offene Frage zum Offline-Paket blieb nach „Fortsetzen“ stehen (ein direkter Download verwirft sie jetzt).

## Gegenproben (L42 und weitere)

Jede Zeile: Regel absichtlich gebrochen (mit einem Skript außerhalb des Repos, Datei danach zurückgesetzt), der genannte Test lief und wurde rot.

| Nr. | Regel                                                        | Bruch                                                                                                                                                                                  | Test                                                             | Ergebnis                            |
| --- | ------------------------------------------------------------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------- | ----------------------------------- |
| G1  | kein Download vor der Zustimmung (L19)                       | `queueMicrotask(() => void download())` beim Einbinden von `ModelsStep` (wie M01b der Prüfung; der frühere Bruch mit `$effect` lief in eine Endlosschleife statt sauber rot zu werden) | `Setup.test.ts` „L19 step 2 …“                                   | rot                                 |
| G2  | Sperre bei zu wenig Platz (L20)                              | `blocked` immer `false`                                                                                                                                                                | „L20 with all sizes known …“                                     | rot                                 |
| G3  | keine Sperre bei unbekannter Größe (L20)                     | `blocked = tooLittle`                                                                                                                                                                  | „L20 with an unknown size …“                                     | rot                                 |
| G4  | Balken gleich `setup.level("fast").progress` (L21)           | `aria-valuenow` + 1                                                                                                                                                                    | „L21 the bar follows …“                                          | rot                                 |
| G5  | Fortsetzen statt Neubeginn (L21)                             | Mock beginnt jede Datei bei 0                                                                                                                                                          | „L21 the bar follows …“                                          | rot                                 |
| G6  | Abmelden erst nach Bestätigung (L07)                         | erster Knopf ruft `remove_folder`                                                                                                                                                      | `Library.test.ts` „L07 „Abmelden“ asks …“                        | rot                                 |
| G7  | Zahl ohne verschachtelte Ordner (L07)                        | `removedWith` ohne Ausnahme                                                                                                                                                            | „L07 the number leaves out …“                                    | rot                                 |
| G8  | Ausschließen mit „Rückgängig“ (L14)                          | keine Zeile „Rückgängig“                                                                                                                                                               | „L14 L34 L35 excluding a file …“                                 | rot                                 |
| G9  | Ausschließen ohne Nachfrage (L14)                            | `confirm()` vor `exclude`                                                                                                                                                              | „L14 L34 L35 excluding a file …“                                 | rot                                 |
| G10 | keine Meldung bei neuem Fehler (L16)                         | `role="alert"` bei Fehlern                                                                                                                                                             | „L16 …“                                                          | rot                                 |
| G11 | kein HTML (L32)                                              | `{@html row.name}`                                                                                                                                                                     | „L32 …“                                                          | rot                                 |
| G12 | `update_settings` mit beiden Feldern (L26)                   | nur das geänderte Feld                                                                                                                                                                 | `Settings.test.ts` „L26 a choice …“                              | rot                                 |
| G13 | `paused` wird beim neuen `provide` leer (L53 c)              | Zeile entfernt                                                                                                                                                                         | `extensions.test.ts` „L53 (a) … (c) …“                           | rot                                 |
| G14 | `resetShell` ruft `resetSetup` (L50)                         | Aufruf entfernt                                                                                                                                                                        | „L50 resetShell puts …“                                          | rot                                 |
| G15 | `mock:citation-gap` zitiert nicht `[2]` (L52)                | Text mit `[2]`                                                                                                                                                                         | `mock.test.ts` „L52 mock:citation-gap cites …“                   | rot                                 |
| G16 | `provideFromPackage` prüft vorher (L57 b)                    | Rückkehr mit `[]` entfernt                                                                                                                                                             | „L57 (b) …“                                                      | rot                                 |
| G17 | Weg auf Modulebene, Text zum Paket (L22)                     | `wayOf` immer `download`                                                                                                                                                               | `Setup.test.ts` „L22 the way is kept …“                          | zuerst grün, Test ergänzt, dann rot |
| G18 | laufender Download endet vor dem Paket (L23, L57 e)          | `cancelProvide` entfernt                                                                                                                                                               | „L23 L57 (e) …“                                                  | rot                                 |
| G19 | Frage vor dem Nachladen (L23)                                | Frage übersprungen                                                                                                                                                                     | „L23 without the base equipment …“                               | rot                                 |
| G20 | Abonnements der Bibliothek enden (L03)                       | Aufräumen entfernt                                                                                                                                                                     | `Library.test.ts` „L03 …“                                        | rot                                 |
| G21 | Abonnements der Einstellungen enden (L03)                    | Aufräumen entfernt                                                                                                                                                                     | `Settings.test.ts` „L03 …“                                       | rot                                 |
| G22 | Importe nur über `$api` und `$shell` (L02, L50)              | Import aus `$shell/setup.svelte`                                                                                                                                                       | `library/boundaries.test.ts` „L02 L50 …“                         | rot                                 |
| G23 | nur Tokens (L37)                                             | `gap: 8px`                                                                                                                                                                             | `library/boundaries.test.ts` „L37 L54 …“                         | rot                                 |
| N1  | Frage ohne festes Steuerwort unverändert gespeichert (K1)    | wieder immer `trim()`                                                                                                                                                                  | `mock.test.ts` „L55 without a word …“                            | rot                                 |
| N2  | „Verstanden“ bestätigt nur den eigenen Pfad (L09, K3)        | `acknowledge()` ohne Pfad                                                                                                                                                              | `Library.test.ts` „L09 two removed exclusions …“                 | rot                                 |
| N3  | Doppelklick „Abmelden“ einmal (L30, V2)                      | Sperre in `remove` entfernt                                                                                                                                                            | „L30 a double click on „Abmelden“ …“                             | rot                                 |
| N4  | Doppelklick „Integrität prüfen“ einmal (L30, V2)             | Sperre in `integrity.start` entfernt                                                                                                                                                   | `Settings.test.ts` „L30 a double click on „Integrität prüfen“ …“ | rot                                 |
| N5  | `cancelled` nie als Fehler (L29, K5)                         | `isFailed` ohne Ausnahme                                                                                                                                                               | „L29 a cancelled file or folder …“                               | rot                                 |
| N6  | Ansage von „Rückgängig“ über die dauerhafte Region (L35, K7) | Region leer gelassen                                                                                                                                                                   | „L14 L34 L35 excluding a file …“                                 | rot                                 |
| N7  | Ende der Prüfung auch nach Abbruch angesagt (L35, K6)        | Ansage nur bei Erfolg                                                                                                                                                                  | „L28 while the check runs …“                                     | rot                                 |

## Änderungen an den gemeinsamen Tests (ADR 0178, L43)

Nur Schritte, die den Platzhalter bedienten; keine Zusicherung zu Hülle, Statusleiste oder Fortschritt geändert.

- `ui/shell/App.test.ts`
  - „without models the setup opens and asking is locked with a reason“: statt „Modelle laden“ jetzt „Weiter“ (Schritt 1) und der Knopf `/GB herunterladen$/` (Schritt 2). Grund: Der Platzhalter übersprang Schritt 1, der Knopf heißt nach dem Entwurf „<Größe> herunterladen“. Nach der ersten Prüfung (V1) hat das Warten auf „Alle Modelle sind bereit.“ dort zusätzlich ein Zeitlimit von 5 s mit Kommentar; die Zusicherung ist dieselbe, die Ursache der Verzögerung ist in `ModelsStep` behoben.
  - „the setup entry sits on top with the step L reports and the download progress“: zu Beginn „Schritt 1 von 3“ statt „Schritt 2 von 3“ (L beginnt mit Schritt 1); während des Downloads „Schritt 3 von 3 · n %“ statt „Schritt 2 von 3 · n %“, weil L nach der Zustimmung Schritt 3 meldet (Festlegung „Schritte der Einrichtung“). Die Zusicherung zum Fortschritt (`· \d+ %`) bleibt.
  - „a failed download shows in the status bar and leads to the setup“: wie oben „Weiter“ und `/GB herunterladen$/`. Nach der zweiten Prüfung (N1) hat das Warten auf den Knopf „Modell-Download unterbrochen“ in der Statusleiste dort ein Zeitlimit von 5 s mit Kommentar, wie bei V1; die Zusicherungen sind dieselben.
  - Die übrigen drei Tests der Ausnahme laufen ohne Änderung, weil Texte, Schlüssel und der Aufbau des Hinweises („Verstanden“ im Elternelement des Texts) beibehalten sind.
- `ui/e2e/frame.spec.ts`
  - „without the answer model asking is locked, everything else works“, „after the setup, a higher level's download starts at 0 % and only rises (S08)“, „Ausgewogen while the setup loads: one sum of about 9.5 GB, only rising (S08)“: statt `settingsDe.download` jetzt `settingsDe.computer.next` und der Knopf `/GB herunterladen$/`.
  - „rendered states for the review: rail, setup in three widths, library“: zu Beginn „1/3“ bzw. „Schritt 1 von 3“ statt „2/3“ bzw. „Schritt 2 von 3“.
  - „a finished setup is remembered on the device (ADR 0048)“ und „an exclusion dropped before the interface listened reaches the library“ laufen ohne Änderung.

## Änderungen außerhalb von `ui/library` und `ui/settings` (L56)

Nach Erweiterung geordnet, jede Zeile mit Grund; Tests: `ui/shell/extensions.test.ts` (L49, L50, L53, L54, L57) und `ui/api/mock/mock.test.ts` (L51, L52).

**Symbole (L49), `ui/shell/Icon.svelte`**

- In `ICONS` nach den zwölf bisherigen ein Kommentar und `warning`, `error`, `pencil`, `up`, `down`, `arrow`, `send` mit den Pfaden aus `ui/chat/ChatIcon.svelte`, `folder` neu gezeichnet (`M3 5h6l2 2h10v12H3z`, Umriss mit Lasche, ADR 0182), `more` und `stop` mit einem beschreibenden Pfad und Kommentar; `IconName` folgt daraus.
- Im Markup statt des einen `<path>`: `{#if name === "stop"}` ein `<rect x=6 y=6 width=12 height=12 rx=1 fill=currentColor stroke=none>`, `{:else if name === "more"}` drei `<circle r=1.5 cy=12 cx=5|12|19 fill=currentColor stroke=none>`, sonst `<path d={ICONS[name]} />` wie bisher. Das `svg` und seine Attribute sind unverändert; `strokeWidth` wirkt bei `stop` und `more` nicht, weil ihre Formen keinen Strich haben.
- Tests: „L49 the twelve earlier icons …“ (Attribute, genau ein `path`, `d` vom Stand vor L), „L49 the new icons …“, „L49 stop and more …“, „L49 an unknown name is a type error“ (`@ts-expect-error`, `pnpm check`), Browser `library/e2e/icons.spec.ts`.

**Testhilfen (L50), `ui/shell/index.ts`, neu `ui/shell/reset.ts`**

- `index.ts`: Kommentar und `export { resetShell } from "./reset"; export { startStatus } from "./status.svelte";`.
- `reset.ts`: `resetShell()` ruft `resetWorkspace`, `resetSetup`, `resetStatus`, `resetLibrary`.
- Tests: „L50 resetShell puts all four modules back …“, „L50 only tests call resetShell …“ (Testhilfen `testkit.*` zählen als Testdateien, kein App-Code importiert sie), „L50 the tests of package L import …“.

**Zustand „angehalten“ (L53), `ui/shell/setup.svelte.ts`**

- Neue Zustandsvariable `paused` mit Kommentar neben den bestehenden.
- `LevelStatus.paused: DownloadProgress | null` mit Kommentar; `setup.level()` liefert `paused: paused[level] ?? null`.
- `refresh`: nach dem Leeren der Fehler bereiter Stufen werden auch deren `paused` geleert.
- `provide`: bei einem Fehler `paused` der Stufe leeren; nach dem Anlegen des neuen Downloads `paused` der Stufe leeren.
- `cancelProvide`: Fortschritt beim Aufruf merken (ohne Fortschritt `{ 0, 0, 0 }`); nach dem Ende `paused` setzen, wenn nichts mehr läuft, kein Fehler steht und die Stufe nicht bereit ist.
- `resetSetup`: `paused = {}`.
- Tests: „L53 (a) … (c)“, „(b)“, „(d)“, „(e)“, „(f)“, „(g)“, zweimal „(h)“ (zurückgehaltenes `setup_state`; Stub ohne Größen mit `download_bytes` 0). Statusleiste, Eintrag „Einrichtung“ und `askLock` unverändert, ihre Tests unverändert grün.

**Offline-Paket nur kopieren (L57, ADR 0184), `ui/shell/setup.svelte.ts`**

- `provideFromPackage(folder, options = {})` mit `downloadMissing`; ohne sie und ohne `fast` in `offline_package_levels` sofort `[]`, sonst wie bisher `provide` für `fast` und die höheren Stufen der Liste. Kommentar neu mit der Lücke aus ADR 0184.
- Tests: „L57 (a)“ bis „(d)“ in `extensions.test.ts`, „(e)“ in `ui/settings/Setup.test.ts`. Die fünf bestehenden Tests, die `provideFromPackage` rufen, laufen unverändert grün.

**Schrift mit fester Breite (L54), `ui/shell/tokens.css`**

- Kommentar und `--font-mono: ui-monospace, "Cascadia Mono", Consolas, monospace;` nach `--font-read`. Keine Schriftdatei, keine Netzanfrage. Test: „L54 tokens.css has --font-mono …“; die Bereiche setzen `font-family` nur mit Token (`boundaries.test.ts` „L37 L54“).

**Steuerwörter (L51, L52), `ui/api/mock/`**

- `index.ts`: `markdown|citation-gap` in `ANSWER_FLAGS` (werden wie die übrigen vor dem Suchen entfernt), Kommentar dazu; `FIXED_ANSWER_FLAGS`, damit die beiden Wörter nicht in der gespeicherten Frage stehen (verlangt in L51; die übrigen Steuerwörter bleiben dort wie bisher); bei `answer` die Wahl des festen Texts (`mock:markdown` immer, `mock:citation-gap` ab drei Quellen); in `run` die gespeicherte Frage ohne die beiden Wörter. Import der zwei Konstanten.
- `data.ts`: `MARKDOWN_ANSWER` (Absatz mit Fett und Kursiv, Aufzählung und nummerierte Liste mit je einer Marke, Tabelle mit Marke in einer Zelle, Code im Satz und als Block, Link `[Prüfordnung](https://example.org/)`, `&amp;`, zitiert `[1]` und `[2]`) und `CITATION_GAP_ANSWER` (zitiert `[1]` und `[3]`).
- `mock.test.ts`: Block „control words for fixed answers (ADR 0148)“ mit fünf Tests. Ohne die beiden Wörter antwortet das Mock wie vorher; seine bestehenden Tests laufen unverändert.

**Doku, `ui/README.md`**

- Zeile `offline_package_levels`: Spalte Paket „L, Hülle“, Satz zum direkten Aufruf durch L (ADR 0181, 0184).
- Absatz „Offline-Paket für alle Stufen“ neu nach ADR 0184 (nur kopieren, Frage durch L, `downloadMissing`, Lücke, `cancelProvide` vorher).
- Schnittstelle der Hülle: Zeile `t`, `Icon`, `viewerTargetOf` mit den Namen der Symbole; Zeile `setup.levels`, `setup.level(level)` mit `paused`; neue Zeile `resetShell()`, `startStatus()` (nur Tests).
- „Steuerwörter: eine Antwort“: zwei Zeilen; „Schriften“: ein Satz zu `--font-mono`. Prettier hat die Tabellenbreiten nicht verändert (nur diese Zeilen im Diff).

Außerhalb dieser Stellen ist nichts geändert: `git status` zeigt nur `ui/library/`, `ui/settings/`, die genannten Dateien in `ui/shell/` und `ui/api/mock/`, `ui/shell/App.test.ts`, `ui/e2e/frame.spec.ts` und `ui/README.md`. `ui/chat/`, `app/`, `kb-core/`, `ui/scripts/`, die Konfigurationsdateien, `ui/package.json` und `ui/pnpm-lock.yaml` sind unverändert.

## Neue Abhängigkeiten (L44)

Keine.

## Was der Hülle oder der Schnittstelle fehlt (Änderungsanträge, nicht umgesetzt)

1. **Takt des Mock-Backends im Browser** (`mockOptionsFromUrl`): Ein Parameter wie `?mock-tick=0` würde den Weg „`mock.disk.addFile`, dann `sync`“ mit 10.000 Dateien im Browser möglich machen (L13). Heute nur über einen Stub von `list_documents`.
2. **Favicon**: `index.html` hat kein Icon; der Browser fragt `/favicon.ico` selbst an und bekommt 404, was als Konsolenfehler erscheint. Die Browser-Tests von L lassen genau diesen einen 404 zu (alle anderen fehlgeschlagenen Antworten zählen). Ein `<link rel="icon">` gehört zum Rahmen oder zu Paket O.
3. **Stufe einer Datei beim Öffnen der Bibliothek während eines Laufs**: `list_documents` nennt nur `queued`; eine Stufe gibt es erst mit dem nächsten `ingest_progress`. Für eine genaue Anzeige bräuchte die Hülle die Stufen des laufenden Laufs (`libraryStatus` hält nur Zähler).
4. **Kein Modus „nur kopieren“ in `ModelHub::provide`** (ADR 0184): bleibt Kandidat für den Vertrag von `kb-hub`; die Lücke steht im README der Oberfläche.
5. **Zwei Punkte aus `docs/todo.md`, die L als möglichen Ort nennen, aber nicht zu den Kriterien von L gehören** und deshalb nicht umgesetzt sind: die Breitenmessung direkt nach `goto` im Rahmen-Test „rendered states for the review …“ (Zeile 111; die Ausnahme nach ADR 0178 erlaubt dort nur Schritte des Platzhalters) und `setup.refresh` nach `model_missing` (Zeile 113).

## Offene Punkte

- K kann auf die Erweiterungen der Hülle umstellen (Symbole, `resetShell`, `paused`, `--font-mono`, Steuerwörter); das steht in `docs/todo.md` und gehört nicht zu L.

## Nicht geprüft

- **Desktop-App**: nicht gebaut und nicht gestartet; L33 ist in der App NICHT TESTBAR. Geprüft sind das gebaute Bundle (kein `eval`, kein `new Function`, kein eingefügtes Skript aus L) und in jedem Browser-Test von L, dass keine Anfrage an einen anderen Ursprung geht.
- **`cargo test --workspace`**: nicht ausgeführt: Das Paket ändert keine Rust-Datei und weder `ui/api/bindings.ts` noch die übrigen Dateien, die `app/tests/bindings.rs` vergleicht; ein Bau der App im neuen Worktree hätte den geteilten Rechner lange belastet.
- **Bildschirmleser**: Ansagen (`role="status"`), Namen und Beschreibungen nur im DOM geprüft, nicht mit NVDA oder Narrator.
- **Echte Windows-Skalierung 150 %**: nur als 960 px Breite nachgestellt; `forced-colors`, Touch und macOS nicht geprüft.
- **Nativer Ordnerdialog** (`pick_folder` für `watch`, `exclude`, `offline_package`): nur das Mock-Backend; „Öffnen“ und „Im Ordner zeigen“ nur über `mock.opened`.
- **Echte Downloads und echte Offline-Pakete**: In Phase 0 laufen Mocks; die gerundeten Größen der Parser-Modelle (ADR 0162) fallen im Mock nicht auf.

## Nacharbeit B16: E2E zusätzlich in WebKit (2026-12-23, ADR 0306, L41-mac)

Branch `e2e-webkit`. Die ganze Suite läuft zusätzlich im Playwright-Projekt `webkit` (`pnpm e2e --project=webkit`, Abschnitt „Prüfungen“ in `ui/README.md`). Abweichung in diesem Bereich, nur Testtechnik:

- **L34 Tastatur (Test angepasst):** WebKit auf macOS führt mit Tab nur zu Feldern und Listen, solange die Systemeinstellung „Tastaturnavigation“ aus ist; Wahl+Tab erreicht jedes Bedienelement, wie in Safari. Vorher in WebKit rot: Nach Tab, Tab, Eingabe war „Eingelesen“ nicht gedrückt (`aria-pressed` „false“), weil der Fokus den Filterknopf übersprang. Jetzt geht der Test in WebKit mit Wahl+Tab (`tab()` in `e2e/checks.ts`); grün in WebKit und Chromium. Die Oberfläche selbst ist unverändert: Wer auf dem Mac ohne Tastaturnavigation arbeitet, erreicht Knöpfe mit Tab so wenig wie in jeder anderen Mac-App.
- Der Wächter der Browser-Tests (`e2e/checks.ts`, auch in `settings/e2e/`) nimmt den Ursprung aus `baseURL` statt fest `http://localhost:5173`, damit `E2E_PORT` greift.
