#!/bin/bash
# Builds the program into the file given (default ../connected_builder/mod/programs/connected_editor.wasm):
# the game's pinned toolchain, release.
set -e
cd "$(dirname "$0")"
TARGET=${CARGO_TARGET_DIR:-/mnt/discoIII/rc2k_targets/connected_editor_wasm}
CARGO_TARGET_DIR=$TARGET cargo +1.100.0 build -j4 --release --target wasm32-unknown-unknown
OUT=${1:-../connected_builder/mod/programs/connected_editor.wasm}
mkdir -p "$(dirname "$OUT")"
cp "$TARGET/wasm32-unknown-unknown/release/connected_editor.wasm" "$OUT"
