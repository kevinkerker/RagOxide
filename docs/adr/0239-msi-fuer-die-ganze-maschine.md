# 0239: Der Installer ist ein MSI für die ganze Maschine

- **Datum:** 2026-12-05
- **Status:** angenommen; die Folge für die Pakettabelle regelt [0252](0252-admin-rechte-bei-der-installation.md)

## Kontext

Die Pakettabelle des Plans verlangt für Paket O einen Installer, der „auf sauberem Rechner ohne Admin-Rechte“ läuft. Der Bundler von Tauri baut nach der Recherche vom 2026-12-05 einen NSIS-Installer, standardmäßig für den aktuellen Benutzer ohne Admin-Rechte, oder ein MSI über WiX v3. Zielgruppe sind auch Firmen, deren IT Programme zentral verteilt.

## Betrachtete Optionen

1. **Eigene Empfehlung:** NSIS für den aktuellen Benutzer, Programm unter `%LOCALAPPDATA%`, keine Abfrage der Benutzerkontensteuerung.
2. **State of the Art für Firmen:** MSI für die ganze Maschine, verteilbar über Gruppenrichtlinie oder Softwareverteilung; braucht Admin-Rechte.
3. **Minimal invasiv:** NSIS mit Wahl zwischen Benutzer und Maschine; braucht dann immer Admin-Rechte.
4. **Disruptiv:** MSIX.

## Entscheidung

Option 2 (Inhaber, 2026-12-05): ein MSI, das für die ganze Maschine installiert.

## Folgen

- Die Installation braucht Admin-Rechte; die Pakettabelle wird dafür nach ADR 0252 neu gefasst.
- Das Programm liegt unter `Program Files` und ist für Benutzer schreibgeschützt. Alle veränderlichen Daten bleiben je Benutzer unter `app_local_data_dir()`, auch wenn mehrere Benutzer die App nutzen.
- Der Bau erzeugt das MSI, keinen NSIS-Installer; wie die Visual-C++-Laufzeit dazukommt, regelt ADR 0243.
- Aktualisieren und Zurückgehen laufen über die Mechanik des MSI (feste Upgrade-Kennung, größere Aktualisierung); das Zurückgehen auf eine ältere Version muss erlaubt bleiben, damit ADR 0119 greifen kann.
- Die Deinstallation entfernt Programm, Startmenü und Eintrag unter „Apps“; die Daten der Benutzer bleiben liegen, das README nennt, wie man sie entfernt.
- Still installierbar (`msiexec /qn`) und über die Softwareverteilung einer IT verteilbar.
