# Einrichtung und Einstellungen (`ui/settings`, Paket L)

Stand 2026-12-05. Ersteinrichtung in drei Schritten und Einstellungen nach dem Entwurf „Stand und Liste“ (`docs/analyse/designstudie-bibliothek.md`, Variante 4, ADR 0048), umgesetzt gegen `docs/abnahme-ui-library.md`, Fassung 3 (L01 bis L57). Wo die Studie und spätere ADRs sich widersprechen, gelten die ADRs (Kopf des Abnahmedokuments). Die Bibliothek desselben Pakets steht in `ui/library/README.md`, der Bericht des Pakets in `ui/library/BERICHT.md`.

## Aufbau

| Datei                                             | Inhalt                                                                                                                                                                                                     |
| ------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `Setup.svelte`                                    | Einstieg Route `setup` (ohne Props): drei Kacheln „Rechner“, „Modelle“, „Erster Ordner“, der sichtbare Schritt ist `setup.step` der Hülle, unsichtbare Ansage (`role="status"`)                            |
| `ComputerStep.svelte`                             | Schritt 1: Arbeitsspeicher, Einstufung, „Weiter“ oder Warnkarte „Unter der Mindestanforderung“ mit „Trotzdem mit „Schnell“ einrichten“                                                                     |
| `ModelsStep.svelte`                               | Schritt 2: Modelle der Grundausstattung, Größe, Modellordner, freier Platz, Sperre oder Warnung bei zu wenig Platz, „… herunterladen“; danach Fortschritt, Zustand je Modell, Anhalten, Fortsetzen, Fehler |
| `FolderStep.svelte`                               | Schritt 3: „Ordner anmelden“, angemeldete Ordner mit Zustand, „Fertig, zur Bibliothek“                                                                                                                     |
| `DownloadError.svelte`                            | Fehlertext je Kategorie nach L22 mit Ausweg und „Details“                                                                                                                                                  |
| `OfflinePackage.svelte`                           | „Offline-Paket wählen …“ an einem Ort (Einrichtung oder „Erweitert“): Frage vor dem Nachladen, Fortschritt der Kopie, übernommene und gescheiterte Stufen                                                  |
| `Settings.svelte`                                 | Einstieg Route `settings` (ohne Props): „Darstellung“ mit Sprache und Farbschema, „Erweitert“ eingeklappt                                                                                                  |
| `Advanced.svelte`                                 | Inhalt von „Erweitert“: Rechner, Stufen des Antwortmodells, Modellordner, Offline-Paket, Integrität                                                                                                        |
| `Integrity.svelte`                                | „Integrität prüfen“ mit Fortschritt, „Abbrechen“ und Zusammenfassung                                                                                                                                       |
| `flow.svelte.ts`                                  | Zustand auf Modulebene, der Verlassen und Rückkehr übersteht: zuletzt gestarteter Weg je Stufe (Download oder Paket), Lauf des Offline-Pakets je Ort, eigene Integritätsprüfung                            |
| `format.ts`                                       | GB mit einer Nachkommastelle (Bytes durch 10⁹), Arbeitsspeicher in ganzen GB (durch 1024³), Prozent abgerundet                                                                                             |
| `subscribe.ts`                                    | Ereignisse für eine Komponente; die Rückgabe beendet alle Abonnements, auch solche, deren `listen` noch nicht geantwortet hat                                                                              |
| `Action.svelte`, `Details.svelte`, `Glyph.svelte` | Knopf (44 px, Hauptaktion gefüllt), technischer Text hinter „Details“ in `--font-mono`, Zustandszeichen (erledigt, aktuell, offen)                                                                         |
| `i18n/de.json`, `i18n/en.json`                    | alle Anzeigetexte, gleiche Schlüssel                                                                                                                                                                       |
| `testkit.ts`                                      | nur für Tests: frisches Mock-Backend, Hülle zurückgesetzt und mitlesend, Spione auf Befehle, Abwarten bis kein Download mehr läuft                                                                         |
| `*.test.ts`, `e2e/`                               | Komponententests und Browser-Tests (Zuordnung unten)                                                                                                                                                       |

## Befehle, Ereignisse und Zustände der Hülle

- **Befehle:** `get_settings`, `update_settings` (immer beide Felder), `get_scope`, `pick_folder` (`watch` für Schritt 3, `offline_package`), `add_folder`, `sync` (`full`, eigene `op`), `cancel` (nur für die eigene Prüfung), `reveal_model_folder`, `offline_package_levels` (nur in `flow.svelte.ts` vor dem Übernehmen eines Pakets, ADR 0181). Bereitstellen nur über die Hülle: `setup.provide(null)`, `setup.provideFromPackage(ordner[, { downloadMissing: true }])`, `setup.cancelProvide(level)`.
- **Ereignisse:** `scope_changed` und `settings_changed` (Schritt 3), `settings_changed` (Darstellung), `ingest_progress` (Fortschritt der eigenen Prüfung). Jedes Abonnement endet mit der Komponente (`subscribe.ts`).
- **Hülle:** `setup.state`, `.step`, `.reportStep`, `.level(level)` mit `progress`, `paused`, `error`, `downloading`, `ready`, `.levels`, `.downloadFiles` (Zustand „lädt“ je Modell), `.complete()`, `navigate`, `t`, `i18n`, `Icon`.

Schritte (Festlegung „Schritte der Einrichtung“): 1 bei „Rechner“, 2 bei „Modelle“, 3 sobald die Zustimmung gegeben ist (Download oder Paket läuft, ist angehalten, gescheitert) oder die Grundausstattung bereitliegt. Der sichtbare Schritt ist `setup.step`; nach Verlassen und Rückkehr bleibt er. Eine Kachel führt zu einem erreichbaren Schritt (zurück immer, 3 erst nach der Zustimmung).

## Zustände im Mock-Backend

| Zustand                                                        | Aufruf                                                                                                                |
| -------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------- |
| Schritt 1, Rechner erfüllt die Mindestanforderung              | `?mock-first-run`                                                                                                     |
| Unter der Mindestanforderung                                   | `?mock-scenario=weak-machine`                                                                                         |
| Schritt 2, Zustimmung                                          | `?mock-first-run`, „Weiter“                                                                                           |
| Zu wenig Platz, Größe teils unbekannt (nur Warnung)            | `?mock-scenario=download-disk-full`                                                                                   |
| Zu wenig Platz, alle Größen bekannt (gesperrt)                 | Stub von `setup_state` mit `unknown_sizes` 0 (`Setup.test.ts`, L20)                                                   |
| Download läuft, angehalten                                     | „… herunterladen“, `__ragoxideMock.modelFiles.hold()`, „Anhalten“                                                     |
| Fehler `network`, `checksum_mismatch`, `storage_full`, `model` | `?mock-scenario=download-network-error`, `download-checksum-error`, `download-disk-full`, `models-without-source`     |
| Andere Kategorie                                               | Stub von `provide_models` (`Setup.test.ts`, `Settings.test.ts` L29)                                                   |
| Beschädigte Datei im Offline-Paket                             | `__ragoxideMock.modelFiles.failChecksumOnce("gemma-4-e2b/gemma-4-E2B-it-Q4_K_M.gguf")`, dann „Offline-Paket wählen …“ |
| Paket ohne Grundausstattung (Frage)                            | `pick_folder` liefert `C:\Ablage` (Stub, der `start` setzt)                                                           |
| Paket ohne Gründlich                                           | `?mock-scenario=first-run,package-without-thorough`                                                                   |
| Modelle da, Einrichtung offen                                  | `?mock-scenario=offline-installed`                                                                                    |
| Einstellungen, Erweitert, Integrität                           | `#/settings`; `__ragoxideMock.disk.modifyInPlace("C:\\Ablage\\notizen.md")` vor „Integrität prüfen“                   |
| Englisch, dunkel                                               | `?mock-lang=en`, `?mock-color-scheme=dark`                                                                            |

## Zuordnung Kriterium zu Test (L40)

Komponententests in `ui/settings/*.test.ts`, Browser-Tests in `ui/settings/e2e/settings.spec.ts`; jeder Testname beginnt mit den Kriterien, die er belegt. Die Kriterien der Bibliothek stehen in `ui/library/README.md`, die der Hülle (L49 bis L57) in `ui/library/BERICHT.md`.

| Kriterium | Komponententest                                                                                                                                                                                  | Browser-Test                                                                            |
| --------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | --------------------------------------------------------------------------------------- |
| L01       | `library/boundaries.test.ts` „L01 the entry files …“ (prüft auch `Settings.svelte`, `Setup.svelte`)                                                                                              | –                                                                                       |
| L02       | `boundaries.test.ts` „L02 L50 …“, `pnpm lint`                                                                                                                                                    | –                                                                                       |
| L03       | `boundaries.test.ts` „L03 …“, `Settings.test.ts` „L03 subscriptions end …“                                                                                                                       | –                                                                                       |
| L04       | `Setup.test.ts` „L24 L04 …“, „L04 a closed dialog …“                                                                                                                                             | „L17 L19 L21 L24 …“                                                                     |
| L17       | `Setup.test.ts` „L17 …“                                                                                                                                                                          | „L17 L19 L21 L24 …“                                                                     |
| L18       | `Setup.test.ts` „L18 step 1 …“, „L18 below the minimum …“                                                                                                                                        | „L18 L19 L23 a weak machine …“                                                          |
| L19       | `Setup.test.ts` „L19 step 2 …“, „L19 below the minimum …“                                                                                                                                        | „L17 L19 L21 L24 …“                                                                     |
| L20       | `Setup.test.ts` „L20 with an unknown size …“, „L20 with all sizes known …“                                                                                                                       | „L22 the message for download-disk-full“                                                |
| L21       | `Setup.test.ts` „L21 …“                                                                                                                                                                          | „L17 L19 L21 L24 …“, „L21 L25 pause and resume …“                                       |
| L22       | `Setup.test.ts` alle „L22 …“                                                                                                                                                                     | „L22 the message for …“ (vier Szenarien), „L22 L23 a damaged file …“                    |
| L23       | `Setup.test.ts` alle „L23 …“, `Settings.test.ts` „L27 L23 …“                                                                                                                                     | „L23 the offline package …“, „L18 L19 L23 …“                                            |
| L24       | `Setup.test.ts` alle „L24 …“                                                                                                                                                                     | „L17 L19 L21 L24 …“                                                                     |
| L25       | `Setup.test.ts` „L25 …“                                                                                                                                                                          | „L21 L25 …“                                                                             |
| L26       | `Settings.test.ts` alle „L26 …“                                                                                                                                                                  | „L26 language and colour scheme …“                                                      |
| L27       | `Settings.test.ts` alle „L27 …“                                                                                                                                                                  | „L27 L28 …“                                                                             |
| L28       | `Settings.test.ts` „L28 …“ (alle drei)                                                                                                                                                           | „L27 L28 …“                                                                             |
| L29       | `Settings.test.ts` „L29 …“ (Download, alle Kategorien, de und en)                                                                                                                                | –                                                                                       |
| L30       | `Settings.test.ts` „L30 a refusal …“, „L30 a double click on „Integrität prüfen“ …“                                                                                                              | jeder Browser-Test (Wächter in `e2e/checks.ts`)                                         |
| L31       | `Settings.test.ts` „L31 …“                                                                                                                                                                       | –                                                                                       |
| L32       | `Settings.test.ts` „L32 …“, `boundaries.test.ts` „L32 …“                                                                                                                                         | –                                                                                       |
| L33       | –                                                                                                                                                                                                | jeder Browser-Test (Wächter: keine Anfrage an einen anderen Ursprung)                   |
| L34       | Fokus auf „Anderen Ordner wählen“ (`Setup.test.ts` „L23 without …“), Fokus auf die Überschrift nach „Weiter“                                                                                     | „L26 …“ (Pfeiltasten in den Optionsfeldern)                                             |
| L35       | `Setup.test.ts` „L35 …“, `Settings.test.ts` „L28 …“ (Ende der Prüfung, auch nach Abbruch und Fehler), „L23 the package with every level …“ und „L23 a higher level fails …“ (Ende der Übernahme) | –                                                                                       |
| L36, L38  | –                                                                                                                                                                                                | „L36 L38 every state of the setup and the settings …“ (3 Breiten × hell/dunkel × de/en) |
| L37, L54  | `boundaries.test.ts` „L37 L54 …“                                                                                                                                                                 | –                                                                                       |
| L39       | `boundaries.test.ts` „L39 …“, `Settings.test.ts` „L39 …“, `shell/i18n.test.ts`                                                                                                                   | Matrix in Englisch                                                                      |
| L47       | `boundaries.test.ts` „L47 …“                                                                                                                                                                     | –                                                                                       |
| L57 (e)   | `Setup.test.ts` „L23 L57 (e) …“                                                                                                                                                                  | –                                                                                       |

## Gegenproben (L42)

Je Regel eine Zeile, die sie bricht, und der Test, der dann rot wird; alle einmal ausgeführt (Ergebnis in `ui/library/BERICHT.md`).

| Regel                                                   | Bruch                                                                   | Roter Test                                    |
| ------------------------------------------------------- | ----------------------------------------------------------------------- | --------------------------------------------- |
| Kein Download vor der Zustimmung (L19)                  | `queueMicrotask(() => void download())` beim Einbinden von `ModelsStep` | `Setup.test.ts` „L19 step 2 …“                |
| Sperre bei zu wenig Platz (L20)                         | `blocked` immer `false`                                                 | „L20 with all sizes known …“                  |
| Keine Sperre bei unbekannter Größe (L20)                | `blocked = tooLittle`                                                   | „L20 with an unknown size …“                  |
| Fortschritt gleich `setup.level("fast").progress` (L21) | `aria-valuenow` um 1 erhöht                                             | „L21 the bar follows …“                       |
| Fortsetzen statt Neubeginn (L21)                        | Mock beginnt jede Datei bei Schritt 0                                   | „L21 the bar follows …“                       |
| `update_settings` mit beiden Feldern (L26)              | nur das geänderte Feld                                                  | `Settings.test.ts` „L26 a choice …“           |
| Weg auf Modulebene, kein erneutes Paket (L22)           | `wayOf` immer `download`                                                | „L22 the way is kept on module level …“       |
| Laufender Download endet vor dem Paket (L23)            | Schleife mit `cancelProvide` entfernt                                   | „L23 L57 (e) …“                               |
| Frage vor dem Nachladen (L23)                           | Frage übersprungen                                                      | „L23 without the base equipment …“            |
| Abonnements enden mit der Komponente (L03)              | Aufräumen in `subscribe.ts` entfernt                                    | `Settings.test.ts` „L03 …“                    |
| Doppelklick „Integrität prüfen“ einmal (L30)            | Sperre in `integrity.start` entfernt                                    | „L30 a double click on „Integrität prüfen“ …“ |
| Ende der Prüfung auch nach Abbruch angesagt (L35)       | Ansage nur bei Erfolg                                                   | „L28 while the check runs …“                  |
| Ende der Prüfung auch nach Fehler angesagt (L35)        | nur den Fehlerzweig der Ansage entfernt                                 | „L28 L35 a failed check …“                    |

## Abweichungen vom Entwurf

- Schritt 1 ist keine Auswahl der Stufe (ADR 0056, 0080), die Einrichtung lädt nur die Grundausstattung (ADR 0058), „Erweitert“ zeigt die Stufen nur an (ADR 0065, 0180), die Prüfung heißt „Integrität prüfen“ (ADR 0072), technische Texte stehen hinter „Details“ (ADR 0048).
- Die Kacheln sind Knöpfe: Sie führen zu einem erreichbaren Schritt; während des Downloads stehen „Modelle“ und „Erster Ordner“ beide auf „aktuell“, weil beide zugleich laufen.
- Ein kleines Modell mit Dateien ohne bekannte Größe zeigt „noch nicht bekannt“ statt „mindestens 0,0 GB“; eine bekannte Größe unter 0,05 GB „unter 0,1 GB“.
- Gefüllte Knöpfe haben einen Rand in `--color-accent-text`: Im dunklen Schema hat die Tinte (`#2F5FA8`) nur 2,81:1 zum Rahmen und 2,27:1 zur Warnkarte; mit dem Rand sind es über 3:1 (L36).
- Ein direkter Download verwirft eine offene Frage zum unvollständigen Offline-Paket.
- Fehler beim Übernehmen eines Offline-Pakets tragen die Überschrift „Übernahme unterbrochen“, Fehler eines Downloads „Download unterbrochen“.
- Die Einrichtung liest aus `setup.level("fast")` nur abgeleitete Grundwerte (Prozent, angehalten, Fehler, Modelle mit ankommenden Dateien), damit ein Teil der Seite sich nur ändert, wenn sich seine Anzeige ändert; `setup.level` ist bei jedem `model_progress` ein neues Objekt.

## Bekannte Grenzen

- Der Zustand „angehalten“ gilt nur in der laufenden Sitzung (`setup.level(l).paused`, ADR 0148); nach einem Neustart zeigt Schritt 2 wieder die Zustimmung mit der Restgröße, der Download setzt trotzdem beim Teil fort.
- Der Fortschritt einer laufenden Integritätsprüfung ist nach Verlassen und Rückkehr erst mit dem nächsten Ereignis wieder zu sehen; der Knopf bleibt gesperrt (Zustand auf Modulebene).
- Den Fortschritt der Kopie eines Offline-Pakets zeigt die Stufe, die gerade bereitgestellt wird (`setup.level(l).progress`), nicht die Summe aller Stufen des Pakets.
- `offline_package_levels` ruft L bei jeder Wahl eines Pakets einmal, auch wenn die Grundausstattung schon bereitliegt: L braucht die Liste, um laufende Downloads der enthaltenen Stufen vorher zu beenden (L23). Gefragt wird nur, wenn die Grundausstattung fehlt.
- Bildschirmleser, echte Windows-Skalierung und der native Ordnerdialog sind nicht geprüft (siehe Bericht).
