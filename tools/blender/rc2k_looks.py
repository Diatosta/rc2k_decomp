"""The things on a car that change while it is driven, for the car add-on (`rc2k_car.py`): the race number and the
rally's plate, the lamps' lit faces, the cracks of the windows, the wheels' blurred rims, the rev display; and the
places the lights glow from.

A thing has some looks, and the game draws a face of it only while the car shows that look (the digit 4 of the
number's tens on car 42). A mesh of one look is named by it (`number_tens_4`, `lit_brake_left`, `crack_windscreen`);
what follows the name is free (`number_tens_4.001`). A thing whose looks are numbered may be one mesh with no number
(`number_tens`), a panel whose picture holds the looks side by side: the exporter makes each look's face from it
(`panel_shift`).

A light is an empty named `light_<name>`, on the car's right side; the game mirrors it.
"""

PICTURE_SIDE = 256


class Thing:
    """`variant`, its number in a face; `looks`, the names of its looks by their numbers; `part`, the car's part its
    faces belong to unless the mesh's `rc2k_part` names another; `over`, whether its faces lie on others and are
    drawn after them."""

    def __init__(self, variant, looks, part, over=True):
        self.variant, self.looks, self.part, self.over = variant, looks, part, over


def _numbered(stem, count):
    return {n: "%s_%d" % (stem, n) for n in range(count)}


def _lamp(name):
    return {0: "dark_" + name, 1: "lit_" + name}


# The things whose looks are numbered, by the name of their panel.
NUMBERED = {
    "number_tens": Thing(6, _numbered("number_tens", 10), "body"),
    "number_units": Thing(7, _numbered("number_units", 10), "body"),
    "number_below_10": Thing(9, _numbered("number_below_10", 10), "body"),
    "rally_plate": Thing(8, _numbered("rally_plate", 7), "body"),
    # What it shows: a look every `rc2k_rev_display` revs, else the base car's (a look every 250 revs, by a table).
    "rev_display": Thing(5, _numbered("rev_display", 36), "interior"),
}
# How many looks a panel gives: the rev displays of the game's cars have 14 or 15.
PANEL_LOOKS = {"rev_display": 14}

# The variant of a window's cracks.
CRACKS = 28
THINGS = list(NUMBERED.values()) + [
    Thing(variant, {0: wheel + "_slow", 1: wheel + "_fast"}, wheel, over=False)
    for variant, wheel in ((1, "wheel_fl"), (2, "wheel_rl"), (3, "wheel_rr"), (4, "wheel_fr"))
] + [
    Thing(variant, _lamp(name), part)
    for variant, name, part in (
        (10, "head_left", "body"), (11, "head_right", "body"),
        (12, "brake_left", "body"), (13, "brake_right", "body"), (18, "brake_middle", "body"),
        (22, "reverse_left", "body"), (23, "reverse_right", "body"),
        (24, "tail_left", "body"), (25, "tail_right", "body"),
        (26, "fog_left", "body"), (27, "fog_right", "body"),
        # The spot lamps, lit on a night stage: four on the bonnet, two in the bumper.
        (14, "spot_1", "lamps"), (15, "spot_2", "lamps"), (16, "spot_3", "lamps"), (17, "spot_4", "lamps"),
        (19, "spot_5", "front_bumper"), (20, "spot_6", "front_bumper"),
    )
] + [
    Thing(CRACKS, {1: "crack_windscreen", 2: "crack_front_left", 3: "crack_rear_left", 4: "crack_back",
               5: "crack_rear_right", 6: "crack_front_right"}, "windows", over=False),
]
BY_VARIANT = {thing.variant: thing for thing in THINGS}
BY_NAME = {name: (thing, look) for thing in THINGS for look, name in thing.looks.items()}

# The looks an imported car shows in Blender, the others hidden: car 42 with its lamps dark and its glass whole.
SHOWN = {"number_tens_4", "number_units_2", "rally_plate_1", "rev_display_0"}
# The Blender collections an imported car's objects are put in, by the beginning of their names.
COLLECTIONS = (("number_", "numbers"), ("rally_plate", "numbers"), ("rev_display", "rev display"), ("lit_", "lamps"),
               ("dark_", "lamps"), ("crack_", "cracks"), ("wheel_", "wheels"), ("light_", "lights"), ("view_", "cameras"),
               ("wiper_", "wipers"), ("inside_wiper_", "wipers"))

# The lights, in the order of the game's records. All but the middle one are pairs.
LIGHTS = ("head", "spot_1", "spot_2", "spot_3", "brake", "brake_middle", "tail", "reverse", "fog")
LIGHT_NAME = "light_"
MIDDLE_LIGHT = "brake_middle"
# A car's bytes in the game's file of lights (`s/data/ldata`): the places, three numbers each, in 1/65536 m.
LIGHTS_FILE = "s/data/ldata"
LIGHTS_BYTES = 0x90


def _named(name, names):
    """The longest of `names` that `name` begins with, a number at its end being the whole number; or None."""
    low = name.lower()
    found = [n for n in names if low.startswith(n) and not low[len(n):len(n) + 1].isdigit()]
    return max(found, key=len, default=None)


def looks_of(name):
    """What a mesh's name says it is: (thing, the numbers of its looks), one look or, for a panel, each of them in
    turn; None for a mesh that is no look of anything."""
    one = _named(name, BY_NAME)
    if one:
        thing, look = BY_NAME[one]
        return thing, [look]
    panel = _named(name, NUMBERED)
    if panel:
        return NUMBERED[panel], list(range(PANEL_LOOKS.get(panel, len(NUMBERED[panel].looks))))
    return None


def panel_shift(name, uvs, look):
    """How far (u, v in pixels) a panel's face moves over its picture for look `look`. `uvs` are the places of the
    panel's corners on the picture, the look 0; the next looks lie to its right, each as wide, and when the picture
    ends they go on in the next row under the first."""
    left, top = min(u for u, _ in uvs), min(v for _, v in uvs)
    wide, high = max(u for u, _ in uvs) - left, max(v for _, v in uvs) - top
    slack = 0.5  # the pixels a panel laid by hand may be out by
    if wide <= slack or high <= slack:
        raise ValueError("%s has no place on its picture: lay its UVs over the look 0" % name)
    in_row = max(1, int((PICTURE_SIDE - left + slack) // wide))
    shift = (look % in_row * wide, look // in_row * high)
    if top + shift[1] + high > PICTURE_SIDE + slack:
        raise ValueError("%s: its picture has no room for the look %d (each look is as large as the panel's place on "
                         "the picture, %d x %d pixels, left to right, then the next row)" % (name, look, wide, high))
    return shift


def part_of(thing, given, parts):
    """The part a thing's faces belong to: the one `given` (the mesh's `rc2k_part`) or the thing's own."""
    if given is None:
        return thing.part
    if given not in parts:
        raise ValueError("rc2k_part: %s is no part of a car (the parts are %s)" % (given, ", ".join(parts)))
    return given


def is_look(variant, look):
    """Whether the game has the look `look` of the thing `variant`."""
    return variant in BY_VARIANT and look in BY_VARIANT[variant].looks


def collection_of(name):
    """The name of the collection an object is imported into; None for the car's own."""
    return next((collection for start, collection in COLLECTIONS if name.startswith(start)), None)


def light_of(name):
    """The light an empty's name says it is, or None."""
    names = {LIGHT_NAME + light: light for light in LIGHTS}
    found = _named(name, names)
    return names[found] if found else None


def game_lights(data, car, unit):
    """The lights of the game's car `car` from its file of lights: {name: (x to the right, y up, z ahead)}, metres;
    a light the car does not have is left out."""
    import struct
    if len(data) < (car + 1) * LIGHTS_BYTES:
        return {}
    words = struct.unpack_from("<%di" % (3 * len(LIGHTS)), data, car * LIGHTS_BYTES)
    out = {}
    for n, name in enumerate(LIGHTS):
        x, y, z = (v / unit for v in words[3 * n:3 * n + 3])
        if x or y or z:
            # The game draws the middle light as the left one of a pair.
            out[name] = (-x if name == MIDDLE_LIGHT else x, y, z)
    return out


def lights_text(lights):
    """The `[model.lights]` of a car's file; no text for a car that has its base car's lights."""
    if not lights:
        return ""
    lines = ["%s = [%s]\n" % (name, ", ".join(repr(round(v, 3) + 0.0) for v in lights[name]))
             for name in LIGHTS if name in lights]
    return "\n[model.lights]\n" + "".join(lines)


def self_test():
    assert len(BY_VARIANT) == len(THINGS) == 27 and 21 not in BY_VARIANT and max(BY_VARIANT) == 28
    assert looks_of("Number_Tens_4.001") == (NUMBERED["number_tens"], [4])
    assert looks_of("number_tens")[1] == list(range(10)) == looks_of("number_tens.001")[1]
    assert looks_of("rally_plate")[1] == list(range(7)) and len(looks_of("rev_display")[1]) == 14
    assert looks_of("rev_display_12")[1] == [12] and looks_of("number_below_10_3")[1] == [3]
    assert looks_of("number_below_10")[1] == list(range(10))
    assert looks_of("wheel_fl") is None and looks_of("wheel_fl_fast")[0].variant == 1
    assert looks_of("lit_brake_left")[0].variant == 12 and looks_of("body") is None and looks_of("lamps") is None
    # Five looks fit beside the first one, the sixth begins the next row.
    square = [(6, 10), (56, 10), (56, 60), (6, 60)]
    assert [panel_shift("p", square, k) for k in (0, 4, 5, 6)] == [(0, 0), (200, 0), (0, 50), (50, 50)]
    for uvs, look in (([(0, 200), (128, 256)], 2), ([(0, 0), (0, 0)], 0)):
        try:
            panel_shift("p", uvs, look)
            raise AssertionError("a panel with no room is refused")
        except ValueError:
            pass
    assert light_of("light_brake_middle.002") == "brake_middle" and light_of("light_brake") == "brake"
    assert light_of("Light") is None
    assert lights_text({"fog": (0.5, 0.25, -2)}) == "\n[model.lights]\nfog = [0.5, 0.25, -2.0]\n"
