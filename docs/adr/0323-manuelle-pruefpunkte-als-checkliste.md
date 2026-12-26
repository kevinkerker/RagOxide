# 0323: Prüfpunkte mit Person laufen als Checkliste beim Inhaber

- **Datum:** 2026-12-26 (Entscheidung des Inhabers vom selben Tag, Frage-Antwort-Spiel)
- **Status:** angenommen

## Kontext

Einige Kriterien des Mac-Release brauchen eine Person am Bildschirm: Gatekeeper-Dialog und „Dennoch öffnen“ (O31-mac, O38-mac, O46-mac), ⌘C/⌘V/⌘X/⌘A/⌘Z und ⌘Q/Dock (B13, O53-mac), Abmelden, Sichtung der Desktop-App (KC68-mac u. a.). In der Tart-VM (B14) und für die Prüfer sind sie NICHT TESTBAR.

## Betrachtete Optionen

1. **Checkliste mit etwa 15 Punkten und dem fertigen DMG; der Inhaber trägt PASS/FAIL ein, der Prüfer übernimmt es in den Bericht (gewählt).**
2. Kleine Beta-Runde mit 2–3 Personen.
3. Automatisiert per Bildschirmsteuerung (Freigabe in den Systemeinstellungen nötig).
4. Als NICHT TESTBAR stehen lassen.

## Entscheidung

Option 1 (Inhaber, 2026-12-26).

## Folgen

- Die Checkliste entsteht nach dem Merge von MCP und B14 aus dem dann aktuellen DMG; Ablage `docs/pruefung/mac-checkliste-inhaber.md`.
- Ergebnisse fließen in die Nachprüfung des App-Pakets (B18) und in die Abnahme nach O46-mac.
