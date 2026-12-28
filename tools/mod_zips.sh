#!/usr/bin/env bash
# The zips of the repository's mods, as a release has them.
#
#     tools/mod_zips.sh <out folder>
#
# The mods of OWN_ZIP are a zip each, `<id>.zip`, with `mod.toml` at its root: what the game's
# `mods` folder and its "add a mod" row take as it is. All the others, the samples for mod makers,
# are the folders of one zip, `sample_mods.zip`, to be unzipped into `mods`. The mods' programs must
# be built (tools/programs/build_mods.sh): a program that a manifest names and that is not there
# stops the script.
set -euo pipefail

OWN_ZIP=(connected rc2k_test_car)
SAMPLES=sample_mods

[ $# = 1 ] || { sed -n '2,10p' "$0" >&2; exit 2; }
mkdir -p "$1"
out="$(cd "$1" && pwd)"
cd "$(dirname "$0")/../mods"

for id in "${OWN_ZIP[@]}"; do
    [ -f "$id/mod.toml" ] || { echo "mod_zips.sh: there is no mod $id" >&2; exit 1; }
done
samples=()
for manifest in */mod.toml; do
    id="$(dirname "$manifest")"
    for file in $(sed -n 's/^file *= *"\(programs\/[^"/]*\.wasm\)".*/\1/p' "$manifest"); do
        [ -f "$id/$file" ] || { echo "mod_zips.sh: $id/$file is not built" >&2; exit 1; }
    done
    [[ " ${OWN_ZIP[*]} " == *" $id "* ]] || samples+=("$id")
done

# Old zips would keep files the mods no longer have.
for id in "${OWN_ZIP[@]}"; do
    rm -f "$out/$id.zip"
    (cd "$id" && zip -q -r "$out/$id.zip" .)
    echo "mod_zips.sh: $id.zip"
done
rm -f "$out/$SAMPLES.zip"
zip -q -r "$out/$SAMPLES.zip" "${samples[@]}"
echo "mod_zips.sh: $SAMPLES.zip: ${samples[*]}"
