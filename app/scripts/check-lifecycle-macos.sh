#!/bin/zsh
# Checks start, single instance and end of the built app on macOS (B13: O15-mac, O16-mac,
# O17-mac, O18-mac in part, O11-mac in part). Usage:
#
#   app/scripts/check-lifecycle-macos.sh <RagOxide.app> <empty output folder>
#
# The app runs with HOME and TMPDIR inside the output folder, so its data folder
# (`~/Library/Application Support/dev.kerker.ragoxide`) and temporary files are its own
# and the data of the user stay untouched. Needs no accessibility rights: the app ends
# through `NSRunningApplication.terminate`, which sends the same quit event as ⌘Q, the
# menu, the Dock and logging out. Closing the last window and the keys of the Edit menu
# need a person (or accessibility rights) and are not part of this script.
set -u

app=${1:?path of RagOxide.app}
app=$(cd "$app" && pwd -P)
out=${2:?empty output folder}
id=dev.kerker.ragoxide
binary="$app/Contents/MacOS/ragoxide"
mkdir -p "$out/home" "$out/tmp"
out=$(cd "$out" && pwd -P)
home="$out/home"
data="$home/Library/Application Support/$id"
log="$data/logs/ragoxide.log"
socket="/tmp/${id//./_}_si.sock"
report="$out/report.txt"
: >"$report"

say() { print -r -- "$*" | tee -a "$report"; }
pids() { pgrep -f "^$binary" | tr '\n' ' '; }
count() { pgrep -f "^$binary" | wc -l | tr -d ' '; }
now_ms() { perl -MTime::HiRes=time -e 'printf "%d\n", time*1000'; }
frontmost() {
  osascript -l JavaScript -e 'ObjC.import("AppKit"); $.NSWorkspace.sharedWorkspace.frontmostApplication.bundleIdentifier.js'
}
activate_finder() {
  osascript -l JavaScript -e 'ObjC.import("AppKit"); var a = $.NSRunningApplication.runningApplicationsWithBundleIdentifier("com.apple.finder"); if (a.count > 0) a.objectAtIndex(0).activateWithOptions(0); "";' >/dev/null
}
terminate() {
  osascript -l JavaScript -e "ObjC.import('AppKit'); var a = \$.NSRunningApplication.runningApplicationsWithBundleIdentifier('$id'); for (var i = 0; i < a.count; i++) a.objectAtIndex(i).terminate; a.count;"
}
windows_of() {
  # On-screen windows of the process (layer 0), without names (no screen recording).
  osascript -l JavaScript -e "ObjC.import('CoreGraphics'); var l = ObjC.castRefToObject(\$.CGWindowListCopyWindowInfo(1, 0)); var n = 0; for (var i = 0; i < l.count; i++) { var w = l.objectAtIndex(i); if (w.objectForKey('kCGWindowOwnerPID').js == $1 && w.objectForKey('kCGWindowLayer').js == 0) n++; } n;"
}
launch() {
  open --env "HOME=$home" --env "TMPDIR=$out/tmp/" "$@"
}
wait_ready() {
  local before=$1 begun=$(now_ms)
  while (( $(readies) <= before )); do
    if grep -q "start failed" "$log" 2>/dev/null; then say "FEHLER: start failed"; return 1; fi
    if (( $(now_ms) - begun > 60000 )); then say "FEHLER: nicht bereit nach 60 s"; return 1; fi
    sleep 0.2
  done
}
lines() { local n=$(grep -c "$1" "$log" 2>/dev/null); print ${n:-0}; }
readies() { lines "ready after"; }
starts() { lines "start, version"; }
wait_gone() {
  local begun=$1
  while (( $(count) > 0 )); do
    if (( $(now_ms) - begun > 20000 )); then say "FEHLER: läuft 20 s nach dem Beenden noch"; return 1; fi
    sleep 0.05
  done
  say "  beendet nach $(( $(now_ms) - begun )) ms (Prozessliste leer)"
}
start_app() {
  local before=$(readies)
  launch "$app"
  wait_ready "$before" || exit 1
  sleep 1
  say "  läuft: PID $(pids), bereit: $(grep 'ready after' "$log" | tail -1 | sed 's/.*ready/ready/')"
}

say "# Lebenszyklus der gebauten App"
say "App: $(basename "$app"), macOS $(sw_vers -productVersion), $(date '+%Y-%m-%d %H:%M')"
if (( $(count) > 0 )); then say "FEHLER: RagOxide läuft schon ($(pids)); bitte beenden"; exit 1; fi
find "$app" -type f -exec shasum -a 256 {} + | sort >"$out/app-before.sha"
touch "$out/marker"

say "## 1 Start"
start_app
pid=$(pids | tr -d ' ')
say "  Fenster auf dem Bildschirm: $(windows_of "$pid")"
say "  Socket der Einzelinstanz: $( [[ -S $socket ]] && print vorhanden || print fehlt)"

say "## 2 Einzelinstanz (O15-mac)"
for way in "open -n" "open" "Programmdatei"; do
  activate_finder; sleep 1; was=$(frontmost)
  s=$(starts); code=-
  case $way in
    "open -n") launch -n "$app" ;;
    "open") launch "$app" ;;
    *) HOME="$home" TMPDIR="$out/tmp/" "$binary"; code=$? ;;
  esac
  sleep 3
  say "  $way: Prozesse $(count) (PID $(pids)), neue Starts im Protokoll $(( $(starts) - s )), Ausgangscode $code, vorn: $was -> $(frontmost)"
done

say "## 3 Beenden über die Aufforderung von macOS (⌘Q, Menü, Dock, Abmelden; O16-mac, O17-mac)"
t=$(now_ms); say "  terminate an $(terminate) Prozess"
wait_gone "$t"
say "  Protokoll: $(grep -E 'exit requested|shutdown' "$log" | tail -2 | sed 's/^[^ ]* //' | tr '\n' ';')"
say "  Socket danach: $( [[ -e $socket ]] && print vorhanden || print entfernt)"

say "## 4 Neustart nach dem Beenden (Datenbank und Index ohne Fehler)"
start_app
t=$(now_ms); terminate >/dev/null; wait_gone "$t"

say "## 5 Harter Abbruch (kill -9) und Neustart (O18-mac, Teil App)"
start_app
pid=$(pids | tr -d ' ')
kill -9 "$pid"; sleep 1
say "  nach kill -9: Prozesse $(count), Socket $( [[ -e $socket ]] && print 'bleibt (verwaist)' || print entfernt)"
start_app
say "  zweiter Start nach kill -9 übernimmt die Einzelinstanz: Prozesse $(count)"
t=$(now_ms); terminate >/dev/null; wait_gone "$t"
say "  Startfehler im Protokoll: $(grep -c 'start failed' "$log")"

say "## 6 Dateien (O11-mac, Teil)"
say "  neu unter HOME (ohne Datenordner):"
find "$home" -newer "$out/marker" -not -path "$data*" | sed "s|^$home|  ~|" | tee -a "$report" >/dev/null
say "  Datenordner:"
find "$data" -maxdepth 1 | sed "s|^$data|  <Daten>|" | sort | tee -a "$report" >/dev/null
say "  TMPDIR nach dem Ende: $(find "$out/tmp" -mindepth 1 | wc -l | tr -d ' ') Einträge"
find "$out/tmp" -mindepth 1 | sed "s|^$out/tmp|  \$TMPDIR|" | tee -a "$report" >/dev/null
say "  Orte der WKWebView (vom System, unabhängig von HOME und TMPDIR):"
for place in ~/Library/WebKit/$id ~/Library/Caches/$id $(getconf DARWIN_USER_CACHE_DIR)*ragoxide*(N) $(getconf DARWIN_USER_TEMP_DIR)*ragoxide*(N); do
  [[ -e $place ]] && say "  $place: $(find "$place" -type f | wc -l | tr -d ' ') Dateien"
done
find "$app" -type f -exec shasum -a 256 {} + | sort >"$out/app-after.sha"
say "  .app unverändert: $(cmp -s "$out/app-before.sha" "$out/app-after.sha" && print ja || print NEIN)"
say "  codesign --verify --deep --strict: $(codesign --verify --deep --strict "$app" 2>&1 && print gültig)"
say "  übrige Prozesse: $(count)"
