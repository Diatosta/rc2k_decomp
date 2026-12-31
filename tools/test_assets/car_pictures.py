"""The made-up pictures of the test car's changing parts (`make_car.py`): the marks (the door's digits and rally
plates, the rev display's, the lamps' colours), the rims and the glass. A picture is a function of a place (x to the
right, y down, 0 to 256; not always whole, as the pictures are finer) that gives its colour, with an alpha where it has
one; a cell is a place on it, (left, top, right, bottom).

The marks' digits, plates and rev display are laid out as the exporter's panels want them: a cell a look, left to
right, then the next row."""

import math

WHITE, BLACK, RED = (1.0, 1.0, 1.0), (0.05, 0.05, 0.05), (0.85, 0.05, 0.05)

# 5 x 7 letters, a row a number, its highest bit the left pixel.
LETTERS = {
    "0": (14, 17, 19, 21, 25, 17, 14), "1": (4, 12, 4, 4, 4, 4, 14), "2": (14, 17, 1, 2, 4, 8, 31),
    "3": (31, 2, 4, 2, 1, 17, 14), "4": (2, 6, 10, 18, 31, 2, 2), "5": (31, 16, 30, 1, 1, 17, 14),
    "6": (6, 8, 16, 30, 17, 17, 14), "7": (31, 1, 2, 4, 8, 8, 8), "8": (14, 17, 17, 14, 17, 17, 14),
    "9": (14, 17, 17, 15, 1, 2, 12), "A": (14, 17, 17, 31, 17, 17, 17), "B": (30, 17, 17, 30, 17, 17, 30),
    "C": (14, 17, 16, 16, 16, 17, 14), "D": (30, 17, 17, 17, 17, 17, 30), "E": (31, 16, 16, 30, 16, 16, 31),
    "I": (14, 4, 4, 4, 4, 4, 14), "K": (17, 18, 20, 24, 20, 18, 17), "L": (16, 16, 16, 16, 16, 16, 31),
    "M": (17, 27, 21, 21, 17, 17, 17), "N": (17, 25, 21, 19, 17, 17, 17), "O": (14, 17, 17, 17, 17, 17, 14),
    "R": (30, 17, 17, 30, 20, 18, 17), "S": (15, 16, 16, 14, 1, 1, 30), "T": (31, 4, 4, 4, 4, 4, 4),
    "U": (17, 17, 17, 17, 17, 17, 14), "W": (17, 17, 17, 21, 21, 27, 17), "X": (17, 17, 10, 4, 10, 17, 17),
    " ": (0,) * 7,
}

# The first look's cell of each panel.
DIGITS = (0, 0, 48, 48)
PLATES = (0, 100, 126, 120)
REVS = (0, 184, 18, 210)
# The plates by the look: the menus' (no rally), then each rally's.
PLATE_TEXTS = ("BOX RACER", "WALES", "KIELDER", "SCOTLAND", "BORDERS", "ULSTER", "MANX")
REV_TEXTS = "0123456789ABCD"

# The plain colours, a cell each in the last row.
COLOURS = {
    "clear dark": (0.45, 0.47, 0.5), "clear lit": (1.0, 1.0, 0.8), "red dark": (0.3, 0.02, 0.02),
    "red lit": (0.8, 0.08, 0.05), "red bright": (1.0, 0.25, 0.2), "yellow lit": (1.0, 0.9, 0.35),
    "board": WHITE,
}
COLOURS_TOP, COLOUR_SIDE, COLOUR_EDGE = 220, 32, 6


def colour_cell(name):
    """A plain colour's cell, its edges left out so that the colours beside it do not show."""
    left = list(COLOURS).index(name) * COLOUR_SIDE
    return (left + COLOUR_EDGE, COLOURS_TOP + COLOUR_EDGE, left + COLOUR_SIDE - COLOUR_EDGE,
            COLOURS_TOP + COLOUR_SIDE - COLOUR_EDGE)


def inked(text, scale, wide, high, x, y):
    """Whether the place (x, y) of a cell `wide` x `high` is on the letters of `text`, in its middle."""
    x -= (wide - (6 * len(text) - 1) * scale) // 2
    y -= (high - 7 * scale) // 2
    if x < 0 or y < 0 or x // scale >= 6 * len(text) or y // scale >= 7 or x // scale % 6 == 5:
        return False
    column, row = int(x // scale), int(y // scale)
    return bool(LETTERS[text[column // 6]][row] >> (4 - column % 6) & 1)


def in_panel(cell, texts, x, y):
    """The text and the place in its cell of a place of the panel whose first cell is `cell`; or None."""
    wide, high = cell[2] - cell[0], cell[3] - cell[1]
    in_row = (256 - cell[0]) // wide
    column, row = (x - cell[0]) // wide, (y - cell[1]) // high
    if x < cell[0] or y < cell[1] or column >= in_row or row * in_row + column >= len(texts):
        return None
    return texts[int(row * in_row + column)], x - cell[0] - column * wide, y - cell[1] - row * high


def marks(x, y):
    digit = in_panel(DIGITS, "0123456789", x, y)
    if digit:
        return BLACK if inked(digit[0], 6, 48, 48, digit[1], digit[2]) else WHITE
    plate = in_panel(PLATES, PLATE_TEXTS, x, y)
    if plate:
        return WHITE if inked(plate[0], 2, 126, 20, plate[1], plate[2]) else RED
    revs = in_panel(REVS, REV_TEXTS, x, y)
    if revs:
        return (1.0, 0.3, 0.1) if inked(revs[0], 3, 18, 26, revs[1], revs[2]) else BLACK
    if COLOURS_TOP <= y < COLOURS_TOP + COLOUR_SIDE:
        named = list(COLOURS.values())
        return named[int(x // COLOUR_SIDE)] if x < len(named) * COLOUR_SIDE else WHITE
    return WHITE


# The rims: the wheel slow, its spokes seen, and fast, its spokes a blur.
SLOW, FAST = (0, 0, 128, 128), (128, 0, 256, 128)


def rims(x, y):
    if y >= 128:
        return BLACK
    fast, dx, dy = x >= 128, x % 128 - 63.5, y - 63.5
    away = math.hypot(dx, dy) / 64
    if away > 0.72:
        return BLACK
    if away > 0.64 or away < 0.14:
        return (0.85, 0.85, 0.88)
    if fast:
        # The spokes' and the gaps' colours run together, darker towards the edge where they are thinner.
        shade = 0.62 - 0.3 * away
        return (shade, shade, shade + 0.02)
    spoke = math.cos(5 * math.atan2(dy, dx)) > 0.55
    return (0.8, 0.8, 0.83) if spoke else (0.15, 0.15, 0.15)


# The rims on gravel and snow tyres, at the same places: a small white dish with round holes, on a high tyre with knobs.
KNOBS, HOLES = 20, 6


def gravel_rims(x, y):
    if y >= 128:
        return BLACK
    fast, dx, dy = x >= 128, x % 128 - 63.5, y - 63.5
    away, turn = math.hypot(dx, dy) / 64, math.atan2(dy, dx)
    if away > 0.88:
        # The knobs' and the gaps' colours run together on a fast wheel.
        return (0.13, 0.12, 0.11) if fast else (0.2, 0.19, 0.17) if math.cos(KNOBS * turn) > 0 else BLACK
    if away > 0.6:
        return BLACK
    if away > 0.54 or away < 0.1:
        return (0.95, 0.95, 0.93)
    if fast:
        shade = 0.62 if 0.26 < away < 0.44 else 0.9
        return (shade, shade, shade - 0.02)
    # The nearest hole's middle: they lie on a circle, one every sixth of a turn.
    step = 2 * math.pi / HOLES
    off = turn - step * round(turn / step)
    hole = math.hypot(away * math.cos(off) - 0.35, away * math.sin(off)) < 0.1
    return (0.12, 0.12, 0.12) if hole else (0.9, 0.9, 0.88)


# The glass: a cell for each shape of window, as wide and high as the window is at this many units to a metre. The black
# trim round it is painted, the rest is clear.
GLASS_SCALE = 190
TRIM_WIDTH, TRIM_CORNER = 0.035 * GLASS_SCALE, 0.05 * GLASS_SCALE


def glass_cells(shapes):
    """The cells of windows of these shapes (a name: its width and height in metres), one under the other."""
    cells, top = {}, 1
    for name, (wide, high) in shapes.items():
        cells[name] = (1, top, 1 + wide * GLASS_SCALE, top + high * GLASS_SCALE)
        top = cells[name][3] + 2
    assert top < 256 and all(cell[2] < 256 for cell in cells.values()), "the windows do not fit on the picture"
    return cells


def glass(cells):
    """The picture of the glass with these cells: clear inside a black trim with round corners."""
    def colour_at(x, y):
        for left, top, right, bottom in cells.values():
            # How far the place is from the edge of the clear part, whose corners are round.
            inset = TRIM_WIDTH + TRIM_CORNER
            across = abs(x - (left + right) / 2) - ((right - left) / 2 - inset)
            down = abs(y - (top + bottom) / 2) - ((bottom - top) / 2 - inset)
            if math.hypot(max(across, 0), max(down, 0)) < TRIM_CORNER:
                return (*BLACK, 0.0)
        return (*BLACK, 1.0)
    return colour_at


# The part of the game's picture of broken glass that has the cracks: its lower half.
CRACKS = (0, 131, 256, 255)


def cracks(x, y):
    """Broken glass as Blender shows it, laid out as the picture of the game that stands for it in the race."""
    if y < CRACKS[1]:
        return BLACK
    dx, dy = x - 120, 2 * (y - 190)
    away, turn = math.hypot(dx, dy), math.atan2(dy, dx) + 0.2 * math.sin(math.hypot(dx, dy) / 17)
    line = abs(math.sin(4.5 * turn)) * max(away, 8) < 5 or abs(away % 45 - 12 - 5 * math.sin(9 * turn)) < 1.6
    return WHITE if line else (0.45, 0.55, 0.6)
