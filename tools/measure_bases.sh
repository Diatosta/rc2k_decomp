#!/bin/bash
# Times the computer driver on each of the game's 36 stages, the single rally's run, in the car of
# each class the stage editor's "Time the stage" uses (A8, A7, A6, A5; the first gearbox), and
# prints a line a stage and class: the track (in the order of `rally::COURSES`), the class, the
# finish time and of it the time with the foot down (hundredths of a second), and the checkpoints
# the driver got stuck at. What `rc2k_core::mods::stage_measure::BASE_DRIVER` holds. Run in a game
# folder; $1 is the program, $2 how many runs at once (default 4). Each run takes seconds to a
# minute; nothing is saved.
set -u
PROGRAM=${1:-./rc2k}
AT_ONCE=${2:-4}
OUT=$(mktemp -d)
CARS=("Seat Cordoba WRC" "Renault Megane" "Peugeot 106 Maxi" "Nissan Micra Maxi")
one() {
  local t=$1 c=$2
  SDL_VIDEODRIVER=offscreen SDL_AUDIODRIVER=dummy RC2K_NO_ERROR_DIALOG=1 "$PROGRAM" \
    --allow-another --only-mod none --measure-stage "$OUT/$t.$c.txt" --mode single \
    --stage "$((t / 6 + 1))-$((t % 6 + 1))" --car "${CARS[$c]}" --gearbox 1 --then quit \
    > /dev/null 2>&1
}
for t in $(seq 0 35); do
  for c in 0 1 2 3; do
    one "$t" "$c" &
    while [ "$(jobs -rp | wc -l)" -ge "$AT_ONCE" ]; do wait -n; done
  done
done
wait
for t in $(seq 0 35); do
  for c in 0 1 2 3; do
    f="$OUT/$t.$c.txt"
    echo "$t $c $(head -1 "$f" | awk '{print $NF}') $(sed -n 2p "$f" | awk '{print $NF}') $(sed -n 3p "$f")"
  done
done
rm -r "$OUT"
