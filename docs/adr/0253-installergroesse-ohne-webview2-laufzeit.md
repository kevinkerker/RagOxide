# 0253: Die 150 MB für den Installer gelten ohne die WebView2-Laufzeit

- **Datum:** 2026-12-05
- **Status:** angenommen, ersetzt teilweise [0007](0007-zielwerte-tor-3.md) (Zeile „Größe des Installers ohne Modelle“) und die Folge zur Installergröße in [0003](0003-modelle-nachladen-und-offline-paket.md)

## Kontext

ADR 0007 setzt für Tor 3 „Größe des Installers ohne Modelle: höchstens 150 MB“, ADR 0003 hält das Ziel fest. Nach ADR 0240 bringt der Installer die feste WebView2-Laufzeit mit, nach der Recherche vom 2026-12-05 rund 180 MB; schon damit wäre die Grenze überschritten. Dazu kommen das Installationsprogramm der Visual-C++-Laufzeit (ADR 0243) und Programme mit LanceDB und ONNX Runtime (ADR 0129: 265 MB für ein kleines Programm mit LanceDB ohne Größenoptimierung).

## Betrachtete Optionen

1. **Eigene Empfehlung:** Die 150 MB gelten für den eigenen Anteil ohne die WebView2-Laufzeit; den Gesamtwert misst Paket O, danach wird er neu festgelegt.
2. **State of the Art:** jetzt einen neuen Gesamtwert setzen, ohne Messung.
3. **Minimal invasiv:** 150 MB für den ganzen Installer behalten; mit der festen Laufzeit nicht erreichbar.
4. **Disruptiv:** den Zielwert für die Größe streichen.

## Entscheidung

Option 1 (Inhaber, 2026-12-05).

## Folgen

- Die Zeile in ADR 0007 lautet nun: „Größe des Installers ohne Modelle und ohne die WebView2-Laufzeit: höchstens 150 MB“.
- Gemessen wird der eigene Anteil als Größe eines sonst gleich gebauten Installers ohne den Ordner der Laufzeit. Das Installationsprogramm der Visual-C++-Laufzeit zählt zum eigenen Anteil.
- Paket O misst den Gesamtwert und berichtet ihn. Der Inhaber setzt danach in einem eigenen ADR einen Gesamtwert; bis dahin ist er nur Messwert.
- Der eigene Anteil bleibt ein Zielwert für Tor 3 (ADR 0007); in Paket O ist die Größe ein Messkriterium.
