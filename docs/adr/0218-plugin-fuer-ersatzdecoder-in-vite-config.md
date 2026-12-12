# 0218: Paket M darf `ui/vite.config.ts` um ein Plugin für die Ersatzdecoder von pdf.js erweitern

- **Datum:** 2026-12-05
- **Status:** angenommen, ergänzt [0114](0114-enge-ausnahmen-vom-eigenen-verzeichnis.md); ergänzt durch [0272](0272-lizenztexte-gesammelt-in-der-hinweisdatei.md) (Lizenzen der Decoder in der Hinweisdatei, nicht unter `assets/pdfjs/`)

## Kontext

Mit `useWasm: false` (ADR 0217) lädt pdf.js die Ersatzdecoder für CCITT, JBIG2 und JPEG 2000 per dynamischem Import von einem festen, nicht gehashten Pfad. Ohne diesen Pfad rendern solche Bilder nicht, und gerade Scans sind oft so kodiert. Einen festen Pfad gibt es nur über `ui/public` (das es nicht gibt) oder über die Konfiguration von Vite; beide gehören zur gesperrten Hülle (`ui/README.md`, Regel 2). Die Frage stand als M-1 b in `docs/abnahme-ui-viewer.md`.

## Betrachtete Optionen

1. Enge Ausnahme für `ui/public/pdfjs/` mit kopierten Dateien aus `pdfjs-dist` im Repo.
2. **Empfehlung des Projektmanagers:** enge Ausnahme für `ui/vite.config.ts`: ein kleines Plugin nach dem Muster von `fontLicence` legt die Dateien beim Bau aus `node_modules/pdfjs-dist` an einen festen Pfad und liefert sie im Entwicklungsserver unter demselben Pfad aus.
3. Antrag an Paket O, das den festen Ort anlegt.
4. Kein fester Ort; Seiten mit solchen Bildern erscheinen als Lesefassung mit Hinweis.

## Entscheidung

Option 2 (Inhaber, 2026-12-05).

## Folgen

- Erlaubt ist in `ui/vite.config.ts` genau: eine neue Plugin-Funktion nach dem Muster von `fontLicence`, ihr Eintrag in der Liste `plugins` und die dafür nötigen Importe. Das Plugin legt beim Bau die Ersatzdecoder, die pdf.js mit `useWasm: false` nachlädt, unverändert aus `node_modules/pdfjs-dist` unter `assets/pdfjs/` ab und liefert dieselben Dateien im Entwicklungsserver unter `/assets/pdfjs/` aus. Am selben Ort legt es die Lizenzdateien der mitgelieferten Daten ab (ADR 0219), wie `fontLicence` die `OFL.txt`. Keine `.wasm`-Dateien, keine Kopien im Repo, kein `ui/public/`; alles Übrige in der Datei bleibt unverändert.
- Die Version der Ersatzdecoder folgt dem Lockfile; ein Versionswechsel von `pdfjs-dist` zieht sie ohne Handarbeit mit.
- Der Abschnitt „Verzeichnis“ und das Kriterium M69 der Kriterien von M nennen die Ausnahme. Der Bericht von M nennt jede geänderte Zeile mit Zweck, der Prüfer vergleicht sie Zeile für Zeile.
- Die Ausnahmen aus ADR 0114 (ergänzt durch ADR 0178) wachsen um diese eine.
- Paket O soll nach seinem Entwurf (`docs/abnahme-app.md`, O-13) dieselbe Datei für das Mock-Backend ändern. Beide Änderungen bleiben eigenständig; wer in Welle 3 als Zweiter zusammengeführt wird, löst den Konflikt.
- Laden die Ersatzdecoder trotzdem nicht, hält M im Messschritt an. Der Rückfall auf Option 4 braucht ein neues ADR.
