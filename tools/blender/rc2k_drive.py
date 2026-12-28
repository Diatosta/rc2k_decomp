"""How a car drives, for the car add-on: the figures of its file's `[spec]`, each a field of a form (`rc2k_panel`) that shows
what the car has, its own figure or its base car's.

A figure of its own is in the `[spec]` of the collection's `rc2k_figures`; one that is the base car's again is taken out.
What the form changed goes the way of the pages' fields (`rc2k_pages`), as `spec.<name>`. The base cars' figures are in
`rc2k_cars.toml`, which a test of the game keeps the game's."""

import os

if __package__:
    from . import rc2k_assets as assets
    from . import rc2k_pages as pages
else:
    import rc2k_assets as assets
    import rc2k_pages as pages

DRIVE = "drive_kind"
# The base cars from this number on are hit in a box of their own figures; the others all in the same one.
OWN_BOX_FROM = 23
# The form's parts: each field's figure and place in it, its name, the least and the most, those a slider goes to, and
# what it does. A list's figures that no field shows keep the base car's.
FORM = (
    ("Engine", (
        ("over_top", None, "Power (about bhp)", 0, 100000, 50, 500, "How hard the car pulls; about the engine's horsepower"),
        ("engine_top", None, "Highest revs (rpm)", 1000, 20000, 4000, 12000,
         "The revs the engine is held at: its sound and when the gears change. A gear's top speed is reached here"),
        *(("torque_curve", n, "Torque at %d%% of the revs" % round(n * 12.5), 0.0, 4.0, 0.0, 1.0,
           "How hard the engine pulls here, 1 being all its power figure gives") for n in range(9)),
    )),
    ("Gears", (
        ("gear_count", None, "Forward gears", 3, 7, 3, 7, "The gears between the first and the top one are evenly spaced"),
        ("gearbox_figures", 0, "First gear, short (mph)", 8, 100000, 20, 100,
         "The first gear's top speed with the shortest gearing of the service area. A lower speed pulls harder"),
        ("gearbox_figures", 2, "First gear, long (mph)", 8, 100000, 20, 100,
         "The first gear's top speed with the longest gearing of the service area"),
        ("gearbox_figures", 1, "Top gear, short (mph)", 8, 100000, 60, 250,
         "The top gear's top speed with the shortest gearing of the service area"),
        ("gearbox_figures", 3, "Top gear, long (mph)", 8, 100000, 60, 250,
         "The top gear's top speed with the longest gearing of the service area"),
        ("shift_points", 0, "Changes up at", 0.0, 4.0, 0.5, 1.0, "The automatic gearbox changes up at this share of the highest revs"),
        ("shift_points", 1, "Changes down at", 0.0, 4.0, 0.2, 1.0,
         "The automatic gearbox changes down a tenth above this share of the highest revs"),
        ("shift_points", 2, "Changes down, braking", 0.0, 4.0, 0.2, 1.0, "The same while the car brakes"),
    )),
    ("Grip and brakes", (
        ("grip_scale", None, "Grip", 0.1, 4.0, 0.5, 1.5, "How fast the car takes a corner before it slides wide"),
        ("side_grip_scale", None, "Sideways grip", 0.1, 4.0, 0.5, 1.5, "How strongly the car is held against sliding sideways"),
        ("surface", 0, "Under power", 0.1, 4.0, 0.5, 1.5, "The tyres' grip when the car speeds up"),
        ("surface", 1, "Under braking", 0.1, 4.0, 0.5, 1.5, "The tyres' grip when the car brakes"),
        ("surface", 2, "While sliding", 0.1, 4.0, 0.5, 1.5, "The tyres' grip in a slide"),
        ("weights", 1, "Brakes", 0.01, 100.0, 0.5, 5.0, "How strongly the brakes slow the wheels"),
        ("weights", 0, "Handbrake", 0.01, 100.0, 0.2, 4.0, "How strongly the handbrake slows the rear wheels"),
    )),
    ("Body", (
        ("ride_height_handling_scale", None, "Ride height", 0.1, 4.0, 0.5, 2.0, "How high the car stands on its springs"),
        ("downforce", None, "Downforce", 0.0, 10.0, 0.0, 1.0, "What presses the car to the road besides its weight, at any speed"),
    )),
    ("Hit box", (
        ("whole_figures", 0, "Ahead (mm)", 0, 100000, 500, 4000, "How far ahead of its middle the car is hit"),
        ("whole_figures", 1, "Behind (mm)", 0, 100000, 500, 4000, "How far behind its middle the car is hit"),
        ("whole_figures", 2, "To each side (mm)", 0, 100000, 300, 2000, "How far to each side of its middle the car is hit"),
    )),
)

_cars = []


def cars():
    """The game's cars, each a dict of its name and its figures."""
    if not _cars:
        _cars.extend(assets.read_toml(os.path.join(os.path.dirname(os.path.abspath(__file__)), "rc2k_cars.toml"))["car"])
    return _cars


def base_of(props):
    """The number of the car's base car."""
    return min(max(int(props.get("rc2k_base", 3)), 0), len(cars()) - 1)


def own(props):
    return pages.read(str(props.get(pages.FIGURES, ""))).get("spec", {})


def figure(props, name):
    """The figure (a number, or a list) the car has."""
    value, base = own(props).get(name), cars()[base_of(props)][name]
    # What is written wrongly by hand is not shown: the game refuses it with the reason.
    right = isinstance(value, list) and len(value) == len(base) if isinstance(base, list) else isinstance(value, (int, float))
    return value if right else base


def value(props, name, place):
    found = figure(props, name)
    return found if place is None else found[place]


def is_own(props, name, place):
    base = cars()[base_of(props)][name]
    return value(props, name, place) != (base if place is None else base[place])


def put(props, name, place, new):
    """Sets a figure, or one of a list's; the base car's when it is the same."""
    base = cars()[base_of(props)][name]
    # Blender's numbers have some seven digits: what is typed as 0.95 comes as 0.949999988.
    new = new if isinstance(new, int) else round(new, 4)
    if place is not None:
        new = [*figure(props, name)[:place], new, *figure(props, name)[place + 1:]]
    props[pages.FIGURES] = pages.with_entry(str(props.get(pages.FIGURES, "")), "spec." + name, None if new == base else new)
    pages.note(props, "spec." + name)


def put_base(props, name, place):
    base = cars()[base_of(props)][name]
    put(props, name, place, base if place is None else base[place])


def property_of(name, place):
    return "rc2k_drive_" + name + ("" if place is None else "_%d" % place)


def register():
    import bpy

    def access(name, place):
        return (lambda collection: value(collection, name, place),
                lambda collection, new: put(collection, name, place, new))
    setattr(bpy.types.Collection, property_of(DRIVE, None), bpy.props.EnumProperty(
        name="Driven wheels", items=[("FRONT", "The front ones", "Two-wheel drive"), ("ALL", "All four", "Four-wheel drive")],
        get=lambda c: int(value(c, DRIVE, None)), set=lambda c, new: put(c, DRIVE, None, int(new)),
        description="The wheels the engine turns"))
    for _, fields in FORM:
        for name, place, label, least, most, low, high, about in fields:
            get, put_it = access(name, place)
            limits = {"min": least, "max": most, "soft_min": low, "soft_max": high}
            if isinstance(least, int):
                kind = bpy.props.IntProperty(name=label, get=get, set=put_it, description=about, **limits)
            else:
                kind = bpy.props.FloatProperty(name=label, get=get, set=put_it, description=about, precision=3, step=1, **limits)
            setattr(bpy.types.Collection, property_of(name, place), kind)


def unregister():
    import bpy
    delattr(bpy.types.Collection, property_of(DRIVE, None))
    for _, fields in FORM:
        for name, place, *_ in fields:
            delattr(bpy.types.Collection, property_of(name, place))


def self_test():
    names = {name for _, fields in FORM for name, *_ in fields} | {DRIVE}
    assert len(cars()) == 34 and all(names <= set(car) for car in cars())
    for _, fields in FORM:
        for name, place, _, least, most, low, high, _ in fields:
            for car in cars():
                found = car[name] if place is None else car[name][place]
                assert least <= low < high <= most, (name, place)
                # One of a list's is written with the others, so it must be one the game takes.
                assert place is None or least <= found <= most, (car["name"], name, found)
                assert isinstance(least, float) or isinstance(found, int), (car["name"], name)
    hand = "[spec]\nsurface = [ # by hand\n  1,\n  1, 1]\n# the engine\nengine_top = 9000\n\n[flags]\ngets_mud = false\n"
    props = {"rc2k_base": 3, pages.FIGURES: hand}
    base = cars()[3]
    assert figure(props, "engine_top") == 9000 and figure(props, "over_top") == base["over_top"] and figure(props, "surface") == [1, 1, 1]
    put(props, "surface", 1, 0.949999988)
    put(props, "engine_top", None, base["engine_top"])
    put(props, "torque_curve", 8, 0.5)
    curve = [*base["torque_curve"][:8], 0.5]
    assert props[pages.FIGURES] == ("[spec]\nsurface = [1, 0.95, 1]\ntorque_curve = %s\n# the engine\n\n[flags]\ngets_mud = false\n"
                                    % curve), props[pages.FIGURES]
    assert is_own(props, "torque_curve", 8) and not is_own(props, "torque_curve", 7)
    # A file that is there gets what changed, whole figures at a time.
    assert pages.merged(props, [], "[spec]\nengine_top = 8000\nover_top = 300\n") == (
        [], "[spec]\nover_top = 300\nsurface = [1, 0.95, 1]\ntorque_curve = %s\n" % curve)
    put_base(props, "torque_curve", 8)
    assert "torque_curve" not in props[pages.FIGURES]
    fresh = {"rc2k_base": 0}
    put(fresh, "gear_count", None, 5)
    assert fresh[pages.FIGURES] == "[spec]\ngear_count = 5\n" and value(fresh, "gear_count", None) == 5
