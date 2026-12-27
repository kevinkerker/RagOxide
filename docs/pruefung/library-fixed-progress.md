# Prüfbericht Platz der Fortschrittszeile fest (ADR 0331, Branch `library-fixed-progress`)

## Erster Durchgang (2026-12-27)

- Bereich: `git log main..` = `9c55e39` („Bibliothek: Platz der Fortschrittszeile fest (ADR 0331)“), 30 Dateien: `ui/library/{Overall,FolderCard,Library}.svelte`, `Library.test.ts`, `e2e/fixed-progress.spec.ts`, `i18n/{de,en}.json`, `README.md`, `docs/todo.md`, Vorschlag L65 in `docs/abnahme-ui-library.md`, 20 Bilder.
- Maßstab: ADR 0331 (Folgen), Vorschlag L65, Auftrag (alle Zustände, 700 px und breit, hell und dunkel, Chromium und WebKit, Klick im Übergang, Barrierefreiheit, Gegenprobe, keine Regression L58 bis L64).
- Umgebung: MacBook (Apple Silicon), macOS, Node über `mise`, pnpm 12.6.0, Playwright 1.65.1 (Chromium und WebKit von Playwright), Vite gegen das Mock auf eigenen Ports 5791 bis 5798. Keine App gestartet.
- Arbeitsweise: Eigene Messsonde (Wegwerf-Spec mit eigener Playwright-Konfiguration, nicht im Branch) misst in Echtzeit, ohne die Uhr von Playwright, über ganze Läufe. Ein `MutationObserver` auf `main` liest bei jeder DOM-Änderung die Lage neu (erzwungenes Layout, strenger als nur gemalte Bilder) plus ein `requestAnimationFrame`-Takt. Gemessen werden: y von „Ausgeschlossen“ (Knopf und Überschrift), „Fehlgeschlagen“, „Ordner“, „Dokumente“, Suchfeld, Höhe jeder Ordnerkarte, Unterkante der letzten Karte, y und Höhe der Gesamtzeile, y der Spalten. Gegenprobe im Wegwerf-Worktree `RagOxide-wt/pruef-libfix-alt` auf `main` (`56cd5fa`), danach entfernt.
- **Gesamtergebnis: FAIL, nur wegen des Tests.** `e2e/fixed-progress.spec.ts` wackelt (F1, F2), dadurch ist CI-Lauf 52127135300 rot (in allen drei E2E-Umgebungen). Das Verhalten der Oberfläche erfüllt ADR 0331 in allen geprüften Zuständen, Breiten, Schemata und Engines (K1 bis K9 PASS).

### Kriterien

| Nr. | Kriterium | Urteil |
|---|---|---|
| K1 | Höhe der Zeile in allen Zuständen gleich (Einlesen, Pause, fertig, Fehler, leere Bibliothek/kein Ordner, Abbruch) | PASS |
| K2 | Nichts unter den Ordnerkarten bewegt sich über einen ganzen Lauf, auch bei Läufen unter 1 s | PASS (Hinweis H1) |
| K3 | Ruhiger Text ohne Einlesen | PASS (Hinweis H2) |
| K4 | 700 px ohne Umbruch, der die Höhe ändert | PASS (Hinweise H3, H4) |
| K5 | Texte de/en über die Übersetzungsdatei | PASS |
| K6 | Keine leere `progressbar` im Ruhezustand, Platz `aria-hidden` | PASS |
| K7 | Klick während des Übergangs trifft das richtige Element | PASS |
| K8 | Barrierefreiheit: Rollen, keine Live-Region, keine Ansage-Flut | PASS |
| K9 | Gerendert angesehen: hell und dunkel, Chromium und WebKit, 1280/700/600/400 px | PASS |
| K10 | Test misst die y-Lage; Gegenprobe mit altem Code rot | PASS |
| K11 | Test stabil | **FAIL (F1, F2)** |
| K12 | `pnpm lint`, `check`, `test`, `e2e` lokal | PASS |
| K13 | Keine Regression L58 bis L64 (ADR 0328) | PASS |
| K14 | Doku (Vorschlag L65, README, `docs/todo.md`) | PASS |
| K15 | CI-Lauf 52127135300 | **FAIL** (F1; dazu ein bekannter, fremder Rust-Wackler) |

### K1, K2 Eigene Messung über ganze Läufe

Abweichung = größter minus kleinster Wert je Element über alle Proben eines Laufs, vom Ruhezustand vor dem Lauf bis 0,8 bis 1 s nach dem Ende. Jede Zeile gilt für Chromium und WebKit (beide gemessen, gleiche Werte).

| Lauf | Dauer (Balken sichtbar) | Breiten, Schema | Neu: Abweichung aller Elemente | Alt (`main`): „Ausgeschlossen“ / Karte / „Dokumente“ |
|---|---|---|---|---|
| 1 neue `.md` (kurzer Lauf) | 0,20 s | 1280, 700, 600, 400; hell und dunkel | 0 px | 54 / 12 / 42 px (1280), 76 / 34 / 42 px (700) |
| 2 neue Dateien (PDF, MD) | 0,58 s | 1280, 700, 600, 400; hell und dunkel | 0 px | 54 / 12 / 42 px (1280), 76 / 34 / 42 px (700) |
| Abbruch (`cancel` nach 0,3 s, 6 PDFs) | 0,30 s | 1280, 700, 600, 400 | 0 px, danach „Einlesen ruht“ | 54 / 12 / 42 px (1280), 76 / 34 / 42 px (700) |
| Szenario `ingest-paused` (Lauf → „wartet …“, 3 s stehen) | – | 1280, 700, 600, 400 | 0 px | 24 / 12 / 0 px (1280), 68 / 34 / 0 px (700) |
| Szenario `ingesting` (zwei Ordner, Lauf beim Start bis Ende) | 29 s | 1280, 700 (dunkel) | 0 px für Zeile, Karten, „Ordner“, „Dokumente“, Suchfeld | – |
| Szenario `ingest-error`, dann Ordner abmelden → leere Bibliothek (en) | – | 1280, 700 (dunkel) | Zeile y 64 / Höhe 26 px vorher und nachher | – |

- Gesamtzeile: Höhe in allen Proben aller Läufe unverändert (26 px).
- Im Szenario `ingesting` springt „Ausgeschlossen“ am Ende um 316 px (1280) bzw. 478 px (700), weil der Lauf eine fehlgeschlagene Datei bringt und der Abschnitt „Fehlgeschlagen (1)“ darüber erscheint. Das ist neuer Inhalt, nicht die Fortschrittszeile, und liegt außerhalb von ADR 0331 (Hinweis H1). Der Entwickler-Test misst hier deshalb die Unterkante der letzten Karte.
- Bei 600 und 400 px (gestapelt, Dokumentliste unter den Karten) stehen „Dokumente“ und das Suchfeld still. Die Liste darunter ändert sich durch ihren Inhalt (Zeilen mit Stufe nach ADR 0328), das war hier kein Maßstab.
- „kein Ordner“: Ohne Ordner und ohne Dokumente ist das der Zustand „leere Bibliothek“ (`empty` verlangt beides). Einen Zustand ohne Ordner mit Dokumenten gibt es im Mock nicht.

### K3 bis K6 Texte, Umbruch, Rollen

- Texte ohne Lauf gesehen: „Alles eingelesen“, „Einlesen ruht“ (nach Abbruch, eine Datei wartet), „Einlesen ruht · 1 Datei fehlgeschlagen“, „Noch kein Ordner angemeldet“; englisch „Everything read in“, „Not reading in · 1 file failed“, „No folder added yet“. Alle Schlüssel liegen unter `library.overall.rest.*` in `i18n/de.json` und `en.json`, Mehrzahl über `one`/`other`, Zahlen nach Sprache formatiert (Unit-Test „L65 …“: „1.200 Dateien“).
- 700 px: Die längste Gesamtzeile im Mock („7 von 13 Dateien · 0 % · wartet, bis „Gründlich“ fertig ist“) passt (`scrollWidth` = `clientWidth` = 556 px), auch künstlich verlängert auf „12.345 von 23.456 Dateien · 100 % · wartet, bis „Gründlich“ fertig ist“, in de und en, Chromium und WebKit. Der Kartenzustand wird in de gekürzt („Liest ein: 7 von 7 Dat…“, 171/155 px), der ganze Text steht im `title` und im Wert des Balkens. Das ist als Abweichung im README vermerkt (H3).
- Ruhezustand im DOM: `<p>Alles eingelesen</p><div class="bar rest" aria-hidden="true">`, keine `progressbar` in `main`. Im Lauf: `role="progressbar"`, `aria-label="Einlesen insgesamt"`, `aria-valuetext` = Zeilentext. Der Platz des Kartenbalkens ist ebenfalls `aria-hidden`.

### K7 Klick im Übergang

Maus über „Ausgeschlossen (0)“ (700 px, Echtzeit). Taste gedrückt, Einlesen startet, nach dem Erscheinen des Balkens losgelassen: `aria-expanded` wechselt `false → true`. Dann gedrückt während des Laufs und nach dem Ende losgelassen: wechselt zurück auf `false`. Das Element liegt die ganze Zeit bei y = 476 (Chromium und WebKit).
Gegenprobe auf `main`: Beide Klicks gehen verloren (`false, false, false`), das Element liegt vor dem Lauf bei 422 und im Lauf bei 464 px.

### K8 Barrierefreiheit

- Die Zeile liegt in keiner Live-Region und hat keine. In der Seite gibt es nur zwei `role="status"`: die Ansage von „Rückgängig“ (`Library.svelte`) und eine der Hülle, beide ohne die Zeile.
- Beim Beginn, bei jedem Schritt und am Ende des Laufs wird also nichts angesagt (wie ADR 0052). Der Fortschritt ist über den benannten Balken abrufbar, im Ruhezustand liest ein Bildschirmleser den ruhigen Text als Absatz.
- Bildschirmleser selbst nicht benutzt (siehe „Nicht geprüft“).

### K9 Gerendert angesehen

Selbst aufgenommen und angesehen, Auswahl in `docs/pruefung/bilder/library-fixed-progress/pruefung/`: Ruhe 700 dunkel (Chromium), Einlesen 700 hell (Chromium), Abbruch 700 (Chromium), Pause 700 und 400 (WebKit), Fehler en 1280 dunkel (WebKit), leere Bibliothek en 700 dunkel (WebKit). Zusätzlich gesehen: 1280 hell und dunkel, alle Zustände in beiden Engines, die 20 Bilder des Entwicklers. Der leere Platz unter „Aktuell“ in der Karte und unter der Zeile wirkt ruhig, es gibt keine sichtbare Lücke oder Linie. Kontrast und waagerechtes Scrollen sind über die grünen L36/L64-Tests abgedeckt.

### K10 Gegenprobe des Entwicklertests

`fixed-progress.spec.ts` unverändert auf `main` kopiert, Chromium: alle 5 Tests rot. Die meisten scheitern schon am fehlenden Text „Alles eingelesen“. Geometrisch belegt der Pause-Test die Lücke direkt („moved by 24, 0 px“), die eigene Sonde zeigt 42 bis 76 px (Tabelle oben).

### K11 Stabilität des Tests – FAIL

`--repeat-each=15`, Chromium und WebKit, 6 Worker (150 Läufe): **8 rot.**

- **F1 `fixed-progress.spec.ts:104`** („two folders reading at start“), 7 von 30 Läufen rot (2 Chromium, 5 WebKit). Gleich in CI-Lauf 52127135300 auf Windows (Chromium):
  ```
  Expected: "Einlesen ruht · 1 Datei fehlgeschlagen"
  Received: "Einlesen ruht"
  ```
  Ursache: Der Test hält die Uhr der Seite an (`freeze`) und lässt sie nur in `runUntil` laufen. Nach dem Verschwinden des letzten Balkens wartet `toHaveText` 5 s Echtzeit. Die Liste lädt `Library.svelte` aber über `setTimeout(…, 100)` neu (Zeile 118), bei angehaltener Uhr also nie. Ob die fehlgeschlagene Zeile schon da ist, hängt davon ab, ob der letzte 100-ms-Schritt von `runUntil` den Timer noch erwischt hat.
  Reproduktion: `E2E_PORT=5798 pnpm exec playwright test --project=chromium --project=webkit library/e2e/fixed-progress.spec.ts --repeat-each=15 --workers=6`.
  Das Produkt ist korrekt: In Echtzeit endet die Zeile auf „Einlesen ruht · 1 Datei fehlgeschlagen“ (Sonde, Szenario `ingesting`).
- **F2 `freeze()`** (`fixed-progress.spec.ts:58–61`), 1 von 30 Läufen rot (WebKit, Test „a file that waits …“): `clock.pauseAt: Error: Cannot fast-forward to the past`. `pauseAt(Date.now() + 10)` scheitert, wenn zwischen `evaluate` und `pauseAt` mehr als 10 ms vergehen. Unter Last kommt das vor. Gleiche Reproduktion wie F1.

### K12 Lokale Läufe in `ui`

- `pnpm lint`: ESLint und Prettier sauber.
- `pnpm check`: 536 Dateien, 0 Fehler, 0 Warnungen.
- `pnpm test`: 27 Dateien, 487 Tests grün.
- `pnpm e2e` (Chromium): 199 grün, 5 übersprungen. WebKit nur `library/`: 31 grün. Je einmal gelaufen und dabei grün, F1/F2 zeigen sich erst bei Wiederholung oder unter Last.

### K13 Keine Regression L58 bis L64

Unit-Tests „L58 …“ bis „L63 …“ und `shell/ingest.test.ts` grün, `e2e/progress.spec.ts` (L64) in Chromium und WebKit grün. Die Gesamtzeile im Lauf zeigt weiter „n von m Dateien · x % · …“ mit Restzeit bzw. Wartegrund, der Balken trägt `aria-valuetext`. `data-waiting` ist nur im Lauf gesetzt.

### K14 Doku

L65 als „Vorschlag, noch nicht abgenommen“ in `docs/abnahme-ui-library.md`, README (Tabelle, Gegenproben, Abweichungen) und `docs/todo.md` stimmen mit dem Code überein. Die Angabe „42 px beim Beginn“ passt zur eigenen Messung (Zeile allein 42 px, mit Kartenbalken 54 bzw. 76 px). Nach Behebung von F1/F2 ist in `docs/todo.md` „Prüfung steht aus“ zu ersetzen.

### K15 CI-Lauf 52127135300

| Job | Ergebnis |
|---|---|
| ui lint, typecheck, test, build, e2e (Windows) | **failure**: F1 (`fixed-progress.spec.ts:104`), sonst 201 grün, 2 übersprungen |
| fmt, clippy, test, deny (Windows) | **failure**: `kb-llm/tests/lifecycle.rs:518` `the_old_server_ends_before_the_new_one_starts` („the watcher saw every server“, 6 statt 10). Bekannter Timing-Wackler (Paket F, V7 in `docs/todo.md`). Der Branch ändert keinen Rust-Code, daher nicht diesem Branch anzulasten |
| llama-server for macOS (own build) | success |
| macOS rust and ui | **failure** im Schritt E2E: F1 in Chromium **und** WebKit (`fixed-progress.spec.ts:104`, gleiche Meldung), dazu `chat.spec.ts:1030` KC78/KC79a (medium) in Chromium. Das ist ein Chat-Test, vom Branch nicht berührt, aus der Familie der bekannten KC78-Wackler (`docs/todo.md`). Sonst 395 grün. Rust-Tests und Unit-Tests der UI grün |

Gesamt: Lauf **failure**. F1 tritt in allen drei E2E-Umgebungen auf (Windows Chromium, macOS Chromium, macOS WebKit), ist also kein Einzelfall.

### Hinweise (kein FAIL)

- **H1** Erscheint nach einem Lauf ein Abschnitt „Fehlgeschlagen (n)“ neu, springt „Ausgeschlossen“ um dessen Höhe (316/478 px). Ein Klick in diesem Moment kann weiterhin danebengehen. Das ist neuer Inhalt und nicht Gegenstand von ADR 0331, nur zur Kenntnis.
- **H2** Kurzer Textwechsel am Ende: „Einlesen ruht“ steht für die Zeit bis zum Neuladen der Liste (100 ms Verzögerung) da, dann erst „Einlesen ruht · 1 Datei fehlgeschlagen“ bzw. „Alles eingelesen“. Die Höhe ändert sich nicht.
- **H3** 700 px: Der Kartenzustand wird in de gekürzt („Liest ein: 7 von 7 Dat…“), im README als Abweichung vermerkt. Der volle Text steht nur im `title` (Maus) und im Balkenwert (Bildschirmleser).
- **H4** Die Gesamtzeile kürzt ebenfalls mit „…“, hat aber kein `title`. Bei 400 px passt der längste Mock-Text gerade noch. Bei 360 px (Mindestbreite des Fensters) oder großen Zahlen kann der Wartegrund „wartet, bis „Gründlich“ fertig ist“ für Sehende abgeschnitten werden. Nicht gemessen bei 360 px.
- **H5** Vorbestehend, außerhalb des Auftrags: Die Karte zeigt zu Beginn eines Laufs noch kurz „Aktuell“, während die Gesamtzeile schon „0 von 9 Dateien“ zeigt. Ein neu angemeldeter Ordner zeigt „Aktuell, 0 Dokumente“, solange er gelesen wird. Die Statusleiste meldet nach einem Abbruch „Bibliothek aktuell“, obwohl die Zeile „Einlesen ruht“ zeigt und eine Datei wartet.

### Nicht geprüft

- Echte App (Tauri/WKWebView) und echtes Einlesen: laut Auftrag keine App gestartet. WebKit von Playwright gegen das Mock dient als Ersatz.
- Bildschirmleser (VoiceOver, NVDA): nur DOM und Rollen geprüft.
- Windows mit Edge und Systemskalierung: nur über die CI (Windows-Job), dort F1.
- 360 px (H4) und sehr lange Ordnernamen in der Karte.

### Aufgeräumt

Wegwerf-Worktree `RagOxide-wt/pruef-libfix-alt` entfernt (`git worktree prune`). Sonde und Konfiguration aus `ui/` des Branch-Worktrees entfernt, Kopie im Scratchpad. Keine Vite-Server mehr auf den Ports 5791 bis 5798.

## Zweiter Durchgang (2026-12-27)

- Bereich: nur die Nacharbeit `ccbe765` („Bibliothek: Test L65 robust (F1, F2), title der Gesamtzeile“). Geändert sind `ui/library/e2e/fixed-progress.spec.ts`, `Overall.svelte` (`<p title={text}>`) und `Library.test.ts` (prüft `title` = Text).
- Umgebung wie im ersten Durchgang. Ports 5799 bis 5802. Wegwerf-Worktree `RagOxide-wt/pruef-libfix-alt2` auf `main`, danach entfernt. Keine App gestartet.
- **Gesamtergebnis: PASS.** F1 und F2 sind behoben, die Gegenprobe bleibt rot, das `title` ist da, keine Regression, CI grün. Die Hinweise H1 bis H3 und H5 aus dem ersten Durchgang bleiben zur Kenntnis bestehen, H4 ist erledigt.

| Nr. | Kriterium | Urteil |
|---|---|---|
| N1 | F1/F2 behoben: Wiederholungen stabil | PASS |
| N2 | Gegenprobe mit dem Stand vor ADR 0331 weiter rot | PASS |
| N3 | Gesamtzeile mit `title` (vollem Text) | PASS |
| N4 | Keine Regression: `lint`, `check`, `test`, E2E der Bibliothek | PASS |
| N5 | CI | PASS |

### N1 Wiederholungen

`playwright test --project=chromium --project=webkit library/e2e/fixed-progress.spec.ts --repeat-each=20`:

| Durchlauf | Ergebnis |
|---|---|
| 6 Worker | 200 von 200 grün (35 s) |
| 12 Worker | 200 von 200 grün (32 s) |
| 12 Worker, dazu Volllast (12 × `yes` auf 12 Kernen) | 200 von 200 grün (46 s) |

Im ersten Durchgang waren es 8 rote von 150. Ursache behoben: Die Uhr steht ab vor dem Laden (`install` mit fester Zeit, `pauseAt` eine Minute voraus statt `Date.now() + 10`). Jeder Zustand, auch das verzögerte Neuladen der Liste, wird über `runUntil` erreicht. Den Endzustand erkennt der Test an den Filterzahlen („In Arbeit 0“, „Fehler n“), die Texte prüft er erst danach. Die Aussage des Tests ist nicht schwächer geworden: Der Pause-Test misst jetzt zusätzlich den Ruhezustand vor dem Lauf.

### N2 Gegenprobe

Den neuen `fixed-progress.spec.ts` unverändert auf `main` (`56cd5fa`) kopiert, Chromium und WebKit: **10 von 10 rot.** 8 davon scheitern an der Lage: „moved by 42, 42 px“ (Beginn, 1280 und 700), „moved by 66, 42 px“ (Pause mit Ruhezustand), „moved by -110, -42 px“ (zwei Ordner, Ende). Die 2 Fälle „failed files and an empty library“ scheitern am fehlenden ruhigen Text („state not reached“), wie zu erwarten.

### N3 `title`

- Im Browser (400 px, en, Szenario `ingest-paused`, Chromium und WebKit): `title` = Text = „7 of 13 files · 0 % · waiting until “Thorough” is done“.
- Unit-Test „L65 …“ prüft `title` = Text für alle ruhigen Texte.
- Damit bleibt bei Kürzung der volle Text samt Wartegrund für Sehende erhalten (H4 erledigt).

### N4 Regression

- `pnpm lint`: sauber.
- `pnpm check`: 536 Dateien, 0 Fehler, 0 Warnungen.
- `pnpm test`: 27 Dateien, 487 Tests grün.
- E2E `library/` in Chromium und WebKit: 62 von 62 grün, L64 (`progress.spec.ts`) eingeschlossen.

### N5 CI

Lauf 52134386302 auf `ccbe765`: alle vier Jobs **success** (ui Windows, Rust Windows, macOS rust and ui, llama-server macOS).

### Hinweis

`docs/todo.md` sagt weiter „Prüfung steht aus“. Das ist beim Merge nachzuziehen (jetzt PASS, L65 weiter Vorschlag bis zur Abnahme durch den Inhaber).

### Nicht geprüft

Wie im ersten Durchgang: echte App, Bildschirmleser, 360 px. Die Echtzeit-Sonde des ersten Durchgangs habe ich nicht wiederholt, weil sich am Produktcode nur das `title` geändert hat.
