# Smoke-Test macOS (B14, F-O13-mac)

Smoke-Test des DMG in einer frischen macOS-VM mit Tart (ADR 0307). Drei Skripte, keine Pfade des Rechners im Repo:

| Skript | läuft auf | Aufgabe |
|---|---|---|
| `prepare-host.sh` | Rechner | füllt den Freigabeordner: `dmg/old.dmg`, `dmg/new.dmg`, Modellpaket `models/<id>/<pfad>` mit `SHA256SUMS`, Kopie von `smoke-macos.sh`, `MANIFEST.txt` |
| `smoke-macos.sh` | VM | die Schritte mit Protokoll (`protocol.md`, je Prüfung PASS, FAIL, MANUELL, NICHT TESTBAR oder INFO), Bildschirmfotos, Netzmitschnitt |
| `run-in-tart.sh` | Rechner | Klon der Basis-VM, ohne Fenster starten, Ordner teilen, Netz an oder aus, Smoke-Test ohne Person, Klon löschen |

## Schritte von `smoke-macos.sh`

| Schritt | Kriterien | prüft das Skript | braucht eine Person |
|---|---|---|---|
| `env` | F-O13-mac | Fassung, Benutzer, Netz wie erwartet an oder aus (`curl` auf huggingface.co und github.com), keine App, kein Datenordner, kein Prozess | – |
| `install` | O21-mac, O38-mac | Quarantäne des DMG (`xattr`), Inhalt (App, Verweis `/Applications`, `LICENSE.md`, Hinweisdatei), `arm64` (mit `file`; `lipo` fehlt ohne Command Line Tools), `codesign --verify --deep --strict` und `Signature=adhoc`, App nach `/Applications` (`ditto` wie Finder, oder `--install-by finder`) | Hineinziehen im Finder (Option) |
| `gatekeeper` | O31-mac | Quarantäne auf der App, `spctl --assess --verbose` lehnt ab, `syspolicy_check distribution`, erster Start blockiert, zweiter Start nach dem Weg ohne Rückfrage | Wortlaut der Meldung, „Öffnen“ bzw. „Dennoch öffnen“ |
| `start` | O38-mac, O21-mac | Start bis „ready after“ im Protokoll der App, Prozess als normaler Benutzer | Einrichtung sichtbar, Bibliothek und Einstellungen bedienbar |
| `programs` | O25-mac | `llama-server --version` (Build 12359), `kb-parse-worker` (Hinweis zum Aufruf), `kb-llm-watchdog` mit `llama-server --version` | – |
| `models` | O38-mac ab „Grundausstattung“ | Modellpaket in den Datenordner (`--models-by prefill`) oder über die Einrichtung (`dialog`), SHA-256 gegen `SHA256SUMS` | Grundausstattung vollständig; Einlesen, Frage, Zitat |
| `restart` | O38-mac | Beenden (wie ⌘Q), wieder öffnen ohne Startfehler, Daten gleich (Modelle mit SHA-256, Zeilen je Tabelle, Index) | Chats und Bibliothek erhalten |
| `update` | O26-mac | neuere App ersetzt die alte, Version in `Info.plist`, Daten erhalten wie oben | Verhalten bei laufender App (`--install-by finder`) |
| `downgrade` | O27-mac | neuere Datenbank (nachgestellt mit `user_version` 999 oder echt), ältere App: „start failed: DatabaseNewer“, Datenordner unverändert (SHA-256 ohne `logs/`), danach weiter mit der neueren | Wortlaut der Meldung; Ausgangscode 13 nur, wenn jemand die Meldung schließt |
| `remove` | O28-mac | App in den Papierkorb, kein Prozess, Daten bleiben unverändert; mit `--purge` die Daten wie im Handbuch löschen | – |
| `net` | O35-mac | `lsof -nP -i` je Sekunde für die Prozesse der App und der WKWebView in den Abschnitten Start, Einrichtung, Leerlauf (`--idle`, 600 s) und Beenden; Prozesse der App nur `127.0.0.1`, beim Download (`--download`) nur Hugging Face und GitHub; Ziele der WKWebView als Liste | Einrichtung durchgehen |

Ohne Person (`--batch`) stehen die Fragen als MANUELL im Protokoll. `--clear-quarantine` ersetzt die App nach den Prüfungen von Gatekeeper durch eine Kopie ohne Kennzeichen und startet `syspolicyd` neu (siehe unten), damit die übrigen Schritte die App starten können; spätere Kopien aus dem DMG bekommen dann kein Kennzeichen. `--simulate-quarantine` setzt das Kennzeichen auf Kopien der DMGs wie Safari nach einem Download; die Probe gilt dann nicht für O31-mac (F-O13-mac verlangt den Download mit einem Browser). `--dry-run` prüft nur Argumente und Freigabe. Alle Optionen: `smoke-macos.sh --help`.

Lokaler Probelauf auf dem Rechner (`--apps` und `--home` in einem leeren Ordner, `--batch --no-shots`, ohne den Schritt `gatekeeper`): Das Skript beendet und startet nur die Kopie unter `--apps` (Aufforderung zum Beenden und `kill` per PID dieser Kopie) und bricht ab, wenn schon eine RagOxide läuft, weil beide denselben Socket der Einzelinstanz in `/tmp` nutzen. Die WKWebView schreibt trotzdem unter das echte HOME (`~/Library/WebKit/dev.kerker.ragoxide`, `~/Library/Caches/dev.kerker.ragoxide`). Mit Quarantäne (Schritt `gatekeeper`) nur in der VM laufen lassen: Der Dialog von Gatekeeper erschiene sonst auf dem Rechner.

Test von `prepare-host.sh` ohne echten Bau: `test-prepare-host.sh` baut eine kleine ad hoc signierte App im DMG und prüft, dass nach einem Lauf und nach einem Fehler nichts in `TMPDIR` bleibt (läuft in der CI).

Ohne zweite echte Fassung leitet `prepare-host.sh` aus dem geprüften DMG eine „neuere“ ab (nur `CFBundleShortVersionString` +0.0.1, ad hoc neu signiert): Aktualisieren und Zurück prüfen damit Ersetzen und Daten, keine Umstellung der Datenbank. Das Modellpaket entsteht aus `--models` (Ordner im Aufbau des Offline-Pakets) und `--release-assets` (Dateien des Release `models-1`, zugeordnet über `asset` in `models.toml`); übernommen wird nur, was in Größe und SHA-256 zu `models.toml` passt.

## Anleitung: VM mit Tart

Einmalig (Rechner mit Apple Silicon, rund 30 GB frei):

```sh
brew install openai/tools/tart     # cirruslabs/cli/tart ist dorthin umgezogen; vorher brew trust --formula openai/tools/tart openai/tools/softnet
tart clone ghcr.io/cirruslabs/macos-tahoe-vanilla:latest ragoxide-base    # macOS 26, rund 24 GB
tart clone ghcr.io/cirruslabs/macos-sonoma-vanilla:latest ragoxide-base-14 # macOS 14 = Mindestversion (ADR 0308)
```

Die Images „vanilla“ von Cirrus Labs haben kein Xcode und kein Homebrew, Benutzer `admin`, Kennwort `admin`, automatische Anmeldung und SSH; den Gast-Agenten für `tart exec` haben sie nicht, `run-in-tart.sh` meldet sich deshalb per SSH an.

Je Lauf, ohne Person:

```sh
app/bundle/build-macos.sh                       # DMG, siehe app/README.md
app/smoke/macos/prepare-host.sh --dmg target/macos-bundle/RagOxide_<v>_aarch64.dmg \
  --out ~/ragoxide-smoke/share --release-assets ~/ragoxide-mess/release-models-1 [--models <Offline-Paket>]
app/smoke/macos/run-in-tart.sh --base ragoxide-base --share ~/ragoxide-smoke/share \
  --out ~/ragoxide-smoke/out-offline --network off -- --simulate-quarantine
app/smoke/macos/run-in-tart.sh --base ragoxide-base --share ~/ragoxide-smoke/share \
  --out ~/ragoxide-smoke/out-net --network on -- --simulate-quarantine
```

Beobachtet auf macOS 26.6.2 in der VM (2026-12-26):

- Die Images „vanilla“ haben Gatekeeper ausgeschaltet (`spctl --status`: „assessments disabled“, `spctl --assess` sagt „accepted; override=security disabled“). `run-in-tart.sh` schaltet es in der VM mit `sudo spctl --global-enable` ein (Kennwort des Images), sonst gilt keine Probe von Gatekeeper.
- Ein blockierter erster Start einer App mit Kennzeichen hält jeden späteren Start eines Programms unter demselben Pfad in `dyld_start` fest, auch nach dem Entfernen des Kennzeichens und auch einer frischen Kopie am selben Ort, bis jemand den (ohne Fenster unsichtbaren) Dialog beantwortet oder `syspolicyd` neu startet. Der blockierte Prozess läuft aus App Translocation. `run-in-tart.sh` erlaubt in der VM genau `sudo killall syspolicyd` ohne Kennwort (`/etc/sudoers.d/ragoxide-smoke`); das Skript nutzt es nur mit `--clear-quarantine`.
- Ohne Fenster sind Bildschirmfotos nicht möglich (`screencapture` braucht die Freigabe „Bildschirmaufnahme“).

`run-in-tart.sh` klont die Basis (`tart clone`, je Lauf frisch), startet ohne Fenster (`tart run --no-graphics`), teilt die Freigabe schreibgeschützt (`--dir=smoke:<pfad>:ro`) und den Ausgabeordner (`--dir=out:<pfad>`); in der VM liegen sie unter `/Volumes/My Shared Files/`. Netz aus heißt `--net-host` (nur das Netz zum Rechner, kein Internet, ohne Rechte; das Skript prüft das in `env`). `--net-softnet` mit Regeln ginge auch, braucht aber nach eigener Kenntnis Root-Rechte für `softnet`. Am Ende `tart stop` und `tart delete` des Klons; bricht man `run-in-tart.sh` ab, während der Smoke-Test läuft, räumt es erst nach dem Ende der SSH-Verbindung auf (sonst `tart list`, `tart stop`, `tart delete` von Hand).

Mit Person (Gatekeeper-Dialoge, Bildschirmfotos, Fragen):

```sh
tart clone ragoxide-base smoke-run
tart run smoke-run --net-host --dir=smoke:$HOME/ragoxide-smoke/share:ro --dir=out:$HOME/ragoxide-smoke/out-hand
# im Fenster der VM: Terminal öffnen, ihm unter Datenschutz & Sicherheit „Bildschirmaufnahme“ erlauben, dann
#   zsh "/Volumes/My Shared Files/smoke/smoke-macos.sh" --install-by finder
tart stop smoke-run; tart delete smoke-run
```

Für O31-mac gilt nur ein DMG, das in der VM mit Safari aus dem Artefakt der CI geladen wurde: VM mit Netz starten (ohne `--net-host`), in Safari bei GitHub anmelden, Artefakt des Release-Workflows laden, ZIP öffnen, das DMG nach `~/ragoxide-smoke/share/dmg/old.dmg` (geteilter Ordner ohne `:ro`) oder in einen lokalen Ordner legen und das Skript mit `--share` darauf zeigen lassen. Für den Benutzer mit Umlaut und Leerzeichen (O38-mac) in der VM einen Standardbenutzer anlegen (`sudo sysadminctl -addUser "jürgen müller" -fullName "Jürgen Müller" -password …`), abmelden, als dieser anmelden und den Lauf mit Person wiederholen.

Basis-Images entfernen: `tart delete ragoxide-base` (bzw. `ragoxide-base-14`); der Zwischenspeicher der gezogenen Images liegt unter `~/.tart/cache/OCIs/` (`tart prune --entries=caches`).
