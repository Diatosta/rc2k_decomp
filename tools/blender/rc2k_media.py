"""The pictures and sounds of a car, for the car add-on: those of its menu pages, its icon and its engine, each picked
from any place in the form "Pictures and sounds" (`rc2k_panel`), and the images its model wears.

The collection's custom properties name the files by their place in the mod's folder (`rc2k_picture_service`, ...). The
files themselves lie at the same place beside the Blender file, from where the export brings them. `pick` puts a file
there: as it is when the game takes it so, else made into what the game takes. What was picked is noted in
`rc2k_changed` (`file:<place>`) until the next export, which writes it over the one the mod has."""

import os
import re
import struct
import wave

if __package__:
    from . import rc2k_assets as assets
    from . import rc2k_pages as pages
else:
    import rc2k_assets as assets
    import rc2k_pages as pages

try:
    import numpy
except ImportError:  # the self-test without it leaves out what makes pictures
    numpy = None

PAGE, SLIDE, SMALL, ICON = (800, 600), (640, 480), (64, 32), (82, 42)
MOST_SLIDES = 100
PAGE_LIST, SLIDE_LIST = "rc2k_pictures_pages", "rc2k_pictures_slides"
PAGE_NAMES = ("Description page", "Engine page", "Technical page", "Dimensions page")
# The form's single files: the property, its name, the kind of file, what it is.
SOUNDS = (("rc2k_sound_revs", "Engine, off the throttle", "loop", "The engine's loop as it turns"),
          ("rc2k_sound_throttle", "Engine, on the throttle", "loop", "The engine's loop under load"),
          ("rc2k_sound_announcer", "The car's name, spoken", "speech", "Said in the car choice when the car is shown"))
PICTURES = (("rc2k_picture_service", "Service area", "page", "Behind the service area's screen"),
            ("rc2k_picture_results", "Results", "small", "The small car beside a driver in the results"),
            ("rc2k_icon", "Race icon", "icon", "The car in the race's corner"),
            ("rc2k_icon_mask", "Its shape", "mask", "Black where the icon is, white where it is see-through"))
SIZES = {"page": PAGE, "slide": SLIDE, "small": SMALL}
SEE_THROUGH = (255, 0, 255)
# The changes' lines of picked files.
PICKED = "file:"
# A place in the mod's folder the export brings a file to: no drive, no root, no way up.
PLACE = re.compile(r"(?!pictures/|models/)[\w.-]+(/[\w.-]+)*")


# ---- the lists ----

def files_of(props, key):
    """The files of a list property; a page not given is ""."""
    files = [name.strip() for name in str(props.get(key) or "").split(",")]
    if key == PAGE_LIST:
        return (files + [""] * len(PAGE_NAMES))[:len(PAGE_NAMES)]
    return [name for name in files if name]


def put_files(props, key, files):
    if any(files):
        props[key] = ",".join(files)
    else:
        props.pop(key, None)


# ---- what the game takes ----

def picture_head(data):
    """(kind, width, height, whether the game takes it as a menu picture, planes) of a PNG's or a PCX's bytes; None
    for another file."""
    if data[:8] == b"\x89PNG\r\n\x1a\n" and len(data) >= 33:
        width, height, bits, colours, _, _, interlaced = struct.unpack_from(">IIBBBBB", data, 16)
        return "png", width, height, bits == 8 and colours in (2, 3) and not interlaced, 1
    if len(data) > 128 and data[0] == 10 and data[2] == 1:
        x0, y0, x1, y1 = struct.unpack_from("<4H", data, 4)
        return "pcx", x1 - x0 + 1, y1 - y0 + 1, data[3] == 8 and data[65] in (1, 3), data[65]
    return None


def fits(kind, data):
    """Whether the game takes the picture's bytes as they are for the kind."""
    head = picture_head(data)
    if head is None or not head[3]:
        return False
    form, width, height, _, planes = head
    if kind in ("icon", "mask"):
        return form == "pcx" and (width, height) == (assets.PICTURE_SIDE,) * 2
    if kind == "small":
        return form == "pcx" and planes == 3 and width <= SMALL[0] and height <= SMALL[1]
    return (width, height) == SIZES[kind]


def sound_problem(kind, path):
    """What the game refuses of a sound, or None."""
    try:
        with wave.open(path, "rb") as sound:
            channels, wide, rate, frames = sound.getparams()[:4]
    except (wave.Error, EOFError) as why:
        return "not a WAV file of plain sound (%s)" % why
    if channels != 1 or wide != 2 or not 8000 <= rate <= 48000:
        return "it has %d channel(s) of %d bits at %d Hz; the game takes mono, 16 bits, 8000 to 48000 Hz" % (channels, wide * 8, rate)
    if frames < 2000:
        return "it is too short: %d samples, at least 2000" % frames
    most = 1 if kind == "loop" else 8
    if os.path.getsize(path) > most << 20:
        return "it is bigger than %d MB" % most
    return None


# ---- making a picture fit ----

def resized(pixels, width, height):
    """The pixels (rows, columns, RGBA bytes) at another size, each the mean of those it covers."""
    rows, columns = pixels.shape[:2]
    down, across = -(-rows // height), -(-columns // width)
    ys = ((numpy.arange(height * down) + 0.5) * rows / (height * down)).astype(int)
    xs = ((numpy.arange(width * across) + 0.5) * columns / (width * across)).astype(int)
    out = numpy.empty((height, width, 4), dtype=numpy.float32)
    for y in range(height):
        some = pixels[ys[y * down:(y + 1) * down]][:, xs].astype(numpy.float32)
        # A see-through pixel's colour does not count.
        some[:, :, :3] *= some[:, :, 3:] / 255.0
        out[y] = some.reshape(down, width, across, 4).mean(axis=(0, 2))
    out[:, :, :3] /= numpy.maximum(out[:, :, 3:], 1.0) / 255.0
    return numpy.clip(out + 0.5, 0, 255).astype(numpy.uint8)


def filling(pixels, width, height):
    """The middle of the picture that has the size's shape, at that size."""
    rows, columns = pixels.shape[:2]
    high, wide = min(rows, max(1, columns * height // width)), min(columns, max(1, rows * width // height))
    top, left = (rows - high) // 2, (columns - wide) // 2
    return resized(pixels[top:top + high, left:left + wide], width, height)


def inside(pixels, width, height):
    """The whole picture in the middle of a see-through one of the size."""
    seen = numpy.argwhere(pixels[:, :, 3] > 0)
    if len(seen):
        (top, left), (bottom, right) = seen.min(axis=0), seen.max(axis=0) + 1
        pixels = pixels[top:bottom, left:right]
    rows, columns = pixels.shape[:2]
    scale = min(width / columns, height / rows)
    wide, high = max(1, min(width, round(columns * scale))), max(1, min(height, round(rows * scale)))
    out = numpy.zeros((height, width, 4), dtype=numpy.uint8)
    top, left = (height - high) // 2, (width - wide) // 2
    out[top:top + high, left:left + wide] = resized(pixels, wide, high)
    return out


def made(kind, pixels):
    """The game's file of a kind made from a picture's pixels: [(what for, extension, bytes)]; an icon gives its shape
    too."""
    if kind in ("page", "slide"):
        width, height = SIZES[kind]
        return [(kind, ".png", assets.png_bytes(width, height, filling(pixels, width, height)[:, :, :3].tobytes()))]
    if kind == "small":
        small = inside(pixels, *SMALL)
        small[small[:, :, 3] < 128] = (*SEE_THROUGH, 255)
        return [(kind, ".pcx", assets.pcx_bytes(*SMALL, small[:, :, :3].tobytes()))]
    side, (width, height) = assets.PICTURE_SIDE, ICON
    icon, mask = numpy.zeros((side, side, 3), numpy.uint8), numpy.full((side, side, 3), 255, numpy.uint8)
    small = inside(pixels, width, height)
    icon[:height, :width] = small[:, :, :3]
    mask[:height, :width] = 255 - small[:, :, 3:]
    return [("icon", ".pcx", assets.pcx_bytes(side, side, icon.tobytes())), ("mask", ".pcx", assets.pcx_bytes(side, side, mask.tobytes()))]


# ---- picking ----

def free_place(beside, folder, name, extension, data):
    """A place for a file in `folder` beside the Blender file: one that is free, or that has the same file already."""
    n = 1
    while True:
        place = "%s/%s%s%s" % (folder, name, "" if n == 1 else "_%d" % n, extension)
        path = os.path.join(beside, place)
        if not os.path.exists(path):
            return place
        with open(path, "rb") as f:
            if f.read() == data:
                return place
        n += 1


def keep(beside, folder, name, extension, data):
    """Writes the file beside the Blender file; its place."""
    place = free_place(beside, folder, name, extension, data)
    path = os.path.join(beside, place)
    if not os.path.exists(path):
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "wb") as f:
            f.write(data)
    return place


def pick(path, kind, beside, pixels_of):
    """Puts a file picked for a kind beside the Blender file (the folder `beside`): (what for, its place in the mod's
    folder) for it, and for an icon's shape made with it. `pixels_of(path)` reads any picture."""
    name = assets.clean_name(os.path.splitext(os.path.basename(path))[0])
    with open(path, "rb") as f:
        data = f.read()
    if kind in ("loop", "speech"):
        why = sound_problem(kind, path)
        if why:
            raise ValueError("%s: %s" % (os.path.basename(path), why))
        ready = [(kind, ".wav", data)]
    elif fits(kind, data):
        ready = [(kind, "." + picture_head(data)[0], data)]
    elif kind == "mask":
        raise ValueError("%s: the icon's shape is a PCX of 256 x 256; picking any picture as the icon makes both"
                         % os.path.basename(path))
    else:
        ready = made(kind, pixels_of(path))
    if kind in ("icon", "mask"):
        # An icon is named, not placed: the picture `pictures/<name>.pcx`.
        return [(what, keep(beside, "pictures", name + ("_mask" if what == "mask" and what != kind else ""), extension, made_data))
                for what, extension, made_data in ready]
    own = os.path.relpath(os.path.realpath(path), os.path.realpath(beside)).replace(os.sep, "/") if same_drive(path, beside) else ""
    if ready[0][2] is data and PLACE.fullmatch(own) and ".." not in own.split("/"):
        return [(kind, own)]
    return [(kind, keep(beside, "media", name, ready[0][1], ready[0][2]))]


def same_drive(a, b):
    return os.path.splitdrive(os.path.realpath(a))[0].lower() == os.path.splitdrive(os.path.realpath(b))[0].lower()


def named(place):
    """The name of the picture at `pictures/<name>.pcx`."""
    return os.path.splitext(os.path.basename(place))[0]


def put(props, key, n, picked):
    """Notes in the properties what `pick` gave for the property `key` (the `n`th of a list; one past it: another)."""
    for what, place in picked:
        pages.note(props, PICKED + place)
        if key in (PAGE_LIST, SLIDE_LIST):
            files = files_of(props, key)
            if n < len(files):
                files[n] = place
            else:
                files.append(place)
            put_files(props, key, files)
        elif what in ("icon", "mask"):
            props["rc2k_icon" if what == "icon" else "rc2k_icon_mask"] = named(place)
        else:
            props[key] = place


def picked_files(props):
    """The places of the files picked since the last export."""
    return {line[len(PICKED):] for line in str(props.get(pages.CHANGED, "")).splitlines() if line.startswith(PICKED)}


def self_test():
    import tempfile
    props = {PAGE_LIST: "media/a.png, media/b.png,media/c.png,media/d.png", SLIDE_LIST: "x.png"}
    assert files_of(props, PAGE_LIST)[1] == "media/b.png" and files_of({}, PAGE_LIST) == [""] * 4 and files_of({}, SLIDE_LIST) == []
    put(props, PAGE_LIST, 1, [("page", "media/new.png")])
    put(props, SLIDE_LIST, 5, [("slide", "media/s.png")])
    put(props, "rc2k_icon", 0, [("icon", "pictures/i.pcx"), ("mask", "pictures/i_mask.pcx")])
    assert props[PAGE_LIST] == "media/a.png,media/new.png,media/c.png,media/d.png" and props[SLIDE_LIST] == "x.png,media/s.png"
    assert (props["rc2k_icon"], props["rc2k_icon_mask"]) == ("i", "i_mask")
    assert picked_files(props) == {"media/new.png", "media/s.png", "pictures/i.pcx", "pictures/i_mask.pcx"}
    put_files(props, SLIDE_LIST, [])
    assert SLIDE_LIST not in props
    with tempfile.TemporaryDirectory() as beside, tempfile.TemporaryDirectory() as far:
        def wav(path, channels):
            with wave.open(path, "wb") as sound:
                sound.setnchannels(channels)
                sound.setsampwidth(2)
                sound.setframerate(22050)
                sound.writeframes(b"\0" * 2 * channels * 4000)
        loop, wide = os.path.join(far, "My Revs.wav"), os.path.join(far, "wide.wav")
        wav(loop, 1)
        wav(wide, 2)
        assert pick(loop, "loop", beside, None) == [("loop", "media/my_revs.wav")]
        assert pick(loop, "loop", beside, None) == [("loop", "media/my_revs.wav")]
        assert pick(os.path.join(beside, "media", "my_revs.wav"), "loop", beside, None) == [("loop", "media/my_revs.wav")]
        for bad in (wide, __file__):
            try:
                pick(bad, "loop", beside, None)
                raise AssertionError("%s is let through" % bad)
            except ValueError:
                pass
        # A page of the right size goes as it is, and another file of the same name beside it.
        for colour, place in ((b"\1\2\3", "media/page.png"), (b"\3\2\1", "media/page_2.png")):
            path = os.path.join(far, "page.png")
            with open(path, "wb") as f:
                f.write(assets.png_bytes(*PAGE, colour * (PAGE[0] * PAGE[1])))
            assert pick(path, "page", beside, None) == [("page", place)]
        if numpy is None:
            return
        # A red car of 40 x 20 in the middle of a see-through picture.
        pixels = numpy.zeros((100, 100, 4), numpy.uint8)
        pixels[40:60, 30:70] = (200, 0, 0, 255)
        with open(os.path.join(far, "Car.webp"), "wb") as f:
            f.write(b"a picture of another kind")
        picked = pick(os.path.join(far, "Car.webp"), "icon", beside, lambda _: pixels)
        assert picked == [("icon", "pictures/car.pcx"), ("mask", "pictures/car_mask.pcx")]
        read = []
        for _, place in picked:
            with open(os.path.join(beside, place), "rb") as f:
                read.append(assets.read_pcx(f.read()))
        assert all(r[:2] == (256, 256) for r in read)
        middle, corner = (21 * 256 + 41) * 3, (100 * 256 + 100) * 3
        assert read[0][2][middle:middle + 3] == b"\xc8\0\0" and read[1][2][middle] == 0 and read[1][2][corner] == 255
        _, place = pick(os.path.join(far, "Car.webp"), "small", beside, lambda _: pixels)[0]
        with open(os.path.join(beside, place), "rb") as f:
            data = f.read()
        assert fits("small", data) and assets.read_pcx(data)[:2] == SMALL
        for kind in ("page", "slide"):
            _, extension, data = made(kind, pixels)[0]
            assert extension == ".png" and fits(kind, data) and not fits("small", data)
