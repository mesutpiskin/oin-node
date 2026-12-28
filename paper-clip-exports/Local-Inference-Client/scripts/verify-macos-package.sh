#!/bin/bash
set -euo pipefail

if [[ $# -ne 1 ]]; then
  echo 'Usage: bash scripts/verify-macos-package.sh /path/to/OIN-Node-macos-arm64.zip' >&2
  exit 2
fi

archive="$(cd "$(dirname "$1")" && pwd)/$(basename "$1")"
read -r expected name < "$archive.sha256"
actual="$(shasum -a 256 "$archive" | awk '{print $1}')"
if [[ "$name" != "$(basename "$archive")" || "$expected" != "$actual" ]]; then
  echo 'Package checksum mismatch.' >&2
  exit 1
fi
printf 'PASS archive SHA-256 %s\n' "$actual"

unpacked="$(mktemp -d "${TMPDIR:-/tmp}/oin-package.XXXXXXXX")"
trap 'rm -rf "$unpacked"' EXIT
ditto -x -k "$archive" "$unpacked"
app="$unpacked/OIN Node.app"
resources="$app/Contents/Resources"
engine="$resources/engine"
helper="$engine/inference-helper"
plist="$app/Contents/Info.plist"
plist_value() { /usr/libexec/PlistBuddy -c "Print :$1" "$plist"; }

[[ "$(plist_value LSMinimumSystemVersion)" == 13.3 ]]
main="$app/Contents/MacOS/$(plist_value CFBundleExecutable)"
test -x "$main"
test -x "$helper"
test -s "$engine/llama.cpp-LICENSE"
test -s "$resources/$(plist_value CFBundleIconFile)"
for library in llama ggml ggml-base ggml-cpu ggml-blas ggml-metal ggml-rpc; do
  test -s "$engine/lib$library.1.dylib"
done
printf 'PASS macOS bundle, icon, engine and llama.cpp license\n'

for binary in "$main" "$helper" "$engine/"*.dylib; do
  [[ "$(xcrun lipo -archs "$binary")" == arm64 ]]
done
for binary in "$helper" "$engine/"*.dylib; do
  dependencies="$(xcrun otool -L "$binary")"
  while read -r dependency; do
    [[ -n "$dependency" ]] || continue
    case "$dependency" in
      @rpath/*) test -f "$engine/${dependency#@rpath/}" ;;
      /System/Library/*|/usr/lib/*) ;;
      *) echo "Unexpected engine dependency $dependency" >&2; exit 1 ;;
    esac
  done < <(printf '%s\n' "$dependencies" | awk 'NR > 1 { print $1 }')
done
printf 'PASS arm64 executables and relocatable dylib dependencies\n'

codesign --verify --deep --strict "$app"
printf 'PASS ad hoc code signature\n'

if [[ -n "$(find "$app" -iname '*.gguf' -print -quit)" ]]; then
  echo 'Model file found inside the application bundle.' >&2
  exit 1
fi

# Exit 2 is the helper's protocol rejection for EOF before initialization.
# Invoking it with an empty environment proves it loaded its packaged dylibs.
status=0
env -i "$helper" </dev/null >/dev/null || status=$?
if [[ "$status" -ne 2 ]]; then
  echo "Relocated helper failed its loader check with exit $status." >&2
  exit 1
fi
printf 'PASS relocated helper loader check\n'
