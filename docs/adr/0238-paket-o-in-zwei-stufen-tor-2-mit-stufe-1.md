# 0238: Paket O baut in zwei Stufen, Tor 2 gilt mit Stufe 1

- **Datum:** 2026-12-05
- **Status:** angenommen

## Kontext

Paket O soll `app/` von der Hülle über Mocks zur auslieferbaren App machen (`docs/abnahme-app.md`). `KnowledgeBase::new` verlangt Einlesen (H) und Antworten (I), die es auf `main` noch nicht gibt: H wartet auf `kb-core` Fassung 12, I baut selbst in Welle 3. Nach ADR 0110 kommen Branches erst nach ihrer Welle und dem OK des Inhabers nach `main`. Der Plan beschreibt O als Paketierung, Phase 1 testet „nur gegen Mocks“, und „kein Paket bindet in Phase 1 ein anderes Fach-Crate ein“; die Verdrahtung gehört nach dem Plan in Phase 2 Schritt 1.

## Betrachtete Optionen

1. **Eigene Empfehlung:** zwei Stufen. Stufe 1 in Welle 3 verdrahtet A bis G mit Platzhaltern für H und I, dazu Start, Fehler beim Start, Beenden, Installer, CI, Lizenzen und Smoke-Test bis zur Einrichtung; O wird damit geprüft, committet und für Tor 2 abgenommen. Stufe 2 ist Phase 2 Schritt 1 nach dem Zusammenführen der Welle 3 und von H.
2. **State of the Art für Integration:** ein Integrationsbranch aus O, H und I, sobald beide geprüft sind; Tor 2 für O erst danach.
3. **Minimal invasiv:** O verpackt nur das heutige Phase-0-Backend; die Verdrahtung ist ein eigener Schritt in Phase 2.
4. **Disruptiv:** ein gemeinsames Verdrahtungs-Crate für App, MCP-Server und Kommandozeile schon jetzt.

## Entscheidung

Option 1 (Inhaber, 2026-12-05).

## Folgen

- In Stufe 1 stehen an der Stelle von H und I Platzhalter in `app/`, keine Mocks; ein Bau mit Platzhaltern ist nie auslieferbar.
- Kriterien, die H und I brauchen, sind mit „[Stufe 2]“ markiert und für Tor 2 NICHT TESTBAR; sie werden in Phase 2 Schritt 1 in einem zweiten Prüfdurchgang gegen dieselbe Abnahme geprüft.
- Vor Stufe 2 entsteht kein auslieferbarer Installer.
- Die Verdrahtung bleibt frei von Tauri, damit sie in Phase 2 in das gemeinsame Crate nach ADR 0226 wandern kann.
- Abweichung vom Plan: Für O gelten „nur gegen Mocks“ und „kein Paket bindet ein anderes Fach-Crate ein“ nicht; O enthält Teile von Phase 2 Schritt 1, 3 und 4.
