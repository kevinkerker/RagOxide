# 0252: Die Installation darf Admin-Rechte brauchen

- **Datum:** 2026-12-05
- **Status:** angenommen

## Kontext

Die Pakettabelle des Plans nennt als Abnahme von Paket O „Installer läuft auf sauberem Rechner ohne Admin-Rechte“, die Ziele des Plans „Ein Installer, keine Zusatzinstallation, läuft ohne Internet“. Nach ADR 0239 ist der Installer ein MSI für die ganze Maschine; das braucht Admin-Rechte, ebenso das Installationsprogramm der Visual-C++-Laufzeit (ADR 0243).

## Betrachtete Optionen

1. **Eigene Empfehlung:** Admin-Rechte bei der Installation zulassen und die Abnahme neu fassen; die Visual-C++-Laufzeit kommt über ihr offizielles Installationsprogramm.
2. **Minimal invasiv:** neben dem MSI ein NSIS-Installer für den aktuellen Benutzer ohne Admin-Rechte mit app-lokaler Visual-C++-Laufzeit; zwei Installer zu bauen, zu prüfen und zu signieren.
3. **Disruptiv:** die Forderung behalten und auf das MSI verzichten; widerspricht ADR 0239.

## Entscheidung

Option 1 (Inhaber, 2026-12-05).

## Folgen

- Die Zeile der Pakettabelle „ohne Admin-Rechte“ gilt nicht mehr. Abnahme von Paket O: Der Installer installiert auf einem sauberen Rechner mit Admin-Rechten und ohne Internet, und die App läuft danach.
- Wer keine Admin-Rechte hat, kann nicht selbst installieren; in Firmen installiert die IT.
- Das Ziel „ein Installer, keine Zusatzinstallation“ gilt so, dass der Installer die Visual-C++-Laufzeit selbst mitbringt und installiert; sie bleibt als eigener Eintrag unter „Apps“ und nach der Deinstallation der App.
- Dass die App danach für einen Standardbenutzer läuft, ist in der Windows-Sandbox nicht prüfbar (ADR 0251) und wird auf dem Referenzgerät geprüft.
- Abweichung vom Plan, Pakettabelle Zeile O.
