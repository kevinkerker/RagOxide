# 0244: Paket O liefert ein Skript, das das Offline-Paket als Ordner baut

- **Datum:** 2026-12-05
- **Status:** angenommen, ergänzt [0003](0003-modelle-nachladen-und-offline-paket.md) und [0049](0049-offline-paket-installer-und-auswahl.md)

## Kontext

ADR 0003 nennt das Offline-Paket einen eigenen Liefergegenstand in Phase 3, die Abnahme von D weist „Offline-Paket bauen“ Paket O zu. Der Smoke-Test ohne Netz braucht ein Offline-Paket; vor dem Release `models-1` gilt die Grundausstattung darin nie als vollständig (ADR 0184).

## Betrachtete Optionen

1. **Eigene Empfehlung:** ein Skript (und ein Job auf Anstoß von Hand) baut aus `models.toml` und einem geprüften Modellordner das Offline-Paket als Ordner; der zweite Installer nach ADR 0049 bleibt Phase 3.
2. **State of the Art:** Offline-Installer jetzt (rund 16 GB).
3. **Minimal invasiv:** nichts in O; der Prüfer legt einen Modellordner von Hand an.
4. **Disruptiv:** Grundausstattung im normalen Installer.

## Entscheidung

Option 1 (Inhaber, 2026-12-05).

## Folgen

- Der Ordner hat den Aufbau `<id>/<path>`, enthält alle Stufen samt Drafter für unterstützte Rechner, die Lizenztexte und eine Prüfsummenliste; `offline_package_levels` ergibt damit alle Stufen.
- Weitergegeben wird das Offline-Paket erst nach der Lizenzprüfung.
- Bis `models-1` meldet `offline_package_levels` die Grundausstattung nicht als vollständig; der Smoke-Test nutzt bis dahin einen vorbefüllten Modellordner.
- Der zweite Installer nach ADR 0049 bleibt eine Lieferung der Phase 3.
