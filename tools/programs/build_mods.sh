#!/usr/bin/env bash
# Builds the programs (WebAssembly) of the repository's mods and puts each into its mod.
#
#   tools/programs/build_mods.sh [cargo words...]
#
#   1. cargo build --release, in this folder: the workspace of every program, built for
#      wasm32-unknown-unknown into <target>/wasm32-unknown-unknown/release/<name>.wasm.
#      <target> is CARGO_TARGET_DIR when it is set, else the repository's target/programs.
#   2. Each mod's manifest names its programs (`file = "programs/<name>.wasm"`), and <name> is
#      the name of a package of the workspace: the built file is copied into the mod's
#      `programs/` folder. The mods are `mods/<id>/` (the samples the game ships) and
#      `tools/programs/<sample>/mod/` (the test mods).
#
# Words after the script's name go to cargo: `build_mods.sh -p damage_hud --features demo` builds
# one program with a feature. Then only what has been built is copied.
#
# The toolchain and its WebAssembly target are those of the repository's rust-toolchain.toml;
# rustup installs them the first time cargo runs. ./build.sh calls this before it copies `mods/`
# into dist/<target>/.
set -euo pipefail

cd "$(dirname "$0")/../.."
repo=$PWD

fail() { echo "build_mods.sh: $*" >&2; exit 1; }

command -v cargo >/dev/null 2>&1 || fail "no cargo: install Rust with rustup (https://rustup.rs)"

# Step 1: build.
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$repo/target/programs}"
(cd tools/programs && cargo build --release "$@") || fail "the programs did not build"
built="$CARGO_TARGET_DIR/wasm32-unknown-unknown/release"

# Step 2: copy each program into the mods that name it.
for manifest in mods/*/mod.toml tools/programs/*/mod/mod.toml; do
    mod_dir=$(dirname "$manifest")
    for file in $(sed -n 's/^file *= *"\(programs\/[^"/]*\.wasm\)".*/\1/p' "$manifest"); do
        name=$(basename "$file" .wasm)
        if [ ! -f "$built/$name.wasm" ]; then
            # A build of chosen programs leaves the others as they are.
            [ $# -gt 0 ] && continue
            fail "$manifest names $file, but the workspace has no package $name"
        fi
        mkdir -p "$mod_dir/programs"
        cp "$built/$name.wasm" "$mod_dir/$file"
        echo "build_mods.sh: $mod_dir/$file"
    done
done

# The test mod of a mod that depends on another has the connected rally's joins beside its copy
# of the builder.
mkdir -p tools/programs/dep_test/mod/programs
cp -R mods/connected/programs/joins mods/connected/programs/joins.toml tools/programs/dep_test/mod/programs/
