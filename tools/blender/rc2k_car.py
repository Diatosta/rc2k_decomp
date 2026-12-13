"""Blender add-on: exports a car as a mod's new car with a model of its own (see the wiki page "Making a car"):
File > Export > Rally Championship car.

Name the file `cars/<id>.toml` inside the mod's folder (the id is lower case letters, digits, `_` and `-`). The
add-on writes `cars/<id>.toml`, `models/<id>_body.ro3`, `models/<id>_hull.ro3` (and `models/<id>_dent.ro3` when
the car has a dent shape key), `pictures/<id>_<image>.pcx`, adds the car's models and pictures to `assets.toml`,
and writes a `mod.toml` when the folder has none. Install this file and `rc2k_assets.py` (the same folder) as add-ons. Run without Blender (`python3 rc2k_car.py --self-test`) it
checks the file writers.

The car is the selected meshes (or, with none selected, the active collection's). Metres; ground at z = 0, the
car's front towards -Y, +X to its right, Z up. A mesh's name begins with its part's role:
  body (also any name that is none of the others), interior, windows, wheel_fl, wheel_fr, wheel_rl, wheel_rr
  (front/rear, left/right: left is -X), front_bumper, bonnet, rear_bumper, spoiler, lamps, mirror_a, mirror_b,
  hull (the collision points: its vertices, 2 to 55, none below 0.14 m; without it the body's bounding box is used).
The four wheels are needed. A wheel's mesh is centred on its axle; the axles' places are measured from the wheels.
A shape key named `dent` on any mesh makes the dented twin: the car as it is crumpled (same points and faces).
UV maps and the Image Texture of each face's material give the pictures (at most 8 images, scaled to 256 x 256).
Custom properties of the active collection: `rc2k_name` (the car's name, up to 21 characters), `rc2k_base` (the
game's car 0 to 33 whose sounds, lights and menu pages the car takes; default 3), `rc2k_driver_eye` and
`rc2k_interior_eye` (x, y, z in metres, the driver's and the interior view's eye; optional), `rc2k_icon` with
`rc2k_icon_mask` (the names of 256 x 256 pictures of the mod's `assets.toml`, the car's HUD icon in the top left
82 x 42, and its mask; both or none: without them the car shows its base car's icon), and the car's own sounds
and menu pictures, files of the mod's folder (each optional; what is left out is the base car's): `rc2k_sound_revs`,
`rc2k_sound_throttle`, `rc2k_sound_announcer` (WAV files), `rc2k_picture_service` (the service area's background),
`rc2k_pictures_pages` (the four car pages' pictures, separated by commas) and `rc2k_picture_results` (the small
picture of the results rows): see the wiki page "Car files". The add-on names them in the car's file and checks that
each is in the folder; the files themselves are made elsewhere.
"""

import math
import os
import struct
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
try:
    import rc2k_assets as assets  # noqa: E402
except ImportError as why:
    raise ImportError("rc2k_car.py needs rc2k_assets.py beside it: install both files (Preferences > Add-ons > Install "
                      "from disk, once for each)") from why

ROLES = [
    "body", "interior", "windows", "wheel_fl", "wheel_fr", "wheel_rl", "wheel_rr", "front_bumper", "bonnet",
    "rear_bumper", "spoiler", "lamps", "mirror_a", "mirror_b",
]
WHEELS = ["wheel_fl", "wheel_fr", "wheel_rl", "wheel_rr"]
MOST_PICTURES = 8
MOST_HULL = 55  # the game adds seven points (the wheels' contacts, clearance)
HULL_FLOOR = 0.14  # no hull point lower than this (metres)
MOST_NAME = 21
FILE_BYTES = 0x40000


def role_of(name):
    """The role a mesh object's name begins with; the longest match wins, none: the body."""
    low = name.lower()
    best = None
    for role in ROLES + ["hull"]:
        if low.startswith(role) and (best is None or len(role) > len(best)):
            best = role
    return best or "body"


def car_ro3(points, faces):
    """The bytes of a car model file. `points`: (x, y, z) in the file's axes (metres, x towards the back, y up,
    z to the right). `faces`: dicts with `corners` (point number, u, v in pixels), `place` (0 to 7 or a game
    picture number from 1000, None for none), `group` (0 to 30) and `normal`."""
    if len(points) > assets.MOST_PARTS or len(faces) > assets.MOST_PARTS:
        raise ValueError("a model has at most %d points and %d faces" % (assets.MOST_PARTS, assets.MOST_PARTS))
    out = bytearray(assets.HEADER_BYTES)
    struct.pack_into("<4I", out, 0, 1, len(points), len(faces), len(faces))
    for p in points:
        out += struct.pack("<3i", *[assets.fixed(v) for v in p])
    for n, face in enumerate(faces):
        corners = face["corners"]
        if not 3 <= len(corners) <= assets.MOST_CORNERS:
            raise ValueError("a face has %d corners (3 to %d)" % (len(corners), assets.MOST_CORNERS))
        if not 0 <= face["group"] <= 30:
            raise ValueError("a face of group %d (0 to 30)" % face["group"])
        place = face["place"]
        word = (0 if place is None else place) | face["group"] << 24
        out += struct.pack("<4I", len(corners), word, 0, n)
        for point, u, v in corners:
            out += struct.pack("<4i", point, assets.fixed(u), assets.fixed(v), n)
    for face in faces:
        out += struct.pack("<3f", *face["normal"])
    if len(out) > FILE_BYTES:
        raise ValueError("the model file would be %d bytes (at most %d)" % (len(out), FILE_BYTES))
    return bytes(out)


def to_file_axes(v):
    """Blender's (x right, y back, z up) as the car files' (x back, y up, z right)."""
    return (v[1], v[2], v[0])


def wheel_places(centres):
    """The `[model.wheels]` figures from the wheels' centres in Blender's axes, by role; or the reason they do
    not fit a car."""
    for role in WHEELS:
        if role not in centres:
            raise ValueError("the car has no %s mesh" % role)
    left = [centres["wheel_fl"], centres["wheel_rl"]]
    right = [centres["wheel_fr"], centres["wheel_rr"]]
    if any(c[0] >= 0 for c in left) or any(c[0] <= 0 for c in right):
        raise ValueError("the left wheels (wheel_fl, wheel_rl) must be at -X and the right ones at +X")
    front = [centres["wheel_fl"], centres["wheel_fr"]]
    rear = [centres["wheel_rl"], centres["wheel_rr"]]
    if any(c[1] >= 0 for c in front) or any(c[1] <= 0 for c in rear):
        raise ValueError("the front wheels must be at -Y (the car's front) and the rear ones at +Y")
    track = sum(abs(c[0]) for c in left + right) / 4
    return {
        "track": round(track, 3),
        "front": round(-sum(c[1] for c in front) / 2, 3),
        "rear": round(sum(c[1] for c in rear) / 2, 3),
        "height": round(sum(c[2] for c in left + right) / 4, 3),
    }


def box_hull(low, high):
    """A box's eight corners and six faces (Blender's axes) as a hull when the car gives none."""
    xs, ys, zs = (low[0], high[0]), (low[1], high[1]), (max(low[2], HULL_FLOOR), high[2])
    points = [(x, y, z) for x in xs for y in ys for z in zs]
    quads = [(0, 1, 3, 2), (4, 6, 7, 5), (0, 4, 5, 1), (2, 3, 7, 6), (0, 2, 6, 4), (1, 5, 7, 3)]
    return points, quads


SOUND_KEYS = ("revs", "throttle", "announcer")
PICTURE_KEYS = ("service", "pages", "results")


def car_toml(car_id, name, base, body, dented, hull, pictures, wheels, eyes, icon=None, icon_mask=None, media=None):
    """The car's file; `media` maps the names `revs`, `throttle`, `announcer`, `service`, `pages` (a list of 4)
    and `results` to the mod's files."""
    media = media or {}
    text = '[car]\nname = "%s"\nmodel = %d\n' % (name.replace('"', "'"), base)
    if icon and icon_mask:
        text += 'icon = "%s"\nicon_mask = "%s"\n' % (icon, icon_mask)
    sounds = [(k, media[k]) for k in SOUND_KEYS if media.get(k)]
    if sounds:
        text += "\n[sounds]\n" + "".join('%s = "%s"\n' % kv for kv in sounds)
    shown = [(k, media[k]) for k in PICTURE_KEYS if media.get(k)]
    if shown:
        text += "\n[pictures]\n"
        for key, value in shown:
            if key == "pages":
                text += "pages = [%s]\n" % ", ".join('"%s"' % v for v in value)
            else:
                text += '%s = "%s"\n' % (key, value)
    text += '\n[model]\nbody = "%s"\n' % body
    if dented:
        text += 'dented = "%s"\n' % dented
    text += 'hull = "%s"\npictures = [%s]\n\n[model.wheels]\n' % (hull, ", ".join('"%s"' % p for p in pictures))
    for key in ("track", "front", "rear", "height"):
        text += "%s = %s\n" % (key, wheels[key])
    if any(eyes.values()):
        text += "\n[model.views]\n"
        for key in ("driver_eye", "interior_eye"):
            if eyes.get(key):
                text += "%s = [%s]\n" % (key, ", ".join(repr(round(v, 3)) for v in eyes[key]))
    return text


def assets_text(old, car_id, models, pictures, extra_pictures=()):
    """`assets.toml` with the blocks of this car's assets (names beginning `<car_id>_`) replaced by the new ones."""
    kept = []
    for block in [b for b in ("\n" + old).split("\n[[") if b.strip()]:
        name = ""
        for line in block.splitlines():
            if line.strip().startswith("name"):
                name = line.split("=", 1)[1].strip().strip('"')
                break
        if not name.startswith(car_id + "_"):
            kept.append("[[" + block.rstrip() + "\n")
    text = "\n".join(kept)
    for name in models:
        text += '\n[[model]]\nname = "%s"\n' % name
    for name in pictures:
        text += '\n[[picture]]\nname = "%s"\n' % name
    # Pictures the car's file names that other tools make (the icon): listed when the list lacks them.
    for name in extra_pictures:
        if '\nname = "%s"\n' % name not in "\n" + text + "\n":
            text += '\n[[picture]]\nname = "%s"\n' % name
    return text.lstrip("\n")


def check_name(text):
    if not text or len(text) > 32 or text.isdigit() or any(c not in "abcdefghijklmnopqrstuvwxyz0123456789_-" for c in text):
        raise ValueError("the car's id (the file's name) is lower case letters, digits, _ and - (at most 32, not only digits)")


def _self_test():
    points = [(0, 0, 0), (1, 0, 0), (0, 1, 0)]
    data = car_ro3(points, [{"corners": [(0, 0, 0), (1, 256, 0), (2, 0, 256)], "place": 3, "group": 5, "normal": (0, 0, 1)}])
    word = struct.unpack_from("<I", data, assets.HEADER_BYTES + 36 + 4)[0]
    assert word == 3 | 5 << 24, hex(word)
    assert role_of("Wheel_FL.001") == "wheel_fl" and role_of("Cube") == "body" and role_of("hull") == "hull"
    assert role_of("front_bumper") == "front_bumper"
    centres = {"wheel_fl": (-0.8, -1.3, 0.3), "wheel_fr": (0.8, -1.3, 0.3), "wheel_rl": (-0.8, 1.2, 0.3), "wheel_rr": (0.8, 1.2, 0.3)}
    assert wheel_places(centres) == {"track": 0.8, "front": 1.3, "rear": 1.2, "height": 0.3}
    centres["wheel_fl"] = (0.8, -1.3, 0.3)
    try:
        wheel_places(centres)
        raise AssertionError("a left wheel at +X is refused")
    except ValueError:
        pass
    text = assets_text('[[model]]\nname = "x_body"\n\n[[model]]\nname = "other"\n', "x", ["x_body"], ["x_p0"])
    assert text.count("[[model]]") == 2 and "other" in text and "x_p0" in text
    check_name("sunrise")
    text = car_toml("x", "X", 3, "x_body", None, "x_hull", ["p"] * 8, {"track": 1, "front": 1, "rear": 1, "height": 0.3}, {},
                    media={"revs": "m/r.wav", "pages": ["a", "b", "c", "d"], "results": "m/s.pcx"})
    assert '[sounds]\nrevs = "m/r.wav"' in text and 'pages = ["a", "b", "c", "d"]' in text and "throttle" not in text
    assert assets_text("", "x", [], [], ["ic"]).count('name = "ic"') == 1
    print("self-test ok")


try:
    import bpy  # noqa: F401
except ImportError:
    bpy = None

bl_info = {
    "name": "Rally Championship car",
    "category": "Import-Export",
    "blender": (3, 0, 0),
    "version": (1, 0, 0),
    "description": "Exports a car as a mod's new car with a model of its own",
}

if bpy:
    from bpy_extras.io_utils import ExportHelper

    def mesh_faces(obj, depsgraph, group, images, key_value=None):
        """The points and faces of a mesh object in the car files' axes; `key_value` the value of its `dent` key."""
        keys = obj.data.shape_keys
        saved = None
        if keys and "dent" in keys.key_blocks and key_value is not None:
            saved = keys.key_blocks["dent"].value
            keys.key_blocks["dent"].value = key_value
            # The key's new value reaches the evaluated mesh only once the depsgraph is updated.
            bpy.context.view_layer.update()
            depsgraph = bpy.context.evaluated_depsgraph_get()
        mesh = obj.evaluated_get(depsgraph).to_mesh()
        uv = mesh.uv_layers.active
        world = obj.matrix_world
        points = [to_file_axes(world @ v.co) for v in mesh.vertices]
        faces = []
        for poly in mesh.polygons:
            image = assets.material_image(obj.material_slots[poly.material_index].material) if obj.material_slots else None
            place = None
            if image is not None:
                if image.name not in images:
                    images.append(image.name)
                place = images.index(image.name)
            corners = []
            for loop in poly.loop_indices:
                u, v = (uv.data[loop].uv if uv else (0.0, 0.0))
                corners.append((mesh.loops[loop].vertex_index, u * assets.PICTURE_SIDE, (1.0 - v) * assets.PICTURE_SIDE))
            n = world.to_3x3() @ poly.normal
            faces.append({"corners": corners, "place": place, "group": group, "normal": to_file_axes(n)})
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

    class ExportCar(bpy.types.Operator, ExportHelper):
        bl_idname = "export_scene.rc2k_car"
        bl_label = "Rally Championship car"
        filename_ext = ".toml"
        filter_glob: bpy.props.StringProperty(default="*.toml", options={"HIDDEN"})

        def execute(self, context):
            try:
                self.write(context)
            except (ValueError, OSError) as why:
                self.report({"ERROR"}, str(why))
                return {"CANCELLED"}
            return {"FINISHED"}

        def write(self, context):
            car_id = os.path.splitext(os.path.basename(self.filepath))[0]
            check_name(car_id)
            folder = os.path.dirname(self.filepath)
            if os.path.basename(folder) == "cars":
                folder = os.path.dirname(folder)
            objects = [o for o in context.selected_objects if o.type == "MESH"] or [
                o for o in context.view_layer.active_layer_collection.collection.all_objects if o.type == "MESH"
            ]
            if not objects:
                raise ValueError("no meshes: select the car's meshes")
            depsgraph = context.evaluated_depsgraph_get()
            images, body_parts, dent_parts, centres, hull_obj = [], [], [], {}, None
            low, high = [math.inf] * 3, [-math.inf] * 3
            has_dent = any(o.data.shape_keys and "dent" in o.data.shape_keys.key_blocks for o in objects)
            for obj in sorted(objects, key=lambda o: (ROLES.index(role_of(o.name)) if role_of(o.name) != "hull" else 99, o.name)):
                role = role_of(obj.name)
                if role == "hull":
                    hull_obj = obj
                    continue
                group = ROLES.index(role)
                part = mesh_faces(obj, depsgraph, group, images, 0.0 if has_dent else None)
                body_parts.append(part)
                if has_dent:
                    dent_parts.append(mesh_faces(obj, depsgraph, group, [], 1.0))
                bpts = [obj.matrix_world @ v.co for v in obj.data.vertices]
                lo = [min(p[k] for p in bpts) for k in range(3)]
                hi = [max(p[k] for p in bpts) for k in range(3)]
                low = [min(a, b) for a, b in zip(low, lo)]
                high = [max(a, b) for a, b in zip(high, hi)]
                if role in WHEELS:
                    centres[role] = tuple((a + b) / 2 for a, b in zip(lo, hi))
            if len(images) > MOST_PICTURES:
                raise ValueError("the car uses %d images (at most %d)" % (len(images), MOST_PICTURES))
            wheels = wheel_places(centres)
            body = car_ro3(*merged(body_parts))
            dent = car_ro3(*merged(dent_parts)) if has_dent else None
            if hull_obj is not None:
                hp = [to_file_axes(hull_obj.matrix_world @ v.co) for v in hull_obj.data.vertices]
                hf = [{"corners": [(i, 0, 0) for i in poly.vertices], "place": None, "group": 0,
                       "normal": to_file_axes(hull_obj.matrix_world.to_3x3() @ poly.normal)} for poly in hull_obj.data.polygons]
            else:
                bp, quads = box_hull(low, high)
                hp = [to_file_axes(p) for p in bp]
                hf = [{"corners": [(i, 0, 0) for i in q], "place": None, "group": 0, "normal": (0, 1, 0)} for q in quads]
            if not 2 <= len(hp) <= MOST_HULL or not hf:
                raise ValueError("the hull has %d points (2 to %d) and needs a face" % (len(hp), MOST_HULL))
            if any(p[1] < HULL_FLOOR - 1e-4 for p in hp):
                raise ValueError("a hull point is lower than %.2f m: the game takes the lowest points for the wheels' "
                                 "contacts and adds them itself, so keep the hull above that" % HULL_FLOOR)
            hull = car_ro3(hp, hf)
            # The collection that carries the car's properties: the first of the meshes' collections that
            # has one, else the active one.
            candidates = [c for o in objects for c in o.users_collection] + [
                context.view_layer.active_layer_collection.collection, context.scene.collection]
            collection = next((c for c in candidates if "rc2k_name" in c or "rc2k_base" in c), candidates[-1])
            name = str(collection.get("rc2k_name", car_id))[:MOST_NAME]
            eyes = {k: collection.get("rc2k_" + k) for k in ("driver_eye", "interior_eye")}
            eyes = {k: ([float(x) for x in v] if v else None) for k, v in eyes.items()}
            names = ["%s_%s" % (car_id, assets.clean_name(os.path.splitext(i)[0])) for i in images]
            for sub in ("cars", "models", "pictures"):
                os.makedirs(os.path.join(folder, sub), exist_ok=True)
            files = {"%s_body" % car_id: body, "%s_hull" % car_id: hull}
            if dent:
                files["%s_dent" % car_id] = dent
            for stem, data in files.items():
                with open(os.path.join(folder, "models", stem + ".ro3"), "wb") as f:
                    f.write(data)
            for image_name, picture in zip(images, names):
                with open(os.path.join(folder, "pictures", picture + ".pcx"), "wb") as f:
                    f.write(assets.pcx_bytes(assets.PICTURE_SIDE, assets.PICTURE_SIDE, assets.image_rgb(bpy.data.images[image_name])))
            # Eight pictures: the images, then the last repeated.
            used = names + [names[-1] if names else None] * (MOST_PICTURES - len(names))
            if None in used:
                raise ValueError("the car's faces use no picture: give the materials an Image Texture")
            media = {k: collection.get("rc2k_sound_" + k) for k in SOUND_KEYS}
            media.update({k: collection.get("rc2k_picture_" + k) for k in ("service", "results")})
            pages = collection.get("rc2k_pictures_pages")
            media["pages"] = [p.strip() for p in pages.split(",")] if pages else None
            if media["pages"] is not None and len(media["pages"]) != 4:
                raise ValueError("rc2k_pictures_pages names %d pictures, the car choice has 4 pages" % len(media["pages"]))
            for key, value in media.items():
                for file in (value if isinstance(value, list) else [value]):
                    if file and not os.path.exists(os.path.join(folder, file)):
                        raise ValueError("the %s file %s is not in the mod's folder" % (key, file))
            icon, icon_mask = collection.get("rc2k_icon"), collection.get("rc2k_icon_mask")
            with open(os.path.join(folder, "cars", car_id + ".toml"), "w") as f:
                f.write(car_toml(car_id, name, int(collection.get("rc2k_base", 3)), "%s_body" % car_id,
                                 "%s_dent" % car_id if dent else None, "%s_hull" % car_id, used, wheels, eyes,
                                 icon, icon_mask, media))
            path = os.path.join(folder, "assets.toml")
            old = open(path).read() if os.path.exists(path) else ""
            with open(path, "w") as f:
                f.write(assets_text(old, car_id, list(files), names, [n for n in (icon, icon_mask) if n]))
            manifest = os.path.join(folder, "mod.toml")
            if not os.path.exists(manifest):
                mod_id = assets.clean_name(os.path.basename(folder))
                with open(manifest, "w") as f:
                    f.write('id = "%s"\nname = "%s"\nversion = "1.0.0"\nauthor = "unknown"\n' % (mod_id, name))
            self.report({"INFO"}, "car %s written to %s" % (car_id, folder))

    def menu(self, context):
        self.layout.operator(ExportCar.bl_idname, text="Rally Championship car (cars/<id>.toml)")

    def register():
        bpy.utils.register_class(ExportCar)
        bpy.types.TOPBAR_MT_file_export.append(menu)

    def unregister():
        bpy.types.TOPBAR_MT_file_export.remove(menu)
        bpy.utils.unregister_class(ExportCar)

if __name__ == "__main__" and "--self-test" in sys.argv:
    _self_test()
