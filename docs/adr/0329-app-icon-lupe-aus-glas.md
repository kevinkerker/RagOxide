# 0329: App-Icon: Lupe aus blauem Glas über einem Blatt

- **Datum:** 2026-12-27
- **Status:** angenommen

## Kontext

Seit dem Grundgerüst (2026-11-16) war das App-Icon ein Platzhalter, ein graues Quadrat. Es wäre so im Dock, im Finder und im DMG des Mac-Release erschienen. Die Designstudie lief am 2026-12-27 über sieben Runden: vier Motive (Fundstelle, Oxid, Monogramm, Ochse), die Fundstelle als Steampunk, die Lupe in den Farben der App, Mischungen daraus und schlichte Fassungen.

## Betrachtete Optionen

Motiv, letzte Auswahl:

1. **G1: Blatt mit einer Lupe aus blauem Glas und breitem gelbem Band (gewählt, empfohlen).** Bleibt in den Farben des Designsystems, Gelb ist der einzige Akzent und steht für die gefundene Stelle.
2. G2: dieselbe Zeichnung mit neutraler, warmgrauer Lupe. Hebt sich stärker vom Blau ab, wirkt eher wie Metall.
3. S4: Lupe aus hellem Glas mit feiner gelber Zeile. Verschwimmt bei 16 und 32 px mit dem Blatt.
4. S1: graue Lupe ganz auf dem Blatt. Klein gut lesbar, aber ohne Tiefe.

Darstellung im Dunkel- und Einfarbig-Modus von macOS:

1. **Ein Icon für alle Modi, nur `icon.icns` (gewählt, empfohlen).**
2. Ebenen-Datei aus dem Icon Composer, im Build mit `actool` übersetzt.
3. Fertiges `Assets.car` im Repo.
4. Umschalter in den Einstellungen der App.

## Entscheidung

Motiv G1, ein Icon für alle Modi (Inhaber, 2026-12-27).

## Folgen

- Quellen sind zwei Zeichnungen: `app/icons/source/icon.svg` und die vereinfachte `icon-small.svg` für Größen bis 32 px. `app/icons/source/render.mjs` erzeugt daraus alle Dateien in `app/icons/`; `tauri icon` kann nur ein einziges Bild skalieren.
- `icon.icns` enthält keine Einträge für 16 und 32 px bei einfacher Auflösung. `iconutil` legt sie mit falschen Randfarben ab, und macOS 27 setzt das Icon dann in einen grauen Rahmen (nachgestellt unter macOS 27.2.1). macOS verkleinert dort selbst aus der großen Zeichnung.
- `icon.ico` füllt die Fläche ohne den Rand des macOS-Rasters.
- Das Glas ist gezeichnet und reagiert nicht auf Dunkel- oder Einfarbig-Modus. Wird das nach dem Release gewünscht, ist es ein neues ADR.
- Der Hash von `icon.icns` in der Dateiliste von `app/BERICHT.md` ändert sich mit dem nächsten DMG.
