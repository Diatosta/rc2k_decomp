#!/bin/bash
# Fills mod/programs with what the mod needs: the connected builder (build it first with
# ../connected_builder/build.sh) and the joins file it reads, beside it.
set -e
cd "$(dirname "$0")"
B=../connected_builder
mkdir -p mod/programs
cp "${1:-$B/connected_builder.wasm}" mod/programs/connected_builder.wasm
cp -r $B/mod/programs/joins $B/mod/programs/joins.toml mod/programs/
