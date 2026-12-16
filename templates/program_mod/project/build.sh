#!/bin/sh
# Builds the program and puts it into the mod, in three steps:
#
#   1. cargo build --release
#        makes target/wasm32-unknown-unknown/release/{{program}}.wasm
#   2. copies that file to <the game's mods folder>/{{id}}/programs/{{program}}.wasm
#   3. runs the game with --check-mod {{id}}, which says whether the game takes the mod
#
# Where the game's mods folder is: the one line of rc2k_mods_folder.txt, beside this script. The
# game wrote it when it made the mod. It is this machine's own, so git does not keep it. If the
# variable RC2K_MOD_DIR is set, it is used instead.
#
# Anything written after the script's name is passed on to cargo: ./build.sh --offline
set -e
cd "$(dirname "$0")"

MODS="${RC2K_MOD_DIR:-}"
if [ -z "$MODS" ] && [ -f rc2k_mods_folder.txt ]; then
    IFS= read -r MODS < rc2k_mods_folder.txt || true
    # A line end left by a Windows editor is not part of the path.
    MODS=$(printf '%s' "$MODS" | tr -d '\r')
fi
if [ -z "$MODS" ]; then
    echo "build.sh: the game's mods folder is not known." >&2
    echo "Write its path as the one line of rc2k_mods_folder.txt (beside this script)," >&2
    echo "or set RC2K_MOD_DIR to it." >&2
    exit 1
fi
if [ ! -f "$MODS/{{id}}/mod.toml" ]; then
    echo "build.sh: there is no mod {{id}} in $MODS" >&2
    echo "(no file $MODS/{{id}}/mod.toml)." >&2
    echo "If the game was moved, write its mods folder's new path as the one line of" >&2
    echo "rc2k_mods_folder.txt, or set RC2K_MOD_DIR to it." >&2
    exit 1
fi

# Step 1: build.
cargo build --release "$@"

# Step 2: copy the program into the mod.
BUILT="${CARGO_TARGET_DIR:-target}/wasm32-unknown-unknown/release/{{program}}.wasm"
mkdir -p "$MODS/{{id}}/programs"
cp "$BUILT" "$MODS/{{id}}/programs/{{program}}.wasm"
echo "build.sh: copied the program to $MODS/{{id}}/programs/{{program}}.wasm"

# Step 3: the game checks the mod. The game's program is beside its mods folder (on a Mac,
# inside the application there).
GAME_DIR=$(dirname "$MODS")
GAME=""
for candidate in "$GAME_DIR/rc2k" "$GAME_DIR"/*.app/Contents/MacOS/rc2k; do
    if [ -x "$candidate" ]; then
        GAME="$candidate"
        break
    fi
done
if [ -z "$GAME" ]; then
    echo "build.sh: the game's program was not found in $GAME_DIR, so the mod was not checked."
    echo "Start the game and look at options, mods."
    exit 0
fi
cd "$GAME_DIR"
"$GAME" --check-mod {{id}}
