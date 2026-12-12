# 0219: Zeichentabellen und Standardschriften von pdf.js werden mitgeliefert, Foxit-Lizenz und SIL OFL 1.1 gelten für diese Daten

- **Datum:** 2026-12-05
- **Status:** angenommen, ergänzt [0012](0012-privates-projekt-kommerziell-moeglich.md) und [0030](0030-schriften-systemschrift-und-literata.md)

## Kontext

pdf.js braucht für PDFs ohne eingebettete Schriften seine Standardschriften und für CID- und CJK-Schriften Zeichentabellen. Beides bringt `pdfjs-dist` als Daten mit: die Zeichentabellen unter BSD-3-Clause, die Standardschriften unter der Foxit-Lizenz und der SIL OFL 1.1. Foxit-Lizenz und OFL stehen nicht in der Liste `allow` von `deny.toml`. Diese Liste prüft `cargo deny` nur für Crates; für npm-Pakete nehmen die Kriterien der Oberfläche sie als Maßstab (KC70). Literata steht schon unter OFL 1.1 im Bundle (ADR 0030). Die Frage stand als M-1 c in `docs/abnahme-ui-viewer.md`.

## Betrachtete Optionen

1. **Empfehlung des Projektmanagers:** beides mitliefern, mit Lizenztexten im Bundle; der Inhaber nimmt die zwei Datenlizenzen an.
2. Nur Zeichentabellen; PDFs ohne eingebettete Schriften fallen auf Ersatzschriften zurück.
3. Keines von beiden; CJK- und manche CID-PDFs zeigen keinen lesbaren Text.

## Entscheidung

Option 1 (Inhaber, 2026-12-05). Der Inhaber nimmt die Foxit-Lizenz und die SIL OFL 1.1 für die Standardschriften aus `pdfjs-dist` an.

## Folgen

- Die Annahme gilt nur für diese Daten. Für Crates und npm-Pakete bleibt die Liste `allow` maßgeblich.
- `deny.toml` bleibt unverändert: Es prüft nur Crates. Ein Eintrag der beiden Lizenzen in `allow` würde Crates unter diesen Lizenzen zulassen und ist nicht gewollt.
- Zeichentabellen und Standardschriften kommen unverändert ins Bundle und werden über die `BinaryDataFactory` ohne `fetch` geliefert (ADR 0217). Ihre Lizenzdateien aus `pdfjs-dist` legt das Plugin nach ADR 0218 unverändert unter `assets/pdfjs/` ab, nach dem Muster von `assets/OFL.txt`.
- Der Projektmanager ergänzt in `ui/README.md` neben dem Abschnitt zu Literata einen Hinweis auf die mitgelieferten Daten, ihre Lizenzen, den Ort der Lizenzdateien und dieses ADR, mit dem Satz, dass `deny.toml` nur Crates prüft.
- Paket O nimmt die Daten mit ihren Lizenzen in die Hinweisdatei des Installers auf (`docs/abnahme-app.md`, F-O12, O33).
- Das Bundle wächst um die Daten; sie liegen in eigenen Dateien, die erst beim ersten PDF geladen werden. Die Größen stehen im Bericht von M (M44).
