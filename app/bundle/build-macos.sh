#!/usr/bin/env bash
# Builds the macOS package of the app: an ad-hoc signed RagOxide.app for Apple silicon
# and a DMG around it (ADR 0302; F-O7-mac, F-O11-mac, F-O12-mac in docs/abnahme-app.md).
#
#   app/bundle/build-macos.sh
#
# Needs macOS on arm64 with Xcode command line tools, CMake and Ninja, the Rust toolchain
# of the repo, protoc, Node 24 with pnpm 12 (ui/package.json) and cargo-about. Writes only below
# target/macos-bundle, target/llama-server-build and target/release:
#
#   llama-server/             llama-server (own build, ADR 0315) and the LICENSE of llama.cpp
#   bin/                      kb-parse-worker, kb-llm-watchdog and ragoxide-mcp for the
#                             Tauri bundler
#   THIRD-PARTY-NOTICES.txt   the notices file (F-O12, ADR 0272)
#   RagOxide_<v>_aarch64.dmg  the DMG: app, link to /Applications, LICENSE.md, notices
#   SHA256SUMS                checksums of DMG and notices file
#   app-files.sha256          every file of the .app with SHA-256 (O23-mac)
#   app-files.md              the same as a table for app/BERICHT.md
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
# The runtime of llama-server for macOS arm64 (kb_llm::server_runtime_id, ADR 0304, 0315).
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

# Built from the pinned source of llama.cpp with Metal and without the web interface
# (ADR 0315); the source archive is checked against models.toml there.
step "llama-server: own build of $runtime_id"
rm -rf "$out/llama-server"
"$repo/app/bundle/build-llama-server.sh" "$out/llama-server"

# ---------------------------------------------------------------- worker, watchdog, MCP

# Separate cargo calls: within one call cargo unites the features, and the worker needs
# the feature docling of kb-parse, which the app must not link (ADR 0312, H11).
# ragoxide-mcp connects MCP clients with the channel of the app (ADR 0206, 0248, F-O7-mac).
step "kb-parse-worker, kb-llm-watchdog and ragoxide-mcp (release)"
cargo build --locked --release -p kb-parse --bin kb-parse-worker
cargo build --locked --release -p kb-llm --bin kb-llm-watchdog
cargo build --locked --release -p kb-mcp --bin ragoxide-mcp
mkdir -p "$out/bin"
for program in kb-parse-worker kb-llm-watchdog ragoxide-mcp; do
  cp "$repo/target/release/$program" "$out/bin/$program-$target_triple"
done

# The app as the Tauri CLI builds it (`cargo build -p ragoxide-app`): no mock of kb-core
# and no docling.rs (F-O1, O12; H8, H11 of docs/pruefung/app.md).
step "checks of the app build"
for package in ragoxide-app kb-mcp; do
  tree=$(cargo tree --locked -p "$package" -e normal,features -i kb-core)
  grep -q 'kb-core feature "mock"' <<<"$tree" && die "kb-core/mock is active in $package"
done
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
about "$out/about-mcp.json" -m "$repo/kb-mcp/Cargo.toml"
node "$repo/app/bundle/notices.mjs" "$out/THIRD-PARTY-NOTICES.txt" "$out/llama-server" \
  "$out/about-app.json" "$out/about-worker.json" "$out/about-watchdog.json" "$out/about-mcp.json"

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
  "$contents/MacOS/ragoxide-mcp" "$contents/Resources/llama-server/llama-server" "$contents/Resources/THIRD-PARTY-NOTICES.txt"; do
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
# The same list as a Markdown table (path, size in bytes, SHA-256) for app/BERICHT.md;
# tests/bundle.rs compares the report with app-files.sha256 (O23-mac).
while read -r hash file; do
  printf '| `%s` | %s | `%s` |\n' "${file#RagOxide.app/}" "$(stat -f %z "$app/../$file")" "$hash"
done <"$out/app-files.sha256" >"$out/app-files.md"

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
