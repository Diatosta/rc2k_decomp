"""The picture of a car in the service area, for the car add-on: the game itself draws it, in the scene the pictures of
its own cars were taken in (its switch `--service-picture`), so what is here is how the game is found and asked. The
buttons are in the form "Pictures and sounds" (`rc2k_panel`).

The collection keeps where the car was last exported to (`rc2k_car_file`) and the van beside it (`rc2k_service_van`,
`rc2k_service_van_picture`). The vans are the player's own game's: here are only their names."""

import os
import sys
import zlib

if __package__:
    from . import rc2k_assets as assets
    from . import rc2k_car as car
else:
    import rc2k_assets as assets
    import rc2k_car as car

PICTURE = "rc2k_picture_service"
# The last picture made here: its place and what was in it, so that the next one takes its place, but never that of a
# picture the user made or changed.
MADE = "rc2k_service_made"
PLAIN, OWN = "plain", "own"
# The game's vans as its `--van` names them, in its order (a test of the game's holds them to its list).
VANS = (("ford", "van"), ("vauxhall", "van"), ("honda", "van"), ("renault", "camper"), ("subaru-estate", "estate car"),
        ("subaru", "lorry"), ("proton", "van"), ("mitsubishi", "van"), ("peugeot-ultron", "van"), ("hyundai", "lorry"),
        ("skoda", "van"), ("volkswagen", "van"), ("citroen", "van"), ("peugeot", "van"), ("seat", "van"),
        ("nissan-micra", "van"), ("nissan-almera", "van"), ("seat-ibiza", "van"))
PROGRAM_NAMES = ("rc2k.exe",) if sys.platform == "win32" else ("rc2k",)
# Where the game is installed on macOS, apart from its files.
MAC_PROGRAM = "Rally Championship.app/Contents/MacOS/rc2k"
# The game takes a few seconds; one that is not done after this many never will be.
LONGEST = 180


def van_items():
    """The vans as a dropdown's items."""
    return ([(PLAIN, "Plain", "A white van with no team's name")]
            + [(name, "%s (%s)" % (name.replace("-", " ").title(), shape), "The %s of one of the game's teams" % shape)
               for name, shape in VANS]
            + [(OWN, "My own picture", "The plain van with a picture of yours")])


class Target:
    """The car a picture is of, by its file: the game's folder, the mod's id and what the game's switch calls the
    car."""

    def __init__(self, path):
        if not path:
            raise ValueError("export the car first (File > Export > Rally Championship car), into your mod in the game's "
                             "folder mods: the game draws the car from there")
        self.file = os.path.abspath(path)
        folder, self.stem = car.car_target(self.file)
        mods = os.path.dirname(folder)
        self.game = os.path.dirname(mods)
        if os.path.basename(mods).lower() != "mods" or assets.game_files(self.game) is None:
            raise ValueError("the game draws the car, so its mod must be in the game's folder mods, and %s is not: export "
                             "the car there" % folder)
        self.mod = os.path.basename(folder)
        if car.is_new_car(self.stem):
            self.car = "%s:%s" % (self.mod, self.stem)
        elif "/" in self.stem:
            self.car = self.stem.replace("/", ":")
        else:
            self.car = "game:%d" % int(self.stem)

    def arguments(self, van, out):
        """The program's switches for the picture into the file `out`."""
        return ["--service-picture", self.car, "--only-mod", self.mod, "--van", van, "--out", out]


def van_of(choice, picture):
    """What `--van` is given for the choice in the list and the picture's file."""
    if choice != OWN:
        return choice
    if not picture:
        raise ValueError("choose the van's picture, or another van")
    if not os.path.isfile(picture):
        raise ValueError("the van's picture is not there: %s" % picture)
    if os.path.splitext(picture)[1].lower() not in (".png", ".pcx"):
        raise ValueError("the van's picture is a PNG or a PCX: %s" % picture)
    return os.path.abspath(picture)


def program_in(game):
    """The game's program for the game in the folder `game`: there, or where macOS keeps it; None when it is not found."""
    places = [os.path.join(game, name) for name in PROGRAM_NAMES] if game else []
    if sys.platform == "darwin":
        places += [os.path.join(folder, MAC_PROGRAM) for folder in (game, "/Applications", os.path.expanduser("~/Applications"))
                   if folder]
    return next((path for path in places if os.path.isfile(path)), None)


def chosen_program(path):
    """The program at a path the user chose: a macOS application stands for the program in it."""
    inside = os.path.join(path.rstrip("/"), "Contents", "MacOS", "rc2k")
    return inside if path.rstrip("/").endswith(".app") and os.path.isfile(inside) else path


def why_not(code, said, warned):
    """Why the game made no picture, in its own words: `said` and `warned` are what it wrote to its two outputs."""
    for text in (said, warned):
        lines = [line.strip() for line in text.splitlines() if line.strip()]
        if lines:
            return "\n".join(lines[-25:])
    return "the game ended with code %s and said nothing" % code


# ---- the picture kept beside the Blender file ----

def sum_of(data):
    return "%08x" % zlib.crc32(data)


def place_for(props, beside, stem, data, free_place):
    """The place in the mod's folder for the picture `data` just made: that of the last one made here, unless it was
    changed since, else a free one (`free_place` as in `rc2k_media`)."""
    place, _, old = str(props.get(MADE) or "").partition(" ")
    path = os.path.join(beside, place)
    if place and place == props.get(PICTURE) and os.path.isfile(path):
        with open(path, "rb") as f:
            if sum_of(f.read()) == old:
                return place
    return free_place(beside, "media", car.asset_id(stem) + "_service", ".png", data)


def keep(props, beside, stem, data, free_place):
    """Writes the picture beside the Blender file and notes it as the last one made; its place."""
    place = place_for(props, beside, stem, data, free_place)
    path = os.path.join(beside, place)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "wb") as f:
        f.write(data)
    props[MADE] = "%s %s" % (place, sum_of(data))
    return place


def beside_the_blend(bpy):
    """The options of a property that may hold a path from the Blender file's folder (`//media/van.png`). A Blender that
    knows the option shows such a path as a file that is not there, and opens its file window elsewhere, without it;
    an older one refuses the word."""
    known = "is_path_supports_blend_relative" in bpy.types.Property.bl_rna.properties
    return {"options": {"ANIMATABLE", "PATH_SUPPORTS_BLEND_RELATIVE"}} if known else {}


def register():
    import bpy
    bpy.types.Collection.rc2k_car_file = bpy.props.StringProperty(
        name="The car's file", subtype="FILE_PATH", **beside_the_blend(bpy),
        description="The car in your mod, in the game's folder: mods/<mod>/cars/<car>.toml. Exporting or importing the car "
                    "sets it")
    bpy.types.Collection.rc2k_service_van = bpy.props.EnumProperty(
        name="Van", items=van_items(), default=PLAIN, description="The van beside the car")
    bpy.types.Collection.rc2k_service_van_picture = bpy.props.StringProperty(
        name="Its picture", subtype="FILE_PATH", **beside_the_blend(bpy),
        description="The van's picture, a square PNG or PCX laid out as the one the button beside it makes")


def unregister():
    import bpy
    for name in ("rc2k_car_file", "rc2k_service_van", "rc2k_service_van_picture"):
        delattr(bpy.types.Collection, name)


def self_test():
    import tempfile
    assert len({name for name, _ in VANS}) == len(VANS) and len(van_items()) == len(VANS) + 2
    with tempfile.TemporaryDirectory() as game:
        for folder in ("files/a", "files/b", "mods/boxy/cars/other", "elsewhere/cars"):
            os.makedirs(os.path.join(game, folder))
        cars = os.path.join(game, "mods", "boxy", "cars")
        for file, called in (("boxy.toml", "boxy:boxy"), ("05.toml", "game:5"), ("other/fast.toml", "other:fast")):
            target = Target(os.path.join(cars, file))
            assert (target.car, target.mod, target.game) == (called, "boxy", game)
        assert target.arguments("ford", "x.png") == ["--service-picture", "other:fast", "--only-mod", "boxy", "--van", "ford",
                                                     "--out", "x.png"]
        for bad in ("", os.path.join(game, "elsewhere", "cars", "boxy.toml")):
            try:
                Target(bad)
                raise AssertionError("%r is let through" % bad)
            except ValueError:
                pass
        picture = os.path.join(game, "van.png")
        assert van_of("ford", "") == "ford" and van_of(PLAIN, picture) == PLAIN
        for bad in ("", picture, __file__):
            try:
                van_of(OWN, bad)
                raise AssertionError("%r is let through" % bad)
            except ValueError:
                pass
        with open(picture, "wb") as f:
            f.write(b"a picture")
        assert van_of(OWN, picture) == picture
        program = os.path.join(game, PROGRAM_NAMES[0])
        assert program_in(game) != program and program_in("") is None or sys.platform == "darwin"
        with open(program, "wb"):
            pass
        assert program_in(game) == program and chosen_program(program) == program

        def free(beside, folder, name, extension, data):
            n = 1
            while os.path.exists(os.path.join(beside, "%s/%s_%d%s" % (folder, name, n, extension))):
                n += 1
            return "%s/%s_%d%s" % (folder, name, n, extension)
        # The next picture takes the last one's place, but not once that was changed or another is named.
        props = {}
        for data, place in ((b"one", 1), (b"two", 1)):
            props[PICTURE] = keep(props, game, "05", data, free)
            assert props[PICTURE] == "media/car_05_service_%d.png" % place
        with open(os.path.join(game, props[PICTURE]), "wb") as f:
            f.write(b"painted over")
        props[PICTURE] = keep(props, game, "05", b"three", free)
        assert props[PICTURE] == "media/car_05_service_2.png"
        props[PICTURE] = "media/another.png"
        assert keep(props, game, "05", b"four", free) == "media/car_05_service_3.png"
    assert why_not(1, "\n It was not made: x\n", "WARNING") == "It was not made: x" and why_not(-6, "", "boom\n") == "boom"
    assert "-6" in why_not(-6, "", "")
