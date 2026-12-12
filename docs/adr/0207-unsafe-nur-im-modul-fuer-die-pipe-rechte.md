# 0207: `unsafe` nur in einem Modul von `kb-mcp`, für Rechte und Besitzer der Pipe

- **Datum:** 2026-12-05
- **Status:** angenommen

## Kontext

Der Kanal nach ADR 0206 ist eine Windows Named Pipe. Ohne eigene Sicherheitsbeschreibung erhält sie nach eigener Kenntnis Standardrechte, darunter Lesezugriff für „Jeder“ und anonym. Pipe-Namen liegen in einem gemeinsamen Namensraum: Ein anderer lokaler Benutzer kann den Namen vor dem Start der App belegen und dann Fragen des Programms `ragoxide-mcp` mitlesen oder Antworten fälschen. Eigene Rechte zu setzen und den Besitzer des Servers zu prüfen braucht Aufrufe der Windows-API, deren Übergabe nach eigener Kenntnis `unsafe` ist, auch in `tokio`. Der Workspace setzt in `[workspace.lints.rust]` des Wurzel-`Cargo.toml` `unsafe_code = "deny"` (seit Tor 1, ohne eigenes ADR); `deny` lässt anders als `forbid` ein `#[allow]` zu (`docs/abnahme-kb-mcp.md`, J-1, Teilfrage Sicherheit des Kanals).

## Betrachtete Optionen

1. **Eigene Empfehlung (a):** Ein eng begrenztes `#[allow(unsafe_code)]` in genau einem Modul von `kb-mcp` mit zwei Aufgaben: die Pipe mit einer ACL nur für den aktuellen Benutzer und System anlegen und im Programm prüfen, dass der Prozess hinter der Pipe dem eigenen Benutzer gehört; mit eigenen Tests und Prüfung Zeile für Zeile.
2. **Restrisiko annehmen (b):** Standardrechte, erste Instanz und Ablehnung entfernter Clients, dokumentiert. Kein `unsafe`; auf geteilten Rechnern (Terminalserver) bleibt die Lücke.
3. **Bibliothek (c):** eine Abhängigkeit, die Rechte und Besitzerprüfung ohne `unsafe` im eigenen Code anbietet, falls es eine mit passender Lizenz gibt (nicht recherchiert). Kein eigenes `unsafe`, aber eine weitere Abhängigkeit mit offener Pflege.

## Entscheidung

Option 1 (Inhaber, 2026-12-05), mit diesen Grenzen:

- **Genau ein Modul:** `kb-mcp/src/pipe_security.rs`, nur unter Windows übersetzt. Das `allow` steht als inneres Attribut `#![allow(unsafe_code)]` am Anfang dieses Moduls und sonst nirgends im Workspace, auch nicht in Tests, Beispielen oder im Programm.
- **Genau zwei Aufgaben:** (1) jede Instanz der Pipe mit einer geschützten Sicherheitsbeschreibung anlegen, deren DACL nur dem aktuellen Benutzer und System Zugriff gibt, ohne geerbte Einträge; (2) im Programm vor dem ersten gesendeten Byte prüfen, dass der Prozess hinter der Pipe dem aktuellen Benutzer gehört (Vergleich der SIDs), und sonst die Verbindung schließen.
- **Sichere Schnittstelle:** Das Modul gibt nur sichere Funktionen nach außen, keine `unsafe fn`. Jeder `unsafe`-Block trägt einen Kommentar `// SAFETY:` mit Vorbedingungen, Lebensdauer der Zeiger und Freigabe; im Modul gilt `#![deny(clippy::undocumented_unsafe_blocks)]`.
- **Tests und Prüfung:** eigene Tests für beide Aufgaben (ACL auslesen; Besitzerprüfung besteht gegen den eigenen Server und scheitert mit einer fremden erwarteten SID), Gegenproben und eine Prüfung des Moduls Zeile für Zeile durch den Prüfer (`docs/abnahme-kb-mcp.md`, J21, J48).

## Folgen

- Erste und einzige Ausnahme vom Workspace-Lint. Der Lint im Wurzel-`Cargo.toml` bleibt `deny`; jede weitere Stelle mit `unsafe`, auch in `kb-mcp`, braucht ein eigenes ADR.
- `kb-mcp` bekommt eine direkte Abhängigkeit für die Windows-API (fest eingebunden, Lizenz aus `allow` von `deny.toml`, nur für Windows).
- Die Lücke auf Rechnern mit mehreren Benutzern ist geschlossen. Die Probe mit einem zweiten Benutzerkonto bleibt ohne ein solches Konto offen und wird benannt.
- Mehr Prüfaufwand je Änderung am Modul.
- macOS (Phase 3, Unix-Domain-Socket mit Dateirechten): Ob dort `unsafe` nötig ist, entscheidet ein eigenes ADR.
