#!/bin/bash
# Builds the program into mods/career_test/programs/career_test.wasm (or the file given): the game's pinned
# toolchain, release.
set -e
cd "$(dirname "$0")"
TARGET=${CARGO_TARGET_DIR:-$PWD/../../../target/mods_wasm/career_test}
CARGO_TARGET_DIR=$TARGET cargo +1.100.0 build -j4 --release --target wasm32-unknown-unknown
mkdir -p ../../../mods/career_test/programs
cp "$TARGET/wasm32-unknown-unknown/release/career_test.wasm" "${1:-../../../mods/career_test/programs/career_test.wasm}"
