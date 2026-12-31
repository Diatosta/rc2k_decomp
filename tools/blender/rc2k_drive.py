"""How a car drives, for the car add-on: the figures of its file's `[spec]`, each a field of a form (`rc2k_panel`) that shows
what the car has, its own figure or its base car's.

A figure of its own is in the `[spec]` of the collection's `rc2k_figures`; one that is the base car's again is taken out.
What the form changed goes the way of the pages' fields (`rc2k_pages`), as `spec.<name>`. The base cars' figures are in
`rc2k_cars.toml`, which a test of the game keeps the game's."""

import functools
import os
import re

if __package__:
    from . import rc2k_assets as assets
    from . import rc2k_pages as pages
else:
    import rc2k_assets as assets
    import rc2k_pages as pages

DRIVE = "drive_kind"
# How high the car's weight is, and the most at which a car on slicks stays flat in the tightest corner at full throttle (as
# all the game's rally cars have it): a little above it leans far over, at 1.2 it rolls over.
HEIGHT, STEADY_HEIGHT = "ride_height_handling_scale", 1.0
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
        (HEIGHT, None, "Centre of gravity", 0.1, 4.0, 0.5, 2.0,
         "How high the car's weight is, 1 being a rally car's: the higher, the more it leans and the sooner it rolls over in "
         "a corner. It does not lift the car. Set it above 1 for a tall car, as an off-roader"),
        ("downforce", None, "Downforce", 0.0, 10.0, 0.0, 1.0, "What presses the car to the road besides its weight, at any speed"),
    )),
    ("Hit box", (
        ("whole_figures", 0, "Ahead (mm)", 0, 100000, 500, 4000, "How far ahead of its middle the car is hit"),
        ("whole_figures", 1, "Behind (mm)", 0, 100000, 500, 4000, "How far behind its middle the car is hit"),
        ("whole_figures", 2, "To each side (mm)", 0, 100000, 300, 2000, "How far to each side of its middle the car is hit"),
    )),
)

NAME, BASE, CATEGORY = "rc2k_name", "rc2k_base", "rc2k_category"
REV_DISPLAY = "rc2k_rev_display"
# The revs from one look of the rev display to the next that the game takes.
REV_STEPS = (250, 5000)
USUAL_BASE, MOST_NAME, MOST_CATEGORY = 3, 32, 10
CLASS_MARK = re.compile(r" *\([Aa][5-8]\)$")


@functools.cache
def cars_in(name):
    return assets.read_toml(os.path.join(os.path.dirname(os.path.abspath(__file__)), name))["car"]


def cars():
    """The game's cars, each a dict of its name and its figures."""
    return cars_in("rc2k_cars.toml")


def base_page(props, key):
    """A figure of the base car's pages as words, "" when they do not say it."""
    return str(cars_in("rc2k_car_pages.toml")[base_of(props)][key] or "")


def base_of(props):
    """The number of the car's base car."""
    return min(max(int(props.get(BASE, USUAL_BASE)), 0), len(cars()) - 1)


def class_of(base):
    """A base car's class as the menus write it after a car's name."""
    return "A%d" % (8 - cars_in("rc2k_car_pages.toml")[base]["class"])


def category_of(props):
    """The category the car's file names, "" when it races in its base car's class."""
    return str(props.get(CATEGORY, "")).strip()


def shown_class(props):
    """What the menus write after the car's name."""
    category = category_of(props)
    return category.upper() if re.fullmatch("[Aa][5-8]", category) else category or class_of(base_of(props))


def plain_name(name, category=""):
    """A name without the class or the `category` at its end: the menus write that themselves."""
    name = name.strip()
    mark = " (%s)" % category
    if category and name.lower().endswith(mark.lower()):
        return name[:-len(mark)].rstrip()
    return CLASS_MARK.sub("", name)


def category_problem(category):
    """What the game refuses of a car's category, or None."""
    if len(category) > MOST_CATEGORY:
        return "%d characters, at most %d" % (len(category), MOST_CATEGORY)
    right = all(" " <= c <= "~" and c not in "()" for c in category)
    return None if right else "plain letters, digits and signs only: no accents, no brackets"


def name_problem(name):
    """What the game refuses of a car's name, or None."""
    if len(name) > MOST_NAME:
        return "%d characters, at most %d" % (len(name), MOST_NAME)
    return None if all(" " <= c <= "~" for c in name) else "plain letters, digits and signs only: no accents"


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


def height_note(props):
    """What a high centre of gravity does to the car, in short lines for the form; none for a car as steady as the game's."""
    height = value(props, HEIGHT, None)
    if height <= STEADY_HEIGHT:
        return []
    return ["A centre of gravity of %g: this car leans more" % round(height, 3), "and can roll over in fast corners (1.2 does)"]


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

    def put_name(collection, name):
        name = plain_name(name, category_of(collection))
        if name:
            collection[NAME] = name
        else:  # No name of its own: the exporter gives the file's. The base car then marks the collection as the car's.
            collection[BASE] = base_of(collection)
            collection.pop(NAME, None)

    def put_base_car(collection, number):
        collection[BASE] = number

    def put_category(collection, category):
        if category.strip():
            collection[CATEGORY] = category.strip()
        else:
            collection.pop(CATEGORY, None)

    def put_rev_display(collection, step):
        if step:
            collection[REV_DISPLAY] = max(step, REV_STEPS[0])
        else:
            collection.pop(REV_DISPLAY, None)

    bpy.types.Collection.rc2k_car_rev_display = bpy.props.IntProperty(
        name="Rev display", get=lambda c: int(c.get(REV_DISPLAY, 0)), set=put_rev_display, min=0, max=REV_STEPS[1], step=250,
        description="The revs from one look of the dashboard's rev display to the next: 1000 for a display of thousands. "
                    "0: as the base car's shows them")
    bpy.types.Collection.rc2k_car_name = bpy.props.StringProperty(
        name="Name", get=lambda c: str(c.get(NAME, "")), set=put_name,
        description="The car's name in the menus, up to %d characters. The class is shown after it. "
                    "Left empty, it is the name of the exported file" % MOST_NAME)
    bpy.types.Collection.rc2k_car_base = bpy.props.EnumProperty(
        name="Base car", items=[("%02d" % n, "%02d %s (%s)" % (n, car["name"], class_of(n)), "") for n, car in enumerate(cars())],
        get=base_of, set=put_base_car,
        description="The game's car this one is made from: it gives the class, and whatever this car has none of its own of, "
                    "as its sounds, its pages' pictures and how it drives")
    bpy.types.Collection.rc2k_car_category = bpy.props.StringProperty(
        name="Category", get=category_of, set=put_category,
        description="What the car races in: A8, A7, A6 or A5, or a category of your own (\"N2000\"), up to %d characters. Cars "
                    "with the same one race together, whichever mods they are of. Left empty, it is the base car's class" % MOST_CATEGORY)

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
    del bpy.types.Collection.rc2k_car_name
    del bpy.types.Collection.rc2k_car_base
    del bpy.types.Collection.rc2k_car_category
    del bpy.types.Collection.rc2k_car_rev_display
    delattr(bpy.types.Collection, property_of(DRIVE, None))
    for _, fields in FORM:
        for name, place, *_ in fields:
            delattr(bpy.types.Collection, property_of(name, place))


def self_test():
    names = {name for _, fields in FORM for name, *_ in fields} | {DRIVE}
    assert len(cars_in("rc2k_car_pages.toml")) == 34 and class_of(2) == "A8" and class_of(3) == "A7" and class_of(13) == "A5"
    assert all(set(car) == {"class", *(k[6:] for k, most in pages.MOST.items() if most)} for car in cars_in("rc2k_car_pages.toml"))
    assert plain_name(" Box Racer (a7) ") == "Box Racer" and plain_name("Box (II)") == "Box (II)"
    assert name_problem("n" * MOST_NAME) is None and name_problem("n" * MOST_NAME + "n")
    assert name_problem("Box Racer") is None and name_problem("Caf\u00e9")
    assert plain_name("Box Racer (n2000)", "N2000") == "Box Racer" and plain_name("Box (N2000)", "") == "Box (N2000)"
    assert category_problem("Super 1600") is None and category_problem("Super 16000")
    assert category_problem("N(4)") and category_problem("Caf\u00e9")
    assert [shown_class({"rc2k_base": 3, CATEGORY: c}) for c in ("", "a5", " N2000 ")] == ["A7", "A5", "N2000"]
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
    tall = {"rc2k_base": 3}
    assert height_note(tall) == []
    put(tall, HEIGHT, None, 1.150000006)
    assert len(height_note(tall)) == 2 and "1.15:" in height_note(tall)[0]
    put(tall, HEIGHT, None, 0.8)
    assert height_note(tall) == []
    fresh = {"rc2k_base": 0}
    put(fresh, "gear_count", None, 5)
    assert fresh[pages.FIGURES] == "[spec]\ngear_count = 5\n" and value(fresh, "gear_count", None) == 5
