# kb-eval

Messung der Wissensbasis am Fragenkatalog (Paket N, Spezifikation `docs/abnahme-kb-cli-eval.md`, ADR 0226 bis 0237). `kb-eval` misst über die Fassade `kb_core::KnowledgeBase`, wie oft die Suche die Belegstelle findet (Trefferquote) und wie viele Zitate der Antworten auf einer Belegstelle liegen („Zitat auf Belegstelle“). Es schreibt je Lauf `run.json` und `summary.md` und vergleicht zwei Läufe. Werkzeug für Entwicklung und Phase 2, nicht im Installer (ADR 0229).

## Aufbau

- **Bibliothek** (`src/lib.rs`): `kb_eval::run(args, Environment, &dyn Factory) -> u8`. Sie verdrahtet nichts selbst; eine `Factory` baut zu Datenordner, `PipelineConfig`, wahlweise Modelldatei und Korpusordner eine `KnowledgeBase` und beschreibt die Verdrahtung (`Wiring`: Modelle, SHA-256 der Modelldatei, Hardware-Stufe, Reranker, Bezeichnung des Baus). Module: `catalog` (Katalog und Manifest lesen und prüfen), `matching` (Abgleich F-N8), `passes` (Such- und Antwortdurchgang), `metrics` (Quoten, Wilson, Zeiten), `report` (Ergebnisformat, Kennzahlen, `summary.md`), `compare`, `fsutil` (atomares Schreiben, Entfernen von Pfaden und Namen), `system` (Prozessor, Speicher, Last, Commit).
- **Programm** (`src/main.rs`, nur mit dem Feature `mock`): Phase 1 verdrahtet die Mocks aus `kb-core` nach dem Vorbild `app/src/mock.rs`. Die Dateien des Korpusordners werden in `MockFiles` eingetragen wie in `seeded_backend`; der `MockParser` kennt nur die sieben Testdokumente, Korpusdateien enden deshalb als `failed` mit `parse` (W1). Die Daten liegen im Speicher; weil der Speicher den Prozess nicht überlebt, setzt die Fabrik bei jedem Bau `ui_language` des Laufs (sonst stünde nach einem zweiten Programmlauf im selben Datenordner in `run.json` eine andere Sprache als im Speicher). Jeder Bericht sagt in seiner ersten Zeile, dass er über Mocks entstanden ist. Phase 2: die Fabrik aus dem gemeinsamen Crate der Verdrahtung (ADR 0226).

```powershell
cargo run -p kb-eval --features mock -- run --corpus corpus --data-dir D:\messung\daten --out D:\messung\lauf-1 --answers
```

## Befehle

### `kb-eval run`

| Option | Bedeutung |
|---|---|
| `--corpus <ordner>` | Korpusordner mit `questions.toml`, `manifest.toml`, `documents` (Standard `corpus`) |
| `--catalog`, `--manifest`, `--documents` | einzelne Teile abweichend angeben |
| `--data-dir <ordner>` | Datenordner der Messung (Pflicht; nie der Ordner der App) |
| `--out <ordner>` | Ziel für `run.json` und `summary.md` (Pflicht; außerhalb des Repos, nicht unter `target/`) |
| `--reingest` | einen Datenordner mit anderer Fassung leeren und neu einlesen |
| `--config <datei>` | `PipelineConfig` als TOML |
| `--models <datei>` | Modelldatei für die Verdrahtung (I-2) |
| `--plan <datei>` | mehrere Varianten nacheinander |
| `--modes hybrid,vector,full-text` | Suchmodi, je Modus ein Durchgang (Standard `hybrid`) |
| `--answers` | auch den Antwortdurchgang |
| `--level fast\|balanced\|thorough` | Stufe des Antwortdurchgangs (Standard `fast`) |
| `--repeat <n>` | Wiederholungen des Antwortdurchgangs, 1 bis 100 (Standard 1, Tor 3: 3) |
| `--ui-language de\|en` | `ui_language` im frischen Datenordner (Standard `de`) |
| `--load-window-ms <ms>` | Messfenster der Fremdlast vor dem Lauf, 200 bis 60000 (Standard 1000) |

### `kb-eval compare <lauf-a> <lauf-b>`

Nimmt je Lauf `run.json` oder den Ordner, der sie enthält. Ausgabe als Text auf stdout, Warnungen auf stderr.

## Ablauf (F-N7)

1. Katalog und Manifest lesen und prüfen (`schema_version = 1`, unbekannte Felder, Dokumente im Manifest, Anker passend zum Format, A1-Bereiche). Fehler nennen Datei, Frage und Feld, etwa ``questions.toml: question de-01, evidence 1: field `cells`: …``, und enden mit Exit-Code 2.
2. Jede Korpusdatei gegen die SHA-256 aus `manifest.toml` prüfen; eine fehlende oder abweichende Datei bricht mit Datei und Feld ab.
3. Prozessor, Threads, Speicher und Fremdlast erheben (Fenster aus `--load-window-ms`), Commit und geänderten Arbeitsbaum über `git` (ohne `git`: „unbekannt“).
4. Datenordner vorbereiten (siehe unten), im frischen Ordner einmal `ui_language` setzen, `add_folder(documents)` und `sync` (`Normal`). Endzustand und Dauer je Datei stehen im Ergebnis; Fragen, deren Belegdokument nicht `indexed` ist, sind gekennzeichnet (`evidence_not_indexed`).
5. Suchdurchgang je Modus, je Frage in der Reihenfolge des Katalogs.
6. Mit `--answers` Antwortdurchgang: je Frage ein `ask` ohne Chat in der gewählten Stufe, streng nacheinander, die nächste Frage erst nach `Done` der vorigen; mit `--repeat n` n-mal.
7. `run.json` und `summary.md` schreiben (atomar).

Eine Frage, die scheitert (Fehler vor dem Strom oder Ausgang `Failed`), bricht den Lauf nicht ab; sie steht mit Kategorie im Ergebnis, und der Lauf endet mit Exit-Code 3. Fortschritt steht auf stderr, je Datei beim Einlesen und je Frage mit verstrichener Zeit (`search hybrid: question 12 of 50 (de-12), 61.3 s`).

`kb-eval` ändert an den Einstellungen nur, was F-N6 erlaubt: die überwachten Ordner (`add_folder`) und einmal `ui_language` im frischen Datenordner. Es speichert keine Chats und ändert `answer_level` nicht. Einen Befehl `rate` oder einen Bewertungsbogen gibt es nicht (ADR 0227).

## Abgleich mit dem Katalog (F-N8)

Es gelten die Regeln aus dem Kopf von `corpus/questions.toml` („Matching rules for a measurement“), für Treffer der Suche und für Zitate gleich:

- **Dokument:** Ein Treffer gehört zu einem Katalogdokument, wenn seine Datei unter dem eingelesenen Ordner `documents` liegt und ihr Dateiname ohne Endung (verglichen wie `path_key`: NFC, ohne Groß- und Kleinschreibung) gleich der `id` aus `manifest.toml` ist. Treffer aus anderen Ordnern passen nie. Die `DocumentId` wird nicht verwendet.
- **Seite:** PDF und Bilder (jedes Dokument mit `Anchor::Page`): ein Anker des Treffers mit derselben Seite; ein Chunk über zwei Seiten passt zu beiden.
- **Folie:** PPTX: gleiche Folie; trägt die Belegstelle `in_notes = true`, muss der Anker des Treffers in den Notizen liegen.
- **Zellen:** XLSX: gleiches Blatt (NFC) und überlappender Bereich. `cells` in A1-Schreibweise (`B3`, `B3:D5`, `AA10`) wird in den 0-basierten, inklusiven `CellRange` umgerechnet (`B3:D5` ist `{2,1,4,3}`); „überlappt“ heißt, Zeilen- und Spaltenbereich schneiden sich, angrenzend reicht nicht.
- **Überschriften:** DOCX, HTML, Markdown: ein Absatzanker und jedes Element des erwarteten Überschriftenpfads in Reihenfolge in einem eigenen Element des Treffers enthalten, nach Normalisierung (NFC, U+00AD entfernt, `|` als Leerzeichen, Leerraum zusammengefasst, Groß- und Kleinschreibung gefaltet). Zusätzliche Elemente wie Dokumenttitel und Nummerierung sind erlaubt, vertauschte Reihenfolge nicht.
- Ein Anker einer anderen Variante passt nie.
- **9E wie Nr. 8 (ADR 0236):** Ein Treffer oder Zitat in `de-zenodo-10409864-mustervertrag-datennutzung-v3-tracked-changes` (9E) passt zu einer Belegstelle in `de-zenodo-10409864-mustervertrag-datennutzung-v3` (Nr. 8) nach denselben Ankerregeln. Die Zuordnung steht fest im Code (`matching::TRACKED_CHANGES_DOCUMENT`) und im Ergebnis (`tracked_changes_counts_as`); jeder Treffer und jedes Zitat, das nur über 9E passt, trägt `via_tracked_changes: true`. Kein anderes Dokument steht für Nr. 8.
- **Teile:** Eine Frage gilt unter den ersten k Treffern als gefunden, wenn jeder Teil (`part`) dort mindestens eine passende Belegstelle hat; Belegstellen desselben Teils (auch `parallel = true`) sind Alternativen. Der Rang ist das kleinste solche k, also der Rang des schlechtesten Teils.

## Kennzahlen (F-N9)

Prozentwerte stehen immer mit Zähler und Nenner, Zielwerte mit Schwelle als ganzer Zahl (`threshold = ⌈Ziel · n⌉`, ganzzahlig gerechnet) und 95-%-Intervall nach Wilson (z = 1,959964).

**Suchdurchgang** (je Modus; Tor 3 zählt Hybrid):

- Trefferquote@k für k = 1, 5, 8, 10 und `rerank_candidates`: gefundene beantwortbare Fragen / beantwortbare Fragen (44 im Katalog). Unbeantwortbare Fragen stehen nicht im Nenner. Kennzahl für Tor 3 ist @10, Ziel 90 % (mindestens 40 von 44).
- MRR@10: Mittel von 1/Rang über die beantwortbaren Fragen, 0 ohne Fund unter zehn.
- Dasselbe je Sprache, je Art und je Merkmal aus `features`; je Frage die Ränge je Teil.

**Welche Liste zählt (ADR 0235, N22):** je Frage `KnowledgeBase::search` im Modus ohne Filter mit dem Reranker wie in der App; für Tor 3 die ersten zehn nach dem Reranking. Ein Wert @k wird aus der Liste eines Aufrufs mit `limit` L > k nur genommen, wenn beide nach Vertrag dieselben Kandidaten gleich reihen, also nur mit Reranker und nur, wenn k und L höchstens `rerank_candidates` sind. Mit `rerank_candidates` 20 genügt ein Aufruf mit `limit` 20; mit 10 gibt es einen Aufruf mit 10 für k = 1, 5, 8 und 10 (ein Wert @20 entfällt, weil k = `rerank_candidates` dann 10 ist); ohne Reranker je k ein eigener Aufruf. Die Hauptliste im Ergebnis ist die des Aufrufs, der k = 10 enthält.

**Antwortdurchgang:**

- Belege in `Sources`: beantwortbare Fragen, bei denen jeder Teil eine passende Quelle in `Sources` hat / beantwortbare Fragen.
- Antworten mit Zitat: beantwortbare Fragen mit vollständiger Antwort und mindestens einem Zitat / beantwortbare Fragen.
- Zahl der Zitate (vollständige Antworten, alle Fragen).
- **Zitat auf Belegstelle** (Tor 3, ADR 0227, ADR 0237): Zähler sind die Zitate, deren Chunk nach F-N8 zu einer Belegstelle derselben Frage passt, gleich welcher Teil; Nenner sind alle Zitate vollständiger Antworten (`Complete`) auf alle Fragen, auch die unbeantwortbaren, deren Zitate nie passen. Zähleinheit ist ein Eintrag in `Answer::citations`: dieselbe Marke zweimal im Text ist ein Zitat. Zitate in Antworten mit `Cancelled` oder `Failed` zählen nicht. Ziel 95 %.
- Ausgänge (`complete`, `cancelled`, `failed` je Kategorie, Fehler vor dem Strom je Kategorie) und `no_sources`.
- Zeiten nach F-N11 (unten).

**Grenzen der Regel „Zitat auf Belegstelle“:** Sie prüft den Ort, nicht den Inhalt. Ein richtig verortetes Zitat für eine falsche Aussage zählt als auf der Belegstelle; ein Zitat auf eine gleichwertige Stelle, die der Katalog nicht führt (dieselbe Angabe auf einer anderen Seite), zählt nicht. Ob ein Zitat die Aussage belegt, prüft `kb-eval` nicht (ADR 0227, ADR 0237); `run.json` enthält dafür Frage, `Done.text` und die Zitate mit Nummer, Dokument-`id` und Anker für eine wahlweise Stichprobe. Wird die erste Quelle im Prompt gekürzt (I-3), zeigt das Zitat trotzdem auf den ganzen Chunk; wie viele Quellen im Prompt standen, ist über die Fassade nicht zu sehen (Änderungsantrag F-N14 (3) im Bericht).

**Unbeantwortbare Fragen (ADR 0234):** getrennt geführt. Richtig ist `no_sources` oder eine vollständige Antwort ohne Zitat; dazu der Anteil, bei dem eine Fehlstelle (`near_miss`) in `Sources` stand, und der Anteil, bei dem eine zitiert wurde. Ein Zielwert steht nicht dabei. Ihre Zitate zählen im Nenner von „Zitat auf Belegstelle“.

## Zeiten und Kaltstart (F-N11)

Monotone Uhr ab dem Aufruf von `search` bzw. `ask`: Dauer der Suche; bei Antworten Zeit bis `Sources`, bis zum ersten `Delta` und bis `Done`. Die erste Suche des Laufs (Laden von Embedder und Reranker) und die erste Antwort mit einem `Delta` (Laden des Antwortmodells; Antworten ohne `Delta`, etwa `no_sources`, laden es nicht) stehen als Kaltstart getrennt (`cold_ms`); Median, 90. Perzentil (nächster Rang) und Größtwert gelten für die übrigen. Bei mehreren Varianten hat jede Variante ihren eigenen Kaltstart, weil die Fabrik je Variante neu baut. Zielzeiten (ADR 0078: Quellen nach 10 s, ADR 0083: erstes Wort nach 60 s) gelten nur auf dem Referenzgerät in der Stufe Schnell und ab der Hardware-Stufe `Supported` (ADR 0017, ADR 0056); `kb-eval` bewertet sie nicht.

## Sprache (F-N6)

`--ui-language` setzt `ui_language` einmal im frischen Datenordner; davon hängt der feste Hinweis bei `no_sources` ab (Standard Deutsch wie die App, auch für die englischen Fragen). Die Messung erkennt `no_sources` am Feld, nicht am Text. Die Sprache gehört zur Fassung des Datenordners.

## Datenordner und Wiederverwendung (F-N12)

`--data-dir` ist Pflicht und nie der Ordner der App. `kb-eval` legt dort die Datei `kb-eval-data.json` ab (Fassung des Einlesens: SHA-256 je Korpusdatei, Modellbeschreibung, SHA-256 der Modelldatei, `chunk_max_tokens`, `ui_language`, und ob das Einlesen vollständig war).

- leerer oder fehlender Ordner: wird angelegt und frisch eingelesen;
- Ordner mit passender, vollständiger Fassung: wird wiederverwendet (`sync` gleicht nur ab, `mode: reused` bzw. `synced`);
- Ordner mit anderer Fassung: Abbruch mit Exit-Code 2 und Hinweis auf `--reingest`; mit `--reingest` wird er geleert und neu eingelesen;
- nicht leerer Ordner ohne `kb-eval-data.json`: Abbruch mit Exit-Code 2, er wird nie geleert.

Innerhalb eines `--plan`-Laufs leert `kb-eval` einen Ordner, den es in diesem Lauf selbst eingelesen hat, ohne `--reingest`, wenn eine Variante eine andere Fassung braucht.

## Laufdaten und Ergebnisformat (ADR 0231, F-N12)

`run.json` (`schema_version = 1`) enthält:

- `info`: Programmversion, Commit und geänderter Arbeitsbaum, SHA-256 von `questions.toml` und `manifest.toml`, Verdrahtung (`wiring`: `mock`, Modelle mit Rolle, `id` und Revision, SHA-256 der Modelldatei, Hardware-Stufe, Reranker, Bezeichnung des Baus), Variante, vollständige `PipelineConfig`, Stufe, `ui_language`, Modi, Wiederholungen, Beginn und Ende (UTC), System (Prozessor, Threads, Speicher, Fremdlast vor dem Lauf);
- `corpus`: Prüfung je Datei (über die `id`), Einlesen je Datei mit Endzustand, Chunks und Fehler, Dauer, Modus (`fresh`, `synced`, `reused`);
- `questions`: je Frage `id`, Fragetext (aus dem Katalog im Repo, kein Text aus Chunks), Sprache, Art, Merkmale, Teile, SHA-256 des Inhalts, `evidence_not_indexed`;
- `search`: je Modus die Aufrufe mit `limit` und k, je Frage die Treffer (Rang, Chunk-Kennung, Dokument-`id`, Anker, Überschriftenpfad, Scores, passende Teile, Fehlstelle, `via_tracked_changes`), Ränge je Teil, gefunden je k, Kennzahlen, Zeiten;
- `answers`: je Wiederholung und Frage Ereignisarten, `Sources`, `Done.text`, Zitate mit Nummer, Chunk-Kennung und Abgleich, Ausgang, Zeiten; Kennzahlen je Wiederholung und zusammengefasst;
- `complete`: `false` nach Abbruch (dann mit den bis dahin fertigen Fragen) oder wenn ein Teil nicht vollständig lief; `error` nennt dann Art und Meldung.

`summary.md` enthält nur Kennzahlen und Kennungen, keine Texte der Chunks und Antworten. In `run.json` stehen keine absoluten Pfade, Rechner- oder Benutzernamen: Korpus-, Daten- und Ausgabeordner werden durch Platzhalter ersetzt (`<corpus>`, `<data>`, …), dazu der Benutzer- und Rechnername (`<user>`, `<computer>`) und jeder übrige Laufwerkspfad (`<drive>\…`). Dokumente stehen nur mit ihrer `id`.

**Ablage und Sicherung:** `run.json` kann Text aus Korpusdokumenten enthalten (Lizenz und Personendaten, `corpus/README.md`) und bleibt außerhalb des Repos. Läufe mit echter Kette kosten Stunden: nicht unter `target/` ablegen (`cargo clean` löscht sie) und sichern. Ins Repo kommen höchstens `summary.md` ausgewählter Referenzläufe unter `kb-eval/results/`.

Beide Dateien werden atomar geschrieben (temporäre Datei im selben Ordner, dann Umbenennen): Nach einem Abbruch liegt die alte oder die neue Datei vollständig vor.

## Vergleich

`kb-eval compare a b` nennt:

- Unterschiede der Laufdaten (`PipelineConfig` feldweise, Modelle, Modelldatei, Stufe, Bezeichnung des Baus, Mock oder nicht), etwa `- pipeline_config.max_sources: 8 -> 3`;
- je Modus und Kennzahl beide Werte und die Differenz in Prozentpunkten, ohne Grenzwert;
- die Fragen, die neu gefunden bzw. nicht mehr gefunden werden (@10);
- die zusammengefassten Antwortkennzahlen und die Fragen, deren Zahl der Zitate auf Belegstellen sich geändert hat.

Bei verschiedenen SHA-256 des Katalogs warnt es und vergleicht nur Fragen mit gleicher `id` und gleichem Inhalt. Ein Ergebnis mit unbekannter `schema_version` lehnt es mit Meldung ab (Exit-Code 2).

## Wiederholbarkeit (ADR 0232)

Der Suchdurchgang läuft je Lauf einmal; zwei Durchgänge über dieselbe Wissensbasis mit derselben `PipelineConfig` ergeben gleiche Trefferlisten (geprüft über die Mocks; mit echter Kette Phase 2). Die App antwortet mit Zufall (I-1), deshalb läuft der Antwortdurchgang für Tor 3 mit `--repeat 3`. Je Kennzahl stehen Mittelwert, Kleinst- und Größtwert über die Wiederholungen; „Zitat auf Belegstelle“ steht über alle Zitate der n Wiederholungen mit einem Nenner (Zähler und Nenner summiert) und je Wiederholung. Antworttexte werden nie wortgleich verglichen, nur Kennzahlen, Zitate und Ausgänge.

## Varianten (ADR 0233)

- `--config <datei>`: `PipelineConfig` als TOML, fehlende Felder mit den Startwerten (`serde(default)`), unbekannte Felder sind ein Fehler; geprüft mit `validate`. Eine ungültige Datei und jedes `Error::Config` der Fabrik enden mit Exit-Code 2 und dem Text des Fehlers.
- `--models <datei>`: abweichende Modelldatei an die Fabrik (nach I-2 der Ort von `min_relevance` je Reranker); ihre SHA-256 steht in den Laufdaten.
- `--plan <datei>`: mehrere Varianten nacheinander, Ergebnis je Variante in `--out/<name>/`:

```toml
# Werte unter [variants.config] überschreiben --config, Pfade sind relativ zur Plandatei.
[[variants]]
name = "start"

[[variants]]
name = "quellen-3"
config = { max_sources = 3 }

[[variants]]
name = "chunks-256"
config = { chunk_max_tokens = 256 }
models = "models-reranker-b.toml"
```

Neu eingelesen wird nur, wenn sich `chunk_max_tokens`, die Modelle oder die Modelldatei ändern. Was nicht über `PipelineConfig` oder die Modelldatei geht (Fusionskonstante `RRF_K`, Prompt, Sampling; W3), braucht einen eigenen Bau; dessen Bezeichnung setzt die Variable `KB_EVAL_BUILD_LABEL` beim Bauen, sie steht im Ergebnis (`wiring.build_label`).

## Exit-Codes

| Code | Bedeutung |
|---|---|
| 0 | Lauf vollständig, alle Dateien eingelesen, keine Frage gescheitert |
| 1 | Fehler beim Bauen der Wissensbasis, beim Schreiben oder Lesen |
| 2 | falsche Bedienung, ungültiger Katalog, Manifest oder `--config`, abweichende Korpusdatei, Datenordner mit anderer Fassung ohne `--reingest`, `Error::Config` der Fabrik |
| 3 | Lauf beendet, aber eine Datei nicht eingelesen oder eine Frage gescheitert |
| 130 | abgebrochen (Strg+C); `run.json` mit `complete: false` |

Strg+C löst das Token aus; der Lauf schreibt ein als unvollständig markiertes Ergebnis. Das gilt auch im Messfenster der Fremdlast und bei der Prüfung der Korpusdateien, also vor dem Datenordner: Das Fenster wartet gegen das Token und endet sofort, das Ergebnis liegt dann im Ordner der ersten Variante, ohne Verdrahtung, Such- und Antwortdurchgang, mit `error.category = "cancelled"` (die Prüfung der Korpusdateien entfällt nach einem Abbruch im Fenster, `corpus.files` ist dann leer). Ein Abbruch beim Lesen von Konfiguration, Katalog und Manifest schreibt nichts: Es gibt dann keine geprüfte Fassung, die das Ergebnis beschreiben könnte, und das Lesen dauert nur Millisekunden. Ein zweites Strg+C beendet den Prozess sofort mit 130.

## Laufzeit (N34)

Gemessen mit echter Kette: noch nicht (Phase 2). Bis dahin eine **Schätzung** aus den ADRs für den Entwicklungsrechner mit 8 Threads (Spezifikation, „Bekannte Stolpersteine“):

| Teil | Schätzung |
|---|---|
| Einlesen der 19 Dokumente | nicht geschätzt |
| Suchdurchgang, 50 Fragen × 5 bis 7 s | rund 4 bis 6 Minuten |
| Antwortdurchgang Schnell, rund 35 bis 45 s je Frage | rund 30 bis 40 Minuten |
| Antwortdurchgang Ausgewogen | deutlich über eine Stunde |
| Antwortdurchgang Gründlich, rund 5 Minuten je Frage | rund 4 Stunden |

Läufe für Tor 3 mit `--repeat 3` brauchen das Dreifache des Antwortdurchgangs; auf dem Referenzgerät Faktor 1,5 bis 2,5. Über die Mocks dauert ein Lauf über den Katalog rund 2 s.

## Statistische Grenzen

- 44 beantwortbare Fragen: eine Frage sind 2,3 Prozentpunkte. 40 von 44 (90,9 %) hat das Intervall 78,8 % bis 96,4 %, 38 von 44 73,3 % bis 93,6 %.
- Rund 100 Zitate je Wiederholung: 95 von 100 hat das Intervall 88,8 % bis 97,8 %. „Mindestens 95 %“ ist mit diesem Umfang nur als Messwert zu erreichen, nicht statistisch zu belegen.
- Das Wilson-Intervall unterstellt unabhängige Fälle. Zitate einer Antwort und Wiederholungen derselben Frage sind es nicht; die wahren Intervalle sind breiter (genauer wäre ein Bootstrap über Fragen).
- Unterschiede von ein bis zwei Fragen zwischen zwei Einstellungen können Rauschen sein; zwei abweichende Paare in dieselbe Richtung sind im McNemar-Test nicht signifikant.
- Wer Stellgrößen an denselben 44 Fragen einstellt, an denen Tor 3 gemessen wird, überschätzt die Güte bei fremden Dokumenten.

## Was gemessen wird und was nicht

Gemessen: Trefferquote der Suche, Belege in den Quellen, Zitate auf Belegstellen, unbeantwortbare Fragen, Ausgänge, Zeiten bis Quellen, erstem Wort und Ende.

Nicht gemessen: ob ein Zitat die Aussage belegt; das Umformulieren von Folgefragen (der Katalog hat keine); Arbeitsspeicher im Leerlauf und Größe des Installers (Phase 2, Paket O); die Teile einzeln (Messprogramme der Pakete). Über die Fassade nicht sichtbar: wie viele Quellen im Prompt standen und ob die erste gekürzt wurde.

## Tests

`cargo test -p kb-eval --all-features`. Der Testkatalog unter `testdata/` (`questions.toml`, `manifest.toml`, Platzhalterdateien unter `documents/` mit den Namen der sieben Testdokumente) hat zehn Fragen mit jeder Ankervariante; die von Hand gerechneten Sollwerte stehen in `testdata/expected.md`. Die Tests laufen nur gegen die Mocks aus `kb-core` und eigene Testdoubles (ADR 0228). Die Variable `KB_EVAL_TIME_TOLERANCE_MS` (Standard 100) weitet die Toleranz des Zeittests unter Fremdlast.

## Abhängigkeiten

| Crate | Version | Zweck | Lizenz |
|---|---|---|---|
| `kb-core` | Workspace | Fassade, Vertrag; Mocks nur in Tests und im Programm (`mock`) | Workspace |
| `clap` | =4.6.10 | Kommandozeile, Exit-Code 2 bei Bedienfehlern | MIT OR Apache-2.0 |
| `futures` | Workspace (Lock) | Einmal-Kanäle aus Hilfs-Threads, Ströme | MIT OR Apache-2.0 |
| `serde`, `serde_json` | Workspace (Lock) | `run.json`, Datenordner-Datei, Serde-Formen von `kb-core` | MIT OR Apache-2.0 |
| `sha2` | Workspace (Lock) | SHA-256 je Katalogfrage | MIT OR Apache-2.0 |
| `toml` | Workspace (Lock) | Katalog, Manifest, `--config`, `--plan` | MIT OR Apache-2.0 |
| `unicode-normalization` | Workspace (Lock) | NFC für den Textvergleich | (MIT OR Apache-2.0) AND Unicode-3.0 |
| `sysinfo` | =0.40.4 | Prozessor, Speicher, Last vor dem Lauf | MIT |
| `tokio` | =1.54.1 | Laufzeit und Strg+C des Programms (die Bibliothek startet keine) | MIT |
| `tempfile` (Test) | =3.27.0 | temporäre Ordner, auch nach Panik entfernt | MIT OR Apache-2.0 |
