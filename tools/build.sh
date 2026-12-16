#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
web_dir=dist/web
features=()
case "${1:-}" in
    "") ;;
    --web-original) web_dir=dist/web-original; features=(--features original-tiles) ;;
    *) echo "Usage: $0 [--web-original]" >&2; exit 2 ;;
esac
mkdir -p .work/tmp "$web_dir"
export TMPDIR="$PWD/.work/tmp"
cargo_cmd=(rustup run stable cargo)
"${cargo_cmd[@]}" build --locked --release --target wasm32-unknown-unknown "${features[@]}"
"${cargo_cmd[@]}" metadata --locked --format-version 1 | python3 -c '
import json,sys,shutil,pathlib
for p in json.load(sys.stdin)["packages"]:
    if p["name"] == "miniquad":
        root=pathlib.Path(p["manifest_path"]).parent
        for path in (root/"js").glob("*.js"):
            shutil.copy2(path,sys.argv[1])
        for path in root.glob("LICENSE*"):
            shutil.copy2(path,sys.argv[1]+"/"+p["name"]+"-"+path.name)
' "$web_dir"
target_dir=$("${cargo_cmd[@]}" metadata --locked --format-version 1 --no-deps | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')
cp web/sound.js web/index.html "$target_dir/wasm32-unknown-unknown/release/inferno.wasm" "$web_dir/"
cp CREDITS.txt "$web_dir/"
if [[ -z "${1:-}" ]]; then
    "${cargo_cmd[@]}" build --locked --release
    mkdir -p dist/linux
    cp "$target_dir/release/inferno" CREDITS.txt dist/linux/
fi
