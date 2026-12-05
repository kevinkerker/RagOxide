# 0251: Der Smoke-Test läuft in der Windows-Sandbox

- **Datum:** 2026-12-05
- **Status:** angenommen

## Kontext

Der Installer muss auf einem sauberen Rechner geprüft werden. Microsofts fertige Windows-11-VMs für Entwickler gibt es seit 2024 nicht mehr; eine eigene VM mit Windows-Installation, vTPM und Standardbenutzer kann ein Bau-Agent kaum ohne Aufsicht aufsetzen. Die Windows-Sandbox ist auf dem Entwicklungsrechner ohne Einrichtung nutzbar; ihr Benutzer ist nach eigener Kenntnis Administrator. Der Installer braucht nach ADR 0239 und 0252 ohnehin Admin-Rechte.

## Betrachtete Optionen

1. **Eigene Empfehlung:** Der Inhaber legt einmalig eine Hyper-V-VM aus dem Evaluierungs-ISO an, mit Standardbenutzer mit Umlaut im Namen und Prüfpunkt „sauber“.
2. **State of the Art:** wie Option 1, mit einem zweiten Prüfpunkt mit Smart App Control im Evaluierungsmodus.
3. **Minimal invasiv:** nur die Windows-Sandbox (sauber, Netz abschaltbar, keine Einrichtung).
4. **Disruptiv:** ein zweiter physischer Rechner, später zugleich das Referenzgerät.

## Entscheidung

Option 3 (Inhaber, 2026-12-05).

## Folgen

- Der Inhaber schaltet das Windows-Feature „Windows-Sandbox“ einmal ein. Ein Skript unter `app/` erzeugt die Konfiguration der Sandbox zur Laufzeit (ohne Pfade des Rechners im Repo), mit abgeschaltetem Netz, Installer und Offline-Paket schreibgeschützt eingebunden und einem Ordner für die Nachweise.
- Jeder Lauf beginnt leer; Aktualisieren, Zurückgehen und Deinstallieren werden innerhalb eines Laufs geprüft.
- Der Benutzer der Sandbox ist Administrator; das passt zum MSI.
- In der Sandbox NICHT TESTBAR sind Smart App Control, Benutzerpfade mit Umlaut und Leerzeichen, der Betrieb als Standardbenutzer samt Abfrage der Benutzerkontensteuerung, echtes Abmelden und Herunterfahren und andere Windows-Fassungen als die des Entwicklungsrechners. Diese Teile sperren Tor 2 nicht; sie werden in Phase 2 auf dem Referenzgerät (ADR 0017) oder vor dem Pilot geprüft. Pfade mit Umlaut im Datenordner prüft ein Test ohne Sandbox.
- Die Sandbox teilt die Hardware des Entwicklungsrechners; Speicher- und Zeitmessungen dort sind nicht bindend und nennen die Fremdlast.
