#!/usr/bin/env python3
"""Makes the Box Racer's own sounds and menu pictures for its mod `rc2k_test_car`:

    python3 tools/test_assets/make_car_media.py <mod folder>

Writes in the mod's folder `media/`:
  box_revs.wav, box_throttle.wav   two looping engine sounds (mono, 16 bits, 22050 Hz, one second, a whole number of
                                   cycles so the loop does not click), made by adding harmonics: a buzzy saw for the revs and
                                   a hollow, odd-harmonic hum with a little noise for the throttle
  box_name.wav                     a three-note rising beep, the announcer's line in the car choice
  box_small.pcx                    the small picture of the results rows (a 24 bit PCX of 46 x 21, magenta around)
The car's file (`cars/rc2k_test_car.toml`) names them in `[sounds]` and `[pictures]`. Everything is made up
here from nothing (no original picture or sound), and plainly drawn. Needs only Python. The service area's picture is made by the
game (`make_car_van.py`).
"""

import math
import os
import struct
import sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "blender"))
import rc2k_assets as assets  # noqa: E402

RATE = 22050
MAGENTA = (255, 0, 255)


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


# ---- pictures ----

class Canvas:
    def __init__(self, width, height, fill):
        self.w, self.h = width, height
        self.rows = [bytearray(bytes(fill) * width) for _ in range(height)]

    def rect(self, x0, y0, x1, y1, rgb):
        x0, x1 = max(0, x0), min(self.w, x1)
        if x0 >= x1:
            return
        run = bytes(rgb) * (x1 - x0)
        for y in range(max(0, y0), min(self.h, y1)):
            self.rows[y][x0 * 3:x1 * 3] = run

    def disc(self, cx, cy, r, rgb):
        for y in range(max(0, int(cy - r)), min(self.h, int(cy + r) + 1)):
            span = math.sqrt(max(0.0, r * r - (y - cy) ** 2))
            self.rect(round(cx - span), y, round(cx + span) + 1, y + 1, rgb)

    def raw(self):
        return b"".join(bytes(r) for r in self.rows)


def box_car(c, x, y, scale, body=(242, 89, 13), window=(150, 210, 245)):
    """A side view of the box car, its left end at x and its wheels' bottom at y, 80 units long."""
    def u(v):
        return round(v * scale)

    c.rect(x + u(5), y - u(21), x + u(77), y - u(10), body)
    c.rect(x + u(20), y - u(31), x + u(62), y - u(20), body)
    c.rect(x + u(23), y - u(29), x + u(38), y - u(21), window)
    c.rect(x + u(41), y - u(29), x + u(59), y - u(21), window)
    c.rect(x + u(5), y - u(15), x + u(77), y - u(12), (255, 255, 255))
    c.rect(x + u(2), y - u(19), x + u(8), y - u(10), (60, 60, 60))
    c.rect(x + u(74), y - u(19), x + u(80), y - u(10), (60, 60, 60))
    c.rect(x + u(74), y - u(27), x + u(77), y - u(20), (30, 30, 30))
    c.rect(x + u(60), y - u(30), x + u(80), y - u(27), (30, 30, 30))
    for cx in (20, 60):
        c.disc(x + u(cx), y - u(6.5), u(6.5), (25, 25, 25))
        c.disc(x + u(cx), y - u(6.5), u(3), (225, 225, 225))


def small():
    c = Canvas(46, 21, MAGENTA)
    box_car(c, 0, 20, 0.56)
    # An underbody joins the wheels, bumpers and body into the one shape the sprite builder expects.
    c.rect(2, 8, 44, 14, (242, 89, 13))
    return c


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
    s = small()
    write("box_small.pcx", assets.pcx_bytes(s.w, s.h, s.raw()))


main()
