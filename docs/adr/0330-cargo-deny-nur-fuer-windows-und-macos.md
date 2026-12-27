# 0330: cargo deny prüft nur die Zielplattformen Windows und macOS

- **Datum:** 2026-12-27 (Entscheidung des Inhabers vom selben Tag)
- **Status:** angenommen

## Kontext

Seit 2026-12-26 meldet `cargo deny check advisories` RUSTSEC-2026-0724 in `zbus` 5.19.0 (behoben ab 6.9.0). `zbus` kommt nur unter Linux über `tauri-plugin-opener` und `tauri-plugin-single-instance` in den Abhängigkeitsbaum; beide verlangen `zbus ^5.9`, ein Update ist nicht möglich. RagOxide wird nur für Windows und macOS gebaut und ausgeliefert, das Paket ist weder im DMG noch in der Windows-App. Weil `deny.toml` keine Zielplattformen festlegt, zählt Linux mit; der Deny-Job der CI ist rot, O03 in der B18-Nachprüfung FAIL (`docs/pruefung/mac-nachpruefung-app.md`, zweiter Durchgang).

## Betrachtete Optionen

1. **Zielplattformen in `deny.toml` auf `x86_64-pc-windows-msvc` und `aarch64-apple-darwin` beschränken (gewählt).**
2. Nur RUSTSEC-2026-0724 mit Begründung ignorieren.
3. Die beiden Plugins durch eigene Umsetzungen für macOS und Windows ersetzen.
4. Auf eine neue Fassung der Plugins warten, die CI bleibt so lange rot.

## Entscheidung

Option 1 (Inhaber, 2026-12-27).

## Folgen

- `deny.toml` bekommt unter `[graph]` die Liste `targets` mit den beiden Plattformen. Pakete, die nur unter anderen Plattformen in den Baum kommen, prüft `cargo deny` nicht mehr; kommt eine Plattform hinzu (z. B. Windows auf ARM oder Linux), wird sie dort ergänzt.
- O03 in `docs/abnahme-app.md` erlaubt diese eine Änderung an `deny.toml` mit Verweis auf dieses ADR; sonst bleibt „ohne Änderung an `deny.toml`“.
- Dieselbe Ausnahme gilt für alle Abnahmekriterien mit der Bedingung „ohne Änderung an `deny.toml`“ (u. a. J03 in `docs/abnahme-kb-mcp.md` und die gleichlautenden Kriterien von kb-cli-eval, kb-hub, kb-index, kb-ingest, kb-llm, kb-models, kb-parse, kb-rag; Hinweis H10 der B18-Nachprüfung). Zeilenverweise auf `deny.toml` in diesen Kriterien sind seit der Änderung um drei Zeilen verschoben (`allow` jetzt Z. 25–41).
