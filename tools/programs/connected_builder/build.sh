#!/bin/bash
# Builds the program into the file given (default ../../../connected_builder.wasm beside this folder):
# the game's pinned toolchain, release.
set -e
cd "$(dirname "$0")"
TARGET=${CARGO_TARGET_DIR:-/mnt/discoIII/rc2k_targets/w3_wasm}
CARGO_TARGET_DIR=$TARGET cargo +1.100.0 build -j4 --release --target wasm32-unknown-unknown
cp "$TARGET/wasm32-unknown-unknown/release/connected_builder.wasm" "${1:-connected_builder.wasm}"
