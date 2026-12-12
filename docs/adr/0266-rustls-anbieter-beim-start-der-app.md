# 0266: Die App setzt beim Start `aws-lc-rs` als Krypto-Anbieter von rustls

- **Datum:** 2026-12-12
- **Status:** angenommen

## Kontext

Im Workspace stehen zwei Krypto-Anbieter für rustls: `ring` über `reqwest` 0.12 aus `lance-namespace-reqwest-client` (`kb-index` über `lancedb`, verlangt fest `reqwest ^0.12`) und `aws-lc-rs` über `reqwest` 0.13 aus Paket D (`kb-hub`). F nutzt kein TLS. In einem Programm, das beide Teile enthält, ist `rustls` mit beiden Features aktiv. Code, der `ClientConfig::builder()` oder `ServerConfig::builder()` ohne ausdrücklichen Anbieter aufruft, bricht dann zur Laufzeit ab. Heute bricht nichts, weil beide `reqwest` und der Testserver von D den Anbieter ausdrücklich übergeben (Analyse vom 2026-12-12, `docs/todo.md`). Die App wird beide Teile enthalten.

## Betrachtete Optionen

1. **Standardanbieter beim Start (gewählt):** Die App ruft beim Start `rustls::crypto::aws_lc_rs::default_provider().install_default()` auf. Aufgabe für Paket O.
2. **Sperre im Lint (Vorschlag der Analyse):** `clippy.toml` mit `disallowed-methods` für `rustls::ClientConfig::builder` und `rustls::ServerConfig::builder`.
3. **D auf `ring`:** Nacharbeit an D mit neuem Prüfdurchgang; ein Anbieter im Workspace.
4. **Nichts tun.**

## Entscheidung

Option 1 (Inhaber, 2026-12-12).

## Folgen

- Paket O setzt den Anbieter einmal beim Start, bevor ein Teil der App TLS nutzt. Dafür bindet die App `rustls` mit dem Feature für `aws-lc-rs` in der Version aus `Cargo.lock` ein.
- Ein Test der App belegt, dass danach ein Aufbau ohne ausdrücklichen Anbieter gelingt.
- Andere Programme des Workspace bekommen den Aufruf erst, wenn sie TLS nutzen. Heute nutzt nur D TLS und übergibt den Anbieter selbst.
- Der Eintrag in `docs/todo.md` ist damit entschieden.
