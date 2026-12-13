#!/bin/bash
# Builds the program into mods/widgets_gallery/programs/widgets_gallery.wasm (or the file given): the game's pinned
# toolchain, release.
set -e
cd "$(dirname "$0")"
TARGET=${CARGO_TARGET_DIR:-$PWD/../../../target/mods_wasm/widgets_gallery}
CARGO_TARGET_DIR=$TARGET cargo +1.100.0 build -j4 --release --target wasm32-unknown-unknown
mkdir -p ../../../mods/widgets_gallery/programs
cp "$TARGET/wasm32-unknown-unknown/release/widgets_gallery.wasm" "${1:-../../../mods/widgets_gallery/programs/widgets_gallery.wasm}"
