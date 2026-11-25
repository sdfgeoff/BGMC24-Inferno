#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p .work/tmp dist/web dist/linux
export TMPDIR="$PWD/.work/tmp"
cargo_cmd=(rustup run stable cargo)
"${cargo_cmd[@]}" build --locked --release
"${cargo_cmd[@]}" build --locked --release --target wasm32-unknown-unknown
"${cargo_cmd[@]}" metadata --locked --format-version 1 | python3 -c '
import json,sys,shutil,pathlib
for p in json.load(sys.stdin)["packages"]:
    if p["name"] == "miniquad":
        root=pathlib.Path(p["manifest_path"]).parent
        for path in (root/"js").glob("*.js"):
            shutil.copy2(path,"dist/web")
        for path in root.glob("LICENSE*"):
            shutil.copy2(path,"dist/web/"+p["name"]+"-"+path.name)
'
target_dir=$("${cargo_cmd[@]}" metadata --locked --format-version 1 --no-deps | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')
cp web/sound.js web/index.html "$target_dir/wasm32-unknown-unknown/release/inferno.wasm" dist/web/
cp "$target_dir/release/inferno" dist/linux/
for dir in dist/web dist/linux; do cp CREDITS.txt "$dir/CREDITS.txt"; done
