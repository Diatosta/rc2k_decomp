#!/usr/bin/env python3
"""Makes the Box Racer's own sounds and menu pictures for the test car mod `rc2k_test_car`:

    python3 tools/test_assets/make_car_media.py <mod folder>

Writes in the mod's folder `media/`:
  box_revs.wav, box_throttle.wav   two looping engine sounds (mono, 16 bits, 22050 Hz, one second, a whole number of
                                   cycles so the loop does not click), made by adding harmonics: a buzzy saw for the revs and
                                   a hollow, odd-harmonic hum with a little noise for the throttle
  box_name.wav                     a three-note rising beep, the announcer's line in the car choice
  box_page1.png .. box_page4.png   the car choice's four pages (800 x 600): a blue panel with a drawn box car
  box_service.png                  the service area's background (800 x 600): a tent over the box car
  box_small.pcx                    the small picture of the results rows (a 24 bit PCX of 46 x 21, magenta around)
The car's file (`cars/rc2k_test_car.toml`) names them in `[sounds]` and `[pictures]`. Everything is made up here from nothing (no original picture or sound), and plainly drawn. Needs only Python.
"""

import math
import os
import struct
import sys
import zlib

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "blender"))
import rc2k_assets as assets  # noqa: E402

RATE = 22050
W, H = 800, 600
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

    def gradient(self, y0, y1, top, bottom):
        for y in range(y0, y1):
            k = (y - y0) / max(1, y1 - y0 - 1)
            self.rect(0, y, self.w, y + 1, tuple(round(a + (b - a) * k) for a, b in zip(top, bottom)))

    def raw(self):
        return b"".join(bytes(r) for r in self.rows)

    def png(self):
        data = b"".join(b"\x00" + bytes(r) for r in self.rows)

        def chunk(kind, body):
            return struct.pack(">I", len(body)) + kind + body + struct.pack(">I", zlib.crc32(kind + body))

        return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", self.w, self.h, 8, 2, 0, 0, 0))
                + chunk(b"IDAT", zlib.compress(data, 9)) + chunk(b"IEND", b""))


def box_car(c, x, y, scale, body=(242, 89, 13), window=(150, 210, 245)):
    """A side view of the box car, its left end at x and its wheels' bottom at y, 80 units long."""
    def u(v):
        return round(v * scale)

    c.rect(x + u(5), y - u(32), x + u(77), y - u(21), body)
    c.rect(x + u(20), y - u(42), x + u(62), y - u(31), body)
    c.rect(x + u(23), y - u(40), x + u(38), y - u(32), window)
    c.rect(x + u(41), y - u(40), x + u(59), y - u(32), window)
    c.rect(x + u(5), y - u(26), x + u(77), y - u(23), (255, 255, 255))
    c.rect(x + u(2), y - u(30), x + u(8), y - u(21), (60, 60, 60))
    c.rect(x + u(74), y - u(30), x + u(80), y - u(21), (60, 60, 60))
    c.rect(x + u(74), y - u(38), x + u(77), y - u(31), (30, 30, 30))
    c.rect(x + u(60), y - u(41), x + u(80), y - u(38), (30, 30, 30))
    for cx in (20, 60):
        c.disc(x + u(cx), y - u(6.5), u(6.5), (25, 25, 25))
        c.disc(x + u(cx), y - u(6.5), u(3), (225, 225, 225))


def page(number):
    c = Canvas(W, H, (0, 0, 20))
    c.gradient(0, H, (0, 0, 30), (10, 10, 90))
    # The panel the page's texts lie over, rounded by discs at its ends.
    c.rect(60, 120, 740, 480, (30, 40, 140))
    c.disc(60, 300, 180, (30, 40, 140))
    c.rect(40, 60, 760, 80, (200, 200, 255))
    box_car(c, 80 + 40 * number, 460, 4, window=(150, 210, 245))
    c.rect(80, 462, 740, 468, (20, 20, 70))
    for k in range(4):
        c.rect(80 + k * 170, 40, 80 + k * 170 + (150 if k == number else 40), 52, (255, 200, 0))
    return c


def service():
    c = Canvas(W, H, (0, 0, 0))
    c.gradient(0, 300, (120, 180, 240), (200, 225, 250))
    c.gradient(300, H, (90, 85, 80), (60, 58, 55))
    for x in (110, 690):
        c.rect(x, 90, x + 10, 540, (120, 120, 125))
    c.rect(60, 60, 740, 130, (235, 235, 235))
    c.rect(60, 130, 740, 142, (190, 190, 195))
    box_car(c, 180, 480, 5.5)
    c.rect(150, 486, 650, 496, (30, 30, 30))
    return c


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
    for n in range(4):
        write("box_page%d.png" % (n + 1), page(n).png())
    write("box_service.png", service().png())
    s = small()
    write("box_small.pcx", assets.pcx_bytes(s.w, s.h, s.raw()))


main()
