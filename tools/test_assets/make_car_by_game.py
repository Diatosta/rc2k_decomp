#!/usr/bin/env python3
"""Has the game draw the Box Racer's icons and its picture of the service area, with a van in the car's colours beside it:

    python3 tools/test_assets/make_car_by_game.py <the game's program> <the game's folder>

The game's folder is an installed game with the mod `rc2k_test_car` in its `mods`. Written, all both into the mod
(`mods/rc2k_test_car/`) and beside the Blender file (`tools/blender/samples/`):
  pictures/box_icon.pcx, pictures/box_icon_mask.pcx   the race icon and its mask (`--car-icons`)
  media/box_small.pcx     the small picture of the results rows, also by `--car-icons`
  media/box_van.png       the van's picture for `--van`: the plain van's (`--van-template`) painted over. What is clear in it is
                          magenta, as in the game's own pictures: the game refuses a mod with a PNG with alpha in `media/`
  media/box_service.png   the service area's picture (`--service-picture`)
Unlike the car's other files the last two are made from the original game's pictures: the van's panels, the tent and the place
are its. Needs Pillow and numpy.
"""

import os
import shutil
import subprocess
import sys
import tempfile

import numpy as np
from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
from car_pictures import LETTERS  # noqa: E402

CAR = "rc2k_test_car:rc2k_test_car"
MOD = os.path.abspath(os.path.join(HERE, "..", "..", "mods", "rc2k_test_car"))
SAMPLES = os.path.abspath(os.path.join(HERE, "..", "blender", "samples"))

# The places below are counted on the template's 256 pixels a side; the painted one has twice as many, as the car's own.
SIDE, SCALE = 256, 2
ORANGE = (242, 89, 13)
# The colour the game takes for clear.
CLEAR = (255, 0, 255)
# The brightness of the white panels, which becomes the colour itself: what is darker shades it.
PANEL = 214.0
NAME = "BOX RACER"

# What keeps its own colours: the inside of the van and its wheels, the front's grille, lamps and number plate, and the rear's
# foot with its lamps and plate (left, top, right, bottom).
KEPT = [(155, 0, 256, 89), (30, 63, 47, 73), (17, 63, 29, 73), (50, 63, 62, 73), (26, 76, 52, 84), (78, 79, 155, 89)]
# A sticker of the original van's on its bonnet, painted over from the pixels right of it.
STICKER = (5, 42, 20, 49)
# White: the bonnet's two stripes, as the car's, and a band round the van.
STRIPES = [(27, 41, 34, 54), (43, 41, 50, 54), (78, 58, 155, 65), (23, 137, 256, 144), (0, 221, 233, 228)]
# The name: its text, the letters' pixel and its top left corner. The two sides (the upper one is seen in the picture), and
# the rear doors.
NAMES = [(NAME, 3, 68, 107), (NAME, 3, 26, 191), ("BOX", 3, 91, 27)]
# Black and white squares at the rear end of each side: the corner, the squares' side, how many along and down.
CHECKS = [(236, 107, 5, 4, 4), (0, 191, 5, 4, 4)]


def smooth(value, low, high):
    """0 below `low`, 1 above `high`, and a soft step between."""
    part = np.clip((value - low) / (high - low), 0.0, 1.0)
    return part * part * (3 - 2 * part)


def fill(layer, left, top, right, bottom, value):
    layer[round(top * SCALE):round(bottom * SCALE), round(left * SCALE):round(right * SCALE)] = value


def write(layer, text, pixel, left, top):
    """The letters of `text` (`car_pictures.LETTERS`: 5 x 7, a gap of one between them) from the corner (left, top)."""
    for n, letter in enumerate(text):
        for row, bits in enumerate(LETTERS[letter]):
            for column in range(5):
                if bits >> (4 - column) & 1:
                    x, y = left + (6 * n + column) * pixel, top + row * pixel
                    fill(layer, x, y, x + pixel, y + pixel, 1.0)


def painted(template):
    """The template with the car's colours on its white panels; windows, seams, lamps and shades stay."""
    size = (SIDE * SCALE, SIDE * SCALE)
    pixels = np.asarray(template.convert("RGBA")).copy()
    left, top, right, bottom = STICKER
    pixels[top:bottom, left:right] = pixels[top:bottom, right:right + 1]
    colours = np.asarray(Image.fromarray(pixels[..., :3]).resize(size, Image.Resampling.BICUBIC)).astype(float)
    # The game's windows are clear or not, with nothing between.
    opaque = np.asarray(Image.fromarray(pixels[..., 3]).resize(size, Image.Resampling.BICUBIC)) >= 128

    bright, grey = colours.max(axis=2), colours.max(axis=2) - colours.min(axis=2)
    # How much of a pixel is the panels' paint: bright and without a colour.
    paint = smooth(bright, 70, 135) * (1 - smooth(grey, 45, 90))
    for box in KEPT:
        fill(paint, *box, 0.0)
    white, black = np.zeros(paint.shape), np.zeros(paint.shape)
    for box in STRIPES:
        fill(white, *box, 1.0)
    for name in NAMES:
        write(white, *name)
    for left, top, side, along, down in CHECKS:
        for n in range(along * down):
            x, y = left + n % along * side, top + n // along * side
            fill(white if (n % along + n // along) % 2 else black, x, y, x + side, y + side, 1.0)

    shade = (bright / PANEL)[..., None]
    paints = np.where(white[..., None] > 0, 236.0, np.where(black[..., None] > 0, 28.0, np.array(ORANGE, float)))
    # Above the panels' brightness the paint shines: it goes on towards white, a part of the way.
    shiny = np.clip(shade - 1, 0, 1)
    over = paints * np.minimum(shade, 1) + (255 - paints) * shiny * 0.8
    mixed = colours + (over - colours) * paint[..., None]
    return Image.fromarray(np.where(opaque[..., None], np.clip(np.rint(mixed), 0, 255), CLEAR).astype(np.uint8), "RGB")


def main():
    if len(sys.argv) != 3:
        sys.exit("usage: make_car_by_game.py <the game's program> <the game's folder>")
    program, game = map(os.path.abspath, sys.argv[1:])
    van, service = "media/box_van.png", "media/box_service.png"
    # What the game names the icons after the car, and what they are here.
    icons = {"icon": "pictures/box_icon.pcx", "icon_mask": "pictures/box_icon_mask.pcx", "results": "media/box_small.pcx"}

    def beside(name):
        return os.path.join(SAMPLES, name)

    def ask(*switches):
        subprocess.run([program, *switches], cwd=game, check=True)
    ask("--van-template", beside(van))
    painted(Image.open(beside(van))).save(beside(van), optimize=True)
    ask("--service-picture", CAR, "--van", beside(van), "--out", beside(service))
    with tempfile.TemporaryDirectory() as folder:
        ask("--car-icons", CAR, "--out", folder)
        for kind, name in icons.items():
            shutil.copy(os.path.join(folder, "%s_%s.pcx" % (CAR.split(":")[1], kind)), beside(name))
    for name in (van, service, *icons.values()):
        shutil.copy(beside(name), os.path.join(MOD, name))


if __name__ == "__main__":
    main()
