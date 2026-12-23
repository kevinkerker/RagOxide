# Bericht Paket M: Dokumentansicht (`ui/viewer`)

Stand 2026-12-12, Branch `paket-m-ui-viewer`, Basis `paket-l-ui-library` (6fbd99f, Paket L), nicht `main`. Kein Commit. Spezifikation: `docs/abnahme-ui-viewer.md`, Fassung 2. Aufbau, Zuordnung Kriterium zu Test, Gegenproben, Testdaten und Auslegungen stehen in `README.md`.

## Was gebaut wurde

Die Dokumentansicht ersetzt den Platzhalter in `Viewer.svelte` (Prop `target` unverändert):

- PDF und Bild mit Lageplan, Ausschnitten aus dem Original (pdf.js 6.5.438, PNG/JPEG direkt, TIFF über utif2 4.1.0), Markierung und Randnummer, Zoom, „Mehr Umgebung“, „Ganze Seite“ mit Seitenzahl, Zoomstufen und „Zur Stelle“.
- DOCX, HTML, Markdown als Text-Ausschnitt und „Ganzes Dokument“; Excel als Raster mit Blattauswahl; PowerPoint als Folientext mit Notizen.
- Alle Zustände der Spezifikation: gefunden, aus der Bibliothek, veraltet (a) und (b) in zwei Blöcken, ungültiger Anker im heutigen Stand, entfernt, Ordner nicht erreichbar, Datei nicht lesbar, ohne Inhalt, zu groß, Seite oder Datei nicht darstellbar, Bildformat unbekannt.
- Laden nach F-M14 (überholte Antworten verworfen, eine offene Quelle), Grenzen nach F-M24, Texte deutsch und englisch, Tastatur und Bildschirmleser.
- Tests (Stand Nacharbeit 2): 90 Komponententests in 5 Dateien, 71 Browser-Tests in 7 Dateien (davon 2 Messungen, die nur mit `VIEWER_MEASURE=1` laufen).

## Messschritt (F-M1)

Kein Haltepunkt erreicht; die CSP aus `app/tauri.conf.json` reicht unverändert.

| Prüfung                                                                                                                                  | Ergebnis                                                                                                                                                                           |
| ---------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Gebautes Bundle hinter der CSP (Kopfzeile auf jeder Antwort, Worker und Module eingeschlossen, `report-uri` für Berichte aus dem Worker) | 0 Verletzungen in der Konsole, 0 Berichte, in allen Bundle-Tests                                                                                                                   |
| pdf.js-Worker als eigene Datei                                                                                                           | geladen (`pdf.worker.min-*.mjs`), `worker-src 'self'` genügt                                                                                                                       |
| Ersatzdecoder von `assets/pdfjs/`                                                                                                        | CCITT (über `jbig2_nowasm_fallback.js`), JBIG2, JPEG 2000 gezeichnet (Anteil Tinte 0,13), `frames-scan.pdf` 0,15                                                                   |
| Boxen über dem Text                                                                                                                      | Amtsblatt S. 40 im Bundle: Anteil 1,0, keine fremden Wörter; `frames-text.pdf` alle 7 Seiten (alle Drehungen, CropBox, negativer Ursprung): Anteil 1,0 je Element                  |
| TIFF über utif2                                                                                                                          | `pages.tif` (3 Seiten, eigene Maße, Anker auf Seite 2), `single.tif`, `ccitt-g4.tif` gezeichnet; `damaged.tif` zeigt Seite 1 und für Seite 2 einen Satz, kein unbehandelter Fehler |

## Prüfbefehle (in `ui/`, Bau, 2026-12-12; Stand nach Nacharbeit 1 und 2 in den gleichnamigen Abschnitten)

| Befehl          | Ergebnis                                                                                                             |
| --------------- | -------------------------------------------------------------------------------------------------------------------- |
| `pnpm lint`     | ohne Fehler und Warnung                                                                                              |
| `pnpm check`    | 529 Dateien, 0 Fehler, 0 Warnungen                                                                                   |
| `pnpm test`     | 26 Dateien, 450 Tests grün (davon `viewer`: 5 Dateien, 75 Tests)                                                     |
| `pnpm build`    | ohne Fehler und Warnung                                                                                              |
| `CI=1 pnpm e2e` | letzter Lauf: 173 grün, 2 übersprungen (Messungen von M), keine Warnung; `ui/e2e/frame.spec.ts` in allen Läufen grün |

Vorläufe von `pnpm e2e` am selben Tag, alle mit fremder Last (siehe „Messwerte“):

- Lauf 1: rot in K, `chat.spec.ts` „KC78 keys a menu … (560 px)“ und „KC78 the thumb held still … (960 px)“. Beide nutzen feste Wartezeiten. Alle 21 KC78-Tests liefen danach einzeln grün.
- Lauf 2: grün. Die Konsole meldete aber einmal die pdf.js-Warnung „Unrecognized ColorSpace object: null“ (arXiv-PDF im Test „page break and split table“). Seitdem setzt M `verbosity: VerbosityLevel.ERRORS`: Eigenheiten eines Dokuments sind keine Warnung der App.
- Lauf 3: rot in L, `library.spec.ts` „L13 a library of 10,000 documents …“ mit 674 ms bei einer festen Schwelle von 500 ms.
- Lauf 4 (oben): grün.

Die Tests von K und L sind unverändert (ADR 0223).

M62: Jeder Browser-Test von M lief zehnmal (`--repeat-each=10`, parallele Worker) und zehnmal unter CPU-Drosselung ×4 (`VIEWER_CPU_THROTTLE=4`, Chromium `Emulation.setCPUThrottlingRate`):

| Lauf                                                                                          | Ergebnis                                                                                                                              |
| --------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------- |
| Alle Browser-Tests von M ×10                                                                  | 579 grün, 1 rot: „keyboard …“ (Tastatur-Scrollen lief noch, als „Zur Stelle“ sprang). Test wartet seither, bis der Kasten stillsteht. |
| Alle Browser-Tests von M ×10, Drosselung ×4                                                   | 580 grün                                                                                                                              |
| Nach der Korrektur: `layout.spec.ts` und `states.spec.ts` ×10 und ×10 gedrosselt              | je 230 grün                                                                                                                           |
| Nach der letzten Änderung (`verbosity` von pdf.js, siehe unten): alle Browser-Tests von M ×10 | 580 grün                                                                                                                              |

Vorher gefundene und behobene Abhängigkeiten von Zeitpunkten: Ein Klick auf eine Marke, während die Antwort noch geschrieben wird, ging verloren, weil K am Ende der Antwort die Quellen neu setzt und damit die Auswahl zurücksetzt (siehe „Anträge“). Die Tests warten jetzt auf das Ende der Antwort (`ask()`) und klicken über `choose()`, bis die Ansicht die Quelle zeigt. Die Bundle-Tests bauen je Worker in einen eigenen Ordner und hören auf einem freien Port.

Die beiden Messungen (M27, M43) laufen nur mit `VIEWER_MEASURE=1` und sind von M62 ausgenommen.

## Nacharbeit 1 (2026-12-12)

Nach der ersten Prüfung (`docs/pruefung/ui-viewer.md`, FAIL mit B1 bis B4, N1, V1 bis V5). Geändert nur in `ui/viewer/` und `ui/vite.config.ts`.

| Punkt           | Änderung                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 | Beleg                                                                                                                                                                                                                                                                                                                                                                                                                       |
| --------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| B1 (M11)        | `render/jump.ts`: `holdPassage` springt, sobald das Ziel steht, und hält es oben, solange sich das Layout ändert (Größen und neue Knoten beobachtet), bis der Nutzer im Kasten scrollt, zeigt oder tippt oder ein neues Ziel kommt. Ziel bei veralteter Quelle: der Rahmen „veraltet“ (`data-jump`), Entscheidung des Projektmanagers; Auslegung im README.                                                                                                                                                              | `e2e/jump.spec.ts`: Abstand zur Oberkante ≤ 2 px nach dem Sprung, zwei Frames später, nach dem Wechsel des Lageplans auf `side` und nach einer Änderung der Fensterbreite; Normalfall (Ausschnitt) und Fall (a) (Rahmen „veraltet“, Überschriften „veraltet“ und „Zitiert bei der Antwort“ sichtbar); Mausrad beendet das Halten. Gemessen: Normalfall Abstand 0 bei `scrollTop` 64, Fall (a) Abstand 0 bei `scrollTop` 12. |
| B2 (M12, F-M3)  | `WholePages.svelte`: öffnet an der Stelle nur, wenn sie auf der Startseite beginnt, sonst an der angeklickten Seite.                                                                                                                                                                                                                                                                                                                                                                                                     | pdf („a page clicked in the page map“): TableFormer, Element 16, Klick „Seite 2 von 16“ → Seitenfeld „2“, Seite 2 oben im Kasten; Klick auf Seite 1 → Stelle sichtbar, Feld „1“.                                                                                                                                                                                                                                            |
| B3 (M64)        | Lizenzen der Ersatzdecoder geprüft und mitgeliefert (in Nacharbeit 2 wieder aus dem Bundle genommen, Texte gehören in die Hinweisdatei von Paket O), Hinweis an Paket O ergänzt (siehe „Abhängigkeiten und Lizenzen“, Antrag 5).                                                                                                                                                                                                                                                                                         | bundle („JBIG2 and JPEG 2000 load their decoder …“) prüft die vier Dateien im Bundle.                                                                                                                                                                                                                                                                                                                                       |
| B4 (M67)        | `source.path` der 20 Parser-JSON relativ zum Repository, `make_parser_json.py` schreibt ihn so; `rules.test.ts` sucht auch in `testdata/**/*.json` und `*.py`.                                                                                                                                                                                                                                                                                                                                                           | rules („no user or session paths“); Gegenprobe mit absolutem Pfad in `cjk.pdf.json` rot.                                                                                                                                                                                                                                                                                                                                    |
| N1              | Belegtests nach dem Wortlaut: M10 (`mock:citation-gap` über die Marken, also `evidence.select`; Randnummer, Marke und Zeile der Quellenliste stimmen), M37 (Zitat auf anderer Seite: Markierung an der umgerechneten Box, nichts sonst markiert; `io`: Lesefassung aus dem neuen Inhalt; `content` null: Zustand nach F-M9 ohne `document_file`), M38 (1) bis (4), M42 (Ordner per `setReachable` und `scope_changed` unerreichbar und wieder erreichbar; `evidence.open` und danach neu eingelesen: keine zwei Blöcke). | views („mock:citation-gap“), paged (drei Tests „read again …“, zwei Tests M42), text („M38 (1)“ bis „M38 (4)“)                                                                                                                                                                                                                                                                                                              |
| V1 (W3)         | Antrag 6 mit Nachstellung (Hülle und K unverändert).                                                                                                                                                                                                                                                                                                                                                                                                                                                                     | –                                                                                                                                                                                                                                                                                                                                                                                                                           |
| V2 (F-M18, M56) | „+“ als `Icon` „plus“ aus `$shell`; „−“ selbst gezeichnet, Größe aus Tokens statt `width="18"`.                                                                                                                                                                                                                                                                                                                                                                                                                          | rules („only tokens“)                                                                                                                                                                                                                                                                                                                                                                                                       |
| V3 (M61)        | Tests für G6, G8, G12, G13, G14, G16, G19, G21, E5; jede Gegenprobe einmal ausgeführt, alle rot (README, „Gegenproben“, Abschnitt Nacharbeit 1).                                                                                                                                                                                                                                                                                                                                                                         | –                                                                                                                                                                                                                                                                                                                                                                                                                           |
| V4 (M24)        | Bundle-Test verlangt beim Berliner Scan (Tabelle a) genau den Tabellensatz, bei den übrigen Bildern genau den Textsatz.                                                                                                                                                                                                                                                                                                                                                                                                  | bundle („de-gvbl-berlin-1954-s0293.jpg: decoded …“)                                                                                                                                                                                                                                                                                                                                                                         |
| V5 (M62)        | `throttle(page)` aus `e2e/fixtures.ts` auch für die Seiten aus `browser.newContext` (views „screen scale 1.5“, bundle `run()` der Messung M43).                                                                                                                                                                                                                                                                                                                                                                          | –                                                                                                                                                                                                                                                                                                                                                                                                                           |

Prüfbefehle nach der Nacharbeit (in `ui/`, 2026-12-12):

| Befehl                                                                             | Ergebnis                                                                                |
| ---------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------- |
| `pnpm install --frozen-lockfile`                                                   | „Lockfile is up to date“                                                                |
| `pnpm lint`                                                                        | ohne Fehler und Warnung                                                                 |
| `pnpm check`                                                                       | 530 Dateien, 0 Fehler, 0 Warnungen                                                      |
| `pnpm test`                                                                        | 26 Dateien, 465 Tests grün (davon `viewer`: 5 Dateien, 90 Tests)                        |
| `pnpm build`                                                                       | ohne Fehler und Warnung                                                                 |
| `CI=1 pnpm e2e`                                                                    | 178 grün, 2 übersprungen (Messungen von M), im ersten Lauf; `ui/e2e/frame.spec.ts` grün |
| `CI=1 pnpm exec playwright test viewer/e2e --repeat-each=10`                       | 630 grün, 20 übersprungen (Messungen), 0 rot                                            |
| `CI=1 VIEWER_CPU_THROTTLE=4 pnpm exec playwright test viewer/e2e --repeat-each=10` | 630 grün, 20 übersprungen (Messungen), 0 rot                                            |

M44 ist neu gemessen (Tabelle unter „Messwerte“): Startteil +25,1 kB gzip, die vier neuen Lizenzdateien zusammen 16,9 kB roh, nie geladen (in Nacharbeit 2 wieder entfernt). M43 und M27 sind nicht neu gemessen; die Änderungen berühren das Zeichnen nicht.

Nicht geprüft in der Nacharbeit: wie im Abschnitt „Offen und nicht geprüft“.

## Nacharbeit 2 (2026-12-12)

Nach der zweiten Prüfung (`docs/pruefung/ui-viewer.md`, „Zweiter Durchgang“, PASS mit V6 bis V8 und K1) und Kevins Entscheidungen vom 2026-12-12. Erweiterungen des Umfangs ausdrücklich freigegeben: `ui/pnpm-workspace.yaml`, `.gitattributes`, `ui/shell/tokens.css`, `ui/chat/` (für W3, ADR 0289).

| Punkt          | Änderung                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          |
| -------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| V6 (M62)       | views („image kind from the bytes …“): `test.slow()`; fünf Antworten mit je einem Bild nacheinander brauchen gedrosselt mit vielen Workern mehr als das Budget eines Tests.                                                                                                                                                                                                                                                                                                                                                                       |
| V7 (M11)       | `render/jump.ts`: ein `scroll`, der nicht von der eigenen Ausrichtung kommt, beendet das Halten (Bildschirmleser, Suche, Tab). Ein Scroll, weil der Kasten kürzer wurde, zählt nicht. `Viewer.svelte`: `overflow-anchor: none` am Scrollkasten, sonst wäre das Scroll-Anchoring des Browsers ein Scroll von außen. Test jump („a scroll from outside …“): `scrollTop` von außen beendet das Halten, eine Größenänderung danach holt das Ziel nicht zurück.                                                                                        |
| V8 (M11)       | Neue Tests in jump: Zeigen (`pointerdown`), Taste (`keydown`), Zielwechsel (12 Wechsel, danach genau ein Beobachter am Kasten). Der Normalfall prüft das Halten zusätzlich über eine reine Größenänderung über dem Ziel; die Gegenprobe H8 (ohne `ResizeObserver`) ist jetzt rot.                                                                                                                                                                                                                                                                 |
| K1             | Zeilenzahl `ui/vite.config.ts`: in Nacharbeit 1 waren es 45 neue Zeilen, nicht 39; nach dem Entfernen der Decoder-Lizenzen sind es wieder 39 (Abschnitt M69).                                                                                                                                                                                                                                                                                                                                                                                     |
| M69, Lizenzen  | Die vier Decoder-Lizenzen sind wieder aus `pdfjsAssets()` entfernt; unter `assets/pdfjs/` liegen nur die drei Lizenzen nach F-M26. `bundle.spec.ts` verlangt genau diese drei. Die Liste für die Hinweisdatei von Paket O steht in Antrag 5, mit der Pflicht, die Texte der Decoder-Lizenzen aufzunehmen.                                                                                                                                                                                                                                         |
| M38 (1)        | Unverändert; Kevin passt die Spezifikation an.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    |
| Antrag 1 (M64) | `ui/pnpm-workspace.yaml` (neu, 5 Zeilen) mit `ignoredOptionalDependencies: ["@napi-rs/canvas"]`.                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| Antrag 2       | `.gitattributes`: `ui/viewer/testdata/*.pdf`, `*.tif`, `*.png` als `binary` (`git check-attr`: die JSON bleiben `text: auto`).                                                                                                                                                                                                                                                                                                                                                                                                                    |
| Antrag 3 (W5)  | `ui/shell/tokens.css`: `--color-tray-border` (`light-dark(#57534b, #7d776d)`, 6,30:1 hell, 3,83:1 dunkel auf `--color-side`) und `--color-ink-frame` (`light-dark(#1f4e8c, #9dbdf0)`). M nimmt sie statt `--color-field-on-side` (Ränder der Knöpfe auf den Ablagen, Seitenknöpfe im Lageplan) und `--color-accent` (Tintenrahmen in Ausschnitt, Ganzer Seite und Lageplan).                                                                                                                                                                      |
| Antrag 6 (W3)  | Umgesetzt nach ADR 0289 (Entscheidung Kevin, 2026-12-12), nur in `ui/chat/`, Hülle unverändert: `keepingOpened(change)` in `ui/chat/state.svelte.ts` merkt sich ein aus der Bibliothek geöffnetes Dokument (Ziel ohne Quellennummer) und öffnet es wieder, wenn `change` die Ansicht geleert hat. Genutzt um den Block in `finish()` (Chat wechseln, Titel, Quellen) und um `setSources` im Effekt `wanted` in `ui/chat/Chat.svelte`. Belegtest states („opened from the library while an answer runs …“) für PDF und DOCX mit `mock:slow-write`. |

Zu W3: Kevins erste Regel (ADR 0268) „K setzt die Quellen am Ende einer Antwort nur, wenn die Route `chat` aktiv ist“ greift nicht. `evidence.open` wechselt selbst auf die Route `chat` (`ui/shell/workspace.svelte.ts`, `open`), die Bedingung ist also immer erfüllt, wenn das Dokument steht. Belegt mit dem Belegtest, je zweimal für PDF und DOCX (`--repeat-each=2`), ausgehend von `ui/chat/` der Basis:

| Variante in `ui/chat/`                                                                               | Ergebnis                                                         |
| ---------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------- |
| R0: unverändert                                                                                      | 4 von 4 rot: das Dokument fehlt schon, während die Antwort läuft |
| R1: `evidence.setSources` in `finish()` und im Effekt `wanted` nur bei `navigation.route === "chat"` | 4 von 4 rot, gleiche Stelle                                      |
| R2: wie R1, dazu der ganze Block in `finish()` (`openChat`, Titel, Quellen) nur auf der Route `chat` | 4 von 4 rot, gleiche Stelle                                      |

Geleert wird die Ansicht schon beim Öffnen: `evidence.open` wechselt auf `chat`, K wird neu eingehängt, und der Effekt `wanted` setzt die Quellen der laufenden Antwort, weil sie von den angezeigten abweichen. Am Ende leert `finish()` die Ansicht ein zweites Mal (`workspace.openChat` ruft `evidence.clear()`, danach `setSources`). Beide Stellen laufen auf der Route `chat`. Kevin hat darauf `keepingOpened` an beiden Stellen beschlossen (ADR 0289, ersetzt ADR 0268); damit ist der Belegtest grün.

Lock: Mit dem Ausschluss fallen gegenüber dem Lock der Nacharbeit 1 136 Zeilen weg und 12 kommen dazu. Weg sind die Einträge von `@napi-rs/canvas` 1.2.1 und seinen elf Plattformpaketen (je ein Block unter `packages` und `snapshots`), der Block `optionalDependencies` von `pdfjs-dist` und der optionale Peer von jsdom (`jsdom@31.0.1(@napi-rs/canvas@1.2.1)` wird `jsdom@31.0.1`, ebenso in den Schlüsseln von vitest und `@testing-library/svelte`). Neu ist der Block `ignoredOptionalDependencies`. pnpm ließ den Peer von jsdom auch mit `--fix-lockfile` und `dedupe` stehen; er ist von Hand entfernt. Danach lässt ein `pnpm install` ohne `--frozen-lockfile` die Datei unverändert. Gegenüber der Basis 6fbd99f hat das Lock nur 27 neue Zeilen (`pdfjs-dist`, `utif2`, `pako`, Ausschluss). Rust ist nicht berührt: `Cargo.toml`, `Cargo.lock` und `deny.toml` sind gegenüber der Basis unverändert; `cargo deny check` im Worktree: `bans`, `licenses` und `sources` ok, `advisories` rot mit denselben Befunden wie auf der Basis (RUSTSEC-2026-0628 calamine, RUSTSEC-2026-0649/0650/0659 und gelöschte Versionen von serde; der Fix 24a73cd liegt erst auf `main`). Der Ausschluss betrifft nur npm und ändert daran nichts.

Gegenproben (README, „Gegenproben“, Abschnitt Nacharbeit 2): sieben, jede einmal ausgeführt, alle rot (H1, H2, H3, H8, V7, W3, M69).

Prüfbefehle nach der Nacharbeit (in `ui/`, 2026-12-12):

| Befehl                                                                                         | Ergebnis                                                                                                                   |
| ---------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------- |
| `pnpm install --frozen-lockfile`                                                               | „Lockfile is up to date“                                                                                                   |
| `pnpm lint`                                                                                    | ohne Fehler und Warnung                                                                                                    |
| `pnpm check`                                                                                   | 530 Dateien, 0 Fehler, 0 Warnungen                                                                                         |
| `pnpm test`                                                                                    | 26 Dateien, 465 Tests grün (davon `viewer`: 5 Dateien, 90 Tests)                                                           |
| `pnpm build`                                                                                   | ohne Fehler und Warnung                                                                                                    |
| `CI=1 pnpm e2e`                                                                                | 184 grün, 2 übersprungen (Messungen von M), im ersten Lauf; `ui/e2e/frame.spec.ts` und alle Tests von K (KC78 21-mal) grün |
| `CI=1 pnpm exec playwright test viewer/e2e --repeat-each=10`                                   | 690 grün, 20 übersprungen (Messungen), 0 rot                                                                               |
| `CI=1 VIEWER_CPU_THROTTLE=4 pnpm exec playwright test viewer/e2e --repeat-each=10 --workers=4` | 690 grün, 20 übersprungen (Messungen), 0 rot                                                                               |

M44 ist neu gemessen (Tabelle unter „Messwerte“): Startteil +25,2 kB gzip (Nacharbeit 1: +25,1 kB); unter `assets/pdfjs/` wieder drei Lizenzdateien mit 25,9 kB roh. M43 und M27 sind nicht neu gemessen; die Änderungen berühren das Zeichnen nicht.

Nicht geprüft in der Nacharbeit: wie im Abschnitt „Offen und nicht geprüft“. Die zwei neuen Tokens stehen mit Kontrast in der Tokenbeschreibung von `ui/README.md` (ADR 0270).

## Messwerte

Last während der Messungen: Auf dem Rechner lief in einer anderen Sitzung `cargo test --workspace` (Übersetzen von `lance_index`), CPU-Last etwa 70 %. Keine künstliche Last. Gebautes Bundle, Edge, 1440 × 900.

**M43 Tempo** (Zeitstempel im Seitenkontext vor dem Klick bis `performance.mark("ragoxide-viewer-excerpt")`, zehn Läufe):

| Fall                                                         | Median | Höchstwert | Ziel    |
| ------------------------------------------------------------ | ------ | ---------- | ------- |
| Amtsblatt (2,4 MB), erstes Öffnen, pdf.js noch nicht geladen | 278 ms | 300 ms     | ≤ 1,5 s |
| weitere Fundstelle desselben Dokuments                       | 38 ms  | 48 ms      | ≤ 0,5 s |

Ein früherer Lauf ohne fremde Last ergab 231 / 249 ms und 37 / 44 ms.

**M27 „Ganzes Dokument“ mit 10.000 Elementen** (gebautes Bundle, zehn Läufe; Zeit vom Klick, bis die Markierung im sichtbaren Bereich steht):

- Stelle sichtbar: Median 492 ms, Höchstwert 638 ms (Ziel ≤ 1 s).
- Längster Frame beim Scrollen mit dem Mausrad (20 Schritte in 2 s): Median 175 ms, Höchstwert 392 ms.

Die Ansicht bleibt bedienbar, ruckelt beim schnellen Scrollen aber merklich; es gibt keine Virtualisierung der Liste. Komponententest in jsdom: 2282 ms (jsdom ist kein Maßstab für den Browser).

**M44 Bundle** (`pnpm build`, verglichen mit dem Build der Basis 6fbd99f; gzip Stufe 9; Stand Nacharbeit 2):

| Datei                                      | roh              | gzip             | geladen                       |
| ------------------------------------------ | ---------------- | ---------------- | ----------------------------- |
| Startteil `assets/index-*.js`              | 427,2 kB (+78,6) | 130,2 kB (+23,3) | beim Start                    |
| Startteil `assets/index-*.css`             | 79,3 kB (+17,9)  | 10,8 kB (+1,9)   | beim Start                    |
| `assets/engine-*.js` (pdf.js)              | 458,0 kB         | 135,6 kB         | erstes PDF                    |
| `assets/pdf.worker.min-*.mjs`              | 1271,9 kB        | 379,2 kB         | erstes PDF                    |
| 168 Zeichentabellen, je ein Chunk          | 1565,7 kB        | 1068,2 kB        | wenn ein PDF sie braucht      |
| 14 Standardschriften, je ein Chunk         | 1033,3 kB        | 620,7 kB         | wenn ein PDF sie braucht      |
| `assets/pdfjs/jbig2_nowasm_fallback.js`    | 132,4 kB         | 41,8 kB          | erste CCITT- oder JBIG2-Seite |
| `assets/pdfjs/openjpeg_nowasm_fallback.js` | 338,5 kB         | 90,0 kB          | erste JPEG-2000-Seite         |
| `assets/tiff-*.js` (utif2 mit pako)        | 107,1 kB         | 38,8 kB          | erstes TIFF                   |
| `assets/load-*.js` (Bilder)                | 1,7 kB           | 0,9 kB           | erstes Bild                   |
| Lizenzdateien unter `assets/pdfjs/` (3)    | 25,9 kB          | 9,9 kB           | nie                           |

Der Startteil wächst um 25,2 kB gzip (Ziel ≤ 30 kB; neu gemessen in Nacharbeit 2, in Nacharbeit 1 25,1 kB, beim Bau 24,8 kB; die 0,1 kB kommen aus `keepingOpened` in K, das im Startteil liegt) Das Bundle wird um etwa 4,9 MB roh größer, fast alles Zeichentabellen, Schriften und pdf.js; geladen wird davon nur, was ein Dokument braucht.

**M45 Große Dateien:**

- Grenzen geprüft mit Stubs: `document_file` bei 200.000.000 Byte (PDF) und 100.000.000 Byte (Bild) gerufen, bei je einem Byte mehr nicht; bei `null` gerufen.
- Eine Bildseite über 200 MP wird nicht dekodiert; die übrigen Seiten eines TIFF erscheinen.
- Unter der Grenze, Dev-Server, drei Läufe, Werte in ms:

| Schritt                                                                    | 320-Seiten-PDF  | Bild 8000 × 6400 (51,2 MP) |
| -------------------------------------------------------------------------- | --------------- | -------------------------- |
| erste Fundstelle gezeichnet                                                | 902 / 932 / 969 | 519 / 506 / 484            |
| ein Zoomschritt                                                            | 28 / 42 / 40    | 45 / 45 / 39               |
| „Ganze Seite“, 10 Mausradschritte bis zu einer gezeichneten späteren Seite | 388 / 426 / 405 | 88 / 87 / 97 (öffnen)      |
| Wechsel zu einer Fundstelle auf Seite 300                                  | 48 / 56 / 61    | –                          |
| zurück vom Bild zum PDF (lädt neu, F-M14)                                  | 353 / 366 / 390 | –                          |

In „Ganze Seite“ zeichnet die Ansicht nur die sichtbaren Seiten: Bei Seite 150 sind 3 Seiten gezeichnet (148 bis 152 erlaubt).

**M55 Kontrast** (`layout.spec.ts`, jeder Zustand, 4 Breiten × hell/dunkel × de/en):

- Texte: schlechtester Wert 6,30:1 (hell) und 6,32:1 (dunkel).
- Linien von Bedienelementen, Markierungsrahmen, gestrichelte Markierung, Randnummern: 6,30:1 (hell) und 7,80:1 (dunkel).
- Bedienelemente: alle mindestens 44 × 44 px.
- Gemessen gegen die Fläche dahinter (Papier oder Ablage). Auf dem vergilbten Scan ist der Rahmen gegen das Papier gemessen, nicht gegen die Bildpixel.

## Bildschirmfotos

Nicht im Repo. Sie liegen im Ordner `shots-final` des Bau-Laufs (Lauf mit `SCREENSHOT_DIR`, Pfad in der Übergabe an den Projektmanager):

- M13: `viewer-amtsblatt-p40.png`, `viewer-frames-text-p1.png` bis `-p7.png`, `bundle-amtsblatt-p40.png`.
- M24: `views-chat-scan-1.png`, `bundle-de-gvbl-berlin-1954-s0293.jpg.png`, Bildseiten `bundle-*.tif.png`.
- M57: `m57-<Breite>-<hell|dunkel>-<de|en>-<Zustand>.png`, 144 Bilder.
- Weitere Zustände: `views-*.png`, `states-*.png`, `bundle-*.png`.

## Abhängigkeiten und Lizenzen (M64)

| Paket        | Version                       | Zweck                               | Lizenz       | Größe im Bundle (gzip)     |
| ------------ | ----------------------------- | ----------------------------------- | ------------ | -------------------------- |
| `pdfjs-dist` | 6.5.438 (fest)                | PDF zeichnen, Textschicht für Tests | Apache-2.0   | 135,6 kB + Worker 379,2 kB |
| `utif2`      | 4.1.0 (fest)                  | TIFF dekodieren                     | MIT          | zusammen mit pako 38,8 kB  |
| `pako`       | 1.0.11 (mitgezogen von utif2) | Deflate in TIFF                     | MIT AND Zlib | in `tiff-*.js`             |

- Alle Lizenzen (Apache-2.0, MIT, Zlib) stehen in `allow` von `deny.toml`. `deny.toml` prüft nur Crates und bleibt unverändert.
- Keine weitere npm-Abhängigkeit, auch keine Entwicklungsabhängigkeit. Testdateien erzeugt ein Python-Skript mit Pillow außerhalb von npm.
- `@napi-rs/canvas` (optionale Abhängigkeit von pdfjs-dist, nur für pdf.js unter Node) ist seit Nacharbeit 2 ausgeschlossen: `ui/pnpm-workspace.yaml` mit `ignoredOptionalDependencies` (Freigabe Kevin, 2026-12-12). Es wird nicht mehr installiert (rund 38 MB weniger), und jsdom hat wieder keine echte Leinwand wie in der Basis.
- `pnpm install --frozen-lockfile` läuft („Lockfile is up to date“).

Mitgelieferte Daten (F-M26, ADR 0219), unverändert aus `pdfjs-dist` 6.5.438:

- Zeichentabellen (168 `.bcmap`, Adobe, BSD-3-Clause): Lizenz unter `dist/assets/pdfjs/cmaps/LICENSE`.
- Standardschriften (Foxit-Lizenz für `Foxit*.pfb`, SIL OFL 1.1 für `Liberation*.ttf`): Lizenzen unter `dist/assets/pdfjs/standard_fonts/LICENSE_FOXIT` und `LICENSE_LIBERATION`.
- Ersatzdecoder, aus `pdfjs-dist/wasm/` (Nacharbeit 1, B3):

| Datei                                          | Herkunft                                                   | Lizenz                                                                                                      | Lizenztext in `pdfjs-dist/wasm/`             |
| ---------------------------------------------- | ---------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------- | -------------------------------------------- |
| `jbig2_nowasm_fallback.js` (JBIG2, auch CCITT) | JBIG2-Decoder von PDFium, für pdf.js von Mozilla übersetzt | PDFium: BSD-3-Clause mit Teilen unter Apache-2.0 (beides in `LICENSE_JBIG2`); Anpassung Mozilla: Apache-2.0 | `LICENSE_JBIG2`, `LICENSE_PDFJS_JBIG2`       |
| `openjpeg_nowasm_fallback.js` (JPEG 2000)      | OpenJPEG, für pdf.js von Mozilla übersetzt                 | OpenJPEG: BSD-2-Clause; Anpassung Mozilla: BSD-2-Clause                                                     | `LICENSE_OPENJPEG`, `LICENSE_PDFJS_OPENJPEG` |

Die beiden Dateien sind generiert und tragen keinen Lizenzkopf. Die BSD-Lizenzen verlangen, dass jede Weitergabe in Binärform den Copyright-Vermerk und die Bedingungen in Dokumentation oder Begleitmaterial wiedergibt; Apache-2.0 verlangt die Lizenz bei jeder Weitergabe. Nach Kevins Entscheidung vom 2026-12-12 (Nacharbeit 2) stehen diese Texte gesammelt in der Hinweisdatei des Installers (Paket O, Antrag 5), nicht einzeln im Bundle. Das Plugin `pdfjsAssets()` liefert wieder nur die Lizenzen nach F-M26 (Zeichentabellen, Standardschriften); `bundle.spec.ts` („JBIG2 and JPEG 2000 load their decoder …“) prüft, dass unter `assets/pdfjs/` genau diese drei Lizenzdateien liegen.

## Änderung an `ui/vite.config.ts` (M69)

`git diff 6fbd99f -- ui/vite.config.ts`: 39 Zeilen neu, 1 Zeile geändert, nur nach ADR 0218 (Stand Nacharbeit 2; mit den Decoder-Lizenzen der Nacharbeit 1 waren es 45 neue Zeilen, K1):

- Neu ist die Funktion `pdfjsAssets()` (Plugin `ragoxide-pdfjs-assets`). Sie legt beim Bauen (`generateBundle`) `jbig2_nowasm_fallback.js`, `openjpeg_nowasm_fallback.js`, `cmaps/LICENSE`, `standard_fonts/LICENSE_FOXIT` und `standard_fonts/LICENSE_LIBERATION` unverändert aus `node_modules/pdfjs-dist` unter `assets/pdfjs/` ab. Die vier Decoder-Lizenzen aus Nacharbeit 1 sind in Nacharbeit 2 wieder entfernt (siehe „Abhängigkeiten und Lizenzen“).
- Der Dev-Server liefert dieselben Dateien unter `/assets/pdfjs/` (`configureServer`).
- Geändert ist nur die Zeile `plugins: [svelte(), svelteTesting(), fontLicence(), pdfjsAssets()]`.

## Abweichungen vom Entwurf

Keine bewussten. Die Auslegungen offener Punkte stehen mit Kriterium in `README.md`, „Abweichungen vom Entwurf und Auslegungen“. Die Farben des Entwurfs für Ablageknöpfe und Tintenrahmen haben seit Nacharbeit 2 eigene Tokens (Antrag 3).

## Anträge und Wünsche

Stand Nacharbeit 2: Anträge 1, 2, 3 und 6 sind nach Kevins Freigabe vom 2026-12-12 umgesetzt (Abschnitt „Nacharbeit 2“; Antrag 6 nach ADR 0289); 4 und 5 bleiben offen bzw. Hinweis.

1. **Optionale Abhängigkeit `@napi-rs/canvas`** (M64, umgesetzt in Nacharbeit 2): In `ui/pnpm-workspace.yaml` `ignoredOptionalDependencies: ["@napi-rs/canvas"]` oder gleichwertig in `ui/package.json` (`pnpm.ignoredOptionalDependencies`). Spart rund 38 MB und hält jsdom ohne echte Leinwand wie vorher. Für die Hülle bzw. den Projektmanager.
2. **`.gitattributes`** (ADR 0224, umgesetzt in Nacharbeit 2 mit `binary` für `*.pdf`, `*.tif`, `*.png`): `ui/viewer/testdata/** -text` (oder `binary` für `*.pdf *.tif *.png`), damit Git die selbst erzeugten Binärdateien nie umschreibt.
3. **Tokens für die Ablage** (W5, M56, umgesetzt in Nacharbeit 2 als `--color-tray-border` und `--color-ink-frame`):
   - Wunsch an die Hülle: Token für den Rand der Knöpfe auf der Ablage (`#57534B` / `#7D776D`). Heute nimmt M `--color-field-on-side`, mit 6,30:1 bzw. 7,80:1 gemessen.
   - Wunsch: Token für den Tintenrahmen `#1F4E8C`. M nimmt `--color-accent`; auf dem Papier, das immer hell bleibt, ist das genau `#1f4e8c`.
4. **Auswahl während der Antwort** (Paket K):
   - Befund: Wählt der Nutzer eine Quelle, während die Antwort noch geschrieben wird, setzt K am Ende der Antwort die Quellen neu, und die Dokumentansicht springt zurück auf „Noch keine Fundstelle gewählt“.
   - Vorschlag: `evidence.setSources` behält die gewählte Nummer, wenn sie in den neuen Quellen vorkommt, oder K setzt die endgültigen Quellen ohne Zurücksetzen.
   - Die Tests von M warten daher auf das Ende der Antwort.
5. **Paket O** (Hinweis):
   - O ändert nach ADR 0250 ebenfalls `ui/vite.config.ts`; beim Zusammenführen bleibt das Plugin `pdfjsAssets()` mit seinem Eintrag in `plugins` erhalten.
   - Die CSP in `app/tauri.conf.json` braucht für M keine Änderung (F-M1). Sie muss weiter `worker-src 'self' blob:` und `img-src 'self' blob: data:` enthalten.
   - In die Hinweise zum Installer (Drittanbieter-Lizenzen) gehören aus M:
     - `pdfjs-dist` 6.5.438: Apache-2.0 (`node_modules/pdfjs-dist/LICENSE`).
     - `utif2` 4.1.0: MIT.
     - `pako` 1.0.11: MIT AND Zlib.
     - Ersatzdecoder: `LICENSE_JBIG2` (PDFium, BSD-3-Clause und Apache-2.0), `LICENSE_PDFJS_JBIG2` (Mozilla, Apache-2.0), `LICENSE_OPENJPEG` (OpenJPEG, BSD-2-Clause), `LICENSE_PDFJS_OPENJPEG` (Mozilla, BSD-2-Clause).
     - Zeichentabellen: `cmaps/LICENSE` (Adobe, BSD-3-Clause).
     - Standardschriften: `standard_fonts/LICENSE_FOXIT` (Foxit), `standard_fonts/LICENSE_LIBERATION` (SIL OFL 1.1).
   - Die Hinweisdatei des Installers muss die vollständigen Texte der vier Decoder-Lizenzen enthalten (BSD: Copyright-Vermerk und Bedingungen bei jeder Weitergabe in Binärform; Apache-2.0: Lizenztext). Sie liegen nicht im Bundle (Entscheidung Kevin, 2026-12-12), sondern in `node_modules/pdfjs-dist/wasm/`.
   - Im Bundle unter `assets/pdfjs/` liegen nur die Lizenzen der Zeichentabellen und Standardschriften (F-M26); auch sie gehören in die Hinweisdatei. Die Texte für `pdfjs-dist`, `utif2` und `pako` stehen in deren Paketen unter `node_modules`.

6. **`evidence.open` neben den Quellen von K** (W3, an Hülle und K; Nacharbeit 1, V1): umgesetzt nach ADR 0289.
   - Befund: Ein aus der Bibliothek geöffnetes Dokument verschwindet, solange im aktiven Chat eine Antwort läuft, und die Ansicht zeigt „Noch keine Fundstelle gewählt“. Nach dem Ende der Antwort bleibt es geschlossen; der Nutzer muss es erneut öffnen.
   - Nachgestellt im Browser (Dev-Server mit Mock, 1440 × 900, 2026-12-12):
     1. Neuer Chat, Frage „Wie oft wird ein Gerät geprüft? mock:slow-write“ senden; die Antwort läuft rund 16 s.
     2. Während „Abbrechen“ sichtbar ist: Bibliothek öffnen, Gruppen aufklappen, „pruefordnung.pdf“ anklicken.
     3. Die App wechselt auf die Route Chat. Die Ansicht zeigt ab 0,1 s nach dem Klick und auch nach dem Ende der Antwort (16 s) „Noch keine Fundstelle gewählt“, keine Seite.
     4. Gegenprobe: Dieselben Schritte nach dem Ende der Antwort zeigen das Dokument ab 0,6 s und behalten es.
   - Ursache laut Spezifikation (W3): `evidence.open` lässt die Quellen der Antwort stehen, und K setzt sie mit `evidence.setSources` neu, sobald sich die Quellen der aktiven Antwort ändern; `setSources` leert das Ziel.
   - Vorschlag: `evidence.open` leert die Quellen, sodass die Liste nicht mehr zu einer Antwort gehört, oder K setzt die Quellen nur neu, wenn die Ansicht eine Fundstelle zeigt bzw. auf der Route `chat` eine Antwort aktiv gewählt ist. Alternativ lässt `setSources` ein Ziel ohne Fundstelle (`number: null`) stehen.
   - Erste Entscheidung vom 2026-12-12 (ADR 0268: „K setzt die Quellen am Ende einer Antwort nur, wenn die Route `chat` aktiv ist“) griff nicht: `evidence.open` wechselt selbst auf `chat`, und K leert die Ansicht an zwei Stellen, die beide auf `chat` laufen (Effekt `wanted` beim Einhängen, `finish()` am Ende). Belege im Abschnitt „Nacharbeit 2“ (Varianten R0 bis R2, je 4 von 4 rot).
   - Umgesetzt nach ADR 0289 (nur `ui/chat/`, Hülle unverändert): K merkt sich vor dem Setzen der Quellen ein Ziel ohne Quellennummer (aus der Bibliothek geöffnet) und öffnet es danach wieder, wenn die Ansicht leer ist. Eine Hilfsfunktion in `ui/chat/state.svelte.ts` (11 Zeilen mit Kommentar), aufgerufen um den Block in `finish()` und um `setSources` im Effekt `wanted` in `ui/chat/Chat.svelte`:

     ```ts
     export function keepingOpened(change: () => void): void {
       const opened = evidence.target?.number === null ? evidence.target : null;
       change();
       if (opened !== null && evidence.target === null) evidence.open(opened);
     }
     ```

     Der Belegtest ist damit grün (PDF und DOCX), die Tests von K (darunter KC78) bleiben grün, und die Gegenprobe (Wiederöffnen entfernt) macht ihn rot. Wählt der Nutzer eine Quelle, ersetzt sie das Dokument wie bisher.

   - Hinweis (Nebenbefund, nicht geändert): `finish()` ruft `workspace.openChat`, das auf die Route `chat` wechselt (`navigate("chat")` in `ui/shell/workspace.svelte.ts`). Endet die erste Antwort eines neuen Chats, während der Nutzer in der Bibliothek ist, holt K ihn in den Chat zurück. Geprüft im Browser (Mock, 2026-12-12): Frage mit `mock:slow-write` in einem neuen Chat, dann `#/library`; die Route springt nach 16,5 s, mit dem Ende der Antwort, auf `#/chat`. Das war vor M so und ist nicht geändert.
   - Belegtest: states („opened from the library while an answer runs …“, PDF und DOCX).

Hülle, Schnittstelle und CSP fehlt sonst nichts.

## Grenzen gegenüber `main` (M63)

- Gegenüber der Basis 6fbd99f sind nur `ui/viewer/`, `ui/package.json`, `ui/pnpm-lock.yaml` und `ui/vite.config.ts` geändert oder neu, dazu nach ausdrücklicher Erweiterung des Umfangs durch Kevin (2026-12-12, Nacharbeit 2) `ui/pnpm-workspace.yaml` (neu), `.gitattributes`, `ui/shell/tokens.css` (zwei Tokens) mit ihrer Beschreibung in `ui/README.md`, sowie `ui/chat/state.svelte.ts` und `ui/chat/Chat.svelte` (W3, ADR 0289). Es gibt kein `ui/public/`, und `app/`, `kb-core/`, `Cargo.toml`, `Cargo.lock`, `deny.toml` sowie die übrigen gesperrten Teile von `ui/` sind unverändert.
- `git diff main...` zeigt heute zusätzlich die Dateien von Paket L, weil L noch nicht auf `main` liegt.

## Offen und nicht geprüft

- **Desktop-App** (Tauri mit CSP und Worker): nicht gebaut, NICHT TESTBAR. Geprüft ist das gebaute Bundle hinter einem Server mit derselben Policy (M47).
- **Bildschirmleser**: nicht mit einem echten Gerät geprüft. Geprüft sind Rollen, Namen, `mark`, Textalternativen und die Ansage im Test.
- **Echte Windows-Skalierung**: nicht geprüft, nur `deviceScaleFactor` 1,5 im Browser (M14).
- **`forced-colors` (Kontrastdesign) und macOS**: nicht geprüft.
- **Feste Messung des Scrollens in „Ganzes Dokument“** (M27): 392 ms längster Frame. Es gibt keine Schwelle in der Spezifikation; eine Virtualisierung wäre der nächste Schritt, falls das stört.
- **`ui/e2e/frame.spec.ts`** (bekannt wackelig): siehe Ergebnis `pnpm e2e` oben.

## Nacharbeit B16: E2E zusätzlich in WebKit (2026-12-23, ADR 0306, M60-mac)

Branch `e2e-webkit`. Die ganze Suite läuft zusätzlich im Playwright-Projekt `webkit` (`pnpm e2e --project=webkit`, Abschnitt „Prüfungen“ in `ui/README.md`). Abweichungen in diesem Bereich:

- **Auswahlfelder zu klein (Fehler der Oberfläche, behoben):** WebKit, also auch WKWebView der Desktop-App auf macOS, übergeht `min-height` an einem nativen `select`. Zoom in „Ganze Seite“ (`WholePages.svelte`) war 106 × 21 px, die Blattwahl (`SheetView.svelte`) 96 × 21 px; M55 verlangt 44 px. Vorher: „states in … (M55, M57)“ in allen 16 Varianten rot mit `whole-page: control size` und `sheet: control size`. Jetzt setzt `height: var(--target)` die Höhe; der Pfeil des nativen Felds bleibt. Nachher: alle 16 Varianten grün in WebKit und Chromium. Bildschirmfoto `m57-wide-900-light-de-whole-page.png` vorher und nachher angesehen: Das Zoomfeld steht jetzt so hoch wie „Ausschnitt“ und das Seitenfeld daneben.
- **Tab und Pfeiltasten (Testtechnik, Test angepasst):** WebKit auf macOS führt mit Tab nur zu Feldern und Listen, solange die Systemeinstellung „Tastaturnavigation“ aus ist; Wahl+Tab erreicht jedes Bedienelement. Der Test M53/M54 geht in WebKit deshalb mit Wahl+Tab (`tab()` in `e2e/fixtures.ts`). Pfeiltasten scrollen in WebKit als Animation von Taste unten bis Taste oben; ein Druck ohne Dauer (Playwright-Standard) geht beim ersten Anschlag verloren, auch auf einer leeren Testseite. Die beiden Pfeiltasten im Kasten „Seiten des Dokuments“ werden deshalb 50 ms gehalten wie von Hand.
