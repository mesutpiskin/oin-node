#!/bin/bash
set -euo pipefail

project_dir="$(cd "$(dirname "$0")/.." && pwd)"
if [[ "$(uname -s)" != Darwin || "$(uname -m)" != arm64 ]]; then
  echo 'The bundled inference helper requires Apple Silicon macOS.' >&2
  exit 1
fi

release=b13368
commit=7b923e60af99239b876f33c192b736623ab573cf
source_sha=f9de435f3b356d0be32198a3db551c100dcf2f6a4c85afb9c0f69a986a422fc0
binary_sha=615d610946ca893197d29d6fe4fced29db4a65aafc06c6883617902cdf8b066c
cache_dir="$project_dir/.tools/llama-$release"
output_dir="$project_dir/dist/engine"
mkdir -p "$cache_dir" "$project_dir/dist"
work_dir="$(mktemp -d "$project_dir/dist/.engine.XXXXXXXX")"
trap 'rm -rf "$work_dir"' EXIT

verified_archive() {
  local url="$1" archive="$2" sha="$3"
  if [[ -f "$archive" ]] && printf '%s  %s\n' "$sha" "$archive" | shasum -a 256 --status -c; then
    return
  fi
  curl --fail --silent --show-error --location --retry 3 --proto '=https' --proto-redir '=https' \
    --output "$work_dir/download" "$url"
  printf '%s  %s\n' "$sha" "$work_dir/download" | shasum -a 256 --status -c || {
    echo "llama.cpp archive checksum mismatch for $url" >&2
    exit 1
  }
  mv -f "$work_dir/download" "$archive"
}

source_archive="$cache_dir/source.tar.gz"
binary_archive="$cache_dir/macos-arm64.tar.gz"
verified_archive "https://codeload.github.com/ggml-org/llama.cpp/tar.gz/$commit" "$source_archive" "$source_sha"
verified_archive "https://github.com/ggml-org/llama.cpp/releases/download/$release/llama-$release-bin-macos-arm64.tar.gz" "$binary_archive" "$binary_sha"

mkdir -p "$work_dir/source" "$work_dir/lib" "$work_dir/engine"
tar -xzf "$source_archive" --strip-components 1 -C "$work_dir/source"
tar -xzf "$binary_archive" --strip-components 1 -C "$work_dir/lib"

engine="$work_dir/engine"
# These install names are recorded in the pinned macOS arm64 dylibs. Copy only
# the runtime files, dereferencing upstream's version symlinks.
for library in llama ggml ggml-base ggml-cpu ggml-blas ggml-metal ggml-rpc; do
  name="lib$library.1.dylib"
  cp -L "$work_dir/lib/$name" "$engine/$name"
done
cp "$work_dir/source/LICENSE" "$engine/llama.cpp-LICENSE"

xcrun clang++ "$project_dir/engine/helper.cpp" -std=c++17 -O2 -Wno-deprecated-declarations \
  -arch arm64 -mmacosx-version-min=13.3 -Wl,-rpath,@loader_path \
  -I"$work_dir/source/include" -I"$work_dir/source/ggml/include" \
  "$engine/libllama.1.dylib" "$engine/libggml.1.dylib" "$engine/libggml-base.1.dylib" \
  -o "$engine/inference-helper"

rm -rf "$output_dir"
mv "$engine" "$output_dir"
printf 'Prepared llama.cpp %s (%s), macOS arm64. Source and dylib archives verified.\n' "$release" "$commit"
