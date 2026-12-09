#!/bin/bash
# Fills mod/programs with what the mod needs: the connected builder (build it first with
# ../connected_builder/build.sh, which writes it into the connected mod) and the joins file it
# reads, beside it.
set -e
cd "$(dirname "$0")"
M=../../../mods/connected
mkdir -p mod/programs
cp "${1:-$M/programs/connected_builder.wasm}" mod/programs/connected_builder.wasm
cp -r "$M/programs/joins" "$M/programs/joins.toml" mod/programs/
