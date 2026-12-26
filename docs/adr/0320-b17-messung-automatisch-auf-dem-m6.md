# 0320: B17 läuft automatisch auf dem M6, sobald der Rechner ruhig ist

- **Datum:** 2026-12-26 (Entscheidung des Inhabers vom selben Tag, Frage-Antwort-Spiel)
- **Status:** angenommen

## Kontext

B17 (`docs/mac-release-plan.md`, Abschnitt Messungen) braucht das Referenzgerät mit Metal (ADR 0300, 0301), die öffentlichen GGUF-Antwortmodelle (rund 18 GB) und einen ruhigen Rechner ohne Ollama und andere Agenten.

## Betrachtete Optionen

1. **Am selben Tag automatisch: Ollama beenden, Modelle mit den Prüfsummen aus `models.toml` laden, Messprogramme durch einen Agenten (gewählt).**
2. Nachtlauf auf völlig ruhigem Rechner.
3. Nur Embedder und Reranker sofort, llama-server später.
4. Messung in der Tart-VM (ohne Metal, für die Referenz unbrauchbar).

## Entscheidung

Option 1 (Inhaber, 2026-12-26).

## Folgen

- Die Messung beginnt erst, wenn keine Bau- oder Prüfläufe mehr lokal arbeiten; der Projektmanager beendet Ollama vorher und meldet es.
- Streuung durch Restlast wird im Messprotokoll mit Lastwerten (`uptime`, `memory_pressure`) festgehalten; auffällige Werte werden wiederholt.
