#!/bin/bash
# Builds the program into mods/menus_demo/programs/menus_demo.wasm (or the file given): the game's pinned
# toolchain, release.
set -e
cd "$(dirname "$0")"
TARGET=${CARGO_TARGET_DIR:-$PWD/../../../target/mods_wasm/menus_demo}
CARGO_TARGET_DIR=$TARGET cargo +1.100.0 build -j4 --release --target wasm32-unknown-unknown
mkdir -p ../../../mods/menus_demo/programs
cp "$TARGET/wasm32-unknown-unknown/release/menus_demo.wasm" "${1:-../../../mods/menus_demo/programs/menus_demo.wasm}"
