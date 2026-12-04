#!/usr/bin/env python3
"""Makes the high-resolution sample's picture: 2048 x 2048, drawn from nothing (no game picture in it).

    make_picture.py OUT.png [LABEL]

The stage's start plate shows the top third of its texture, over its whole width, so the picture is a
test card in that band: a hairline grid every 16 pixels, a heavier line every 128, rings of one-pixel
lines, the figures 2048 large in the middle and small in the band's corners (a picture of the game's own
size could not draw the small ones). The rest of the picture is the grid alone. LABEL (a name of a
texture, for finding which one a face shows) is written small above the figures. Needs Pillow.
"""
import sys
from PIL import Image, ImageDraw, ImageFont

SIZE = 2048
FINE, MEDIUM = 16, 128
# The rows of the picture the plate shows, from the top.
BAND = 720
BACKGROUND = (22, 34, 58, 255)
FINE_LINE = (60, 84, 128, 255)
MEDIUM_LINE = (120, 160, 220, 255)
RING = (90, 120, 170, 255)
INK = (255, 236, 120, 255)
FONTS = ("DejaVuSans-Bold.ttf", "/usr/share/fonts/TTF/DejaVuSans-Bold.ttf",
         "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf", "Arial Bold.ttf", "arialbd.ttf")


def font(size):
    for name in FONTS:
        try:
            return ImageFont.truetype(name, size)
        except OSError:
            continue
    return ImageFont.load_default(size)


def centred(draw, middle, text, size, fill):
    draw.text(middle, text, font=font(size), fill=fill, anchor="mm")


def make(label):
    image = Image.new("RGBA", (SIZE, SIZE), BACKGROUND)
    draw = ImageDraw.Draw(image)
    for at in range(0, SIZE, FINE):
        line = MEDIUM_LINE if at % MEDIUM == 0 else FINE_LINE
        draw.line([(at, 0), (at, SIZE - 1)], fill=line, width=1)
        draw.line([(0, at), (SIZE - 1, at)], fill=line, width=1)
    # rings closer and closer: a moire if the picture is shown smaller than it is
    centre = (SIZE // 2, BAND // 2)
    for radius in range(60, 340, 5):
        draw.ellipse([centre[0] - radius, centre[1] - radius, centre[0] + radius, centre[1] + radius],
                     outline=RING, width=1)
    box = [centre[0] - 440, centre[1] - 150, centre[0] + 440, centre[1] + 150]
    draw.rectangle(box, fill=BACKGROUND)
    draw.rectangle(box, outline=INK, width=4)
    centred(draw, (centre[0], centre[1] + 12), "2048", 250, INK)
    if label:
        centred(draw, (centre[0], 50), label, 56, INK)
    for x, y in ((110, 60), (SIZE - 110, 60), (110, BAND - 60), (SIZE - 110, BAND - 60)):
        centred(draw, (x, y), "2048", 40, INK)
    draw.rectangle([0, 0, SIZE - 1, BAND], outline=INK, width=6)
    return image


if __name__ == "__main__":
    if len(sys.argv) not in (2, 3):
        sys.exit(__doc__)
    make(sys.argv[2] if len(sys.argv) == 3 else "").save(sys.argv[1], optimize=True)
