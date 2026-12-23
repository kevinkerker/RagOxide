#!/usr/bin/env bash
# Builds llama-server for macOS on Apple silicon from the source of llama.cpp b12359, with
# Metal and without the web interface (ADR 0315; runtime llama-server-macos-arm64 in
# models.toml).
#
#   app/bundle/build-llama-server.sh <out folder>
#
# Writes <out folder>/llama-server (one static program, only system frameworks) and
# <out folder>/LICENSE (llama.cpp). Downloads GitHub's archive of the pinned commit,
# checks its SHA-256 and size against models.toml and stops otherwise; builds in
# target/llama-server-build (kept as a cache, rebuilt when source or switches change).
# Needs Xcode command line tools, CMake and Ninja.
set -euo pipefail

die() {
  echo "build-llama-server: $*" >&2
  exit 1
}

[[ $# -eq 1 ]] || die "usage: build-llama-server.sh <out folder>"
[[ "$(uname -s)" == Darwin && "$(uname -m)" == arm64 ]] || die "needs macOS on arm64"
dest=$1
repo=$(cd "$(dirname "$0")/../.." && pwd)
work=$repo/target/llama-server-build

commit=b1b770d90d94cad9e9ea5b993bdbc383a522fb28
archive=llama.cpp-$commit.tar.gz
# The switches; models.toml lists the same (app/tests/bundle.rs compares them).
switches=(
  -DCMAKE_BUILD_TYPE=Release
  -DCMAKE_OSX_ARCHITECTURES=arm64
  -DCMAKE_OSX_DEPLOYMENT_TARGET=14.0
  -DBUILD_SHARED_LIBS=OFF
  -DGGML_NATIVE=OFF
  -DGGML_METAL=ON
  -DGGML_METAL_EMBED_LIBRARY=ON
  -DGGML_BLAS=ON
  -DGGML_RPC=OFF
  -DGGML_CCACHE=OFF
  -DLLAMA_BUILD_UI=OFF
  -DLLAMA_USE_PREBUILT_UI=OFF
  -DLLAMA_OPENSSL=OFF
  -DLLAMA_BUILD_TESTS=OFF
  -DLLAMA_BUILD_EXAMPLES=OFF
  -DLLAMA_BUILD_TOOLS=ON
  -DLLAMA_BUILD_SERVER=ON
  -DLLAMA_BUILD_APP=OFF
  -DLLAMA_CONNECT=OFF
  -DLLAMA_BUILD_NUMBER=12359
  -DLLAMA_BUILD_COMMIT=b1b770d90
)

# SHA-256 and size of the source archive from models.toml (entry without archive).
read -r want_sha want_size < <(awk -v want="$archive" '
  /^\[\[runtimes\.files\]\]/ { infile = 1; path = ""; next }
  /^\[/ { infile = 0; next }
  infile && /^path = / { gsub(/"/, "", $3); path = $3 }
  infile && path == want && /^sha256 = / { gsub(/"/, "", $3); sha = $3 }
  infile && path == want && /^size_bytes = / { size = $3 }
  END { print sha, size }
' "$repo/models.toml")
[[ ${#want_sha} -eq 64 && -n "$want_size" ]] || die "models.toml lists no checksum for $archive"

mkdir -p "$work"
if [[ ! -f "$work/$archive" ]]; then
  curl --fail --location --silent --show-error --output "$work/$archive.part" \
    "https://codeload.github.com/ggml-org/llama.cpp/tar.gz/$commit"
  mv "$work/$archive.part" "$work/$archive"
fi
size=$(stat -f %z "$work/$archive")
sha=$(shasum -a 256 "$work/$archive" | cut -d' ' -f1)
[[ "$sha" == "$want_sha" && "$size" == "$want_size" ]] ||
  die "$archive does not match models.toml: $size bytes, SHA-256 $sha; expected $want_size bytes, $want_sha"

# A fresh build when source or switches change; the stamp holds both.
stamp="$sha ${switches[*]} file-prefix-map"
if [[ "$(cat "$work/stamp" 2>/dev/null)" != "$stamp" || ! -x "$work/build/bin/llama-server" ]]; then
  rm -rf "$work/src" "$work/build" "$work/stamp"
  mkdir -p "$work/src"
  tar -xzf "$work/$archive" -C "$work/src" --strip-components 1
  # Below the repo, cmake would take the commit of RagOxide for the build info; the
  # switches name build and commit, and git stops above the source.
  # Without the paths of the build machine in the program (file names in asserts and
  # logs): source and build folder become relative, so the build depends only on the
  # source, the switches and the Xcode version.
  map="-ffile-prefix-map=$work/src=. -ffile-prefix-map=$work/build=build"
  GIT_CEILING_DIRECTORIES=$work cmake -S "$work/src" -B "$work/build" -G Ninja "${switches[@]}" \
    "-DCMAKE_C_FLAGS=$map" "-DCMAKE_CXX_FLAGS=$map" "-DCMAKE_OBJC_FLAGS=$map"
  cmake --build "$work/build" --target llama-server
  echo "$stamp" >"$work/stamp"
fi

program=$work/build/bin/llama-server
# Checks: arm64, minimum macOS, only system libraries, no web assets, no TLS library.
[[ "$(lipo -archs "$program")" == arm64 ]] || die "llama-server is not arm64 only"
otool -l "$program" | grep -A4 LC_BUILD_VERSION | grep -q 'minos 14.0' || die "llama-server is not built for macOS 14.0"
while read -r dep _; do
  case "$dep" in
    /System/* | /usr/lib/*) ;;
    *) die "llama-server needs $dep outside the system" ;;
  esac
done < <(otool -L "$program" | tail -n +2)
grep -q 'array<llama_ui_asset, 0> g_assets' "$work/build/tools/ui/ui.cpp" ||
  die "the build embeds web assets"
if nm "$program" | grep -q 'EVP_\|_SSL_new'; then
  die "llama-server links a TLS library"
fi
"$program" --version 2>&1 | grep -q 'build 12359, commit b1b770d90' || die "unexpected version"
if strings -a "$program" | grep -q "$work"; then
  die "llama-server holds paths of the build folder"
fi

mkdir -p "$dest"
cp "$program" "$dest/llama-server"
cp "$work/src/LICENSE" "$dest/LICENSE"
echo "llama-server: $(shasum -a 256 "$dest/llama-server" | cut -d' ' -f1)"
