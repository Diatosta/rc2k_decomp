#!/usr/bin/env bash
# The zips of the repository's mods, as a release has them: one for each mod of `mods/`.
#
#     tools/mod_zips.sh <out folder>
#
# A mod's zip is `<id>.zip` with `mod.toml` at its root: what the game's `mods` folder and its
# "add a mod" row take as it is. The mods' programs must be built (tools/programs/build_mods.sh):
# a program that a manifest names and that is not there stops the script.
set -euo pipefail

[ $# = 1 ] || { sed -n '2,8p' "$0" >&2; exit 2; }
mkdir -p "$1"
out="$(cd "$1" && pwd)"
cd "$(dirname "$0")/../mods"

for manifest in */mod.toml; do
    id="$(dirname "$manifest")"
    for file in $(sed -n 's/^file *= *"\(programs\/[^"/]*\.wasm\)".*/\1/p' "$manifest"); do
        [ -f "$id/$file" ] || { echo "mod_zips.sh: $id/$file is not built" >&2; exit 1; }
    done
    # An old zip would keep files the mod no longer has.
    rm -f "$out/$id.zip"
    (cd "$id" && zip -q -r "$out/$id.zip" .)
    echo "mod_zips.sh: $id.zip"
done
