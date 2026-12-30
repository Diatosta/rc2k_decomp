#!/usr/bin/env python3
"""Makes the Box Racer's own sounds for its mod `rc2k_test_car`:

    python3 tools/test_assets/make_car_media.py <mod folder>

Writes in the mod's folder `media/`:
  box_revs.wav, box_throttle.wav   two looping engine sounds (mono, 16 bits, 22050 Hz, one second, a whole number of
                                   cycles so the loop does not click), made by adding harmonics: a buzzy saw for the revs and
                                   a hollow, odd-harmonic hum with a little noise for the throttle
  box_name.wav                     a three-note rising beep, the announcer's line in the car choice
The car's file (`cars/rc2k_test_car.toml`) names them in `[sounds]`. Everything is made up
here from nothing (no original sound). Needs only Python. The car's icons and the service area's picture are made by
the game (`make_car_by_game.py`).
"""

import math
import os
import struct
import sys

RATE = 22050


# ---- sounds ----

def wav(samples):
    data = b"".join(struct.pack("<h", max(-32767, min(32767, round(s * 32767)))) for s in samples)
    head = b"RIFF" + struct.pack("<I", 36 + len(data)) + b"WAVEfmt " + struct.pack("<IHHIIHH", 16, 1, 1, RATE, RATE * 2, 2, 16)
    return head + b"data" + struct.pack("<I", len(data)) + data


def engine(odd_only, noise_level):
    """One second, 50 Hz and its harmonics: every partial and the wobble have a whole number of cycles in it."""
    out = []
    seed = 12345
    for n in range(RATE):
        t = n / RATE
        wobble = 1 + 0.15 * math.sin(2 * math.pi * 5 * t)
        s = 0.0
        for k in range(1, 25):
            if odd_only and k % 2 == 0:
                continue
            s += math.sin(2 * math.pi * 50 * k * t + 3 * math.sin(2 * math.pi * 10 * t)) / k
        seed = (seed * 1103515245 + 12345) & 0x7FFFFFFF
        s += noise_level * ((seed / 0x7FFFFFFF) * 2 - 1)
        out.append(s * wobble)
    # The noise's ends meet: the first stretch blends into the last, so the loop has no step.
    fade = 800
    for n in range(fade):
        mix = n / fade
        out[n] = out[n] * mix + out[RATE - fade + n] * (1 - mix)
    peak = max(abs(s) for s in out)
    return [s / peak * 0.8 for s in out]


def announcer():
    out = []
    for note in (261.63, 329.63, 392.0):
        length = int(RATE * 0.3)
        for n in range(length):
            t = n / RATE
            env = min(1, n / 400) * min(1, (length - n) / 800)
            out.append(0.6 * env * (math.sin(2 * math.pi * note * t) + 0.3 * math.sin(2 * math.pi * 2 * note * t)) / 1.3)
        out.extend([0.0] * int(RATE * 0.05))
    return out


def main():
    if len(sys.argv) != 2:
        sys.exit("usage: make_car_media.py <mod folder>")
    media = os.path.join(os.path.abspath(sys.argv[1]), "media")
    os.makedirs(media, exist_ok=True)

    def write(name, data):
        with open(os.path.join(media, name), "wb") as f:
            f.write(data)

    write("box_revs.wav", wav(engine(False, 0.0)))
    write("box_throttle.wav", wav(engine(True, 0.6)))
    write("box_name.wav", wav(announcer()))


main()
