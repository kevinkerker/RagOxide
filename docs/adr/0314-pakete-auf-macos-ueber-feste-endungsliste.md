# 0314: Pakete auf macOS über eine feste Liste von Endungen erkennen

- **Datum:** 2026-12-23
- **Status:** vorgeschlagen (Projektmanager in der Nachtsession, empfohlene Option; Bestätigung durch den Inhaber offen)

## Kontext

Nach [0313](0313-versteckt-auf-macos-punkt-oder-finder-kennzeichen.md) überspringt das Einlesen auf macOS Pakete (Ordner, die der Finder als eine Datei zeigt). Der Vertrag von `kb-core` Fassung 14 beschreibt das Verhalten, nicht die Erkennung. B8 (`kb-ingest`) braucht eine Regel.

## Betrachtete Optionen

1. **Feste Liste bekannter Endungen, ohne neues Crate (Empfehlung):** `.app`, `.bundle`, `.framework`, `.plugin`, `.kext`, `.photoslibrary`, `.musiclibrary`, `.tvlibrary`, `.fcpbundle`, `.logicx`, `.pages`, `.numbers`, `.key`, `.rtfd`, `.xcodeproj`, `.xcworkspace`; Vergleich ohne Groß- und Kleinschreibung.
2. Abfrage über Launch Services (`LSItemInfo`/`NSWorkspace`): genau wie der Finder, braucht aber ein Crate mit macOS-Bindung und `unsafe` darin.
3. Kennzeichen „Paket“ im Ordner (`Contents/Info.plist` vorhanden): einfach, erkennt aber Dokumentpakete wie `.pages` oder `.rtfd` nicht.

## Entscheidung

Option 1, vorbehaltlich der Bestätigung durch den Inhaber.

## Folgen

- B8 setzt die Liste in `kb-ingest` um, mit Test je Endung und Gegenprobe; die Liste steht im README.
- Pakete mit unbekannter Endung werden wie Ordner gelesen; eine Ergänzung der Liste ist eine kleine Änderung ohne neues ADR.
- Abweichung vom Wortlaut des Vertrags (`kb-core` Fassung 14, „was der Finder als eine Datei zeigt“): Ordner, die der Finder nur über das Bundle-Bit oder einen von einer App angemeldeten Typ als Paket zeigt, werden gelesen; ein gewöhnlicher Ordner mit passender Endung (etwa `Projekt.app`) wird übersprungen. Das README von `kb-ingest` nennt das.
