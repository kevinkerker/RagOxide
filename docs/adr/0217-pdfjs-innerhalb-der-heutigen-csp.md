# 0217: Die Dokumentansicht zeigt PDFs mit pdf.js 6.5.438 innerhalb der heutigen Content Security Policy

- **Datum:** 2026-12-05
- **Status:** angenommen, ergänzt [0038](0038-dokumentansicht-ausschnitt-mit-lageplan.md) und [0015](0015-kein-externer-endpunkt.md)

## Kontext

Paket M zeigt die belegte Stelle im Original (ADR 0038). Die Content Security Policy der App (`app/tauri.conf.json`) erlaubt kein WebAssembly (`'wasm-unsafe-eval'` fehlt), kein `fetch` an den eigenen Ursprung (`connect-src ipc: http://ipc.localhost`) und Worker nur aus `'self'` und `blob:`. pdf.js 6 lädt in der Standardeinstellung Zeichentabellen und Schriften per `fetch` und dekodiert manche Bildformate über WebAssembly. Die Frage stand als M-1 a in `docs/abnahme-ui-viewer.md`.

## Betrachtete Optionen

1. **Empfehlung des Projektmanagers:** `pdfjs-dist` 6.5.438 (Apache-2.0) innerhalb der heutigen CSP: Worker aus dem eigenen Bundle, `useWorkerFetch: false`, `useWasm: false`, eine `BinaryDataFactory` ohne `fetch`, Ersatzdecoder ohne WebAssembly von einem festen Ort.
2. pdf.js in Standardeinstellung, die CSP wird um `'wasm-unsafe-eval'` und `connect-src 'self'` erweitert (Antrag an Paket O).
3. PDFium als WebAssembly; braucht ebenfalls `'wasm-unsafe-eval'`.
4. Seiten im Backend rendern (neuer Befehl, PDF-Bibliothek in Rust).

## Entscheidung

Option 1 (Inhaber, 2026-12-05).

## Folgen

- `pdfjs-dist` steht mit der festen Version 6.5.438 in `ui/package.json`. Die Einstellungen stehen als F-M22 in den Kriterien von Paket M: Worker aus dem eigenen Bundle, `useWorkerFetch: false`, `useWasm: false`, `BinaryDataFactory` ohne `fetch`, `enableXfa: false`, ohne Skripte und ohne Ebene für Anmerkungen.
- `app/tauri.conf.json` bleibt, wie sie ist. Paket O ändert die CSP für Paket M nicht, und das Zusammenführen von M hängt nicht an O.
- CCITT, JBIG2 und JPEG 2000 kommen über die Ersatzdecoder ohne WebAssembly; den festen Ort regelt ADR 0218. Sie sind langsamer als WebAssembly; das ist hingenommen, die Werte stehen im Bericht von M.
- Zeigt der Messschritt von M (F-M1), dass die Policy nicht reicht, hält M an. Eine Lockerung der CSP braucht ein neues ADR und einen Antrag an Paket O; vorsorglich wird nichts gelockert.
