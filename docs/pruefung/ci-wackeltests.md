# Prüfbericht Wackelnde Tests in der CI auf macOS (Branch `flaky-ci-tests`)

## Erster Durchgang (2026-12-27)

- Bereich: uncommittete Änderungen auf `bf8c1fb`, 4 Dateien (104+/54−): `kb-models/tests/reranker.rs`, `kb-models/tests/embedder.rs`, `ui/library/e2e/library.spec.ts`, `docs/todo.md`.
- Maßstab (Auftrag): zwei wackelnde Tests stabilisieren, ohne ihre Aussage zu schwächen und ohne Produktcode zu ändern.
- Umgebung: MacBook Pro M6, macOS, Playwright 1.65.1 (WebKit und Chromium), `E2E_PORT=5293`.
- Arbeitsweise: Eingriffe für die Gegenproben im Worktree, danach aus Kopien zurückgespielt (Prüfsummen unten). Für den Stand nach dem Merge ein Auszug von `main` (`acd44bf`) außerhalb des Repos, danach gelöscht.
- **Gesamtergebnis: FAIL, nur wegen `docs/todo.md` (K5, F1).** Die Teständerungen selbst sind in Ordnung (K1 bis K4 PASS).

### Kriterien

| Nr. | Kriterium | Urteil |
|---|---|---|
| K1 | Ursache stimmt mit Produktcode und CI-Log überein | PASS mit Hinweis H1 |
| K2 | Alter Test mit Verzögerung wie in der CI rot, neuer nicht | PASS |
| K3 | Aussage der Tests unverändert | PASS |
| K4 | Wiederholungen unter Last, fmt, Clippy, Prettier, ESLint | PASS |
| K5 | Nur das Nötige geändert, `docs/todo.md` stimmt | FAIL (F1) |

### K1 Ursache

- **kb-models:** Lauf 52089649754 scheitert in `reranker.rs:356` mit `tiny-reranker: Ok([…])`, und die Liste enthält alle 50 Werte. Der Aufruf war also fertig, bevor der Test abbrach. Im Produktcode kann ein Abbruch vor dem Ende kein `Ok` ergeben (Prüfung vor jedem Lauf und nach der Schleife). Der Fehler liegt im Test.
- **`library.spec.ts:34`:** Beide Läufe (52101279196 und 51924228786, Versuch 1) scheitern in WebKit in Zeile 78 mit `waiting for … 'Wieder aufnehmen'`. Der Abschnitt „Ausgeschlossen“ war zugeklappt: `Section.svelte` blendet den Inhalt mit `hidden` aus, `toContainText` in Zeile 76 liest auch verborgenen Text und war deshalb grün, `getByRole` findet den Knopf nicht.
- Aufzeichnung der Lage je Bild (WebKit und Chromium gleich): Die Überschrift springt beim Einlesen um 24 px (785 ↔ 809). Im alten Ablauf fällt das nach „Rückgängig“ gestartete Einlesen in den Klick, im neuen ist es vorher beendet. Das Ausschließen des Unterordners zeigt keinen Balken, danach steht die Überschrift still.
- Dass genau dieser Sprung in der CI auftrat, zeigt das Log nicht direkt. Belegt ist es über die Nachstellung mit gleicher Zeile und gleicher Meldung (K2).

### K2 Gegenprobe mit Verzögerung

| Test | Eingriff | Alt | Neu |
|---|---|---|---|
| `reranker` `the_cancel_check…` | 300 ms Pause vor `hold_runs()` | rot, `tiny-reranker: Ok([0.7366044, 0.6929267, …])`, dieselben Werte wie in der CI | grün, Runden 1 bis 3 verworfen |
| `embedder` `the_cancel_check…`, `c16…` | ebenso | beide rot, `Ok([[…` | beide grün, Runden 1 bis 3 verworfen |
| `library.spec.ts:34` | Maustaste auf „Ausgeschlossen (1)“ 0 bis 300 ms gehalten (10 Stufen, je 3 ×, 2 Browser) | 33 von 60 rot (WebKit 20 bis 100 ms, Chromium 20 bis 120 ms), alle mit der Meldung aus der CI | 60 von 60 grün |

- Pause in jeder Runde: Die neuen Rust-Tests werden nach 20 Runden rot (`the call always ended before the cancel`). Ein Test ohne Aussage wird also nicht still grün.
- Stand nach dem Merge (`acd44bf`, ADR 0328, mit neuer Gesamtzeile): neuer Test 60 von 60 grün, alter Test bei 60 ms 3 von 3 rot.

### K3 Gegenproben mit Fehler im Produktcode

Rust je 20 Läufe, alter und neuer Test mit gleichem Ergebnis:

| Fehler | `reranker` `the_cancel_check…` | `embedder` `the_cancel_check…` | `embedder` `c16…` |
|---|---|---|---|
| Abbruchprüfung in der Schleife entfernt | 20/20 rot (`at most one run after the cancel`) | 20/20 rot (ebenso) | 0/20 (H2) |
| Abbruch liefert Teilergebnis, Gate ohne Token | 20/20 rot (`Ok([…3 Werte])`) | 20/20 rot | 0/20 (H2) |
| Abbruch liefert Teilergebnis, Lauf ohne Token | nicht angewandt | nicht angewandt | 20/20 rot (`Ok([[…`) |

| Fehler in der Oberfläche | Neuer Test (WebKit und Chromium) |
|---|---|
| „Wieder aufnehmen“ wirkungslos | rot, Zeile 86, „Ausgeschlossen (0)“ fehlt |
| „Rückgängig“ schließt nur die Zeile | rot, Zeile 63, `Messwerte.xlsx` fehlt |
| Abschnitt klappt nicht auf | rot, Zeile 82, `aria-expanded` |
| Abschnitt von Anfang an offen | rot, Zeile 82, `aria-expanded` |

Entfernte Zusicherungen, kein Verlust:
- C16 `at_cancel < before + 50`: gilt weiter, weil andere Runden verworfen werden.
- `runs_started() < 50` (zweimal): Aus `at_cancel < base + 50` und `runs_started() <= at_cancel + 1` folgt höchstens `base + 50`. Weggefallen ist nur der Fall, dass beim Abbruch 49 Läufe begonnen hatten und der 50. noch startet. Das ist erlaubt („höchstens ein Lauf nach dem Abbruch“) und wäre mit der alten Zusicherung ein weiterer Wackler gewesen.

Die Oberfläche verliert keine Zusicherung; vier Zeilen kommen dazu.

### K4 Wiederholungen und Werkzeuge

- Unter Last (18 Rechenschleifen, Lastmittel bis 41): `reranker` und `embedder` `the_cancel_check…` und `c16…` je 50/50 grün, keine Runde verworfen; beide Testprogramme ganz 5/5 grün.
- `library.spec.ts:34` unter Last (32 Rechenschleifen, Lastmittel bis 93): 15 × WebKit und 15 × Chromium grün, höchstens 3,1 s. Ganze Datei danach 34/34 grün.
- `cargo fmt --all --check`, `cargo clippy --locked -p kb-models --all-targets -- -D warnings`, Prettier und ESLint für `library.spec.ts`: sauber.

### K5 Umfang und `docs/todo.md`

- Kein Produktcode geändert, jede Zeile im Test gehört zum Auftrag. Der Eintrag zu den E2E-Tests stimmt, auch die offenen Punkte: `ERR_NETWORK_CHANGED` steht im Log von 51924228786, Versuch 2, in Chromium.
- **F1:** Zeile 40, Punkt (6) führt „gleiches Rennen wie C26 in `c16…` und `the_cancel_check_between_runs…`“ weiter als offen. Genau das behebt diese Änderung. Lauf 52089649754 und die Behebung in kb-models stehen nirgends in `docs/todo.md`. Reproduktion: `grep -n "(6) gleiches Rennen" docs/todo.md`. Behebung: Punkt (6) als erledigt kennzeichnen, mit Datum und Lauf.

### Hinweise

- **H1 (Wortlaut der Ursache).** `docs/todo.md` nennt nur das Ende des Einlesens. In den Aufzeichnungen des alten Ablaufs lag der Klick am Anfang (Balken erscheint, Überschrift rutscht 24 px nach unten). Der neue Test deckt beides ab. Die 24 px sind zwei Ordnerkarten zu je 12 px, nicht eine.
- **H2 (C16, schon vorher so).** `c16…` erkennt die ersten beiden Fehler nicht, weil dort ONNX Runtime bzw. das wartende Gate selbst abbricht. Dafür gibt es `the_cancel_check…`.
- **H3 (neuer Eintrag zur Bibliothek).** Auf `main` ist der Sprung mit der Gesamtzeile aus ADR 0328 größer: 66 px statt 24 px. Den Platz des Balkens in der Karte fest zu halten, reicht dort nicht. Den Eintrag beim Merge anpassen.
- **H4 (Merge).** `docs/todo.md` lässt sich mit `main` ohne Konflikt zusammenführen, `library.spec.ts` ist dort unverändert.

### Zurückgesetzt

`git diff` vor und nach den Eingriffen hat dieselbe Prüfsumme (SHA-256 `5ecb174c…2a8f`), ebenso alle sieben gesicherten Dateien aus `docs`, `kb-models` und `ui/library/e2e`. Neu ist nur dieser Bericht.

### Nicht geprüft

- Lauf in der CI auf macOS: Der Branch ist nicht gepusht. Seltene Wackler zeigen sich erst über mehrere Läufe.
- Voller Lauf aller E2E-Tests und aller Crates; geändert sind nur die genannten Tests.
- Tests mit echten Modellen (nicht betroffen).

## Zweiter Durchgang (2026-12-27)

- Bereich: nur F1, H1 und H3. Geändert seit dem ersten Durchgang: `docs/todo.md` und ein Kommentar in `library.spec.ts`. Abgleich mit `origin/main` (`81546b2`).
- **Gesamtergebnis: PASS**

| Punkt | Urteil | Beleg |
|---|---|---|
| F1 (K5) | behoben | Punkt (6) ist als erledigt gekennzeichnet, mit Datum, Lauf 52089649754 und Verweis auf diesen Bericht. Die Beschreibung (Runden wiederholen) stimmt mit dem Testcode überein. |
| H1 | behoben | `docs/todo.md` und der Kommentar im Test nennen Beginn und Ende des Einlesens; im Kommentar steht keine Pixelzahl mehr. |
| H3 | behoben | Der Eintrag nennt 66 px mit der Gesamtzeile aus ADR 0328 und 24 px vorher, wie gemessen. Der Vorschlag umfasst jetzt Balken und Gesamtzeile. `ui/` ist zwischen `acd44bf` (Messung) und `81546b2` unverändert. |

- `kb-models/tests/reranker.rs`, `kb-models/tests/embedder.rs` und der Produktcode von Embedder, Reranker und Gate haben dieselben Prüfsummen wie im ersten Durchgang. In `library.spec.ts` weichen nur die zwei Kommentarzeilen ab. K1 bis K4 gelten damit weiter.
- `library.spec.ts:34` je einmal in WebKit und Chromium grün; Prettier (in `ui/`) und ESLint sauber.
- **H5 (Merge, ersetzt H4 für `docs/todo.md`).** Mit der Korrektur entsteht beim Zusammenführen mit `origin/main` ein Konflikt in `docs/todo.md`: `main` hat die Zeile „Weitere zeitabhängige Tests“ geändert, dieser Branch die Zeile direkt darunter („Härtung zeitabhängiger Tests“). Auflösung: erste Zeile von `main`, zweite von diesem Branch.
- Nicht geprüft: wie im ersten Durchgang (Lauf in der CI, volle Läufe); die Rust-Tests liefen nicht erneut, weil die Dateien unverändert sind.
