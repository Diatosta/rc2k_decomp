#!/bin/bash
# Builds the program into the file given (default ../../../mods/dash_hud/programs/dash_hud.wasm):
# the game's pinned toolchain, release.
set -e
cd "$(dirname "$0")"
TARGET=${CARGO_TARGET_DIR:-$PWD/../../../target/mods_wasm/dash_hud}
CARGO_TARGET_DIR=$TARGET cargo +1.100.0 build -j4 --release --target wasm32-unknown-unknown
OUT=${1:-../../../mods/dash_hud/programs/dash_hud.wasm}
mkdir -p "$(dirname "$OUT")"
cp "$TARGET/wasm32-unknown-unknown/release/dash_hud.wasm" "$OUT"
