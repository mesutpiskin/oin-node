#!/bin/bash
set -euo pipefail
# Run from project root after acquiring the pinned source and macOS asset.
source_dir="${LLAMA_SOURCE:-$PWD/.tools/llama-source}"
library_dir="${LLAMA_LIBRARIES:-$PWD/.tools/llama/llama-b13368}"
output_dir="$PWD/dist/engine"
mkdir -p "$output_dir"
if [ -x "$PWD/.tools/zig-aarch64-macos-0.15.2/zig" ]; then
  compiler=("$PWD/.tools/zig-aarch64-macos-0.15.2/zig" c++)
else
  compiler=("${CXX:-c++}")
fi
"${compiler[@]}" engine/helper.cpp -std=c++17 -O2 -Wno-deprecated-declarations \
  -I"$source_dir/include" -I"$source_dir/ggml/include" \
  "$library_dir/libllama.1.2.0.dylib" "$library_dir/libggml-base.1.3.0.dylib" \
  -Wl,-rpath,@loader_path -o "$output_dir/inference-helper"
for name in libllama libggml libggml-base libggml-cpu libggml-blas libggml-metal libggml-rpc; do
  for file in "$library_dir/$name"*.dylib; do
    # The official libllama links these families, including unused backends.
    # The helper explicitly selects CPU and never initializes an RPC endpoint.
    base="$(basename "$file")"
    if [[ "$base" == "$name."* ]]; then cp -L "$file" "$output_dir/$base"; fi
  done
done
cp "$source_dir/LICENSE" "$output_dir/llama.cpp-LICENSE"
