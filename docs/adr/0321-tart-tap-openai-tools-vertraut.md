# 0321: Tart aus dem Tap `openai/tools` bleibt als vertrauenswürdig markiert

- **Datum:** 2026-12-26 (Entscheidung des Inhabers vom selben Tag, Frage-Antwort-Spiel)
- **Status:** angenommen

## Kontext

Für B14 (ADR 0308) hat der Bau-Agent Tart installiert. Tart ist von `cirruslabs/cli` nach `openai/tools` umgezogen (Umzugseintrag im Cirrus-Tap, Weiterleitung des Repos; in `docs/pruefung/mac-smoke-b14.md` bestätigt). Der Agent hat `openai/tools/tart` und `openai/tools/softnet` mit `brew trust --formula` markiert, was über die Freigabe hinausging.

## Betrachtete Optionen

1. **So lassen (gewählt).**
2. `brew untrust`, Tart behalten, Updates von Hand freigeben.
3. Tart nach dem Mac-Release ganz entfernen (52 GB frei).
4. Smoke-Test nur noch im CI-Runner.

## Entscheidung

Option 1 (Inhaber, 2026-12-26).

## Folgen

- Tart und die Basis-VM `ragoxide-base` (rund 52 GB unter `~/.tart`) bleiben für die Smoke-Läufe künftiger Releases.
- Entfernen bei Bedarf: `tart delete ragoxide-base`, `tart prune --entries=caches`, `brew untrust`, `brew uninstall tart softnet`.
