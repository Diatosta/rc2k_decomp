#!/bin/bash
# Times the computer driver on each of the game's 36 stages, the single rally's run, in each car
# the stage editor's "Time the stage" may use (`CLASS_CARS`: three of each class, two of A5; the
# first gearbox), and prints a line a stage and car: the track (in the order of `rally::COURSES`),
# the class, the car's place in its class's list, the finish time (hundredths of a second) and the
# checkpoints the driver got stuck at. What `rc2k_core::mods::stage_measure::BASE_DRIVER` holds.
# Run in a game folder; $1 is the program, $2 how many runs at once (default 4). Each run takes
# seconds to a minute; nothing is saved.
set -u
PROGRAM=${1:-./rc2k}
AT_ONCE=${2:-4}
OUT=$(mktemp -d)
CARS=("Seat Cordoba WRC|Subaru Impreza WRC|Mitsubishi Lancer Evo V"
      "Renault Megane|Skoda Octavia|Vauxhall Astra"
      "Peugeot 106 Maxi|Skoda Felicia|Citroen Saxo"
      "Nissan Micra Maxi|Ford Puma")
one() {
  local t=$1 c=$2 k=$3 car=$4
  SDL_VIDEODRIVER=offscreen SDL_AUDIODRIVER=dummy RC2K_NO_ERROR_DIALOG=1 "$PROGRAM" \
    --allow-another --only-mod none --measure-stage "$OUT/$t.$c.$k.txt" --mode single \
    --stage "$((t / 6 + 1))-$((t % 6 + 1))" --car "$car" --gearbox 1 --then quit \
    > /dev/null 2>&1
}
for t in $(seq 0 35); do
  for c in 0 1 2 3; do
    IFS='|' read -ra list <<< "${CARS[$c]}"
    for k in "${!list[@]}"; do
      one "$t" "$c" "$k" "${list[$k]}" &
      while [ "$(jobs -rp | wc -l)" -ge "$AT_ONCE" ]; do wait -n; done
    done
  done
done
wait
for t in $(seq 0 35); do
  for c in 0 1 2 3; do
    IFS='|' read -ra list <<< "${CARS[$c]}"
    for k in "${!list[@]}"; do
      f="$OUT/$t.$c.$k.txt"
      echo "$t $c $k $(head -1 "$f" | awk '{print $NF}') $(sed -n 2p "$f")"
    done
  done
done
rm -r "$OUT"
