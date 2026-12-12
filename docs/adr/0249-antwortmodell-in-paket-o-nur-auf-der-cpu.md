# 0249: Paket O liefert `llama-server` nur für die CPU, über die GPU entscheidet Phase 2

- **Datum:** 2026-12-05
- **Status:** angenommen, ergänzt [0160](0160-antwortmodell-in-phase-1-nur-auf-der-cpu.md)

## Kontext

ADR 0160 verschiebt die GPU-Frage für das Antwortmodell „mit Paket O und der Messung auf dem Referenzgerät“. `models.toml` verankert den CPU-Build von `llama-server` (`b12359`).

## Betrachtete Optionen

1. **Eigene Empfehlung:** In O bleibt es beim CPU-Build und `-ngl 0`; die Entscheidung fällt in Phase 2 auf dem Referenzgerät.
2. **State of the Art:** zusätzlich der Vulkan-Build, Schichten automatisch auf eine gefundene GPU.
3. **Minimal invasiv:** dauerhaft nur CPU, der GPU-Satz in ADR 0056 entfällt.
4. **Disruptiv:** CPU- und Vulkan-Build ausliefern und beim ersten Start messen.

## Entscheidung

Option 1 (Inhaber, 2026-12-05).

## Folgen

- Kein Mehraufwand und kein Größenzuwachs in O; ein Rechner mit GPU nutzt sie vorerst nicht.
- Die GPU-Frage geht mit den Messungen auf dem Referenzgerät in Phase 2; bis dahin bleibt der Satz zur GPU in ADR 0056 nach ADR 0160 ausgesetzt.
