# 0250: Paket O bekommt zwei enge Ausnahmen in `ui/`, das Release-Profil kommt über Umgebungsvariablen

- **Datum:** 2026-12-05
- **Status:** angenommen, ergänzt [0114](0114-enge-ausnahmen-vom-eigenen-verzeichnis.md)

## Kontext

Das Mock-Backend der Oberfläche soll nicht in das Bundle eines ausgelieferten Baus (`ui/README.md`, Entwurfsentscheidung 16, „Paket O oder Phase 2“); `ui/api/` gehört zur gesperrten Hülle. Ein veralteter Kommentar in `app/src/commands.rs` steht auch in der erzeugten `ui/api/bindings.ts`. Das Wurzel-`Cargo.toml` hat kein `[profile.release]`.

## Betrachtete Optionen

1. **Eigene Empfehlung:** zwei aufgezählte Ausnahmen nach dem Muster von ADR 0114: (b) `ui/api/index.ts` und `ui/vite.config.ts`, damit das Mock-Backend nur in Entwicklung und Tests ins Bundle kommt; (c) die erzeugte `ui/api/bindings.ts` bei geänderten Kommentaren. Das Release-Profil setzt der Bau des Installers über `CARGO_PROFILE_RELEASE_*`.
2. **State of the Art:** Der Projektmanager bereitet (b) und (c) vor dem Start vor, O bleibt streng in `app/`.
3. **Minimal invasiv:** nur (c); das Bundle in Phase 2.
4. **Disruptiv:** zusätzlich `[profile.release]` im Wurzel-`Cargo.toml`.

## Entscheidung

Option 1 (Inhaber, 2026-12-05).

## Folgen

- Jede Änderung an den Ausnahmen steht im Bericht und wird vom Prüfer kontrolliert; die Tests der Hülle bleiben unverändert.
- Das Wurzel-`Cargo.toml` bleibt unverändert; lokale Release-Bauten ohne die Variablen sind größer als der Installer.
- Beim Zusammenführen sind Konflikte mit L und M in `ui/` möglich.
