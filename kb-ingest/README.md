# kb-ingest

Paket H: Einlesen im Hintergrund, Ordnerüberwachung und Erkennen von Änderungen. Das Crate stellt `FileIngestor` bereit, die Umsetzung von `kb_core::Ingestor` über das echte Dateisystem. Spezifikation: `docs/abnahme-kb-ingest.md` Fassung 5 mit den macOS-Fassungen (ADR 0300) und `docs/abnahme-kb-core.md` Fassung 12 (K49 bis K56) und Fassung 14 (K49-mac, K54-mac; ADR 0313, 0314).

## Zweck

`FileIngestor` hält die Bibliothek im Takt mit ihrem Umfang, also den überwachten Ordnern abzüglich der Ausschlüsse (`Settings::in_scope`). Er liest neue und geänderte Dateien über die fünf Bausteine ein und überspringt unveränderte. Verschwundene und ausgeschlossene Dateien entfernt er, Fortschritt und Fehler meldet er je Datei. Während `watch` läuft, überwacht er die Ordner. Eine defekte Datei, ein Abbruch oder ein abgeschnittener Lauf hinterlässt keinen halben Zustand. Das Crate schreibt, erzeugt, benennt und löscht keine Datei. Es liest keine Umgebungsvariable und keine Datei außerhalb des Umfangs.

## Konstruktor und Zeitwerte (F1)

```rust
let ingestor = FileIngestor::new(parser, chunker, embedder, index, store);
let kb = KnowledgeBase::new(/* … */, Arc::new(ingestor) as Arc<dyn Ingestor>, /* … */);
```

Die fünf Argumente sind `Arc<dyn Parser>`, `Arc<dyn Chunker>`, `Arc<dyn Embedder>`, `Arc<dyn Index>` und `Arc<dyn Store>`. Die Methoden brauchen eine Tokio-Laufzeit mit Zeitgeber, und Dateizugriffe laufen auf dem Blocking-Pool von Tokio.

| Wert | Standard | Methode zum Verkürzen |
|---|---|---|
| Ruhezeit je gemeldetem Pfad (F8) | `DEFAULT_QUIET_PERIOD` = 2 s | `with_quiet_period` |
| Prüfen der überwachten Ordner (F9) | `DEFAULT_FOLDER_CHECK_INTERVAL` = 60 s | `with_folder_check_interval` |
| Abgleich ohne Meldung (ADR 0177) | `DEFAULT_RESCAN_INTERVAL` = 60 min | `with_rescan_interval` |
| Dateien zugleich in Arbeit (ADR 0176) | `MAX_PARALLEL_FILES` = 2 | Konstante, nicht änderbar |

Nur mit dem Feature `test-support` gibt es sechs Testhilfen. Das Feature ist allein in den eigenen `dev-dependencies` eingeschaltet und gehört nie in einen ausgelieferten Bau:

- `with_document_ids` ersetzt das Schema der Kennungen, um eine Kollision nachzustellen (H14).
- `pause_reports` verwirft Meldungen des Dateisystems, wie eine Überwachung, die Änderungen verpasst (H41).
- `hashed_files` zählt die gehashten Dateien (H15).
- `hashes_started` zählt die begonnenen Hashvorgänge, damit ein Test erst abbricht, wenn das Hashen nachweislich läuft (H31, H33).
- `jobs_joined` zählt, wie oft sich ein Lauf an einen laufenden Auftrag eines anderen angehängt hat, damit ein Test zwei Läufe sicher am selben Auftrag zusammenbringt (H22, NB1).
- `on_sharing_violation` (freie Funktion, nur unter Windows) ruft einen Haken bei jedem gescheiterten Versuch, die Art eines bestimmten Analysepunkts zu lesen, vor dem nächsten Versuch. So gibt ein Test einen offen gehaltenen Analysepunkt bei einem festen Versuch frei statt nach einer Wartezeit (H45, B4).

## Ablauf eines Abgleichs

Ein `sync` prüft zuerst das Token: Ist es schon abgebrochen, endet der Aufruf mit `Err(Cancelled)` und ändert nichts (H30). Dann liest er die Einstellungen und geht die fünf Schritte des Vertrags in ihrer Reihenfolge durch (`src/pass.rs`).

1. **Ordner prüfen.** Die überwachten Ordner werden nach `path_key` zusammengefasst. Je Schlüssel wird die erste Schreibweise genommen, die sich auflisten lässt, sonst die erste. Jeder Ordner wird einmal mit kanonischem Pfad gemeldet: `FolderAvailable`, oder `FolderUnavailable` mit `NotFound` (fehlt), `InvalidInput` (ist eine Datei) bzw. `Io` (lässt sich nicht auflisten). Ein Eintrag, der kein absoluter Pfad ist (relativ oder leer), fällt still heraus.
2. **Veraltete Ausschlüsse streichen.** Ein Ausschluss wird gestrichen, wenn er in keinem überwachten Ordner liegt. Ebenso, wenn sein Pfad nachweislich fehlt: Der überwachte Ordner ließ sich auflisten, das Verzeichnis darüber lesen, und das Dateisystem meldet „nicht vorhanden“. Gestrichen wird über `Store::update_settings`, also atomar, und nur in der Liste `excluded`. Jeder gestrichene Ausschluss kommt als `ExclusionRemoved` mit kanonischem Pfad. Ein Ausschluss auf einen leeren Ordner, auf eine vorhandene Datei mit nicht unterstützter Endung oder auf eine vorhandene versteckte Datei bleibt (ADR 0085, K53 (9)).
3. **Entfernen.** Ein Datensatz wird entfernt, wenn sein Pfad außerhalb des Umfangs liegt, in jedem Zustand, auch wenn sein Ordner nicht lesbar ist. Er wird auch entfernt, wenn seine Datei im Durchlauf nicht vorkam und ihr Fehlen oder Übergehen zu sehen war: Der überwachte Ordner ist gelistet, und jedes Verzeichnis auf dem Weg ließ sich lesen bis zu dem, das den fehlenden oder übergangenen Eintrag enthalten müsste. Ein nicht lesbares Verzeichnis oder Ziel lässt den Datensatz stehen; das Übergehen geht ihm vor (K53).
4. **Verarbeiten.** Jede unterstützte Datei im Umfang, die nicht übergangen wird, wird verarbeitet (`src/process.rs`). Abkürzung: Ist der Datensatz `Indexed` und sind Größe und Änderungszeit gleich, ist die Datei `Unchanged`, ohne gelesen zu werden. In `Full` gilt die Abkürzung nur für eine Datei, deren Inhalt nur online liegt (ADR 0191). Sonst wird gehasht. Bei gleichem Hash und Datensatz `Indexed` ist die Datei `Unchanged`, und der Datensatz übernimmt Größe und Zeit, ohne dass ein Baustein gerufen wird. Bei anderem Hash folgen Parser, Chunker, Embedder und Index nach F3. Datensätze in `Queued` werden immer verarbeitet.
5. **Fehler je Datei.** Eine fehlgeschlagene Datei kommt nur wieder dran, wenn eine der vier Bedingungen gilt: Größe oder Zeit haben sich geändert, der Fehler war `Io`, der Lauf läuft mit `RetryFailed`, oder mit `Full`. Sonst nimmt sie am Lauf nicht teil: kein Ereignis, kein Ergebnis, kein Aufruf.

Ereignisse: `Queued` kommt für jede Datei, die einen Auftrag bekommt, vor ihrer Verarbeitung. Danach folgen die Stufen `Parsing`, `Chunking`, `Embedding` und `Indexing` und genau ein Endzustand. Entfernte Dateien und Dateien über die Abkürzung bekommen nur den Endzustand. `completed` zählt die Endzustände dieses Laufs, `total` die Dateien, die der Lauf berührt. Das Ergebnis enthält genau ein `FileResult` je berührter Datei.

Mengen (ADR 0328, `kb-core` Fassung 15): `Parsing` kommt zuerst ohne Menge, danach mit jeder Meldung des Parsers (`Parser::parse_with_progress`, Seiten) noch einmal, unverändert durchgereicht. Beim Einbetten ruft H den Embedder in Scheiben zu 16 Abschnitten auf (`EMBED_SLICE`; das Embedding von `kb-models` rechnet ohnehin einen Abschnitt nach dem anderen, das Ergebnis ist dasselbe) und meldet `Embedding` mit 0 von allen Abschnitten, nach einer Scheibe höchstens alle 250 ms (`EMBED_REPORT_INTERVAL`) und nach der letzten immer mit allen. Ein Dokument ohne Abschnitte meldet `Embedding` ohne Menge. `Chunking` und `Indexing` kommen ohne Menge. Jedes Ereignis einer Datei mit Auftrag und jedes über die Abkürzung trägt `size_bytes` aus der Auflistung des Laufs; entfernte Dokumente tragen `None`.

## Warteschlange und Parallelität (ADR 0176)

Alle Läufe eines Ingestors teilen eine Warteschlange (`src/queue.rs`). Ein Auftrag (eine Datei verarbeiten oder ein Dokument entfernen) ist ein geteiltes Future, das jeder wartende Lauf selbst antreibt; es gibt keine eigene Task. Braucht ein Lauf eine Datei, die gerade ein anderer verarbeitet, hängt er sich an den laufenden Auftrag an, wenn dessen Ergebnis auch für ihn gilt. Dann meldet er Stufen und Endzustand mit seinen eigenen Zählern. Sonst wartet er, bis der Auftrag endet, und startet danach den eigenen. Ein Auftrag mit `Full` gilt für jeden Lauf, einer ohne `Full` nicht für einen Lauf mit `Full`. Eine Datei wird damit nie zweimal zugleich verarbeitet, und ein Lauf zählt nur seine eigenen Dateien.

Höchstens `MAX_PARALLEL_FILES` = 2 Dateien sind zugleich zwischen Hashen und letztem Schreibvorgang, über alle Läufe eines Ingestors (eine Semaphore). Ein Lauf hält bis zu vier Aufträge offen, damit Abkürzungen und Warten nicht hinter einer langen Datei hängen. Rückrufe ruft jeder Lauf aus seiner eigenen Task auf, nacheinander und ohne dabei eine Sperre des Crates zu halten.

## Reihenfolge der Schreibvorgänge (F3)

- **Verarbeiten:** Datensatz `Queued` ohne Hash, dann Parser, Chunker, Embedder, `Index::delete_document`, `Index::add`, `Store::save_content`, zuletzt Datensatz `Indexed` mit Hash.
- **Entfernen:** Datensatz `Queued` ohne Hash, dann `Index::delete_document`, zuletzt `Store::delete_document` (Datensatz und Inhalt).
- **Fehlschlag:** Datensatz `Queued`, dann `Index::delete_document` und `Store::delete_document`, zuletzt Datensatz `Failed` ohne Hash, mit Größe und Zeit des Versuchs.
- **Aufräumen nach Abbruch oder nach einem Fehler von Speicher oder Index:** Datensatz `Queued` ohne Hash, dann `Index::delete_document` und `Store::delete_document`, zuletzt wieder Datensatz `Queued` ohne Hash.
- **Unverändert nach Hash:** nur ein `upsert_document` mit neuer Größe und Zeit.

Vor jedem Eingriff in Index oder gespeicherten Inhalt steht der Datensatz auf `Queued` ohne Hash. Scheitert dieser erste Schreibvorgang, bleiben Index und Inhalt unberührt. Ein Datensatz `Indexed` steht damit erst, wenn Chunks und Inhalt dieser Fassung geschrieben sind, und verliert sie nie, solange er `Indexed` ist (I1). Chunks oder Inhalt ohne Datensatz gibt es an keiner Stelle (I2). `upsert_document` legt nie eine zweite Kennung für einen Pfad an.

## Fehlerzuordnung (F2, F4, F5, F11)

Fehler dieser Datei sind `Failed` mit der Kategorie des Fehlers, und der Lauf geht weiter:

- Fehler von Parser (`Parse` u. a.), Chunker und Embedder. Der Text ist der des Bausteins.
- Ein Panic in einem davon (F11): `Parse`, `Chunk` oder `Model` mit „parser panicked while processing <Pfad>“. Den Inhalt des Panics übernimmt der Text nicht.
- Ein Embedder mit falscher Zahl von Vektoren ergibt `Model`.
- Ein- und Ausgabefehler beim Lesen: `Io` mit „cannot read <Pfad>: <Ursache>“.
- Eine Datei, die vor dem Lesen verschwindet (F5), ergibt `NotFound` mit „file vanished before it was read“.
- Eine Datei, die sich während des Lesens ändert (F4), wird bis zu zweimal erneut verarbeitet. Danach ist sie `Io` mit „file kept changing while it was read“.
- Eine Datei, deren Inhalt nur online liegt, ist `Io` mit „file content is only available online“.
- `Error::InvalidInput` aus `Index::add`, `Store::save_content` oder `Store::upsert_document` zählt als Fehler dieser Datei (ADR 0260).
  - **Datensatz abgelehnt:** Lehnt der Speicher einen Datensatz der Datei ab, bekommt sie Ereignis und Ergebnis `Failed { kind: InvalidInput }` mit dem Text des Speichers. Ob danach ein Datensatz bleibt, hängt vom vorhandenen Datensatz ab (`Work::rejected`):
    - **Kein Datensatz:** Es bleibt keiner.
    - **`Queued` dieses Auftrags:** H entfernt Chunks, dann Inhalt und Datensatz. Es bleibt keiner, wie bei einer vergebenen Kennung; I1 und I2 gelten an jeder Stelle.
    - **`Failed` aus einem früheren Lauf (ADR 0297):** H entfernt auch ihn. Er hat weder Chunks noch Inhalt, das ist also sicher nach F3. Es bleibt keiner.
    - **`Indexed` (ADR 0295, 0297):** Er bleibt mit Chunks und Inhalt stehen und suchbar, auch wenn sich nur die Zeit geändert hat. Ihn ohne den Zwischenschritt `Queued` zu entfernen, ließe bei einem Schnitt Chunks ohne Datensatz oder einen Datensatz `Indexed` ohne Chunks zurück (F3).
    - **Fremder Datensatz:** Ein Datensatz eines anderen Pfads unter derselben Kennung bleibt unberührt.
  - Die Datei nimmt am nächsten Lauf wieder teil.

Alle übrigen Fehler von `Store` und `Index`, auch `StorageFull`, beenden den Aufruf mit diesem Fehler. Die Datei in Arbeit steht danach im Zustand nach einem Abbruch, sofern der Speicher das noch zulässt. Die übrigen Aufträge des Laufs halten an: Die Dateien, die gerade einen Platz haben, kommen in den Zustand nach einem Abbruch; Dateien, die nur auf einen Platz warten, bleiben unverändert. Dafür stoppt der scheiternde Auftrag die übrigen Dateien seines Laufs, bevor er aufräumt und seinen Platz freigibt (`pass::Halt`, N5). Hängt ein zweiter Lauf am scheiternden Auftrag, bekommt er den Fehler mit dessen Ende; seine eigenen wartenden Dateien hält er erst dann an. **Rest (ADR 0257):** Dateien, die dieser zweite Lauf schon begonnen hatte, stehen danach im Zustand nach einem Abbruch (`Queued` ohne Hash), obwohl der Fehler nicht ihr eigener war. Das ist zulässig; I1 und I2 gelten weiter, und der nächste Lauf nimmt sie auf.

Die Texte, die das Crate selbst bildet, sind englisch, nennen Pfad und Ursache und enthalten keinen Dateiinhalt (H24).

## Abbruch und Zustand danach (F12)

Jeder Aufruf an Parser, Chunker und Embedder läuft im Wettlauf mit dem Token. Wer das Token nicht beachtet, wird verlassen. Das Hashen prüft das Token vor jedem Block von 64 KiB, das Auflisten vor jedem Eintrag. Nach einem Abbruch steht die Datei in Arbeit auf `Queued` ohne Hash, ohne Chunks und ohne Inhalt, auch wenn sie vorher eingelesen war. Fertige Dateien bleiben, wie sie sind, und der Aufruf gibt `Err(Cancelled)` zurück. Der nächste Lauf nimmt die Datei auf.

„In Arbeit“ ist eine Datei erst, wenn sie einen der zwei Plätze hat und ihr Auftrag dabei noch nicht abgebrochen ist; ab dann beginnen Stat und Hashen. Dateien, die noch auf einen Platz warten, und neue Dateien ohne Datensatz bleiben nach einem Abbruch unverändert. Dafür sieht jeder Lauf bei jedem Aufwachen zuerst auf seinen Abbruch und erst danach auf den Auftrag (`queue::drive`): So bekommt kein wartender Auftrag den Platz, den der Abbruch gerade freigibt. Der Auftrag selbst prüft sein Token, nachdem er den Platz bekommen hat, und erst danach gilt die Datei als in Arbeit. Das gilt für `sync` wie für die Durchgänge von `watch`.

Wird das Future von `sync` oder `watch` fallen gelassen, fallen alle Aufträge mit, denn es gibt keine eigenen Tasks. Danach kommt kein Aufruf mehr an `Store` oder `Index` an, und es wird kein Rückruf mehr aufgerufen. Arbeit, die schon auf dem Blocking-Pool läuft (Auflisten, Hashen), sieht das Token und endet von selbst. Ein Lauf, der an beliebiger Stelle abgeschnitten wird, auch beim Aufräumen nach einem Abbruch, hinterlässt I1 und I2 erfüllt. Eine Datei in Arbeit steht danach entweder unverändert da oder auf `Queued` ohne Hash, und der nächste Lauf nimmt sie auf (H33).

## `watch` (F8, F9, ADR 0177)

`watch` liest Ordner und Ausschlüsse zu Beginn jedes Durchlaufs neu aus `Store::settings` (ADR 0261, H36): beim ersten Abgleich, beim Abgleich nach verlorenen Meldungen, beim stündlichen Abgleich und beim Abgleich eines wieder verfügbaren Ordners. Bis zum nächsten Durchlauf gilt dieser Umfang, auch für die Durchgänge einzelner Meldungen. Nach einem Neustart gilt der neue Umfang sofort. Der Rustdoc von `kb-core` sagt bis Fassung 13 (K66) noch „A running `watch` keeps the scope it started with“; H folgt ADR 0261. Die Überwachung des Betriebssystems richtet es vor dem ersten Abgleich ein, damit nichts verloren geht (H35). Der erste Abgleich läuft wie `sync` mit `Normal`. Danach:

- **Meldungen:** Jeder gemeldete Pfad wartet seine Ruhezeit ab (F8: 2 s ohne weitere Meldung). Was danach fällig ist, wird in einem Durchgang über genau diese Pfade abgeglichen, mit den Regeln von `sync` und einer Bündelung von 200 ms. Ein Pfad in seiner Ruhezeit nimmt an keinem Durchgang teil.
- **Verlorene Meldungen:** Ein Überlauf, ein Fehler der Überwachung oder eine Meldung „neu aufsetzen“ löst einen Abgleich aller Ordner mit `Normal` aus (F9). Auf macOS meldet FSEvents verlorene oder zusammengefasste Ereignisse mit `MustScanSubDirs` (auch zusammen mit `UserDropped` oder `KernelDropped`); `notify` macht daraus ein Ereignis mit dem Kennzeichen `Rescan`, und es folgt derselbe Abgleich aller Ordner (F9-mac, `watch::report_of`). Eine Änderung der Kennzeichen (`chflags hidden`) ist eine gemeldete Änderung.
- **Ordner prüfen:** Alle 60 s werden die überwachten Ordner erneut geprüft. Hat sich ihr Zustand geändert, wird er gemeldet. Ein Ordner, der wieder verfügbar ist, wird sofort abgeglichen.
- **Gelöscht und neu angelegt:** Vor jedem Schritt der Schleife vergleicht `watch` die Erstellungszeit jedes überwachten Pfads mit der beim Einrichten. Weicht sie ab, ist der Ordner gelöscht und neu angelegt worden (NTFS überträgt die Erstellungszeit bei Ordnern nicht auf einen neuen mit gleichem Namen). Dann wird die Überwachung neu eingerichtet und der Ordner sofort abgeglichen. Fehlt die Zeit (Dateisystem ohne Erstellungszeit), bleibt es beim bisherigen Weg.
  - **Obergrenze:** Ein Schritt der Schleife kommt mit jeder Meldung aus einem überwachten Ordner und spätestens mit der nächsten Ordnerprüfung. Ein gelöschter und neu angelegter Ordner wird also spätestens nach dem Prüfabstand erkannt, mit dem Standardwert nach bis zu 60 s; meist schon nach dem Durchgang, den die Meldungen des Löschens auslösen.
  - **Gleiche Erstellungszeit:** Entsteht der neue Ordner im selben Zeittakt wie der alte (etwa ein Ordner, der kurz nach dem alten angelegt und später an dessen Stelle umbenannt wird), sind beide Zeiten gleich, und die Änderung bleibt unerkannt. Dann hilft erst das Prüfen alle 60 s (wenn es den Ordner als nicht verfügbar sieht), der stündliche Abgleich oder ein Neustart von `watch`.
- **Abgleich ohne Meldung:** Jede Stunde läuft ein Abgleich aller verfügbaren Ordner (ADR 0177).
- **Junctions:** Jedes betretene Ziel wird über den Pfad durch die Junction mitüberwacht, denn die Überwachung des Ordners meldet Änderungen hinter einer Junction nicht. Eine neu betretene Junction wird sofort abgeglichen.
- **Zähler:** Die Ereignisse tragen durchgehende Zähler, `total` wächst mit jedem Durchgang.
- **Unverändert:** In den Durchgängen nach dem ersten bleibt eine Datei über die Abkürzung still, ohne Ereignis.
- **Fehler:** Fehler von Speicher oder Index beenden `watch` mit dem Fehler. Fehler einzelner Dateien und Ordner sind Ereignisse.
- **Abbruch:** Nach dem Abbruch endet `watch` mit `Ok(())`.

Veraltete Ausschlüsse streicht `watch` nur im ersten Abgleich (Schritt 2). Geänderte Ordner und Ausschlüsse wirken ab dem nächsten Durchlauf; wer sie sofort wirken lassen will, startet `watch` neu (H36).

## Kennungen und Kollision (ADR 0172, H14)

Eine neue Datei bekommt `doc-` und die ersten 16 Hexziffern des SHA-256 ihres `path_key`. Die Kennung bleibt über alle Änderungen der Datei gleich. Eine Umbenennung nur in Groß- und Kleinschreibung behält Datensatz, Kennung und die bisherige Schreibweise des Pfads. Trägt die Kennung schon ein Datensatz mit anderem `path_key` (Kollision), bleibt dieser unverändert. Die neue Datei bekommt dann Ereignis und Ergebnis `Failed { kind: InvalidInput }`, aber keinen Datensatz, und nimmt an jedem Lauf teil (K52). Bei 64 Bit Hash ist eine echte Kollision praktisch ausgeschlossen. Der Test stellt sie über `with_document_ids` nach.

## Übersprungene und nicht gelesene Dateien

Ohne Datensatz, Ereignis und Ergebnis bleiben:

- Dateien mit einer Endung, die `DocumentFormat::from_path` nicht kennt, und Dateien ohne Endung.
- Unterhalb eines überwachten Ordners Dateien und Ordner mit dem Attribut „versteckt“ oder „System“ und Dateien, deren Name mit `~$` beginnt (ADR 0173, K49). Ein solcher Ordner wird nicht betreten. Der überwachte Ordner selbst fällt nie darunter.
- Symbolische Links auf Ordner und auf Dateien unterhalb eines überwachten Ordners (ADR 0175).
- Junctions, die nach den Regeln unten nicht betreten werden.
- Dateien und Ordner, deren Name kein gültiges Unicode ist (F6, K51). Ein überwachter Ordner mit solchem Pfad wird als verfügbar gemeldet, aber nicht gelesen.
- Von zwei Dateien mit demselben `path_key` (etwa NFC und NFD) die, deren kanonischer Pfad byteweise später kommt (F7).

**macOS (ADR 0313, 0314, `kb-core` Fassung 14, K49-mac):** Versteckt ist ein Eintrag, dessen Name mit Punkt beginnt (`.git`, `.DS_Store`, `.venv`), oder einer mit dem Kennzeichen `UF_HIDDEN` (`chflags hidden`, wie im Finder). Gelesen wird das Kennzeichen am Eintrag selbst (`DirEntry::metadata` folgt keinem Link) über `std::os::macos::fs::MetadataExt::st_flags`, ohne `unsafe`. Ein Gegenstück zum Attribut „System“ gibt es nicht, `~$` gilt wie unter Windows. Pakete werden wie versteckte Ordner übergangen und nicht betreten. Paket ist ein Ordner, dessen Endung ohne Rücksicht auf Groß- und Kleinschreibung in dieser festen Liste steht (ADR 0314, `fs::PACKAGE_EXTENSIONS`):

`.app`, `.bundle`, `.framework`, `.plugin`, `.kext`, `.photoslibrary`, `.musiclibrary`, `.tvlibrary`, `.fcpbundle`, `.logicx`, `.pages`, `.numbers`, `.key`, `.rtfd`, `.xcodeproj`, `.xcworkspace`.

Eine Datei mit einer dieser Endungen ist kein Paket. Der überwachte Ordner selbst fällt nie darunter, auch nicht als Punktordner, mit `UF_HIDDEN` oder als Paket.

**Abweichung vom Wortlaut des Vertrags (ADR 0314):** `kb-core` Fassung 14 nennt als Paket, „was der Finder als eine Datei zeigt“. Der Finder erkennt Pakete auch am Bundle-Bit in `com.apple.FinderInfo` und an Typen, die installierte Apps als Paket anmelden. Solche Ordner mit einer Endung außerhalb der Liste liest H wie gewöhnliche Ordner. Umgekehrt übergeht H einen gewöhnlichen Ordner, der zufällig `Projekt.app` heißt. Die Liste zu ergänzen ist eine kleine Änderung ohne neues ADR.

Linux ist kein Ziel: Dort gelten Punktregel und Pakete wie auf macOS, aber ohne Kennzeichen (`st_flags` gibt es nicht); so folgt H der Vorgabe des Mocks (`MockFiles::dot_names_hidden`).

Wird eine eingelesene Datei nachträglich übergangen, entfernt der nächste Lauf ihren Datensatz, sobald das Übergehen zu sehen war (K53). Das gilt etwa für eine Datei, die versteckt wird, oder für eine Junction, die durch einen Link ersetzt wird.

Nicht gelesen, aber geführt werden Dateien, deren Inhalt nur online liegt (ADR 0174, 0191). Darunter fallen die Attribute `RECALL_ON_DATA_ACCESS`, `RECALL_ON_OPEN` und `OFFLINE`. Muss H eine solche Datei lesen (neu, geändert, `Queued`, `Failed`, erneuter Versuch), öffnet es sie nicht, denn das würde sie herunterladen. Sie wird dann als `Failed { kind: Io }` geführt und kommt nach Regel 5 bei jedem Lauf wieder dran. Eine `Indexed`-Datei, die erst später nur noch online liegt, bleibt bei gleicher Größe und Zeit `Unchanged`, auch in `Full`. Das ist eine bewusste Lücke von `Full`: Ihr Inhalt wird nicht verglichen. Ein Platzhalter ist kein Link, auch wenn er technisch ein Analysepunkt ist.

**macOS (K54-mac, H44-mac):** „Nur online“ heißt dort „dataless“, das Kennzeichen `SF_DATALESS` in `st_flags` (iCloud Drive und andere Cloud-Dienste über den File Provider). Es wird beim Auflisten und vor dem Lesen aus den Metadaten gelesen, ohne die Datei zu öffnen; die Regeln sind dieselben wie oben. Die Werte `UF_HIDDEN` = `0x8000` und `SF_DATALESS` = `0x4000_0000` sind gegen `usr/include/sys/stat.h` im macOS-SDK geprüft (Einheitentest `fs::tests::flag_values_match_the_sdk`).

- **Grenze iCloud:** Ein Ordner, dessen Einträge noch nicht geladen sind (selbst „dataless“), holt beim Auflisten die Dateinamen vom Server, keine Inhalte. Der Vertrag regelt „nur online“ nur für Dateien; H liest den Ordner wie jeden anderen. Ohne Netz scheitert das Auflisten und der Ordner gilt als nicht lesbar (Dokumente darunter bleiben, K53).
- **Grenze des Tests:** `SF_DATALESS` setzt nur ein File Provider; `chflags` nimmt das Kennzeichen an, aber der Kern setzt es nicht, und ein Weg ohne iCloud oder ohne Netz ist nicht bekannt. Die Fälle über die Methoden des Traits laufen deshalb mit der Testhilfe `kb_ingest::mark_dataless` (Feature `test-support`), die eine Datei wie mit dem Kennzeichen behandelt; die Entscheidung selbst belegt der Einheitentest `fs::tests::dataless_follows_only_its_flag`. Der Test mit einer echten Datei in iCloud Drive ist NICHT TESTBAR (siehe Bericht).

## Junctions (ADR 0175, 0188 bis 0190, 0194)

Junction und symbolischen Link unterscheidet H über die Art des Analysepunkts mit dem Crate `junction`, ohne `unsafe` im Paket. `DirEntry::file_type()` meldet beide als `is_symlink`.

**Prüfung der Art (`fs::link_kind`):** Das Crate `junction` öffnet den Analysepunkt selbst ohne Freigabe für andere. Hält ihn gerade ein anderer Lauf oder ein anderes Programm offen, scheitert das mit einer Freigabeverletzung. H versucht es dann bis zu sechsmal mit kurzen Pausen (1 bis 32 ms). Nur die Antwort „kein Mount Point“ macht den Eintrag zum symbolischen Link. Jeder andere Fehler, auch eine Freigabeverletzung nach dem letzten Versuch, lässt die Art offen (`Unknown`): Der Eintrag zählt wie ein nicht lesbarer Ordner, die Dokumente darunter bleiben, und er belegt sein Ziel wie eine betretene Junction (ADR 0259, siehe „Art nicht feststellbar“ unten). Diesen Rest nimmt F13 an (ADR 0256). Lesen und Auflisten durch die Junction blockiert diese Prüfung nicht; gesperrt ist nur das Öffnen des Analysepunkts selbst, für die Dauer der Prüfung (Grenze siehe Bericht, offener Punkt zu B2). Dateien hinter einer Junction tragen den Pfad durch die Junction. Die Entscheidung fällt in Runden (`src/survey.rs`):

- **Runde 0:** die überwachten Ordner selbst. Sie werden gelesen, auch wenn sie selbst eine Junction oder ein Link sind. Ein überwachter Ordner als Junction oder Link mit fehlendem Ziel ergibt `FolderUnavailable { kind: NotFound }`.
- **Runde n + 1:** die Junctions, die unter einem in Runde n betretenen Ziel gefunden wurden. Eine Runde wird erst entschieden, wenn jedes Ziel der vorigen gelistet ist. Entscheidungen früherer Runden bleiben.

**Direkter Weg zuerst:** Von Beginn an gelten die aufgelösten Pfade aller überwachten Ordner und Ausschlüsse. Eine Junction wird übergangen, wenn ihr aufgelöstes Ziel einer der folgenden Pfade ist oder darin liegt:

- ein überwachter Ordner;
- ein Ausschluss;
- ein Ordner, der über eine Junction einer früheren Runde betreten wurde.

**Schleife:** Ist das Ziel der Ordner der Junction selbst oder enthält es ihn, wird die Junction übergangen (ADR 0188). Ein Ziel, das ein früher betretenes Ziel oder einen überwachten Ordner enthält, wird dagegen betreten, und nur dieser Teil fehlt darunter.

**Gesperrt:** Nicht betreten wird der Stamm eines Volumes (`C:\`, `\\?\Volume{…}\`). Das gilt auch für einen Ordner, in den ein Laufwerk eingehängt ist; das ist technisch eine Junction auf den Volume-Pfad.

**Innerhalb einer Runde:** Das äußere Ziel geht vor. Von mehreren Junctions auf dasselbe Ziel wird nur die mit dem kleinsten `path_key` betreten, gleich in welcher Reihenfolge der Durchlauf sie findet.

**Attribute:** Es zählen die Attribute der Junction selbst, nicht die ihres Ziels (ADR 0190).

**Unterhalb eines betretenen Ziels:** Nichts wird betreten, dessen aufgelöster Pfad ein überwachter Ordner ist oder in einem liegt, in einem Ausschluss liegt oder ein früher betretenes Ziel ist. „Betreten“ heißt tatsächlich betreten. Ein Ziel unter einem übergangenen Ordner eines betretenen Ziels wird nach den übrigen Regeln betreten (Klarstellung zu K50).

**Fehlendes oder nicht lesbares Ziel:** Es zählt wie ein nicht lesbares Verzeichnis. Die Dokumente darunter bleiben, und es kommt kein `FolderUnavailable`.

**Art nicht feststellbar (`Unknown`, ADR 0259):** Unter der Junction wird nichts gelesen, und ihre Dokumente bleiben. Sie nimmt aber an ihrer Runde teil wie eine bekannte Junction: Die Regeln zum Übergehen gelten zuerst (N05), innerhalb der Runde geht das äußere Ziel vor, bei gleichem Ziel der kleinste `path_key`. Gewinnt sie, belegt sie ihr Ziel: Keine andere Junction auf dasselbe Ziel oder in dieses Ziel wird in diesem Lauf betreten, auch nicht in späteren Runden. Verliert sie, bleiben nur ihre Dokumente. Ist die Art beim nächsten Lauf lesbar, gelten die normalen Regeln.

- **Ziel bestimmen:** H löst das Ziel wie bei jeder Junction auf (`fs::junction_target`): zuerst über `std::fs::canonicalize` durch die Junction, sonst Glied für Glied über `read_link`. `canonicalize` öffnet nicht den Analysepunkt selbst, sondern folgt ihm, und gelingt deshalb auch, während ein anderes Programm den Analysepunkt ohne Freigabe offen hält.
- **Ziel nicht lesbar:** Ein Ziel, das besteht, aber nicht lesbar ist, wird belegt. Fehlt das Ziel, ist es kein Ordner oder bilden die Links eine Schleife, belegt die Junction nichts; die Dokumente darunter bleiben trotzdem.

**Überwachung:** Jedes betretene Ziel wird in `watch` über den Pfad durch die Junction mitüberwacht.

**Grenze des Verfahrens:** Welcher Pfad für eine Datei gilt, hängt von der Runde ab, nicht davon, welcher Weg dem Nutzer naheliegt. Inhalt, der nur hinter einer Schleife oder einem Laufwerksstamm liegt, bleibt ungelesen. Ändert sich das Ziel einer Junction, kann eine Datei beim nächsten Lauf unter einem anderen Pfad stehen: Sie wird dann unter dem alten entfernt und unter dem neuen eingelesen. Ketten von Links löst H bis zu 32 Schritte tief auf; eine längere Kette gilt als Schleife.

## Abhängigkeiten

Jede fremde Abhängigkeit hat eine feste Version. Neu im Workspace sind `notify`, `junction` und `notify-types`, außerdem `inotify`, `inotify-sys`, `kqueue` und `kqueue-sys`; die letzten vier werden nur unter Linux bzw. BSD gebaut. Keine Abhängigkeit im Baum von `kb-ingest` (`cargo tree -p kb-ingest -e normal`, alle Ziele) bringt HTTP, TLS oder Netzverbindungen.

| Crate | Version | Zweck | Lizenz |
|---|---|---|---|
| `kb-core` | Workspace | Vertrag, Typen, Hilfen | Workspace |
| `tokio` | `=1.54.1` (`rt`, `sync`, `time`) | Blocking-Pool für Dateizugriffe, Zeitgeber von `watch`, Semaphore für zwei Dateien; dieselbe Version wie `kb-store` (F10) | MIT |
| `futures` | `=0.3.34` | geteilte Futures der Warteschlange, Kanäle, `select` | MIT OR Apache-2.0 |
| `notify` | `=9.0.0`, ohne Standard-Features | Dateiüberwachung (`ReadDirectoryChangesW` unter Windows) | CC0-1.0 |
| `notify-types` | 2.3.1 (über `notify`) | Ereignistypen von `notify` | MIT OR Apache-2.0 |
| `junction` | `=2.1.0`, ohne Standard-Features, nur Windows | unterscheidet Junction und Link über die Art des Analysepunkts, liest das Ziel; fragt ohne Standard-Features nie nach dem Sicherungsrecht | MIT |
| `tempfile` | `=3.27.0`, nur Tests | Testordner, die auch bei Fehlschlag verschwinden | MIT OR Apache-2.0 |

`notify` bringt `walkdir` (Unlicense/MIT), `xxhash-rust` (BSL-1.0), `libc`, `log`, `bitflags` und `windows-sys` (MIT OR Apache-2.0) mit, `junction` außerdem `scopeguard` (MIT OR Apache-2.0). Alle diese Crates lagen schon im `Cargo.lock`. Unter Linux und BSD zieht `notify` `mio` mit dem Feature `log`; deshalb steht `log` im `Cargo.lock` neu als Abhängigkeit im Eintrag von `mio`. Alle Lizenzen im Baum stehen in der Liste `allow` von `deny.toml`.

## Abweichungen vom `MockIngestor`

Der Vergleichstest (H49) lässt keine Abweichung zu: Endzustände, Datensätze, Inhalte, Chunks und Einstellungen sind gleich. Kennung, Ordnerpfad, Hash, Größe und Zeit sind vorher abgeglichen. Die vollständige Liste der Unterschiede:

1. **Echte Dateien:** H liest Dateien wirklich. Der Hash kommt aus den Bytes, Größe und Zeit aus den Metadaten; der Mock nimmt sie aus `MockFiles`.
2. **Kennungen:** H vergibt sie nach ADR 0172, der Mock `doc-<Dateiname ohne Endung>`. Bei einer Kollision ist die Datei `Failed { InvalidInput }` ohne Datensatz (K52). Beim Mock kommt das nicht vor.
3. **F2:** Fehler von `Store` und `Index` beenden bei H den Aufruf; der Mock führt sie als Fehler der Datei. `InvalidInput` aus `Index::add` oder `Store::save_content` ist bei beiden ein Fehler der Datei. `InvalidInput` aus `Store::upsert_document` ist bei H ein Fehler der Datei ohne eigenen Datensatz, außer ein Datensatz `Indexed` war schon da (ADR 0260, 0295, 0297); der Mock führt es als Fehler der Datei und versucht dabei den Datensatz `Failed` zu schreiben.
4. **F5:** Eine Datei, die vor dem Lesen verschwindet, ist bei H `Failed { NotFound }` mit Datensatz, und der nächste Lauf entfernt ihn. Der Mock beendet den ganzen Aufruf mit `NotFound`.
5. **F4:** Ändert sich eine Datei während des Lesens, verarbeitet H sie erneut, danach ist sie `Failed { Io }`. Beim Mock kommt das nicht vor.
6. **F11:** Ein Panic in einem Baustein ist bei H ein Fehler der Datei. Beim Mock geht er durch.
7. **F12:** H verlässt Bausteine, die das Token nicht beachten. Der Mock wartet auf sie.
8. **Gemeinsame Warteschlange:** Bei H teilen Läufe die Dateien, und eine Datei wird einmal für beide verarbeitet. Beim Mock laufen sich überschneidende Läufe nacheinander als Ganzes.
9. **Parallelität:** H verarbeitet bis zu zwei Dateien zugleich, der Mock eine nach der anderen. Die Reihenfolge der Ereignisse verschiedener Dateien kann deshalb wechseln. Je Datei bleibt die Reihenfolge der Stufen gleich.
10. **Stufe `Queued`:** H meldet `Queued` nur für Dateien, die einen Auftrag bekommen. Für Entfernte und Dateien über die Abkürzung kommt nur der Endzustand; der Vertrag lässt Stufen auslassen. Der Mock meldet `Queued` vor jeder Datei, die er verarbeitet.
11. **Dateien nur online (H44):** Muss H eine solche Datei lesen, öffnet es sie nicht und führt sie als `Failed { Io }`, auch in `Full` bei geänderter Größe oder Zeit. Der Mock liest nie eine Datei und verarbeitet sie deshalb normal, siehe `k54_3` und `k54_4` in `kb-core/tests/scope_walk.rs`. Gleich ist bei beiden: In `Full` wird eine `Indexed`-Datei nur online bei gleicher Größe und Zeit nicht gehasht.
12. **`watch`:** H überwacht wirklich, mit Ruhezeit, Prüfabständen und Mitüberwachung der Junction-Ziele. Der Mock gleicht einmal ab und wartet dann nur. In den Durchgängen nach dem ersten meldet H unveränderte Dateien nicht.
13. **Ordner in mehreren Schreibweisen:** H nimmt in der Reihenfolge der Einstellungen die erste Schreibweise, die sich auflisten lässt, sonst die erste. Der Mock nimmt die mit dem byteweise kleinsten kanonischen Pfad. Gemeldet wird der Ordner bei beiden einmal, aber eventuell in anderer Schreibweise. Einen Eintrag ohne gültigen `path_key` lässt H aus; der Mock beendet in diesem Fall den Aufruf.
14. **Fehlertexte:** H bildet eigene englische Texte mit Pfad, etwa für fehlende Ordner. Fehler der Bausteine übernimmt es mit dem Text des Bausteins (`Error::to_string`).

## Zuordnung Kriterium zu Test

Alle Tests liegen in `kb-ingest/tests/`, Einheitentests in `src/`. Sie laufen unter Windows und seit ADR 0298 auch unter macOS: Testpfade stehen in Windows-Form (`W\faq.html`) und werden über `kb_core::mock::fixtures::fixture_path` abgebildet. Nur unter Windows (`#[cfg(windows)]`) laufen die Tests, die eine Windows-Eigenheit prüfen: Junctions, Attribute (versteckt, System; die Fälle zu „Offline“ laufen auf macOS mit der Testhilfe für dataless), Sperre per `share_mode`, `\\?\`, Schreibweisen mit `\`, Namen, die kein gültiges Unicode sind, und NFC/NFD als zwei Dateien (APFS lehnt solche Namen ab bzw. hält beide Schreibweisen für eine Datei). Nur unter macOS laufen die Tests zu `UF_HIDDEN`, Punktnamen und Paketen (`h43_mac_…`, H43-mac). Unter macOS ersetzt `chmod` die Rechte von `icacls`, `ps` die Messung per `tasklist`; die Fremdlast misst nur Windows, unter macOS gelten die Zeitgrenzen immer (wie bei nicht messbarer Last). Der Test mit Teilstücken (H38) liegt in einer eigenen Datei `watch_pieces.rs`, damit kein anderer Test desselben Prozesses (etwa der mit 5.000 Dateien) die Maschine belegt, während die Teilstücke geschrieben werden. Tests mit der Endung `_slow` können im Debug-Bau oder unter Last länger als 10 s brauchen und laufen trotzdem in `cargo test --workspace`.

| Kriterium | Test oder Nachweis |
|---|---|
| H01 | `contract::h01_the_ingestor_is_send_sync_and_works_in_the_knowledge_base`; kein fester Pfad, keine Umgebungsvariable (Durchsicht von `src/`) |
| H02 | `Cargo.toml` und Abschnitt „Abhängigkeiten“; Lizenzen aus `cargo metadata` im Bericht |
| H03 | `git diff --stat main...`, im Bericht |
| H04 | fmt, clippy, test, doc im Bericht; `unsafe_code = "deny"` und `missing_docs` über `[lints] workspace = true` |
| H05 | alle Tests über `tempfile`-Testordner in `common::Lib`; `_slow`-Tests gekennzeichnet |
| H06, H06-mac | `scope::h06_a_folder_in_many_spellings_is_checked_and_read_once` (macOS: abschließendes `/`, `/./sub/..`, `/../Ördner/.`, Groß- und Kleinschreibung, NFD) |
| H07 | `scope::h07_unavailable_folders_are_named_and_keep_their_documents`, `h07_a_missing_watched_folder_is_unavailable_and_keeps_its_documents`, `h07_an_unreachable_folder_keeps_its_documents_and_is_named` (`Io` über `icacls /deny`) |
| H08 | `scope::h08_a_deregistered_folder_takes_its_documents_but_a_nested_folder_keeps_its_own`, `h08_a_file_registered_as_folder_keeps_no_old_document` |
| H09 | `scope::h09_exclusions_of_vanished_paths_are_dropped_unless_their_absence_cannot_be_seen` |
| H10 | `scope::h10_dropping_exclusions_keeps_a_folder_registered_meanwhile_and_other_settings` |
| H11 | `scope::h11_out_of_scope_documents_are_removed_in_every_state`, `h11_excluded_files_and_subfolders_leave_the_library_and_come_back`, `h11_a_vanished_file_is_removed_even_if_failed_and_a_deregistered_folder_takes_its_documents` |
| H12 | `scope::h12_documents_below_an_unreadable_subfolder_stay` |
| H13 | `scope::h13_supported_extensions_in_any_case_are_processed_others_get_nothing` |
| H14 | `process::h14_a_new_file_gets_a_full_record_its_content_and_its_chunks`, `h14_a_document_without_text_is_indexed_with_zero_chunks`, `h14_a_taken_document_id_fails_the_new_file_and_leaves_the_other_record`; Einheitentest `pass::tests::the_id_is_the_prefix_of_the_sha256_of_the_path_key` |
| H15 | `process::h15_unchanged_size_and_time_skip_hashing_otherwise_the_hash_decides`, `h15_unchanged_requires_an_indexed_record` |
| H16 | `process::h16_a_changed_file_replaces_all_its_old_chunks_and_content` |
| H17 | `process::h17_a_full_run_compares_every_file_by_content`; nur online: `special::h44_an_indexed_file_now_only_online_is_unchanged_until_it_changes` |
| H18 | `process::h18_queued_records_are_resumed_by_the_next_run`, `h18_a_rebuild_reads_every_document_again_with_its_id` |
| H19 | `process::h19_one_record_per_path_over_every_flow_and_a_case_only_rename_keeps_it` |
| H20 | `process::h20_a_failing_file_stops_nothing_and_loses_its_old_version` |
| H21 | `process::h21_a_failed_file_is_retried_only_when_changed_after_io_or_when_asked` |
| H22 | `process::h22_errors_of_parser_chunker_and_embedder_fail_only_the_file`, `h22_errors_of_index_and_store_end_the_call`, `h22_invalid_input_from_store_or_index_fails_only_that_file`, `h22_a_store_or_index_error_leaves_files_that_only_waited_as_they_were` (N5, S9, NB2), `h22_two_runs_on_one_failing_job_both_end_with_the_error` (NB1, ADR 0257), `h22_a_record_rejected_by_the_store_fails_only_that_file` (ADR 0260), `h22_a_rejected_first_record_of_an_indexed_file_keeps_its_old_version` (ADR 0295, mit Fall U2: nur die Zeit geändert), `h22_a_rejected_record_also_removes_an_old_failed_record` (ADR 0297, Fall U1) |
| H23 | `process::h23_empty_locked_and_unreadable_files_fail_alone`, `h23_a_file_vanishing_before_it_is_read_fails_with_not_found`, `h23_a_file_changing_while_it_is_read_is_processed_again_or_fails`, `h23_a_panicking_component_fails_only_the_file`, `h23_relative_and_empty_paths_in_the_settings_do_no_harm` |
| H24 | `process::h24_error_texts_never_contain_file_content` |
| H25 | `progress::h25_h26_events_and_results_of_a_mixed_run`; `common::check_progress` prüft die Regeln in fast jedem Test |
| H26 | `progress::h25_h26_events_and_results_of_a_mixed_run`, `h26_a_file_with_a_taken_id_takes_part_in_every_run` |
| H27 | `progress::h27_slow_callbacks_that_read_the_library_lose_nothing_and_block_nothing` |
| H28 | `progress::h28_two_runs_at_once_share_the_queue`, `h28_a_full_run_during_watch_processes_each_change_once`, `h28_a_full_run_does_not_take_the_outcome_of_a_job_without_full` (M12); Einheitentest `queue::tests::a_full_job_serves_every_run_and_a_quick_one_not_a_full_one` |
| H29 | `progress::h29_at_most_two_files_are_in_progress_at_once` |
| H30 | `cancel::h30_a_run_cancelled_before_it_starts_changes_nothing` |
| H31 | `cancel::h31_a_cancel_inside_a_component_that_never_returns_ends_the_run_at_once`, `h31_a_cancel_while_listing_ten_thousand_files_ends_the_run_at_once_slow`, `h31_a_cancel_while_hashing_512_mb_ends_the_run_at_once`, `h31_a_cancel_leaves_files_not_yet_begun_as_they_were` (R17), `h31_cancelling_watch_leaves_files_not_yet_begun_as_they_were` |
| H32 | `cancel::h32_dropping_sync_stops_everything_and_the_next_sync_works_slow`, `h32_dropping_watch_stops_everything_and_the_next_sync_works` |
| H33 | `cancel::h33_a_hard_cut_at_every_write_leaves_no_half_state` (44 Schnitte), `h33_a_cut_while_cleaning_up_after_a_cancel_leaves_no_indexed_record_without_chunks` (Reproduktion A), `h33_a_full_disk_while_updating_size_and_time_keeps_the_chunks_of_the_indexed_record` (Reproduktion B) |
| H34 | `watch::h34_watch_keeps_the_library_in_step`, `h34_the_first_pass_of_watch_drops_stale_exclusions` (M15) |
| H35 | `watch::h35_changes_during_the_first_pass_are_not_lost` |
| H36 | (a) `watch::h36_a_the_next_run_of_watch_takes_the_changed_exclusions` (nächster Durchlauf über den Abgleich nach F1, hier alle 5 s), (b) `watch::h36_b_after_a_restart_the_new_scope_holds_at_once`, (c) `watch::h36_c_a_folder_available_again_is_read_in_the_new_scope` (Abgleich eines wieder verfügbaren Ordners, N6-1); Zeitprüfung nach ADR 0258 |
| H37 | `watch::h37_folders_are_checked_again_regularly`, `h37_a_folder_deleted_and_created_anew_is_watched_again` (P8), `h37_a_folder_created_anew_with_a_file_is_compared_when_watched_again` (R12, R15) |
| H38 | `watch_pieces::h38_a_file_written_in_pieces_is_processed_once`, `watch::h38_five_thousand_files_at_once_are_all_read_slow` (alle eingelesen; erste Datei `Queued` höchstens 2 s nach dem Ende ihrer Ruhezeit, ADR 0262, 0285, Zeitprüfung nach ADR 0258; Durchsatz in der Ausgabe) |
| H39 | `watch::h39_watch_ends_quickly_and_a_restart_does_not_overlap`; Zeitprüfung nach ADR 0258 |
| H40 | `watch::h40_store_errors_end_watch_file_errors_do_not` |
| H41 | `watch::h41_a_change_without_a_report_is_found_by_the_regular_comparison` |
| H42, H42-mac | `scope::h42_paths_in_every_spelling_are_read_and_handed_out_canonically` (auch ein Name von 200 Zeichen mit 227 Byte in UTF-8), `f6_…`, `f7_…` (nur Windows) |
| H43 | `special::h43_1_…`, `h43_2_…`, `h43_3_…`, `h43_a_folder_made_hidden_and_unreadable_loses_its_documents`, `h43_the_exclusion_of_an_existing_hidden_file_stays` |
| H43-mac | `special::h43_mac_1_dot_names_hidden_flags_and_packages_are_passed_over` (Punkt, `UF_HIDDEN` an Datei und Ordner, alle 16 Paket-Endungen, Groß- und Kleinschreibung, Gegenproben `.apps`, `.app.alt`, `app`), `h43_mac_2_hidden_dot_and_package_watched_folders_are_read`, `h43_mac_3_entries_made_hidden_are_removed_and_come_back_when_visible`, `h43_mac_a_folder_renamed_to_a_package_and_back`, `h43_mac_the_exclusion_of_an_existing_dot_file_stays`, `watch::h43_mac_a_file_made_hidden_leaves_while_watching`; Einheitentests `fs::tests::listing_reads_dot_names_flags_and_packages` (auch Datei mit Paket-Endung und Link auf ein Paket), `fs::tests::package_names_follow_the_list` |
| H44 | `special::h44_a_new_file_only_available_online_is_not_read`, `h44_an_indexed_file_now_only_online_is_unchanged_until_it_changes`, `h44_a_failed_or_queued_file_only_available_online_fails_with_io`; Einheitentest `fs::tests::only_online_follows_the_three_attributes` (nur Windows) |
| H44-mac | dieselben drei Tests aus `special`, auf macOS über die Testhilfe `mark_dataless` (`common::Lib::set_online`); Einheitentests `fs::tests::dataless_follows_only_its_flag`, `fs::tests::flag_values_match_the_sdk`; echter Platzhalter NICHT TESTBAR |
| H45 | `special::h45_01_…` bis `h45_18_…` (Fälle 1 bis 18), dazu `h45_a_junction_now_pointing_into_a_watched_folder_loses_its_documents`, `h45_rule_1_…`, `h45_rule_2_…`, `h45_a_watched_folder_whose_path_is_not_valid_unicode_is_not_read`, `h45_a_new_file_never_takes_over_the_record_of_another_path`, `h45_junction_and_symbolic_link_look_alike_to_the_standard_library`, `h45_a_junction_held_open_by_another_handle_keeps_its_documents` (Reproduktion C), `h45_two_runs_at_once_over_twenty_junctions_remove_nothing` (Reproduktion D), `h45_a_junction_held_open_for_a_moment_is_read_after_a_retry`, `h45_a_junction_that_cannot_be_opened_keeps_its_documents` (R16), `h45_a_hidden_junction_held_open_is_passed_over_first` (R5), `h45_19_a_junction_of_unknown_kind_holds_its_target` (Fall 19, ADR 0259, mit Ziel gleich und Ziel darin); Einheitentest `fs::tests::volume_roots_name_no_folder` |
| H46, H46-mac | `executor::h46_the_executor_is_never_blocked`; Zeitprüfung nach ADR 0258, außerhalb von Windows mit der Grenze `max(50 ms, 2 × Leerlauf-Lücke)` (ADR 0317, `h46_limit_is_relative_to_the_idle_gap_outside_windows`) |
| H47 | `executor::h47_hashing_512_mb_does_not_load_the_file_slow` |
| H48 | `executor::h48_the_ingestor_changes_no_file`, `h48_a_file_being_hashed_can_be_renamed_overwritten_and_deleted` |
| H49 | `mock_parity::h49_the_same_sequence_gives_the_same_library_as_the_mock` |
| H50 | dieser Abschnitt und „Zuordnung Regel zu Test“ |
| H51 | Abschnitt „Gegenproben“ |
| H52 | dieses README |
| H53 | Durchsicht im Bericht (englische Bezeichner, keine Pfade, UTF-8 ohne BOM mit LF) |
| H54 | `BERICHT.md` |
| H55 | `kb-core` unverändert, im Bericht |
| H56 | `executor::h56_measurements` (`#[ignore]`, mit `--ignored --nocapture`), Werte im Bericht |
| F1 | `contract::f1_the_times_have_fixed_defaults` |
| F2 | H22 |
| F3 | H33 (drei), H31 |
| F4 | `process::h23_a_file_changing_while_it_is_read_is_processed_again_or_fails` |
| F5 | `process::h23_a_file_vanishing_before_it_is_read_fails_with_not_found` |
| F6 | `scope::f6_names_that_are_not_valid_unicode_are_passed_over` |
| F7 | `scope::f7_of_two_files_with_the_same_path_key_the_first_byte_wise_is_processed` |
| F8 | `watch_pieces::h38_a_file_written_in_pieces_is_processed_once`, H34 |
| F9 | `watch::h37_…` (drei), `h38_five_thousand_files_at_once_are_all_read_slow` |
| F9-mac | `watch::f9_lost_events_compare_every_folder_at_once` (Meldung `Rescan` über die Testhilfe `report_rescan`, bei angehaltenen Meldungen), Einheitentests `watch::tests::lost_reports_compare_everything_again`, `watch::tests::changes_name_their_paths_access_is_ignored`; Wurzel `/Volumes/<Name>`: `fs::tests::mounted_volumes_name_no_folder` |
| F10 | `Cargo.toml` |
| F11 | `process::h23_a_panicking_component_fails_only_the_file` |
| F12 | `cancel::h31_a_cancel_inside_a_component_that_never_returns_ends_the_run_at_once`, `h31_a_cancel_leaves_files_not_yet_begun_as_they_were`, `h31_cancelling_watch_leaves_files_not_yet_begun_as_they_were`; nach einem Fehler von Speicher oder Index: `process::h22_a_store_or_index_error_leaves_files_that_only_waited_as_they_were` |
| F13-mac | `executor::h48_a_file_being_hashed_can_be_renamed_overwritten_and_deleted` (läuft auf macOS) |
| F13 | `executor::h48_…` (beide); Prüfung der Junction bei offen gehaltenem Analysepunkt: `special::h45_a_junction_held_open_…`, `h45_two_runs_at_once_…`, `h45_19_…` (Rest angenommen, ADR 0256; siehe „Prüfung der Art“) |
| F14 | `executor::h56_measurements` |

## Zuordnung Regel zu Test

### Zusagen des Rustdoc

| Zusage | Test |
|---|---|
| `Send + Sync`, als `Arc<dyn Ingestor>` nutzbar, Futures `Send` | `h01_…` |
| Blockiert den Executor nicht | `h46_…` |
| Abbruch so bald wie möglich, kein halbes Ergebnis | `h31_…` (drei), `h32_…` (zwei), `h33_…` (drei) |
| Kein Panic bei schlechter Eingabe | `h23_…` (fünf) |
| Pfade in jeder absoluten Form | `h06_…`, `h42_…` |
| Ausgegebene Pfade kanonisch | `check_progress` in allen Läufen, `h42_…` |
| Schritt 1: Ordner einmal je `path_key`, nicht verfügbar gemeldet, Dokumente bleiben | `h06_…`, `h07_…` (drei) |
| Schritt 2: veraltete Ausschlüsse über `update_settings` | `h09_…`, `h10_…`, `h43_the_exclusion_of_an_existing_hidden_file_stays` |
| Schritt 3: Entfernen außerhalb des Umfangs und bei nachweislichem Fehlen | `h11_…` (drei), `h12_…`, `h43_3_…`, `h45_07_…`, `h45_14_…` |
| Schritt 4: Verarbeiten, Abkürzung, Hash entscheidet, `Queued` wird aufgenommen | `h13_…` bis `h19_…` |
| Schritt 5: Fehler je Datei, erneute Versuche | `h20_…`, `h21_…` |
| Übergangene Einträge (K49 bis K53) | `h43_…`, `h45_…`, `f6_…` |
| Vergebene Kennung (K52) | `h14_a_taken_document_id_…`, `h26_…`, `h45_a_new_file_never_takes_over_…` |
| Gemeinsame Warteschlange, Zähler je Aufruf | `h28_…` (drei), `h29_…`, `h39_…` |
| Zustand nach einem Abbruch, nur die Dateien in Arbeit | `h31_…` (fünf), `h33_…` (drei) |
| Aufruf scheitert nur an Speicher oder Index | `h22_…` (sieben), `h40_…` |
| `watch`: ein Abgleich (mit Schritt 2), dann laufend | `h34_…` (zwei), `h35_…`, `h38_…` |
| `watch`: nicht verfügbare Ordner mindestens jede Minute | `h37_…` (zwei), `f1_…` |
| `watch`: behält den Umfang bis zum Neustart (Wortlaut bis `kb-core` Fassung 13; H folgt ADR 0261: neuer Umfang je Durchlauf) | `h36_a_…`, `h36_b_…`, `h36_c_…` |
| `watch`: endet nach dem Abbruch mit `Ok(())` | `h39_…`, `h01_…` |
| `watch`: Änderungen hinter Junctions | `h45_09_…` |
| `FileStatus`: Stufen in Reihenfolge, genau ein Endzustand; eine laufende Stufe darf mit wachsender Menge wiederkommen (Fassung 15) | `check_progress`, `h25_h26_…`, `h57_…`, `h58_…` |
| `IngestEvent`: `completed` und `total`, `total` wächst in `watch` | `h25_h26_…`, `h34_…` |
| `SyncMode::RetryFailed` | `h21_…` |
| `SyncMode::Full`, auch Ausnahme nur online | `h17_…`, `h44_…` |
| `ScopeEvent` mit kanonischen Pfaden | `h06_…`, `h07_…`, `h09_…`, `h37_…` |
| `ProgressCallback` gleichzeitig, muss nicht schnell sein, um nichts zu verlieren | `h27_…` |
| `DocumentRecord`: ein Datensatz je Datei, `Queued` ist offene Arbeit, Hash genau bei `Indexed`, Größe und Zeit vom letzten Versuch | `h19_…`, `h18_…`, `h14_…`, `h20_…`, `h33_…` (I1, I2) |

### Gegenstücke der Mock-Tests

| Mock-Test in `kb-core/tests/knowledge_base.rs` | Gegenstück |
|---|---|
| `a_registered_folder_is_read_and_unsupported_files_are_skipped` | `h13_…`, `h25_h26_…` |
| `a_vanished_file_is_removed_with_chunks_content_and_record_even_if_failed` | `h11_a_vanished_file_is_removed_even_if_failed_…` |
| `a_deregistered_folder_takes_its_documents_but_a_nested_folder_keeps_its_own` | `h08_a_deregistered_folder_…` |
| `an_unreachable_folder_keeps_its_documents_and_is_named` | `h07_an_unreachable_folder_…` |
| `documents_below_an_unreadable_subfolder_stay` | `h12_…` |
| `excluded_files_and_subfolders_leave_the_library_and_come_back` | `h11_excluded_files_…` |
| `exclusions_of_vanished_paths_are_dropped_unless_the_parent_is_unreadable` | `h09_…` |
| `exclusions_outside_every_watched_folder_are_dropped_by_the_next_run` | `h09_…` (Ausschluss `Daneben`) |
| `a_changed_file_is_indexed_again_and_an_unchanged_one_skipped` | `h16_…` |
| `unchanged_requires_an_indexed_record` | `h15_unchanged_requires_an_indexed_record` |
| `cancel_leaves_the_current_file_queued_without_chunks_and_content` | `h31_a_cancel_inside_a_component_…` |
| `queued_records_are_resumed_by_the_next_run` | `h18_queued_records_…` |
| `cancelled_run_returns_cancelled` | `h31_…` (drei) |
| `watch_synchronises_and_runs_until_cancelled` | `h34_…`, `h39_…` |
| `unchanged_size_and_time_skip_hashing_otherwise_the_hash_decides` | `h15_unchanged_size_and_time_…` |
| `a_file_registered_as_folder_is_unavailable_and_nothing_is_ingested` | `h07_unavailable_folders_are_named_…` |
| `a_missing_watched_folder_is_unavailable_and_keeps_its_documents` | `h07_a_missing_watched_folder_…` |
| `a_failure_removes_chunks_content_and_hash_of_the_old_version` | `h20_…` |
| `a_failed_file_is_retried_when_changed_asked_for_full_or_after_an_io_error` | `h21_…` |
| `a_run_cancelled_before_it_starts_changes_nothing` | `h30_…` |
| `the_shortcut_needs_equal_size_too` | `h15_unchanged_size_and_time_…` |
| `an_excluded_document_below_an_unreadable_folder_is_removed` | `h11_out_of_scope_…` |
| `the_exclusion_of_an_empty_folder_stays` | `h09_…` |
| `a_file_registered_as_folder_keeps_no_old_document` | `h08_a_file_registered_as_folder_…` |
| `a_full_run_compares_every_file_by_content` | `h17_…` |

| Test zu Fassung 12 in `kb-core/tests/scope_walk.rs` | Gegenstück in `special.rs` bzw. `scope.rs` |
|---|---|
| `k49_1`, `k49_2`, `k49_3` | `h43_1_…`, `h43_2_…`, `h43_3_…` |
| `k50_1` bis `k50_6` | `h45_01_…` bis `h45_06_…` |
| `k50_7` | `h45_08_…` |
| `k50_8` | `h45_10_…` |
| `k50_9` bis `k50_16` | `h45_11_…` bis `h45_18_…` |
| `k50_rule_1`, `k50_rule_2` | `h45_rule_1_…`, `h45_rule_2_…` |
| `k51_1` | `scope::f6_…` |
| `k51_2` | `h45_a_watched_folder_whose_path_is_not_valid_unicode_is_not_read` |
| `k52` | `h45_a_new_file_never_takes_over_the_record_of_another_path` |
| `k53_1`, `k53_2` | `h43_3_…` |
| `k53_3` | `h45_07_…` |
| `k53_4` | `h45_a_junction_now_pointing_into_a_watched_folder_loses_its_documents` |
| `k53_5` | `h45_11_…` |
| `k53_6` | `h45_14_…` |
| `k53_7` | `h43_a_folder_made_hidden_and_unreadable_loses_its_documents` |
| `k53_8` | `h45_08_…` |
| `k53_9` | `h43_the_exclusion_of_an_existing_hidden_file_stays` |
| `k54_1`, `k54_2` | `h44_an_indexed_file_now_only_online_is_unchanged_until_it_changes` |
| `k54_3` | dieselbe Testfunktion, Teil „geändert in `Full`“; H führt die Datei als `Failed { Io }`, der Mock hasht sie (Abweichung 11) |
| `k54_4` | `h44_a_failed_or_queued_file_only_available_online_fails_with_io` (Abweichung 11) |

| Test zu Fassung 14 in `kb-core/tests/scope_walk.rs` | Gegenstück (macOS) |
|---|---|
| `k49_mac_1` | `special::h43_mac_1_…` |
| `k49_mac_2` | `special::h43_mac_2_…` |
| `k49_mac_3` | `special::h43_mac_a_folder_renamed_to_a_package_and_back` (Teil „zurück“), `h43_mac_3_…` (Teil „sichtbar“) |
| `k49_mac_4` | `special::h43_mac_a_folder_renamed_to_a_package_and_back`, `h43_mac_3_…` (Ordner mit `UF_HIDDEN`) |
| `k49_mac_5` | keines: Junctions gibt es auf macOS nicht, symbolische Links werden nie betreten (`h45_06_…`) |
| `k49_mac_6` | keines: betrifft nur die Vorgabe des Mocks; die Regel von H je Plattform belegen `h43_1_…` (Windows) und `h43_mac_1_…` |

## Gegenproben (H51)

Jede Gegenprobe bricht eine Regel mit einer Änderung an einer Stelle in `src/` (39, 39b und der zweite Teil von 38b in den Tests, denn die Regel liegt dort). Danach wird der genannte Test rot, und die Quelle wird wieder hergestellt. Alle Gegenproben sind ausgeführt; das Ergebnis steht im Bericht.

| Nr. | Regel | Bruch | Test, der rot wird |
|---|---|---|---|
| 1 | Abkürzung nur bei gleicher Größe und Zeit | Prüfung der Größe in `shortcut` entfernt | `process::h15_unchanged_size_and_time_skip_hashing_otherwise_the_hash_decides` |
| 2 | `Unchanged` nur bei `Indexed` | Abkürzung und Hash-Vergleich auch für nicht `Failed` | `process::h15_unchanged_requires_an_indexed_record` |
| 3 | Fehlen nur wenn gesehen | ein nicht lesbares Verzeichnis hält das Entfernen nicht auf | `scope::h12_documents_below_an_unreadable_subfolder_stay` |
| 4 | Nicht verfügbarer Ordner behält seine Dokumente | Bedingung „überwachter Ordner gelistet“ in `gone` entfernt | `scope::h07_…` (alle drei) |
| 5 | Ausschluss entfernt | Entfernen außerhalb des Umfangs abgeschaltet | `scope::h11_out_of_scope_documents_are_removed_in_every_state` |
| 6 | Verschachtelter Ordner behält seine Dateien | innere überwachte Ordner in Schritt 1 ausgelassen | `scope::h08_a_deregistered_folder_takes_its_documents_but_a_nested_folder_keeps_its_own` |
| 7 | Regel für erneute Versuche | auch Fehler `Io` gelten als nicht zu wiederholen | `process::h21_a_failed_file_is_retried_only_when_changed_after_io_or_when_asked` |
| 8 | Zustand nach Abbruch | Aufräumen nach Abbruch ohne `Index::delete_document` | `cancel::h31_a_cancel_inside_a_component_that_never_returns_ends_the_run_at_once` |
| 9 | Reihenfolge der Schreibvorgänge (F3) | Datensatz `Queued` vor dem Verarbeiten weggelassen | `cancel::h33_a_hard_cut_at_every_write_leaves_no_half_state` |
| 10 | Jede Datei einmal je Lauf | Zusammenfassen gleicher `path_key` im Durchlauf entfernt | `scope::f7_of_two_files_with_the_same_path_key_the_first_byte_wise_is_processed` |
| 11 | Gemeinsame Warteschlange | ein laufender Auftrag wird nie gefunden | `progress::h28_two_runs_at_once_share_the_queue` |
| 12 | Fehlerzuordnung (F2) | Fehler von `Index::add` als Fehler der Datei | `process::h22_errors_of_index_and_store_end_the_call` |
| 13 | H45 (2): Schleife | Regel „Ziel enthält den Ordner der Junction“ entfernt | `special::h45_02_a_junction_to_its_own_ancestor_is_not_entered` |
| 14 | H45 (4): kleinster `path_key` | „erster Fund gewinnt“ | `special::h45_04_of_two_junctions_to_one_target_the_smallest_path_key_wins` |
| 15 | H45 (17): frühere Runden bleiben | Ziele früherer Runden gelten nicht mehr als betreten | `special::h45_17_a_loop_over_three_junctions_reads_everything_once` |
| 16 | F3 beim Aufräumen nach Abbruch (B1) | alte Reihenfolge: erst Index und Inhalt, dann Datensatz `Queued` | `cancel::h33_a_cut_while_cleaning_up_…` und `h33_a_full_disk_while_updating_…` |
| 17 | Art der Junction bei gesperrtem Analysepunkt (B2) | jeder Fehler der Prüfung gilt als symbolischer Link | `special::h45_a_junction_held_open_by_another_handle_keeps_its_documents` |
| 18 | dasselbe, zwei Läufe zugleich (B2) | wie 17 | `special::h45_two_runs_at_once_over_twenty_junctions_remove_nothing` |
| 19 | Erster Abgleich von `watch` mit Schritt 2 (M15) | `drop_exclusions: false` im ersten Abgleich | `watch::h34_the_first_pass_of_watch_drops_stale_exclusions` |
| 20 | Voller Lauf übernimmt kein Ergebnis ohne `Full` (M12) | ein laufender Auftrag gilt immer | `progress::h28_a_full_run_does_not_take_the_outcome_of_a_job_without_full` |
| 21 | Neu angelegter Ordner wird neu überwacht (V6) | Erstellungszeit wird nicht verglichen | `watch::h37_a_folder_deleted_and_created_anew_is_watched_again` |
| 22 | Nur Dateien in Arbeit werden nach Abbruch aufgeräumt (B3) | `queue::drive` fragt wieder zuerst den Auftrag, dann den Abbruch | `cancel::h31_a_cancel_leaves_files_not_yet_begun_…`, `h31_cancelling_watch_leaves_…` |
| 23 | dasselbe (B3) | keine Prüfung des Job-Tokens nach dem Platz, bevor die Datei als in Arbeit gilt | wie 22 |
| 24 | Aufräumen nur bei Datei in Arbeit (N11) | `after_cancel` ohne die Bedingung `touched` | wie 22 |
| 25 | Wiederholung bei Freigabeverletzung (N01) | keine Wiederholung | `special::h45_a_junction_held_open_for_a_moment_is_read_after_a_retry` |
| 26 | Andere Fehler der Prüfung lassen die Art offen (N02) | jeder andere Fehler gilt als Link | `special::h45_a_junction_that_cannot_be_opened_keeps_its_documents` |
| 27 | Übergehen geht vor unbekannter Art (N05) | `Unknown` vor den Übergeh-Regeln | `special::h45_a_hidden_junction_held_open_is_passed_over_first` |
| 28 | Neu eingerichtete Überwachung wird sofort abgeglichen (N09) | kein Abgleich nach dem Neueinrichten | `watch::h37_a_folder_created_anew_with_a_file_is_compared_when_watched_again` |
| 29 | Sechs Versuche bei Freigabeverletzung (N17) | `LINK_ATTEMPTS` 2 statt 6 | `special::h45_a_junction_held_open_for_a_moment_is_read_after_a_retry` |
| 30 | Nach einem Fehler von Speicher oder Index beginnt keine wartende Datei (N5) | alte Reihenfolge: der scheiternde Auftrag räumt erst auf, der Lauf hält danach an (`halt.fail` entfernt) | `process::h22_a_store_or_index_error_leaves_files_that_only_waited_as_they_were` |
| 31 | Auch der Lauf, der am Fehler anhält, endet mit dem Fehler (NB1) | Übernahme des Fehlers aus `Halt` (`or_else` mit `halt.error()`) in `pass.rs` entfernt | `process::h22_two_runs_on_one_failing_job_both_end_with_the_error` |
| 32 | Auch ein Fehler des Index hält den Lauf vor dem Aufräumen an (NB2) | `halt.fail` nur bei `Store` und `StorageFull` | `process::h22_a_store_or_index_error_leaves_files_that_only_waited_as_they_were` |
| 33 | Abgelehnter Datensatz ist ein Fehler der Datei (ADR 0260) | Zweig für `InvalidInput` in `process` greift nicht mehr | `process::h22_a_record_rejected_by_the_store_fails_only_that_file` |
| 34 | Abgelehnte neue Datei behält keinen Datensatz (ADR 0260) | `rejected` entfernt nie | wie 33 |
| 35 | Junction unbekannter Art nimmt an ihrer Runde teil (ADR 0259) | alter Stand: `Unknown` kommt nicht in die Runde | `special::h45_19_a_junction_of_unknown_kind_holds_its_target` |
| 36 | Junction unbekannter Art belegt ihr Ziel (ADR 0259) | Gewinner unbekannter Art belegt nichts | wie 35 (Fall „Ziel darin“) |
| 37 | `watch` liest den Umfang je Durchlauf neu (ADR 0261) | kein `reload` vor dem Abgleich nach F1 und F9 | `watch::h36_a_the_next_run_of_watch_takes_the_changed_exclusions` |
| 37b | dasselbe vor dem Abgleich eines wieder verfügbaren Ordners (ADR 0261, N6-1) | kein `reload` in diesem Zweig | `watch::h36_c_a_folder_available_again_is_read_in_the_new_scope` |
| 38 | Verarbeitung beginnt höchstens 2 s nach der Ruhezeit (ADR 0262, 0285) | Ruhezeit zehnfach | `watch::h38_five_thousand_files_at_once_are_all_read_slow`, nur bei Fremdlast bis 50 % |
| 38b | dasselbe, unabhängig von der Last | wie 38, dazu Schwelle 101 % | wie 38 |
| 39 | Grenze von H46 (ADR 0258) | Grenze 1 ms statt 50 ms | `executor::h46_the_executor_is_never_blocked`, nur bei Fremdlast bis 50 % |
| 39b | dasselbe, unabhängig von der Last | wie 39, dazu Schwelle 101 % | `executor::h46_the_executor_is_never_blocked` |
| 40 | Eingelesene Fassung bleibt, wenn schon `Queued` abgelehnt wird (ADR 0295) | `rejected` entfernt jeden eigenen Datensatz, auch `Indexed` | `process::h22_a_rejected_first_record_of_an_indexed_file_keeps_its_old_version` |
| 41 | Abgelehnter Datensatz entfernt einen alten `Failed` (ADR 0297, B6-1) | `rejected` entfernt nur `Queued` | `process::h22_a_rejected_record_also_removes_an_old_failed_record` |
| 42 | Punktregel (H43-mac) | `hidden` ohne Punkt am Namensanfang | `fs::tests::listing_reads_…`, `special::h43_mac_1_…` |
| 43 | `UF_HIDDEN` (H43-mac) | Kennzeichen nicht ausgewertet | `fs::tests::listing_reads_…`, `special::h43_mac_1_…`, `h43_mac_3_…`, `watch::h43_mac_a_file_made_hidden_…` |
| 44 | Pakete (ADR 0314) | keine Prüfung auf Pakete | `fs::tests::listing_reads_…`, `special::h43_mac_1_…`, `h43_mac_a_folder_renamed_to_a_package_and_back` |
| 45 | Nur Ordner sind Pakete | Endung auch bei Dateien | `fs::tests::listing_reads_…` |
| 46 | dataless wird nicht gelesen (H44-mac) | Kennzeichen und Testhilfe nicht ausgewertet | `special::h44_…` (alle drei) |
| 47 | Kennzeichen `Rescan` (F9-mac) | `Rescan` wird verworfen | `watch::tests::lost_reports_compare_everything_again`, `watch::f9_lost_events_compare_every_folder_at_once` |
| 48 | Wurzel `/Volumes/<Name>` | nur `/` ist Wurzel | `fs::tests::mounted_volumes_name_no_folder` |

## Bekannte Grenzen

- **Restrisiko der Abkürzung:** Wird eine Datei geändert, ohne dass sich Größe oder Änderungszeit ändern, bleibt die alte Fassung im Index, bis ein Lauf mit `Full` sie findet. Das kann etwa passieren, wenn ein Programm die Zeit zurücksetzt. Dateien nur online vergleicht auch `Full` nicht.
- **Grobe Zeitauflösung:** Auf FAT-Laufwerken haben Zeiten 2 s Auflösung und liegen in Ortszeit. Nach einer Zeitumstellung weichen alle Zeiten ab: Jede Datei wird gehasht, der Hash entscheidet richtig, kostet aber Zeit. Eine Änderung innerhalb derselben 2 s mit gleicher Größe übersieht die Abkürzung.
- **Netzlaufwerke ohne Meldungen:** Auf Netzlaufwerken kommen Meldungen der Überwachung unzuverlässig oder gar nicht. Dann findet erst der stündliche Abgleich (ADR 0177) oder ein `sync` die Änderung. Ebenso kann die Überwachung nach dem Ruhezustand still enden. Einen gelöschten und neu angelegten Ordner erkennt `watch` an der Erstellungszeit und überwacht ihn neu; liefert das Dateisystem keine Erstellungszeit, hilft erst das Prüfen alle 60 s (wenn es den Ordner als nicht verfügbar sieht), der stündliche Abgleich oder ein Neustart von `watch`.
- **Überlauf:** Bei sehr vielen Änderungen gehen Meldungen verloren. Meldet die Überwachung das, folgt ein voller Abgleich, sonst erst der stündliche.
- **Nur online:** Eine Datei, die später nur noch online liegt, wird bei gleicher Größe und Zeit auch in `Full` nicht verglichen (Teil f).
- **Zwei Prozesse:** Ein zweiter Prozess auf derselben Bibliothek ist nicht vorgesehen (ADR 0122). Die Warteschlange gilt nur innerhalb eines Ingestors.
- **Kollision:** Eine echte Kollision der Kennung macht die zweite Datei dauerhaft `Failed { InvalidInput }`, bis sie umbenannt wird.
- **Junctions:** siehe „Grenze des Verfahrens“. Die Prüfung der Art öffnet den Analysepunkt kurz ohne Freigabe für andere; ein anderes Programm, das genau in diesem Moment die Junction selbst öffnet (etwa um sie zu löschen), bekommt eine Freigabeverletzung (in der Prüfung 0,23 % der fremden Öffnungen; Lesen und Auflisten durch die Junction nie). Dieser Rest ist angenommen (F13, ADR 0256). Ist die Junction länger als etwa 60 ms von anderer Seite gesperrt, bleiben ihre Dokumente stehen, neue Dateien dahinter kommen erst mit dem nächsten Lauf.
- **Gesperrte Junction mit Geschwistern auf dasselbe Ziel (N1, ADR 0259):** Ist die Junction mit dem kleinsten `path_key` gesperrt, belegt sie ihr Ziel, und keine andere Junction auf dasselbe Ziel oder hinein wird betreten. Neue Dateien im Ziel kommen deshalb erst mit dem Lauf nach der Freigabe; Dopplungen gibt es nicht mehr. Lässt sich auch das Ziel nicht auflösen, belegt die gesperrte Junction nichts, und die nächste Junction zum selben Ziel wird betreten wie vor ADR 0259 (Dopplung bis zur Freigabe).
- **macOS** (ADR 0300): versteckt, Pakete und dataless wie oben; die Überwachung läuft über FSEvents (`notify`, Feature `macos_fsevent`). Junctions gibt es nicht, symbolische Links werden wie überall übersprungen. Netzfreigaben unter `/Volumes` (SMB, NFS) erkennt H nicht als Netzpfad; dort können Meldungen fehlen, dann hilft der stündliche Abgleich. Der Stamm eines eingehängten Volumes (`/Volumes/<Name>`) gilt wie `/` als Wurzel (`fs::is_volume_root`, wie `MockFiles`); auf macOS wirkt das nur bei Zielen von Junctions und ist damit vorsorglich. Paketerkennung und iCloud: siehe „Übersprungene und nicht gelesene Dateien“.
- **Linux** (nur Hinweis): kein Ziel; Punktregel und Pakete wie macOS, keine Kennzeichen, die Überwachung über inotify ist nicht getestet.

## Tests

```text
cargo test -p kb-ingest
cargo test -p kb-ingest --test executor -- --ignored --nocapture   # H56-Messwerte
```

**Zeitprüfungen unter Fremdlast (ADR 0258, 0294, 0297):** Die Tests zu H36 (a, b und c), H39, H46 und der Test mit 5.000 Dateien (H38) messen über `common::TimeChecks` während ihrer Messung die Auslastung des Rechners durch andere Prozesse. Für H38 gilt die Regel nach ADR 0294, für die Grenze von 1 s in H39 nach ADR 0297.

- **Messung:** über die Zähler des Prozessors (`Win32_PerfRawData_PerfOS_Processor`, `_Total`), abzüglich der Rechenzeit des eigenen Testprozesses geteilt durch die Zahl der logischen Prozessoren.
- **Bis 50 %** gelten die Zeitgrenzen: H46 50 ms (außerhalb von Windows höchstens das Doppelte der zuerst gemessenen Lücke ohne Arbeit, mindestens 50 ms; ADR 0317); H36 und H39 15 s je Schritt; H39 1 s vom Abbruch bis zum Ende (ADR 0297); H38 2 s vom Ende der Ruhezeit bis zum Beginn der Verarbeitung (ADR 0294). Lässt sich die Last nicht messen, gelten die Grenzen ebenfalls.
- **Darüber** prüft der Test nur das Verhalten und schreibt „time check left out, load of other processes … %“ mit den gemessenen Zeiten in die Ausgabe (mit `--nocapture` sichtbar).
- **Obergrenze gegen Hängen:** Die Tests zu H36 und H39 warten auf ein Ereignis höchstens 120 s (`common::HANG`), der Test zu H38 auf alle 5.000 Dateien höchstens 180 s. Danach werden sie rot.

Die Tests legen Testordner unter dem Temp-Ordner an und entfernen sie auch bei Fehlschlag. Rechte, die sie entziehen, stellen sie dabei wieder her. Sie setzen Attribute über `attrib` (macOS: Kennzeichen über `chflags -h`), entziehen Rechte über `icacls` (macOS: `chmod`) und legen Junctions über das Crate `junction` an. Symbolische Links brauchen den Entwicklermodus oder Adminrechte.
