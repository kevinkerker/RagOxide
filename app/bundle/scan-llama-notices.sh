#!/usr/bin/env bash
# Lists every line with a notice of origin or rights in the files that go into the own
# build of llama-server (ADR 0315), for the notices file (F-O12-mac):
#
#   app/bundle/scan-llama-notices.sh > notices.tsv
#
# Needs a finished build in target/llama-server-build (app/bundle/build-llama-server.sh).
# Files: every source that `ninja -t commands llama-server` compiles, every header from
# the dependency files of that build (`ninja -t deps`, without the SDK and the toolchain),
# vendor/ included, and the Metal sources embedded in the program. Output, tab separated:
# file (relative to the source), line, text. Sorted, so two runs can be compared.
set -euo pipefail

repo=$(cd "$(dirname "$0")/../.." && pwd)
work=$repo/target/llama-server-build
[[ -x "$work/build/bin/llama-server" ]] || {
  echo "scan-llama-notices: no build in $work, run build-llama-server.sh first" >&2
  exit 1
}

pattern='copyright|©|\(c\) [0-9]|spdx-filecopyrighttext|spdx-license-identifier|ref:|adapted (from|by)|ported from|based on|derived from|copied from|borrowed from|inspired by|taken from|licen[cs]e'

{
  (cd "$work/build" && ninja -t commands llama-server) | grep -oE ' -c [^ ]+' | sed 's/^ -c //'
  (cd "$work/build" && ninja -t deps) | sed -n 's/^    //p'
  find "$work/src/ggml/src/ggml-metal" -name '*.metal'
} | while IFS= read -r file; do
  case "$file" in
    /*) ;;
    *) file=$work/build/$file ;;
  esac
  # Only files of the source tree and the build folder, not the SDK or the toolchain.
  case "$file" in
    "$work"/*) if [[ -f "$file" ]]; then echo "$file"; fi ;;
  esac
done | sort -u | while IFS= read -r file; do
  { grep -n -i -E "$pattern" "$file" || true; } | while IFS= read -r hit; do
    rel=${file#"$work"/src/}
    rel=${rel#"$work"/}
    printf '%s\t%s\t%s\n' "$rel" "${hit%%:*}" "$(echo "${hit#*:}" | sed 's/^[[:space:]]*//' | cut -c1-200)"
  done
done | LC_ALL=C sort -t$'\t' -k1,1 -k2,2n
