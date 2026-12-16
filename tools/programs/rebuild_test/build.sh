#!/bin/bash
# Builds the two programs into mod/programs/: rebuild_builder.wasm (the course builder) and
# rebuild_modes.wasm (the interface), with the game's pinned toolchain, release. The course builder
# is also copied to ../markers/mod/programs/stage_course.wasm, the markers sample's course source.
set -e
cd "$(dirname "$0")"
TARGET=${CARGO_TARGET_DIR:-$PWD/../../../target/mods_wasm/rebuild_test}
mkdir -p mod/programs
for pair in builder:rebuild_builder interface:rebuild_modes; do
  feature=${pair%%:*}; out=${pair##*:}
  CARGO_TARGET_DIR=$TARGET cargo +1.100.0 build -j4 --release --target wasm32-unknown-unknown --features $feature
  cp "$TARGET/wasm32-unknown-unknown/release/rebuild_test.wasm" mod/programs/$out.wasm
done
mkdir -p ../markers/mod/programs
cp mod/programs/rebuild_builder.wasm ../markers/mod/programs/stage_course.wasm
