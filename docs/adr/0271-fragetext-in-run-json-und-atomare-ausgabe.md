# 0271: Der Fragetext steht in `run.json`, und `kb-cli --output` schreibt atomar

- **Datum:** 2026-12-12
- **Status:** angenommen, ergänzt [0231](0231-laufergebnis-als-run-json-und-summary.md)

## Kontext

Der erste Prüfdurchgang von Paket N stellte zwei Fragen (`docs/pruefung/kb-cli-eval.md`, F1 und F3). F1: `run.json` führt eine Frage nur mit `id` und `content_sha256`, F-N10 und das README sagen aber, die Frage stehe darin, für eine Stichprobe der Zitate (ADR 0237). F3: F-N5 verlangt, dass Ergebnisse atomar geschrieben werden; `kb-cli --output` öffnete die Datei dagegen direkt und schon vor der Prüfung der Eingaben, sodass eine falsche Eingabe die alte Datei leerte. In der Nacht zum 2026-12-12 wurden beide Fragen nach der Empfehlung vorläufig entschieden und so gebaut; der zweite Durchgang hat das geprüft (PASS).

## Betrachtete Optionen

1. **Bestätigen (gewählt):** Der Fragetext steht in `run.json`; `kb-cli --output` schreibt atomar und erst nach der Prüfung der Eingaben.
2. **Nur ein Hash des Fragetexts:** `run.json` bleibt ohne Text, die Stichprobe liest den Katalog.
3. **F3 zurücknehmen:** atomar schreibt nur `kb-eval`.
4. **Später entscheiden.**

## Entscheidung

Option 1 (Inhaber, 2026-12-12).

## Folgen

- F-N10 nennt den Fragetext in `run.json` ausdrücklich. Er stammt aus dem Katalog im Repo und ist kein Chunk-Text; die Regel, dass Ergebnisse keine Chunk-Texte enthalten (N29), bleibt.
- F-N5 gilt auch für `kb-cli --output`: zuerst die Eingaben prüfen, dann in eine temporäre Datei im selben Ordner schreiben und umbenennen.
- Am Bau von N ändert sich nichts; der Stand des zweiten Durchgangs gilt.
