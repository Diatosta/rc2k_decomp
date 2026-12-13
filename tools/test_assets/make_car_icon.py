#!/usr/bin/env python3
"""Draws the Box Racer's HUD icon and adds it to the test car mod `rc2k_test_car`:

    python3 tools/test_assets/make_car_icon.py <mod folder>

Writes `pictures/box_icon.pcx` (the colour sheet) and `pictures/box_icon_mask.pcx` (its mask) in the mod's folder, each
256 x 256 pixels with the 82 x 42 icon in the top left corner, as the game's icon sheets are, and lists both in the mod's
`assets.toml` (the car's file names them with `icon` and `icon_mask`: make_car.py sets those). A simple side view of the
car, made of boxes and two wheels, drawn here from nothing; the mask is black where the icon is and white elsewhere, as
the game's are. Needs only Python.
"""

import os
import sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "blender"))
import rc2k_assets as assets  # noqa: E402

SIDE = 256
ICON = (82, 42)
SUPER = 4  # samples a pixel's side
NAMES = ("box_icon", "box_icon_mask")

# The side view, in icon pixels: (kind, x0, y0, x1, y1, colour). The ground is y = 36; the car faces left.
SHAPES = [
    ("rect", 5, 20, 77, 31, (242, 89, 13)),  # the body
    ("rect", 20, 10, 62, 21, (242, 89, 13)),  # the cabin
    ("rect", 23, 12, 38, 20, (150, 210, 245)),  # the windows
    ("rect", 41, 12, 59, 20, (150, 210, 245)),
    ("rect", 5, 26, 77, 29, (255, 255, 255)),  # the stripe
    ("rect", 2, 22, 8, 31, (60, 60, 60)),  # the bumpers
    ("rect", 74, 22, 80, 31, (60, 60, 60)),
    ("rect", 74, 14, 77, 21, (30, 30, 30)),  # the spoiler and its post
    ("rect", 60, 11, 80, 14, (30, 30, 30)),
    ("disc", 20, 32, 6.5, (25, 25, 25)),  # the wheels
    ("disc", 60, 32, 6.5, (25, 25, 25)),
    ("disc", 20, 32, 3, (225, 225, 225)),
    ("disc", 60, 32, 3, (225, 225, 225)),
]


def covers(shape, x, y):
    if shape[0] == "rect":
        return shape[1] <= x < shape[3] and shape[2] <= y < shape[4]
    return (x - shape[1]) ** 2 + (y - shape[2]) ** 2 <= shape[3] ** 2


def sample(px, py):
    """The colour of the icon at (px, py) as 0 to 255 values and the share of the pixel the car covers (0 to 1)."""
    total, covered = [0, 0, 0], 0
    for sy in range(SUPER):
        for sx in range(SUPER):
            x, y = px + (sx + 0.5) / SUPER, py + (sy + 0.5) / SUPER
            hit = None
            for shape in SHAPES:
                if covers(shape, x, y):
                    hit = shape[-1]
            if hit is not None:
                covered += 1
                for k in range(3):
                    total[k] += hit[k]
    if not covered:
        return (0, 0, 0), 0.0
    return tuple(c // covered for c in total), covered / (SUPER * SUPER)


def sheets():
    colour = bytearray(SIDE * SIDE * 3)
    mask = bytearray(b"\xff" * (SIDE * SIDE * 3))
    for y in range(ICON[1]):
        for x in range(ICON[0]):
            rgb, share = sample(x, y)
            at = (y * SIDE + x) * 3
            colour[at:at + 3] = bytes(rgb)
            # The game takes a pixel's alpha as the mask's opposite: black is the icon.
            mask[at:at + 3] = bytes([round(255 * (1 - share))] * 3)
    return bytes(colour), bytes(mask)


def listed(text, name):
    return any(line.strip() == 'name = "%s"' % name for line in text.splitlines())


def main():
    if len(sys.argv) != 2:
        sys.exit("usage: make_car_icon.py <mod folder>")
    folder = os.path.abspath(sys.argv[1])
    os.makedirs(os.path.join(folder, "pictures"), exist_ok=True)
    for name, data in zip(NAMES, sheets()):
        with open(os.path.join(folder, "pictures", name + ".pcx"), "wb") as f:
            f.write(assets.pcx_bytes(SIDE, SIDE, data))
    path = os.path.join(folder, "assets.toml")
    text = open(path).read() if os.path.exists(path) else ""
    for name in NAMES:
        if not listed(text, name):
            text = text.rstrip("\n") + '\n\n[[picture]]\nname = "%s"\ntitle = "%s"\n' % (name, name)
    with open(path, "w") as f:
        f.write(text.lstrip("\n"))


main()
