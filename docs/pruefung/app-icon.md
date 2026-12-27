# Prüfbericht: App-Icon (ADR 0329)

- **Datum:** 2026-12-27
- **Gegenstand:** Branch `app-icon` auf `e619551`, Änderungen uncommittet: `app/icons/` (sechs Dateien), `app/icons/source/` (`icon.svg`, `icon-small.svg`, `render.mjs`), ADR 0329, `app/README.md`, `docs/todo.md`, `docs/analyse/README.md`.
- **Maßstab:** ADR 0329 und die Kriterien K1 bis K8 des Prüfauftrags.
- **Prüfer:** unabhängig nach ADR 0011, hat nicht gebaut und nichts korrigiert. Gearbeitet wurde in einer Kopie im Temp-Ordner und mit eigenen Attrappen-Apps (Kennung `test.pruefung.icon.*`, nicht gestartet), beides danach entfernt. RagOxide wurde nicht gestartet, die installierte App und ihr Datenordner nicht angefasst.
- **Umgebung:** macOS 27.2.1 (26B7131), Apple Silicon, Node 26.13.1, Playwright 1.65.1.

## Gesamturteil

**PASS**, mit Hinweisen H1 bis H4. Kein FAIL.

## Urteil je Kriterium

| Kriterium | Urteil | Nachweis |
|---|---|---|
| K1 Dateien, Maße, Format | **PASS** | Alle fünf Dateien aus `tauri.conf.json` und `icon.png` sind da. `file`: 32×32, 128×128, 256×256 (`@2x`), 512×512, je RGBA 8 Bit. PNGs, ICO-Einträge und Icon aus dem ICNS angesehen: überall die neue Zeichnung, nirgends der graue Platzhalter (zum Vergleich aus `HEAD` gezeichnet). |
| K2 `render.mjs` wiederholbar | **PASS** | In der Kopie die sechs Dateien gelöscht und zweimal erzeugt: beide Male SHA-256 aller sechs Dateien gleich dem Worktree. Kein Temp-Ordner bleibt zurück. Grenze: H2. |
| K3 ICNS und ICO | **PASS** | ICNS: `ic12` 64, `ic07` 128, `ic13` und `ic08` 256, `ic14` und `ic09` 512, `ic10` 1024, `ic11` 32 (16 pt @2x), `info`; keine 1x-Einträge für 16 und 32 (`ic04`, `ic05`, `is32`, `il32`). ICO: 32, 16, 24, 48, 64, 256 in dieser Reihenfolge, je gültiges PNG (Signatur, IHDR-Maße, `IEND`), 32 Bit, Versätze lückenlos bis zum Dateiende. Begründung der Reihenfolge veraltet: H1. |
| K4 Zeichnung durch macOS | **PASS** | `NSWorkspace.shared.icon(forFile:)` (absoluter Pfad) in 16, 32, 48, 64, 128, 256 pt bei 1x und 2x auf hellem und dunklem Grund gezeichnet, 24 Bilder angesehen: kein grauer Rahmen, keine Bildfehler. Bei 16 pt @2x erscheint die kleine Fassung, bei 16 und 32 pt @1x die verkleinerte große, wie im ADR beschrieben. |
| K5 Gegenprobe grauer Rahmen | **PASS** | ICNS mit zusätzlichen 1x-Einträgen für 16 und 32 px (`ic04`, `ic05`): grauer Rahmen bei 16 und 32 pt @1x, alle übrigen Größen unverändert. Auch die Ursache stimmt: Nach Hin- und Rückweg durch `iconutil` weichen beim 1x-Eintrag für 32 px 82 von 1.024 Pixeln ab (die Liste zeigt teiltransparente Randpixel, z. B. `57,122,207,192` → `76,162,255,192`), beim Eintrag 16 pt @2x keiner. |
| K6 Zeichnung G1 | **PASS** | Tintenblauer Grund, weißes Blatt mit zwei Zeilen, Lupe aus blauem Glas, breites gelbes Band, heller Griff. Die Form reicht von 100 bis 924, also 824 px in 1024. Kleine Fassung (ICO, 16 px): Blatt, dunkler Lupenring, gelbes Band und Griff erkennbar. |
| K7 Doku | **PASS** | ADR 0329, `app/README.md`, `docs/todo.md` und `docs/analyse/README.md` stimmen mit dem Stand überein; die Runden im ADR decken sich mit der Studie im Projektgedächtnis, die Zeile zu `icon.icns` in `app/BERICHT.md` gibt es. Keine Canvas-Links, keine unerwünschten Werkzeug-Hinweise in den Änderungen, auch nicht in den Metadaten der Bilder. Ergänzung: H2. |
| K8 Test `bundle` | **PASS** | `nice -n 15 cargo test --locked -p ragoxide-app --test bundle`: 6 bestanden, 0 fehlgeschlagen. Davon prüft `the_programs_of_a_built_app_run_from_the_bundle` ohne `RAGOXIDE_TEST_APP_BUNDLE` nichts (überspringt sich). Kein Test des Laufs prüft die Icons selbst. |

## Hinweise

- **H1 (Kommentar in `render.mjs` falsch):** „Tauri takes the first entry for the window, so 32 leads“ gilt für `tauri-codegen` 2.6.3 (`entries()[0]`), nicht für das gesperrte 2.7.4. Dort kommt das Fenster-Icon unter Windows aus der Icon-Ressource der App in der Größe, die Windows verlangt (`default_window_icon_from_app_icon_resource`, tauri 2.12.5). Die Reihenfolge schadet nicht, nur die Begründung ist überholt. Gelesen, nicht unter Windows geprüft.
- **H2 (Voraussetzungen von `render.mjs`):** Das Skript startet Chromium aus Playwright. `app/README.md` und der Kopf des Skripts nennen nur die Pakete von `ui/`, nicht den Browser (`playwright install chromium`). Mit einer anderen Playwright-Fassung können sich die Bytes ändern; die Gleichheit aus K2 gilt für 1.65.1.
- **H3 (16 pt auf Bildschirmen ohne Retina):** Dort erscheint die verkleinerte große Zeichnung. Blatt und gelbes Band sind erkennbar, der Lupenring verschwimmt mit dem Blatt. Folge der Entscheidung zu den 1x-Einträgen, im ADR genannt; mit 1x-Einträgen aus `iconutil` käme der graue Rahmen.
- **H4 (`app/BERICHT.md`):** Die Dateiliste nennt noch Größe und Hash des alten `icon.icns` (16.064 Byte). Das ist richtig, solange kein neues DMG gebaut ist, und muss mit dem nächsten Bau nachgezogen werden (steht im ADR).

## Nicht geprüft

- Echtes Dock und echter Finder, auch nicht das Icon im DMG und in der gebauten App (kein Bau, die App des Inhabers blieb unberührt).
- Dunkel- und Einfarbig-Modus der Icons in macOS; „dunkel“ in K4 meint nur den Hintergrund und das dunkle Erscheinungsbild beim Zeichnen.
- Windows (Taskleiste, Explorer, Fenster): kein Gerät; das ICO wurde nur als Datei geprüft.
- Ältere macOS-Fassungen (14 bis 26).
- Voller Workspace-Bau, Clippy und die übrigen Tests (nicht im Auftrag).
