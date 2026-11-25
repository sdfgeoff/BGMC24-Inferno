#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p .work/tmp
export TMPDIR="$PWD/.work/tmp"
cargo_cmd=(rustup run stable cargo)
"${cargo_cmd[@]}" fmt --check
"${cargo_cmd[@]}" test --locked
"${cargo_cmd[@]}" clippy --locked --all-targets -- -D warnings
"${cargo_cmd[@]}" clippy --locked --target wasm32-unknown-unknown -- -D warnings
