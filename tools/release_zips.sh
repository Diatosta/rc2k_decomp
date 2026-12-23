#!/usr/bin/env bash
# The zips of a release: one for each platform, without the mods, and one for each mod.
#
#     tools/release_zips.sh <builds folder> <suffix> <out folder>
#
# <builds folder> holds one folder for each build, named `<zip's name><suffix>`; the mods are in
# the `mods` folder of the desktop, Android and handheld builds, the same in each. They are taken from
# the Linux build. A mod's zip is `<id>.zip` with `mod.toml` at its root: what the game's `mods`
# folder and its "add a mod" row take as it is. The builds folder is left as it was.
set -euo pipefail

[ $# = 3 ] || { sed -n '2,9p' "$0" >&2; exit 2; }
builds="$(cd "$1" && pwd)"
suffix="$2"
mkdir -p "$3"
out="$(cd "$3" && pwd)"
mods_from="$builds/rc2k-linux-x64$suffix/mods"

[ -d "$mods_from" ] || { echo "no mods in the Linux build: $mods_from" >&2; exit 1; }

for build in "$builds"/*/; do
    name="$(basename "$build")"
    (cd "$build" && zip -q -r "$out/${name%"$suffix"}.zip" . -x './mods/*' 'mods/*')
done

for mod in "$mods_from"/*/; do
    id="$(basename "$mod")"
    [ -f "$mod/mod.toml" ] || { echo "the mod $id has no mod.toml" >&2; exit 1; }
    (cd "$mod" && zip -q -r "$out/$id.zip" .)
done
