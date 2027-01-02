#!/bin/bash
# Run only after verifying the ad hoc signed ZIP. Keep the signing key outside the repo.
set -euo pipefail
: "${OIN_UPDATE_PUBLIC_KEY:?Compile the app with the updater public key first}"
: "${TAURI_SIGNING_PRIVATE_KEY:?Provide the release signing key in the environment}"
version=$(node -p 'require("./src-tauri/tauri.conf.json").version')
test "${GITHUB_REF_NAME:-}" = "v$version" || { echo "Tag must match app version" >&2; exit 1; }
dest="$PWD/dist/macos-arm64"
stage="$(mktemp -d)"
trap 'rm -rf "$stage"' EXIT
ditto -x -k "$dest/OIN-Node-macos-arm64.zip" "$stage"
app="$stage/OIN Node.app"
test "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$app/Contents/Info.plist")" = "$version"
codesign --verify --deep --strict "$app"
asset=OIN-Node-macos-arm64.app.tar.gz
COPYFILE_DISABLE=1 tar -czf "$dest/$asset" -C "$stage" 'OIN Node.app'
npm exec --offline --yes --package @tauri-apps/cli@2.13.1 -- tauri signer sign --app-version "$version" "$dest/$asset" >/dev/null
python3 - "$dest" "$asset" "$version" <<'PY'
import base64,json,os,sys
from pathlib import Path
dest,asset,version=sys.argv[1:]
signature=(Path(dest)/(asset+".sig")).read_text().strip()
def first_packet(encoded):
    return base64.b64decode(base64.b64decode(encoded).splitlines()[1],validate=True)
public=first_packet(os.environ['OIN_UPDATE_PUBLIC_KEY'].strip())
signed=first_packet(signature)
if len(public)!=42 or len(signed)!=74 or signed[2:10]!=public[2:10]:
    raise SystemExit("Signing key does not match the configured update public key")
url=f"https://github.com/mesutpiskin/oin-node/releases/download/v{version}/{asset}"
manifest={"version":version,"platforms":{"darwin-aarch64":{"url":url,"signature":signature}}}
(Path(dest)/"latest.json").write_text(json.dumps(manifest,indent=2)+"\n")
PY
