#!/usr/bin/env bash
# Builds the programs (WebAssembly) of the sample mods in `mods/`, each into its mod's `programs/`
# folder: the mods' manifests (`mods/<id>/mod.toml`) name the files (`file = "programs/<name>.wasm"`),
# and the source of <name> is `tools/programs/<name>/`, whose `build.sh OUT` writes the file. The
# programs use the game's pinned toolchain and its `wasm32-unknown-unknown` target; a mod without
# a program needs nothing built. ./build.sh calls this before it copies `mods/` into dist/<target>/.
set -euo pipefail

TOOLCHAIN=1.100.0
WASM_TARGET=wasm32-unknown-unknown

cd "$(dirname "$0")/../.."

fail() { echo "build_mods.sh: $*" >&2; exit 1; }

command -v rustup >/dev/null 2>&1 || fail "no rustup: install it (https://rustup.rs) for the mods' programs"
rustup toolchain list | grep -q "^$TOOLCHAIN" \
    || fail "the toolchain $TOOLCHAIN the mods' programs are built with is missing: rustup toolchain install $TOOLCHAIN --target $WASM_TARGET"
rustup +"$TOOLCHAIN" target list --installed | grep -qx "$WASM_TARGET" \
    || fail "the WebAssembly target is missing for $TOOLCHAIN: rustup +$TOOLCHAIN target add $WASM_TARGET"

for manifest in mods/*/mod.toml; do
    mod_dir=$(dirname "$manifest")
    for file in $(sed -n 's/^file *= *"\(programs\/[^"]*\.wasm\)".*/\1/p' "$manifest"); do
        name=$(basename "$file" .wasm)
        source_dir="tools/programs/$name"
        [ -x "$source_dir/build.sh" ] || fail "$manifest names $file, but $source_dir/build.sh is not there"
        echo "== $mod_dir: $file"
        "$source_dir/build.sh" "$PWD/$mod_dir/$file"
    done
done
