# 0319: DRY-Sampler-Freigabe reicht, Stack-Overflow-Stück wird nicht genannt

- **Datum:** 2026-12-23 (Entscheidung des Inhabers vom selben Tag)
- **Status:** angenommen

## Kontext

Die Prüfung B12 (`docs/pruefung/app.md`) hat zwei Lizenzfragen am eigenen llama-server (ADR 0315) offen gelassen:

1. Der DRY-Sampler in llama.cpp stammt aus koboldcpp (AGPL). Die MIT-Freigabe der Urheber steht als Kommentar in llama.cpp PR #9702; die App legt sie als `app/bundle/licenses/llama.cpp/dry-koboldcpp.LICENSE` bei.
2. `httplib::detail::base64_encode` in cpp-httplib ist ein Stück von Stack Overflow (CC BY-SA, Hinweis H43).

## Betrachtete Optionen

1. **Freigabe im PR-Kommentar reicht; Stack-Overflow-Stück nicht nennen (gewählt).**
2. Freigabe reicht; Stack-Overflow-Stück in den Hinweisen nennen.
3. DRY-Sampler aus dem eigenen Build entfernen.
4. Beide Stellen durch eigenen Code ersetzen.

## Entscheidung

Option 1 (Inhaber, 2026-12-23).

## Folgen

- Bündel und Hinweise bleiben wie in B12 gemergt.
- H43 ist erledigt; der Scan `app/bundle/scan-llama-notices.sh` darf den Treffer weiter als bekannt einordnen.
