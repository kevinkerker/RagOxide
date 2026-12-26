#!/bin/zsh
# Smoke test of the macOS release in a fresh macOS VM (B14; F-O13-mac, O21-mac, O25-mac in
# part, O26-mac, O27-mac, O28-mac, O31-mac, O35-mac, O38-mac in docs/abnahme-app.md,
# ADR 0307). Runs inside the VM on the folder that prepare-host.sh filled:
#
#   smoke-macos.sh [options]
#
#   --share DIR       folder from prepare-host.sh (default: /Volumes/My Shared Files/smoke)
#   --out DIR         empty or new folder for protocol, screenshots and captures
#                     (default: /Volumes/My Shared Files/out/run-<date>)
#   --steps LIST      comma-separated, in this order (default: the offline run):
#                       env,install,gatekeeper,start,programs,models,restart,update,downgrade,remove
#                     the run with network instead: env,install,gatekeeper,net
#   --network on|off  what the env step expects (default: off; "on" when the steps contain net)
#   --apps DIR        instead of /Applications (local trial run only)
#   --home DIR        HOME of the app instead of $HOME (local trial run only; the WKWebView
#                     still writes below the real home)
#   --install-by ditto|finder
#                     ditto copies the app like Finder; finder opens the DMG window and waits
#                     until the person has dragged the app (default: ditto)
#   --models-by prefill|dialog
#                     prefill copies the package into the data folder; dialog waits until the
#                     person chose the package in the setup ("Offline-Paket") (default: prefill)
#   --simulate-quarantine
#                     copies the DMGs into a local work folder and sets com.apple.quarantine
#                     on them as Safari does after a download (mount, copy and start then go
#                     the way of a downloaded DMG; does not count for O31-mac, which needs a
#                     real browser download)
#   --newer-db simulate|real
#                     simulate sets PRAGMA user_version to 999 before going back (default);
#                     real expects that the newer app wrote a newer schema itself
#   --idle SECONDS    idle time in the net step (default: 600, O35-mac)
#   --download        the setup in the net step downloads models (allowed targets apply)
#   --purge           after removing, delete the data as README.md describes
#   --batch           never wait for the person; steps that need one are MANUELL
#   --clear-quarantine
#                     with --batch: after the Gatekeeper checks, replace the app by a copy
#                     without the quarantine flag and restart syspolicyd (sudo -n, allowed by
#                     run-in-tart.sh in the VM), so that the later steps can start the app
#                     (headless VM: nobody can click "Dennoch öffnen")
#   --no-shots        no screenshots (local trial run: they would show the host screen)
#   --dry-run         check arguments and folder, print the plan, change nothing
#
# Results: <out>/protocol.md (one line per check: PASS, FAIL, MANUELL, NICHT TESTBAR, INFO),
# <out>/run.log, <out>/shots/, snapshots and the network capture. Exit code 1 if a check
# failed. No path of the host goes into the repo: everything comes in as an argument.
set -u
setopt extended_glob null_glob

id=dev.kerker.ragoxide
app_name=RagOxide.app
share="/Volumes/My Shared Files/smoke"
out=""
steps=""
network=""
apps=/Applications
home=$HOME
install_by=ditto
models_by=prefill
simulate_quarantine=0
newer_db=simulate
idle=600
download=0
purge=0
interactive=1
shots=1
dry_run=0
clear_quarantine=0
noqtn=0

die() { print -r -- "smoke-macos: $*" >&2; exit 2; }
while (( $# )); do
  case $1 in
    --share) share=${2:?}; shift ;;
    --out) out=${2:?}; shift ;;
    --steps) steps=${2:?}; shift ;;
    --network) network=${2:?}; shift ;;
    --apps) apps=${2:?}; shift ;;
    --home) home=${2:?}; shift ;;
    --install-by) install_by=${2:?}; shift ;;
    --models-by) models_by=${2:?}; shift ;;
    --simulate-quarantine) simulate_quarantine=1 ;;
    --newer-db) newer_db=${2:?}; shift ;;
    --idle) idle=${2:?}; shift ;;
    --download) download=1 ;;
    --purge) purge=1 ;;
    --batch) interactive=0 ;;
    --clear-quarantine) clear_quarantine=1 ;;
    --no-shots) shots=0 ;;
    --dry-run) dry_run=1 ;;
    -h|--help) sed -n '2,/^set -u/p' "$0" | sed '$d; s/^# \{0,1\}//'; exit 0 ;;
    *) die "unknown option $1" ;;
  esac
  shift
done
[[ -t 0 ]] || interactive=0
: ${steps:=env,install,gatekeeper,start,programs,models,restart,update,downgrade,remove}
step_list=(${(s:,:)steps})
if [[ -z $network ]]; then (( ${step_list[(I)net]} )) && network=on || network=off; fi
[[ $network == (on|off) ]] || die "--network on|off"
[[ $install_by == (ditto|finder) ]] || die "--install-by ditto|finder"
[[ $models_by == (prefill|dialog) ]] || die "--models-by prefill|dialog"
[[ $newer_db == (simulate|real) ]] || die "--newer-db simulate|real"
[[ $idle == <-> ]] || die "--idle needs seconds"
for s in $step_list; do
  [[ $s == (env|install|gatekeeper|start|programs|models|restart|update|downgrade|remove|net) ]] ||
    die "unknown step $s"
done

[[ -d $share ]] || die "share folder missing: $share"
share=${share:A}
old_dmg=$share/dmg/old.dmg
new_dmg=$share/dmg/new.dmg
package=$share/models
[[ -f $old_dmg ]] || die "missing $old_dmg (prepare-host.sh)"
needs_new=0
(( ${step_list[(I)update]} || ${step_list[(I)downgrade]} )) && needs_new=1
(( needs_new )) && [[ ! -f $new_dmg ]] && die "missing $new_dmg for update/downgrade"
[[ -d $apps ]] || die "apps folder missing: $apps"
apps=${apps:A}
mkdir -p "$home" && home=${home:A}
custom_home=0
[[ $home != ${HOME:A} ]] && custom_home=1
# A local trial run shares the single-instance socket in /tmp with an installed RagOxide:
# the test would talk to that one. Refuse instead of touching it.
if (( custom_home )) && pgrep -f "/$app_name/Contents/MacOS/ragoxide\$" >/dev/null; then
  die "a RagOxide is running on this computer; quit it before a local trial run (--home)"
fi

app=$apps/$app_name
binary=$app/Contents/MacOS/ragoxide
data="$home/Library/Application Support/$id"
log=$data/logs/ragoxide.log
db=$data/library.sqlite
macos=$(sw_vers -productVersion)
major=${macos%%.*}

if (( dry_run )); then
  print "Trockenlauf, nichts wird geändert."
  print "macOS $macos ($(uname -m)), Benutzer $(id -un), Schritte: ${(j:, :)step_list}"
  print "Freigabe: $share"
  for f in $old_dmg $new_dmg; do
    [[ -f $f ]] && print "  ${f:t}: $(stat -f %z "$f") Byte, Quarantäne: $(xattr -p com.apple.quarantine "$f" 2>/dev/null || print -- -)"
  done
  if [[ -f $package/SHA256SUMS ]]; then
    print "  Modellpaket: $(wc -l <"$package/SHA256SUMS" | tr -d ' ') Dateien ($models_by)"
  else
    print "  Modellpaket: keines (Schritt models wird NICHT TESTBAR)"
  fi
  print "Programme nach: $apps, HOME der App: $home, erwartetes Netz: $network"
  print "Bedienung: $( (( interactive )) && print 'mit Rückfragen' || print 'ohne (--batch)')"
  print "App vorhanden: $([[ -e $app ]] && print ja || print nein), Datenordner vorhanden: $([[ -e $data ]] && print ja || print nein)"
  print "RagOxide läuft: $(pgrep -f "^$binary" >/dev/null && print ja || print nein)"
  exit 0
fi

: ${out:="/Volumes/My Shared Files/out/run-$(date +%Y%m%d-%H%M%S)"}
[[ -d $out && -n $(print -l $out/*(DN)) ]] && die "$out is not empty"
mkdir -p "$out/shots" "$out/tmp" || die "cannot create $out"
out=${out:A}
# Mount points and DMG copies stay on the local disk (the shared folder may lack xattrs).
work=$(mktemp -d "${TMPDIR:-/tmp/}ragoxide-smoke.XXXXXX")
cleanup() {
  setopt local_options no_err_exit
  local m
  for m in $work/mnt-*(N); do
    hdiutil detach -quiet -force "$m" 2>/dev/null || true
  done
  rm -rf "$work"
}
trap cleanup EXIT
if (( simulate_quarantine )); then
  mkdir -p "$work/dmg"
  for f in old new; do
    [[ -f $share/dmg/$f.dmg ]] || continue
    cp "$share/dmg/$f.dmg" "$work/dmg/$f.dmg"
    xattr -w com.apple.quarantine "0083;$(printf %x $(date +%s));Safari;$(uuidgen)" "$work/dmg/$f.dmg"
  done
  old_dmg=$work/dmg/old.dmg
  new_dmg=$work/dmg/new.dmg
fi
protocol=$out/protocol.md
runlog=$out/run.log
: >"$protocol"; : >"$runlog"
fails=0
shot_no=0

say() { print -r -- "$*" | tee -a "$runlog"; }
record() {
  local check=$1 result=$2 detail=${3:-}
  [[ $result == FAIL ]] && (( fails++ ))
  print -r -- "| $check | $result | ${detail//|/\\|} |" >>"$protocol"
  say "[$result] $check: $detail"
}
zmodload zsh/datetime zsh/mathfunc
now_ms() { print $(( int(EPOCHREALTIME * 1000) )); }
ask_yes() {
  (( interactive )) || return 2
  local answer
  read -r "answer?$1 [j/n] " </dev/tty
  [[ $answer == [jJyY]* ]]
}
pause() { (( interactive )) && read -r "?$1 Weiter mit Enter. " </dev/tty; }
ask_text() {
  REPLY=""
  (( interactive )) && read -r "REPLY?$1: " </dev/tty
  print -r -- "$1: $REPLY" >>"$runlog"
}
# Records a person's yes/no as PASS/FAIL, MANUELL in batch mode.
judge() {
  ask_yes "$2"
  case $? in
    0) record "$1" PASS "$2 ja" ;;
    1) record "$1" FAIL "$2 nein" ;;
    *) record "$1" MANUELL "$2 (ohne Bedienung nicht geprüft)" ;;
  esac
}
shot() {
  (( shots )) || return 0
  (( shot_no++ ))
  local file=$out/shots/$(printf %02d $shot_no)-$1.png
  if screencapture -x "$file" 2>/dev/null && [[ -s $file ]]; then
    say "  Bildschirmfoto: shots/${file:t}"
  else
    record "Bildschirmfoto $1" MANUELL "nicht möglich (ohne Fenster, oder Terminal ohne \"Bildschirmaufnahme\")"
  fi
}
quarantine_of() { xattr -p com.apple.quarantine "$1" 2>/dev/null || print -- -; }
# Also finds a copy that macOS started from App Translocation (quarantined app).
# In a local trial run (--home) only the copy under --apps counts, never an installed app
# of the host; App Translocation exists only for quarantined copies in the VM.
bundle_pattern() { (( custom_home )) && print -r -- "^$app/Contents/" || print -r -- "/$app_name/Contents/"; }
pid_of() { pgrep -f "$(bundle_pattern)MacOS/ragoxide\$" | head -1; }
starts() { lines "start, version"; }
# Ends processes held at their start (a quarantined bundle waits in dyld_start for the
# answer to the Gatekeeper dialog) and those still running from the bundle.
kill_held() {
  local p held=""
  for p in $(pgrep -f "$(bundle_pattern)"); do held+="$(ps -o comm= -p "$p" | xargs basename 2>/dev/null) "; kill -9 "$p" 2>/dev/null; done
  print -r -- "$held"
}
# Replaces the installed app by a copy without the quarantine flag (--clear-quarantine).
# Seen on macOS 26: after a blocked first start, syspolicyd holds every later start below
# that path in dyld_start, also of a fresh copy without the flag, until syspolicyd restarts
# (an answer to the dialog would end it too). run-in-tart.sh allows exactly that restart
# through sudo without a password inside the VM.
strip_quarantine() {
  local held=$(kill_held) restarted=nein
  ditto "$app" "$app.fresh" && xattr -dr com.apple.quarantine "$app.fresh" && rm -rf "$app" && mv "$app.fresh" "$app"
  if sudo -n /usr/bin/killall syspolicyd 2>/dev/null; then restarted=ja; sleep 3; fi
  noqtn=1
  record "Quarantäne entfernt" INFO "frische Kopie ohne Kennzeichen (--clear-quarantine)${held:+, beendet: $held}, syspolicyd neu gestartet: $restarted"
}
lines() { local n=$(grep -c "$1" "$log" 2>/dev/null); print ${n:-0}; }
launch() {
  if (( custom_home )); then
    open --env "HOME=$home" --env "TMPDIR=$out/tmp/" "$app"
  else
    open "$app"
  fi
}
# Sends the quit event (as ⌘Q) only to the process of the copy under test, by PID.
terminate() {
  local p=$(pid_of)
  [[ -n $p ]] || return 0
  osascript -l JavaScript -e "ObjC.import('AppKit'); var a = \$.NSRunningApplication.runningApplicationWithProcessIdentifier($p); if (a) a.terminate; '';" >/dev/null
}
# Waits until the process with this PID is gone (by PID, never by name).
wait_pid() {
  local pid=$1 limit=$2 begun=$(now_ms)
  while kill -0 "$pid" 2>/dev/null; do
    (( $(now_ms) - begun > limit * 1000 )) && return 1
    sleep 0.1
  done
}
# Starts the app and waits for "ready after" in the log; sets $pid.
start_ready() {
  local before=$(lines "ready after") failed=$(lines "start failed") begun=$(now_ms) limit=${1:-60}
  local starts_before=$(starts) relaunched=0
  pid=""
  launch
  while (( $(lines "ready after") <= before )); do
    # An open right after the end can reach the ending instance in LaunchServices and do
    # nothing (seen once locally); open once more if the app did not even start.
    if (( ! relaunched && $(now_ms) - begun > 15000 && $(starts) == starts_before )); then
      say "  kein Start 15 s nach open, open noch einmal"
      relaunched=1
      launch
    fi
    if (( $(lines "start failed") > failed )); then
      say "  Protokoll der App: $(grep 'start failed' "$log" | tail -1)"
      return 1
    fi
    (( $(now_ms) - begun > limit * 1000 )) && return 1
    sleep 0.2
  done
  pid=$(pid_of)
  say "  bereit nach $(( $(now_ms) - begun )) ms, PID $pid ($(grep 'ready after' "$log" | tail -1 | sed 's/.*ready/ready/'))"
}
stop_app() {
  local p=$(pid_of)
  [[ -z $p ]] && return 0
  terminate
  if wait_pid "$p" 20; then
    say "  beendet (PID $p)"
    sleep 1
  else
    record "Beenden" FAIL "PID $p läuft 20 s nach der Aufforderung noch"
    kill -9 "$p" 2>/dev/null
    wait_pid "$p" 5
  fi
}
attach() {
  local dmg=$1
  local mount=$work/mnt-${dmg:t:r}
  mkdir -p "$mount"
  hdiutil attach -quiet -nobrowse -readonly -noautoopen -mountpoint "$mount" "$dmg" 2>&1 | grep -v deprecated >>"$runlog"
  [[ -d $mount/$app_name ]] || return 1
  print -r -- "$mount"
}
detach() { hdiutil detach -quiet "$1" 2>/dev/null || hdiutil detach -quiet -force "$1"; }
version_of() { /usr/libexec/PlistBuddy -c "Print :CFBundleShortVersionString" "$1/Contents/Info.plist" 2>/dev/null; }
# Copies the app out of a DMG into the apps folder, replacing one that is there (as Finder
# does after "Ersetzen"); with --install-by finder the person drags it.
install_from() {
  local dmg=$1 label=$2 mount
  mount=$(attach "$dmg") || { record "$label: DMG einhängen" FAIL "hdiutil attach scheiterte (run.log)"; return 1; }
  if [[ $install_by == finder ]] && (( interactive )); then
    open "$mount"
    shot "$label-dmg-fenster"
    pause "Bitte RagOxide im Fenster auf \"Applications\" ziehen (bei vorhandener App: \"Ersetzen\") und Meldungen notieren."
    ask_text "Meldungen des Finders beim Hineinziehen (leer: keine)"
    record "$label: Hineinziehen im Finder" INFO "${REPLY:-keine Meldung}"
  else
    [[ -e $app ]] && rm -rf "$app"
    ditto "$mount/$app_name" "$app" 2>>"$runlog"
    # Without a person (--clear-quarantine) later copies start without the flag.
    (( noqtn )) && xattr -dr com.apple.quarantine "$app"
  fi
  detach "$mount"
  [[ -x $binary ]]
}
# Data snapshot: model files with SHA-256, row count of every table, index present.
snapshot() {
  {
    print "## models"
    [[ -d $data/models ]] && (cd "$data/models" && find . -type f -not -path './partial files/*' -exec shasum -a 256 {} + | sort -k2)
    print "## tables"
    if [[ -f $db ]]; then
      local t
      for t in $(sqlite3 -readonly "$db" "select name from sqlite_master where type='table' and name not like 'sqlite_%' order by name" 2>/dev/null); do
        print "$t $(sqlite3 -readonly "$db" "select count(*) from \"$t\"" 2>/dev/null)"
      done
    fi
    print "## index"
    [[ -d $data/index ]] && print "index vorhanden"
  } >"$1"
}
# Compares two snapshots: models and index equal, no table has fewer rows.
compare_snapshots() {
  local a=$1 b=$2 lost=""
  diff <(sed -n '/^## models/,/^## tables/p' "$a") <(sed -n '/^## models/,/^## tables/p' "$b") >/dev/null ||
    lost+="Modelle geändert; "
  diff <(sed -n '/^## index/,$p' "$a") <(sed -n '/^## index/,$p' "$b") >/dev/null || lost+="Index fehlt; "
  local name rows after
  while read -r name rows; do
    after=$(awk -v n="$name" '$1==n {print $2}' <(sed -n '/^## tables/,/^## index/p' "$b"))
    if [[ -z $after ]] || (( after < rows )); then lost+="Tabelle $name $rows -> ${after:-fehlt}; "; fi
  done < <(sed -n '/^## tables/,/^## index/p' "$a" | grep -v '^##')
  print -r -- "$lost"
}
tree_hash() {
  [[ -d $data ]] || { print leer; return; }
  find "$data" -type f -not -path "$data/logs/*" -exec shasum -a 256 {} + | sort -k2 | shasum -a 256 | cut -c1-16
}
gatekeeper_hint() {
  if (( major <= 14 )); then
    print "macOS $major: im Finder unter Programme Rechtsklick auf RagOxide -> \"Öffnen\", im Dialog erneut \"Öffnen\" (README)."
  else
    print "macOS $major: Meldung mit \"Fertig\" schließen, Systemeinstellungen -> \"Datenschutz & Sicherheit\" -> \"Dennoch öffnen\", mit Passwort bestätigen (README)."
  fi
}
# Opens the app and tells whether it started (a new "start, version" in its log) within
# 10 s; a quarantined app is held by Gatekeeper before that line.
opens_unasked() {
  local before=$(starts) begun=$(now_ms)
  launch
  while (( $(now_ms) - begun < 10000 )); do
    (( $(starts) > before )) && return 0
    sleep 0.5
  done
  return 1
}
# Starts an app copy that may carry the quarantine flag: blocked starts go through the way of
# the README with the person, or without one (--clear-quarantine) through a copy without it.
start_through_gatekeeper() {
  local label=$1
  if [[ $(quarantine_of "$app") == - ]]; then
    start_ready
    return
  fi
  if opens_unasked; then
    record "$label: Gatekeeper" FAIL "App mit Quarantäne-Kennzeichen startete ohne Warnung"
    start_ready 1 >/dev/null
    return 0
  fi
  shot "$label-gatekeeper"
  if (( ! interactive )); then
    if (( clear_quarantine )); then
      record "$label: Gatekeeper" INFO "Start blockiert wie erwartet; Öffnen nach README NICHT TESTBAR ohne Person"
      strip_quarantine
      start_ready
      return
    fi
    record "$label: Gatekeeper" MANUELL "Start blockiert; Öffnen nach README braucht eine Person"
    return 1
  fi
  ask_text "Wortlaut der Meldung von Gatekeeper"
  record "$label: Meldung von Gatekeeper" INFO "${REPLY:-nicht notiert}"
  local before=$(lines "ready after")
  pause "$(gatekeeper_hint) Danach startet die App."
  local begun=$(now_ms)
  while (( $(lines "ready after") <= before )) && (( $(now_ms) - begun < 120000 )); do sleep 0.5; done
  pid=$(pid_of)
  [[ -n $pid ]] || { record "$label: Weg nach README" FAIL "App nicht bereit 120 s nach dem Weg"; return 1; }
  record "$label: Weg nach README" PASS "$(gatekeeper_hint | cut -d: -f2-)"
}

say "# Smoke-Test macOS ($(date '+%Y-%m-%d %H:%M'))"
say "macOS $macos ($(sw_vers -buildVersion), $(uname -m)), Benutzer $(id -un), Schritte: ${(j:, :)step_list}"
{
  print "# Protokoll Smoke-Test macOS"
  print
  print -r -- "- Datum: $(date '+%Y-%m-%d %H:%M'); macOS $macos ($(sw_vers -buildVersion)); Benutzer $(id -un)"
  print -r -- "- DMG alt: $(shasum -a 256 "$old_dmg" | cut -c1-16)…; DMG neu: $([[ -f $new_dmg ]] && shasum -a 256 "$new_dmg" | cut -c1-16)…"
  print -r -- "- Programme: $apps; HOME der App: $( (( custom_home )) && print "$home (Probelauf)" || print '~')"
  print -r -- "- Bedienung: $( (( interactive )) && print 'mit Person' || print 'ohne Person (--batch)')"
  [[ -f $share/MANIFEST.txt ]] && print -r -- "- Freigabe: siehe MANIFEST.txt" && cp "$share/MANIFEST.txt" "$out/"
  print
  print "| Prüfung | Ergebnis | Nachweis |"
  print "|---|---|---|"
} >>"$protocol"

step_env() {
  say "## Umgebung (F-O13-mac)"
  record "Fassung von macOS" INFO "$macos ($(sw_vers -buildVersion)), $(uname -m), $(sysctl -n hw.memsize | awk '{printf "%.0f GB", $1/1073741824}')"
  local groups=$(id -Gn)
  record "Benutzer" INFO "$(id -un), $( [[ " $groups " == *" admin "* ]] && print 'Administrator' || print 'Standardbenutzer')"
  local reach=""
  for host in huggingface.co github.com; do
    curl -sS -m 6 -o /dev/null "https://$host" 2>/dev/null && reach+="$host "
  done
  if [[ $network == off ]]; then
    [[ -z $reach ]] && record "Netz abgeschaltet" PASS "huggingface.co und github.com nicht erreichbar" ||
      record "Netz abgeschaltet" FAIL "erreichbar: $reach"
  else
    [[ -n $reach ]] && record "Netz an" PASS "erreichbar: $reach" || record "Netz an" FAIL "weder huggingface.co noch github.com erreichbar"
  fi
  local fresh=""
  [[ -e $app ]] && fresh+="$app vorhanden; "
  [[ -e $data ]] && fresh+="Datenordner vorhanden; "
  [[ -n $(pgrep -f "$(bundle_pattern)MacOS/ragoxide") ]] && fresh+="RagOxide läuft; "
  [[ -z $fresh ]] && record "Umgebung leer" PASS "keine App, kein Datenordner, kein Prozess" ||
    record "Umgebung leer" FAIL "$fresh"
}

step_install() {
  say "## Installation (O21-mac, O38-mac)"
  record "Quarantäne-Kennzeichen des DMG" INFO "$(quarantine_of "$old_dmg") (xattr -l: $(xattr -l "$old_dmg" 2>/dev/null | cut -d: -f1 | tr '\n' ' '))"
  local mount
  mount=$(attach "$old_dmg") || { record "DMG einhängen" FAIL "hdiutil attach scheiterte"; return; }
  local missing=""
  for f in $app_name LICENSE.md THIRD-PARTY-NOTICES.txt; do [[ -e $mount/$f ]] || missing+="$f "; done
  [[ $(readlink "$mount/Applications") == /Applications ]] || missing+="Verweis Applications "
  [[ -z $missing ]] && record "Inhalt des DMG" PASS "App, Verweis auf /Applications, LICENSE.md, Hinweisdatei" ||
    record "Inhalt des DMG" FAIL "fehlt: $missing"
  local archs="" f
  local arch_ok=1 a
  for f in "$mount/$app_name"/Contents/MacOS/*(.) "$mount/$app_name/Contents/Resources/llama-server/llama-server"; do
    # file instead of lipo: lipo needs the command line tools, a vanilla macOS lacks them.
    a=$(file -b "$f" | grep -o 'arm64\|x86_64' | sort -u | tr '\n' '+' | sed 's/+$//')
    [[ $a == arm64 ]] || arch_ok=0
    archs+="${f:t}=$a "
  done
  (( arch_ok )) && record "Architektur" PASS "$archs" || record "Architektur" FAIL "$archs"
  local sig=$(codesign -dv "$mount/$app_name" 2>&1 | grep -E '^Signature=' )
  local verify
  verify=$(codesign --verify --deep --strict "$mount/$app_name" 2>&1)
  if [[ $? == 0 && $sig == Signature=adhoc ]]; then
    record "Signatur" PASS "codesign --verify --deep --strict gültig, $sig"
  else
    record "Signatur" FAIL "${sig:-keine Signatur}; codesign: $(print -r -- "$verify" | head -2 | tr '\n' ' ')"
  fi
  detach "$mount"
  if install_from "$old_dmg" alt; then
    record "App nach Programme" PASS "$app, Version $(version_of "$app"), Quarantäne: $(quarantine_of "$app")"
  else
    record "App nach Programme" FAIL "$binary fehlt"
  fi
}

step_gatekeeper() {
  say "## Gatekeeper (O31-mac)"
  local q=$(quarantine_of "$app") valid=1
  if [[ $q == - ]]; then
    record "Quarantäne-Kennzeichen" "$( (( simulate_quarantine )) && print FAIL || print 'NICHT TESTBAR')" \
      "die installierte App trägt keins (DMG: $(quarantine_of "$old_dmg"))"
    return
  fi
  if (( simulate_quarantine )); then
    valid=0
    record "Quarantäne-Kennzeichen" PASS "$q vom DMG auf die App übertragen; DMG-Kennzeichen nachgestellt, Probe gilt nicht für O31-mac (F-O13-mac verlangt den Download mit Browser)"
  else
    record "Quarantäne-Kennzeichen" PASS "$q (aus dem DMG übernommen)"
  fi
  local gk=$(spctl --status 2>&1)
  [[ $gk == *enabled* ]] && record "Gatekeeper eingeschaltet" PASS "spctl --status: $gk" ||
    record "Gatekeeper eingeschaltet" FAIL "spctl --status: $gk (die Images von Cirrus Labs schalten es aus; run-in-tart.sh schaltet es ein)"
  local assess=$(spctl --assess --type execute --verbose=4 "$app" 2>&1)
  record "spctl --assess --verbose" INFO "${assess//$'\n'/; }"
  [[ $assess == *rejected* ]] && record "spctl lehnt ab" PASS "erwartet bei ad-hoc-Signatur ohne Notarisierung" ||
    record "spctl lehnt ab" FAIL "erwartet rejected"
  if command -v syspolicy_check >/dev/null; then
    record "syspolicy_check distribution" INFO "$(syspolicy_check distribution "$app" 2>&1 | grep -v '^$' | head -5 | tr '\n' ';')"
  fi
  if opens_unasked; then
    record "Erster Start blockiert" FAIL "die App startete ohne Warnung"
    stop_app
    return
  fi
  # Blocked means: a process exists but waits before its start (Gatekeeper holds it); an app
  # that cannot start at all leaves no process. The start without the flag below (or after
  # the way of the README) is the counterpart.
  local held=$(pgrep -f "$(bundle_pattern)MacOS/ragoxide" | head -1)
  if [[ -n $held ]]; then
    record "Erster Start blockiert" PASS "kein Start 10 s nach open, Prozess $held wartet vor dem Start ($(ps -o command= -p "$held" | grep -q AppTranslocation && print 'aus App Translocation' || print 'am Ort'))"
  else
    record "Erster Start blockiert" FAIL "kein Start und kein wartender Prozess: die App startet nicht, nicht von Gatekeeper gehalten"
  fi
  shot gatekeeper-warnung
  if (( ! interactive )); then
    record "Öffnen nach README" "NICHT TESTBAR" "braucht eine Person am Bildschirm ($(gatekeeper_hint))"
    (( valid )) || record "O31-mac" INFO "Probe wegen nachgestellter Quarantäne nicht gültig"
    if (( clear_quarantine )); then
      strip_quarantine
      if start_ready; then
        record "Gegenstück: Start ohne Kennzeichen" PASS "dieselbe App startet ohne Quarantäne (Blockade kam von Gatekeeper)"
        stop_app
      else
        record "Gegenstück: Start ohne Kennzeichen" FAIL "startet auch ohne Quarantäne nicht"
      fi
    fi
    return
  fi
  ask_text "Wortlaut der Meldung von Gatekeeper"
  record "Meldung von Gatekeeper" INFO "${REPLY:-nicht notiert}"
  pause "$(gatekeeper_hint)"
  shot gatekeeper-weg
  ask_text "Wortlaut weiterer Dialoge auf dem Weg (leer: keine)"
  [[ -n $REPLY ]] && record "Dialoge auf dem Weg" INFO "$REPLY"
  local begun=$(now_ms)
  while [[ -z $(pid_of) ]] && (( $(now_ms) - begun < 120000 )); do sleep 0.5; done
  if [[ -z $(pid_of) ]]; then
    record "Öffnen nach README" FAIL "App läuft 120 s nach dem Weg nicht"
    return
  fi
  record "Öffnen nach README" PASS "App läuft (PID $(pid_of)); Quarantäne danach: $(quarantine_of "$app")"
  sleep 5
  stop_app
  if start_ready; then
    record "Zweiter Start ohne Rückfrage" PASS "bereit ohne Dialog"
    stop_app
  else
    record "Zweiter Start ohne Rückfrage" FAIL "nicht bereit nach 60 s"
  fi
  (( valid )) || record "O31-mac" INFO "Weg durchlaufen, Probe wegen nachgestellter Quarantäne nicht gültig"
}

step_start() {
  say "## Start (O38-mac, O21-mac)"
  if ! start_through_gatekeeper start; then
    record "Start" FAIL "nicht bereit"
    return
  fi
  [[ -n ${pid:-} ]] || { record "Start" FAIL "nicht bereit nach 60 s"; return; }
  local user=$(ps -o user= -p "$pid" | tr -d ' ')
  [[ $user != root ]] && record "Start als normaler Benutzer" PASS "PID $pid läuft als $user, ohne Admin-Abfrage" ||
    record "Start als normaler Benutzer" FAIL "läuft als root"
  record "Prozesse der App" INFO "$(pgrep -P "$pid" | xargs -n1 ps -o comm= -p 2>/dev/null | xargs -n1 basename 2>/dev/null | tr '\n' ' ')"
  sleep 2
  shot start
  judge "Einrichtung zeigt sich" "Zeigt das Fenster die Einrichtung (Modelle bereitstellen)?"
  judge "Bibliothek bedienbar" "Lässt sich die Bibliothek öffnen und bedienen?"
  judge "Einstellungen bedienbar" "Lassen sich die Einstellungen öffnen und ändern (z. B. Sprache)?"
  shot einstellungen
  stop_app
}

step_programs() {
  say "## Programme im Bundle (O25-mac, Start in der Umgebung)"
  local server=$app/Contents/Resources/llama-server/llama-server
  local text code
  # stdin stays open: worker and watchdog end as soon as their stdin ends (ADR 0303).
  # At most 60 s each: a program of a bundle held by Gatekeeper waits forever.
  limited() {
    "$@" >"$work/limited.out" 2>&1 < <(sleep 70) &
    local p=$!
    if ! wait_pid "$p" 60; then kill -9 "$p" 2>/dev/null; wait "$p" 2>/dev/null; text="nach 60 s abgebrochen: $(<"$work/limited.out")"; return 124; fi
    wait "$p"; local rc=$?
    text=$(<"$work/limited.out")
    return $rc
  }
  limited "$server" --version; code=$?
  [[ $code == 0 && $text == *12359* ]] && record "llama-server startet" PASS "$(print -r -- "$text" | grep -m1 version)" ||
    record "llama-server startet" FAIL "Code $code: $(print -r -- "$text" | head -2 | tr '\n' ' ')"
  limited "$app/Contents/MacOS/kb-parse-worker"; code=$?
  [[ $code == 2 && $text == *usage* ]] && record "kb-parse-worker startet" PASS "Code 2 mit Hinweis zum Aufruf (Lader und Bibliotheken in Ordnung)" ||
    record "kb-parse-worker startet" FAIL "Code $code: $(print -r -- "$text" | head -2 | tr '\n' ' ')"
  limited "$app/Contents/MacOS/kb-llm-watchdog" "$server" --version; code=$?
  [[ $code == 0 && $text == *12359* ]] && record "kb-llm-watchdog startet llama-server" PASS "Code 0" ||
    record "kb-llm-watchdog startet llama-server" FAIL "Code $code: $(print -r -- "$text" | head -2 | tr '\n' ' ')"
}

step_models() {
  say "## Grundausstattung (O38-mac ab \"Grundausstattung übernehmen\")"
  if [[ ! -f $package/SHA256SUMS ]]; then
    record "Grundausstattung" "NICHT TESTBAR" "kein Modellpaket in der Freigabe"
    return
  fi
  stop_app
  if [[ $models_by == prefill ]]; then
    mkdir -p "$data/models"
    ditto "$package" "$data/models" 2>>"$runlog"
    rm -f "$data/models/SHA256SUMS"
    record "Offline-Paket über die Einrichtung" "NICHT TESTBAR" "vorbefüllter Modellordner (bis models-1, O38)"
  else
    if ! start_through_gatekeeper models; then record "Grundausstattung" FAIL "App nicht bereit"; return; fi
    pause "In der Einrichtung \"Offline-Paket\" wählen und den Ordner $package angeben; warten, bis alles übernommen ist."
    shot offline-paket
    stop_app
  fi
  local result
  result=$(cd "$data/models" 2>/dev/null && shasum -a 256 -c "$package/SHA256SUMS" 2>&1)
  if [[ $? == 0 ]]; then
    record "Modelldateien im Datenordner" PASS "$(wc -l <"$package/SHA256SUMS" | tr -d ' ') Dateien, SHA-256 gleich"
  else
    record "Modelldateien im Datenordner" FAIL "$(print -r -- "$result" | grep -v ': OK$' | head -3 | tr '\n' ';')"
  fi
  if start_ready; then
    shot nach-grundausstattung
    judge "Grundausstattung vollständig" "Zeigt die Einrichtung die Grundausstattung als vorhanden?"
    record "Einlesen, Frage, Zitat" MANUELL "Ordner aus corpus/ anmelden, Frage aus corpus/questions-sample.md, Zitat öffnen (Person; Antwortmodell nötig)"
    stop_app
  else
    record "Start mit Grundausstattung" FAIL "nicht bereit"
  fi
}

step_restart() {
  say "## Beenden und wieder öffnen (O38-mac)"
  start_ready || { record "Neustart" FAIL "nicht bereit"; return; }
  pause "Optional: jetzt einen Chat anlegen oder eine Einstellung ändern (bleibt für Aktualisieren und Zurück)."
  stop_app
  snapshot "$out/snapshot-restart-before.txt"
  if start_ready; then
    record "Wieder öffnen" PASS "bereit, kein Startfehler ($(lines 'start failed') im Protokoll)"
    judge "Chat und Bibliothek erhalten" "Sind Chats, Bibliothek und Einstellungen wie vorher?"
    stop_app
    snapshot "$out/snapshot-restart-after.txt"
    local lost=$(compare_snapshots "$out/snapshot-restart-before.txt" "$out/snapshot-restart-after.txt")
    [[ -z $lost ]] && record "Daten nach dem Neustart" PASS "Modelle, Tabellen, Index unverändert vorhanden" ||
      record "Daten nach dem Neustart" FAIL "$lost"
  else
    record "Wieder öffnen" FAIL "nicht bereit"
  fi
}

step_update() {
  say "## Aktualisieren (O26-mac)"
  local mount new_version
  mount=$(attach "$new_dmg") && new_version=$(version_of "$mount/$app_name") && detach "$mount"
  local old_version=$(version_of "$app")
  [[ -n $old_version ]] || { record "Aktualisieren" FAIL "keine installierte App"; return; }
  start_ready || { record "Aktualisieren" FAIL "alte App nicht bereit"; return; }
  stop_app
  snapshot "$out/snapshot-update-before.txt"
  start_ready || return
  say "  alte App läuft (PID $pid), jetzt ersetzen"
  if [[ $install_by == finder ]] && (( interactive )); then
    install_from "$new_dmg" neu
    record "Ersetzen bei laufender App" INFO "Verhalten von Finder/macOS: siehe Eintrag \"neu: Hineinziehen im Finder\""
    stop_app
  else
    record "Ersetzen bei laufender App" MANUELL "mit --install-by finder beobachten; das Skript beendet die App vorher"
    stop_app
    install_from "$new_dmg" neu
  fi
  local installed=$(version_of "$app")
  [[ $installed == $new_version && $installed != $old_version ]] &&
    record "Neue Fassung installiert" PASS "$old_version -> $installed, Quarantäne: $(quarantine_of "$app")" ||
    record "Neue Fassung installiert" FAIL "erwartet $new_version, gefunden ${installed:-nichts}"
  if start_through_gatekeeper update && [[ -n ${pid:-} ]]; then
    record "Start nach dem Aktualisieren" PASS "$(grep 'start, version' "$log" | tail -1 | sed 's/^[^ ]* //')"
    shot nach-aktualisieren
    judge "Chats und Einstellungen nach dem Aktualisieren" "Sind Chats, Bibliothek und Einstellungen erhalten?"
    stop_app
    snapshot "$out/snapshot-update-after.txt"
    local lost=$(compare_snapshots "$out/snapshot-update-before.txt" "$out/snapshot-update-after.txt")
    [[ -z $lost ]] && record "Daten nach dem Aktualisieren" PASS "Modelle (SHA-256), Tabellen (Zeilen), Index erhalten" ||
      record "Daten nach dem Aktualisieren" FAIL "$lost"
  else
    record "Start nach dem Aktualisieren" FAIL "nicht bereit"
  fi
}

step_downgrade() {
  say "## Zurück auf die ältere Fassung (O27-mac)"
  stop_app
  [[ -f $db ]] || { record "Zurück" FAIL "keine Datenbank $db"; return; }
  local schema=$(sqlite3 -readonly "$db" "pragma user_version")
  if [[ $newer_db == simulate ]]; then
    sqlite3 "$db" "pragma user_version = 999" || { record "Zurück" FAIL "user_version nicht setzbar"; return; }
    record "Neuere Datenbank" INFO "nachgestellt: user_version $schema -> 999 (wie a_database_of_a_newer_version_ends_the_start_and_stays_unchanged)"
  else
    record "Neuere Datenbank" INFO "user_version $schema (von der neueren App geschrieben)"
  fi
  local before=$(tree_hash) newer_app=$(version_of "$app")
  install_from "$old_dmg" alt-zurueck || { record "Zurück" FAIL "ältere App nicht installiert"; return; }
  record "Ältere Fassung installiert" INFO "$newer_app -> $(version_of "$app")"
  local failed=$(lines "start failed") code="nicht erfasst" p="" own=0
  if [[ $(quarantine_of "$app") == - ]]; then
    if (( custom_home )); then HOME=$home TMPDIR=$out/tmp/ "$binary" >>"$runlog" 2>&1 &
    else "$binary" >>"$runlog" 2>&1 &
    fi
    p=$!
    own=1
  else
    start_through_gatekeeper zurueck >/dev/null
    p=$(pid_of)
  fi
  local begun=$(now_ms)
  while (( $(lines "start failed") <= failed )) && (( $(now_ms) - begun < 60000 )); do sleep 0.2; done
  local kind=$(grep 'start failed' "$log" | tail -1 | sed 's/.*start failed: //')
  sleep 1
  shot zurueck-meldung
  if (( interactive )); then
    ask_text "Wortlaut der Meldung"
    record "Meldung beim Start" INFO "${REPLY:-nicht notiert}"
    pause "Meldung mit OK schließen."
  fi
  local killed=0
  if [[ -n $p ]] && ! wait_pid "$p" $(( interactive ? 120 : 5 )); then
    say "  Dialog wartet ohne Person; Prozess wird beendet"
    killed=1
    kill "$p" 2>/dev/null; wait_pid "$p" 5 || kill -9 "$p" 2>/dev/null
  fi
  if (( own )); then
    wait "$p"; local rc=$?
    (( killed )) && code="nicht erfasst (Dialog per kill beendet)" || code=$rc
  fi
  [[ $kind == DatabaseNewer ]] && record "Meldung nach ADR 0119" PASS "start failed: $kind, Ausgangscode $code (erwartet 13)" ||
    record "Meldung nach ADR 0119" FAIL "Protokoll: ${kind:-kein Startfehler}"
  local after=$(tree_hash)
  [[ $after == $before ]] && record "Datenbank unverändert" PASS "SHA-256 des Datenordners (ohne logs/) gleich" ||
    record "Datenbank unverändert" FAIL "Datenordner geändert"
  record "Index im neueren Format umbenannt" "NICHT TESTBAR" "[Stufe 2]; braucht eine Fassung mit neuerem Indexformat"
  [[ $newer_db == simulate ]] && sqlite3 "$db" "pragma user_version = $schema"
  install_from "$new_dmg" neu-wieder || return
  if start_through_gatekeeper weiter && [[ -n ${pid:-} ]]; then
    record "Weiter mit der neueren Fassung" PASS "bereit ($(version_of "$app"))"
    stop_app
  else
    record "Weiter mit der neueren Fassung" FAIL "nicht bereit"
  fi
}

step_remove() {
  say "## Entfernen (O28-mac)"
  stop_app
  local before=$(tree_hash) trash=$home/.Trash
  mkdir -p "$trash"
  local target=$trash/$app_name
  [[ -e $target ]] && target=$trash/RagOxide-$(date +%s).app
  mv "$app" "$target" && [[ ! -e $app ]] &&
    record "App in den Papierkorb" PASS "nach ${target/#$home/~}" || record "App in den Papierkorb" FAIL "$app noch da"
  [[ -z $(pgrep -f "$(bundle_pattern)MacOS/ragoxide") ]] && record "Kein Prozess" PASS "" || record "Kein Prozess" FAIL "RagOxide läuft"
  [[ -d $data && $(tree_hash) == $before ]] && record "Daten bleiben" PASS "${data/#$home/~} unverändert" ||
    record "Daten bleiben" FAIL "Datenordner fehlt oder geändert"
  local web=""
  for place in "$home/Library/WebKit/$id" "$home/Library/Caches/$id"; do [[ -e $place ]] && web+="${place/#$home/~} "; done
  record "Daten der Web-Ansicht" INFO "${web:-keine unter dem HOME der App}"
  if (( purge )); then
    rm -rf "$data" "$home/Library/WebKit/$id" "$home/Library/Caches/$id"
    [[ ! -e $data ]] && record "Daten nach README entfernt" PASS "Datenordner, WebKit und Caches gelöscht" ||
      record "Daten nach README entfernt" FAIL "Reste unter $data"
  fi
}

# ---------------------------------------------------------------- network (O35-mac)

app_commands=(ragoxide kb-parse-worker llama-server kb-llm-watchdog)
allowed_hosts=(huggingface.co cdn-lfs.huggingface.co cdn-lfs.hf.co cdn-lfs-us-1.hf.co cas-bridge.xethub.hf.co
  github.com objects.githubusercontent.com release-assets.githubusercontent.com codeload.github.com)

sampler() {
  local uid=$(id -u) ts phase
  while [[ -e $out/net.running ]]; do
    ts=$(date +%H:%M:%S); phase=$(<"$out/net.phase")
    lsof -nP -i -a -u "$uid" -F pcPn 2>/dev/null |
      awk -v ts="$ts" -v ph="$phase" '/^p/{pid=substr($0,2)} /^c/{cmd=substr($0,2)} /^P/{proto=substr($0,2)} /^n/ && (cmd ~ /^(ragoxide|kb-parse-worker|llama-server|kb-llm-watchdog)$/ || cmd ~ /^com\.apple\.WebKit/) {print ts"\t"ph"\t"cmd"\t"pid"\t"proto"\t"substr($0,2)}'
    sleep 1
  done >>"$out/net-lsof.tsv"
}
is_loopback() { [[ $1 == (127.*|\[::1\]*|localhost*|::1*) ]]; }
step_net() {
  say "## Netzmitschnitt (O35-mac)"
  [[ -x $binary ]] || { record "Netzmitschnitt" FAIL "keine installierte App"; return; }
  : >"$out/net-lsof.tsv"
  print start >"$out/net.phase"
  touch "$out/net.running"
  sampler &
  local sampler_pid=$!
  record "Methode" INFO "lsof -nP -i je Sekunde, Prozesse der App und der WKWebView (net-lsof.tsv); DNS läuft über mDNSResponder und ist nicht zugeordnet"
  if ! start_through_gatekeeper net || [[ -z ${pid:-} ]]; then
    record "Netzmitschnitt" FAIL "App nicht bereit"
    rm -f "$out/net.running"; wait "$sampler_pid"
    return
  fi
  print "setup$( (( download )) && print -- -download)" >"$out/net.phase"
  if (( interactive )); then
    pause "Einrichtung durchgehen$( (( download )) && print ' und die Grundausstattung laden')."
  else
    record "Einrichtung im Netzmitschnitt" "NICHT TESTBAR" "ohne Person nicht bedient; 20 s Fenster offen ohne Eingabe"
    sleep 20
  fi
  print idle >"$out/net.phase"
  say "  Leerlauf $idle s"
  sleep "$idle"
  print quit >"$out/net.phase"
  stop_app
  sleep 5
  rm -f "$out/net.running"
  wait "$sampler_pid"

  local -A allowed_ip
  local h ip
  for h in $allowed_hosts; do
    for ip in $(dscacheutil -q host -a name "$h" 2>/dev/null | awk '/^ip(v6)?_address/ {print $2}'); do allowed_ip[$ip]=$h; done
  done
  local app_bad="" app_ok="" web="" line ts phase cmd p proto name remote
  local -A seen
  while IFS=$'\t' read -r ts phase cmd p proto name; do
    [[ -n ${seen[$cmd/$phase/$name]:-} ]] && continue
    seen[$cmd/$phase/$name]=1
    if [[ $name == *-\>* ]]; then remote=${name#*->}; else remote=""; fi
    if (( ${app_commands[(I)$cmd]} )); then
      if [[ -z $remote ]]; then
        is_loopback "$name" && app_ok+="$cmd lauscht $name; " || app_bad+="$cmd lauscht auf $name ($phase); "
      elif is_loopback "$remote"; then
        app_ok+="$cmd -> $remote; "
      else
        ip=${${remote%:*}#\[}; ip=${ip%\]}
        if [[ $phase == setup-download && -n ${allowed_ip[$ip]:-} ]]; then
          app_ok+="$cmd -> $remote (${allowed_ip[$ip]}, Download); "
        else
          app_bad+="$cmd -> $remote ($phase$( [[ -n ${allowed_ip[$ip]:-} ]] && print ", ${allowed_ip[$ip]}")); "
        fi
      fi
    elif [[ $cmd == com.apple.WebKit* && -n $remote ]] && ! is_loopback "$remote"; then
      web+="$cmd -> $remote ($phase); "
    fi
  done <"$out/net-lsof.tsv"
  print -r -- "${app_ok//; /$'\n'}" | grep . | sort -u >"$out/net-app-allowed.txt"
  local n_ok=$(grep -c . "$out/net-app-allowed.txt")
  [[ -z $app_bad ]] && record "Prozesse der App nur 127.0.0.1" PASS "$( (( n_ok )) && print "$n_ok Sockets nur auf 127.0.0.1 (net-app-allowed.txt)" || print 'keine Sockets der App beobachtet')" ||
    record "Prozesse der App nur 127.0.0.1" FAIL "$app_bad"
  if [[ -n $web ]]; then
    local named=""
    for remote in ${(u)${(s:; :)web}}; do
      ip=${${${remote#*-> }%:* *}#\[}; ip=${ip%\]}
      named+="$remote [$(host -W 2 "$ip" 2>/dev/null | awk '/pointer/ {print $NF}' | head -1)]; "
    done
    record "Verbindungen der WKWebView" INFO "$named (nach ADR 0099 ins Handbuch; Zuordnung zu RagOxide prüfen, andere Apps nutzen dieselben Prozessnamen)"
  else
    record "Verbindungen der WKWebView" INFO "keine nach außen"
  fi
  (( idle >= 600 )) || record "Leerlauf 10 Minuten" INFO "nur $idle s (für O35-mac 600 s)"
}

for s in $step_list; do "step_$s"; done
if [[ -n $(pid_of) ]]; then stop_app; fi

{
  print
  print "Ergebnis: $(grep -c '| PASS |' "$protocol") PASS, $fails FAIL, $(grep -c '| MANUELL |' "$protocol") MANUELL, $(grep -c '| NICHT TESTBAR |' "$protocol") NICHT TESTBAR"
} >>"$protocol"
say "Protokoll: $protocol"
tail -1 "$protocol"
(( fails == 0 ))
