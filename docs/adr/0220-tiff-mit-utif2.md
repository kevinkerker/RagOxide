# 0220: Die Dokumentansicht dekodiert TIFF mit utif2

- **Datum:** 2026-12-05
- **Status:** angenommen, ergänzt [0097](0097-mehrseitige-tiff-im-fork.md)

## Kontext

Chromium und damit WebView2 zeigen TIFF nicht an. Der Parser liest jede Seite eines mehrseitigen TIFF (ADR 0097), und Scans liegen oft als CCITT-G4-komprimierte TIFF vor. Ohne Decoder im Webview bliebe die Fläche leer. Die Frage stand als M-2 in `docs/abnahme-ui-viewer.md`.

## Betrachtete Optionen

1. **Empfehlung des Projektmanagers:** `utif2` 4.1.0 (MIT, Abhängigkeit `pako` 1.x, MIT), klein, mehrseitig, liest CCITT G3/G4, LZW, PackBits, Deflate und altes JPEG; wird nicht mehr weiterentwickelt.
2. `tiff` (image-js) 7.1.3, gepflegt, aber ohne CCITT.
3. Umwandlung im Backend (neuer Befehl), Änderung an Schnittstelle und App.
4. TIFF nur als Lesefassung.

## Entscheidung

Option 1 (Inhaber, 2026-12-05).

## Folgen

- `utif2` steht mit der festen Version 4.1.0 in `ui/package.json`; `utif2` und `pako` stehen mit MIT in `allow`.
- Die fehlende Pflege ist hingenommen, weil das Paket nur Bytes dekodiert, ohne Netz und ohne Ausführung von Inhalten. Für npm-Pakete gibt es keine automatische Prüfung auf „unmaintained“ wie für Crates (ADR 0104); die Entscheidung nimmt sie bewusst hin.
- Im Messschritt von M dekodiert `utif2` `pages.tif`, `single.tif` und eine selbst erzeugte CCITT-G4-TIFF; `damaged.tif` scheitert mit einem behandelten Fehler. Gelingt das nicht, hält M an.
- Der Decoder wird erst beim ersten TIFF geladen. M bringt die RGBA-Pixel selbst auf eine Leinwand, mit den Grenzen für Leinwände (M14) und Pixel (ADR 0221).
- BigTIFF liest weder der Parser noch die Ansicht.
