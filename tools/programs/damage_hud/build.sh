#!/bin/bash
# Builds the program into the file given (default ../../../mods/damage_hud/programs/damage_hud.wasm):
# the game's pinned toolchain, release. `build.sh OUT demo` builds the test variant with a made-up
# damage pattern; `demo_zero` and `demo_full` the ones with no damage and with all of it.
set -e
cd "$(dirname "$0")"
TARGET=${CARGO_TARGET_DIR:-$PWD/../../../target/mods_wasm/damage_hud}
CARGO_TARGET_DIR=$TARGET cargo +1.100.0 build -j4 --release --target wasm32-unknown-unknown ${2:+--features $2}
OUT=${1:-../../../mods/damage_hud/programs/damage_hud.wasm}
mkdir -p "$(dirname "$OUT")"
cp "$TARGET/wasm32-unknown-unknown/release/damage_hud.wasm" "$OUT"
