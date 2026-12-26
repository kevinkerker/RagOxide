# Prüfbericht B14: Smoke-Test macOS (erster Durchgang)

- Datum: 2026-12-26
- Gegenstand: Schritt B14 aus `docs/mac-release-plan.md`, Branch `mac-smoke-b14`, Commit cd67a06 (Diff `git diff main...mac-smoke-b14`: `app/smoke/macos/{prepare-host.sh,smoke-macos.sh,run-in-tart.sh,README.md}`, `app/BERICHT.md`, `app/README.md`, `docs/todo.md`, `.github/workflows/ci.yml`)
- Abnahme: `docs/abnahme-app.md`, F-O13-mac, O21-mac, O25-mac (Start), O26-mac, O27-mac, O28-mac, O31-mac, O35-mac, O38-mac, O46-mac; Umgebung nach ADR 0307 (macOS-VM mit Tart, Einrichtung vom Inhaber am 2026-12-26 freigegeben)
- Prüfer: unabhängig nach ADR 0011, hat nichts gebaut und nichts korrigiert
- Rechner: MacBook Pro M6, macOS 27.2.1; Tart 2.43.0 (`openai/tools/tart`); Gast: `ragoxide-base` = `macos-tahoe-vanilla`, macOS 26.6.2 (25G83), 8 GB
- DMG: `target/macos-bundle/RagOxide_0.1.0_aarch64.dmg` des Worktrees, nicht neu gebaut, SHA-256 `a04771b9…f1c72e` (gleich dem Bericht)
- CI-Lauf 51916657415 auf cd67a06: alle vier Jobs grün, darunter der neue Schritt `zsh -n` im Job „llama-server for macOS (own build)“

## Gesamturteil

**FAIL, wegen eines kleinen Mangels an der Sauberkeit auf dem Rechner** (`prepare-host.sh` lässt bei jedem Lauf rund 293 MB in `$TMPDIR` liegen, siehe Prüfpunkt 4). Die Kriterien selbst bestehen im Umfang, der ohne Person geht. Die Prüfungen sind echt: Alle Gegenproben ergeben FAIL. Die Einordnung als MANUELL bzw. NICHT TESTBAR ist ehrlich. Den Lauf ohne Netz habe ich mit `run-in-tart.sh` vollständig wiederholt, mit demselben Ergebnis wie der Bau (26 PASS, 0 FAIL, 8 MANUELL, 3 NICHT TESTBAR). Der Lauf mit Netz ging mit verkürztem Leerlauf durch (120 s statt 600 s). Nach der Nachbesserung des Mangels genügt eine Nachprüfung von Prüfpunkt 4.

## Je Kriterium

| Kriterium | Ergebnis | Nachweis / Grund |
|---|---|---|
| F-O13-mac | PASS | Bei jedem Lauf ein frischer Klon (`ragoxide-smoke-<zeit>`), danach gelöscht (`tart list` nach 4 Läufen: nur Basis und OCI-Cache). Das Netz lässt sich abschalten (`--net-host`), und das Skript prüft das: Ohne Netz PASS „huggingface.co und github.com nicht erreichbar“. Die Gegenprobe mit NAT bei erwartetem „off“ ergibt FAIL. Nachweise liegen im beschreibbaren Ordner außerhalb des Repos, die Freigabe ist schreibgeschützt eingebunden. Es gibt keine Pfade des Rechners in den Skripten (`grep /Users/` ohne Treffer). Den Browser-Download für Gatekeeper behandle ich unter O31-mac. |
| O21-mac | PASS (Teil ohne Person); NICHT TESTBAR: Hineinziehen im Finder, Weg nach dem Hinweis von Gatekeeper (braucht Person und Fenster) | Inhalt des DMG (App, Verweis `/Applications`, `LICENSE.md`, Hinweisdatei), `arm64` für alle vier Programme, `codesign --verify --deep --strict` mit `Signature=adhoc`, App nach `/Applications` per `ditto`, Start als Benutzer `admin` (kein root). Abweichung von der Formulierung: `file` statt `lipo -archs`, weil `lipo` in der frischen VM ohne Command Line Tools fehlt. Der Nachweis ist gleichwertig. „Ohne Admin-Rechte“ ist nur insoweit belegt, als der Prozess nicht als root läuft und nicht nachfragt. Der Benutzer der VM ist Administrator, einen Standardbenutzer hat niemand geprüft. |
| O25-mac (Start in der Umgebung) | PASS auf macOS 26; NICHT TESTBAR auf macOS 14 (Image `macos-sonoma-vanilla` nicht vorhanden) | `llama-server --version` (build 12359), `kb-parse-worker` mit Code 2 und Hinweis zum Aufruf, `kb-llm-watchdog` startet `llama-server`. Gegenprobe: Ohne `kb-llm-watchdog` (Bundle neu signiert) ergibt sich FAIL mit Code 127. |
| O26-mac | PASS (Ersetzen, Daten); NICHT TESTBAR: Verhalten bei laufender App im Finder (Person) | Version 0.1.0 → 0.1.1, Start danach, Schnappschuss gleich. Einschränkungen (ehrlich benannt): Die „neuere“ Fassung ist derselbe Bau, nur `Info.plist` ist geändert. Die Tabellen `chats`, `documents` und `contents` haben ohne Person 0 Zeilen, der Datenvergleich prüft also nur Modelle (SHA-256), das Vorhandensein der Tabellen und den Index, nicht echte Chats oder Bibliothek. |
| O27-mac | PASS (Meldung im Protokoll, Datenbank unverändert); NICHT TESTBAR: Wortlaut des Dialogs, Ausgangscode 13 (Person), Index [Stufe 2] | `start failed: DatabaseNewer`, Datenordner ohne `logs/` bitgleich, danach weiter mit 0.1.1. Die neuere Datenbank ist nachgestellt (`user_version` 999), wie das Protokoll ausweist. |
| O28-mac | PASS | App nach `~/.Trash` (per `mv`, nicht über den Finder), kein Prozess, Daten unverändert. `app/README.md`, Abschnitt „Entfernen“, nennt Datenordner, WebKit und Caches. |
| O31-mac | NICHT TESTBAR (kein Download mit Browser aus dem CI-Artefakt, keine Person für „Dennoch öffnen“ und den Start danach) | Die Voraussetzungen prüft das Skript echt: Quarantäne geht vom DMG auf die App über, `spctl --status` ist „enabled“ (in der VM eingeschaltet), `spctl --assess` sagt „rejected“, `syspolicy_check`: „Adhoc Signed App“, „Notary Ticket Missing“. Erster Start blockiert, der Prozess wartet aus App Translocation. Das Protokoll markiert die Probe selbst als „nicht gültig“, weil das Kennzeichen nachgestellt ist. Das ist korrekt. |
| O35-mac | PASS für Start, Leerlauf (120 s, verkürzt) und Beenden; Leerlauf 600 s nur aus dem Lauf des Baus (`net-lsof.tsv` leer über 600 s); NICHT TESTBAR: Einrichtung mit Bedienung, Download-Abschnitt (bis `models-1`), [Stufe 2] Einlesen und Frage | Im Mitschnitt keine Sockets der App, keine Verbindung der WKWebView. Gegenprobe: Ein eigenes Programm namens `kb-parse-worker` in der VM, das sich mit 1.1.1.1:443 verbindet, ergibt FAIL „kb-parse-worker -> 1.1.1.1:443 (idle)“. Damit erfasst der Sampler echt, und ein leerer Mitschnitt heißt tatsächlich „keine Verbindung“. Grenzen (im Bericht benannt): Abtastung je Sekunde, DNS über `mDNSResponder` nicht zugeordnet, Zuordnung nur über den Prozessnamen. |
| O38-mac (vor „Grundausstattung“) | PASS (Installation, Start, Beenden und wieder öffnen, Papierkorb); NICHT TESTBAR: Einrichtung sichtbar, Bibliothek und Einstellungen bedienbar, Bildschirmfotos (ohne Fenster nicht möglich), Benutzer mit Umlaut und Leerzeichen | MANUELL-Zeilen im Protokoll für jede Sichtprüfung. |
| O38-mac (ab „Grundausstattung“) | NICHT TESTBAR (Offline-Paket über die Einrichtung erst mit `models-1`, Modelle unvollständig, [Stufe 2] mit Person) | „Modelldateien im Datenordner“ PASS mit 5 Dateien. Das prüft nur die eigene Kopie des Skripts (siehe Hinweise). Der Start mit vorbefülltem Modellordner gelingt. |
| O46-mac | NICHT TESTBAR als Ganzes (hängt an O31-mac und an der Sichtprüfung von O38-mac) | Der Teil „O21-mac und O38-mac vor Grundausstattung in der Umgebung nach F-O13-mac“ ist ohne Person belegt. O30-mac und `cargo test`/`clippy` sind nicht Gegenstand von B14 (CI grün). |
| Grundfassungen F-O13, O26, O27, O28, O31, O35, O38, O46 | ZURÜCKGESTELLT, nicht geprüft | Windows-Sandbox, MSI, SmartScreen: Phase Windows (ADR 0300, O46-mac) |

## Prüfpunkte

### 1. Echtheit der PASS/FAIL-Prüfungen

Jede automatische Prüfung kann FAIL ergeben. Die Gegenproben (Punkt 3) belegen das für Netz, Signatur, Programme und Netzmitschnitt. Schwächere Stellen ohne Fehlurteil im Lauf:

- **„Erster Start blockiert“** ist PASS, sobald 10 s nach `open` keine Zeile „start, version“ erscheint. Eine App, die aus anderem Grund nicht startet, ergäbe ebenfalls PASS. Der wartende Prozess aus App Translocation steht nur als Text im Nachweis und ist keine Bedingung. Der Schritt `start` fängt eine kaputte App später ab.
- **„Modelldateien im Datenordner“** prüft die Kopie, die das Skript selbst angelegt hat (`ditto` und dann `shasum -c`), nicht ein Verhalten der App. Die Zeile „Offline-Paket über die Einrichtung“ steht ehrlich auf NICHT TESTBAR.
- **Datenvergleich** bei Neustart und Aktualisieren: Ohne Person sind `chats`, `documents` und `contents` leer (0 Zeilen). „Keine Tabelle mit weniger Zeilen“ ist dort trivial erfüllt. Echt geprüft werden Modelle (SHA-256), Vorhandensein der Tabellen und Index. Eine fehlende Datenbank ergäbe FAIL.
- **„Kein Prozess“** beim Entfernen folgt direkt auf `stop_app` und ist deshalb fast immer PASS.
- **Einrichtung im Netzschritt:** Ohne Person schläft das Skript 20 s, und dazu entsteht keine MANUELL-Zeile im Protokoll (nur im Bericht des Baus genannt). Ebenso stehen die nicht möglichen Bildschirmfotos nur in `run.log`, nicht im Protokoll.

Die Einordnung von MANUELL und NICHT TESTBAR stimmt mit dem überein, was ohne Fenster geht. Den Lauf mit Person nennen Bericht und `docs/todo.md` als offen.

### 2. Eigene Läufe

| Lauf | Aufruf | Ergebnis |
|---|---|---|
| `prepare-host.sh` | `--dmg …/RagOxide_0.1.0_aarch64.dmg --release-assets ~/ragoxide-mess/release-models-1 --models ~/ragoxide-mess/app-models` | Freigabe vollständig: old 0.1.0 (`a04771b9…`), new 0.1.1 abgeleitet (`ba585382…`), 5 von 28 Modelldateien mit Prüfsumme (der Bericht nennt 4; Unterschied vermutlich `tokenizer.json` des Rerankers aus `app-models`, ohne Belang) |
| VM ohne Netz, vollständig | `run-in-tart.sh --network off -- --simulate-quarantine` | **26 PASS, 0 FAIL, 8 MANUELL, 3 NICHT TESTBAR**, Exit 0, Gast nach 11 s per SSH bereit, Klon gelöscht |
| VM mit Netz, **verkürzter Leerlauf 120 s** | `run-in-tart.sh --network on -- --simulate-quarantine --idle 120` | 11 PASS, 0 FAIL, 1 NICHT TESTBAR (Öffnen nach README); INFO „Leerlauf 10 Minuten: nur 120 s“; `net-lsof.tsv` leer, Klon gelöscht |
| Abbruch | `kill -TERM` auf `run-in-tart.sh` während des Smoke-Tests | wie im README beschrieben: Der Smoke-Test läuft zu Ende (75 s), dann `tart stop` und `tart delete`. Kein Klon bleibt, Datei `askpass` entfernt |

### 3. Gegenproben

Nur Kopien in meinem Scratch-Ordner wurden manipuliert.

| Gegenprobe | erwartet | Ergebnis |
|---|---|---|
| a) `Contents/MacOS/kb-llm-watchdog` aus dem Bundle entfernt, nicht neu signiert (Schritt `install`, `--apps`/`--home` im Scratch) | FAIL | **FAIL** „Signatur“ (codesign: „a sealed resource is missing or invalid“), Exit 1 |
| b) `CFBundleShortVersionString` in `Info.plist` geändert, Signatur gebrochen | FAIL | **FAIL** „Signatur“ („invalid Info.plist“), Exit 1 |
| c) wie a), danach ad hoc neu signiert (Schritte `install,programs`) | FAIL | Signatur PASS (richtig, gültig signiert), **FAIL** „kb-llm-watchdog startet llama-server“ Code 127, Exit 1 |
| d) VM mit NAT, Skript erwartet `--network off` | FAIL | **FAIL** „Netz abgeschaltet: erreichbar: huggingface.co github.com“ |
| e) im selben Lauf eigenes Programm `kb-parse-worker` (arm64, mit `cc` gebaut) verbindet sich in der Leerlaufphase mit 1.1.1.1:443 | FAIL | **FAIL** „Prozesse der App nur 127.0.0.1: kb-parse-worker -> 1.1.1.1:443 (idle)“; `net-lsof.tsv` zeigt die Verbindung je Sekunde |

Beobachtung zu a): „Architektur“ bleibt PASS, weil es nur die vorhandenen Dateien prüft. Eine Vollständigkeitsliste der Programme gibt es im Schritt `install` nicht, im Schritt `programs` schon (siehe c). Der FAIL-Nachweis der Signatur zeigt nur `Signature=adhoc`, die Ursache steht in `run.log`.

### 4. Sicherheit und Sauberkeit

- **FAIL: `prepare-host.sh` räumt seinen Arbeitsordner nicht auf.** Jeder Lauf lässt `$TMPDIR/ragoxide-prepare.XXXXXX` mit der entpackten App (`stage/`, rund 293 MB) liegen. Ursache: Im EXIT-Trap scheitert `hdiutil detach` am bereits ausgehängten `mnt` mit einem Code ungleich 0. Unter `set -e` bricht zsh den Trap ab, bevor `rm -rf "$work"` läuft. Reproduktion (ohne DMG):
  ```zsh
  #!/bin/zsh
  set -euo pipefail; setopt null_glob
  work=$(mktemp -d); mkdir -p $work/mnt; print $work
  trap 'for m in $work/mnt*(N); do hdiutil detach -quiet -force "$m" 2>/dev/null; done; rm -rf "$work"' EXIT
  ```
  Danach existiert `$work` noch. Auf dem Rechner liegen derzeit drei solche Ordner vom Bau (07:47, 07:48, 07:53, je 293 MB). Meinen eigenen habe ich gelöscht. Ein Rest des Baus ist außerdem `ragoxide-smoke.LwakXC` (lokale Probe) und `ragoxide-askpass.vUsq7O` (08:07, Inhalt nur das öffentliche Standardkennwort des Images). Diese Reste habe ich nicht gelöscht, weil sie nicht meine sind. `smoke-macos.sh` (ohne `set -e`) und `run-in-tart.sh` (`|| true` im Aufräumen) räumen richtig auf: Beide `askpass`-Dateien meiner Läufe sind weg.
- **Rechner sonst unverändert:** Vergleich vor und nach den Läufen: `/Applications` gleich, echter Datenordner `~/Library/Application Support/dev.kerker.ragoxide` gleich (Dateien, Größen, mtime ohne `logs/`), `/etc/sudoers.d` gleich, `spctl --status` gleich, `~/.ssh` gleich (`UserKnownHostsFile=/dev/null`). Einzige Abweichung: Die mtime von `/private/etc` ist zum Ende eines VM-Laufs gestiegen, ohne geänderte Datei darin. Ich führe das auf das NAT von Virtualization.framework zurück, nicht auf die Skripte, die auf dem Rechner kein `sudo` nutzen.
- **sudo nur in der VM:** `sudo -S` mit dem öffentlichen Kennwort `admin` nur über `guest()` per SSH (Gatekeeper einschalten, `sudoers`-Eintrag ausschließlich für `/usr/bin/killall syspolicyd`). `smoke-macos.sh` nutzt nur `sudo -n killall syspolicyd` mit `--clear-quarantine`. Auf dem Rechner würde das ohne NOPASSWD-Regel still scheitern.
- **Klone:** Nach jedem Lauf gelöscht, auch nach einem erwarteten FAIL (Gegenprobe d/e, Exit 1) und nach dem Abbruch per TERM. Nicht geprüft: Abbruch per SIGKILL, dabei bleiben Klon und `askpass` erwartungsgemäß liegen.
- **Hinweis zum lokalen Probelauf** (`--apps`/`--home`, nur für Probeläufe dokumentiert): `terminate` beendet jede laufende App mit der Kennung `dev.kerker.ragoxide`, und `kill_held` (nur bei Quarantäne) beendet jeden Prozess unter `*/RagOxide.app/Contents/` mit `kill -9`. Auf dem Rechner träfe das eine echt installierte, laufende RagOxide. Die WKWebView schreibt außerdem unter das echte HOME (im Skriptkopf genannt).
- **`brew trust` für `openai/tools/tart`:** glaubwürdig belegt. `gh api repos/cirruslabs/tart` leitet auf `openai/tart` weiter (Übertragung des Repos). `cirruslabs/homebrew-cli` enthält `tap_migrations.json` mit `"tart": "openai/tools"` (ebenso `softnet`, `orchard`, `tart-guest-agent`). Der installierte Tap kommt von `github.com/openai/homebrew-tools`, die Formel lädt `github.com/openai/tart/releases/download/2.43.0/tart.tar.gz`. `brew tap-info` zeigt den Tap als „Untrusted“. Das Vertrauen gilt also nur je Formel, wie im README angegeben. Die Images kommen weiter von `ghcr.io/cirruslabs`. Einstufung als Hinweis: angemessen.

### 5. Shell-Qualität

- `zsh -n` für `prepare-host.sh`, `smoke-macos.sh`, `run-in-tart.sh` und `app/scripts/check-lifecycle-macos.sh`: ohne Fehler. In CI läuft derselbe Befehl (Lauf 51916657415 grün).
- `shellcheck` ist nicht installiert (nicht nachinstalliert). Für zsh wäre es ohnehin nur bedingt brauchbar.
- Gelesen: Quotierung der Pfade mit Leerzeichen (`/Volumes/My Shared Files`) über SSH ist richtig doppelt quotiert. Warten auf Prozesse geschieht per PID (`wait_pid`). Zeitgrenzen gibt es für Programme (60 s), SSH-Anmeldung (300 s) und Freigabe (360 s). Für den Smoke-Test selbst gibt es in `run-in-tart.sh` keine Gesamtzeitgrenze.

## Hinweise (kein FAIL)

1. ADR-Verweis: Die Skripte nennen richtig ADR 0307 (VM). ADR 0308 ist die Mindestversion macOS 14.
2. Das Protokoll in der VM steht in UTC (VM 08:30 bei 09:30 auf dem Rechner), ohne Zeitzone.
3. „Erster Start blockiert“ sollte den wartenden Prozess als Bedingung nehmen, nicht nur nennen.
4. Fehlende Bildschirmfotos und die übersprungene Einrichtung im Netzschritt sollten als Zeile ins Protokoll (MANUELL bzw. NICHT TESTBAR), nicht nur in `run.log`.
5. Der FAIL-Nachweis „Signatur“ sollte die Meldung von `codesign` enthalten.
6. Der Datenvergleich ist ohne Person für Chats und Bibliothek schwach (0 Zeilen). Das zeigt sich erst im Lauf mit Person.

## Nicht geprüft

- Lauf mit Fenster und Person (Gatekeeper-Dialoge im Wortlaut, „Dennoch öffnen“, Bildschirmfotos, Einrichtung, Bibliothek, Einstellungen, Finder bei laufender App, Dialog beim Zurückgehen): ohne Person nicht möglich.
- O31-mac mit DMG per Safari aus dem CI-Artefakt: braucht GitHub-Anmeldung in der VM und eine Person.
- macOS 14 (`macos-sonoma-vanilla` nicht gezogen), Standardbenutzer, Benutzer mit Umlaut und Leerzeichen.
- Netzlauf mit 600 s Leerlauf selbst wiederholt: aus Zeitgründen auf 120 s verkürzt. Für 600 s gilt der Lauf des Baus (`net-lsof.tsv` leer, 11 PASS).
- `--download`, `--purge`, `--install-by finder`, `--models-by dialog`, `--newer-db real`, `--old-dmg` mit zweitem echtem DMG: nicht ausgeführt.
- Abbruch per SIGKILL, Fehlerpfade „VM ended“ und „shared folder not mounted“ von `run-in-tart.sh`: nicht ausgelöst.

## Aufgeräumt

Eigene VM-Klone: keine übrig (`tart list`: nur `ragoxide-base` und OCI-Cache). Eigener Arbeitsordner von `prepare-host.sh` in `$TMPDIR` gelöscht, DMG-Kopien und manipulierte Bundles im Scratch gelöscht. Protokolle meiner Läufe liegen im Scratch-Ordner der Sitzung (`pruef-b14/out-offline`, `out-net`, `out-n2`, `out-term`, `host-a`/`-b`/`-c`).

---

# Zweiter Durchgang

- Datum: 2026-12-26
- Gegenstand: Nacharbeit 8e6126d (`git diff 8f252b1..8e6126d`: `prepare-host.sh`, `smoke-macos.sh`, `run-in-tart.sh`, neu `test-prepare-host.sh`, `README.md`, `app/BERICHT.md`, `.github/workflows/ci.yml`)
- Prüfer: unabhängig nach ADR 0011, hat nichts gebaut und nichts korrigiert
- DMG: unverändert `target/macos-bundle/RagOxide_0.1.0_aarch64.dmg` (SHA-256 `a04771b9…f1c72e`), nicht neu gebaut
- CI-Lauf 51924228786 auf 8e6126d: grün im 3. Versuch, der neue Schritt `test-prepare-host.sh` war in allen Versuchen grün (Job „llama-server for macOS“, 7× ok)

## Gesamturteil

**PASS.** Der FAIL aus Prüfpunkt 4 ist behoben: `prepare-host.sh` lässt nach Erfolg und nach Fehler nichts mehr in `$TMPDIR`. Der neue Test erkennt den alten Fehler (Gegenprobe rot). Die Hinweise 3, 4 und 5 sind umgesetzt, und die neuen Zweige sind echt: Die Gegenprobe in der VM ergibt FAIL. Der Lauf ohne Netz in der VM hat keine Regression gezeigt (27 PASS, 0 FAIL). Die beiden roten CI-Versuche betreffen den Branch nicht.

## Je Prüfpunkt

| Prüfpunkt | Ergebnis | Nachweis / Reproduktion |
|---|---|---|
| 1a Aufräumen fehlertolerant | PASS | Das Aufräumen beim Beenden ist jetzt eine Funktion `cleanup` mit `setopt local_options no_err_exit`, `hdiutil detach … \|\| true` je Einhängepunkt und danach immer `rm -rf`, in `prepare-host.sh` und `smoke-macos.sh`. `run-in-tart.sh` hat zusätzlich `no_err_exit`. `zsh -n` ist sauber für alle fünf Skripte (`app/smoke/macos/*.sh`, `app/scripts/check-lifecycle-macos.sh`). |
| 1b Test `test-prepare-host.sh` echt | PASS | Lokal 7× ok, Exit 0, 18 s. Gegenprobe: `prepare-host.sh` auf den Stand von 8f252b1 gesetzt (alter Einzeiler als Trap), danach ist der Test **rot**: 2 FAIL („TMPDIR nach dem Lauf leer“, „TMPDIR nach dem Fehler leer“), Exit 1. Danach mit `git checkout` zurückgesetzt, Worktree sauber. Der Fehlerfall des Tests (`--models` fehlt) bricht erst ab, wenn `work/stage` schon existiert und `mnt` ausgehängt ist. Das ist genau die Lage aus Durchgang 1. |
| 1c Nichts in `$TMPDIR` nach echten Läufen | PASS | Echter Lauf von `prepare-host.sh` (DMG 0.1.0, `--release-assets`, `--models`, 13 Modelldateien), zwei VM-Läufe und der Test: `ls $TMPDIR \| grep ragoxide` ist vorher und nachher gleich, kein Image eingehängt (`hdiutil info`). |
| 2a „Erster Start blockiert“ unterscheidet | PASS | VM-Lauf normal: PASS „Prozess 937 wartet vor dem Start (aus App Translocation)“. Gegenprobe in der VM mit einem DMG, dessen App kein `Contents/MacOS/ragoxide` hat: **FAIL** „kein Start und kein wartender Prozess: die App startet nicht, nicht von Gatekeeper gehalten“. |
| 2b „Gegenstück: Start ohne Kennzeichen“ | PASS | Normal: PASS „dieselbe App startet ohne Quarantäne“. Gegenprobe: **FAIL** „startet auch ohne Quarantäne nicht“. Die Zeile entsteht nur mit `--clear-quarantine` (`run-in-tart.sh` setzt das ohne Person). |
| 2c Eigene Protokollzeilen | PASS | Im Protokoll der VM stehen 6 Zeilen „Bildschirmfoto <name>“ mit MANUELL. „Einrichtung im Netzmitschnitt“ NICHT TESTBAR steht statisch in `step_net` (Netzlauf nicht wiederholt). Hinweis 5 ist umgesetzt: Das FAIL „Signatur“ der Gegenprobe nennt „code object is not signed at all“. |
| 2d Lokaler Probelauf nur eigene Kopie | PASS (statisch); Lauf auf dem Rechner nicht ausgeführt | Mit `--home` bricht das Skript ab, wenn ein Prozess `*/RagOxide.app/Contents/MacOS/ragoxide` läuft. `terminate` beendet nur die PID von `pid_of` (`runningApplicationWithProcessIdentifier`). `pid_of`, `kill_held`, „Umgebung leer“ und „Kein Prozess“ erfassen mit `--home` nur `^$app/Contents/`. Ohne `--home` (VM) gilt das alte Muster samt App Translocation. Einschränkung: `$app` geht ohne Escaping als regulärer Ausdruck an `pgrep`. Pfade mit `+`, `(` oder `[` passen dann nicht (Hinweis, kein FAIL). |
| 3 Keine Regression (Kriterien aus Durchgang 1) | PASS | VM-Lauf `run-in-tart.sh --network off -- --simulate-quarantine`: **27 PASS, 0 FAIL, 14 MANUELL, 3 NICHT TESTBAR**, Exit 0, 6:38 min. Gegenüber Durchgang 1 (26/0/8/3) kommen dazu: „Gegenstück“ als PASS und 6 Bildschirmfotos als MANUELL. Netz abgeschaltet, Signatur, Gatekeeper, Start, Programme, Neustart, Aktualisieren 0.1.0 → 0.1.1, DatabaseNewer mit unveränderter Datenbank und Entfernen sind alle PASS wie zuvor. Das zweite `open` nach 15 s (`start_ready`) ändert die Grenze von 60 s nicht. Ein echter Fehlstart bleibt FAIL (Gegenprobe 2b). |
| 4 CI-Flake `library.spec.ts:34` | eingeordnet, nicht vom Branch verursacht | Der Branch ändert nichts unter `ui/`. Rot war nur der Job „macOS rust and ui“, die E2E im Linux-Job „ui lint, typecheck, test, build, e2e“ waren in allen drei Versuchen grün. Zwei verschiedene Fehlerbilder: Versuch 1 in `[webkit]`, Zeitüberschreitung (30 s) beim Klick auf „Wieder aufnehmen“ (Zeile 78). Versuch 2 in `[chromium]`, `net::ERR_NETWORK_CHANGED` beim Laden der Vite-Module (`/chat/*.svelte`) in `open()` (Zeile 20/38): Die Konsolenprüfung schlägt an, die Überschrift wird nicht gefunden. Versuch 3 grün (378 passed). Playwright hat kein `retries`. Ähnlicher Einzelfall auf main: `chat.spec.ts:1252` KC78 im macOS-Job (Lauf 51910112568). |
| 5 VM-Lauf ohne Netz, Aufräumen | PASS | Zwei VM-Läufe (normal und Gegenprobe), beide mit `--net-host`. Klone danach gelöscht (`tart list`: nur `ragoxide-base` und OCI-Cache, alles `stopped`), kein `tart run` mehr. Auf dem Host läuft kein `nc`, kein `kb-parse-worker`, kein `ragoxide`, kein Skript von mir. Die Gegenprobe lief nur in der VM: Das manipulierte DMG habe ich auf dem Host nur gebaut und nie gestartet. |

## Vorschlag für docs/todo.md (nicht committet)

- E2E auf dem macOS-Runner wackeln: `ui/library/e2e/library.spec.ts:34` (L04 …) war rot in Lauf 51924228786. Versuch 1 `[webkit]`: Klick auf „Wieder aufnehmen“ läuft in die Zeitüberschreitung. Versuch 2 `[chromium]`: `ERR_NETWORK_CHANGED` von Vite in `open()`. Dazu `chat.spec.ts:1252` KC78 in Lauf 51910112568. Auf Linux grün. Zu prüfen: Vite vor den Tests aufwärmen oder `vite preview` statt Dev-Server, `retries: 1` nur in CI auf macOS, `ERR_NETWORK_CHANGED` in `checks.ts` gezielt behandeln.

## Nicht geprüft

- Netzlauf (`--network on`) nicht wiederholt: Die Zeile „Einrichtung im Netzmitschnitt“ ist nur statisch geprüft, der Leerlauf ist nicht betroffen.
- Lokaler Probelauf (`--apps`/`--home`) auf dem Rechner nicht ausgeführt: Der Abbruch bei laufender RagOxide und das Beenden per PID sind nur statisch geprüft, um eine echte RagOxide auf dem Rechner nicht zu berühren.
- Lauf mit Person und Fenster, macOS 14, Standardbenutzer: wie in Durchgang 1.

## Aufgeräumt

Eigene VM-Klone: keine übrig, VM gestoppt. Eigene Freigaben und DMGs im Scratch-Ordner gelöscht (abgeleitete DMGs, Modellkopien, DMG der Gegenprobe). Die Protokolle liegen im Scratch-Ordner der Sitzung (`pr2-b14/out-offline`, `pr2-b14/out-gp`, CI-Logs `pr2-b14/mac-a{1,2,3}.log`). Fremde Reste in `$TMPDIR` nur gemeldet, nicht gelöscht: `ragoxide-d51-models`, `com.apple.WebKit.{GPU,Networking,WebContent}+dev.kerker.ragoxide`, `com.apple.WebKit.*+ragoxide-5a98e9919de54267`, `dev.kerker.ragoxide`. Die `ragoxide-prepare.*` aus Durchgang 1 sind weg.
