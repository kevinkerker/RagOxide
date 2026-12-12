# 0240: WebView2 kommt als feste Laufzeit mit eigener Fassung und Richtlinien

- **Datum:** 2026-12-05
- **Status:** angenommen, ergänzt [0099](0099-externe-verbindungen-der-webview-laufzeit.md); die Folge für die Installergröße regelt [0253](0253-installergroesse-ohne-webview2-laufzeit.md)

## Kontext

Windows 11 bringt die WebView2-Laufzeit mit (ADR 0056). Sie verbindet sich selbst nach außen (Komponenten-Updater, Konfigurationsdienst, DNS über HTTPS, Proxy-Erkennung); ADR 0099 lässt das „vorerst“ zu und gibt das Abstellen der Paketierung als Aufgabe. Tauri bietet nach der Recherche vom 2026-12-05 `downloadBootstrapper` (Standard), `embedBootstrapper` (rund 1,8 MB), `offlineInstaller` (rund 127 MB) und `fixedRuntime` (rund 180 MB). Eigene Startargumente ersetzen die Standardargumente von wry, statt sie zu ergänzen.

## Betrachtete Optionen

1. **Eigene Empfehlung:** `downloadBootstrapper` mit Mindestversion und ein zeitlich begrenzter Versuch, die Verbindungen über Startargumente abzustellen.
2. **State of the Art für abgeschottete Umgebungen:** `fixedRuntime` mit eigener Fassung und Richtlinien; volle Kontrolle über Version und Verbindungen.
3. **Minimal invasiv:** `downloadBootstrapper`, keine Startargumente, Verbindungen bleiben nach ADR 0099.
4. **Disruptiv:** `offlineInstaller` im Installer.

## Entscheidung

Option 2 (Inhaber, 2026-12-05): Die App nutzt eine feste Fassung der WebView2-Laufzeit (Fixed Version), die der Installer mitbringt, dazu Richtlinien und Startargumente, die ihre Verbindungen nach außen abstellen, soweit es geht.

## Folgen

- Die App hängt nicht mehr von der auf dem Rechner installierten Laufzeit ab und läuft auch dort, wo sie fehlt oder veraltet ist.
- Der Installer wächst um rund 180 MB; der Zielwert für die Größe wird nach ADR 0253 neu gefasst.
- Fassung, Quelle und SHA-256 der Laufzeit stehen an einer Stelle unter `app/`; der Bau prüft sie und bricht sonst ab.
- Sicherheitsupdates der Laufzeit liegen beim Projekt: Windows Update und der Edge-Updater pflegen die feste Fassung nicht. Erscheint eine Fassung mit Sicherheitskorrekturen, braucht es einen neuen Installer. Ohne Updater (ADR 0242) erreicht er die Nutzer nur, wenn sie oder ihre IT ihn installieren. Den Ablauf beschreibt das README von `app/`; vor dem Pilot (Phase 3) wird ein Rhythmus festgelegt.
- Richtlinien und Startargumente gelten nur für die eigene Programmdatei; maschinenweite Richtlinien, die andere Programme mit WebView2 oder Edge treffen, setzt der Installer nicht. Die Standardargumente von wry bleiben enthalten.
- Die Verbindungen werden ohne und mit Richtlinien gemessen; was bleibt, fällt weiter unter ADR 0099 und gehört ins Handbuch.
- Die Lizenzbedingungen der Laufzeit kommen in die Hinweisdatei und in die Lizenzprüfung vor einer Weitergabe.
