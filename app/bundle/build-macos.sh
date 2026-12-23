#!/usr/bin/env bash
# Builds the macOS package of the app: an ad-hoc signed RagOxide.app for Apple silicon
# and a DMG around it (ADR 0302; F-O7-mac, F-O11-mac, F-O12-mac in docs/abnahme-app.md).
#
#   app/bundle/build-macos.sh
#
# Needs macOS on arm64 with Xcode command line tools, the Rust toolchain of the repo,
# protoc, Node 24 with pnpm 12 (ui/package.json) and cargo-about. Writes only below
# target/macos-bundle and target/release:
#
#   download/                 the llama.cpp archive of models.toml (kept as a cache)
#   llama-server/             llama-server, its libraries and the archive's licenses
#   bin/                      kb-parse-worker and kb-llm-watchdog for the Tauri bundler
#   THIRD-PARTY-NOTICES.txt   the notices file (F-O12, ADR 0272)
#   RagOxide_<v>_aarch64.dmg  the DMG: app, link to /Applications, LICENSE.md, notices
#   SHA256SUMS                checksums of DMG and notices file
#   app-files.sha256          every file of the .app with SHA-256 (O23-mac)
#
# The release profile comes from environment variables as in F-O11; preset values can be
# overridden from outside.
set -euo pipefail

die() {
  echo "build-macos: $*" >&2
  exit 1
}
step() { echo "==> $*"; }

[[ "$(uname -s)" == Darwin && "$(uname -m)" == arm64 ]] || die "needs macOS on arm64"

repo=$(cd "$(dirname "$0")/../.." && pwd)
# Fixed: app/bundle/tauri.macos-release.json names these folders.
out=$repo/target/macos-bundle
target_triple=aarch64-apple-darwin
# The runtime of llama-server for macOS arm64 (kb_llm::server_runtime_id, ADR 0304).
runtime_id=llama-server-macos-arm64

# No LTO: thin LTO fails to link the app (___isPlatformVersionAtLeast from the CoreML part
# of ONNX Runtime is missing), and with libclang_rt.osx.a linked by hand the program was
# larger (247.6 MB instead of 240.5 MB).
export CARGO_PROFILE_RELEASE_LTO=${CARGO_PROFILE_RELEASE_LTO:-false}
export CARGO_PROFILE_RELEASE_STRIP=${CARGO_PROFILE_RELEASE_STRIP:-symbols}
export CARGO_PROFILE_RELEASE_CODEGEN_UNITS=${CARGO_PROFILE_RELEASE_CODEGEN_UNITS:-16}
export CARGO_PROFILE_RELEASE_OPT_LEVEL=${CARGO_PROFILE_RELEASE_OPT_LEVEL:-3}
# Stripped symbols break proc macros on macOS ("can't find crate"); build scripts and
# proc macros do not ship.
export CARGO_PROFILE_RELEASE_BUILD_OVERRIDE_STRIP=${CARGO_PROFILE_RELEASE_BUILD_OVERRIDE_STRIP:-false}

conf=$repo/app/tauri.conf.json
version=$(node -p "require(process.argv[1]).version" "$conf")
min_macos=$(node -p "require(process.argv[1]).bundle.macOS.minimumSystemVersion" "$conf")
# Every program of the package, also those built outside the Tauri CLI (ADR 0308).
export MACOSX_DEPLOYMENT_TARGET=$min_macos
workspace_version=$(cargo metadata --locked --no-deps --format-version 1 |
  node -e 'let s="";process.stdin.on("data",d=>s+=d).on("end",()=>{const m=JSON.parse(s);console.log(m.packages.find(p=>p.name==="ragoxide-app").version)})')
[[ "$version" == "$workspace_version" ]] ||
  die "version of tauri.conf.json ($version) differs from the workspace ($workspace_version)"

mkdir -p "$out"

# ---------------------------------------------------------------- llama-server (F-O7-mac)

# The files of the runtime as "path sha256 size archive" lines; the archive itself has
# no archive. Format of models.toml: kb-core/src/config.rs (RuntimeEntry, RuntimeFile).
runtime_files() {
  awk -v want="$runtime_id" '
    function flush() { if (inrt && path != "") print path, sha, size, (archive == "" ? "-" : archive); path = sha = size = archive = "" }
    /^\[\[runtimes\]\]/ { flush(); inrt = 0; seen = 1; infile = 0; next }
    /^\[\[runtimes\.files\]\]/ { flush(); infile = 1; next }
    /^\[/ { flush(); inrt = 0; seen = 0; infile = 0; next }
    seen && !infile && /^id = / { gsub(/"/, "", $3); inrt = ($3 == want); next }
    infile && /^path = / { gsub(/"/, "", $3); path = $3 }
    infile && /^sha256 = / { gsub(/"/, "", $3); sha = $3 }
    infile && /^size_bytes = / { size = $3 }
    infile && /^archive = / { gsub(/"/, "", $3); archive = $3 }
    END { flush() }
  ' "$repo/models.toml"
}

check_file() { # path sha256 size
  [[ -f "$1" && ! -L "$1" ]] || die "$1 is missing or a link"
  local size sha
  size=$(stat -f %z "$1")
  sha=$(shasum -a 256 "$1" | cut -d' ' -f1)
  [[ "$size" == "$3" && "$sha" == "$2" ]] ||
    die "$1 does not match models.toml: $size bytes, SHA-256 $sha; expected $3 bytes, $2"
}

step "llama-server: $runtime_id from models.toml"
files=$(runtime_files)
archive_line=$(awk '$4 == "-"' <<<"$files")
[[ $(wc -l <<<"$archive_line") -eq 1 && -n "$archive_line" ]] || die "no single archive for $runtime_id in models.toml"
read -r archive archive_sha archive_size _ <<<"$archive_line"
awk '$4 != "-" {print $1}' <<<"$files" | grep -q '/llama-server$' || die "models.toml lists no llama-server for $runtime_id"
version_tag=$(sed -n 's/^llama-\(b[0-9]*\)-.*/\1/p' <<<"$archive")
[[ -n "$version_tag" ]] || die "cannot read the release from $archive"

mkdir -p "$out/download"
if [[ ! -f "$out/download/$archive" ]]; then
  curl --fail --location --silent --show-error --output "$out/download/$archive.part" \
    "https://github.com/ggml-org/llama.cpp/releases/download/$version_tag/$archive"
  mv "$out/download/$archive.part" "$out/download/$archive"
fi
check_file "$out/download/$archive" "$archive_sha" "$archive_size"

unpacked=$(mktemp -d "$out/unpacked.XXXXXX")
trap 'rm -rf "$unpacked"' EXIT
tar -xzf "$out/download/$archive" -C "$unpacked"
rm -rf "$out/llama-server"
mkdir -p "$out/llama-server"
while read -r path sha size from; do
  [[ "$from" == "$archive" ]] || continue
  check_file "$unpacked/$path" "$sha" "$size"
  name=${path##*/}
  # Libraries go under the name the loader asks for (@rpath/libggml.1.dylib), so the
  # bundle needs no symbolic links and the files stay byte-identical to models.toml.
  if [[ "$name" == *.dylib ]]; then
    name=$(otool -D "$unpacked/$path" | sed -n '2s|^@rpath/||p')
    [[ -n "$name" && "$name" != */* ]] || die "unexpected install name of $path"
  fi
  cp "$unpacked/$path" "$out/llama-server/$name"
done <<<"$files"
# Every license file of the archive (F-O7-mac), under its path in the archive.
while IFS= read -r license; do
  rel=${license#"$unpacked"/*/}
  [[ "$rel" == */* ]] && die "license file in a subfolder of the archive: $rel"
  cp "$license" "$out/llama-server/$rel"
done < <(find "$unpacked" -type f \( -iname 'LICENSE*' -o -iname 'COPYING*' -o -iname 'NOTICE*' \))
ls "$out/llama-server"/LICENSE* >/dev/null 2>&1 || die "the archive has no license file"
rm -rf "$unpacked"
trap - EXIT

# Every library a program of the folder loads lies in the folder or in the system.
for bin in "$out/llama-server"/*; do
  file -b "$bin" | grep -q Mach-O || continue
  while read -r dep _; do
    case "$dep" in
      /System/* | /usr/lib/*) ;;
      @rpath/*) [[ -f "$out/llama-server/${dep#@rpath/}" ]] || die "${bin##*/} needs $dep, which is not in the folder" ;;
      *) die "${bin##*/} needs $dep outside the bundle and the system" ;;
    esac
  done < <(otool -L "$bin" | tail -n +2)
done

# ---------------------------------------------------------------- worker and watchdog

# Separate cargo calls: within one call cargo unites the features, and the worker needs
# the feature docling of kb-parse, which the app must not link (ADR 0312, H11).
step "kb-parse-worker and kb-llm-watchdog (release)"
cargo build --locked --release -p kb-parse --bin kb-parse-worker
cargo build --locked --release -p kb-llm --bin kb-llm-watchdog
mkdir -p "$out/bin"
for program in kb-parse-worker kb-llm-watchdog; do
  cp "$repo/target/release/$program" "$out/bin/$program-$target_triple"
done

# The app as the Tauri CLI builds it (`cargo build -p ragoxide-app`): no mock of kb-core
# and no docling.rs (F-O1, O12; H8, H11 of docs/pruefung/app.md).
step "checks of the app build"
tree=$(cargo tree --locked -p ragoxide-app -e normal,features -i kb-core)
grep -q 'kb-core feature "mock"' <<<"$tree" && die "kb-core/mock is active in the app"
if docling=$(cargo tree --locked -p ragoxide-app -e normal -i docling-pdf 2>&1); then
  die "docling-pdf is linked into the app: $docling"
fi
grep -q "did not match any packages" <<<"$docling" || die "cargo tree failed: $docling"

# ---------------------------------------------------------------- notices (F-O12-mac)

step "notices file"
(cd "$repo/ui" && pnpm install --frozen-lockfile)
about() { # output, then arguments of cargo about
  local file=$1
  shift
  cargo about generate --locked --format json --config "$repo/app/bundle/about.toml" "$@" >"$file"
}
about "$out/about-app.json" -m "$repo/app/Cargo.toml"
about "$out/about-worker.json" -m "$repo/kb-parse/Cargo.toml"
about "$out/about-watchdog.json" -m "$repo/kb-llm/Cargo.toml"
node "$repo/app/bundle/notices.mjs" "$out/THIRD-PARTY-NOTICES.txt" "$out/llama-server" \
  "$out/about-app.json" "$out/about-worker.json" "$out/about-watchdog.json"

# ---------------------------------------------------------------- app (F-O11-mac)

step "RagOxide.app (Tauri CLI, release)"
app=$repo/target/release/bundle/macos/RagOxide.app
rm -rf "$app"
# The CLI builds the interface without the mock backend (TAURI_ENV_PLATFORM, ADR 0250).
node "$repo/ui/scripts/tauri.mjs" build --bundles app \
  --config "$repo/app/bundle/tauri.macos-release.json" -- --locked
[[ -d "$app" ]] || die "no $app"

step "checks of the app"
contents=$app/Contents
for program in "$contents/MacOS/kb-parse-worker" "$contents/MacOS/kb-llm-watchdog" \
  "$contents/Resources/llama-server/llama-server" "$contents/Resources/THIRD-PARTY-NOTICES.txt"; do
  [[ -f "$program" ]] || die "missing in the app: ${program#"$app"/}"
done
while IFS= read -r -d '' file; do
  file -b "$file" | grep -q Mach-O || continue
  [[ "$(lipo -archs "$file")" == arm64 ]] || die "${file#"$app"/} is not arm64 only"
  if otool -L "$file" | tail -n +2 | grep -E '^\s*(/opt/homebrew|/usr/local|/Users)/'; then
    die "${file#"$app"/} loads a library from outside the bundle and the system"
  fi
done < <(find "$app" -type f -print0)
if find "$app" -name '*.dSYM' -o -name 'kb-llm-fake-server*' | grep -q .; then
  die "debug symbols or the stand-in server in the app"
fi
codesign --verify --deep --strict "$app" || die "codesign --verify failed"
codesign -dv "$app" 2>&1 | grep -q '^Signature=adhoc$' || die "the app is not signed ad hoc"
plist=$contents/Info.plist
for key in CFBundleShortVersionString CFBundleVersion; do
  [[ "$(/usr/libexec/PlistBuddy -c "Print :$key" "$plist")" == "$version" ]] || die "$key is not $version"
done
[[ "$(/usr/libexec/PlistBuddy -c "Print :LSMinimumSystemVersion" "$plist")" == "$min_macos" ]] ||
  die "LSMinimumSystemVersion is not $min_macos"
(cd "$app/.." && find RagOxide.app -type f -print0 | sort -z | xargs -0 shasum -a 256) >"$out/app-files.sha256"

# ---------------------------------------------------------------- DMG

# hdiutil instead of the DMG target of Tauri: that one cannot add LICENSE.md next to the
# app (F-O12-mac) and lays out the window through Finder by AppleScript.
step "DMG"
dmg=$out/RagOxide_${version}_aarch64.dmg
stage=$out/dmg
rm -rf "$stage" "$dmg"
mkdir -p "$stage"
ditto "$app" "$stage/RagOxide.app"
ln -s /Applications "$stage/Applications"
cp "$repo/LICENSE.md" "$stage/LICENSE.md"
cp "$out/THIRD-PARTY-NOTICES.txt" "$stage/THIRD-PARTY-NOTICES.txt"
hdiutil create -quiet -volname "RagOxide $version" -srcfolder "$stage" -fs HFS+ \
  -format ULFO -ov "$dmg"
rm -rf "$stage"
hdiutil verify -quiet "$dmg"
(cd "$out" && shasum -a 256 "${dmg##*/}" THIRD-PARTY-NOTICES.txt >SHA256SUMS)

step "done"
ls -l "$dmg"
cat "$out/SHA256SUMS"
