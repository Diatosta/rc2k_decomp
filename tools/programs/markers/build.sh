#!/bin/bash
# Builds the program into mod/programs/markers.wasm (or the file given): the game's pinned toolchain, release.
set -e
cd "$(dirname "$0")"
TARGET=${CARGO_TARGET_DIR:-/mnt/discoIII/rc2k_targets/markers_wasm}
CARGO_TARGET_DIR=$TARGET cargo +1.100.0 build -j4 --release --target wasm32-unknown-unknown
cp "$TARGET/wasm32-unknown-unknown/release/markers.wasm" "${1:-mod/programs/markers.wasm}"
