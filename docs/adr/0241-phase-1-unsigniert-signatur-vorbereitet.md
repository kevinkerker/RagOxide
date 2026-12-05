# 0241: In Phase 1 bleibt der Installer unsigniert, die Signatur ist vorbereitet

- **Datum:** 2026-12-05
- **Status:** angenommen

## Kontext

Die Pakettabelle nennt für Paket O „Signatur“, Phase 3 „signierte Installer“. Unsignierte Programme lösen SmartScreen aus und können von Smart App Control blockiert werden; der Plan nennt Virenscanner gegen `llama-server` als Risiko. Neue OV- und EV-Zertifikate brauchen nach eigener Kenntnis einen Hardware-Token oder ein Cloud-HSM; Azure Artifact Signing steht Einzelpersonen in der EU nach der Recherche vom 2026-12-05 nicht offen.

## Betrachtete Optionen

1. **Eigene Empfehlung:** in Phase 1 unsigniert, mit vorbereitetem Weg über `signCommand`; das Zertifikat wird vor dem ersten Kundenkontakt gewählt.
2. **State of the Art:** Azure Artifact Signing.
3. **Minimal invasiv für den Pilot:** OV-Zertifikat einer Zertifizierungsstelle.
4. **Disruptiv:** selbst ausgestelltes Zertifikat, per Richtlinie beim Pilotkunden verteilt.

## Entscheidung

Option 1 (Inhaber, 2026-12-05).

## Folgen

- Der Bau hat einen Weg, alle eigenen und mitgelieferten `.exe` und `.dll` und den Installer zu signieren; ohne Zertifikat entsteht ein unsignierter Bau, und der Bericht sagt das. Kein Geheimnis im Repo.
- Das Verhalten von SmartScreen und Defender wird mit Netz geprüft und dokumentiert; Smart App Control ist in der Windows-Sandbox nicht prüfbar (ADR 0251) und wird vor dem Pilot geprüft.
- Die Wahl des Zertifikats (Option 2 oder 3) fällt vor dem Pilot in Phase 3; „Signatur“ aus der Pakettabelle ist damit eine Lieferung der Phase 3.
