"""Blender add-on: exports a car as a mod's new car with a model of its own, and imports one (see the wiki page
"Making a car"): File > Export > Rally Championship car, File > Import > Rally Championship car (a mod's
`cars/<id>.toml`) and File > Import > Rally Championship game car (one of the game's cars, 0 to 33, from the game's
files, laid out to export as a mod car). Imported, a car is laid out as the exporter wants it (below), and a car the
exporter wrote imported and exported again is the same files.

Name the file `cars/<id>.toml` inside the mod's folder (the id is lower case letters, digits, `_` and `-`). To give
one of the game's cars, or a car another mod adds, this model instead of adding a car, choose it in the export
dialog's "The car is": the file is then `cars/<NN>.toml` (the game's car's number, 00 to 33) or
`cars/<mod>/<car>.toml`. The add-on writes `cars/<id>.toml`, `models/<id>_body.ro3`, `models/<id>_hull.ro3` (and `models/<id>_dent.ro3` when
the car has a dent shape key), `pictures/<id>_<image>.pcx`, adds the car's models and pictures to `assets.toml`,
and writes a `mod.toml` when the folder has none. Both files are in the Blender extension `tools/blender/build_extension.py` builds (install it with
Preferences > Get Extensions > Install from Disk). Run without Blender (`python3 rc2k_car.py --self-test`) it
checks the file writers and readers.

The car is the selected meshes with the hidden looks of the same car (or, with none selected, the active
collection's meshes). Metres; ground at z = 0, the car's front towards -Y, +X to its left, Z up. A mesh's name begins with its part's role:
  body (also any name that is none of the others), interior, windows, wheel_fl, wheel_fr, wheel_rl, wheel_rr
  (front/rear, left/right: left is +X), front_bumper, bonnet, rear_bumper, spoiler, lamps, mirror_a, mirror_b,
  wiper_right, wiper_left (the wipers seen from outside), inside_wiper_a, inside_wiper_b (seen from inside, where they
  sweep in the rain), outside (seen from outside and from the bonnet, never from the seats),
  steering_wheel (it turns as the car steers), driver (body and head) and driver_arm_left, driver_arm_right (their hands
  stay on the wheel): `rc2k_cabin` measures them; after these four names only a full stop and what you like,
  hull (the collision points: its vertices, 2 to 55, none below 0.14 m; without it the body's bounding box is used).
  the things that change on the car, by the names of their looks (`rc2k_looks`): the race number (number_tens,
  number_units and, for a number below 10, number_below_10), rally_plate, the lit lamps (lit_head_left, ...), the
  windows' cracks (crack_windscreen, ...), the rims (wheel_fl_slow and wheel_fl_fast, ...), rev_display. Each belongs
  to a part of the car, another than its usual one if the mesh's custom property `rc2k_part` names it.
An empty named light_head, light_brake, ... is where that light glows, on the car's right side (the game mirrors it);
with none of them the car has its base car's lights. An empty named exhaust is where the exhaust's smoke and flames
come out. A mesh named rain_windscreen, four corners, is no part of the car: it is where the rain and the snow gather on
the windscreen, and the plane the inside wipers turn in. A car without them has its base car's.
A camera (or an empty) named view_driver, view_interior, view_bonnet or view_bumper is where that view's eye is (the
game's views all look straight ahead, whatever the camera's turn); a view with none is the base car's.
Where the player's car gathers mud is a map of each of its pictures (`rc2k_mud`): those made or painted in the sidebar's
panel (`rc2k_panel`), else made on export by the car's shape; a car whose collection has `rc2k_no_mud` stays clean.
An image whose custom property `rc2k_gravel` is another image has that one in its place on gravel and snow tyres.
The four wheels are needed. A wheel's mesh is centred on its axle; the axles' places are measured from the wheels.
A shape key named `dent` on any mesh makes the dented twin: the car as it is crumpled (same points and faces).
Faces are lit as Blender shades them: Shade Smooth, sharp edges and custom normals make a surface round. A material's
custom properties `rc2k_shine` (0 to 255: how much of the sky its faces reflect; the game's cars have 3 for paint
and 5 for glass, and 5 is what `windows` have when it is not set) and `rc2k_shade` (1 to 255: how dark they are
drawn, 1 the darkest, 0 not darkened; 112 is what the `interior` has when it is not set) are the faces' own.
UV maps and the Image Texture of each face's material give the pictures (at most 8 images; one bigger than 256 x 256 is written at its own size too);
a material whose custom property `rc2k_game_picture` is set (an imported game car's glass) gives its faces that
picture of the game instead, and a face of an imported car with no picture keeps its file's (`rc2k_texture`).
Custom properties of the active collection: `rc2k_name` (the car's name, up to 32 characters, without its class), `rc2k_base` (the
game's car 0 to 33 whose sounds, menu pages and, without its own, lights the car takes; default 3), `rc2k_category` (what it
races in, a class or a category of its own;
without it the base car's class), `rc2k_driver_eye`,
`rc2k_interior_eye`, `rc2k_bonnet_eye` and `rc2k_bumper_eye` (x, y, z in metres, the views' eyes, for a view without
its camera; optional), `rc2k_rev_display` (the revs from one look
of the rev display to the next; optional: as the base car's shows them), `rc2k_icon` with
`rc2k_icon_mask` (the names of 256 x 256 pictures of the mod's `assets.toml`, the car's HUD icon in the top left
82 x 42, and its mask; both or none: without them the car shows its base car's icon), and the car's own sounds
and menu pictures, files of the mod's folder (each optional; what is left out is the base car's): `rc2k_sound_revs`,
`rc2k_sound_throttle`, `rc2k_sound_announcer` (WAV files), `rc2k_picture_service` (the service area's background),
`rc2k_pictures_pages` (the four car pages' pictures, separated by commas), `rc2k_pictures_slides` (the slideshow's
pictures, separated by commas) and `rc2k_picture_results` (the small picture of the results rows): see the wiki page
"Car files". The add-on names them in the car's file. One the mod's folder lacks is copied into it when it lies at the
same place beside the Blender file (`media/engine.wav` in a folder `media` there; an icon as `pictures/<name>.pcx`);
the files themselves are made elsewhere. The car's figures and the lines of its description lie in the
collection too (`rc2k_figures`, `rc2k_description`, `rc2k_texts`), where the importer puts them. The form "Car pages"
changes what the pages say (`rc2k_pages`), and "How it drives" the `[spec]` (`rc2k_drive`). A file that is there keeps its own, but for what the form changed since the last
export.
"""

import contextlib
import filecmp
import json
import math
import os
import re
import shutil
import struct
import sys

if __package__:
    # Installed as part of the Blender extension: the asset pack's module is the package's.
    from . import rc2k_assets as assets  # noqa: E402
    from . import rc2k_cabin as cabin  # noqa: E402
    from . import rc2k_looks as looks  # noqa: E402
    from . import rc2k_media as media_files  # noqa: E402
    from . import rc2k_mud as mud  # noqa: E402
    from . import rc2k_pages as pages  # noqa: E402
    from . import rc2k_drive as drive  # noqa: E402
else:
    HERE = os.path.dirname(os.path.abspath(__file__))
    sys.path.insert(0, HERE)
    try:
        import rc2k_assets as assets  # noqa: E402
        import rc2k_cabin as cabin  # noqa: E402
        import rc2k_looks as looks  # noqa: E402
        import rc2k_media as media_files  # noqa: E402
        import rc2k_mud as mud  # noqa: E402
        import rc2k_pages as pages  # noqa: E402
        import rc2k_drive as drive  # noqa: E402
    except ImportError as why:
        raise ImportError("rc2k_car.py needs rc2k_assets.py, rc2k_cabin.py, rc2k_looks.py, rc2k_media.py, rc2k_mud.py, rc2k_pages.py and rc2k_drive.py beside it") from why

ROLES = [
    "body", "interior", "windows", "wheel_fl", "wheel_fr", "wheel_rl", "wheel_rr", "front_bumper", "bonnet",
    "rear_bumper", "spoiler", "lamps", "mirror_a", "mirror_b", "wiper_right", "wiper_left", "inside_wiper_a",
    "inside_wiper_b", "outside", *cabin.PARTS,
]
# How much a part's faces reflect the sky and how dark they are drawn when their material does not say (else 0): as
# the game's own cars have them.
USUAL_SHINE = {"windows": 5}
USUAL_SHADE = {part: 112 for part in ("interior", *cabin.PARTS)}
MOST_NORMALS = 0x1000  # the most different directions a model's faces and corners look
WHEELS = ["wheel_fl", "wheel_fr", "wheel_rl", "wheel_rr"]
WHEEL_SLACK = 0.25  # m: how far the game lets a wheel's middle be from its place in the car's file
MOST_PICTURES = 8
MOST_HULL = 55  # the game adds seven points (the wheels' contacts, clearance)
HULL_FLOOR = 0.14  # no hull point lower than this (metres)
# The lowest height a model file can hold that is not under the floor, and how far under it a point may be from rounding
# alone (it is lifted then).
HULL_LOWEST = math.ceil(HULL_FLOOR * assets.UNIT) / assets.UNIT
HULL_ROUNDING = 1e-4
# How far under the car's top its hull may end before the export warns (metres): the game's own cars' end up to 0.05 m
# under it, and a scoop or an aerial may stand out.
HULL_UNDER_TOP = 0.2
# An image's custom property: the image in its place while the car is on gravel or snow tyres.
ON_GRAVEL = "rc2k_gravel"
# An empty of this name is where the exhaust ends.
EXHAUST_NAME = "exhaust"
# A mesh of this name is no part of the car: its corners are where the rain falls on the windscreen.
WINDSCREEN_NAME = "rain_windscreen"
LEAST_GLASS = 0.1  # the least half width and height of a windscreen (metres)
FILE_BYTES = 0x40000


def role_of(name):
    """The role a mesh object's name begins with (of the cabin's parts, is: `cabin.part_of`); the longest match wins,
    none: the body."""
    if cabin.part_of(name):
        return cabin.part_of(name)
    low = name.lower()
    best = None
    for role in [r for r in ROLES if r not in cabin.PARTS] + ["hull"]:
        if low.startswith(role) and (best is None or len(role) > len(best)):
            best = role
    return best or "body"


def file_normal(n):
    """A direction in the axes a car file keeps its normals in (to the right, up, ahead), which are not its points'
    (to the back, up, to the right): `n` is in the points'."""
    return (n[2], n[1], -n[0])


def normal_of_file(n):
    """The inverse of `file_normal`: a normal of a car file in its points' axes."""
    return (-n[2], n[1], n[0])


def numbered_normals(faces):
    """The different normals of `faces` and, for each face, the numbers of its own and of its corners'. A model has
    at most MOST_NORMALS: more are rounded until they fit."""
    for digits in (None, 3, 2):
        number, numbers = {}, []
        for face in faces:
            wanted = [face["normal"]] + list(face.get("corner_normals") or [face["normal"]] * len(face["corners"]))
            if digits is not None:
                wanted = [tuple(round(v, digits) for v in n) for n in wanted]
            numbers.append([number.setdefault(struct.pack("<3f", *n), len(number)) for n in wanted])
        if len(number) <= MOST_NORMALS:
            return list(number), numbers
    raise ValueError("the model's smooth faces have too many different directions of light (at most %d)" % MOST_NORMALS)


def model_size(points, faces):
    """How much of its limits a car model takes, before the exporter rounds anything (`car_ro3`'s points and faces): its
    `points`, `directions` of light, `faces` and the `bytes` of its file."""
    corners = [f.get("corner_normals") or () for f in faces]
    directions = len({struct.pack("<3f", *n) for f, own in zip(faces, corners) for n in (f["normal"], *own)})
    taken = (assets.HEADER_BYTES + 12 * len(points) + 12 * min(directions, MOST_NORMALS)
             + sum(16 + 16 * len(f["corners"]) for f in faces))
    return {"points": len(points), "directions": directions, "faces": len(faces), "bytes": taken}


def car_ro3(points, faces):
    """The bytes of a car model file. `points`: (x, y, z) in the file's axes (metres, x towards the back, y up,
    z to the right). `faces`: dicts with `corners` (point number, u, v in pixels), `place` (0 to 7 or a game
    picture number from 1000, None for none), `group` (0 to 30), `normal`, `corner_normals` (one a corner; the face's
    when left out) and, each 0 when left out, `variant` and `look` (which look of which thing on the car the face is),
    `over` (drawn after the faces it lies on), `shine` (how much it reflects the sky) and `shade` (how dark it is
    drawn: 0 not at all, else 1, black, to 255). The normals are in the file's axes for them (`file_normal`)."""
    if len(points) > assets.MOST_PARTS or len(faces) > assets.MOST_PARTS:
        raise ValueError("a model has at most %d points and %d faces" % (assets.MOST_PARTS, assets.MOST_PARTS))
    normals, numbers = numbered_normals(faces)
    out = bytearray(assets.HEADER_BYTES)
    struct.pack_into("<4I", out, 0, 1, len(points), len(faces), len(normals))
    for p in points:
        out += struct.pack("<3i", *[assets.fixed(v) for v in p])
    for face, (n, *corner_numbers) in zip(faces, numbers):
        corners = face["corners"]
        if not 3 <= len(corners) <= assets.MOST_CORNERS:
            raise ValueError("a face has %d corners (3 to %d)" % (len(corners), assets.MOST_CORNERS))
        if not 0 <= face["group"] <= 30:
            raise ValueError("a face of group %d (0 to 30)" % face["group"])
        place = face["place"]
        word = (0 if place is None else place) | face.get("variant", 0) << 16 | face["group"] << 24
        third = (face.get("over", 0) | face.get("shine", 0) << 8 | face.get("shade", 0) << 16
                 | face.get("look", 0) << 24)
        out += struct.pack("<4I", len(corners), word, third, n)
        for (point, u, v), corner_normal in zip(corners, corner_numbers):
            out += struct.pack("<4i", point, assets.fixed(u), assets.fixed(v), corner_normal)
    out += b"".join(normals)
    if len(out) > FILE_BYTES:
        raise ValueError("the model file would be %d bytes (at most %d)" % (len(out), FILE_BYTES))
    return bytes(out)


def face_span(points, faces):
    """The lowest and highest corner of a part as it is exported (`mesh_faces`), in Blender's axes; None for one with
    no face. A point no face uses is not in the game's model, so it does not count."""
    at = [assets.car_file_to_blender(points[c[0]]) for face in faces for c in face["corners"]]
    if not at:
        return None
    return tuple([pick(p[k] for p in at) for k in range(3)] for pick in (min, max))


def joined_spans(one, other):
    """The span of two parts together (`face_span`; either may be None)."""
    if one is None or other is None:
        return one or other
    return ([min(a, b) for a, b in zip(one[0], other[0])], [max(a, b) for a, b in zip(one[1], other[1])])


def check_wheels(centres, places):
    """Refuses a wheel that is not where `places` (`wheel_places`) puts it, as the game would refuse the car: it
    gives the left and the right wheels one distance from the middle, and all four one height."""
    side = {role: abs(centres[role][0]) for role in WHEELS}
    for role in WHEELS:
        front = role in ("wheel_fl", "wheel_fr")
        off = [side[role] - places["track"], abs(centres[role][1]) - places["front" if front else "rear"],
               centres[role][2] - places["height"]]
        if max(abs(v) for v in off) <= WHEEL_SLACK:
            continue
        told = ", ".join("%s %.2f" % (r, side[r]) for r in WHEELS)
        shift = (centres["wheel_fl"][0] + centres["wheel_fr"][0] + centres["wheel_rl"][0] + centres["wheel_rr"][0]) / 4
        if abs(off[0]) > WHEEL_SLACK and abs(abs(off[0]) - abs(shift)) < 0.05:
            raise ValueError("the car is not in the middle: move all of it by %.2f m along X (the wheels' distances from "
                             "X = 0 in m: %s)" % (-shift, told))
        if abs(off[0]) > WHEEL_SLACK:
            raise ValueError("%s is %.2f m from the car's middle (X = 0), the four wheels' mean is %.2f m, and it must lie "
                             "within %.2f m of that (%s): move it, or look for something else in its mesh or named like it"
                             % (role, side[role], places["track"], WHEEL_SLACK, told))
        if abs(off[1]) > WHEEL_SLACK:
            raise ValueError("%s is more than %.2f m ahead of or behind the middle of its pair (Y): put the left and the "
                             "right one level with each other" % (role, WHEEL_SLACK))
        raise ValueError("%s is centred %.2f m above the ground, the four wheels' mean is %.2f m, and it must lie within "
                         "%.2f m of that (Z)" % (role, centres[role][2], places["height"], WHEEL_SLACK))


def wheel_places(centres):
    """The `[model.wheels]` figures from the wheels' centres in Blender's axes, by role; or the reason they do
    not fit a car."""
    for role in WHEELS:
        if role not in centres:
            raise ValueError("the car has no %s mesh" % role)
    left = [centres["wheel_fl"], centres["wheel_rl"]]
    right = [centres["wheel_fr"], centres["wheel_rr"]]
    if any(c[0] <= 0 for c in left) or any(c[0] >= 0 for c in right):
        raise ValueError("the left wheels (wheel_fl, wheel_rl) must be at +X and the right ones at -X (the car's "
                         "front is -Y: its left is on the +X side)")
    front = [centres["wheel_fl"], centres["wheel_fr"]]
    rear = [centres["wheel_rl"], centres["wheel_rr"]]
    if any(c[1] >= 0 for c in front) or any(c[1] <= 0 for c in rear):
        raise ValueError("the front wheels must be at -Y (the car's front) and the rear ones at +Y")
    track = sum(abs(c[0]) for c in left + right) / 4
    places = {
        "track": round(track, 3),
        "front": round(-sum(c[1] for c in front) / 2, 3),
        "rear": round(sum(c[1] for c in rear) / 2, 3),
        "height": round(sum(c[2] for c in left + right) / 4, 3),
    }
    check_wheels(centres, places)
    return places


def box_hull(low, high):
    """A box's eight corners and six faces (Blender's axes) as a hull when the car gives none."""
    xs, ys, zs = (low[0], high[0]), (low[1], high[1]), (max(low[2], HULL_FLOOR), high[2])
    points = [(x, y, z) for x in xs for y in ys for z in zs]
    quads = [(0, 1, 3, 2), (4, 6, 7, 5), (0, 4, 5, 1), (2, 3, 7, 6), (0, 2, 6, 4), (1, 5, 7, 3)]
    return points, quads


def low_hull(points, top):
    """What to tell of a hull (its points in the file's axes) that ends well under the car's `top`, or None."""
    under = top - max(y for _, y, _ in points)
    if under <= HULL_UNDER_TOP:
        return None
    return ("the hull ends %.2f m under the car's top: turned over, the car sinks that far into the ground. "
            "Give the hull points at the roof's corners" % under)


def lifted_hull(points):
    """The hull's points (the file's axes) with those a hair under the floor lifted to it; refused when one is lower."""
    if any(y < HULL_FLOOR - HULL_ROUNDING for _, y, _ in points):
        raise ValueError("a hull point is lower than %.2f m: the game takes the lowest points for the wheels' contacts "
                         "and adds them itself, so keep the hull above that" % HULL_FLOOR)
    return [(x, max(y, HULL_LOWEST), z) for x, y, z in points]


SOUND_KEYS = ("revs", "throttle", "announcer")
PICTURE_KEYS = ("service", "pages", "slides", "results", "mud")
# The pictures that are a list, and the collection's property that names them, separated by commas.
PICTURE_LISTS = {"pages": media_files.PAGE_LIST, "slides": media_files.SLIDE_LIST}
PAGES, MOST_SLIDES = len(media_files.PAGE_NAMES), media_files.MOST_SLIDES
# The views whose eye a car's model may give, as the file names them (`driver_eye`), each a camera `view_driver`.
VIEWS = ("driver", "interior", "bonnet", "bumper")
VIEW_NAME = "view_"
# The tables of a car's file that hold its figures.
FIGURE_TABLES = ("spec", "flags", "sheet")


def eye_key(view):
    """The key of a view's eye in `[model.views]`."""
    return view + "_eye"


def view_of(name):
    """The view a camera's (or an empty's) name says it is the eye of, or None."""
    stem = name.lower().split(".")[0]
    return next((view for view in VIEWS if stem == VIEW_NAME + view), None)


def car_target(path, stands_for="NEW", game_car=0, mod_car=""):
    """Where the car exported as `path` goes: the mod's folder and the stem of the file in `cars/`. `stands_for` is
    what the car is: "NEW" what the path names, "GAME" the model of the game's car `game_car`, "MOD" that of the car
    `mod_car` ("mod/car") of another mod."""
    folder, stem = os.path.dirname(os.path.abspath(path)), os.path.splitext(os.path.basename(path))[0]
    if os.path.basename(folder) == "cars":
        folder = os.path.dirname(folder)
    elif os.path.basename(os.path.dirname(folder)) == "cars":
        stem = os.path.basename(folder) + "/" + stem
        folder = os.path.dirname(os.path.dirname(folder))
    if stands_for == "GAME":
        stem = "%02d" % game_car
    elif stands_for == "MOD":
        stem = mod_car.strip().replace(":", "/")
        if stem.count("/") != 1:
            raise ValueError("write the other mod's car as its mod's id and its own: mod/car (the folder of the mod "
                             "and the name of its file in cars/)")
    if is_new_car(stem):
        check_name(stem)
    elif "/" in stem:
        for name in stem.split("/"):
            check_name(name)
    elif not (len(stem) == 2 and int(stem) < len(GAME_CARS)):
        raise ValueError("cars/%s.toml: a file named by a number changes the game's car of that number, 00 to %d"
                         % (stem, len(GAME_CARS) - 1))
    return folder, stem


def car_name(props, car_id):
    """The name the car's file gets: its own without its class or category at the end, else the file's id."""
    return drive.plain_name(str(props.get(drive.NAME, "")), drive.category_of(props)) or car_id


def is_new_car(stem):
    """Whether the file `cars/<stem>.toml` adds a car (else it changes one of the game's or another mod's)."""
    return "/" not in stem and not stem.isdigit()


def remember_file(collection, path):
    """Notes on the car's collection the file it was exported to or imported from, for the picture of the service area."""
    if hasattr(collection, "rc2k_car_file"):  # `rc2k_service` has it; without the panels nobody asks
        collection.rc2k_car_file = path


def asset_id(stem):
    """What the names of a car's models and pictures begin with, by its file's stem."""
    if is_new_car(stem):
        return stem
    return stem.replace("/", "_") if "/" in stem else "car_" + stem


def figure_tables(text):
    """The `[spec]`, `[flags]` and `[sheet]` of a car's file as they are written, with the notes above each."""
    out, notes, keep = [], [], False
    for line in text.splitlines():
        bare = line.strip()
        if bare.startswith("#") or not bare:
            notes.append(line)
            continue
        if bare.startswith("["):
            keep = bare.split("]")[0].strip("[ ") in FIGURE_TABLES
        if keep:
            out += notes + [line]
        notes = []
    return "\n".join(out).strip("\n") + "\n" if out else ""


def car_toml(name, base, body, dented, hull, pictures, wheels, eyes, icon=None, icon_mask=None, media=None,
             lights=None, description=(), figures="", exhaust=None, windscreen=None, rev_display=None, category="",
             seats=None, on_gravel=None):
    """The car's file; `name` None for a change to a car that is there, which keeps its name; `eyes` the views' keys
    to their places, `media` maps the names `revs`, `throttle`, `announcer`, `service`, `pages` (a list of 4), `slides` (a list),
    `results` and `mud` to the mod's files, `lights` the lights' names to their places, `exhaust` is the exhaust's place and
    `windscreen` the corners `top` and `bottom`, `rev_display` the revs from a look of the rev display to the next; `description` the lines of the car's
    description, `seats` the steering wheel and the arms (`cabin.measure`; None for a car without these parts), `on_gravel` the pictures
    that have another in their place on gravel and snow tyres, with that one, `category` what it races in ("" its base car's class), `figures` the text of its `[spec]`, `[flags]` and `[sheet]`."""
    media = media or {}
    head = ""
    if name is not None:
        head += 'name = "%s"\nmodel = %d\n' % (name.replace('"', "'"), base)
        if category:
            head += "category = %s\n" % pages.toml_value(category)
        if description:
            head += "description = [%s]\n" % ", ".join(pages.toml_value(line) for line in description)
    if icon and icon_mask:
        head += 'icon = "%s"\nicon_mask = "%s"\n' % (icon, icon_mask)
    text = "[car]\n" + head if head else ""
    sounds = [(k, media[k]) for k in SOUND_KEYS if media.get(k)]
    if sounds:
        text += "\n[sounds]\n" + "".join('%s = "%s"\n' % kv for kv in sounds)
    shown = [(k, media[k]) for k in PICTURE_KEYS if media.get(k)]
    if shown:
        text += "\n[pictures]\n"
        for key, value in shown:
            if key in PICTURE_LISTS:
                text += "%s = [%s]\n" % (key, ", ".join('"%s"' % v for v in value))
            else:
                text += '%s = "%s"\n' % (key, value)
    text += '\n[model]\nbody = "%s"\n' % body
    if dented:
        text += 'dented = "%s"\n' % dented
    text += 'hull = "%s"\npictures = [%s]\n' % (hull, ", ".join('"%s"' % p for p in pictures))
    if exhaust:
        text += "exhaust = %s\n" % numbers_text(exhaust)
    if rev_display:
        text += "rev_display = %d\n" % rev_display
    text += "\n[model.wheels]\n"
    for key in ("track", "front", "rear", "height"):
        text += "%s = %s\n" % (key, wheels[key])
    if on_gravel:
        text += "\n[model.gravel_pictures]\n" + "".join('%s = "%s"\n' % pair for pair in on_gravel.items())
    if any(eyes.values()):
        text += "\n[model.views]\n"
        for key in map(eye_key, VIEWS):
            if eyes.get(key):
                text += "%s = %s\n" % (key, numbers_text(eyes[key]))
    if windscreen:
        text += "\n[model.windscreen]\n" + "".join("%s = %s\n" % (k, numbers_text(windscreen[k])) for k in ("top", "bottom"))
    if seats is not None:
        text += cabin.file_text(seats)
    text += looks.lights_text(lights)
    return (text + ("\n" + figures if figures else "")).lstrip("\n")


def picture_list(key, names):
    """The files of the list property of `key` (`PICTURE_LISTS`), `names` separated by commas; None for none."""
    files = [name.strip() for name in str(names or "").split(",") if name.strip()]
    if key == "pages" and files and len(files) != PAGES:
        raise ValueError("%s names %d pictures, the car choice has %d pages" % (PICTURE_LISTS[key], len(files), PAGES))
    if key == "slides" and len(files) > MOST_SLIDES:
        raise ValueError("%s names %d pictures, a slideshow has at most %d" % (PICTURE_LISTS[key], len(files), MOST_SLIDES))
    return files or None


def bring_beside(folder, beside, media, icons, picked=()):
    """Copies into the mod's folder what the car names (`media` and `icons`, as in `split_missing`) that is at the same
    place in the folder `beside`, the Blender file's; the files copied. Of what the mod has already, only a file that was
    `picked` in the form or is newer beside the Blender file is written over.
    A list, and the icon with its mask, is copied only when nothing of it would still be missing."""
    groups = [value if isinstance(value, list) else [value] for value in media.values() if value]
    pictures = assets.ModFolder(folder)
    groups.append(["pictures/%s.pcx" % name for name in icons
                   if name and "/" not in name
                   and (not pictures.picture_file(name) or os.path.exists(os.path.join(folder, "pictures", name + ".pcx")))])
    copied = []
    for group in groups:
        lacking = [file for file in group if not os.path.exists(os.path.join(folder, file))]
        # Only a place inside the folder: no drive, no root, no way up.
        inside = all(re.fullmatch(r"[\w.-]+(/[\w.-]+)*", file) and ".." not in file.split("/") for file in group)
        if not inside or not all(os.path.isfile(os.path.join(beside, file)) for file in lacking):
            continue
        lacking += [file for file in group if file not in lacking and is_newer(folder, beside, file, picked)]
        for file in lacking:
            os.makedirs(os.path.dirname(os.path.join(folder, file)) or folder, exist_ok=True)
            shutil.copyfile(os.path.join(beside, file), os.path.join(folder, file))
        copied += lacking
    return copied


def is_newer(folder, beside, file, picked):
    """Whether a file the mod has is another beside the Blender file, picked in the form or changed later."""
    old, new = os.path.join(folder, file), os.path.join(beside, file)
    return (os.path.isfile(new) and not os.path.samefile(old, new) and not filecmp.cmp(old, new, shallow=False)
            and (file in picked or os.path.getmtime(new) > os.path.getmtime(old)))


def split_missing(folder, media, icons):
    """What of the car's sounds and menu pictures (`media`, a file or a list of files by key) and of its icon and the
    icon's mask (`icons`, names of pictures) is there in the mod's folder: (media, icons, the missing files). A list
    with a file missing goes whole, and so do the icon and its mask; a picture of another mod is not looked for."""
    kept, missing = {}, []
    for key, value in media.items():
        gone = [file for file in (value if isinstance(value, list) else [value])
                if file and not os.path.exists(os.path.join(folder, file))]
        missing += gone
        kept[key] = None if gone else value
    pictures = assets.ModFolder(folder)
    gone = ["pictures/%s.pcx" % name for name in icons if name and "/" not in name and not pictures.picture_file(name)]
    return kept, [None] * len(icons) if gone else list(icons), missing + gone


def other_cars(folder, stem):
    """The text of all the mod's files of cars but `cars/<stem>.toml`."""
    mine, texts = os.path.join(folder, "cars", *(stem + ".toml").split("/")), []
    for inside, _, files in os.walk(os.path.join(folder, "cars")):
        for path in (os.path.join(inside, file) for file in sorted(files) if file.endswith(".toml")):
            if path != mine:
                with open(path, encoding="utf-8") as f:
                    texts.append(f.read())
    return "\n".join(texts)


def assets_text(old, car_id, models, pictures, extra_pictures=(), others="", there=()):
    """`assets.toml` with the blocks of this car's assets (names beginning `<car_id>_`) replaced by the new ones, in
    the place of the first of them (at the end when there was none), the other blocks kept as they were. Another car's
    id may begin the same (`first`, `first_gt`): what the other cars' files (`others`) name is theirs.
    What the car no longer has stays listed while its file is `there` (the names of the files in the mod's folders):
    the game refuses a mod with a file that is not listed."""
    ours = "".join('\n[[model]]\nname = "%s"\n' % name for name in models)
    ours += "".join('\n[[picture]]\nname = "%s"\n' % name for name in pictures)
    parts, placed = [], False
    for block in [b for b in ("\n" + old).split("\n[[") if b.strip()]:
        name = ""
        for line in block.splitlines():
            if line.strip().startswith("name"):
                name = line.split("=", 1)[1].strip().strip('"')
                break
        is_ours = name in models or name in pictures or (
            name.startswith(car_id + "_") and '"%s"' % name not in others and name not in there)
        if not is_ours:
            parts.append("\n[[" + block.rstrip() + "\n")
        elif not placed:
            parts.append(ours)
            placed = True
    if not placed:
        parts.append(ours)
    text = "".join(parts)
    # Pictures the car's file names that other tools make (the icon): listed when the list lacks them.
    for name in extra_pictures:
        if '\nname = "%s"\n' % name not in "\n" + text + "\n":
            text += '\n[[picture]]\nname = "%s"\n' % name
    return text.lstrip("\n")


def asset_files(folder):
    """The names, without extension, of the files in the mod's folders of models and pictures."""
    return {os.path.splitext(file)[0] for sub in ("models", "pictures") for file in os.listdir(os.path.join(folder, sub))}


def check_name(text):
    if not text or len(text) > 32 or text.isdigit() or any(c not in "abcdefghijklmnopqrstuvwxyz0123456789_-" for c in text):
        raise ValueError("the car's id (the file's name) is lower case letters, digits, _ and - (at most 32, not only digits)")


def group_of(word):
    """A car face's group (its part) from its texture word; the game reads five bits of it, and some of its own
    cars' faces have others set."""
    return word >> 24 & 0x1F


def place_of(word):
    """A car face's picture: its place, 0 to 7, in the car's list, or a picture of the game from 1000."""
    return word & 0xFFFF


def look_of(face):
    """What a read face is a look of: (variant, look), (0, 0) for a face always drawn."""
    variant = face["word"] >> 16 & 0xFF
    return (variant, face["extra"]) if variant else (0, 0)


def role_name(group):
    """The mesh name of a part by its group: the role, or `group_<n>` for a group the roles do not name (the
    exporter puts such a mesh in the body)."""
    return ROLES[group] if group < len(ROLES) else "group_%d" % group


def scoop_faces(model, roles, windscreen):
    """The faces of a game car's wipers that are no wiper: eight of the cars have their roof's scoop in the left
    wiper's group. A wiper lies low on the windscreen, so a piece (faces that share points) that reaches behind its
    top edge is something else."""
    wipers = [n for n, f in enumerate(model["faces"])
              if roles.get(group_of(f["word"])) in ("wiper_right", "wiper_left") and look_of(f)[0] == 0]
    piece = {}

    def root(point):
        while piece.setdefault(point, point) != point:
            point = piece[point]
        return point

    for n in wipers:
        first, *others = (c[0] for c in model["faces"][n]["corners"])
        for other in others:
            piece[root(other)] = root(first)
    # A car file's x is towards the back.
    edge = -windscreen["top"][2] if windscreen else math.inf
    behind = {root(p) for p in piece if model["points"][p][0] > edge}
    return {n for n in wipers if root(model["faces"][n]["corners"][0][0]) in behind}


def usual_levels(group, variant):
    """The shine and the shade of a part's faces whose material does not say; the things that change on the car
    (`variant` not 0) have none."""
    role = None if variant else role_name(group)
    return USUAL_SHINE.get(role, 0), USUAL_SHADE.get(role, 0)


def part_name(part):
    """The mesh name of a split part (group, variant, look): its look's, or its role's."""
    group, variant, look = part
    return looks.BY_VARIANT[variant].looks[look] if variant else role_name(group)


def car_parts(model):
    """A car model split into its parts: ((group, variant, look), point numbers, face numbers) in that order, the
    order the exporter writes them in. A point goes with the part of the first face that uses it, and a point no face
    uses with the part of the nearest point before it that one does (the exporter writes each part's points one after another)."""
    point_part = [None] * len(model["points"])
    faces_of = {}
    for n, face in enumerate(model["faces"]):
        part = (group_of(face["word"]),) + look_of(face)
        faces_of.setdefault(part, []).append(n)
        for point, _, _ in face["corners"]:
            if point_part[point] is None:
                point_part[point] = part
    last = min(faces_of) if faces_of else (0, 0, 0)
    points_of = {}
    for i, part in enumerate(point_part):
        last = part or last
        points_of.setdefault(last, []).append(i)
    return [(part, points_of.get(part, []), faces_of.get(part, [])) for part in sorted(set(points_of) | set(faces_of))]


def car_properties(car, stem=None, text=""):
    """The collection's custom properties of the file `cars/<stem>.toml` read (a dict of its tables; `text` the file
    itself): what the exporter takes."""
    head, sounds, shown = car.get("car", {}), car.get("sounds", {}), car.get("pictures", {})
    base = int(stem) if stem and stem.isdigit() else int(head.get("model", 3))
    props = {"rc2k_name": head.get("name") or stem or "", "rc2k_base": base}
    if head.get("category"):
        props[drive.CATEGORY] = head["category"]
    if "rev_display" in car.get("model", {}):
        props["rc2k_rev_display"] = car["model"]["rev_display"]
    if head.get("description"):
        props["rc2k_description"] = "\n".join(head["description"])
    if figure_tables(text):
        props["rc2k_figures"] = figure_tables(text)
    for key in ("icon", "icon_mask"):
        if key in head:
            props["rc2k_" + key] = head[key]
    for key in SOUND_KEYS:
        if key in sounds:
            props["rc2k_sound_" + key] = sounds[key]
    for key in ("service", "results"):
        if key in shown:
            props["rc2k_picture_" + key] = shown[key]
    for key, prop in PICTURE_LISTS.items():
        if key in shown:
            props[prop] = ",".join(shown[key])
    return props


def car_eyes(car):
    """The views' eyes a car file read gives: {view: (x to the right, y up, z ahead)}, metres."""
    given = car.get("model", {}).get("views", {})
    return {view: tuple(float(v) for v in given[eye_key(view)]) for view in VIEWS if eye_key(view) in given}


# The game's cars 0 to 33, as the game's tables give them: the first of the car's eight pictures, the object kinds
# of its body, its dented twin and its hull (the wheels' places are measured from the body's wheels, as a mod car's
# are), the groups of its parts in the order of GAME_ROLES (-1: none), the masks
# of the groups drawn far and from inside, and the driver's and the interior view's eyes (16.16 metres: x
# sideways, y up, z forward).
GAME_CARS = [
    (1000, 401, 402, 501, (9, 7, 8, 31, 6, 1, 16, 17, 29, 30, 10, 15, 14, 13, 11, 12), (0x8000FFE6, 0xE3F8C01C), (-24064, 70656, -13056), (0, 71168, -32256)),  # car 0
    (1008, 403, 404, 503, (16, 14, 15, 13, 9, 3, 26, 23, 30, 29, 11, 6, 5, 12, 4, 10), (0xE481FF7F, 0xFFFFFFFF), (-23040, 75008, -6144), (0, 76032, -19968)),  # car 1
    (1016, 405, 406, 505, (23, 21, 22, 20, 11, 25, 6, 7, 30, 29, 18, 5, 4, 1, 17, 19), (0x62FE0DFF, 0xFE05B334), (-22784, 70144, -16640), (0, 69632, -34304)),  # car 2
    (1024, 407, 408, 507, (15, 13, 14, 12, 10, 24, 21, 22, 29, 30, 11, 5, 4, 3, 6, 8), (0xE160FF7F, 0x6F860AB6), (-22272, 68096, -6144), (0, 66304, -26112)),  # car 3
    (1032, 409, 410, 509, (15, 13, 14, 12, 16, 24, 17, 18, 29, 30, 5, 2, 3, 7, 4, 8), (0x6707F1FF, 0xF9380A6E), (-23808, 71680, -4608), (0, 69120, -32512)),  # car 4
    (1040, 411, 412, 511, (14, 12, 13, 11, 2, 26, 22, 23, 29, 30, 1, 7, 6, 5, 4, 15), (0xE4C0FEFF, 0x772807C2), (-23040, 75264, -9216), (0, 75008, -26880)),  # car 5
    (1232, 451, 452, 551, (13, 11, 12, 10, 22, 24, 21, 20, 29, 30, 6, 4, 1, 3, 7, 5), (0xE1F03EFF, 0x6E8A4352), (-22016, 73472, -12544), (0, 74240, -28416)),  # car 6
    (1056, 415, 416, 515, (14, 12, 13, 11, 15, 24, 22, 23, 29, 30, 7, 5, 4, 1, 6, 9), (0x67C0FBF7, 0xF92501BC), (-24832, 72192, -18432), (0, 75776, -34560)),  # car 7
    (1064, 417, 418, 517, (17, 15, 16, 14, 12, 26, 2, 1, 29, 30, 13, 22, 21, 18, 20, 19), (0xE47FFD07, 0x67E02E10), (-25856, 71936, -14592), (0, 70656, -34304)),  # car 8
    (1072, 419, 420, 519, (13, 12, 14, 11, 4, 24, 16, 15, 29, 30, 6, 8, 9, 5, 10, 18), (0xE105FF7F, 0x7F7803CA), (-24576, 66304, -13568), (0, 68864, -35328)),  # car 9
    (1080, 421, 422, 521, (15, 13, 14, 12, 4, 23, 21, 22, 29, 30, 5, 10, 9, 3, 8, 11), (0xF0E0FFFB, 0x639F0FA6), (24832, 75520, -10496), (0, 74240, -31744)),  # car 10
    (1088, 423, 424, 523, (13, 11, 12, 10, 22, 24, 21, 20, 29, 30, 6, 4, 1, 3, 7, 5), (0xE1F03EFF, 0x6E8A4352), (-22016, 73472, -12544), (0, 74240, -28416)),  # car 11
    (1096, 425, 426, 525, (17, 15, 16, 14, 7, 24, 9, 10, 29, 30, 5, 13, 13, 2, 3, 18), (0xE187E7BF, 0x7F482970), (22272, 75264, -8448), (0, 74496, -26624)),  # car 12
    (1104, 427, 428, 527, (16, 14, 15, 13, 9, 26, 12, 11, 29, 30, 3, 6, 5, 2, 4, 22), (0x4741FAFF, 0x7C8601EA), (-20736, 68864, 2560), (0, 72704, -11264)),  # car 13
    (1112, 429, 430, 529, (13, 11, 12, 10, 9, 28, 15, 16, 29, 30, 14, 7, 8, 2, 4, 23), (0xFFFFFFFF, 0xFFFFFFFF), (-23040, 72448, -6656), (0, 74752, -22016)),  # car 14
    (1120, 431, 432, 531, (15, 13, 14, 12, 11, 4, 17, 18, 29, 30, 16, 3, 3, 5, 6, 10), (0xF007FFF9, 0x6F31031E), (-22016, 72192, -11520), (0, 72960, -29440)),  # car 15
    (1128, 433, 434, 533, (16, 14, 15, 13, 4, 24, 23, 22, 29, 30, 8, 6, 7, 2, 5, 12), (0xE1C1F3FF, 0x7F0A0FC2), (-23040, 74496, -6912), (0, 75520, -26368)),  # car 16
    (1136, 435, 436, 535, (23, 25, 22, 24, 6, 5, 8, 7, 29, 30, 21, 3, 4, 13, 12, 9), (0x6BE03FFB, 0x783E483C), (-22784, 70144, -16640), (0, 70912, -26112)),  # car 17
    (1144, 437, 438, 537, (22, 20, 16, 21, 23, 1, 19, 18, 29, 30, 25, 7, 6, 8, 3, 24), (0xE3FD03FB, 0x7E00E6F4), (-22784, 79360, -6656), (0, 79104, -25856)),  # car 18
    (1152, 439, 440, 539, (20, 22, 19, 21, 9, 3, 24, 23, 29, 30, 6, 18, 18, 5, 1, 4), (0xF1FC03FF, 0x6604CDC8), (-23296, 76544, -9728), (0, 76544, -26624)),  # car 19
    (1160, 441, 442, 541, (28, 26, 27, 25, 9, 1, 13, 14, 29, 30, 24, 12, 10, 2, 5, 6), (0xFF00377F, 0x61F31D92), (-22016, 72192, -11520), (0, 72960, -29440)),  # car 20
    (1168, 443, 444, 543, (11, 9, 10, 8, 14, 2, 19, 20, 30, 16, 5, 17, 1, 3, 4, 29), (0xE01B7F7F, 0x564390E6), (-22016, 72192, -11520), (0, 72960, -29440)),  # car 21
    (1176, 445, 446, 545, (14, 12, 13, 11, 15, 24, 22, 23, 29, 30, 7, 5, 4, 1, 6, 9), (0x67C0FBF7, 0xF92501BC), (24832, 72192, -18432), (0, 75776, -34560)),  # car 22
    (1184, 447, 448, 547, (12, 10, 11, 9, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1), (0xFFFFFFFF, 0xFFFFFFFF), (-23040, 72448, -14848), (0, 74752, -34304)),  # car 23
    (1048, 413, 414, 513, (12, 13, 11, 14, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1), (0xFFFFFFFF, 0xFFFFFFFF), (-23040, 72448, -14848), (0, 74752, -34304)),  # car 24
    (1192, 449, 450, 549, (8, 6, 7, 5, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1), (0xFFFFFFFF, 0xFFFFFFFF), (-23040, 72448, -14848), (0, 74752, -34304)),  # car 25
    (1227, 453, 454, 553, (4, 2, 3, 1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1), (0xFFFFFFFF, 0xFFFFFFFF), (-23040, 72448, -14848), (0, 74752, -34304)),  # car 26
    (1226, 455, 456, 555, (4, 2, 3, 1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1), (0xFFFFFFFF, 0xFFFFFFFF), (-23040, 72448, -14848), (0, 74752, -34304)),  # car 27
    (1225, 457, 458, 557, (6, 4, 5, 3, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1), (0xFFFFFFFF, 0xFFFFFFFF), (-23040, 72448, -14848), (0, 74752, -34304)),  # car 28
    (1225, 459, 460, 559, (6, 4, 5, 3, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1), (0xFFFFFFFF, 0xFFFFFFFF), (-23040, 72448, -14848), (0, 74752, -34304)),  # car 29
    (1219, 463, 464, 563, (5, 7, 4, 6, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1), (0xFFFFFFFF, 0xFFFFFFFF), (-23040, 72448, -14848), (0, 74752, -34304)),  # car 30
    (1219, 463, 464, 563, (5, 7, 4, 6, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1), (0xFFFFFFFF, 0xFFFFFFFF), (-23040, 72448, -14848), (0, 74752, -34304)),  # car 31
    (1228, 465, 465, 565, (5, 7, 4, 6, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1), (0xFFFFFFFF, 0xFFFFFFFF), (-23040, 72448, -14848), (0, 74752, -34304)),  # car 32
    (1264, 570, 570, 571, (9, 7, 8, 31, 6, 1, 16, 17, 29, 30, 10, 15, 14, 13, 11, 12), (0x8000FFE6, 0xE3F8C01C), (-24064, 70656, -13056), (0, 71168, -32256)),  # car 33
]
# The parts the game's car records name a group for, in the records' order.
GAME_ROLES = ["wheel_fl", "wheel_fr", "wheel_rl", "wheel_rr", "windows", "lamps", "wiper_right",
              "wiper_left", "inside_wiper_a", "inside_wiper_b", "bonnet", "mirror_a", "mirror_b", "front_bumper",
              "rear_bumper", "spoiler"]
GAME_PICTURES = 8


# The game's text numbers of its cars' names (car 30 has none), as its car choice lists them. A text's number is
# its place among the `tok...` lines of the language file (`files/locale/*.TXT`); the update disc's Clio is not in
# the launch's files.
GAME_CAR_NAME_TEXTS = (
    0x22d, 0x233, 0x22f, 0x225, 0x232, 0x229, 0x23d, 0x226, 0x234, 0x227, 0x22c, 0x222, 0x224, 0x228, 0x22a, 0x223,
    0x231, 0x22e, 0x230, 0x22b, 0x235, 0x236, 0x237, 0x23a, 0x23b, 0x23c, 0x23e, 0x23f, 0x240, 0x241, None, 0x243,
    0x244, 0x1038,
)
CLIO_NAME = "Renault Clio"


def game_car_names(locale_folder):
    """The names of the game's cars 0 to 33 as the game's car choice shows them (with the class, "Seat Cordoba WRC
    (A8)"), read from a language file of `locale_folder` (the English one if there, else the first); a car whose
    name is not there is called "Car <number>"."""
    names = ["Car %d" % n for n in range(len(GAME_CAR_NAME_TEXTS))]
    names[33] = CLIO_NAME
    texts = sorted(f for f in os.listdir(locale_folder) if f.upper().endswith(".TXT")) if os.path.isdir(locale_folder) else []
    if not texts:
        return names
    texts.sort(key=lambda f: f.upper() != "ENGLISH.TXT")
    wanted = {text: number for number, text in enumerate(GAME_CAR_NAME_TEXTS) if text is not None}
    with open(os.path.join(locale_folder, texts[0]), encoding="cp1252", errors="replace") as f:
        place = 0
        for line in f:
            if line.startswith("tok"):
                if place in wanted:
                    shown = [field.strip() for field in line.rstrip("\r\n").split("\t")[1:] if field.strip()]
                    if shown:
                        names[wanted[place]] = shown[0]
                place += 1
    return names


# The groups of a game car's front bumper besides the one its record names: they come off with it.
MORE_BUMPER_GROUPS = {4: (25, 26), 7: (25, 26), 13: (24, 25)}


def game_car_roles(row):
    """A game car's groups by role: each group its record names, then the groups drawn from inside but not far
    (the interior) and those not drawn from inside (the outside); the other groups are the body."""
    groups, (far, inside) = row[4], row[5]
    roles = {group: "front_bumper" for group in MORE_BUMPER_GROUPS.get(GAME_CARS.index(row), ())}
    for role, group in zip(GAME_ROLES, groups):
        if 0 <= group < 32:
            roles.setdefault(group, role)
    for group in range(32):
        if group in roles:
            continue
        if not inside >> group & 1:
            roles[group] = "outside"
        elif not far >> group & 1:
            roles[group] = "interior"
    return roles


def game_car_model(model, roles, first_picture, outside=()):
    """A game car's body (or dented twin) as a mod car's: each face's group made its role's, a face of a look the
    game never shows left out, and the points no face uses too (the same for the body and its twin, whose faces are
    looks of the same things). The faces numbered in `outside` are of that part, whatever their group."""
    kept = [n for n, f in enumerate(model["faces"])
            if len(f["corners"]) >= 3 and (look_of(f)[0] == 0 or looks.is_look(*look_of(f)))]
    faces = [model["faces"][n] for n in kept]
    used = sorted({c[0] for f in faces for c in f["corners"]})
    number = {old: new for new, old in enumerate(used)}
    out = []
    for n, f in zip(kept, faces):
        group = ROLES.index("outside" if n in outside else roles.get(group_of(f["word"]), "body"))
        picture = place_of(f["word"])
        place = picture - first_picture if first_picture <= picture < first_picture + GAME_PICTURES else picture
        out.append(dict(f, corners=[(number[p], u, v) for p, u, v in f["corners"]],
                        word=place | look_of(f)[0] << 16 | group << 24))
    return {"points": [model["points"][i] for i in used], "faces": out}


def game_car_properties(number):
    """The collection's custom properties of a game car: its base car is itself."""
    return {"rc2k_name": "Car %d" % number, "rc2k_base": number}


# The bonnet view's eye of the game's cars 0 to 33: ahead of the middle (16.16 metres) and above the ground less
# VIEW_DROP (metres).
GAME_BONNET_EYES = (
    (23296, 0.71), (23296, 0.71), (9216, 0.71), (10496, 0.71), (27136, 0.71), (13056, 0.71), (12288, 0.71),
    (30208, 0.71), (7936, 0.71), (18688, 0.71), (33024, 0.71), (12288, 0.71), (31232, 0.71), (11776, 0.71),
    (22528, 0.71), (14592, 0.71), (29440, 0.71), (5632, 0.71), (24320, 0.71), (27136, 0.71), (17664, 0.71),
    (11520, 0.71), (30208, 0.71), (30720, 0.43), (30720, 0.71), (30720, 0.71), (30720, 1.23), (30720, 1.16),
    (30720, 1.16), (30720, 0.6), (30720, 0.54), (30720, 0.54), (30720, 1.85), (23296, 0.71),
)
# The bumper view's eye, the same for every car of the game: above the ground less VIEW_DROP, and ahead.
GAME_BUMPER_EYE = (0.05, 1.75)
VIEW_DROP = 0.7


def game_car_eyes(number, row):
    """The views' eyes of a game car, as `car_eyes` gives a mod car's."""
    ahead, height = GAME_BONNET_EYES[number]
    eyes = {"driver": tuple(v / assets.UNIT for v in row[6]), "interior": tuple(v / assets.UNIT for v in row[7]),
            "bonnet": (0.0, height + VIEW_DROP, ahead / assets.UNIT),
            "bumper": (0.0, GAME_BUMPER_EYE[0] + VIEW_DROP, GAME_BUMPER_EYE[1])}
    return {view: tuple(round(v, 3) for v in eye) for view, eye in eyes.items()}


# Where the game's cars' exhausts end: to the right, above the ground, ahead (millimetres).
GAME_EXHAUSTS = (
    (-572, 266, -2070), (-453, 271, -2055), (-464, 230, -2168), (472, 266, -2232), (428, 276, -2204),
    (-486, 182, -2012), (476, 296, -2133), (-547, 236, -2384), (-412, 174, -2184), (396, 252, -2200),
    (-459, 260, -2445), (-514, 240, -2020), (476, 233, -2128), (392, 244, -1874), (-539, 204, -2038),
    (-539, 264, -2243), (-502, 319, -2343), (-414, 220, -2135), (-548, 340, -1947), (-454, 220, -2030),
    (-265, 299, -2239), (406, 224, -2024), (-542, 236, -2365), (-400, 350, -1850), (480, 280, -2060),
    (-520, 260, -2120), (0, 180, -1120), (0, 1120, -1120), (-300, 1600, -950), (-300, 1000, -800),
    (0, 250, -2500), (0, 2800, -1450), (0, 2800, -1450), (-174, 307, -1929),
)
# The game's cars' windscreens: the top and the bottom right corner, each half its width, its height and its place
# ahead (millimetres).
GAME_WINDSCREENS = (
    ((518, 1273, 228), (656, 883, 809)), ((536, 1258, 207), (655, 896, 867)),
    ((473, 1258, 80), (680, 844, 717)), ((469, 1183, 172), (610, 809, 722)),
    ((526, 1254, 165), (716, 883, 748)), ((505, 1328, 196), (690, 906, 776)),
    ((505, 1328, 196), (690, 906, 776)), ((503, 1343, 148), (679, 905, 739)),
    ((506, 1274, 148), (697, 903, 669)), ((517, 1226, 165), (723, 876, 730)),
    ((523, 1346, 187), (751, 917, 749)), ((505, 1328, 196), (690, 906, 776)),
    ((579, 1328, 212), (734, 907, 834)), ((503, 1248, 417), (602, 863, 817)),
    ((492, 1267, 191), (700, 902, 792)), ((516, 1291, 172), (663, 893, 758)),
    ((508, 1343, 256), (656, 902, 837)), ((473, 1246, 80), (680, 844, 717)),
    ((533, 1403, 260), (709, 966, 699)), ((534, 1339, 142), (749, 915, 741)),
    ((516, 1291, 172), (663, 893, 758)), ((462, 1199, 196), (671, 859, 798)),
    ((503, 1343, 148), (679, 905, 739)), ((496, 1309, 112), (679, 893, 717)),
    ((496, 1309, 112), (679, 893, 717)), ((496, 1309, 112), (679, 893, 717)),
    ((496, 1309, 112), (679, 893, 717)), ((496, 1309, 112), (679, 893, 717)),
    ((496, 1309, 112), (679, 893, 717)), ((496, 1309, 112), (679, 893, 717)),
    ((496, 1309, 112), (679, 893, 717)), ((496, 1309, 112), (679, 893, 717)),
    ((496, 1309, 112), (679, 893, 717)), ((540, 1332, 180), (658, 945, 757)),
)


def game_car_exhaust(number):
    """Where a game car's exhaust ends, as a mod car's file has it."""
    return tuple(v / 1000 for v in GAME_EXHAUSTS[number])


def game_car_windscreen(number):
    """A game car's windscreen as a mod car's file has it; None for a car with none."""
    top, bottom = (tuple(v / 1000 for v in corner) for corner in GAME_WINDSCREENS[number])
    return {"top": top, "bottom": bottom} if is_windscreen(top, bottom) else None


def is_windscreen(top, bottom):
    """Whether the game takes the corners: glass with a width and a height, upright or leaning back."""
    return min(top[0], bottom[0]) >= LEAST_GLASS and top[1] - bottom[1] >= LEAST_GLASS and top[2] <= bottom[2]


def windscreen_corners(points):
    """The windscreen's corners from the points of its mesh (to the right, up, ahead): the two highest are its top,
    the two lowest its bottom."""
    if len(points) < 4:
        raise ValueError("%s has %d points (it needs its four corners)" % (WINDSCREEN_NAME, len(points)))
    by_height = sorted(points, key=lambda p: p[1])
    bottom, top = ((max(abs(p[0]) for p in pair),) + tuple(sum(p[k] for p in pair) / 2 for k in (1, 2))
                   for pair in (by_height[:2], by_height[-2:]))
    if not is_windscreen(top, bottom):
        raise ValueError("%s is no windscreen: it needs a top at least %g m above its bottom and no further ahead"
                         % (WINDSCREEN_NAME, LEAST_GLASS))
    return {"top": top, "bottom": bottom}


def numbers_text(values):
    """Metres as the car's file has them, to the millimetre."""
    return "[%s]" % ", ".join(repr(round(v, 3) + 0.0) for v in values)


def _self_test_wheels():
    """The wheels that the game would refuse, and what is told of each."""
    def told(**moved):
        centres = {"wheel_fl": (0.8, -1.3, 0.3), "wheel_fr": (-0.8, -1.3, 0.3), "wheel_rl": (0.8, 1.2, 0.3),
                   "wheel_rr": (-0.8, 1.2, 0.3)}
        centres.update(moved)
        try:
            wheel_places(centres)
        except ValueError as why:
            return str(why)
        return ""
    assert told(wheel_fl=(1.0, -1.3, 0.4)) == ""
    off_centre = told(wheel_fl=(1.1, -1.3, 0.3), wheel_fr=(-0.5, -1.3, 0.3), wheel_rl=(1.1, 1.2, 0.3), wheel_rr=(-0.5, 1.2, 0.3))
    assert "move all of it by -0.30 m along X" in off_centre, off_centre
    assert "wheel_fl is 1.30 m from" in told(wheel_fl=(1.3, -1.3, 0.3))
    assert "(Y)" in told(wheel_fl=(0.8, -2.0, 0.3))
    assert "wheel_rr is centred 0.70 m" in told(wheel_rr=(-0.8, 1.2, 0.7))
    # A part is measured by its faces' corners, in Blender's axes.
    points = [assets.blender_to_car_file(p) for p in ((1, 2, 3), (2, 2, 3), (1, 5, 3), (9, 9, 9))]
    span = face_span(points, [{"corners": [(0, 0, 0), (1, 0, 0), (2, 0, 0)]}])
    assert span == ([1, 2, 3], [2, 5, 3]) and face_span(points, []) is None, span
    assert joined_spans(span, None) == span and joined_spans(span, ([0, 3, 3], [1, 3, 4])) == ([0, 2, 3], [2, 5, 4])


def _self_test():
    points = [(0, 0, 0), (1, 0, 0), (0, 1, 0)]
    data = car_ro3(points, [{"corners": [(0, 0, 0), (1, 256, 0), (2, 0, 256)], "place": 3, "group": 5, "normal": (0, 0, 1)}])
    word = struct.unpack_from("<I", data, assets.HEADER_BYTES + 36 + 4)[0]
    assert word == 3 | 5 << 24, hex(word)
    flat = {"corners": [(0, 0, 0), (1, 0, 0), (2, 0, 0)], "place": 0, "group": 0, "normal": (0, 0, 1)}
    smooth = dict(flat, corner_normals=[(0, 0, 1), (0, 1, 0), (1, 0, 0)])
    # A flat face has its own direction, a smooth one those of its corners too, and the same one counts once.
    for faces, directions in (([flat, flat], 1), ([flat, smooth], 3)):
        size = model_size(points, faces)
        assert size == {"points": 3, "directions": directions, "faces": 2, "bytes": len(car_ro3(points, faces))}, size
    assert role_of("Wheel_FL.001") == "wheel_fl" and role_of("Cube") == "body" and role_of("hull") == "hull"
    assert role_of("front_bumper") == "front_bumper"
    assert [role_of(n) for n in ("driver", "driver_arm_left.001", "driver_seat", "steering_wheel", "steering_column")] == [
        "driver", "driver_arm_left", "body", "steering_wheel", "body"]
    centres = {"wheel_fl": (0.8, -1.3, 0.3), "wheel_fr": (-0.8, -1.3, 0.3), "wheel_rl": (0.8, 1.2, 0.3), "wheel_rr": (-0.8, 1.2, 0.3)}
    assert wheel_places(centres) == {"track": 0.8, "front": 1.3, "rear": 1.2, "height": 0.3}
    centres["wheel_fl"] = (-0.8, -1.3, 0.3)
    try:
        wheel_places(centres)
        raise AssertionError("a left wheel at -X is refused")
    except ValueError:
        pass
    _self_test_wheels()
    text = assets_text('[[model]]\nname = "x_body"\n\n[[model]]\nname = "other"\n', "x", ["x_body"], ["x_p0"])
    assert text.count("[[model]]") == 2 and "other" in text and "x_p0" in text
    again = assets_text('[[model]]\nname = "x_body"\n\n[[picture]]\nname = "ic"\n', "x", ["x_body"], ["x_p0"], ["ic"])
    assert again == '[[model]]\nname = "x_body"\n\n[[picture]]\nname = "x_p0"\n\n[[picture]]\nname = "ic"\n', again
    check_name("sunrise")
    wheels = {"track": 1, "front": 1, "rear": 1, "height": 0.3}
    text = car_toml("X", 3, "x_body", None, "x_hull", ["p"] * 8, wheels, {},
                    media={"revs": "m/r.wav", "pages": ["a", "b", "c", "d"], "results": "m/s.pcx"})
    assert '[sounds]\nrevs = "m/r.wav"' in text and 'pages = ["a", "b", "c", "d"]' in text and "throttle" not in text
    _self_test_targets(wheels)
    assert assets_text("", "x", [], [], ["ic"]).count('name = "ic"') == 1
    # Another car's id may begin with this one's: its assets stay, this one's old ones go.
    two = '[[model]]\nname = "x_body"\n\n[[model]]\nname = "x_gt_body"\n\n[[picture]]\nname = "x_old"\n'
    kept = assets_text(two, "x", ["x_body"], ["x_new"], others='body = "x_gt_body"\n')
    assert kept.count("x_gt_body") == kept.count("x_body") == kept.count("x_new") == 1 and "x_old" not in kept, kept
    # A picture the car no longer has stays listed while its file is there.
    kept = assets_text(two, "x", ["x_body"], ["x_new"], there={"x_old", "x_body"})
    assert kept.count("x_old") == kept.count("x_body") == 1 and "x_gt_body" not in kept, kept
    # Shine, shade and a normal for each corner are written and read back; equal normals are written once.
    up, side = (0.0, 1.0, 0.0), (1.0, 0.0, 0.0)
    round_face = {"corners": [(0, 0, 0), (1, 0, 0), (2, 0, 0)], "place": 0, "group": 0, "normal": up,
                  "corner_normals": [up, side, up], "shine": 3, "shade": 112, "look": 4}
    square = {"corners": [(2, 0, 0), (1, 0, 0), (0, 0, 0)], "place": 0, "group": 1, "normal": up}
    model = assets.read_ro3(car_ro3([(0, 0, 0), (1, 0, 0), (0, 0, 1)], [round_face, square]))
    first, second = model["faces"]
    assert (first["shine"], first["shade"], first["extra"], first["flags"]) == (3, 112, 4, 0)
    assert first["corner_normals"] == [up, side, up] and second["corner_normals"] == [up] * 3
    assert len(model["normals"]) == 2 and (second["shine"], second["shade"]) == (0, 0)
    assert normal_of_file(file_normal((1.0, 2.0, 3.0))) == (1.0, 2.0, 3.0)
    assert usual_levels(1, 0) == (0, 112) and usual_levels(2, 0) == (5, 0) and usual_levels(1, 5) == (0, 0)
    # The box made for a car without a hull stands on the floor, in the file's whole units too.
    box, _ = box_hull((-1.0, -2.0, 0.0), (1.0, 2.0, 1.4))
    lowest = min(y for _, y, _ in lifted_hull([assets.blender_to_car_file(p) for p in box]))
    assert HULL_FLOOR <= int(round(lowest * assets.UNIT)) / assets.UNIT < HULL_FLOOR + 1e-4
    assert lifted_hull([(0.0, 0.13995, 0.0), (0.0, 0.5, 0.0)]) == [(0.0, HULL_LOWEST, 0.0), (0.0, 0.5, 0.0)]
    assert low_hull([(0.0, 0.2, 0.0), (0.0, 1.3, 0.0)], 1.39) is None
    assert "0.44 m under" in low_hull([(0.0, 0.2, 0.0), (0.0, 0.95, 0.0)], 1.39)
    try:
        lifted_hull([(0.0, 0.13, 0.0)])
        raise AssertionError("a hull under the floor is let through")
    except ValueError:
        pass
    import tempfile
    with tempfile.TemporaryDirectory() as folder:
        os.makedirs(os.path.join(folder, "media"))
        for name in ("a.wav", "p.png"):
            open(os.path.join(folder, "media", name), "w").close()
        media = {"revs": "media/a.wav", "throttle": "media/b.wav", "announcer": None, "pages": ["media/p.png", "media/q.png"]}
        assert split_missing(folder, media, ["icon", "other/mask"]) == (
            {"revs": "media/a.wav", "throttle": None, "announcer": None, "pages": None}, [None, None],
            ["media/b.wav", "media/q.png", "pictures/icon.pcx"])
        assert split_missing(folder, {}, ["other/icon", None]) == ({}, ["other/icon", None], [])
        # What lies beside the Blender file is brought, but for a list or an icon that would still lack one.
        with tempfile.TemporaryDirectory() as beside:
            for name in ("media/b.wav", "media/p.png", "media/s.png", "pictures/icon.pcx", "pictures/mask.pcx"):
                os.makedirs(os.path.dirname(os.path.join(beside, name)), exist_ok=True)
                with open(os.path.join(beside, name), "w") as f:
                    f.write("beside")
            media["slides"] = ["media/s.png"]
            assert bring_beside(folder, beside, media, ["icon", "gone"]) == ["media/b.wav", "media/s.png"]
            assert bring_beside(folder, beside, {"revs": "../a.wav"}, ["icon", "mask"]) == ["pictures/icon.pcx", "pictures/mask.pcx"]
            # Of what the mod has, a file picked in the form or changed later beside the Blender file is written over.
            place = os.path.join("media", "b.wav")
            for data, age, picked, written in ((b"old", -60, (), []), (b"old", -60, {"media/b.wav"}, ["media/b.wav"]),
                                               (b"new", 60, (), ["media/b.wav"]), (b"new", 120, (), [])):
                with open(os.path.join(beside, place), "wb") as f:
                    f.write(data)
                then = os.path.getmtime(os.path.join(folder, place)) + age
                os.utime(os.path.join(beside, place), (then, then))
                assert bring_beside(folder, beside, {"throttle": "media/b.wav"}, [], picked) == written, (data, age, picked)
            assert os.path.getsize(os.path.join(folder, "media", "p.png")) == 0 and not bring_beside(folder, beside, media, ["icon"])
    assert picture_list("slides", " a.png, b.png,") == ["a.png", "b.png"] and picture_list("pages", None) is None
    for key, count in (("pages", 3), ("slides", MOST_SLIDES + 1)):
        try:
            picture_list(key, ",".join(["a.png"] * count))
            raise AssertionError("%d %s are let through" % (count, key))
        except ValueError:
            pass
    assert group_of(3 | 5 << 24) == 5 and group_of(0xF9 << 24) == 25 and place_of(1000 | 2 << 24) == 1000 and role_name(23) == "group_23"
    assert len(GAME_CAR_NAME_TEXTS) == len(GAME_CARS) == 34 and game_car_names("/nonexistent")[5] == "Car 5"
    assert len(GAME_CARS) == 34 and game_car_roles(GAME_CARS[0])[31] == "wheel_rr"
    assert game_car_roles(GAME_CARS[0]).get(6) == "windows" and game_car_properties(0)["rc2k_base"] == 0
    assert game_car_roles(GAME_CARS[0])[16] == "wiper_right" and game_car_roles(GAME_CARS[0])[30] == "inside_wiper_b"
    assert len(GAME_EXHAUSTS) == len(GAME_WINDSCREENS) == 34 and game_car_exhaust(0) == (-0.572, 0.266, -2.07)
    glass = game_car_windscreen(0)
    assert glass == {"top": (0.518, 1.273, 0.228), "bottom": (0.656, 0.883, 0.809)}
    corners = [(s * x, y, z) for x, y, z in glass.values() for s in (1, -1)]
    assert windscreen_corners(corners) == glass
    text = car_toml("X", 3, "b", None, "h", ["p"] * 8, wheels, {}, exhaust=(-0.5, 0.25, -2), windscreen=glass, rev_display=1000)
    assert "exhaust = [-0.5, 0.25, -2.0]\nrev_display = 1000\n\n[model.wheels]" in text, text
    assert "gravel" not in text
    text = car_toml("X", 3, "b", None, "h", ["p"] * 8, wheels, {}, on_gravel={"p": "p_gravel"})
    assert '\n\n[model.gravel_pictures]\np = "p_gravel"\n' in text, text
    text = car_toml("X", 3, "b", None, "h", ["p"] * 8, wheels, {}, windscreen=glass)
    assert "[model.windscreen]\ntop = [0.518, 1.273, 0.228]\n" in text
    assert len(GAME_BONNET_EYES) == 34 and game_car_eyes(3, GAME_CARS[3]) == {
        "driver": (-0.34, 1.039, -0.094), "interior": (0.0, 1.012, -0.398), "bonnet": (0.0, 1.41, 0.16),
        "bumper": (0.0, 0.75, 1.75)}
    # The car's front, back, right and top faces.
    assert [file_normal(n) for n in ((-1, 0, 0), (1, 0, 0), (0, 0, 1), (0, 1, 0))] == [
        (0, 0, 1), (0, 0, -1), (1, 0, 0), (0, 1, 0)]
    split = car_parts({"points": [0] * 5, "faces": [
        {"word": 0, "extra": 9, "corners": [(0, 0, 0), (1, 0, 0), (2, 0, 0)]},
        {"word": 6 << 16, "extra": 4, "corners": [(4, 0, 0), (4, 0, 0), (4, 0, 0)]}]})
    assert split == [((0, 0, 0), [0, 1, 2, 3], [0]), ((0, 6, 4), [4], [1])], split
    assert [part_name(p) for p, _, _ in split] == ["body", "number_tens_4"]
    data = car_ro3(points, [{"corners": [(0, 0, 0), (1, 256, 0), (2, 0, 256)], "place": 3, "group": 5, "variant": 6,
                             "look": 4, "over": 1, "normal": (0, 0, 1)}])
    face = assets.read_ro3(data)["faces"][0]
    assert look_of(face) == (6, 4) and place_of(face["word"]) == 3 and group_of(face["word"]) == 5 and face["flags"] == 1
    cabin.self_test()
    looks.self_test()
    mud.self_test()
    pages.self_test()
    drive.self_test()
    media_files.self_test()
    import rc2k_service  # which uses this file
    rc2k_service.self_test()
    assets_test = getattr(assets, "tomllib", None)
    here = os.path.join(HERE, "..", "..", "mods", "rc2k_test_car")
    if assets_test is not None and os.path.isdir(here):
        _self_test_sample(here)
    print("self-test ok")


def _self_test_targets(wheels):
    """What a car's file stands for, and what of it that is not Blender's is kept."""
    at = lambda *parts: os.path.join(os.sep, "mods", "m", *parts)
    assert car_target(at("cars", "kart.toml")) == car_target(at("kart.toml")) == (at(), "kart")
    assert car_target(at("cars", "07.toml")) == car_target(at("cars", "x.toml"), "GAME", 7) == (at(), "07")
    assert car_target(at("cars", "o", "kart.toml")) == car_target(at("x.toml"), "MOD", 0, "o/kart") == (at(), "o/kart")
    for bad in ((at("cars", "34.toml"),), (at("cars", "7.toml"),), (at("cars", "x.toml"), "MOD", 0, "kart")):
        try:
            car_target(*bad)
            raise AssertionError("%s is refused" % (bad,))
        except ValueError:
            pass
    assert [asset_id(s) for s in ("kart", "07", "o/kart")] == ["kart", "car_07", "o_kart"]
    assert view_of("View_Driver.001") == "driver" and view_of("view_chase") is None
    figures = "# more power\n[spec]\nengine_top = 9000 # [rpm]\n\n[flags]\ngets_mud = false\n\n[sheet]\npower = 5\n"
    old = '[car]\nname = "X"\n\n' + figures + "\n[model]\nbody = 1\n"
    assert figure_tables(old) == figures and figure_tables("[model]\n") == ""
    text = car_toml(None, 7, "b", None, "h", ["p"] * 8, wheels, {"bonnet_eye": (0, 1.2, 0.4)}, figures=figures)
    assert text.startswith('[model]\nbody = "b"') and "bonnet_eye = [0.0, 1.2, 0.4]" in text and text.endswith(figures)
    text = car_toml("X", 7, "b", None, "h", ["p"] * 8, wheels, {}, description=['say "x"'])
    assert 'description = ["say \\"x\\""]' in text and "category" not in text, text
    text = car_toml("X", 7, "b", None, "h", ["p"] * 8, wheels, {}, category="N2000")
    assert text.startswith('[car]\nname = "X"\nmodel = 7\ncategory = "N2000"\n'), text
    assert car_properties({"car": {"name": "X", "model": 7, "category": "N2000"}}, "x")[drive.CATEGORY] == "N2000"


def _self_test_sample(folder):
    """The sample car: its files read, split into the parts the exporter wrote, and written again the same."""
    car = assets.read_toml(os.path.join(folder, "cars", "rc2k_test_car.toml"))
    mod = assets.ModFolder(folder)
    props = car_properties(car)
    assert props["rc2k_name"] == "Box Racer" and props["rc2k_base"] == 3 and car_eyes(car)["driver"] == (0.35, 1.1, -0.35)
    assert props["rc2k_pictures_pages"].count(",") == 3 and props["rc2k_pictures_slides"].count(",") == 6
    assert len(props["rc2k_description"].splitlines()) == 7
    model = car["model"]
    for key in ("body", "dented", "hull"):
        data = open(mod.model_file(model[key]), "rb").read()
        read = assets.read_ro3(data)
        faces = [{"corners": f["corners"], "place": place_of(f["word"]), "group": group_of(f["word"]),
                  "variant": look_of(f)[0], "look": look_of(f)[1], "over": f["flags"] & 1,
                  "shine": f["shine"], "shade": f["shade"], "normal": f["normal"],
                  "corner_normals": f["corner_normals"]} for f in read["faces"]]
        assert car_ro3(read["points"], faces) == data, key
        if key == "body":
            parts = car_parts(read)
            assert [part_name(p) for p, _, _ in parts if not p[1]] == ROLES, [p for p, _, _ in parts]
            # The parts' points one after another, as the exporter writes them.
            assert [p for _, points, _ in parts for p in points] == list(range(len(read["points"])))


try:
    import bpy  # noqa: F401
except ImportError:
    bpy = None

if bpy:
    from bpy_extras.io_utils import ExportHelper, ImportHelper
    from mathutils import Vector

    def corner_normals(mesh, poly, normal, as_filed, dented, turned):
        """The normals of a face's corners in a car file's axes, in the mesh's order: the way Blender shades them
        (smooth, sharp edges, custom normals). An imported mesh's corners keep their file's while they are shaded so
        (`dented`: while the face is, `as_filed`). `normal` is the one written for the face; `turned` turns a
        direction of the mesh into the file's."""
        name = assets.DENT_CORNER_NORMAL_ATTRIBUTE if dented else assets.CORNER_NORMAL_ATTRIBUTE
        out = []
        for loop in poly.loop_indices:
            shaded = turned(mesh.corner_normals[loop].vector)
            stored = assets.element_attribute(mesh, name, "CORNER", loop)
            if stored is not None and dented:
                kept = stored if as_filed else shaded
            else:
                kept = assets.kept_normal(stored, shaded, assets.SAME_CORNER_NORMAL)
            # A flat face's corners are its own.
            out.append(assets.kept_normal(normal, kept) if kept is shaded else kept)
        return out

    def material_level(material, key, usual):
        """A material's shine or shade (0 to 255), or the `usual` one of the part when it does not say."""
        value = material.get(key) if material else None
        if value is None:
            return usual
        if not 0 <= int(value) <= 255:
            raise ValueError("%s of the material %s is %s (0 to 255)" % (key, material.name, value))
        return int(value)

    def mesh_faces(obj, depsgraph, group, images, key_value=None, thing=None, look=0):
        """The points and faces of a mesh object in the car files' axes; `key_value` the value of its `dent` key;
        `look` the look of `thing` the faces are, for a mesh that is one (or a panel of all of them)."""
        keys = obj.data.shape_keys
        saved = None
        dented = keys is not None and "dent" in keys.key_blocks
        if dented and key_value is not None:
            saved = keys.key_blocks["dent"].value
            keys.key_blocks["dent"].value = key_value
            # The key's new value reaches the evaluated mesh only once the depsgraph is updated.
            bpy.context.view_layer.update()
            depsgraph = bpy.context.evaluated_depsgraph_get()
        # An imported mesh keeps its files' normals: the dented file's where the dent key is whole.
        crumpled = dented and key_value == 1.0
        normals = assets.DENT_NORMAL_ATTRIBUTE if crumpled else assets.NORMAL_ATTRIBUTE
        mesh = obj.evaluated_get(depsgraph).to_mesh()
        uv = mesh.uv_layers.active
        world = obj.matrix_world
        turn = world.to_3x3().inverted_safe().transposed()
        inside_out = world.determinant() < 0

        def turned(direction):
            return file_normal(assets.blender_to_car_file((turn @ direction).normalized()))

        points = [assets.blender_to_car_file(world @ v.co) for v in mesh.vertices]
        faces = []
        shine, shade = usual_levels(group, thing.variant if thing else 0)
        for poly in mesh.polygons:
            material = obj.material_slots[poly.material_index].material if obj.material_slots else None
            # A material of a picture of the game (an imported game car's) writes that picture, not the image.
            kept = material.get(assets.GAME_PICTURE) if material else None
            image = assets.material_image(material) if kept is None else None
            place = None
            if kept is not None:
                place = int(kept)
            elif image is not None:
                if image.name not in images:
                    images.append(image.name)
                place = images.index(image.name)
            else:
                # A face with no image keeps the place its file gave it (a picture of the game, from 1000).
                place = assets.face_attribute(mesh, assets.TEXTURE_ATTRIBUTE, poly.index)
            corners = []
            for loop in poly.loop_indices:
                u, v = (uv.data[loop].uv if uv else (0.0, 0.0))
                corners.append((mesh.loops[loop].vertex_index, u * assets.PICTURE_SIDE, (1.0 - v) * assets.PICTURE_SIDE))
            corners = assets.file_corners(corners, inside_out)
            stored = assets.face_attribute(mesh, normals, poly.index)
            normal = assets.kept_normal(stored, turned(poly.normal))
            faces.append({"corners": corners, "place": place, "group": group, "normal": normal,
                          "corner_normals": assets.file_corners(
                              corner_normals(mesh, poly, normal, normal is stored, crumpled, turned), inside_out),
                          "shine": material_level(material, assets.SHINE, shine),
                          "shade": material_level(material, assets.SHADE, shade)})
            over = assets.face_attribute(mesh, assets.OVER_ATTRIBUTE, poly.index)
            if over or (over is None and thing and thing.over):
                faces[-1]["over"] = 1
            if thing:
                faces[-1].update(variant=thing.variant, look=look)
        if thing and len(looks.looks_of(obj.name)[1]) > 1:
            du, dv = looks.panel_shift(obj.name, [c[1:] for f in faces for c in f["corners"]] or [(0, 0)], look)
            for face in faces:
                face["corners"] = [(point, u + du, v + dv) for point, u, v in face["corners"]]
        obj.evaluated_get(depsgraph).to_mesh_clear()
        if saved is not None:
            keys.key_blocks["dent"].value = saved
            bpy.context.view_layer.update()
        return points, faces

    def merged(parts):
        """One model from (points, faces) parts: their points one after another."""
        points, faces = [], []
        for p, f in parts:
            base = len(points)
            points += p
            for face in f:
                face = dict(face)
                face["corners"] = [(c[0] + base, c[1], c[2]) for c in face["corners"]]
                faces.append(face)
        return points, faces

    def car_collection(context, objects):
        """The collection that carries the car's properties: the first with some that holds one of the meshes, else
        the active one."""
        names = {o.name for o in objects}
        mine = [c for c in bpy.data.collections if names & {o.name for o in c.all_objects}]
        active = context.view_layer.active_layer_collection.collection
        return next((c for c in mine + [active, context.scene.collection] if "rc2k_name" in c or "rc2k_base" in c),
                    active)

    @contextlib.contextmanager
    def in_sight(context, objects):
        """Shows `objects`, and the collections they may be hidden with, for the time of the `with`: Blender works out
        a mesh (its shape keys, its modifiers) only while it is in sight."""
        def layers(layer):
            yield layer
            for child in layer.children:
                yield from layers(child)

        out = [o.name for o in objects if o.name not in context.view_layer.objects]
        if out:
            raise ValueError("%s is in a collection left out of the view layer: tick the collection in the Outliner"
                             % out[0])
        held = [(place, "hide_viewport", place.hide_viewport) for layer in layers(context.view_layer.layer_collection)
                for place in (layer, layer.collection)]
        held += [(o, "hide_viewport", o.hide_viewport) for o in objects]
        eyes = [o for o in objects if o.hide_get()]
        try:
            for thing, key, _ in held:
                setattr(thing, key, False)
            for obj in eyes:
                obj.hide_set(False)
            context.view_layer.update()
            yield
        finally:
            for obj in eyes:
                obj.hide_set(True)
            for thing, key, value in held:
                setattr(thing, key, value)

    def light_places(objects):
        """The car's lights from its empties: {name: (x to the right, y up, z ahead)}."""
        lights = {}
        for obj in objects:
            name = looks.light_of(obj.name) if obj.type == "EMPTY" else None
            if name is None:
                continue
            if name in lights:
                raise ValueError("two empties are the light %s: the game mirrors the right one" % name)
            x, y, z = obj.matrix_world.translation
            # A pair's light may stand on either side: it is given by the right one.
            lights[name] = (-x if name == looks.MIDDLE_LIGHT else abs(x), z, -y)
        return lights

    def exhaust_place(objects):
        """Where the car's exhaust ends, from its empty: (x to the right, y up, z ahead); None for none."""
        found = [o for o in objects if o.type == "EMPTY" and o.name.lower().startswith(EXHAUST_NAME)]
        if len(found) > 1:
            raise ValueError("%d empties are the exhaust: the game has smoke from one" % len(found))
        for obj in found:
            x, y, z = obj.matrix_world.translation
            return (-x, z, -y)
        return None

    def cabin_marks(objects):
        """The empties that say where the steering wheel turns and the arms are held: {name: (place, Z axis)}."""
        marks = {}
        for obj in objects:
            name = cabin.mark_of(obj.name) if obj.type == "EMPTY" else None
            if name in marks:
                raise ValueError("two empties are the %s" % name)
            if name:
                turn = obj.matrix_world.to_3x3()
                marks[name] = (tuple(obj.matrix_world.translation), tuple(turn.col[2].normalized()))
        return marks

    def windscreen_of(objects):
        """The corners of the car's windscreen from its mesh; None for none."""
        for obj in objects:
            if is_rain_windscreen(obj):
                at = [obj.matrix_world @ v.co for v in obj.data.vertices]
                return windscreen_corners([(-p[0], p[2], -p[1]) for p in at])
        return None

    def is_rain_windscreen(obj):
        return obj.type == "MESH" and obj.name.lower().startswith(WINDSCREEN_NAME)

    def view_eyes(collection):
        """The views' eyes of the car in `collection`, by their keys in the car's file: a view's camera (or empty), or
        else the collection's property."""
        eyes = {}
        for obj in collection.all_objects:
            view = view_of(obj.name) if obj.type in {"CAMERA", "EMPTY"} else None
            if view is None:
                continue
            if eye_key(view) in eyes:
                raise ValueError("two objects are the eye of the %s view" % view)
            x, y, z = obj.matrix_world.translation
            eyes[eye_key(view)] = [-x, z, -y]
        for key in map(eye_key, VIEWS):
            if key not in eyes and collection.get("rc2k_" + key):
                eyes[key] = [float(v) for v in collection["rc2k_" + key]]
        return eyes

    def car_pieces(objects):
        """What the car's meshes are, in the order the parts are read back in (`car_parts`): ((part, variant, look,
        name), mesh, the thing it is a look of or None), a panel once for each of its looks; and the hull's mesh."""
        pieces, hull = [], None
        for obj in objects:
            found = looks.looks_of(obj.name)
            if found:
                thing, shown = found
                part = ROLES.index(looks.part_of(thing, obj.get("rc2k_part"), ROLES))
                pieces += [((part, thing.variant, look, obj.name), obj, thing) for look in shown]
            elif role_of(obj.name) == "hull":
                hull = obj
            else:
                pieces.append(((ROLES.index(role_of(obj.name)), 0, 0, obj.name), obj, None))
        return sorted(pieces, key=lambda p: p[0]), hull

    def counted(context, objects):
        """The size (`model_size`) of the car these meshes make, as it would be exported."""
        with in_sight(context, objects):
            depsgraph = context.evaluated_depsgraph_get()
            # The images are left out: they are counted by the pictures' form.
            return model_size(*merged([mesh_faces(obj, depsgraph, part[0], [], 0.0, thing, part[2])
                                       for part, obj, thing in car_pieces(objects)[0]]))

    def gravel_image(image):
        """The image in place of a car's `image` while it is on gravel or snow tyres, or None."""
        other = image.get(ON_GRAVEL)
        return other if isinstance(other, bpy.types.Image) and other != image else None

    def worn_images(obj):
        """The names of the pictures of the car a mesh's faces wear, in the order of its materials."""
        used = {poly.material_index for poly in obj.data.polygons}
        for n, slot in enumerate(obj.material_slots):
            if n in used and slot.material and assets.GAME_PICTURE not in slot.material:
                image = assets.material_image(slot.material)
                if image:
                    yield image.name

    def automatic_mud(pieces, depsgraph):
        """The mud maps of a car nobody painted, by its pictures' names (`mud.automatic`). The car's meshes must be in
        sight (`in_sight`)."""
        faces, spans = [], {}
        for (group, variant, look, _), obj, thing in pieces:
            if variant == looks.CRACKS:
                continue
            part, images = ROLES[group], []
            points, parts_faces = mesh_faces(obj, depsgraph, group, images, 0.0, thing, look)
            points = [assets.car_file_to_blender(p) for p in points]
            for face in parts_faces:
                at = [points[c[0]] for c in face["corners"]]
                if part in WHEELS:
                    spans.setdefault(part, []).extend(at)
                if face["place"] is not None and face["place"] < len(images):
                    normal = assets.car_file_to_blender(normal_of_file(face["normal"]))
                    faces.append((images[face["place"]], part, normal,
                                  [(p, u, v) for p, (_, u, v) in zip(at, face["corners"])]))
        middles, radius = [], 0.3
        for at in spans.values():
            low, high = ([pick(p[k] for p in at) for k in range(3)] for pick in (min, max))
            middles.append(tuple((a + b) / 2 for a, b in zip(low, high)))
            radius = (high[2] - low[2]) / 2
        tail = max((p[1] for _, _, _, corners in faces for p, _, _ in corners), default=0.0)
        return mud.automatic(mud.Shape(middles, radius, tail), faces)

    class ExportCar(bpy.types.Operator, ExportHelper):
        bl_idname = "export_scene.rc2k_car"
        bl_label = "Rally Championship car"
        filename_ext = ".toml"
        filter_glob: bpy.props.StringProperty(default="*.toml", options={"HIDDEN"})
        stands_for: bpy.props.EnumProperty(
            name="The car is", default="NEW",
            items=[("NEW", "A new car", "The mod adds a car: its file is the one you name"),
                   ("GAME", "In place of a game car", "One of the game's cars gets this model; it keeps its name, its "
                                                      "place in the lists and how it drives"),
                   ("MOD", "In place of a mod's car", "A car another mod adds gets this model")])
        game_car: bpy.props.EnumProperty(name="Game car", items=lambda self, context: known_game_cars(context),
                                         description="The game's car that gets this model")
        mod_car: bpy.props.StringProperty(name="Mod's car", description="The other mod's id and its car's: mod/car, as in "
                                                                        "mods/<mod>/cars/<car>.toml")

        def invoke(self, context, event):
            # The car to replace is at first the one this one was started from.
            chosen = [o for o in context.selected_objects if o.type == "MESH"]
            base = car_collection(context, chosen).get("rc2k_base")
            if base is not None and 0 <= int(base) < len(GAME_CARS):
                self.game_car = str(int(base))
            return super().invoke(context, event)

        def check(self, context):
            # The name shown is that of the file written.
            shown = self.filepath
            if self.stands_for == "GAME":
                self.filepath = os.path.join(os.path.dirname(shown), "%02d.toml" % int(self.game_car or 0))
            elif self.stands_for == "MOD" and "/" in self.mod_car:
                self.filepath = os.path.join(os.path.dirname(shown), self.mod_car.split("/")[-1] + ".toml")
            return super().check(context) or self.filepath != shown

        def draw(self, context):
            col = self.layout.column()
            col.label(text="The car is:")
            col.prop(self, "stands_for", text="")
            if self.stands_for == "GAME":
                col.prop(self, "game_car", text="")
            elif self.stands_for == "MOD":
                col.prop(self, "mod_car", text="", placeholder="mod/car")

        def execute(self, context):
            try:
                self.write(context)
            except (ValueError, OSError) as why:
                self.report({"ERROR"}, str(why))
                return {"CANCELLED"}
            return {"FINISHED"}

        def write(self, context):
            folder, stem = car_target(self.filepath, self.stands_for, int(self.game_car or 0), self.mod_car)
            assets.check_mod_folder(folder)
            objects = [o for o in context.selected_objects if o.type == "MESH"]
            if objects:
                # What a car does not show at once is hidden, and cannot be selected: it goes with the rest, as do
                # the parts whose collection is hidden (`looks.COLLECTIONS`) and a hidden hull.
                objects += [o for o in car_collection(context, objects).all_objects
                            if o.type == "MESH" and o not in objects and not o.visible_get()
                            and (looks.looks_of(o.name) or looks.collection_of(o.name.lower())
                                 or role_of(o.name) in ("hull", *cabin.PARTS))]
            else:
                objects = [o for o in context.view_layer.active_layer_collection.collection.all_objects
                           if o.type == "MESH"]
            if not objects:
                raise ValueError("no meshes: select the car's meshes")
            with in_sight(context, objects):
                self.write_car(context, stem, folder, objects)

        def write_car(self, context, stem, folder, objects):
            car_id = asset_id(stem)
            objects = [o for o in objects if not is_rain_windscreen(o)]
            if is_new_car(stem):
                pages.check(car_collection(context, objects))
                why = drive.name_problem(car_name(car_collection(context, objects), car_id))
                if why:
                    raise ValueError("the car's name: " + why)
                why = drive.category_problem(drive.category_of(car_collection(context, objects)))
                if why:
                    raise ValueError("the car's category: " + why)
            depsgraph = context.evaluated_depsgraph_get()
            collection = car_collection(context, objects)
            pieces, hull_obj = car_pieces(objects)
            maps, images, left_out = self.mud_maps(collection, pieces, depsgraph)
            body_parts, dent_parts, wheel_spans, car_span, cabin_points = [], [], {}, None, {}
            has_dent = any(o.data.shape_keys and "dent" in o.data.shape_keys.key_blocks for o in objects)
            for (group, variant, look, _), obj, thing in pieces:
                body_parts.append(mesh_faces(obj, depsgraph, group, images, 0.0 if has_dent else None, thing, look))
                if has_dent:
                    dent_parts.append(mesh_faces(obj, depsgraph, group, images, 1.0, thing, look))
                # Measured as exported: with the modifiers, which the mesh being edited does not show.
                span = face_span(*body_parts[-1])
                car_span = joined_spans(car_span, span)
                if ROLES[group] in WHEELS:
                    wheel_spans[ROLES[group]] = joined_spans(wheel_spans.get(ROLES[group]), span)
                if ROLES[group] in cabin.PARTS and not variant:
                    points, faces = body_parts[-1]
                    cabin_points.setdefault(ROLES[group], []).extend(
                        assets.car_file_to_blender(points[n]) for n in sorted({c[0] for f in faces for c in f["corners"]}))
            # A wheel's middle is that of its mesh and its rims' together.
            centres = {role: tuple((a + b) / 2 for a, b in zip(lo, hi)) for role, (lo, hi) in
                       ((role, span) for role, span in wheel_spans.items() if span)}
            if len(images) > MOST_PICTURES:
                raise ValueError("the car uses %d images (at most %d): %s" % (len(images), MOST_PICTURES, ", ".join(images)))
            wheels = wheel_places(centres)
            seats = cabin.measure(cabin_points, cabin_marks(collection.all_objects))
            whole = merged(body_parts)
            size = model_size(*whole)
            body = car_ro3(*whole)
            dent = car_ro3(*merged(dent_parts)) if has_dent else None
            if hull_obj is not None:
                hp = [assets.blender_to_car_file(hull_obj.matrix_world @ v.co) for v in hull_obj.data.vertices]
                inside_out = hull_obj.matrix_world.determinant() < 0
                hf = [{"corners": assets.file_corners([(i, 0, 0) for i in poly.vertices], inside_out), "place": None,
                       "group": 0,
                       "normal": assets.kept_normal(
                           assets.face_attribute(hull_obj.data, assets.NORMAL_ATTRIBUTE, poly.index),
                           file_normal(assets.blender_to_car_file(hull_obj.matrix_world.to_3x3() @ poly.normal)))}
                      for poly in hull_obj.data.polygons]
            else:
                bp, quads = box_hull(*car_span)
                hp = [assets.blender_to_car_file(p) for p in bp]
                hf = [{"corners": assets.mirrored_corners([(i, 0, 0) for i in q]), "place": None, "group": 0,
                       "normal": (0, 1, 0)} for q in quads]
            if not 2 <= len(hp) <= MOST_HULL or not hf:
                raise ValueError("the hull has %d points (2 to %d) and needs a face" % (len(hp), MOST_HULL))
            hull = car_ro3(lifted_hull(hp), hf)
            lights = light_places(collection.all_objects)
            exhaust, windscreen = exhaust_place(collection.all_objects), windscreen_of(collection.all_objects)
            eyes = view_eyes(collection)
            names = ["%s_%s" % (car_id, assets.clean_name(os.path.splitext(i)[0])) for i in images]
            on_gravel = gravel_names(car_id, dict(zip(images, names)))
            for sub in ("cars", "models", "pictures"):
                os.makedirs(os.path.join(folder, sub), exist_ok=True)
            files = {"%s_body" % car_id: body, "%s_hull" % car_id: hull}
            if dent:
                files["%s_dent" % car_id] = dent
            for model, data in files.items():
                with open(os.path.join(folder, "models", model + ".ro3"), "wb") as f:
                    f.write(data)
            worn = [(bpy.data.images[image], name) for image, name in zip(images, names)]
            for image, picture in worn + [(image, name) for image, name in on_gravel.values() if name not in names]:
                note = assets.write_picture(folder, picture, image)
                if note:
                    self.report({"WARNING"}, note)
            # Eight pictures: the images, then the last repeated.
            used = names + [names[-1] if names else None] * (MOST_PICTURES - len(names))
            if None in used:
                raise ValueError("the car's faces use no picture: give the materials an Image Texture")
            media = {k: collection.get("rc2k_sound_" + k) for k in SOUND_KEYS}
            media.update({k: collection.get("rc2k_picture_" + k) for k in ("service", "results")})
            media.update({key: picture_list(key, collection.get(prop)) for key, prop in PICTURE_LISTS.items()})
            icons = [collection.get("rc2k_icon"), collection.get("rc2k_icon_mask")]
            copied = bring_beside(folder, os.path.dirname(bpy.data.filepath), media, icons,
                                  media_files.picked_files(collection)) if bpy.data.filepath else []
            media, (icon, icon_mask), not_there = split_missing(folder, media, icons)
            if maps:
                media["mud"] = "media/%s_mud.pcx" % car_id
                path = os.path.join(folder, media["mud"])
                os.makedirs(os.path.dirname(path), exist_ok=True)
                with open(path, "wb") as f:
                    f.write(assets.pcx_bytes(mud.FILE_SIDE, mud.FILE_SIDE, mud.file_rgb([maps.get(i) for i in images])))
            path = path_of_car = os.path.join(folder, "cars", *(stem + ".toml").split("/"))
            os.makedirs(os.path.dirname(path), exist_ok=True)
            description, figures = str(collection.get("rc2k_description", "")).splitlines(), str(collection.get("rc2k_figures", ""))
            if os.path.exists(path):
                # What is written by hand in the file stays, but for what the form changed since the last export.
                description = assets.read_toml(path).get("car", {}).get("description") or description
                with open(path, encoding="utf-8") as f:
                    figures = figure_tables(f.read())
                description, figures = pages.merged(collection, description, figures)
            if not is_new_car(stem):
                description, figures = [], pages.without_sheet(figures)
            brought = pages.write_texts(collection, folder, "\n".join([*description, figures]))
            description, figures, no_text = pages.without_missing_texts(folder, description, figures)
            with open(path, "w", encoding="utf-8") as f:
                f.write(car_toml(car_name(collection, car_id) if is_new_car(stem) else None, int(collection.get("rc2k_base", 3)),
                                 "%s_body" % car_id, "%s_dent" % car_id if dent else None, "%s_hull" % car_id, used,
                                 wheels, eyes, icon, icon_mask, media, lights, description, figures, exhaust, windscreen,
                                 int(collection.get("rc2k_rev_display", 0)), drive.category_of(collection), seats,
                                 {picture: name for picture, (_, name) in on_gravel.items()}))
            pages.exported(collection, is_new_car(stem))
            path = os.path.join(folder, "assets.toml")
            old = open(path).read() if os.path.exists(path) else ""
            others = other_cars(folder, stem)
            with open(path, "w") as f:
                f.write(assets_text(old, car_id, list(files),
                                    list(dict.fromkeys(names + [name for _, name in on_gravel.values()])), [n for n in (icon, icon_mask) if n], others,
                                    asset_files(folder)))
            manifest = os.path.join(folder, "mod.toml")
            if not os.path.exists(manifest) or not os.path.getsize(manifest):
                mod_id = assets.clean_name(os.path.basename(folder))
                with open(manifest, "w") as f:
                    f.write('id = "%s"\nname = "%s"\nversion = "1.0.0"\nauthor = "unknown"\n' % (mod_id, car_name(collection, car_id)))
            remember_file(collection, path_of_car)
            self.report({"INFO"}, "cars/%s.toml written in %s" % (stem, folder))
            self.report({"INFO"}, "the car has %(points)d points, %(directions)d directions of light and %(faces)d faces" % size)
            exported = {ROLES[group] for (group, variant, _, _), _, _ in pieces if not variant}
            if seats is not None:
                self.report({"INFO"}, cabin.told(seats))
            almost = sorted(o.name for o in objects if cabin.almost_part(o.name))
            if almost:
                self.report({"WARNING"}, "part of the body, not of the driver or the steering wheel: %s (after those names "
                                         "comes only a full stop, as in driver.head)" % ", ".join(almost))
            missing = [part for part in ("interior", "windows", "bonnet", "front_bumper", "rear_bumper")
                       if part not in exported] + (["hull (a box stands for it)"] if hull_obj is None else [])
            if missing:
                self.report({"WARNING"}, "the car has no " + ", ".join(missing))
            low = low_hull(hp, car_span[1][2])
            if low:
                self.report({"WARNING"}, low)
            tall = drive.height_note(collection)
            if tall:
                self.report({"INFO"}, " ".join(tall))
            if copied:
                self.report({"INFO"}, "copied from beside the Blender file: " + ", ".join(copied))
            if brought:
                self.report({"INFO"}, "texts written: " + ", ".join(brought))
            if pages.lacks_default(folder):
                self.report({"WARNING"}, "the mod has texts and none in its default language (%s), so the game refuses it: "
                                         "write lang/%s.toml or set default_language in mod.toml" % ((pages.lacks_default(folder),) * 2))
            if not_there:
                self.report({"WARNING"}, "not in the mod's folder nor beside the Blender file, so the car has its base car's in their place: "
                            + ", ".join(not_there))
            if no_text:
                self.report({"WARNING"}, "in no language of the mod, so the car's pages go without these texts: " + ", ".join(no_text))
            if left_out:
                self.report({"WARNING"}, "%d of the car's pictures stay clean: the game puts mud on %d, and the muddiest "
                                         "are taken" % (left_out, mud.MAPS))

        @staticmethod
        def mud_maps(collection, pieces, depsgraph):
            """The car's mud maps by the names of its pictures (the painted ones, or automatic ones when none was made; none
            for a car that gathers no mud), the pictures the file must have first (the game puts mud on a car's first
            four), and how many muddy ones have no place among them."""
            if collection.get(mud.NO_MUD):
                return {}, [], 0
            objects = list(dict.fromkeys(obj for _, obj, _ in pieces))
            maps = mud.maps_of(objects) or automatic_mud(pieces, depsgraph)
            order = list(dict.fromkeys(name for obj in objects for name in worn_images(obj)))
            first, left_out = mud.chosen(order, maps)
            return {name: maps[name] for name in first}, first, left_out

    def gravel_names(car_id, names):
        """The pictures of a car with another in their place on gravel and snow tyres, of its images' pictures `names`:
        {the picture: (the other image, its picture's name)}."""
        found, taken = {}, {name: bpy.data.images[image] for image, name in names.items()}
        for image_name, picture in names.items():
            other = gravel_image(bpy.data.images[image_name])
            if other is None:
                continue
            name = "%s_%s" % (car_id, assets.stem(other.name))
            if taken.get(name, other) != other:
                raise ValueError("the images %s and %s would be the same file of the mod: rename one" % (taken[name].name, other.name))
            taken[name], found[picture] = other, (other, name)
        return found

    # ---- import ----

    def draw_after_glass(mesh):
        """Makes Blender draw a crack's faces after the glass they lie on: drawn with it, the clear glass at the same
        place would black them out."""
        for mat in mesh.materials:
            if mat is not None and assets.GAME_PICTURE in mat:
                if hasattr(mat, "surface_render_method"):
                    mat.surface_render_method = "BLENDED"
                else:
                    mat.blend_method = "BLEND"

    def shade_corners(mesh, faces, dented):
        """Gives an imported mesh the normals its files have for the corners of its faces, for Blender to shade it
        so and for the exporter to write them again (`corner_normals`); `dented` the dented twin's faces, or None."""
        for name, source in ((assets.CORNER_NORMAL_ATTRIBUTE, faces), (assets.DENT_CORNER_NORMAL_ATTRIBUTE, dented)):
            if source is not None:
                corners = [n or (0.0, 0.0, 0.0) for f in source for n in assets.mirrored_corners(f["corner_normals"])]
                mesh.attributes.new(name, "FLOAT_VECTOR", "CORNER").data.foreach_set("vector", [v for n in corners for v in n])
        mesh.polygons.foreach_set("use_smooth", [True] * len(mesh.polygons))
        mesh.normals_split_custom_set(
            [assets.car_file_to_blender(normal_of_file(n)) if n else (0.0, 0.0, 0.0)
             for f in faces for n in assets.mirrored_corners(f["corner_normals"])])

    def view_camera(name, eye):
        """A camera that sees as the game does from `eye` (to the right, up, ahead)."""
        x, y, z = eye
        camera = bpy.data.cameras.new(name)
        # As the game draws a view, 640 x 480 with the picture's middle 384 pixels away; what is nearer than the clip
        # it leaves out.
        camera.sensor_fit, camera.angle_y, camera.clip_start = "VERTICAL", 2 * math.atan(240 / 384), 0.4
        camera.display_size = 0.15
        obj = bpy.data.objects.new(name, camera)
        obj.location = (-x, -z, y)
        # Straight ahead: towards -Y, upright.
        obj.rotation_euler = (math.pi / 2, 0.0, math.pi)
        return obj

    def build_car(context, car_id, props, body, dent, hull, face_image, lights, eyes, exhaust=None,
                  windscreen=None, drop_low_hull=False, seats=None):
        """A car in a new collection named `car_id`: a mesh a part, named by its role, the wheels standing at their
        axles, the dented twin as the `dent` shape key of the parts it moves, the hull, the things that change on the
        car (`rc2k_looks`; hidden but for one look of each), an empty for each of `lights` and for the `exhaust`, a
        camera for each of `eyes`, a mesh for the `windscreen`, and an empty for each figure of `seats` (the file's
        `[model.cabin]`) that the meshes do not give (`cabin.needed_marks`). `body`, `dent` and `hull`
        are read models (the car files' axes; `dent` None for none); `face_image(face)` gives a body face's image,
        or None. `drop_low_hull` leaves out the hull's points under the hull's floor (the game's own hulls have the
        wheels' contact points, which the game adds itself to a mod car's)."""
        collection = bpy.data.collections.new(car_id)
        context.scene.collection.children.link(collection)
        for key, value in props.items():
            collection[key] = value
        inner = {}

        def place_of_object(name):
            title = looks.collection_of(name)
            if title is None:
                return collection
            if title not in inner:
                inner[title] = bpy.data.collections.new("%s %s" % (car_id, title))
                collection.children.link(inner[title])
            return inner[title]

        parts = car_parts(body)
        cabin_points = {}
        for (group, variant, _), _, numbers in parts:
            if role_name(group) in cabin.PARTS and not variant:
                used = sorted({c[0] for n in numbers for c in body["faces"][n]["corners"]})
                cabin_points[role_name(group)] = [assets.car_file_to_blender(body["points"][i]) for i in used]
        marks = cabin.needed_marks(seats or {}, cabin_points)
        # The wheels' middles, their rims counted in, are their meshes' origins.
        middles = {}
        for group in {part[0] for part, _, _ in parts}:
            if role_name(group) in WHEELS:
                at = [assets.car_file_to_blender(body["points"][i]) for part, points, _ in parts if part[0] == group
                      for i in points]
                middles[role_name(group)] = tuple((min(p[k] for p in at) + max(p[k] for p in at)) / 2 for k in range(3))
        for part, points, numbers in parts:
            group, variant, _ = part
            thing = looks.BY_VARIANT.get(variant)
            # A point faces of two parts share (the game's own cars have some) is in each part's mesh.
            shared = sorted({c[0] for n in numbers for c in body["faces"][n]["corners"]} - set(points))
            points = points + shared
            number = {old: new for new, old in enumerate(points)}
            faces = []
            for n in numbers:
                f = body["faces"][n]
                faces.append({"corners": [(number[p], u, v) for p, u, v in f["corners"]],
                              "word": place_of(f["word"]), "normal": f["normal"]})
            dress = [(body["faces"][n]["shine"], body["faces"][n]["shade"]) for n in numbers]
            images = [face_image(body["faces"][n]) for n in numbers]
            part_points = [body["points"][i] for i in points]
            role = part_name(part)
            origin = middles.get(role_name(group), (0.0, 0.0, 0.0))
            moved = dent is not None and any(dent["points"][i] != body["points"][i] for i in points)
            extra = (assets.DENT_NORMAL_ATTRIBUTE, [dent["faces"][n]["normal"] for n in numbers]) if moved else None
            mesh = assets.model_mesh(role, part_points, faces, images, assets.car_file_to_blender, origin, extra,
                                     dress=dress)
            shade_corners(mesh, [body["faces"][n] for n in numbers], [dent["faces"][n] for n in numbers] if moved else None)
            usual = int(bool(thing and thing.over))
            over = [body["faces"][n]["flags"] & 1 for n in numbers]
            if any(o != usual for o in over):
                mesh.attributes.new(assets.OVER_ATTRIBUTE, "INT", "FACE").data.foreach_set("value", over)
            obj = bpy.data.objects.new(role, mesh)
            obj.location = origin
            place_of_object(role).objects.link(obj)
            if thing:
                if thing.variant == looks.CRACKS:
                    draw_after_glass(mesh)
                if role_name(group) != thing.part and group < len(ROLES):
                    obj["rc2k_part"] = role_name(group)
                obj.hide_set(role not in looks.SHOWN and not role.endswith("_slow"))
            elif role.startswith("inside_wiper"):
                # They lie where the outside ones do.
                obj.hide_set(True)
            if moved:
                obj.shape_key_add(name="Basis")
                key = obj.shape_key_add(name="dent")
                # Value 0: the car shows whole, as the game draws it; the key is the crumpled shape at value 1.
                key.value = 0.0
                for k, i in enumerate(points):
                    p = assets.car_file_to_blender(dent["points"][i])
                    key.data[k].co = (p[0] - origin[0], p[1] - origin[1], p[2] - origin[2])
        points, faces = hull["points"], [f for f in hull["faces"] if len(f["corners"]) >= 3]
        if drop_low_hull:
            kept = [i for i, p in enumerate(points) if p[1] >= HULL_FLOOR - HULL_ROUNDING]
            number = {old: new for new, old in enumerate(kept)}
            faces = [dict(f, corners=[(number[c[0]], c[1], c[2]) for c in f["corners"]]) for f in faces
                     if all(c[0] in number for c in f["corners"])]
            points = [points[i] for i in kept]
        mesh = assets.model_mesh("hull", points, faces, [None] * len(faces), assets.car_file_to_blender)
        obj = bpy.data.objects.new("hull", mesh)
        obj.display_type = "WIRE"
        collection.objects.link(obj)
        for name, (x, y, z) in lights.items():
            obj = bpy.data.objects.new(looks.LIGHT_NAME + name, None)
            obj.empty_display_type, obj.empty_display_size = "SPHERE", 0.06
            obj.location = (-x, -z, y)
            place_of_object(obj.name).objects.link(obj)
        if exhaust:
            obj = bpy.data.objects.new(EXHAUST_NAME, None)
            obj.empty_display_type, obj.empty_display_size = "CONE", 0.06
            obj.location = (-exhaust[0], -exhaust[2], exhaust[1])
            collection.objects.link(obj)
        if windscreen:
            (tx, ty, tz), (bx, by, bz) = windscreen["top"], windscreen["bottom"]
            mesh = bpy.data.meshes.new(WINDSCREEN_NAME)
            mesh.from_pydata([(tx, -tz, ty), (-tx, -tz, ty), (-bx, -bz, by), (bx, -bz, by)], [], [(0, 1, 2, 3)])
            obj = bpy.data.objects.new(WINDSCREEN_NAME, mesh)
            obj.display_type = "WIRE"
            collection.objects.link(obj)
        for name, (place, axis) in marks.items():
            obj = bpy.data.objects.new(name, None)
            obj.empty_display_type, obj.empty_display_size, obj.location = "SINGLE_ARROW", 0.1, place
            obj.rotation_euler = Vector(axis).to_track_quat("Z", "Y").to_euler()
            collection.objects.link(obj)
        for view, (x, y, z) in eyes.items():
            obj = view_camera(VIEW_NAME + view, (x, y, z))
            place_of_object(obj.name).objects.link(obj)
        assets.make_active(context, collection)
        return collection

    def wear_mud(collection, maps, images):
        """Gives an imported car's pictures `images` (None: not worn by a face) their mud `maps`; without maps the car
        is marked as one that gathers none."""
        named = {}
        for image, strengths in zip(images, maps or ()):
            if image:
                named.setdefault(image.name, strengths)
        if not maps:
            collection[mud.NO_MUD] = True
        mud.give_maps(collection.all_objects, named)

    def show_surface(collection):
        """Makes an imported car's materials look their shine and shade."""
        # Here, not at the top: that file reads this one.
        if __package__:
            from . import rc2k_surface as surface
        else:
            import rc2k_surface as surface
        surface.show_on(collection.all_objects)

    def import_mod_car(context, path):
        """A mod's car (`cars/<id>.toml`), or the model it gives another car, with its models and pictures."""
        folder, stem = car_target(path)
        car_id = asset_id(stem)
        car = assets.read_toml(path)
        with open(path, encoding="utf-8") as f:
            props = car_properties(car, stem, f.read())
        pages.keep_texts(props, folder)
        model = car.get("model")
        if not model or "body" not in model or "hull" not in model:
            raise ValueError("%s has no [model] with a body and a hull: a car of the game's models has nothing to "
                             "import (import the game's car instead)" % path)
        mod = assets.ModFolder(folder)

        def read(name):
            file = mod.model_file(name)
            if file is None:
                raise ValueError("the model %s is not in %s's assets.toml or has no file" % (name, folder))
            with open(file, "rb") as f:
                return assets.read_ro3(f.read())

        body, hull = read(model["body"]), read(model["hull"])
        dent = read(model["dented"]) if model.get("dented") else None
        if dent and (len(dent["points"]) != len(body["points"]) or len(dent["faces"]) != len(body["faces"])):
            raise ValueError("the dented body has other points or faces than the body")
        images, pictures = {}, list(model.get("pictures", []))

        def face_image(face):
            place = place_of(face["word"])
            if place >= len(pictures):
                return None
            name = pictures[place]
            if name not in images:
                file = mod.shown_picture_file(name)
                # The exporter names a car's pictures `<id>_<image>`: the image is named without the id.
                own = name[len(car_id) + 1:] if name.startswith(car_id + "_") else name
                images[name] = assets.picture_image(own.replace("/", "_"), file) if file else None
            return images[name]

        lights = {k: tuple(v) for k, v in model.get("lights", {}).items() if k in looks.LIGHTS}
        collection = build_car(context, car_id, props, body, dent, hull, face_image, lights, car_eyes(car),
                               model.get("exhaust"), model.get("windscreen"), seats=model.get("cabin"))
        maps = None
        if "mud" in car.get("pictures", {}):
            file = assets.find_path(folder, car["pictures"]["mud"])
            if file is None:
                raise ValueError("the mud picture %s is not in %s" % (car["pictures"]["mud"], folder))
            maps = mud.file_maps(*assets.picture_rgb(file))
        wear_mud(collection, maps, [images.get(name) for name in pictures[:mud.MAPS]])
        for name, other in model.get("gravel_pictures", {}).items():
            file = mod.shown_picture_file(other)
            if images.get(name) is not None and file:
                own = other[len(car_id) + 1:] if other.startswith(car_id + "_") else other
                images[name][ON_GRAVEL] = assets.picture_image(own.replace("/", "_"), file)
        show_surface(collection)
        remember_file(collection, path)
        return collection

    def import_game_car(context, game, number, car_id):
        """The game's car `number` from the game's files, laid out as a mod car to start from."""
        files = assets.game_files(game)
        if files is None:
            raise ValueError("%s is not the game's folder (it has no files/a and files/b)" % game)
        if not 0 <= number < len(GAME_CARS):
            raise ValueError("the game's cars are 0 to %d" % (len(GAME_CARS) - 1))
        row = GAME_CARS[number]
        first, kinds = row[0], row[1:4]

        def read(kind):
            path = assets.model_path(files, kind)
            if path is None:
                raise ValueError("the game's files have no model of kind %d" % kind)
            with open(path, "rb") as f:
                return assets.read_ro3(f.read())

        roles = game_car_roles(row)
        whole = read(kinds[0])
        scoop = scoop_faces(whole, roles, game_car_windscreen(number))
        body = game_car_model(whole, roles, first, scoop)
        dent = game_car_model(read(kinds[1]), roles, first, scoop) if kinds[1] != kinds[0] else None
        if dent and len(dent["points"]) != len(body["points"]):
            dent = None
        cache = {}

        def face_image(face):
            place = place_of(face["word"])
            if place < GAME_PICTURES:
                return assets.game_image(files, first + place, cache)
            # Another picture of the game (the glass): shown, and written as the game's picture it is.
            image = assets.game_image(files, place, cache)
            return (image, place) if image else None

        lights_file = assets.find_path(files, looks.LIGHTS_FILE)
        lights = {}
        if lights_file:
            with open(lights_file, "rb") as f:
                lights = looks.game_lights(f.read(), number, assets.UNIT)
        collection = build_car(context, car_id, game_car_properties(number), body, dent, read(kinds[2]), face_image,
                               lights, game_car_eyes(number, row), game_car_exhaust(number), game_car_windscreen(number),
                               drop_low_hull=True)
        file = assets.find_path(files, "b/mudfile.%03d" % mud.GAME_FILES[number]) if number in mud.GAME_FILES else None
        maps = None
        if file:
            with open(file, "rb") as f:
                maps = mud.game_maps(f.read())
        wear_mud(collection, maps, [cache.get(first + k) for k in range(mud.MAPS)])
        for number_of_picture in range(first, first + MOST_PICTURES):
            image, name = cache.get(number_of_picture), "tx%04d" % number_of_picture
            file = assets.find_path(files, "b/gravel/%s.pcx" % name)
            if image is not None and file:
                image[ON_GRAVEL] = assets.picture_image(name + "_gravel", file)
        show_surface(collection)
        return collection

    class ImportCar(bpy.types.Operator, ImportHelper):
        """A mod's car (cars/<id>.toml): its parts, wheels, hull, dent and pictures, as the exporter wants them"""
        bl_idname = "import_scene.rc2k_car"
        bl_label = "Rally Championship car"
        filename_ext = ".toml"
        filter_glob: bpy.props.StringProperty(default="*.toml", options={"HIDDEN"})

        def execute(self, context):
            try:
                import_mod_car(context, self.filepath)
            except (ValueError, OSError) as why:
                self.report({"ERROR"}, str(why))
                return {"CANCELLED"}
            return {"FINISHED"}

    GAME_CAR_ITEMS = {}

    def game_car_items(self, context):
        """The dropdown's cars: names from the game folder typed in the dialog."""
        return named_game_cars(bpy.path.abspath(self.game))

    def known_game_cars(context):
        """The game's cars, named from the game folder the extension's preferences keep (numbers when none)."""
        return named_game_cars(bpy.path.abspath(assets.remembered_game_folder(context) or ""))

    def named_game_cars(game):
        """The game's cars as a dropdown's items, named from the game's folder `game` (read once per folder)."""
        if game not in GAME_CAR_ITEMS:
            files = assets.game_files(game) if game else None
            names = game_car_names(os.path.join(files or "", "locale"))
            # Blender keeps the strings the callback returns: they stay in the dictionary.
            GAME_CAR_ITEMS[game] = [(str(n), "%s [%d]" % (name, n), "The game's car %d" % n) for n, name in enumerate(names)]
        return GAME_CAR_ITEMS[game]

    class ImportGameCar(bpy.types.Operator):
        """One of the game's cars from your game's files, laid out as a mod car to start from"""
        bl_idname = "import_scene.rc2k_game_car"
        bl_label = "Rally Championship game car"
        bl_options = {"REGISTER", "UNDO"}
        game: bpy.props.StringProperty(name="Game folder", subtype="DIR_PATH",
                                       description="The game's folder (the one holding `files`): the car and its name "
                                                   "are read from it")
        car: bpy.props.EnumProperty(name="Car", items=game_car_items,
                                    description="The game's car to import, as its car choice names it ([number])")

        def invoke(self, context, event):
            # The game folder kept in the extension's preferences is the dialog's start.
            if not self.game:
                self.game = assets.remembered_game_folder(context)
            return context.window_manager.invoke_props_dialog(self, width=420)

        def draw(self, context):
            col = self.layout.column()
            col.label(text="Imports one of the game's cars as a mod car to start from:")
            col.label(text="its parts, pictures, wheels and hull, laid out as the exporter wants.")
            col.separator()
            col.prop(self, "game")
            col.prop(self, "car")

        def execute(self, context):
            number = int(self.car)
            try:
                name = game_car_names(os.path.join(assets.game_files(bpy.path.abspath(self.game)) or "", "locale"))[number]
                # The collection is named after the car (without its class mark); it holds the car's parts.
                import_game_car(context, bpy.path.abspath(self.game), number, name.split(" (")[0])
                assets.remember_game_folder(context, self.game)
            except (ValueError, OSError) as why:
                self.report({"ERROR"}, str(why))
                return {"CANCELLED"}
            return {"FINISHED"}

    def menu(self, context):
        self.layout.operator(ExportCar.bl_idname, text="Rally Championship car (new, or in place of another)")

    def menu_import(self, context):
        self.layout.operator(ImportCar.bl_idname, text="Rally Championship car (cars/<id>.toml)")
        self.layout.operator(ImportGameCar.bl_idname, text="Rally Championship game car")

    CLASSES = (ExportCar, ImportCar, ImportGameCar)

    def register():
        for cls in CLASSES:
            bpy.utils.register_class(cls)
        bpy.types.TOPBAR_MT_file_export.append(menu)
        bpy.types.TOPBAR_MT_file_import.append(menu_import)

    def unregister():
        bpy.types.TOPBAR_MT_file_import.remove(menu_import)
        bpy.types.TOPBAR_MT_file_export.remove(menu)
        for cls in reversed(CLASSES):
            bpy.utils.unregister_class(cls)

if __name__ == "__main__" and "--self-test" in sys.argv:
    _self_test()
