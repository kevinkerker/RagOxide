# Bibliothek (`ui/library`, Paket L)

Stand 2026-12-05. Die Bibliothek nach dem Entwurf „Stand und Liste“ (`docs/analyse/designstudie-bibliothek.md`, Variante 4, ADR 0048) mit dem „Rückgängig“ nach dem Ausschließen aus Variante 2 (ADR 0051), umgesetzt gegen `docs/abnahme-ui-library.md`, Fassung 3. Einrichtung und Einstellungen desselben Pakets: `ui/settings/README.md`; Bericht des Pakets mit allen Prüfergebnissen und den Änderungen an der Hülle: `BERICHT.md`.

## Aufbau

| Datei                                             | Inhalt                                                                                                                                                                                                                                                       |
| ------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `Library.svelte`                                  | Einstieg Route `library` (ohne Props): lädt `get_scope` und `list_documents`, hält sie über Ereignisse aktuell, links der Stand (Ordner, Fehlgeschlagen, Ausgeschlossen), rechts die Liste; Ladezustand, leere Bibliothek, Zeile „Rückgängig“                |
| `FolderCard.svelte`                               | ein überwachter Ordner: Pfad, Dokumente, Zustand mit Wort und Zeichen, „Liest ein: x von y Dateien“ mit Balken, Warnkarte bei nicht erreichbarem Ordner mit „Erneut prüfen“, „Unterordner ausschließen …“, „Abmelden“ mit Nachfrage in der Karte             |
| `Section.svelte`                                  | aufklappbarer Abschnitt der linken Spalte (Knopf mit `aria-expanded`), Handlungen daneben, Hinweise über dem aufklappbaren Teil                                                                                                                              |
| `DocumentList.svelte`                             | rechte Spalte: Suche, Filter mit Zahlen, Gruppen nach Ordner und Unterordner, gesunde Gruppen eingeklappt, „weitere zeigen“                                                                                                                                  |
| `DocumentRow.svelte`                              | eine Zeile: Dateiname (öffnet in der Dokumentansicht), voller Pfad als Beschreibung, Zustand, Menü „…“; in Arbeit mit Menge („Liest Seite x von y“, „Suchmodell rechnet: Abschnitt x von y“) und Balken oder mit Wartegrund, dann unter dem Namen (ADR 0328) |
| `Overall.svelte`                                  | Zeile über der Bibliothek, immer gleich hoch und einzeilig (ADR 0331): im Lauf „n von m Dateien · x % · noch etwa …“ mit Balken (ADR 0328), sonst ruhiger Text wie „Alles eingelesen“, Platz des Balkens leer ohne `progressbar`                             |
| `UndoBar.svelte`                                  | „… ausgeschlossen“ mit „Rückgängig“ als benannte Gruppe, 10 s, länger solange Zeiger oder Fokus darin sind; angesagt über die dauerhaft vorhandene Live-Region von `Library.svelte`                                                                          |
| `model.ts`                                        | reine Funktionen: Pfadschlüssel (Kleinschreibung, NFC, ganze Pfadteile), Reihenfolge nach Codepunkt, sichtbare Zeilen, Gruppen, Zählungen, Zustand einer Zeile                                                                                               |
| `menu.ts`                                         | Tastatur und Zeiger des Zeilenmenüs (Muster „Menu Button“)                                                                                                                                                                                                   |
| `subscribe.ts`                                    | Ereignisse für eine Komponente, endet mit ihr                                                                                                                                                                                                                |
| `Action.svelte`, `Details.svelte`, `Glyph.svelte` | Knopf, technischer Text hinter „Details“ in `--font-mono`, Zustandszeichen (eingelesen, wartet, liest ein)                                                                                                                                                   |
| `i18n/de.json`, `i18n/en.json`                    | alle Anzeigetexte, gleiche Schlüssel                                                                                                                                                                                                                         |
| `testkit.ts`                                      | nur für Tests: frisches Mock-Backend, Hülle zurückgesetzt und mitlesend, Spione                                                                                                                                                                              |
| `*.test.ts`, `e2e/`                               | Komponententests und Browser-Tests                                                                                                                                                                                                                           |

## Befehle, Ereignisse und Zustände der Hülle

- **Befehle:** `get_scope`, `list_documents`, `pick_folder` (`watch` ohne Start, `exclude` mit dem überwachten Ordner als Start), `add_folder`, `remove_folder`, `exclude`, `include`, `sync` (`normal` für „Erneut prüfen“, `retry_failed` für „Erneut versuchen“, je eigene `op`), `open_document`, `reveal_document`. Entfernte Ausschlüsse nur über `removedExclusions` der Hülle.
- **Ereignisse:** `ingest_progress` (Neuladen der Liste nach einem Endzustand und einmal je Datei und Stufe, wenn eine Datei in Arbeit noch nicht in der Liste steht, etwa in einem gerade angemeldeten Ordner), `scope_changed` (Ordnerzustand sofort, dann `get_scope`), `settings_changed` (`get_scope`, etwa nach einem entfernten Ausschluss). Stufe, Menge und Wartegrund je Datei sowie die Dateien des laufenden Laufs je Ordner kommen aus `ingestProgress` der Hülle (ADR 0328): Sie bleiben über einen Wechsel der Ansicht, und eine während eines Laufs geladene Oberfläche bekommt sie über `get_ingest_progress`. Eine Datei, die auf die Pause nach ADR 0326/0327 wartet, zeigt „Wartet, bis „Gründlich“ fertig ist“.
- **Hülle:** `libraryStatus.ingest`, `ingestProgress` (`files`, `members`, `overall`), `roundRemaining`, `removedExclusions.paths` und `.acknowledge(path)`, `evidence.open(…)` für „Im Dokument zeigen“, `viewport.mode` (schmal: Spalten untereinander), `t`, `Icon` (`folder`, `warning`, `error`, `more`, `next`, `down`).

Regeln, die die Oberfläche selbst rechnet (Festlegungen „Gruppen und Reihenfolge“, „Pfadvergleich in L“): Ein Dokument gehört zum innersten überwachten Ordner, der es enthält; Gruppen je Ordner in der Reihenfolge von `get_scope`, darin je Unterordner, beides nach Codepunkt der Schlüssel geordnet. Ausgeschlossene Dokumente verschwinden sofort aus der Anzeige (nicht erst nach dem nächsten Lauf). Dokumente außerhalb aller Ordner stehen in „Außerhalb der angemeldeten Ordner“, außer denen eines Ordners, der in dieser Sitzung abgemeldet wurde: Sie verschwinden sofort. Die Zahl beim Abmelden zählt nur Dokumente, die kein anderer überwachter Ordner enthält.

## Zustände im Mock-Backend

| Zustand                                                                                 | Aufruf                                                                                                                                          |
| --------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------- |
| Grundzustand, `C:\Ablage`, sieben Dokumente                                             | `#/library`                                                                                                                                     |
| Ordner liest ein                                                                        | `?mock-scenario=ingesting#/library` oder „Ordner anmelden“ (Projekte)                                                                           |
| Nicht erreichbarer Ordner                                                               | `?mock-scenario=folder-unreachable#/library`; wieder erreichbar: `__ragoxideMock.disk.setReachable("\\\\nas\\Archiv", true)`, „Erneut prüfen“   |
| Fehlgeschlagene Datei                                                                   | `?mock-scenario=ingest-error#/library` oder `Projekte` anmelden (`defekt.pdf`)                                                                  |
| Ausschluss entfernt (Hinweis)                                                           | `?mock-scenario=exclusion-removed-at-start#/library`                                                                                            |
| Ordner fehlt, Pfad ist eine Datei, jede Kategorie an Datei und Ordner, Datei nur online | Stubs von `get_scope` und `list_documents` (`Library.test.ts` L06, L08, L29)                                                                    |
| Leere Bibliothek                                                                        | alle Ordner abmelden                                                                                                                            |
| Lange Namen (255 Zeichen, Pfad über 260, UNC, NFD)                                      | `__ragoxideMock.disk.addFile(…)` in `C:\Ablage`, dann `sync`; UNC-Ordner über `pick_folder({ purpose: "watch", start })` (Browser-Test L36 L38) |
| Große Bibliothek                                                                        | Stub von `list_documents` mit 10.000 Datensätzen (Browser-Test L13)                                                                             |

## Zuordnung Kriterium zu Test (L40)

Komponententests in `ui/library/*.test.ts`, Browser-Tests in `ui/library/e2e/`.

| Kriterium                     | Komponententest                                                                                                                        | Browser-Test                                                                                    |
| ----------------------------- | -------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------- |
| L01                           | `Library.test.ts` „L01 …“, `boundaries.test.ts` „L01 …“; Breite: `shell/App.test.ts` „the library gets the full width …“ (unverändert) | –                                                                                               |
| L02                           | `boundaries.test.ts` „L02 L50 …“, `pnpm lint`                                                                                          | –                                                                                               |
| L03                           | `boundaries.test.ts` „L03 …“, `Library.test.ts` „L03 …“                                                                                | –                                                                                               |
| L04                           | `Library.test.ts` „L04 …“ (drei Tests)                                                                                                 | „L04 L05 L07 L09 L14 …“                                                                         |
| L05                           | `Library.test.ts` „L05 …“ (zwei), „L04 L05 …“                                                                                          | „L04 L05 L07 L09 L14 …“                                                                         |
| L06                           | `Library.test.ts` „L06 …“ (zwei)                                                                                                       | „L06 an unreachable folder …“                                                                   |
| L07                           | `Library.test.ts` „L07 …“ (zwei), `model.test.ts` „nested folders …“                                                                   | „L04 L05 L07 L09 L14 …“                                                                         |
| L08                           | `Library.test.ts` „L08 …“ (zwei)                                                                                                       | „L08 „Erneut versuchen“ …“                                                                      |
| L09                           | `Library.test.ts` „L09 …“, „L09 two removed exclusions …“                                                                              | „L04 L05 L07 L09 L14 …“                                                                         |
| L10                           | `Library.test.ts` „L10 …“, „L01 …“ (Ladezustand)                                                                                       | Matrix (leere Bibliothek)                                                                       |
| L11                           | `Library.test.ts` „L11 …“ (zwei), `model.test.ts` „groups …“                                                                           | Matrix                                                                                          |
| L12                           | `Library.test.ts` „L12 …“, `model.test.ts` „the state of a row …“                                                                      | Matrix                                                                                          |
| L13                           | `Library.test.ts` „L13 …“, `model.test.ts` „paths compare …“                                                                           | „L13 a library of 10,000 documents …“                                                           |
| L14                           | `Library.test.ts` „L14 …“ (drei), `UndoBar.test.ts` (vier)                                                                             | „L04 L05 L07 L09 L14 …“, „L34 keyboard …“                                                       |
| L15                           | `Library.test.ts` „L15 …“                                                                                                              | –                                                                                               |
| L16                           | `Library.test.ts` „L16 …“                                                                                                              | –                                                                                               |
| L29                           | `Library.test.ts` „L29 …“ (Datei und Ordner, alle Kategorien, de und en), „L06 L29 …“, „L08 L29 …“, „L29 a cancelled file or folder …“ | –                                                                                               |
| L30                           | `Library.test.ts` „L30 refusals …“, „L30 a double click on „Abmelden“ …“                                                               | jeder Browser-Test (Wächter in `e2e/checks.ts`), „L08 …“ (Doppelklick)                          |
| L31                           | `Library.test.ts` „L31 …“, „L11 L31 …“                                                                                                 | –                                                                                               |
| L32                           | `Library.test.ts` „L32 …“, `boundaries.test.ts` „L32 …“                                                                                | –                                                                                               |
| L33                           | –                                                                                                                                      | jeder Browser-Test (Wächter: keine Anfrage an einen anderen Ursprung)                           |
| L34                           | `Library.test.ts` „L34 …“, „L07 …“ (Escape), „L14 L34 L35 …“ (Fokus)                                                                   | „L34 keyboard …“                                                                                |
| L35                           | `Library.test.ts` „L14 L34 L35 …“                                                                                                      | –                                                                                               |
| L36, L38                      | –                                                                                                                                      | „L36 L38 every state of the library …“ (3 Breiten × hell/dunkel × de/en)                        |
| L37, L54                      | `boundaries.test.ts` „L37 L54 …“                                                                                                       | –                                                                                               |
| L39                           | `boundaries.test.ts` „L39 …“, `Library.test.ts` „L39 …“                                                                                | Matrix in Englisch                                                                              |
| L47                           | `boundaries.test.ts` „L47 …“                                                                                                           | –                                                                                               |
| L49                           | `shell/extensions.test.ts` „L49 …“                                                                                                     | `e2e/icons.spec.ts` (16 und 20 px, hell und dunkel)                                             |
| L58–L63 (Vorschlag, ADR 0328) | `Library.test.ts` „L58 …“ bis „L63 …“, `shell/ingest.test.ts` (L62)                                                                    | –                                                                                               |
| L64 (Vorschlag, ADR 0328)     | –                                                                                                                                      | `e2e/progress.spec.ts` (Chromium und WebKit, Bilder in `docs/pruefung/bilder/ingest-progress/`) |
| L65 (Vorschlag, ADR 0331)     | `Library.test.ts` „L65 …“ (zwei)                                                                                                       | `e2e/fixed-progress.spec.ts` (Chromium, WebKit; Bilder `bilder/library-fixed-progress/`)        |

## Gegenproben (L42)

| Regel                                               | Bruch                                             | Roter Test                           |
| --------------------------------------------------- | ------------------------------------------------- | ------------------------------------ |
| Abmelden erst nach Bestätigung (L07)                | erster „Abmelden“ ruft gleich `remove_folder`     | „L07 „Abmelden“ asks …“              |
| Zahl beim Abmelden ohne verschachtelte Ordner (L07) | `removedWith` zählt alle Dokumente im Ordner      | „L07 the number leaves out …“        |
| Ausschließen mit „Rückgängig“ (L14)                 | keine Zeile „Rückgängig“                          | „L14 L34 L35 excluding a file …“     |
| Ausschließen ohne Nachfrage (L14)                   | `confirm(…)` vor `exclude`                        | „L14 L34 L35 excluding a file …“     |
| Keine Meldung bei neuem Fehler (L16)                | `role="alert"` bei einer fehlgeschlagenen Datei   | „L16 …“                              |
| Kein HTML (L32)                                     | `{@html row.name}`                                | „L32 …“                              |
| Abonnements enden mit der Komponente (L03)          | Aufräumen in `subscribe.ts` entfernt              | „L03 …“                              |
| Importe nur über `$api` und `$shell` (L02, L50)     | Import aus `$shell/setup.svelte`                  | `boundaries.test.ts` „L02 L50 …“     |
| Nur Tokens (L37)                                    | `gap: 8px`                                        | `boundaries.test.ts` „L37 L54 …“     |
| „Verstanden“ bestätigt nur den eigenen Pfad (L09)   | `acknowledge()` ohne Pfad                         | „L09 two removed exclusions …“       |
| Doppelklick „Abmelden“ einmal (L30)                 | Sperre in `remove` entfernt                       | „L30 a double click on „Abmelden“ …“ |
| `cancelled` nie als Fehler (L29)                    | `isFailed` ohne Ausnahme                          | „L29 a cancelled file or folder …“   |
| Ansage über die dauerhafte Live-Region (L35)        | Region leer                                       | „L14 L34 L35 excluding a file …“     |
| Suche findet NFD in den Daten (L13)                 | `normalize("NFC")` im Suchtext der Zeile entfernt | „L13 names and paths in NFD …“       |
| 100 Zeilen je Gruppe ohne Suche (L13)               | alle Zeilen der Gruppe gezeichnet                 | „L13 a large group shows 100 rows …“ |
| „weitere zeigen“ lädt nach (L13)                    | Klick erhöht die Zahl der Zeilen nicht            | „L13 a large group shows 100 rows …“ |
| Datei in Arbeit lädt die Liste (L63, ADR 0328)      | kein Neuladen für eine unbekannte Datei in Arbeit | „L63 …“                              |
| Stufen beim Start laden (L60)                       | `get_ingest_progress` beim Start nicht geladen    | „L60 …“                              |
| Wartegrund vor Stufe (L61)                          | `stageOf` ohne Blick auf `waiting`                | „L61 …“, `e2e/progress.spec.ts`      |
| Stufe über den Wechsel der Ansicht (L59)            | Stufen nur in der Komponente, ab Einhängen        | „L59 …“                              |
| Platz der Zeile fest (L65, ADR 0331)                | Zeile nur im Lauf (Stand vor ADR 0331)            | `e2e/fixed-progress.spec.ts` (42 px) |
| Platz des Kartenbalkens fest (L65)                  | Karte ohne leeren Platz, Zustand bricht um        | `e2e/fixed-progress.spec.ts` (12–34) |

## Abweichungen vom Entwurf

- „Im Ordner zeigen“ statt „Im Explorer zeigen“ (Festlegung „Zeilenmenü“); das Menü bietet auch „Im Dokument zeigen“ und „Datei öffnen“.
- „Erneut versuchen“ steht einmal im Kopf von „Fehlgeschlagen“, nicht je Zeile (Festlegung).
- Die Gruppen tragen bei Dokumenten direkt im Ordner die Beschriftung „Im Ordner selbst“; Titel aus dem Dokument zeigt die Liste nicht (oft `null`, wie im Entwurf nur Dateinamen).
- „Fehlgeschlagen“ erscheint nur, wenn es Fehler gibt; „Ordner“ und „Fehlgeschlagen“ sind beim Öffnen aufgeklappt, „Ausgeschlossen“ eingeklappt, seine Hinweise auf entfernte Ausschlüsse stehen immer sichtbar darüber.
- Gefüllte Knöpfe und der gedrückte Filter haben einen Rand in `--color-accent-text` (dunkel 2,27:1 zur Warnkarte ohne ihn, L36).
- Die Zeile „Rückgängig“ steht über beiden Spalten und bleibt beim Scrollen oben (`position: sticky`).
- Eine Datei mit `failed { kind: "cancelled" }` gilt nicht als Fehler (L29): Sie steht als „Wartet“ im Filter „In Arbeit“, nicht in „Fehlgeschlagen“; ein Ordner mit `cancelled` gilt als „Noch nicht geprüft“. Die Statusleiste der Hülle zählt solche Dateien weiter als Fehler.

## Bekannte Grenzen

- Große Bibliothek: Offene Gruppen zeigen ohne Suche bis zu 100 Zeilen, mit Suche oder Filter zusammen etwa 300 (mindestens 1 je Gruppe); den Rest bringt „weitere zeigen“. Gemessen mit 10.000 Datensätzen über einen Stub von `list_documents`, weil der Abgleich des Mock-Backends im Browser je Datei rund 160 ms braucht (10.000 Dateien rund 27 Minuten); Werte im Bericht.
- Ein Dokument in verschachtelten Ordnern steht nur in der Gruppe des innersten Ordners; die Karte des äußeren zählt es mit.
- Eine neue Datei, deren Verarbeitung noch nicht begonnen hat, hat noch keinen Datensatz und erscheint erst mit ihrer Verarbeitung in der Liste (kb-ingest legt den Datensatz dann an). Eine Datei, die auf den einen Platz für PDF und Bilder im Parser wartet (A67), steht auf „Liest ein: wird gelesen“ ohne Menge, bis ihr Worker läuft.
- Gesamtzeile (ADR 0328, vom Inhaber so belassen): „n von m Dateien“ zählt auch unverändert gemeldete Dateien mit, die Prozente nicht (sie tragen keine Arbeit). Das ergibt etwa „11 von 13 Dateien · 2 %“, wenn eine große Datei noch liest.
- Restzeit (ADR 0328, vom Inhaber so belassen): Sie folgt dem Durchsatz in Bytes je Sekunde. Kommt nach kleinen, schnell gelesenen Dateien eine große, langsame (etwa ein Scan-PDF), steigt sie stetig, bis die Glättung den neuen Durchsatz erreicht hat (Mock: 15 → 30 min in 150 s).
- Liest eine Datei neu, weil sie sich beim Lesen geändert hat, beginnen ihre Seiten wieder bei 1 und die Restzeit rechnet ab dort neu.
- Platz der Zeile und des Kartenbalkens (ADR 0331): Ohne Lauf stehen Zeile und leerer Platz des Balkens trotzdem da, jede Karte ist 12 px höher als vorher. Zustandszeile der Karte und Gesamtzeile brechen nicht um, sondern kürzen mit „…“; im Fenster mit 700 px wird so „Liest ein: 1 von 2 Dateien“ in der schmalen linken Spalte zu „Liest ein: 1 von 2 Dat…“. Der ganze Text steht im `title` und im Wert des Balkens.
- Der native Ordnerdialog, Bildschirmleser und echte Windows-Skalierung sind nicht geprüft (siehe Bericht).
