# 0226: Kommandozeile und Messung bekommen die Wissensbasis über eine Fabrik, in Phase 2 aus einem gemeinsamen Crate

- **Datum:** 2026-12-05
- **Status:** angenommen

## Kontext

`KnowledgeBase` nimmt fertige Komponenten (`kb-core/src/knowledge_base.rs:36-47`); wer die echten Crates zusammenbaut, sagt der Plan nur für die App. In Phase 1 darf Paket N kein Fach-Crate einbinden, und Mocks sind in ausgelieferten Bauten verboten (`kb-core/src/mock/mod.rs:11-12`). `kb-eval` braucht je `PipelineConfig` und Modelldatei eine neue Wissensbasis. Die Frage stand als N-1 in `docs/abnahme-kb-cli-eval.md`.

## Betrachtete Optionen

1. **Eigene Empfehlung:** Bibliotheken mit einer Fabrik von außen. In Phase 1 verdrahten die Programme die Mocks hinter dem Feature `mock`, das nicht Standard ist; in Phase 2 kommt die echte Verdrahtung aus einem kleinen gemeinsamen Crate, das App, MCP-Server, Kommandozeile und Messung nutzen (wie O-1 Option 4 in `docs/abnahme-app.md`).
2. **State of the Art:** Die Kommandozeile ist ein Unterbefehl der App in derselben Programmdatei. Die App ist im Release ein Programm ohne Konsole (`app/src/main.rs:4`), Tauri läge im Bau jedes Messlaufs, und `kb-cli` hinge an Paket O.
3. **Minimal invasiv:** in Phase 1 nur die Mocks, die Frage der Verdrahtung kommt in Phase 2 neu; vermutlich Umbau der Programme.
4. **Disruptiv:** `kb-cli` ist der Ort der Verdrahtung und bindet alle Fach-Crates ein; verstößt gegen die Regel der Phase 1 und wartet auf das Ende der Welle 3.

## Entscheidung

Option 1 (Inhaber, 2026-12-05).

## Folgen

- `kb-cli` und `kb-eval` sind je eine Bibliothek, die eine Fabrik annimmt (Datenordner, bei `kb-eval` dazu `PipelineConfig` und wahlweise Modelldatei), und ein Programm, das verdrahtet. In Phase 1 hängen die Bibliotheken nur von `kb-core` ab; die Programme verdrahten die Mocks hinter dem Feature `mock` mit `required-features = ["mock"]`.
- In Phase 2 entsteht ein gemeinsames Crate für die Verdrahtung, das App, MCP-Server, Kommandozeile und Messung nutzen; die Messung misst damit dieselbe Kette wie die App. Das Crate ist ein neues Verzeichnis im Workspace und braucht ein eigenes ADR und die Abstimmung mit Paket O (O-1, F-O2) und Paket J.
- Paket O hält seine Verdrahtung frei von Tauri, damit sie in das gemeinsame Crate wandern kann (`docs/abnahme-app.md`, F-O2; ADR 0238).
