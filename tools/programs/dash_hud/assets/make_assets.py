#!/usr/bin/env python3
"""Makes the three files the Dash HUD mod ships beside its program:

    dial.png    the face of the rev counter, with no scale on it (the program paints the scale)
    needle.png  the needle, lying to the right of its pivot
    digits.ttf  a small font of the digits and a few letters, drawn here from straight strokes

Run it with the folder to write to:

    python3 make_assets.py ../../../mods/dash_hud/programs

It needs Pillow (the pictures) and fontTools (the font). Nothing here comes from the game: the
pictures are drawn by this script and the font's shapes are the lists of strokes below.
"""
import math
import sys
from pathlib import Path

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen
from PIL import Image, ImageDraw

# The pictures are drawn four times as large and scaled down, which smooths their edges.
SMOOTH = 4


def scaled_down(picture: Image.Image, size) -> Image.Image:
    """The picture drawn SMOOTH times as large, at its real size.

    Each pixel is the plain average of the SMOOTH by SMOOTH pixels it stands for (a sharper
    filter leaves a faint line beside every hard edge). The colours are averaged by how solid
    they are, so a clear pixel beside the shape does not darken the shape's edge. A clear pixel
    that touches the shape then takes the colour of the shape beside it: the game smooths a
    picture it draws larger or turned by mixing neighbouring pixels, and would mix the edge with
    whatever colour the clear pixel held.
    """
    small = picture.convert("RGBa").resize(size, Image.BOX).convert("RGBA")
    pixels = small.load()
    width, height = small.size
    clear = [(x, y) for y in range(height) for x in range(width) if pixels[x, y][3] == 0]
    colours = {}
    for x, y in clear:
        near = [
            pixels[x + dx, y + dy]
            for dx in (-1, 0, 1)
            for dy in (-1, 0, 1)
            if 0 <= x + dx < width and 0 <= y + dy < height and pixels[x + dx, y + dy][3] > 0
        ]
        if near:
            colours[x, y] = tuple(sum(pixel[n] for pixel in near) // len(near) for n in range(3))
    for (x, y), colour in colours.items():
        pixels[x, y] = (*colour, 0)
    return small

# ---------------------------------------------------------------- the dial

DIAL_SIDE = 256


def make_dial(path: Path) -> None:
    side = DIAL_SIDE * SMOOTH
    picture = Image.new("RGBA", (side, side), (0, 0, 0, 0))
    draw = ImageDraw.Draw(picture)
    # A light rim, a dark ring inside it and the near-black face.
    draw.ellipse([0, 0, side - 1, side - 1], fill=(190, 195, 205, 255))
    rim = 6 * SMOOTH
    draw.ellipse([rim, rim, side - 1 - rim, side - 1 - rim], fill=(40, 44, 52, 255))
    face = 12 * SMOOTH
    draw.ellipse([face, face, side - 1 - face, side - 1 - face], fill=(16, 18, 24, 235))
    scaled_down(picture, (DIAL_SIDE, DIAL_SIDE)).save(path)


# ---------------------------------------------------------------- the needle

# The needle's picture: its pivot is NEEDLE_PIVOT pixels in from the left, in the middle of its
# height (the program turns the picture about that point).
NEEDLE_SIZE = (120, 16)
NEEDLE_PIVOT = 20


def make_needle(path: Path) -> None:
    width, height = (NEEDLE_SIZE[0] * SMOOTH, NEEDLE_SIZE[1] * SMOOTH)
    picture = Image.new("RGBA", (width, height), (0, 0, 0, 0))
    draw = ImageDraw.Draw(picture)
    middle = height / 2
    pivot = NEEDLE_PIVOT * SMOOTH
    # The blade: wide at the pivot, a point at the tip.
    draw.polygon(
        [(4 * SMOOTH, middle - 3 * SMOOTH), (width - 1, middle), (4 * SMOOTH, middle + 3 * SMOOTH)],
        fill=(255, 120, 40, 255),
    )
    # The hub over the pivot.
    hub = 7 * SMOOTH
    draw.ellipse([pivot - hub, middle - hub, pivot + hub, middle + hub], fill=(60, 64, 72, 255))
    inner = 3 * SMOOTH
    draw.ellipse(
        [pivot - inner, middle - inner, pivot + inner, middle + inner], fill=(200, 204, 212, 255)
    )
    scaled_down(picture, NEEDLE_SIZE).save(path)


# ---------------------------------------------------------------- the font

# A glyph is drawn on a grid 6 wide and 10 high (x to the right, y up from the baseline) as
# strokes: each a line from one grid point to another, STROKE thick. One grid step is UNIT font
# units.
UNIT = 100
STROKE = 1.4
ADVANCE = 8  # grid steps from one glyph to the next
# The grid starts this many steps in from the glyph's left edge, which leaves the same room on
# its right: the strokes (which reach half a stroke past the grid) lie inside the glyph's own
# width, in its middle. The game draws nothing of a letter outside its line.
LEFT = (ADVANCE - 6) / 2

# The corners of the grid's "display": bottom left, bottom right, middle left, ...
BL, BR, ML, MR, TL, TR = (0, 0), (6, 0), (0, 5), (6, 5), (0, 10), (6, 10)

GLYPHS = {
    "0": [(BL, BR), (BR, TR), (TR, TL), (TL, BL)],
    "1": [((3, 0), (3, 10)), ((3, 10), (1, 8))],
    "2": [(TL, TR), (TR, MR), (MR, ML), (ML, BL), (BL, BR)],
    "3": [(TL, TR), (TR, BR), (BR, BL), (ML, MR)],
    "4": [(TL, ML), (ML, MR), (TR, BR)],
    "5": [(TR, TL), (TL, ML), (ML, MR), (MR, BR), (BR, BL)],
    "6": [(TR, TL), (TL, BL), (BL, BR), (BR, MR), (MR, ML)],
    "7": [(TL, TR), (TR, (2, 0))],
    "8": [(BL, BR), (BR, TR), (TR, TL), (TL, BL), (ML, MR)],
    "9": [(BL, BR), (BR, TR), (TR, TL), (TL, ML), (ML, MR)],
    "R": [(BL, TL), (TL, TR), (TR, MR), (MR, ML), ((2, 5), BR)],
    "N": [(BL, TL), (TL, BR), (BR, TR)],
    "P": [(BL, TL), (TL, TR), (TR, MR), (MR, ML)],
    "M": [(BL, TL), (TL, (3, 5)), ((3, 5), TR), (TR, BR)],
    "X": [(BL, TR), (TL, BR)],
    "K": [(BL, TL), (ML, TR), (ML, BR)],
    "H": [(BL, TL), (BR, TR), (ML, MR)],
    "-": [(ML, MR)],
    ".": [((3, 0), (3, 0.01))],
    " ": [],
}


def stroke_outline(start, end):
    """The four corners of a stroke, as a rectangle round its line with square ends that reach
    half a stroke past each end (so strokes that meet at a corner close it)."""
    (x0, y0), (x1, y1) = start, end
    length = math.hypot(x1 - x0, y1 - y0)
    along = ((x1 - x0) / length, (y1 - y0) / length)
    across = (-along[1], along[0])
    half = STROKE / 2
    corners = []
    for end_x, end_y, way in ((x0, y0, -1), (x1, y1, 1)):
        for side in (1, -1) if way == -1 else (-1, 1):
            corners.append(
                (
                    (LEFT + end_x + along[0] * half * way + across[0] * half * side) * UNIT,
                    (end_y + along[1] * half * way + across[1] * half * side) * UNIT,
                )
            )
    return [(round(x), round(y)) for x, y in corners]


def is_clockwise(points) -> bool:
    area = 0
    for (x0, y0), (x1, y1) in zip(points, points[1:] + points[:1]):
        area += x0 * y1 - x1 * y0
    return area < 0


def draw_glyph(strokes):
    pen = TTGlyphPen(None)
    for start, end in strokes:
        corners = stroke_outline(start, end)
        # Every outline runs the same way round, so strokes that overlap add up to one shape.
        if not is_clockwise(corners):
            corners.reverse()
        pen.moveTo(corners[0])
        for corner in corners[1:]:
            pen.lineTo(corner)
        pen.closePath()
    return pen.glyph()


def make_font(path: Path) -> None:
    names = {" ": "space", ".": "period", "-": "hyphen"}
    for digit, name in zip("0123456789", "zero one two three four five six seven eight nine".split()):
        names[digit] = name
    glyph_name = lambda char: names.get(char, char)
    order = [".notdef"] + [glyph_name(char) for char in GLYPHS]
    builder = FontBuilder(unitsPerEm=1000, isTTF=True)
    builder.setupGlyphOrder(order)
    builder.setupCharacterMap({ord(char): glyph_name(char) for char in GLYPHS})
    glyphs = {glyph_name(char): draw_glyph(strokes) for char, strokes in GLYPHS.items()}
    # The glyph a text gets for a character the font has not: an empty box.
    glyphs[".notdef"] = draw_glyph([(BL, BR), (BR, TR), (TR, TL), (TL, BL)])
    builder.setupGlyf(glyphs)
    builder.setupHorizontalMetrics({name: (ADVANCE * UNIT, 0) for name in order})
    # The line reaches a grid step above the glyphs' top and below the baseline.
    builder.setupHorizontalHeader(ascent=11 * UNIT, descent=-1 * UNIT)
    builder.setupNameTable(
        {
            "familyName": "Dash Digits",
            "styleName": "Regular",
            "copyright": "Made for the Dash HUD sample mod of rc2k by its script make_assets.py.",
            "licenseDescription": "Part of the rc2k project: use it under the project's licence.",
        }
    )
    builder.setupOS2(sTypoAscender=11 * UNIT, sTypoDescender=-1 * UNIT, usWinAscent=11 * UNIT, usWinDescent=1 * UNIT)
    builder.setupPost()
    builder.save(path)


def main() -> None:
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    folder = Path(sys.argv[1])
    folder.mkdir(parents=True, exist_ok=True)
    make_dial(folder / "dial.png")
    make_needle(folder / "needle.png")
    make_font(folder / "digits.ttf")
    print(f"wrote dial.png, needle.png and digits.ttf to {folder}")


if __name__ == "__main__":
    main()
