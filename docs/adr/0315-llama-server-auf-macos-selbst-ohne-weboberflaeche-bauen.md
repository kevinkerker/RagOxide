# 0315: llama-server auf macOS selbst bauen, ohne Weboberfläche

- **Datum:** 2026-12-23 (Entscheidung des Inhabers vom selben Tag)
- **Status:** angenommen, ändert die Herkunft des Mac-Archivs aus [0304](0304-mac-archiv-als-zweite-laufzeit-in-models-toml.md)

## Kontext

Das offizielle macOS-Archiv von llama.cpp `b12359` (ADR 0304) bettet in `libllama-server-impl.dylib` die komplette Weboberfläche ein (rund 415 npm-Pakete, teils in andere Pakete eingebaut und ohne Eintrag im Lockfile). Drei Prüfdurchgänge von B12 sind an der Vollständigkeit der Lizenzhinweise gescheitert (`docs/pruefung/app.md`). Die App startet den Server ohnehin mit `--no-webui`.

## Betrachtete Optionen

1. **llama-server selbst aus dem Tag `b12359` bauen, mit Metal und ohne Weboberfläche (gewählt).**
2. Lizenzliste weiter vervollständigen (Source-Maps, Service-Worker); bleibt eine Untergrenze.
3. Weboberfläche nachträglich aus der fertigen Bibliothek entfernen; fragil.

## Entscheidung

Option 1 (Inhaber, 2026-12-23).

## Folgen

- Ein Bauskript im Repo baut llama-server aus dem festen Tag und Commit von llama.cpp mit festen CMake-Schaltern (Metal an, Weboberfläche aus, nur die nötigen Ziele); der Bau des DMG und die Tests nutzen es. `models.toml` beschreibt für macOS Quelle, Commit und Schalter statt des offiziellen Archivs; wie die Prüfsummen der gebauten Dateien festgehalten werden, legt der Bau fest und begründet es.
- F-O7-mac, F-F12-mac und die Lizenzhinweise (nur noch die C/C++-Teile von llama.cpp) werden angepasst; die gesammelte Lizenzliste der Weboberfläche entfällt.
- Windows behält vorerst das offizielle Archiv (ADR 0300, Phase Windows).
