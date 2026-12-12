# Prüfbericht Paket M (Dokumentansicht)

## Erster Durchgang (2026-12-12)

- Datum: 2026-12-12
- Commit/Bereich: Branch `paket-m-ui-viewer`. HEAD ist 6fbd99f (Paket L), der Stand des Pakets liegt ungespeichert im Worktree. Geprüft wurde der Diff gegen 6fbd99f: 6 geänderte Dateien (886+/226−) und 79 neue Dateien, alle unter `ui/viewer/`.
- Spezifikation: `docs/abnahme-ui-viewer.md`, Fassung 2 (M01–M69, F-M1–F-M26)
- Prüfort: eine Kopie des Worktrees ohne `node_modules`, `dist` und `test-results`. Worktree und Haupt-Repo sind unverändert: `git diff --stat 6fbd99f` vorher und nachher gleich, `git status` im Haupt-Repo unverändert.
- **Gesamtergebnis: FAIL**

### Gesamturteil

Das Paket ist weitgehend sauber gebaut:
- Alle Prüfbefehle sind grün, auch der Wiederholungslauf aus M62.
- Die pdf.js-Einstellungen nach F-M22 stimmen, die CSP wird eingehalten, kein Netzzugriff.
- Bundle-Zuwachs +24,8 kB gzip (Grenze 30 kB).
- Kontrast und Layout halten in allen Breiten, Farbschemata und Sprachen.

Vier Kriterien sind FAIL:

1. **M11:** Der Sprung zur Stelle landet falsch. Der erste Ausschnitt liegt nach dem Renderschritt teils über dem sichtbaren Bereich.
2. **M12 / F-M3:** Ein Klick auf eine Seite im Lageplan öffnet „Ganze Seite“ nicht auf dieser Seite.
3. **M64:** Herkunft und Lizenz der Ersatzdecoder fehlen im Bericht. Die Liste für Paket O ist unvollständig.
4. **M67:** Alle 20 Parser-JSON unter `ui/viewer/testdata/parser/` enthalten einen absoluten Benutzerpfad. Die eigene Regelprüfung übergeht `testdata`.

Dazu kommt eine Nacharbeit: M10, M37, M38 und M42 verlangen ausdrücklich bestimmte Belegtests (Steuerwort `mock:citation-gap` bzw. Stubs). Diese fehlen im Paket. Das Verhalten selbst ist korrekt, belegt durch eigene Prüftests.

### Kriterien

Legende:
- **PASS\*:** Das Verhalten ist durch eigene Prüftests belegt, aber der im Kriterium verlangte Test fehlt im Paket (siehe Befunde, N1).
- **„rot“:** eine eigene Gegenprobe, bei der die Suite des Pakets rot wird (Liste unter „Gegenproben“).

| ID | Kriterium | Ergebnis | Nachweis |
|---|---|---|---|
| M01 | Platz unter der Quellenliste, Prop `target`, Hülle unverändert | PASS | `pnpm test` → die vier Hüllentests aus M65 in `ui/shell/App.test.ts` grün. Bildschirmfotos aus `layout.spec.ts` in allen Breiten angesehen. |
| M02 | Importe nur über `$api`/`$shell` | PASS | `pnpm lint` → EXIT 0. Codesuche: keine Importe aus `chat`, `library` oder `settings`. |
| M03 | Nur vier Backend-Befehle, kein Ereignis | PASS | Codesuche nach Backend-Aufrufen. G11 (`document_file` auch ohne Inhalt) → 2 Tests rot. |
| M04 | Schreibend nur `evidence.select`/`backToAnswer`; `sourceState` nur mit Fundstelle | PASS | Codesuche: Schreibzugriffe nur in `Head.svelte` Z. 56 und 146. `sourceState` nur in `Viewer.svelte` Z. 73/74 (mit Fundstelle) und Z. 121. |
| M05 | Darstellung je Ankertyp, Anker ins Leere mit Satz | PASS | G24 (Hinweis ohne Zitat) → rot. Eigener Test M38(4): „Absatz 99“ und „Blatt „Weg““ erscheinen. |
| M06 | F-M20: keine Klasse `head`, kein `h2`/`ul` | PASS | Codesuche ohne Treffer. G20 (Überschriften ab h2) → rot. Browser-Tests von K grün. |
| M07 | Kopf: Dateiname, Pfad, Format, Zähler | PASS | G7 („Vorherige“ nicht gesperrt) → Kopftest rot. |
| M08 | „Datei öffnen“ und „Im Ordner zeigen“ mit Kennung | PASS | G23 (Doppelklick-Sperre entfernt) → rot. |
| M09 | „Zur Antwort“ nur im schmalen Fenster | PASS | Bildschirmfoto „Ganze Seite schmal“ mit „Zur Antwort“; in den breiten Fotos fehlt der Knopf. |
| M10 | Randnummer = `target.number`, Name, gefüllt/umrandet; Abgleich mit `mock:citation-gap` | PASS\* | Eigene Browserprobe: `mock:citation-gap` ergibt Marken 1 und 2. Bei Quelle 2 zeigt die Ansicht Randnummer 2; die Liste lautet „1 pruefordnung.pdf Seite 1–2“ / „2 … Seite 2“. G9 und G10 → rot. Ein `citation-gap`-Test fehlt im Paket. |
| M11 | Sprung: erster Ausschnitt oben im sichtbaren Bereich, nach einem Renderschritt | **FAIL** | Reproduktion unter Befunde, B1. Erwartet: Abstand erster Ausschnitt zur Oberkante der Ansicht ≈ 0. Tatsächlich −74 px (Fall a, 1440×900) bzw. Ausschnitt oben abgeschnitten (Normalfall). G12 (Sprung entfernt) wird von keinem Test des Pakets gefangen. |
| M12 | Lageplan nach F-M3, Ausschnitte, +/−, Mehr Umgebung, Ganze Seite | **FAIL** | Der Klick im Lageplan öffnet nicht die angeklickte Seite (B2). Der Rest von M12 ist in Ordnung: G18 (Zoom bis 325 %) → 2 rot. |
| M13 | Markierung über dem richtigen Text | PASS | E10 (Markierung 12 pt tiefer) → 10 Browser-Tests rot. Lauflog: `M13 arxiv-break-table: share 1, strangers []`. |
| M14 | Leinwand ≥ CSS × dpr, ≤ 16 MP | PASS | `views.spec.ts` „screen scale 1.5“ grün; Bänder in `render/bands.ts` gelesen. Eigene Gegenprobe: keine. |
| M15 | Ganze Seite nach F-M4, nur sichtbare ±1 Seiten | PASS | E4 (±3 Nachbarseiten) → rot. |
| M16 | PDF-Formulare, Verweise und Aktionen wirken nicht | PASS | Bundle-Test grün. Kein Anmerkungs- oder Textlayer, `AnnotationMode.ENABLE` laut `pdf/engine.ts`. |
| M17 | Standardschriften und CID ohne Netz | PASS | E2 (ohne `BinaryDataFactory`) → rot. E1 (`useWorkerFetch: true`) → rot. |
| M18 | CCITT, JBIG2, JPEG 2000 gezeichnet | PASS | E3 (Plugin ohne openjpeg-Decoder) → rot. Tintenanteil laut Lauflog > 0. |
| M19 | Renderfehler als Satz an der Stelle | PASS | Bildschirmfoto `damaged.tif`: Seite 2 mit Satz. |
| M20 | `found` gestrichelt, ohne Gelb | PASS | G10 → rot. Farben im Browser gemessen. |
| M21 | PNG/JPEG über `blob:`, Freigabe | PASS | Test zu M46 grün. Bildschirmfotos angesehen. |
| M22 | Bildformat aus den Bytes | PASS | G3 (TIFF „MM“ entfernt) → rot. |
| M23 | TIFF über utif2, Seite 2 | PASS | Bundle-Test grün. Lauflog `single.tif` mit ink 0,12. |
| M24 | OCR-Hinweis, Tabellensatz beim Berliner Scan | PASS | Eigene Browserprobe: Element 5 (Tabelle a) ergibt den Tabellensatz, Element 3 (Überschrift) den Textsatz. Markierung auf dem Foto trifft die Zelle. G13 („Tabellensatz nie“) fängt kein Test (V3). |
| M25 | `chat-scan`: Bild und Raster | PASS | `views.spec.ts` grün, Bildschirmfoto `views-chat-scan-1`. |
| M26 | Text-Ausschnitt nach F-M5 | PASS | Bildschirmfoto (onboarding.docx): „Davor: Onboarding Guide“, Überschrift, Markierung mit Randnummer 4, Folgeelement. G16 (ohne Nachbarelemente) fängt kein Test (V3). |
| M27 | 10.000 Elemente: Stelle ≤ 1 s, bedienbar | PASS | Messung `VIEWER_MEASURE=1`: Median 442 ms, Höchstwert 542 ms. |
| M28 | Kein `{@html}`/`innerHTML` | PASS | Codesuche ohne Treffer. Regeltest in `rules.test.ts` grün. |
| M29 | Fußnote als Text, Adressen und Markdown-Zeichen roh | PASS | `pnpm test` → Texttests grün. |
| M30 | Raster nach F-M6 | PASS | G17 (Kopfzeilen nicht eingeblendet) → rot. |
| M31 | Zelltexte unverändert | PASS | Eigener Test M38(2): neue Werte unverändert und markiert. |
| M32 | Folie, `in_notes` | PASS | Bildschirmfoto „Quote from the notes of slide 2“, Notizteil markiert. Gegenprobe `in_notes` laut README (M61). |
| M33 | Ausgeblendete Folie | PASS | G15 → rot. |
| M34 | `evidence.open` für sieben Formate, ohne „veraltet“ | PASS | `pnpm test` grün. Teil im Test zu M37 (`paged.test.ts`, Z. 389). |
| M35 | Ohne Inhalt nach F-M9, kein `document_file` | PASS | G11 → rot. |
| M36 | Fall (a), zwei Blöcke | PASS | `states.spec.ts` grün. Bildschirmfotos hell und dunkel angesehen: Rahmen, Wort „veraltet“, Block „Zitiert“ gestrichelt. |
| M37 | Fall (b): Markierung an der Box, nicht am Zitat; `io`; `content` null | PASS\* | Eigene Tests mit Stubs: (1) Markierung auf Seite 1 an der Box, nicht beim Zitat auf Seite 3. (2) `io` ergibt die Lesefassung mit Markierung. (3) `content` null ergibt den Zustand nach F-M9 ohne `document_file`. Der Paket-Test deckt nur den Grundfall ab. |
| M38 | Textformate Fall (b), Stubs (1)–(4) | PASS\* | Eigene Tests (1)–(4) grün. Im Paket gibt es nur einen DOCX-Grundfall (`text.test.ts`, Z. 477). |
| M39 | Nicht mehr in der Bibliothek | PASS | Test zu M42 und `states.spec.ts` grün. Bildschirmfoto „removed“. |
| M40 | Ordner nicht erreichbar | PASS | G1 (Groß-/Kleinschreibung) → rot. G2 (Präfix statt ganzer Pfadteile) → rot. |
| M41 | Datei nicht lesbar, Ordner erreichbar | PASS | `pnpm test` grün. Bildschirmfoto „unreachable“. |
| M42 | Zustandswechsel ohne Neuladen, auch Ordner | PASS\* | Eigener Test: Ordner per `scope_changed` unerreichbar und wieder erreichbar, die Ansicht folgt. Der Paket-Test deckt nur Neueinlesen und Entfernen ab. G19 (Ordnerwechsel lädt nicht neu) fängt kein Test des Pakets. |
| M43 | Tempo | PASS | Messung: erstes Öffnen 231 / 258 ms (Median / Max), weitere Fundstelle 36,5 / 50 ms. |
| M44 | Bundle getrennt, Start +≤ 30 kB | PASS | gzip -9 gegen den Basis-Build: Start-JS 106.284 → 129.164 B, CSS 8.847 → 10.734 B, zusammen +24,8 kB. Der Startteil verweist weder auf Worker noch auf tiff. |
| M45 | Grenzen F-M24, große Dateien | PASS | G4, G5 und G22 → rot. Werte unter Messwerte. |
| M46 | Kein Leck, überholte Antworten | PASS | Test grün. G21 (überholte Quelle nicht freigegeben) fängt kein Test (V3). Der Code gibt richtig frei. |
| M47 | CSP | PASS (Bundle) / NICHT TESTBAR (Desktop-App) | `dist` ohne `eval` und `new Function`, keine `.wasm`-Datei. Bundle-Test hinter `csp-server.mjs` grün, E1 → rot. Tauri nicht gebaut. |
| M48 | Keine fremden Ursprünge | PASS | Netzprotokoll in den Bundle- und Browser-Tests grün. E1 → rot. |
| M49 | Bytes und Pfade verlassen M nicht | PASS | Codesuche nach `localStorage` und `indexedDB` ohne Treffer. `blob:`-Freigabe siehe M46. |
| M50 | Satz je `ErrorKind` | PASS | Test M50 grün. |
| M51 | Unerwartete Daten | PASS | `pnpm test` grün (Raster und Geometrie). |
| M52 | Ablehnung als Satz, wiederholbar | PASS | G23 → rot. Keine unbehandelten Fehler in allen Browserläufen. |
| M53 | Tastatur | PASS | Tastaturtest grün in 580 bzw. 174 Läufen. |
| M54 | Bildschirmleser-Semantik | PASS | `mark`, Region und `role=status` per Test. G14 (`role="alert"`) fängt kein Test (V3). Echter Bildschirmleser: nicht geprüft. |
| M55 | 44 px, Kontraste | PASS | `layout.spec.ts`: Texte mindestens 6,30:1 (hell) / 6,32:1 (dunkel), Linien 6,30 / 7,80, keine Überläufe. |
| M56 | Nur Tokens | PASS (Kleinigkeit) | Keine festen Farben oder Schriften gefunden. Ausnahme: `PagedView.svelte` Z. 102 und 117 zeichnen eigene SVG mit `width="18" height="18"` (V2). |
| M57 | Alle Breiten × hell/dunkel × de/en | PASS | 144 Bildschirmfotos aus `layout.spec.ts`, Stichprobe angesehen (320, 560, 900, 1440; hell und dunkel; de und en). |
| M58 | i18n de/en gleiche Schlüssel | PASS | `pnpm test` grün. |
| M59 | Test je M03–M52, Zuordnung im README | PASS | Zuordnung im README vorhanden. Lücken siehe Gegenproben. |
| M60 | Pflicht-Browser-Tests | PASS | Fünf Spec-Dateien mit 28 Tests und Schleifen über Breiten und Zustände, alle Pflichtfälle vorhanden. |
| M61 | Gegenproben im README | PASS | Liste im README vollständig. Stichprobe der Bau-Gegenproben (M03, M13, M45, M69) selbst nachvollzogen, alle rot. |
| M62 | Zehnmal und gedrosselt ohne Fehlschlag | PASS | `--repeat-each=10` über alle M-Browser-Tests: 580 grün, 20 übersprungen (Messungen), 0 rot. Mit `VIEWER_CPU_THROTTLE=4` und `--repeat-each=3`: 174 grün, 6 übersprungen, 0 rot. Einschränkung V5. |
| M63 | Umfang | PASS (gegen 6fbd99f) | `git diff --stat 6fbd99f`: 6 Dateien. Alle 79 neuen Dateien unter `ui/viewer/`, kein `ui/public/`. Gegen `main` nicht aussagekräftig, solange L nicht auf `main` liegt. |
| M64 | Abhängigkeiten, Lizenzen, Bericht | **FAIL** | Siehe B3. |
| M65 | Alle Prüfbefehle ohne Fehler und Warnung, K/L/Hülle grün | PASS | Siehe Prüfbefehle. `cargo` nicht ausgeführt (keine Rust-Änderung). |
| M66 | README | PASS | Gelesen: Aufbau, Einstellungen, Grenzen, Zustände, Zuordnungen, Testdaten, Auslegungen. |
| M67 | Englische Bezeichner, keine Benutzerpfade | **FAIL** | Siehe B4. |
| M68 | BERICHT.md | PASS | Alle Pflichtteile vorhanden. Lücken in der Lizenzliste sind unter M64 gewertet. |
| M69 | Plugin nach ADR 0218, Bytes gleich | PASS | Diff Zeile für Zeile verglichen: nur `pdfjsAssets()` neu, einzige geänderte Zeile `plugins`. `dist/assets/pdfjs/` (5 Dateien) Byte für Byte gleich mit `node_modules/pdfjs-dist`. Der Dev-Server liefert unter `/assets/pdfjs/` dieselben Bytes. |

### Festlegungen

| ID | Ergebnis | Bemerkung |
|---|---|---|
| F-M1 | PASS | Messschritt im Bericht, Decoder gezeichnet |
| F-M2 | PASS | Ausschnitte, Spaltenbeschriftung (Amtsblatt „linke Spalte“/„rechte Spalte“ richtig), Zoom. Höchstens sechs offene Ausschnitte: G8 (sieben) fängt kein Test (V3). |
| F-M3 | **FAIL** | Position (links ab 440 px, sonst als Zeile darüber) stimmt; E5 (Schwelle 300) fängt aber kein Test. Der Klick öffnet nicht die angeklickte Seite (B2). |
| F-M4 | PASS | E4 → rot |
| F-M5 | PASS | Nachbarelemente vorhanden, G16 ungetestet |
| F-M6 | PASS | G17 → rot |
| F-M7 | PASS | G15 → rot, Notizen markiert |
| F-M8 | PASS | Ganzes Dokument bzw. ab der Seite ohne Markierung |
| F-M9 | PASS | G11 → rot |
| F-M10 | PASS | G13 ungetestet |
| F-M11 | PASS | Dunkel gemessen: Markierung rgb(255,227,138) mit `multiply`, Rahmen #1F4E8C, Papier weiß, Randnummer #2F5FA8 mit Rand #9DBDF0, Ablage #1E1C1A. E6 (ohne `color-scheme: light`) → 8 rot. |
| F-M12 | PASS | Lesefassung, gesperrter Knopf mit Grund |
| F-M13 | PASS | G6 (neutraler Satz auch ohne Hash) fängt kein Test |
| F-M14 | PASS | Tokens gegen überholte Antworten. G19 und G21 ungetestet. |
| F-M15 | PASS | Fokus bleibt auf der Marke (eigene Browserprobe) |
| F-M16 | PASS | Siehe M44 |
| F-M17 | PASS | G3 → rot |
| F-M18 | teilweise | Das „+“ ist selbst gezeichnet, obwohl `Icon` „plus“ in `$shell` existiert. Das „−“ fehlt in `Icon` und ist zulässig selbst gezeichnet. (V2) |
| F-M19 | PASS | Testhilfen nur über `$shell` |
| F-M20 | PASS | G20 → rot |
| F-M21 | PASS | README und BERICHT vorhanden |
| F-M22 | PASS | `engine.ts`: `useWorkerFetch: false`, `useWasm: false`, `BinaryDataFactory` = `BundledData`, `wasmUrl` `assets/pdfjs/`, `enableXfa: false`, `useSystemFonts: false`, `verbosity` ERRORS. E1 und E2 → rot. |
| F-M23 | PASS | Zwei Blöcke, Satz je ungültigem Anker. Wohin der Sprung zielt, ist offen (Frage 1). |
| F-M24 | PASS | Grenzen in `model/limits.ts`. G4, G5 und G22 → rot. |
| F-M25 | PASS | Schmal: eigener Kasten, Lageplan als Zeile. Bei 560 px Fenster ist die Ansicht breiter als 440 px, deshalb steht der Lageplan daneben, wie spezifiziert. |
| F-M26 | PASS | Drei Lizenzdateien in `dist/assets/pdfjs/`, bytegleich |

### Gegenproben

Jede Gegenprobe ist eine Änderung in der Kopie; danach wurde der Originalzustand wiederhergestellt und per Vergleich bestätigt. 37 Gegenproben, davon 23 rot.

**Komponententests (`pnpm test`, viewer), 24 Gegenproben, 16 rot:**

| ID | Änderung | Ergebnis |
|---|---|---|
| G1 | `paths.ts` ohne Kleinschreibung | rot (M40-Test) |
| G2 | Ordnervergleich als Präfix | rot (M40-Test) |
| G3 | TIFF „MM“ nicht erkannt | rot (M22-Test) |
| G4 | Pixelgrenze `>=` statt `>` | rot (M45) |
| G5 | `MAX_IMAGE_BYTES` +1 | rot (2 Tests, M45) |
| G6 | neutraler Satz auch ohne Hash | **grün**, kein Test fängt es |
| G7 | „Vorherige“ am Anfang nicht gesperrt | rot (M04/M07) |
| G8 | sieben statt sechs Ausschnitte offen | **grün** (auch im Browser) |
| G9 | Randnummer links/rechts vertauscht | rot (2 Tests) |
| G10 | Klasse `found` fehlt | rot (M20) |
| G11 | `document_file` auch ohne Inhalt | rot (2 Tests) |
| G12 | Sprung zur Stelle entfernt | **grün** (auch im Browser) |
| G13 | Tabellensatz bei Scan nie | **grün** (auch im Browser; der Bundle-Test nimmt beide Sätze an) |
| G14 | Hinweis als `role="alert"` | **grün** (auch im Browser) |
| G15 | Satz zur leeren Folie fehlt | rot (M33) |
| G16 | Text-Ausschnitt ohne Nachbarelemente | **grün** (auch im Browser) |
| G17 | Kopfzeilen nicht eingeblendet | rot |
| G18 | Zoom bis 325 % | rot (2 Tests) |
| G19 | Ordnerwechsel lädt nicht neu | **grün**; nur der eigene M42-Test fängt es |
| G20 | Überschriften ab h2 | rot |
| G21 | überholte Quelle nicht freigegeben | **grün** |
| G22 | `size_bytes` null sperrt | rot (2 Tests) |
| G23 | Doppelklick-Sperre entfernt | rot |
| G24 | Hinweis M05 ohne zitierten Text | rot |

**Browser-Tests, 13 Gegenproben, 7 rot.** Davon sind 5 die Browser-Läufe von G8, G12, G13, G14 und G16 (alle grün, siehe oben). Die 8 eigenen:

| ID | Änderung | Ergebnis |
|---|---|---|
| E1 | `useWorkerFetch: true` | rot (Bundle-Test, 1) |
| E2 | ohne `BinaryDataFactory` | rot (1) |
| E3 | Plugin ohne `openjpeg_nowasm_fallback.js` | rot (1) |
| E4 | „Ganze Seite“ zeichnet ±3 Nachbarseiten | rot (1) |
| E5 | Lageplan schon ab 300 px daneben | **grün** |
| E6 | Papier ohne `color-scheme: light` | rot (8) |
| E9 | Bildmaße nach EXIF vertauscht | rot (1) |
| E10 | Markierung 12 pt tiefer | rot (10) |

Ohne Test, der die Änderung fängt: G6, G8, G12, G13, G14, G16, G19, G21, E5 (siehe V3).

### Prüfbefehle (Kopie, `ui/`, 2026-12-12)

| Befehl | Ergebnis |
|---|---|
| `pnpm install --frozen-lockfile` | in Ordnung, Lockfile aktuell |
| `pnpm lint` | EXIT 0, eslint und prettier ohne Befund |
| `pnpm check` | 529 Dateien, 0 Fehler, 0 Warnungen |
| `pnpm test` | 26 Dateien, 450/450 grün |
| `pnpm build` | ohne Warnung |
| `CI=1 pnpm e2e` | 173 grün, 2 übersprungen (Messungen), 0 rot. `frame.spec.ts`, KC78 und L13 waren im ersten Lauf grün, eine Wiederholung war nicht nötig. |
| M62: alle M-Browser-Tests `--repeat-each=10` (11 Worker parallel) | 580 grün, 20 übersprungen, 0 rot (9,3 min) |
| M62: `VIEWER_CPU_THROTTLE=4`, `--repeat-each=3` | 174 grün, 6 übersprungen, 0 rot (5,6 min) |

### Messwerte

Fremdlast bei den Messungen: CPU 7 % bzw. 3 %. Drei bis vier cargo-, rustc- oder link-Prozesse waren vorhanden, aber ruhend.

| Messung | Median | Höchstwert | Ziel | Bericht des Baus |
|---|---|---|---|---|
| M43 erstes Öffnen Amtsblatt | 231 ms | 258 ms | ≤ 1,5 s | 278 / 300 ms (mit Fremdlast) |
| M43 weitere Fundstelle | 36,5 ms | 50 ms | ≤ 0,5 s | 38 / 48 ms |
| M27 Stelle sichtbar (10.000 Elemente) | 442 ms | 542 ms | ≤ 1 s | 492 / 638 ms |
| M27 längster Frame beim Scrollen | 142 ms | 208 ms | – | 175 / 392 ms |

- **M44:** Siehe Tabelle M44. Weitere Dateien in gzip: engine 135,2 kB, Worker 378,1 kB, tiff 38,5 kB, load 0,9 kB, jbig2-Ersatz 41,6 kB, openjpeg-Ersatz 89,4 kB. Die Werte decken sich mit dem BERICHT.
- **M45:** Aus `states.spec.ts` im vollen e2e-Lauf mit 11 Workern parallel, daher höher als die Einzelwerte des Baus:

  | Schritt | Wert |
  |---|---|
  | PDF erste Fundstelle | 754 ms |
  | PDF Zoom | 294 ms |
  | PDF Scrollen | 994 ms |
  | PDF Wechsel | 194 ms |
  | Bild erste Fundstelle | 823 ms |
  | Bild Zoom | 274 ms |
  | Bild „Ganze Seite“ | 479 ms |
  | zurück vom Bild zum PDF | 591 ms |

  Die Ansicht blieb bedienbar.
- **M55:** schlechtester Textkontrast 6,30 (hell) / 6,32 (dunkel), Linien 6,30 / 7,80.

### Umfang

- **Geändert:** `ui/package.json` (`pdfjs-dist` 6.5.438, `utif2` 4.1.0, beide fest), `ui/pnpm-lock.yaml` (pdfjs-dist, utif2, pako 1.0.11, optional `@napi-rs/canvas` 1.2.1), `ui/vite.config.ts` (nur nach ADR 0218) sowie `ui/viewer/Viewer.svelte` und `i18n/de.json` / `en.json`.
- **Neu:** 79 Dateien, alle unter `ui/viewer/`.
- Nichts außerhalb des erlaubten Umfangs. Kein `ui/public/`, `deny.toml` und `.gitattributes` unverändert.
- **Lizenzen:** pdfjs-dist Apache-2.0, utif2 MIT, pako „MIT AND Zlib“, @napi-rs/canvas MIT. Alle stehen in `allow` von `deny.toml`.
- **Mitgelieferte Daten:** Zeichentabellen BSD-3-Clause, Standardschriften Foxit-Lizenz und SIL OFL 1.1.
- **Ersatzdecoder** (`pdfjs-dist/wasm/`): JBIG2 aus PDFium (BSD-3-artig, `LICENSE_JBIG2`) und OpenJPEG (BSD-2, `LICENSE_OPENJPEG`), jeweils mit der pdf.js-Anpassung von Mozilla (`LICENSE_PDFJS_JBIG2` Apache-2.0, `LICENSE_PDFJS_OPENJPEG` BSD-2). Diese Lizenzdateien werden nicht mit ausgeliefert und stehen nicht im BERICHT (B3).
- Keine unaufgeforderten Extras gefunden. `@napi-rs/canvas` kommt ungewollt als optionale Abhängigkeit mit und ist im BERICHT begründet.

### Sicherheit

- **CSP:** keine Auffälligkeit. Kein `eval` und kein `new Function` im `dist`, keine `.wasm`-Datei, Worker über `?url`. Der Bundle-Test hinter einem Server mit der App-Policy ist grün, E1 wird rot.
- **Netz:** keine Anfrage an fremde Ursprünge in allen Browserläufen (M48).
- **Einschleusung:** kein `{@html}`, `innerHTML` oder `insertAdjacentHTML` in `ui/viewer` (Codesuche, M28).
- **Speicherung:** Bytes landen nicht in `localStorage`, IndexedDB oder Dateien. `blob:`-Adressen werden freigegeben (M46/M49).
- **Personenbezogene Daten im Repo:** Der Benutzername steht als Teil eines absoluten Pfads in 20 Testdateien (B4). Geheimnisse wurden nicht gefunden.
- Mehrbenutzerzugriff ist nicht betroffen (lokale Desktop-App).

### Regressionen

- `pnpm test`: 450/450 grün, darunter alle Hüllentests aus M65.
- `CI=1 pnpm e2e`: 173 grün, 2 übersprungen. K (`chat.spec.ts` inkl. KC78), L (`library.spec.ts` inkl. L13) und `ui/e2e/frame.spec.ts` grün.
- Bekannte Wackelkandidaten (`frame.spec.ts`, KC78, L13) sind in diesem Durchgang nicht aufgetreten.
- Durch diesen Diff ist nichts rot geworden.

### Befunde

**Blocker**

- **B1 (M11): Sprung zur Stelle landet falsch.**
  - Fall (a): Mock-Szenario `stale-sources`, Antwort `chat-stale`, Quelle `pruefordnung.pdf` wählen. Fenster 1440×900, hell und dunkel gleich.
    - Abstand des ersten Ausschnitts zur Oberkante der Ansicht im Verlauf: `scrollTop=0, off=592` → nach dem Sprung `scrollTop=558, off=34` → nach dem nächsten Layout `scrollTop=452, off=-74`; scrollHeight 922 → 816.
    - Erwartet: der erste Ausschnitt oben im sichtbaren Bereich. Tatsächlich steht er 74 px darüber, der Rahmen „veraltet“ und der Block „Zitiert“ sind aus dem Bild.
  - Normalfall: Route `/`, Frage „Wie oft wird ein Gerät geprüft?“, Quelle 1, 1440 px. Der erste Ausschnitt ist oben abgeschnitten, sichtbar ist nur „Mehr Umgebung“.
  - Ursache:
    - `render/jump.ts` setzt `scrollTop` einmalig nach `tick` und `requestAnimationFrame`.
    - Danach misst `PagedView.svelte` die Breite (Start bei 0) und schaltet ab 440 px auf `class:side` (Lageplan daneben).
    - Der Inhalt oberhalb schrumpft, und das Ziel wandert aus dem Bild.
  - Kein Test des Pakets prüft die Lage: G12 (Sprung entfernt) bleibt grün, der M11-Test prüft nur den Fokus.
- **B2 (M12, F-M3): Klick im Lageplan öffnet nicht die angeklickte Seite.**
  - Schritte: Ziel auf `en-arxiv-2203-01017v2-tableformer.pdf`, Element 16 mit Ankern auf Seite 1 und 2, Breite 1440. Im Lageplan auf „Seite 2 von 16“ klicken.
  - Erwartet: „Ganze Seite“ auf Seite 2, Seitenfeld „2“.
  - Tatsächlich: Seitenfeld „1“, die Ansicht steht an der Stelle auf Seite 1, Seite 2 beginnt 125 px unter der Kastenoberkante.
  - Ursache: `PagedView.openPage(page)` setzt `wholeStart`. `WholePages.svelte` ruft im Öffnungseffekt aber `boxes.length > 0 ? toPassage() : toPage(start)` auf und ignoriert `start`, sobald Boxen vorhanden sind.
- **B3 (M64): Ersatzdecoder ohne Herkunft und Lizenz im BERICHT.**
  - `jbig2_nowasm_fallback.js` und `openjpeg_nowasm_fallback.js` erscheinen nur in der Größentabelle und beim Plugin. Herkunft (PDFium-JBIG2, OpenJPEG, Anpassung durch Mozilla) und Lizenzen fehlen.
  - Der Hinweis an Paket O nennt nur die drei Lizenzdateien unter `assets/pdfjs/`. Es fehlen die Lizenzen der Decoder sowie pdfjs-dist (Apache-2.0), utif2 und pako für die Hinweisdatei des Installers.
  - Prüfweg: `grep -i "nowasm|JBIG2|OpenJPEG|PDFium" ui/viewer/BERICHT.md` liefert nur Z. 23, 89, 90 und 154, alle ohne Lizenz.
- **B4 (M67): Benutzerpfade im Paket.**
  - Alle 20 Dateien `ui/viewer/testdata/parser/*.json` enthalten im Feld `"path"` einen absoluten Pfad der Form `<Benutzerordner>\Documents\…\RagOxide-wt\paket-m-ui-viewer\kb-parse\testdata\…`.
  - Prüfweg: `grep -rl "<Benutzername>" ui/viewer/testdata/parser | wc -l` ergibt 20.
  - Die Regelprüfung in `ui/viewer/rules.test.ts` (Z. 14) überspringt `testdata` und findet den Fall deshalb nicht.
  - Vorschlag: relative Pfade bzw. Mock-Beispielpfade schreiben und `testdata/**/*.json` in die Pfadregel aufnehmen.

**Nacharbeit (kein Fehlverhalten, aber im Kriterium verlangter Beleg fehlt)**

- **N1:** Im Paket fehlen die Belegtests zu M10 (`mock:citation-gap` über `evidence.select`), M37 (Stub mit Zitat auf anderer Seite, Stub `io`, Stub `content` null), M38 (1)–(4) und M42 (Ordner unerreichbar und wieder erreichbar, `evidence.open` nach Neueinlesen). Die eigenen Prüftests zeigen korrektes Verhalten und können als Vorlage dienen.

**Vorschläge**

- **V1 (W3):** Bestätigt: Ein aus der Bibliothek geöffnetes Dokument wird geschlossen (leerer Platz), wenn eine während des Öffnens laufende Antwort (`mock:slow-write`) endet. W3 verlangt dazu einen Antrag an die Hülle. Der BERICHT nennt W3 nur als „nicht eigens getestet“. Vorschlag: Antrag ergänzen, etwa „`evidence.open` leert die Quellen“ oder „K setzt die Quellen nur auf der Route `chat` neu“.
- **V2 (F-M18, M56):** Für „+“ das `Icon` „plus“ aus `$shell` nutzen. Nur „−“ selbst zeichnen, ohne eigenes `width="18"`.
- **V3:** Tests ergänzen für G6, G8, G12 (Lage des ersten Ausschnitts, siehe B1), G13, G14, G16, G19, G21 und E5. Heute fängt kein Test diese Änderungen.
- **V4 (M24):** Den Bundle-Test so fassen, dass er beim Berliner Scan, Tabelle a, genau den Tabellensatz verlangt.
- **V5 (M62):** Der Test „screen scale 1.5“ (`views.spec.ts`) und die Messung in `bundle.spec.ts` legen mit `browser.newContext` eigene Seiten an. Sie laufen deshalb nicht unter der Drosselung der Fixture. Die Drosselung auch dort setzen.

### Auslegungen

Alle vertretbar:
- Eine Markierung je Element
- 100 % = 96/72 px je Punkt
- Excel-Fenster mit 8 Spalten und 200 Zeilen
- „Absatz n“ = Index + 1
- „Datei öffnen“ bei zu großer Datei nur im Kopf
- Farben ohne Token als nächstes Token, gemessen
- Papier mit `color-scheme: light`; E6 belegt die Wirkung
- Lesefassung in jsdom
- `damaged.tif`: Seite 2 mit Satz
- Haken und Kreuze gleichgesetzt, dokumentiert
- M09 nur im Browser
- M43 als Messung
- „Ganze Seite“ schmal mit verschachteltem Scrollen, entspricht F-M25
- BigTIFF als unbekannt (Grenze von utif2)
- Rückkehr zu einem anderen Dokument lädt neu, entspricht dem Wortlaut von F-M14

Mit Einschränkung:
- „Fremde Wörter als Teilfolge“ (M13) lockert das Maß etwas. Vertretbar wegen Silbentrennung.

### Anträge des Baus

1. **`@napi-rs/canvas` ausschließen:** berechtigt. M64 ist durch die Begründung im Bericht erfüllt; das Ausschließen spart rund 38 MB und hält jsdom ohne echte Leinwand.
2. **`.gitattributes` für `ui/viewer/testdata`:** vertretbar, heute ohne Schaden. Nach M67 als Wunsch zulässig.
3. **Tokens für Knopfrand und Tintenrahmen:** plausibel, Kontraste gemessen.
4. **Auswahl während der Antwort (an K):** berechtigt und bestätigt. Wird eine Quelle während des Schreibens gewählt, zeigt die Ansicht nach dem Ende den leeren Platz; der Fokus bleibt auf der Marke. Der Antrag deckt W3 nicht ab (V1).
5. **Hinweis an Paket O:** Die Aussage zur CSP stimmt. Die Liste für den Installer ist unvollständig (B3).

### Offene Fragen

1. **M11 gegen F-M23:** Wohin springt die Ansicht bei einer veralteten Quelle: zum Rahmen „veraltet“ mit dem Block „Zitiert“ oder zum ersten Ausschnitt im Block „Jetzt“? Heute scrollt der Sprung Rahmen und ersten Block aus dem Bild.
2. **M10, M37, M38, M42:** Ist der im Kriterium beschriebene Belegtest Teil der Abnahme oder reicht korrektes Verhalten? In diesem Bericht als Nacharbeit N1 gewertet.
3. **M62:** Muss der Lauf unter Drosselung ebenfalls zehnmal laufen? Geprüft wurde dreimal. Der Bau meldet zehnmal mit 580 grün.

### Nicht geprüft

- Desktop-App (Tauri mit CSP und Worker): nicht gebaut, M47 dort NICHT TESTBAR.
- Echter Bildschirmleser, echte Windows-Skalierung (nur `deviceScaleFactor` 1,5), `forced-colors`, macOS.
- `cargo deny` und `cargo test`: keine Rust-Änderung im Diff.
- M24: nicht jedes Ziel der Prüfgrundlage einzeln am Bildschirmfoto bewertet. Stichprobe: Berliner Scan (Tabelle a, Überschrift), `damaged.tif`, `frames-text` S. 3 gedreht.
- M62 „einzeln“: Die Wiederholungsläufe liefen mit 11 parallelen Workern, nicht Test für Test einzeln.
- Englische Bildschirmfotos zu B1 im Normalfall: Der englische Mock-Chat hat kein PDF als Quelle 1. Englisch ist über die Fotos aus `layout.spec.ts` abgedeckt.
- M63 gegen `main`: nicht aussagekräftig, solange Paket L nicht auf `main` liegt; geprüft wurde gegen 6fbd99f.
- Aufgeräumt: kein Dev-Server und kein Browser läuft mehr (Port 5173 frei). Die eigenen Prüfdateien liegen nur in der Kopie, nicht im Worktree.

## Zweiter Durchgang (2026-12-12)

- Commit/Bereich: Branch `paket-m-ui-viewer`. HEAD ist weiter 6fbd99f, der Stand des Pakets liegt ungespeichert im Worktree.
  - `git diff --stat 6fbd99f`: 6 Dateien (896+/226−).
  - 80 neue Dateien, alle unter `ui/viewer/` (neu gegenüber dem ersten Durchgang: `e2e/jump.spec.ts`).
- Prüfort: eine neue Kopie des Worktrees.
  - Nach allen Gegenproben ist die Kopie wieder identisch mit dem Worktree (`diff -rq` ohne Befund).
  - Worktree unverändert.
- Als gegeben geprüft (Entscheidungen des PM):
  - Bei veralteter Quelle ist das Sprungziel die Oberkante des Rahmens „veraltet“.
  - Die Belegtests aus dem Wortlaut der Kriterien gehören zur Abnahme.
  - Der gedrosselte Lauf für M62 geht zehnmal.
- **Gesamtergebnis: PASS.** B1 bis B4 und N1 sind behoben. V1 bis V5 sind umgesetzt. Alle neun Gegenproben, die im ersten Durchgang durchgingen, werden jetzt rot. Es bleiben Kleinigkeiten und Vorschläge, keine Blocker.

### Kriterien (nur geänderte)

| ID | Ergebnis | Nachweis |
|---|---|---|
| M10 | PASS | Neuer Browser-Test „mock:citation-gap: margin number, marker and source row agree …“. Gegenprobe N1d (Randnummer zeigt 3 statt 2) → 1 rot. |
| M11 | PASS | `holdPassage` in `render/jump.ts`, Belege siehe unten. Eigene Messung, Abstand Ziel zur Oberkante des Kastens / `scrollTop`, über 8 Doppelframes und nach 700 ms: Normalfall 1440 px konstant 0/64. Fall (a) 1440 dunkel und 1100 hell konstant 0/12, Ziel `section.stale`; „veraltet“ und „Zitiert bei der Antwort“ sind sichtbar (Bildschirmfoto). Normalfall 1100 px: 41/237 bei `scrollTop` = Scrollraum 237, das Ziel steht also so hoch, wie der Inhalt erlaubt. G12 → 3 Browser-Tests rot, H4 (Rahmen ohne `data-jump`) → rot. |
| M12 / F-M3 | PASS | Eigene Probe, TableFormer-PDF, Element 16. Klick „Seite 2 von 16“: Seitenfeld „2“, Seite 2 steht 8 px unter der Kastenoberkante. Klick auf Seite 1: Feld „1“, Stelle sichtbar (8 px). H7 („atPassage“ ohne Vergleich der Startseite) → rot. E5 (Schwelle 300) → rot. |
| M37 | PASS | Drei neue Stub-Tests in `paged.test.ts`. N1c (`document_file` auch ohne Inhalt) → 3 rot, darunter der Test zu `content` null. |
| M38 | PASS | Neue Tests „M38 (1)“ bis „M38 (4)“. N1a (fehlendes Blatt ohne Satz) → „M38 (4)“ rot. N1b (`in_notes` übergangen) → 4 rot. Zu (1) siehe Auslegungen. |
| M42 | PASS | Zwei neue Tests: Ordner per `setReachable` und `scope_changed`; `evidence.open`, danach neu eingelesen. G19 → rot. |
| M56 / F-M18 | PASS | „+“ als `Icon` „plus“ aus `$shell`. „−“ selbst gezeichnet (fehlt in `Icon`), ohne `width`-Attribut, Größe über Tokens. Regeltest „only tokens“ grün. |
| M59–M61 | PASS | Zuordnung und Gegenproben-Tabelle im README ergänzt. Die neun bisher ungefangenen Gegenproben werden rot (siehe unten). |
| M62 | PASS (Einschränkung) | Siehe Wiederholungsläufe. |
| M64 | PASS | Der BERICHT nennt jetzt Herkunft und Lizenz der Ersatzdecoder: JBIG2 aus PDFium (BSD-3-Clause, Teile Apache-2.0), OpenJPEG (BSD-2), jeweils mit der Anpassung von Mozilla. Die vier Lizenzdateien liegen im Bundle. Der Hinweis an Paket O ist vollständig: pdfjs-dist, utif2, pako, Decoder, Zeichentabellen, Schriften. H5 (Plugin ohne `LICENSE_PDFJS_JBIG2`) → Bundle-Test rot. |
| M67 | PASS | Codesuche nach dem Benutzernamen in `ui/viewer`: 0 Treffer. `source.path` der 20 Parser-JSON ist jetzt relativ (`corpus/…`, `kb-parse/testdata/…`, `ui/viewer/testdata/…`). `rules.test.ts` durchsucht `testdata/**/*.json` und `*.py`. H6 (absoluter Pfad in `cjk.pdf.json`) → „no user or session paths (M67)“ rot. |
| M69 | PASS (Auslegung, siehe Frage 1) | Diff Zeile für Zeile verglichen: nur die neue Funktion `pdfjsAssets()`, einzige geänderte Zeile `plugins`. `dist/assets/pdfjs/` enthält 9 Dateien, alle Byte für Byte gleich mit `node_modules/pdfjs-dist`. Der Dev-Server liefert dieselben Bytes (vier Dateien stichprobenhaft verglichen). Kleinigkeit: Der BERICHT schreibt noch „39 Zeilen neu“, tatsächlich sind es 45. |
| M24 (V4) | PASS | Der Bundle-Test verlangt beim Berliner Scan, Tabelle a, genau den Tabellensatz. G13 → rot. |

Alle übrigen Kriterien und Festlegungen sind unverändert PASS wie im ersten Durchgang. M47 (Desktop-App) bleibt NICHT TESTBAR. Bestätigt wird das durch die grünen Läufe unten.

### Gegenproben

Jede Gegenprobe wurde einzeln in der Kopie ausgeführt und danach zurückgesetzt.

| ID | Änderung | Ergebnis |
|---|---|---|
| G6 | neutraler Satz auch ohne Hash | rot („… entry without a hash: no neutral line (F-M13)“) |
| G8 | sieben statt sechs Ausschnitte offen | rot („at most six excerpts open …“) |
| G12 | `holdPassage` nie gerufen | Komponenten grün, Browser rot (3 Tests, `jump.spec.ts`) |
| G13 | Tabellensatz bei Scan nie | Komponenten grün, Browser rot (1) |
| G14 | Hinweis als `role="alert"` | rot (M54) |
| G16 | Text-Ausschnitt ohne Nachbarelemente | rot (F-M5) |
| G19 | Ordnerwechsel lädt nicht neu | rot (M42) |
| G21 | überholte Quelle nicht freigegeben | rot („… released at once (M46, F-M14)“) |
| E5 | Lageplan schon ab 300 px daneben | rot („… beside the excerpts from 440 px …“) |
| H4 | Rahmen „veraltet“ ohne `data-jump` | rot (Browser) |
| H5 | Plugin ohne `LICENSE_PDFJS_JBIG2` | rot (Bundle) |
| H6 | absoluter Benutzerpfad in Parser-JSON | rot |
| H7 | Lageplan öffnet immer an der Stelle | rot (Browser) |
| N1a–N1d | siehe Tabelle Kriterien | alle rot |
| H1 | Halten endet nicht bei `pointerdown` | **grün** (kein Test) |
| H2 | Halten endet nicht bei Tasten | **grün** (kein Test) |
| H3 | altes Halten beim Zielwechsel nicht beendet | **grün** im Paket; die eigene Leckprobe zeigt 1 → 12 Beobachter nach 12 Wechseln |
| H8 | Halten ohne `ResizeObserver` | **grün**; auch die eigenen Lageproben unverändert |

Zusammen 26 Gegenproben, davon 22 rot. Alle 9 Pflicht-Gegenproben aus dem ersten Durchgang sind rot.

### Mechanismus `holdPassage`

- **Ende durch den Nutzer:** `wheel`, `touchstart`, `pointerdown` und `keydown` auf dem Scrollkasten beenden das Halten. Ebenso ein neues Ziel (`release()` im Effekt) und das Entfernen der Ansicht (`onDestroy`).
  - Belegt: Mausrad (Test des Pakets) und PageUp im Kasten (eigene Probe). Nach PageUp bleibt der Abstand 64 px, auch nach einer Änderung der Fensterbreite; kein Zurückspringen.
  - Ein Klick in die Scrollleiste des Kastens liefert `pointerdown` und `mousedown` am Kasten (Ereignisprotokoll der eigenen Probe). Damit endet das Halten auch beim Ziehen der Scrollleiste.
- **Kein Leck:** Eigene Probe mit 12 Zielwechseln zwischen Quelle 1 und 2.
  - Es bleibt genau ein `MutationObserver` am Kasten (1 in allen 12 Messungen).
  - Die Zahl der `ResizeObserver` pendelt zwischen 6 und 7 und wächst nicht.
- **Grenze, nicht reproduziert, nur aus dem Code abgeleitet:** Ohne Eingriff hält die Ansicht das Ziel unbegrenzt und richtet es bei jeder Größen- oder Knotenänderung im Kasten neu aus. Bewegt jemand den Kasten ohne Taste oder Zeiger im Kasten, kann eine spätere Layoutänderung das Ziel zurückholen. Mögliche Wege:
  - virtueller Cursor eines Bildschirmlesers
  - Suche im Browser
  - der erste Tab von außerhalb in den Kasten
- Bewertung: Dem Nutzer wird das Scrollen in den geprüften Wegen nicht weggenommen. Vorschlag V7 unten.

### Auslegungen

- **Klick im Lageplan:** vertretbar und deckt F-M3 („öffnet ‚Ganze Seite‘ auf dieser Seite“). Beginnt die Stelle auf der angeklickten Seite, öffnet die Ansicht an der Stelle, sonst am Seitenanfang. Das Seitenfeld zeigt immer die angeklickte Seite (eigene Probe).
- **M38 (1), zitierter Text als unmarkiertes Nachbarelement:** vertretbar. Der Kern von F-M23 ist erfüllt: M sucht und markiert das Zitat im heutigen Stand nicht, markiert ist der Absatz am Ankerindex. Der Wortlaut „erscheint nur im ersten Block“ kollidiert aber mit F-M5 (ein Element davor und danach). Bestätigung durch den PM empfohlen (Frage 2).

### W3 (Antrag 6)

- Eigene Probe, je zweimal: Dokument aus der Bibliothek öffnen, während eine Antwort mit `mock:slow-write` läuft (Verlauf alle 200 ms).
  - `pruefordnung.pdf`: einmal ab 46 ms „leer“, einmal ab 46 ms „Dokument“ und bei 15,5 s „leer“.
  - `onboarding.docx`: einmal „Dokument“ und bei 16,0 s „leer“, einmal ab 50 ms „leer“.
  - Dasselbe nach dem Ende der Antwort: das Dokument bleibt.
- Der Befund des Baus („erscheint gar nicht“) tritt also nur in einem Teil der Läufe auf. In den übrigen schließt das Ende der Antwort das Dokument. In beiden Fällen ist das Dokument verloren, und das Verhalten hängt vom Zeitpunkt ab.
- **Zurechnung: Hülle und K, nicht M.**
  - `evidence.setSources` in der Hülle leert das Ziel.
  - K ruft es auf der Route `chat` auf, sobald die Quellen der aktiven Antwort von den angezeigten abweichen (Effekt `wanted` in `ui/chat/Chat.svelte`, `finish` in `ui/chat/state.svelte.ts`).
  - M schreibt das Ziel nur über `select` und `backToAnswer` (M04).
- **Sperrt kein Kriterium von M:**
  - M34 und M60 verlangen `evidence.open` ohne laufende Antwort; beide sind grün.
  - W3 verlangt von M Prüfung und Antrag; beides liegt vor (Antrag 6).
- Empfehlung: Antrag 6 an Hülle und K vor dem Zusammenführen entscheiden.

### Prüfbefehle (Kopie, `ui/`)

| Befehl | Ergebnis |
|---|---|
| `pnpm install --frozen-lockfile` | in Ordnung |
| `pnpm lint` | EXIT 0 |
| `pnpm check` | 530 Dateien, 0 Fehler, 0 Warnungen |
| `pnpm test` | 26 Dateien, 465/465 grün |
| `pnpm build` | ohne Warnung |
| `CI=1 pnpm e2e` | 178 grün, 2 übersprungen (Messungen), 0 rot. `frame.spec.ts`, KC78 und L13 grün im ersten Lauf. |
| M-Browser-Tests `--repeat-each=10` (6 Dateien, 11 Worker) | 630 grün, 20 übersprungen, 0 rot (8,6 min) |
| M-Browser-Tests `VIEWER_CPU_THROTTLE=4 --repeat-each=10` (11 Worker) | 623 grün, 20 übersprungen, **7 rot**, alle durch das Zeitbudget von 30 s (21,1 min) |
| Die drei betroffenen Tests, gedrosselt ×10 (4 Worker) | 30/30 grün, Dauer 7,4–14,4 s |

- **Die 7 roten Fälle im gedrosselten Lauf:**
  - `views.spec.ts` „image kind from the bytes …“ (M22): 4×
  - `pdf.spec.ts` „frames-text …“ (M13): 2×
  - `pdf.spec.ts` „whole page with 320 pages …“ (M15): 1×
  - Ursache: Überbelegung mit 11 Workern bei Drosselung ×4 und hoher Fremdlast. Mit 4 Workern liefen dieselben Tests zehnmal grün.
- Damit ist jeder M-Browser-Test mindestens einmal zehnmal gedrosselt ohne Fehlschlag gelaufen, die meisten in voller Parallelität. Vorschlag V6.
- **Ein erster gedrosselter Versuch ist ungültig:** Der Rechner ging nach 87 Tests in den Ruhezustand (`ERR_NETWORK_IO_SUSPENDED`, Worker-Abstürze 0xC0000142). Der Lauf wurde vollständig wiederholt (Tabelle oben).
- **M44** (gzip -9 gegen den Basis-Build 6fbd99f):
  - Start-JS 106.284 → 129.462 B, CSS 8.847 → 10.760 B, zusammen +25,1 kB (Ziel ≤ 30 kB); deckt sich mit dem BERICHT.
  - engine, load, tiff und Worker werden nur dynamisch geladen.
  - Kein `eval`, kein `new Function`, keine `.wasm`-Datei im `dist`.
- **Fremdlast:**
  - CPU 32 % vor dem e2e-Lauf, 62–64 % während des gedrosselten Laufs.
  - Parallel liefen ein `cargo`-Prozess (Rust-Bau J) und drei `python`-Prozesse (Integrationsprobe).
  - M43 und M27 nicht neu gemessen, weil das Zeichnen unverändert ist.

### Regressionen

- Keine. Hülle, K, L und `frame.spec.ts` sind grün. Durch die Nacharbeit wurde nichts rot.

### Befunde

**Blocker:** keine.

**Kleinigkeiten**

- K1 (M69): Der BERICHT nennt „39 Zeilen neu“, der Diff zeigt 45 neue Zeilen.

**Vorschläge**

- V6 (M62): Den M22-Test „image kind from the bytes …“ aufteilen oder mit `test.slow()` versehen. Er braucht gedrosselt bis 14 s und reißt bei voller Parallelität unter Last das Budget von 30 s.
- V7 (M11): Das Halten zusätzlich bei einem `scroll`-Ereignis beenden, das nicht von der eigenen Ausrichtung stammt. Alternativ das Halten nach dem ersten gezeichneten Ausschnitt plus kurzer Frist beenden. Das deckt Bildschirmleser, Suche im Browser und Tab von außen ab.
- V8: Tests ergänzen für das Ende des Haltens bei `pointerdown` und `keydown` (H1, H2) und für das Beenden beim Zielwechsel (H3). Vorlage: zwölf Zielwechsel, Zahl der Beobachter am Kasten bleibt 1. Bei H8 prüft der Fensterbreiten-Teil von `jump.spec.ts` das Halten über `ResizeObserver` nicht wirklich.

### Offene Fragen

1. **M69 „genau“:** Unter `dist/assets/pdfjs/` liegen neben Decodern und den Lizenzen nach F-M26 jetzt auch die vier Decoder-Lizenzen. Das ist sachlich geboten (BSD verlangt den Vermerk bei Weitergabe in Binärform; M64 verlangt die Lizenz der Decoder), geht aber über den Wortlaut von M69 und ADR 0218 hinaus. Bestätigung oder Nachtrag zu ADR 0218 durch den PM.
2. **M38 (1):** Darf der zitierte Absatz im Block „Jetzt an dieser Stelle“ als unmarkiertes Nachbarelement nach F-M5 erscheinen? Als Auslegung bewertet.

### Nicht geprüft

- Desktop-App mit Tauri (M47), echter Bildschirmleser, echte Windows-Skalierung, `forced-colors`, macOS: unverändert nicht geprüft.
- Die Grenze aus V7 (Bildschirmleser, Suche im Browser): nur aus dem Code abgeleitet, nicht reproduziert.
- M43 und M27 nicht neu gemessen (Zeichnen unverändert).
- Aufgeräumt:
  - kein Dev-Server auf Port 5173, kein Playwright-Browser, kein eigener Node-Prozess mehr.
  - Die eigenen Prüfordner beider Durchgänge sind gelöscht.
  - Worktree und Haupt-Repo unverändert.

## Dritter Durchgang (2026-12-12)

- **Gegenstand:** Nacharbeit 2 im Worktree `paket-m-ui-viewer`. HEAD ist weiter 6fbd99f, der Stand liegt ungespeichert im Worktree.
  - `git diff --stat 6fbd99f`: 11 Dateien (806+/228−).
  - 81 neue Dateien: 80 unter `ui/viewer/`, dazu `ui/pnpm-workspace.yaml`.
- **Spezifikation:** `docs/abnahme-ui-viewer.md` auf `main` (Stand da378fc), dazu ADR 0267, 0269, 0270, 0272, 0273 und 0289.
- **Prüfort:** eine neue Kopie des Worktrees. Sie war nach allen Gegenproben wieder identisch mit dem Worktree (`diff -rq` ohne Befund). Der Worktree ist unverändert.
- **Gesamtergebnis: PASS.**
  - V6, V7, V8 und W3 nach ADR 0289 sind umgesetzt, ebenso die drei Freigaben aus ADR 0270, die M betreffen, sowie ADR 0272.
  - Die Gegenproben H1, H2, H3 und H8 werden jetzt rot.
  - Alle Prüfläufe aus M65 und beide Wiederholungsläufe sind grün.
  - Es bleiben zwei Kleinigkeiten, keine Blocker.

### Kriterien (nur geänderte)

| ID | Ergebnis | Nachweis |
|---|---|---|
| M11 (V7, V8; ADR 0267) | PASS | `holdPassage` beendet das Halten jetzt auch bei einem fremden `scroll` (Abweichung vom zuletzt selbst gesetzten `scrollTop` > 1 px). Ausgenommen ist ein Kasten, den das Layout verkürzt. `overflow-anchor: none` am Kasten. In `jump.spec.ts` gibt es neue Tests für Scroll von außen, Zeigen, Taste und 12 Zielwechsel (genau ein Beobachter bleibt). Gegenproben H1, H2, H3, H8, V7, V7b und V7c → alle rot, jeweils mit Zusicherungsfehler, nicht durch Zeitablauf. Kontrolllauf ohne Änderung: 7/7 grün. |
| M38 (1) (ADR 0273) | PASS | Die Spezifikation sagt jetzt „im zweiten Block nicht markiert, darf als Nachbar stehen“. Der Test „M38 (1)“ prüft genau das. Code unverändert. |
| M55 | PASS | `layout.spec.ts` im e2e-Lauf: Texte mindestens 6,30 (hell) / 6,32 (dunkel), Linien mindestens 6,30 (hell) / 3,83 (dunkel), 0 Überläufe. Die dunklen Linien sinken durch `--color-tray-border` von 7,80 auf 3,83 und liegen damit über 3:1 (Wert des Entwurfs). |
| M56 (W5, ADR 0270) | PASS | M nutzt `--color-tray-border` (Ränder der Knöpfe auf der Ablage und der Seitenknöpfe im Lageplan) und `--color-ink-frame` (Rahmen der Markierung in Ausschnitt, Ganzer Seite und Lageplan). Alle drei Verwendungen von `--color-ink-frame` liegen in Flächen mit `color-scheme: light`, wirksam ist also immer `#1F4E8C`. |
| M62 (V6) | PASS | Der M22-Test hat `test.slow()`. `viewer/e2e --repeat-each=10` (11 Worker): 690 grün, 20 übersprungen (Messungen), 0 rot (10,4 min). Mit `VIEWER_CPU_THROTTLE=4 --repeat-each=10 --workers=4`: 690 grün, 20 übersprungen, 0 rot (26,7 min). |
| M63 (ADR 0270, 0289) | PASS | Neu im Umfang sind nur die freigegebenen Dateien: `ui/pnpm-workspace.yaml`, `.gitattributes`, `ui/shell/tokens.css` mit Beschreibung in `ui/README.md`, `ui/chat/state.svelte.ts` und `ui/chat/Chat.svelte`. Unverändert gegenüber 6fbd99f sind `ui/e2e/` (also auch `frame.spec.ts`; Freigabe 4 macht nicht M), `ui/shell/App.test.ts`, `ui/chat/e2e/`, `ui/chat/Chat.test.ts`, `app/`, `kb-core/`, `deny.toml`, `Cargo.toml`, `Cargo.lock` und `ui/playwright.config.ts`: `git diff --stat` ohne Ausgabe. |
| M64 (ADR 0270, 0272) | PASS | `@napi-rs/canvas` ist ausgeschlossen und nach `pnpm install --frozen-lockfile` nicht installiert. Der BERICHT listet für Paket O alles: pdfjs-dist, utif2, pako, die vier Decoder-Lizenzen mit der Pflicht, die vollständigen Texte aufzunehmen, Zeichentabellen und Standardschriften. |
| M69 / F-M26 (ADR 0272) | PASS | `dist/assets/pdfjs/` enthält genau 5 Dateien: zwei Decoder, `cmaps/LICENSE`, `standard_fonts/LICENSE_FOXIT` und `standard_fonts/LICENSE_LIBERATION`, alle Byte für Byte gleich mit `node_modules/pdfjs-dist`. Keine Decoder-Lizenz. Gegenprobe „Decoder-Lizenz wieder im Plugin“ → Bundle-Test rot. Diff der `vite.config.ts`: nur `pdfjsAssets()` neu, einzige gelöschte Zeile die alte Liste `plugins`. Zur Zeilenzahl siehe K2. |
| W3 (ADR 0289) | PASS | Diff in `ui/chat/` Zeile für Zeile verglichen (siehe unten). Belegtest in `states.spec.ts` für PDF und DOCX. Gegenproben W3a, W3b, W3c → je 2/2 rot. Kontrolllauf 2/2 grün. |

Alle übrigen Kriterien und Festlegungen sind unverändert PASS wie im zweiten Durchgang. M47 (Desktop-App) bleibt NICHT TESTBAR. Bestätigt wird das durch die grünen Läufe unten.

### W3 nach ADR 0289

- **`ui/chat/state.svelte.ts`:** Neu ist nur `keepingOpened(change)` (11 Zeilen mit Kommentar). Die Funktion merkt sich ein Ziel mit `number === null`, führt `change` aus und ruft `evidence.open(opened)`, wenn die Ansicht danach leer ist. In `finish()` ist der bestehende Block (`openChat`, `setTitle`, `setSources`) unverändert in `keepingOpened(() => …)` gehüllt.
- **`ui/chat/Chat.svelte`:** Der Import ist umgebrochen und um `keepingOpened` ergänzt. Im Effekt `wanted` wird `setSources(next)` in `keepingOpened` gehüllt.
- Sonst keine Zeile geändert. Hülle (`ui/shell/workspace.svelte.ts`) unverändert.
- **Gegenproben (Belegtest PDF und DOCX):**

  | ID | Änderung | Ergebnis |
  |---|---|---|
  | W3a | Wiederöffnen entfernt | 2/2 rot |
  | W3b | nur der Effekt `wanted` ohne `keepingOpened` | 2/2 rot |
  | W3c | nur `finish()` ohne `keepingOpened` | 2/2 rot |

  Beide Aufrufstellen sind also nötig und belegt.
- **Tests von K:** unverändert und grün. Im e2e-Lauf alle K-Tests grün, darunter KC78 21×. `pnpm test` 465/465 bei niedriger Last.
- **Unter Volllast:** Bei 100 % CPU durch fremde Prozesse wurden einzelne K-Komponententests rot (Zeitlimit 1 s von `waitFor`, wechselnde Tests). Der Wechsellauf mit Basiscode und Paketcode von `ui/chat/`, je 4×, zeigt rote Fälle auch beim Basiscode: Lauf 3 Basis mit KC04 und KC75 rot, alle Läufe mit dem Paketcode grün. Das liegt an der Last und nicht an `keepingOpened`.

### Freigaben aus ADR 0270

1. **pnpm-Ausschluss:** `ui/pnpm-workspace.yaml` mit `ignoredOptionalDependencies: ["@napi-rs/canvas"]`.
   - Das Lock hat gegenüber der Basis nur neue Zeilen: `pdfjs-dist`, `utif2`, `pako`, Block `ignoredOptionalDependencies`. Keine gelöschte Zeile.
   - `pnpm install --frozen-lockfile` ist in Ordnung. Ein `pnpm install` ohne `--frozen-lockfile` lässt das Lock Byte für Byte unverändert.
   - `node_modules/@napi-rs` gibt es nicht.
2. **`.gitattributes`:** `ui/viewer/testdata/*.pdf`, `*.tif` und `*.png` als `binary`.
   - `git check-attr`: alle 9 Binärdateien `binary: set`, die JSON bleiben `text: auto`.
   - Der Eintrag deckt alle Binärdateien in `testdata/` ab (7 PDF, 1 TIF, 1 PNG).
3. **Tokens:** `--color-tray-border: light-dark(#57534b, #7d776d)` und `--color-ink-frame: light-dark(#1f4e8c, #9dbdf0)`. Kontraste selbst nachgerechnet:

   | Farbe | Fläche | Kontrast |
   |---|---|---|
   | `#57534b` | `#ebe9e3` | 6,30 |
   | `#7d776d` | `#1e1c1a` | 3,83 |
   | `#1f4e8c` | `#ffffff` | 8,31 |
   | `#1f4e8c` | `#ffe38a` | 6,57 |

   Die dunkle Hälfte von `--color-ink-frame` (`#9DBDF0`) nennt ADR 0270 nicht. Sie folgt der Regel „alle Farben `light-dark()`“ aus `ui/README.md`, ist in M nie wirksam und ist vertretbar.
4. **`ui/README.md`:** Die Token-Tabelle ist um beide Tokens mit Kontrast ergänzt. Die bestehenden Zeilen sind nur neu ausgerichtet (Tabellenbreite), inhaltlich unverändert.

### Gegenproben

Einzeln ausgeführt in der Kopie, danach zurückgesetzt. Zwei Worker.

| ID | Änderung | Ergebnis |
|---|---|---|
| K0 | keine (Kontrolle `jump.spec.ts`) | grün, 7/7 |
| H1 | `pointerdown` nicht in `USER` | rot |
| H2 | `keydown` nicht in `USER` | rot |
| H3 | altes Halten beim Zielwechsel nicht beendet | rot |
| H8 | ohne `ResizeObserver` | rot |
| V7 | ohne `scroll`-Handler | rot |
| V7b | ohne `overflow-anchor: none` | rot (2) |
| V7c | Verkürzung des Kastens beendet das Halten | rot (6) |
| K1 | keine (Kontrolle W3) | grün, 2/2 |
| W3a | Wiederöffnen entfernt | rot (2) |
| W3b | Effekt `wanted` ohne `keepingOpened` | rot (2) |
| W3c | `finish()` ohne `keepingOpened` | rot (2) |
| M69 | Decoder-Lizenz wieder im Plugin | rot |

11 Gegenproben, alle rot; beide Kontrollen grün.

### Prüfbefehle (Kopie, `ui/`)

| Befehl | Ergebnis |
|---|---|
| `pnpm install --frozen-lockfile` | in Ordnung |
| `pnpm lint` | EXIT 0 |
| `pnpm check` | 530 Dateien, 0 Fehler, 0 Warnungen |
| `pnpm test` | 26 Dateien, 465/465 grün (Lauf bei niedriger Last) |
| `pnpm build` | ohne Warnung |
| `CI=1 pnpm e2e` | 184 grün, 2 übersprungen (Messungen), 0 rot. `frame.spec.ts` (27 Tests), KC78 (21) und L13 grün im ersten Lauf. |
| `viewer/e2e --repeat-each=10` | 690 grün, 20 übersprungen, 0 rot |
| `VIEWER_CPU_THROTTLE=4 viewer/e2e --repeat-each=10 --workers=4` | 690 grün, 20 übersprungen, 0 rot |

- **Bei Volllast:** Zwei frühere `pnpm test`-Läufe liefen bei 100 % CPU durch fremde Last und wurden in K und L rot (3 bzw. 10 Tests, alle Zeitlimits). Sie werden nicht gewertet, siehe W3.
- **M44** (gzip -9 gegen den Basis-Build 6fbd99f):
  - Start-JS 106.284 → 129.581 B, CSS 8.847 → 10.795 B, zusammen +25,2 kB (Ziel ≤ 30 kB); deckt sich mit dem BERICHT.
  - engine und load werden nur dynamisch geladen.
  - Kein `eval` und kein `new Function`, keine `.wasm`-Datei.
- **Fremdlast:**
  - Während der Komponententests und Gegenproben 100 % CPU (Integrationsprobe mit 23 `python`-Prozessen, ein `cargo`-Prozess).
  - Beim gültigen `pnpm test` 9 %.
  - Bei e2e und Wiederholungsläufen 39–94 % (2 `python`- und 1–7 `cargo`/`rustc`-Prozesse; Rust-Bau J).
  - M43 und M27 nicht neu gemessen (Zeichnen unverändert; M27 nach ADR 0269 bestanden).

### Regressionen

- Keine. Hülle, K, L und `frame.spec.ts` sind im e2e-Lauf grün. Die gemeinsamen Testdateien sind unverändert.

### Befunde

**Blocker:** keine.

**Kleinigkeiten**

- **K2 (M69, Zählweise):** Der BERICHT nennt „39 Zeilen neu, 1 Zeile geändert“. `git diff --numstat 6fbd99f -- ui/vite.config.ts` ergibt 39 hinzugefügt und 1 gelöscht, also 38 neue Zeilen plus die geänderte Zeile `plugins`. Die Angabe zählt die geänderte Zeile doppelt; in Nacharbeit 1 war es entsprechend.
- **K3 (ADR 0270, Token):** `--color-ink-frame` hat eine dunkle Hälfte (`#9DBDF0`), die ADR 0270 nicht nennt. In M ist sie nie wirksam. Vertretbar, zur Kenntnis.

**Hinweis (nicht M):** Endet die erste Antwort eines neuen Chats, holt `finish()` den Nutzer aus der Bibliothek in den Chat (`workspace.openChat` navigiert). Das ist im BERICHT und nach ADR 0289 in `docs/todo.md` vermerkt.

### Offene Fragen

- Keine.

### Nicht geprüft

- Unverändert nicht geprüft: Desktop-App mit Tauri (M47), echter Bildschirmleser, echte Windows-Skalierung, `forced-colors`, macOS.
- Freigabe 4 aus ADR 0270 (`frame.spec.ts:330`): nicht Gegenstand von M. Die Datei ist im Diff unverändert.
- `cargo deny`: nicht ausgeführt; keine Rust-Änderung gegenüber der Basis.
- Aufgeräumt:
  - kein Dev-Server auf Port 5173, kein Playwright-Browser, kein eigener Node-Prozess.
  - Der eigene Prüfordner ist gelöscht.
  - Worktree und Haupt-Repo unverändert.
