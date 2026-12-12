# 0275: `models.toml` bekommt die Formatversion 5, nur sie gilt

- **Datum:** 2026-12-12
- **Status:** angenommen

## Kontext

Mit Ä1 (`min_relevance`) und Ä3 (Sampling) bekommt `ModelEntry` neue Felder. ADR 0197 und ADR 0254 überlassen dem Antrag, ob dafür `schema_version` steigt. Datei und Programm werden zusammen ausgeliefert; einen zweiten Erzeuger der Datei gibt es nicht. Frage K13-2 in `docs/abnahme-kb-core.md`.

## Betrachtete Optionen

1. **Version 5, nur 5 gilt (gewählt, Empfehlung):** Eine Datei der Version 4 ergibt `Config` mit der Version in der Meldung (K60). Folge in D: eine Zeile im Testmanifest.
2. **State of the Art:** Version 5, Version 4 wird weiter gelesen (fehlende Felder `None`, Schwelle dann aus der `PipelineConfig`). Mehr Code und Tests.
3. **Minimal:** bei Version 4 bleiben; ein älteres Programm scheitert an `deny_unknown_fields` statt an der Version.

## Entscheidung

Option 1 (Inhaber, 2026-12-12).

## Folgen

- K60 gilt: `validate` nimmt nur `schema_version = 5` an, `models.toml` trägt 5, `kb-core/README.md` nennt die Version und die neuen Felder.
- Testmanifeste in D (und Varianten über `--models` in N, ADR 0233) brauchen Version 5 und `min_relevance` an Rerankern.
