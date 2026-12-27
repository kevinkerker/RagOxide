# Checkliste des Inhabers: Mac-Release von Hand

- **Zweck:** die Prüfpunkte des Mac-Release, die eine Person am Bildschirm brauchen (ADR 0323). In der Tart-VM (B14) und für die Prüfer sind sie NICHT TESTBAR oder MANUELL.
- **Quellen:** `docs/pruefung/mac-smoke-b14.md` (14 MANUELL, NICHT TESTBAR mit Person), `docs/pruefung/app.md` (Abschnitt „Nicht geprüft (für den Inhaber von Hand)“ der Nacharbeit B13), `docs/pruefung/messung-b17-m6.md` (Suche über die Oberfläche, Befund B1), `docs/pruefung/app-mcp.md`, `docs/pruefung/mac-nachpruefung-c.md` und `ui-webkit.md` (Sichtung in der Desktop-App), `docs/abnahme-app.md` (Fassungen `-mac`), `docs/mac-release-plan.md` (B15, B18, O46-mac).
- **Weiterverwendung:** Der Prüfer übernimmt die Ergebnisse in die Nachprüfung des App-Pakets (B18) und in die Abnahme nach O46-mac.

## Voraussetzungen

| Was | Wert |
|---|---|
| DMG | `~/ragoxide-mess/checkliste/RagOxide_0.1.0_aarch64.dmg`, gebaut aus `main` mit `app/bundle/build-macos.sh` am 2026-12-27; Quarantäne-Kennzeichen vom Projektleiter nachgestellt (siehe „Vor dem Start“, Punkt 1) |
| Commit von `main` | `7b1156b` (enthält B1/App Nap, ADR 0324, Pause nach ADR 0326/0327, Fortschritt nach ADR 0328, Icon nach ADR 0329, feste Fortschrittszeile nach ADR 0331, `min_relevance` 0,002 nach ADR 0332); bis Punkt 5 lief der erste Durchgang mit `d87ce6f`, danach `acd44bf` |
| SHA-256 des DMG | `d752f6796a21d00b7f7f26662dd27dcefa3343bae31d726414f0ccfac19c86e7` |
| Offline-Paket | `~/ragoxide-mess/checkliste/offline-paket`: Modelle nach `models.toml` (`<id>/<datei>`) mit Grundausstattung, Parser-Modellen und allen drei Stufen (16 GB, alle 20 Dateien gegen die SHA-256 aus `models.toml` geprüft) |
| Testordner | `~/ragoxide-mess/checkliste/testordner`: vier Dateien aus `corpus/documents/`: `de-wikipedia-bundestagswahl-2025-rev-271660576.html`, `de-grundgesetz-bundestag-gesetze-77abca2.md`, `en-docling-powerpoint-sample.pptx`, `en-doclaynet-nyse-hni-2003-p48.pdf` |
| Ordner für Bildschirmfotos | `~/ragoxide-mess/checkliste/fotos` (Fotos mit ⇧⌘4 oder ⇧⌘5, Dateiname wie in den Punkten angegeben) |

Vor dem Start:

1. **Quarantäne:** Gatekeeper greift nur bei einem DMG mit Quarantäne-Kennzeichen. `xattr -l ~/ragoxide-mess/checkliste/RagOxide_0.1.0_aarch64.dmg` muss `com.apple.quarantine` zeigen. Ein lokal gebautes DMG hat keins. Dann lädt man es per Safari, oder der Projektleiter setzt es vor der Übergabe: `xattr -w com.apple.quarantine "0083;$(printf %x $(date +%s));Safari;$(uuidgen)" ~/ragoxide-mess/checkliste/RagOxide_0.1.0_aarch64.dmg`. O31-mac verlangt eigentlich den Download mit dem Browser aus dem CI-Artefakt. Bei nachgestelltem Kennzeichen vermerkt der Prüfer das.
2. **Keine andere RagOxide:** Keine andere Sitzung und kein Agent startet in dieser Zeit eine RagOxide (gleiche Kennung, gleicher Datenordner, F-O15). `pgrep -fl 'RagOxide.app/Contents|MacOS/ragoxide'` ist leer, unter `/Applications` liegt keine `RagOxide.app`.
3. **Frischer Datenordner:** Vorhandene Daten beiseitelegen, damit die Einrichtung erscheint:
   ```zsh
   cd ~/Library/Application\ Support && [[ -d dev.kerker.ragoxide ]] && mv dev.kerker.ragoxide dev.kerker.ragoxide.vor-checkliste
   ```
   Nach Punkt 15 wieder zurückbenennen.
4. Stoppuhr bereitlegen (Handy genügt), Aktivitätsanzeige offen lassen.

**Dauer:** 20 bis 30 Minuten ohne Einlesen und Downloads. Dazu kommen das Einlesen des Testordners (einige Minuten) und die 6 Minuten Leerlauf in Punkt 11. Die Punkte 9 und 10 laufen während dieses Leerlaufs. Punkt 13 (echtes Abmelden) beendet alle Programme der Sitzung.

**Befund B1:** Die Suche war im Hintergrund durch App Nap langsam; behoben mit ADR 0324 (gemessen: erste Suche nach dem Entladen 2,1 s, warm 1,5 s). Punkt 11 prüft das von Hand.

**Rückmeldung:** In dieser Datei je Punkt das Feld „Ergebnis“ füllen (`OK` oder `Abweichung: …` mit Wortlaut, Messwert oder Dateiname des Fotos). Datei und Fotoordner an den Projektleiter geben, oder kurz im Chat melden: `Punkt <n>: OK` bzw. `Punkt <n>: Abweichung: …`. Der Prüfer übernimmt das als PASS/FAIL in den Bericht.

---

## 1. DMG öffnen und App nach „Programme“ ziehen

- **Tun:** `~/ragoxide-mess/checkliste/RagOxide_0.1.0_aarch64.dmg` im Finder doppelklicken. Den Inhalt ansehen, Foto `01-dmg-fenster`. `RagOxide` auf den Verweis `Applications` ziehen. Meldungen des Finders notieren.
- **Erwartet:** Das Fenster zeigt `RagOxide.app`, den Verweis `Applications`, `LICENSE.md` und `THIRD-PARTY-NOTICES.txt`. Die App wird kopiert, ohne Admin-Kennwort und ohne Fehlermeldung.
- **Kriterien:** O21-mac (Hineinziehen im Finder), O38-mac (DMG öffnen, Hineinziehen, Foto), F-O12-mac/O33-mac (Dateien im DMG, nur Sicht)
- **Ergebnis:**

## 2. Erster Start mit Gatekeeper

- **Tun:** `sw_vers -productVersion` notieren. In „Programme“ `RagOxide` doppelklicken. Die Warnung abschreiben, Foto `02-gatekeeper-warnung`. Dann den Weg aus `README.md` gehen. Ab macOS 15: Meldung mit „Fertig“ schließen, Systemeinstellungen → „Datenschutz & Sicherheit“ → unten bei „RagOxide wurde blockiert …“ auf „Dennoch öffnen“ klicken und mit dem Kennwort bestätigen. Weitere Dialoge im Wortlaut notieren, Foto `03-gatekeeper-weg`. Danach im Terminal: `spctl --assess --verbose /Applications/RagOxide.app; xattr -l /Applications/RagOxide.app`.
- **Erwartet:** Der erste Start ist blockiert, mit einer Warnung (nicht überprüfter Entwickler bzw. App kann nicht geöffnet werden). Der Weg aus dem README öffnet die App, und das Fenster erscheint. `spctl` lehnt ab („rejected“), die App trägt die Quarantäne.
- **Kriterien:** O31-mac (Wortlaut, „Dennoch öffnen“, Fassung von macOS, `spctl`), O21-mac (Start nach dem Hinweis), O43-mac/B15 (Weg im README stimmt), O46-mac
- **Ergebnis:**

## 3. Einrichtung sichtbar, zweiter Start ohne Rückfrage

- **Tun:** Das Fenster ansehen, Foto `04-start`. In der Aktivitätsanzeige den Wert „Speicher“ des Prozesses `RagOxide` notieren (Ausgangswert ohne Modelle). Mit ⌘Q beenden und aus dem Dock oder Launchpad wieder starten.
- **Erwartet:** Die Einrichtung erscheint („Schritt 1 von …“), ohne Fehlermeldung. Der zweite Start kommt ohne Rückfrage von Gatekeeper. Die App läuft als normaler Benutzer.
- **Kriterien:** O38-mac (Einrichtung zeigt sich), O31-mac (danach ohne Rückfrage), O21-mac, Ausgangswert für Punkt 11 (O19-mac (a), B1)
- **Ergebnis:**

## 4. Grundausstattung aus dem Offline-Paket

- **Tun:** Die Einrichtung durchgehen. Der Rechner-Schritt zeigt die Stufe des Rechners. Im Schritt „Modelle“ auf „Offline-Paket wählen …“ klicken und im Ordnerdialog `~/ragoxide-mess/checkliste/offline-paket` wählen. Foto `05-offline-paket` während der Kopie, Foto `06-nach-grundausstattung` am Ende.
- **Erwartet:** Ein nativer Ordnerdialog von macOS öffnet sich. Die Kopie zeigt Fortschritt und endet ohne „Übernahme unterbrochen“. Die Grundausstattung (Stufe „Schnell“) steht als vorhanden da, bei vollem Paket auch „Ausgewogen“ und „Gründlich“. Die Einrichtung ist abgeschlossen, Fragen sind freigegeben.
- **Kriterien:** O38-mac (ab „Grundausstattung übernehmen“, Offline-Paket über die Einrichtung, Grundausstattung vollständig)
- **Ergebnis:**

## 5. Ordner hinzufügen und einlesen

- **Tun:** „Bibliothek“ öffnen und einen Ordner hinzufügen: `~/ragoxide-mess/checkliste/testordner` im Ordnerdialog wählen. Warten, bis die Statusleiste „Bibliothek aktuell · 4 Dokumente“ zeigt. Foto `07-bibliothek`. Ein Dokument in der Bibliothek öffnen und durch die Liste scrollen (Touchpad).
- **Erwartet:** Ein nativer Ordnerdialog. Fortschritt „Liest ein: n von 4 Dateien“, danach 4 Dokumente ohne Fehler. Die Liste lässt sich bedienen, die Darstellung ist sauber (keine abgeschnittenen Texte, Scrollen ohne Springen).
- **Kriterien:** L41-mac (Sichtung mit nativem Ordnerdialog), O38-mac (Bibliothek bedienbar, [Stufe 2] einlesen)
- **Ergebnis:**

## 6. Einstellungen und Sprache des Menüs

- **Tun:** „Einstellungen“ öffnen, Foto `08-einstellungen`. Die Sprache auf Englisch stellen, dann die Menüleiste ansehen (App-Menü, „Edit“, „Window“). Zurück auf Deutsch stellen und die Menüleiste noch einmal ansehen.
- **Erwartet:** Die Einstellungen lassen sich ändern, die Oberfläche wechselt sofort die Sprache. Das Menü heißt auf Deutsch „Über RagOxide“, „RagOxide beenden ⌘Q“, „Bearbeiten“ (Widerrufen, Wiederholen, Ausschneiden, Kopieren, Einsetzen, Alles auswählen), „Fenster“. Nach der Umstellung ist es englisch, danach wieder deutsch.
- **Kriterien:** O38-mac (Einstellungen bedienbar), O53-mac (Menü, Texte nach Sprache)
- **Ergebnis:**

## 7. Fragen in den drei Stufen, Zitate, PDF-Ansicht

- **Tun:**
  1. „Neuer Chat“, Stufe „Schnell“. Frage: „Welchen Zweitstimmenanteil holte die Linke 2025 in Berlin?“ Stoppuhr ab Absenden: Zeit bis zur Quellenliste (**T1**) und bis zum ersten Wort notieren. Ein Zitat anklicken.
  2. Gleich danach eine zweite Frage in „Schnell“: „Ab welchem Alter ist man nach dem Grundgesetz wahlberechtigt?“ Zeit bis zur Quellenliste (**T2**, warm).
  3. Stufe „Ausgewogen“. Frage: „What share of its pre-tax profit did HNI pay in income taxes in 2001?“ Das Zitat anklicken, das ins PDF führt. Foto `09-pdf-ansicht`.
  4. Stufe „Gründlich“. Frage: „What do the presenter notes of the last slide say?“ Foto `10-chat` mit Antwort und Belegspalte.
- **Erwartet:** (1) Antwort 19,9 % (Erststimmen 21,8 %) mit Zitat, das Zitat öffnet die Tabelle an der Fundstelle. (2) Art. 38: mit vollendetem 18. Lebensjahr. T2 liegt bei wenigen Sekunden (B17 über MCP: 1,5 s), beide Zeiten unter 10 s (ADR 0078). (3) Effektiver Steuersatz 36,0 %. Die PDF-Ansicht zeigt Seite und Tabelle mit Markierung, ohne leere Seite oder Fehlermeldung. (4) „Final notes on the third slide. Second line of notes.“ Die Wartehinweise der Stufen passen zu dem, was man sieht. Fehlt eine Stufe im Paket, erscheint ein Download-Dialog. Dann läuft der Download, und die Zeit zählt nicht zu dieser Checkliste.
- **Kriterien:** O38-mac ([Stufe 2] Frage, Zitat), KC68-mac (Sichtung Chat mit Fotos), M60-mac (PDF-Ansicht in der Desktop-App), B17 „Suche über die Oberfläche“ (O48-mac warm, O19-mac (c)/(d)/(e) als Sichtwerte)
- **Ergebnis:** T1 = … s, T2 = … s, erstes Wort Schnell = … s;

## 8. Beenden während einer laufenden Antwort

- **Tun:** Eine Frage in „Gründlich“ stellen („Fasse den Text des Grundgesetzes zu Wahlen zusammen.“). Während der Text entsteht ⌘Q drücken. Mit der Stoppuhr messen, bis das Fenster weg ist. Im Terminal: `pgrep -fl 'RagOxide.app/Contents'`. App neu starten und den Chat öffnen. Danach in „Schnell“ eine Frage stellen, die die Modelle wieder lädt: „Welchen Zweitstimmenanteil holte die Linke 2025 in Berlin?“ **Uhrzeit notieren**, sobald die Quellenliste da ist, und „Speicher“ von `RagOxide` in der Aktivitätsanzeige notieren (mit geladenen Modellen).
- **Erwartet:** Die App ist in höchstens 5 s weg. Das Fenster darf bis dahin stehen (H15). `pgrep` ist leer, also kein `llama-server`, kein `kb-parse-worker`, kein `kb-llm-watchdog`. Nach dem Neustart steht die Antwort als abgebrochen mit dem Text bis dahin. Chats, Bibliothek und Einstellungen sind unverändert.
- **Kriterien:** O16-mac (⌘Q in der Lage mit laufender Antwort, [Stufe 2]), F-O9-mac, F-O10-mac (keine Kindprozesse), O38-mac (beenden und wieder öffnen, Chat und Bibliothek erhalten)
- **Ergebnis:** Zeit bis weg = … s, Uhrzeit letzte Suche = …, Speicher geladen = … MB;

> Ab hier **keine Frage und keine Suche** stellen, bis Punkt 11 sagt, dass 6 Minuten vorbei sind. Die letzte Frage aus Punkt 8 (nach dem Neustart) zählt als letzte Suche. Punkte 9 und 10 brauchen keine Suche.

## 9. Tastenkürzel ⌘C, ⌘V, ⌘X, ⌘A, ⌘Z

- **Tun:** In einer Antwort Text markieren, ⌘C. Ins Eingabefeld klicken, ⌘V (nicht absenden). Im Feld ⌘A, dann ⌘X, dann ⌘Z. In einem Dokument der Bibliothek oder der Belegspalte Text markieren, ⌘C, in TextEdit einsetzen. Eingabefeld leeren.
- **Erwartet:** Jedes Kürzel wirkt wie in jeder Mac-App: Kopieren, Einsetzen, Alles auswählen, Ausschneiden und Widerrufen. Die Einträge im Menü „Bearbeiten“ blinken beim Kürzel kurz auf. Es wird keine Frage abgeschickt.
- **Kriterien:** O53-mac (Wirkung in Eingabefeld, Antwort und Dokument)
- **Ergebnis:**

## 10. Zweiter Start holt das Fenster nach vorn

- **Tun:** Das Fenster mit dem gelben Knopf ins Dock legen. In „Programme“ `RagOxide` doppelklicken. Danach im Terminal `open -n /Applications/RagOxide.app` und `pgrep -fl MacOS/ragoxide`.
- **Erwartet:** Beide Male kommt das vorhandene Fenster nach vorn, auch aus dem Dock. Es gibt kein zweites Fenster und keine Fehlermeldung. `pgrep` zeigt genau einen Prozess `ragoxide`.
- **Kriterien:** O15-mac (Fenster nach vorn, auch minimiert)
- **Ergebnis:**

## 11. Suche nach dem Entladen (Befund B1)

- **Tun:** Frühestens 6 Minuten nach der letzten Suche (Uhrzeit aus Punkt 8): „Speicher“ von `RagOxide` in der Aktivitätsanzeige notieren. Dann im selben oder einem neuen Chat in „Schnell“ fragen: „An welchem Tag fand die Bundestagswahl 2025 statt?“ Zeit bis zur Quellenliste: **T3** (erste Suche nach dem Entladen). Gleich danach noch eine Frage: „Welche Partei wurde 2025 stärkste Kraft?“ Zeit: **T4** (warm nach dem Entladen).
- **Erwartet:** Der Speicher nach 6 Minuten liegt deutlich unter dem Wert mit geladenen Modellen aus Punkt 8 (Embedder und Reranker belegen rund 1,2 GB) und nahe am Ausgangswert aus Punkt 3. T3 enthält das Neuladen (laut README rund 4 bis 8 s) und bleibt unter 10 s. T4 liegt wieder bei T2 aus Punkt 7. **Abweichung (B1 nicht behoben):** T4 deutlich über T2, B17 maß 12 bis 16 s warm und 20,5 s für die erste Suche. Oder der Speicher bleibt hoch, B17 maß 583 bis 838 MB statt 193 MB.
- **Kriterien:** O48-mac (Wartezeit warm und nach dem Entladen, über die Oberfläche), O19-mac (f) als Sichtwert, F-O19/F-O3 (Entladen und Neuladen), Befund B1
- **Ergebnis:** Speicher nach Leerlauf = … MB, T3 = … s, T4 = … s;

## 12. MCP einschalten, Client anbinden, wieder ausschalten

Die Einstellungsseite mit dem Schalter kommt erst mit Phase 2 (ADR 0322). Bis dahin schaltet die Datei `mcp.json`.

- **Tun:**
  1. App mit ⌘Q beenden. Im Terminal:
     ```zsh
     d=~/Library/Application\ Support/dev.kerker.ragoxide
     print '{"enabled":true}' > "$d/mcp.json"
     ```
     App starten, dann `ls -la "$d/mcp"`.
  2. Einen MCP-Client anbinden, mit stdio-Server `/Applications/RagOxide.app/Contents/MacOS/ragoxide-mcp`. Ohne eigenen Client: `npx @modelcontextprotocol/inspector /Applications/RagOxide.app/Contents/MacOS/ragoxide-mcp`. Werkzeuge listen. `search` mit „Wahlalter Grundgesetz“ aufrufen, `list_documents`, `get_document` für ein gelistetes Dokument, `ask` mit `level` `fast` und derselben Frage. Eine Ressource lesen. Version des Clients notieren, Foto `11-mcp-client`.
  3. App beenden, `print '{"enabled":false}' > "$d/mcp.json"`, App starten, im Client noch einmal `search` aufrufen. Danach `ls -la "$d/mcp"`.
- **Erwartet:** (1) Im Ordner `mcp` mit `drwx------` liegt `mcp.sock` mit `srw-------`, beide gehören dem eigenen Benutzer. (2) Vier Werkzeuge (`search`, `ask`, `get_document`, `list_documents`). `search` liefert Treffer aus dem Grundgesetz, `ask` eine Antwort mit Quelle, beides ohne absolute Pfade. Die Oberfläche der App bleibt dabei bedienbar. (3) `search` ergibt den Fehler `unavailable`, und `mcp.sock` ist weg.
- **Kriterien:** O52 und F-O22 (Schalter über die Datei, Kanal auf und zu, Wert nach Neustart), J21-mac (Rechte mit `ls -la`), J38 (Vorprobe mit dem Inspector, Abnahme erst in Phase 2)
- **Ergebnis:** Client und Version: …;

## 13. Beenden auf allen Wegen, echtes Abmelden

- **Tun:** Nach jedem Weg `pgrep -fl 'RagOxide.app/Contents'` ausführen und die App wieder starten:
  1. Menü „RagOxide“ → „RagOxide beenden“.
  2. Rechtsklick auf das Symbol im Dock → „Beenden“.
  3. Letztes Fenster mit dem roten Knopf schließen. Nach dem Neustart dasselbe mit ⌘W.
  4. Bei laufender App: Apple-Menü → „Abmelden“ (alle anderen Programme der Sitzung enden mit). Wieder anmelden, App starten.

  Am Ende `grep -E 'shutdown done|exit requested' ~/Library/Application\ Support/dev.kerker.ragoxide/logs/ragoxide.log | tail -8`.
- **Erwartet:** Jeder Weg beendet die App in höchstens 5 s, `pgrep` ist leer. Beim Abmelden erscheint kein Hinweis „RagOxide hat das Abmelden verhindert“. Nach dem Anmelden startet die App ohne Fehler- oder Rollback-Meldung, und die Daten sind da. Im Protokoll steht je Weg `shutdown done`, beim Schließen des Fensters zusätzlich `exit requested, code None`.
- **Kriterien:** O16-mac (Menü, Dock, letztes Fenster, ⌘W; ADR 0310), O17-mac (echtes Abmelden), F-O9-mac
- **Ergebnis:**

## 14. Aktualisieren bei laufender App

- **Tun:** App läuft. Das DMG öffnen und `RagOxide` noch einmal auf `Applications` ziehen. Den Dialog des Finders im Wortlaut notieren. Dann je nach Dialog beenden lassen oder selbst mit ⌘Q beenden und „Ersetzen“ wählen. App starten, auf eine Rückfrage von Gatekeeper achten, Foto `12-nach-aktualisieren`.
- **Erwartet:** macOS bittet, die laufende App zu beenden, oder meldet, dass sie in Benutzung ist. Das genaue Verhalten geht in den Bericht. Nach dem Ersetzen sind Chats, Bibliothek (4 Dokumente), Einstellungen und Modelle erhalten. Fragt Gatekeeper erneut, öffnet der Weg aus Punkt 2 die App (so steht es im README unter „Aktualisieren“).
- **Kriterien:** O26-mac (Verhalten bei laufender App, Daten mit echten Chats und Bibliothek), O43-mac (Handbuch „Aktualisieren“ stimmt)
- **Ergebnis:**

## 15. Entfernen und Reste

- **Tun:** App mit ⌘Q beenden und `RagOxide` aus „Programme“ in den Papierkorb legen. `pgrep -fl 'RagOxide.app/Contents'` und `ls ~/Library/Application\ Support/dev.kerker.ragoxide`. Dann die Daten so löschen, wie es das Handbuch sagt (`app/README.md`, „Entfernen“):
  ```zsh
  rm -rf ~/Library/Application\ Support/dev.kerker.ragoxide ~/Library/WebKit/dev.kerker.ragoxide ~/Library/Caches/dev.kerker.ragoxide
  ls -d ~/Library/*/dev.kerker.ragoxide* ~/Library/*/*ragoxide* "$TMPDIR"*ragoxide* /tmp/dev_kerker_ragoxide_si.sock 2>/dev/null
  ```
  Danach den eigenen Datenordner zurückbenennen: `cd ~/Library/Application\ Support && mv dev.kerker.ragoxide.vor-checkliste dev.kerker.ragoxide`. Papierkorb nach Belieben leeren.
- **Erwartet:** Nach dem Papierkorb läuft kein Prozess, und der Datenordner ist noch da (Modelle, `library.sqlite`, `index/`, `logs/`). Nach dem Löschen zeigt `ls` nur noch Reste, die das Handbuch nicht nennt. Jeden Treffer notieren, ebenso den Socket der Einzelinstanz. Erwartet ist: keiner.
- **Kriterien:** O28-mac (Papierkorb entfernt das Programm, Daten bleiben, README zum Löschen), O11-mac (nach dem Beenden nichts im Temp-Ordner, Orte der WKWebView), O43-mac (Handbuch „Entfernen“ vollständig)
- **Ergebnis:**

---

## Bewusst nicht aufgenommen

| Prüfpunkt (Quelle) | Grund |
|---|---|
| O27-mac: Wortlaut des Dialogs beim Zurückgehen, Ausgangscode 13, Foto `zurueck-meldung` (B14) | Braucht eine ältere App über einer neueren Datenbank. Mit einem einzigen DMG geht das nur über eine manipulierte Datenbank im echten Datenordner. Der automatische Teil ist in B14 PASS. |
| O27-mac [Stufe 2]: Index im neueren Format (B14) | Es gibt keine Fassung mit neuerem Indexformat. |
| F-O5-mac: Startdialog, Sprache und Ausgangscode 18 (app.md, B13) | Braucht ein manipuliertes HOME mit Datenordner über 183 Zeichen. Die Meldung im Protokoll ist PASS (P04). |
| O38-mac: Benutzer mit Umlaut und Leerzeichen; O21-mac: Standardbenutzer ohne Admin-Rechte (B14) | Braucht ein neues Benutzerkonto, also eine Systemänderung, und kostet allein 20 Minuten. Bei Bedarf als eigener Lauf mit den Punkten 1 bis 5. |
| O25-mac, O38-mac auf macOS 14 (B14) | Kein Gerät mit macOS 14. Geht ohne Person in der VM (`macos-sonoma-vanilla`). |
| O35-mac: Einrichtung im Netzmitschnitt (B14) | Braucht den Sampler mit `lsof` je Sekunde neben der Bedienung. Das ist ein Lauf von `smoke-macos.sh` mit Person in der VM, keine Sichtprüfung. |
| O18-mac: `kill -9` mit Server und Worker (app.md, B13) | Braucht keine Person. Gehört mit Modellen zu `app/scripts/check-lifecycle-macos.sh`. |
| O16-mac: Download setzt nach dem Beenden fort (app.md, B13) | Nur prüfbar, wenn ein Download läuft. Fehlt eine Stufe im Offline-Paket (Punkt 7), kann man während des Downloads ⌘Q drücken und nach dem Neustart das Fortsetzen ansehen. Dann unter Punkt 8 vermerken. |
| J39: echter MCP-Client mit lokalem Modell, J21-mac mit zweitem Konto (app-mcp.md) | Phase 2 (ADR 0213) bzw. zweites Benutzerkonto. Punkt 12 ist nur die Vorprobe. |
