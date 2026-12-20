# 0298: Tests laufen auch auf macOS; Testdaten bleiben in Windows-Form und werden abgebildet

- **Datum:** 2026-12-19 (Entscheidung des Inhabers vom selben Tag)
- **Status:** angenommen, ergänzt [0002](0002-zielhardware-und-betriebssysteme.md)

## Kontext

Entwickelt wird seit Dezember 2026 auch auf einem MacBook (Apple Silicon). Das Produkt bleibt nach ADR 0002 und 0056 in Phase 1 Windows-only, macOS folgt in Phase 3, die CI läuft nur auf Windows. Auf dem Mac baute der Workspace nicht (`kb-parse/tests/process.rs` mit Windows-API ohne `cfg`), und von rund 780 Rust-Tests scheiterten 225. Rund 200 davon an Testpfaden wie `C:\Ablage\…`, die auf macOS nicht absolut sind; diese Pfade stecken in den Fixtures von `kb-core` (`testdata/*.json`, `MockFiles::FIXTURE_FOLDER`), die auch die Oberfläche liest, und in den Tests fast aller Crates. Der Rest hing an Windows-Werkzeugen in Tests (`tasklist`, PowerShell/WMI, `certutil`, `.cmd`-Worker, `mklink`) oder prüfte Windows-Eigenheiten.

## Betrachtete Optionen

1. **Plattformneutrale Fixtures (gewählt):** Die Testdaten bleiben in Windows-Form. `kb_core::mock::fixtures::fixture_path` bildet einen solchen Pfad auf die laufende Plattform ab (unter Windows unverändert, sonst `C:\` → `/`, anderes Laufwerk `D:\` → `/Volumes/D`, `\` → `/`). Die Fixture-Funktionen wenden das beim Laden an und rechnen die Platzhalter-Hashes der umgeschriebenen Pfade mit um. Tests nutzen die Funktion für ihre Literale. Nur Tests, die eine Windows-Eigenheit prüfen, laufen ausschließlich unter Windows.
2. **Alles mit Windows-Bezug auf Windows beschränken:** schnell, aber auf dem Mac entfiele rund ein Drittel der Tests.

## Entscheidung

Option 1 (Inhaber, 2026-12-19). Die Freigabe umfasst die Änderungen an `kb-core` (Mock, Fixtures, Tests).

## Folgen

- `MockFiles::FIXTURE_FOLDER` ist unter macOS `/Ablage`. `MockFiles::is_volume_root` erkennt dort auch `/Volumes/<Name>`. Die rohen JSON-Konstanten (`DOCUMENTS_JSON` usw.) und die Oberfläche bleiben in Windows-Form.
- Ausschließlich unter Windows laufen: Job-Objekt und hartes Beenden (`kb-llm`), Prozesszeiten per PowerShell, Sperre per `share_mode` (`kb-hub`, `kb-parse`), Aufräumen alter Arbeitsordner (`kb-parse`), Schreibweisen mit `\` am Ende und `\\?\`, Junctions per `mklink` (`kb-parse-dump`), die Bereichsregeln in `kb-core/tests/settings.rs` und die beiden Scrollbar-Tests von KC78 (macOS hat Overlay-Scrollbars ohne Breite).
- Plattformneutral ersetzt: `tasklist` durch `ps`, PowerShell/WMI durch `sysctl` und `df`, `certutil` durch `shasum`, `.cmd`-Worker durch Shell-Skripte. Die Playwright-Tests nehmen außerhalb von Windows das Chromium von Playwright statt Edge.
- Eine Produktänderung: `kb-parse` lehnt einen Ordner als Quelle auch unter unix mit `Io` ab (unter Windows scheitert schon das Öffnen). Der Fake-Server von `kb-llm` sperrt seine Datei unter unix mit `try_lock`.
- Die CI bleibt auf Windows (ADR 0002). Ein Mac-Job in der CI ist nicht Teil dieser Entscheidung.
- Für Phase 3 notiert (`docs/todo.md`): kein Gegenstück zum Job-Objekt unter macOS, `open_exclusive` sperrt unter unix nicht und das Aufräumen in `kb-parse` fehlt dort. Das Menü „Erneut fragen“ ragte bei 960 px mit der Mac-Systemschrift links aus dem Fenster; seit 2026-12-20 legt `placeMenu` es als Overlay über das Fenster und hält es dort.
