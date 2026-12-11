#!/bin/bash
# Builds the program into mod/programs/career_probe.wasm (or the file given): the game's pinned
# toolchain, release.
set -e
cd "$(dirname "$0")"
TARGET=${CARGO_TARGET_DIR:-$PWD/../../../target/mods_wasm/career_probe}
CARGO_TARGET_DIR=$TARGET cargo +1.100.0 build -j4 --release --target wasm32-unknown-unknown
mkdir -p mod/programs
cp "$TARGET/wasm32-unknown-unknown/release/career_probe.wasm" "${1:-mod/programs/career_probe.wasm}"
