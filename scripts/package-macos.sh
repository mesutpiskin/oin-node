#!/bin/bash
set -euo pipefail

project_dir="$(cd "$(dirname "$0")/.." && pwd)"
cd "$project_dir"
bash scripts/prepare-helper-macos.sh

export MACOSX_DEPLOYMENT_TARGET=13.3
# Tauri embeds the frontend and builds the app using the Cargo lockfile.
# The package uses an ad hoc signature, with no Developer ID or notarization.
npm exec --yes --package @tauri-apps/cli@2.13.1 -- tauri build \
  --ci --target aarch64-apple-darwin --bundles app --no-sign --no-binary-patching -- --locked

target_dir="$(cargo metadata --locked --no-deps --format-version 1 --manifest-path src-tauri/Cargo.toml \
  | node -e 'process.stdout.write(JSON.parse(require("node:fs").readFileSync(0)).target_directory)')"
app="$target_dir/aarch64-apple-darwin/release/bundle/macos/OIN Node.app"
test -d "$app"
codesign --force --sign - --timestamp=none "$app"

output_dir="$project_dir/dist/macos-arm64"
mkdir -p "$output_dir"
archive=OIN-Node-macos-arm64.zip
staging_dir="$(mktemp -d "$output_dir/.package.XXXXXXXX")"
trap 'rm -rf "$staging_dir"' EXIT
ditto -c -k --keepParent "$app" "$staging_dir/$archive"
(cd "$staging_dir" && shasum -a 256 "$archive" > "$archive.sha256")
bash scripts/verify-macos-package.sh "$staging_dir/$archive"
mv -f "$staging_dir/$archive" "$staging_dir/$archive.sha256" "$output_dir/"
printf 'Package ready in dist/macos-arm64/%s\n' "$archive"
