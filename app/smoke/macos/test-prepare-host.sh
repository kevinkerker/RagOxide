#!/bin/zsh
# Test of prepare-host.sh without a real build (B14, review of 2026-12-26): builds a tiny
# ad-hoc signed RagOxide.app in a DMG and checks that every run leaves nothing in its
# TMPDIR, after success and after an error once the work folder exists.
#
#   app/smoke/macos/test-prepare-host.sh
#
# Needs macOS (hdiutil, codesign, PlistBuddy). Writes only below a temporary folder.
set -u

here=${0:A:h}
root=$(mktemp -d "${TMPDIR:-/tmp/}ragoxide-test-prepare.XXXXXX")
trap 'rm -rf "$root"' EXIT
fails=0
check() {
  if eval "$2"; then print -r -- "ok   $1"; else print -r -- "FAIL $1"; (( fails++ )); fi
}

# A minimal app: Info.plist with the version and /usr/bin/true as program, signed ad hoc.
app=$root/src/RagOxide.app
mkdir -p "$app/Contents/MacOS"
cp /usr/bin/true "$app/Contents/MacOS/ragoxide"
/usr/libexec/PlistBuddy -c "Add :CFBundleIdentifier string dev.kerker.ragoxide.test" \
  -c "Add :CFBundleExecutable string ragoxide" -c "Add :CFBundleShortVersionString string 0.1.0" \
  -c "Add :CFBundleVersion string 0.1.0" -c "Add :CFBundlePackageType string APPL" \
  "$app/Contents/Info.plist" >/dev/null
codesign --force --sign - "$app" 2>/dev/null
ln -s /Applications "$root/src/Applications"
hdiutil create -quiet -volname "RagOxide 0.1.0" -srcfolder "$root/src" -fs HFS+ -format ULFO "$root/test.dmg"

tmp=$root/tmp
mkdir -p "$tmp"

# 1. Success: derived newer DMG, nothing left in TMPDIR.
TMPDIR=$tmp/ "$here/prepare-host.sh" --dmg "$root/test.dmg" --out "$root/out1" >"$root/run1.log" 2>&1
code=$?
check "Lauf mit abgeleiteter Fassung endet mit 0" "(( code == 0 ))"
check "old.dmg und new.dmg vorhanden" "[[ -f $root/out1/dmg/old.dmg && -f $root/out1/dmg/new.dmg ]]"
check "TMPDIR nach dem Lauf leer" "[[ -z \$(print -l $tmp/*(DN)) ]]"
check "kein Image mehr eingehängt" "! hdiutil info | grep -q '$tmp'"

# 2. Error after the work folder exists (missing --models folder): non-zero, TMPDIR empty.
TMPDIR=$tmp/ "$here/prepare-host.sh" --dmg "$root/test.dmg" --out "$root/out2" \
  --models "$root/missing" >"$root/run2.log" 2>&1
code=$?
check "Fehler bei fehlendem Modellordner endet nicht mit 0" "(( code != 0 ))"
check "TMPDIR nach dem Fehler leer" "[[ -z \$(print -l $tmp/*(DN)) ]]"
check "kein Image mehr eingehängt nach dem Fehler" "! hdiutil info | grep -q '$tmp'"

(( fails )) && { print "test-prepare-host: $fails FAIL"; cat "$root"/run*.log; exit 1; }
print "test-prepare-host: alle Prüfungen bestanden"
