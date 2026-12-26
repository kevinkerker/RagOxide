#!/bin/zsh
# Fills the shared folder for the smoke test in the macOS VM (B14, F-O13-mac). Runs on the
# host (needs python3 3.11 or newer for models.toml):
#
#   app/smoke/macos/prepare-host.sh --dmg <RagOxide_<v>_aarch64.dmg> --out <empty folder>
#       [--old-dmg <older DMG>] [--models <offline package>]... [--release-assets <folder>]
#
#   --dmg             the DMG under test
#   --old-dmg         an older DMG for updating and going back; without it the script
#                     derives a newer copy of --dmg (version +0.0.1 in Info.plist, signed
#                     ad hoc again) and the DMG under test plays the older one
#   --models DIR      offline package in the layout <entry id>/<file path> (ADR 0049); may
#                     be given more than once
#   --release-assets DIR
#                     the files of the release models-1 as named in the source of
#                     models.toml (`asset`), e.g. model_q8_acc4.onnx
#
# Writes <out>/dmg/old.dmg, <out>/dmg/new.dmg, <out>/models/<id>/<path> with SHA256SUMS
# (only files whose size and SHA-256 equal models.toml), <out>/smoke-macos.sh and
# <out>/MANIFEST.txt. Changes nothing outside <out> (temporary files in $TMPDIR).
set -euo pipefail
setopt null_glob

die() { print -r -- "prepare-host: $*" >&2; exit 2; }
here=${0:A:h}
repo=${here:h:h:h}
dmg="" old_dmg="" out="" assets=""
models=()
while (( $# )); do
  case $1 in
    --dmg) dmg=${2:?}; shift ;;
    --old-dmg) old_dmg=${2:?}; shift ;;
    --out) out=${2:?}; shift ;;
    --models) models+=(${2:?}); shift ;;
    --release-assets) assets=${2:?}; shift ;;
    -h|--help) sed -n '2,/^set -euo/p' "$0" | sed '$d; s/^# \{0,1\}//'; exit 0 ;;
    *) die "unknown option $1" ;;
  esac
  shift
done
[[ -f $dmg ]] || die "--dmg missing or not a file"
[[ -n $out ]] || die "--out missing"
[[ -z $old_dmg || -f $old_dmg ]] || die "--old-dmg not a file"
[[ -d $out && -n $(print -l $out/*(DN)) ]] && die "$out is not empty"
mkdir -p "$out/dmg" "$out/models"
out=${out:A}
work=$(mktemp -d "${TMPDIR:-/tmp/}ragoxide-prepare.XXXXXX")
# Must not stop early: under set -e a failing detach (folder already detached) would end the
# trap before rm -rf and leave the unpacked app (about 300 MB) behind.
cleanup() {
  setopt local_options no_err_exit
  local m
  for m in $work/mnt*(N); do
    hdiutil detach -quiet -force "$m" 2>/dev/null || true
  done
  rm -rf "$work"
}
trap cleanup EXIT
manifest=$out/MANIFEST.txt
note() { print -r -- "$*" | tee -a "$manifest"; }

attach() {
  mkdir -p "$2"
  hdiutil attach -nobrowse -readonly -noautoopen -mountpoint "$2" "$1" >/dev/null
}
version_of() { /usr/libexec/PlistBuddy -c "Print :CFBundleShortVersionString" "$1/Contents/Info.plist"; }

note "# Freigabe für den Smoke-Test macOS"
note "Erstellt: $(date '+%Y-%m-%d %H:%M'), Repo-Stand $(git -C "$repo" rev-parse --short HEAD)"

# ---------------------------------------------------------------- DMGs

attach "$dmg" "$work/mnt"
version=$(version_of "$work/mnt/RagOxide.app")
if [[ -n $old_dmg ]]; then
  hdiutil detach -quiet "$work/mnt"
  cp "$old_dmg" "$out/dmg/old.dmg"
  cp "$dmg" "$out/dmg/new.dmg"
  attach "$old_dmg" "$work/mnt-old"
  note "DMG alt: ${old_dmg:t}, Version $(version_of "$work/mnt-old/RagOxide.app")"
  hdiutil detach -quiet "$work/mnt-old"
  note "DMG neu: ${dmg:t}, Version $version"
else
  # A newer copy of the same build: only Info.plist changes, so updating and going back
  # test the replacement and the data, not a migration. The program still logs its own
  # Cargo version.
  parts=(${(s:.:)version})
  newer="${parts[1]}.${parts[2]}.$(( ${parts[3]%%[^0-9]*} + 1 ))"
  stage=$work/stage
  mkdir -p "$stage"
  ditto "$work/mnt" "$stage"
  hdiutil detach -quiet "$work/mnt"
  plist=$stage/RagOxide.app/Contents/Info.plist
  /usr/libexec/PlistBuddy -c "Set :CFBundleShortVersionString $newer" -c "Set :CFBundleVersion $newer" "$plist"
  codesign --force --sign - "$stage/RagOxide.app" 2>/dev/null
  codesign --verify --deep --strict "$stage/RagOxide.app" || die "derived app does not verify"
  hdiutil create -quiet -volname "RagOxide $newer" -srcfolder "$stage" -fs HFS+ -format ULFO \
    "$out/dmg/new.dmg"
  hdiutil verify -quiet "$out/dmg/new.dmg"
  cp "$dmg" "$out/dmg/old.dmg"
  note "DMG alt: ${dmg:t}, Version $version (geprüfter Bau)"
  note "DMG neu: abgeleitet, Version $newer nur in Info.plist, ad hoc neu signiert (derselbe Bau; Protokoll der App nennt weiter $version)"
fi
(cd "$out/dmg" && shasum -a 256 old.dmg new.dmg) | sed 's/^/  /' | tee -a "$manifest"

# ---------------------------------------------------------------- models

if (( ${#models} )) || [[ -n $assets ]]; then
  for m in $models; do [[ -d $m ]] || die "--models $m is not a folder"; done
  [[ -z $assets || -d $assets ]] || die "--release-assets $assets is not a folder"
  python3 -I -c 'import sys; sys.exit(sys.version_info < (3, 11))' || die "needs python3 3.11 or newer"
  found=0 missing=0
  : >"$out/models/SHA256SUMS"
  while IFS=$'\t' read -r entry file_path sha size asset; do
    candidates=()
    for m in $models; do candidates+=("$m/$entry/$file_path"); done
    [[ -n $assets && -n $asset ]] && candidates+=("$assets/$asset")
    hit=""
    for c in $candidates; do
      [[ -f $c && -n $sha && $(stat -f %z "$c") == "$size" ]] || continue
      [[ $(shasum -a 256 "$c" | cut -d' ' -f1) == "$sha" ]] && { hit=$c; break; }
      print -r -- "  Prüfsumme falsch, übergangen: $c" >&2
    done
    if [[ -n $hit ]]; then
      mkdir -p "$out/models/$entry/${file_path:h}"
      cp -c "$hit" "$out/models/$entry/$file_path" 2>/dev/null || cp "$hit" "$out/models/$entry/$file_path"
      print -r -- "$sha  $entry/$file_path" >>"$out/models/SHA256SUMS"
      (( ++found ))
    else
      (( ++missing ))
      print -r -- "$entry/$file_path" >>"$work/missing"
    fi
  done < <(python3 -I - "$repo/models.toml" <<'PY'
import sys, tomllib
with open(sys.argv[1], "rb") as f:
    manifest = tomllib.load(f)
for entry in manifest.get("models", []):
    for file in entry.get("files", []):
        source = file.get("source")
        asset = source.get("asset", "") if isinstance(source, dict) else ""
        print("\t".join([entry["id"], file["path"], file.get("sha256", ""),
                         str(file.get("size_bytes", "")), asset]))
PY
  )
  note "Modellpaket: $found Dateien mit Prüfsumme nach models.toml, $missing Dateien von models.toml nicht in den Quellen"
  if [[ -s $work/missing ]]; then
    note "  fehlende Einträge: $(cut -d/ -f1 "$work/missing" | sort -u | tr '\n' ' ')"
  fi
  (( found )) || rm -f "$out/models/SHA256SUMS"
else
  note "Modellpaket: keines (Schritt models wird NICHT TESTBAR)"
fi

cp "$here/smoke-macos.sh" "$out/smoke-macos.sh"
chmod +x "$out/smoke-macos.sh"
note "Skript: smoke-macos.sh (SHA-256 $(shasum -a 256 "$out/smoke-macos.sh" | cut -c1-16)…)"
print
print "Fertig. In der VM: \"/Volumes/My Shared Files/smoke/smoke-macos.sh\" --help"
