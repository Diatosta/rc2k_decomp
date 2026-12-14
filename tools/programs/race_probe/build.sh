#!/bin/bash
# Builds the program into mod/programs/race_probe.wasm (or the file given): the game's pinned
# toolchain, release.
set -e
cd "$(dirname "$0")"
TARGET=${CARGO_TARGET_DIR:-$PWD/../../../target/mods_wasm/race_probe}
CARGO_TARGET_DIR=$TARGET cargo +1.100.0 build -j4 --release --target wasm32-unknown-unknown
mkdir -p mod/programs
cp "$TARGET/wasm32-unknown-unknown/release/race_probe.wasm" "${1:-mod/programs/race_probe.wasm}"
