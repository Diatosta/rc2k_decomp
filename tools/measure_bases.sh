#!/bin/bash
# Measures the computer driver on each of the game's 36 stages (the single rally's run, the first
# car and gearbox) and prints the finish times, in the order of `rally::COURSES`: what
# `rc2k_core::mods::stage_measure::BASE_DRIVER` holds. Run in a game folder; $1 is the program.
# Each run takes seconds to a minute; nothing is saved.
set -u
PROGRAM=${1:-./rc2k}
OUT=$(mktemp -d)
for t in $(seq 0 35); do
  SDL_VIDEODRIVER=offscreen SDL_AUDIODRIVER=dummy RC2K_NO_ERROR_DIALOG=1 "$PROGRAM" \
    --allow-another --only-mod none --measure-stage "$OUT/$t.txt" --mode single \
    --stage "$((t / 6 + 1))-$((t % 6 + 1))" --car 1 --gearbox 1 --then quit > /dev/null 2>&1
  echo "$t $(head -1 "$OUT/$t.txt" | awk '{print $NF}') $(sed -n 2p "$OUT/$t.txt")"
done
rm -r "$OUT"
