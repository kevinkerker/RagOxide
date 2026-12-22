# 0301: Antwortmodell auf macOS mit Metal

- **Datum:** 2026-12-22 (Entscheidung des Inhabers vom selben Tag)
- **Status:** angenommen, ergänzt [0160](0160-antwortmodell-in-phase-1-nur-auf-der-cpu.md) für macOS

## Kontext

ADR 0160 lässt das Antwortmodell in Phase 1 nur auf der CPU laufen (`-ngl 0`), gemessen und begründet für Windows-Geräte ohne verlässliche GPU. Mit ADR 0300 kommt zuerst das Mac-Release. Auf Apple Silicon ist Metal der Normalfall von llama.cpp, Grafik und CPU teilen sich den Speicher.

## Betrachtete Optionen

1. **Metal-GPU (gewählt):** offizieller macOS-arm64-Build von `llama-server` mit Metal, alle Schichten auf die GPU.
2. Nur CPU wie unter Windows.
3. Ollama statt eigenem `llama-server`.

## Entscheidung

Option 1 (Inhaber, 2026-12-22).

## Folgen

- `models.toml` bekommt neben dem Windows-Archiv von `b12359` ein macOS-arm64-Archiv desselben Release mit Prüfsumme; Paket F wählt das Archiv nach Plattform.
- F-F2 bekommt eine macOS-Fassung: statt `-ngl 0` alle Schichten auf die GPU (`-ngl` mit der Schichtzahl bzw. dem Höchstwert), für den Drafter entsprechend; die übrigen Schalter bleiben. ADR 0160 gilt weiter für Windows.
- Speicherrechnungen der Stufen (ADR 0055, 0063) gelten auf dem Mac für den gemeinsamen Speicher; nachgemessen auf dem Referenzgerät aus ADR 0300.
