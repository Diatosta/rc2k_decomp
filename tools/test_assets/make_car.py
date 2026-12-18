"""Makes the test car mod `rc2k_test_car` and its Blender file: a clearly made-up boxy car (body, cabin, windows, four
wheels, bumpers, bonnet, spoiler, lamps, mirrors, a hull and a dented shape), from nothing but this script:

    blender -b --factory-startup --python tools/test_assets/make_car.py -- <folder>/rc2k_test_car [<file>.blend]

It saves the car as the sample Blender file (by default `tools/blender/samples/rc2k_test_car.blend`), which is what a
modder opens: the car laid out as the exporter wants it, with a Text block that says what each part is. Then it
exports that car with the add-on into the folder. It also runs make_car_icon.py (the HUD icon) and make_car_media.py
(the car's sounds and menu pictures) on the folder and gives the exporter their names as the collection's properties,
so the folder it writes is the repository's `mods/rc2k_test_car`. The folder's name is the mod's id. The made
`.ro3`, `.pcx`, `.png` and `.wav` files are built output.
"""

import bmesh
import bpy
import importlib.util
import math
import os
import runpy
import sys
from mathutils import Matrix, Vector

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import sample_blend  # noqa: E402

SIDE = 256
CAR_ID = "rc2k_test_car"

MOD_TOML = """id = "rc2k_test_car"
name = "Test car"
version = "1.0.0"
author = "rc2k"
description = "A made-up boxy car with a model of its own (Blender script tools/test_assets/make_car.py): try it in the car choice."
game = ">= 0.1"
"""


README = """Box Racer: the sample car of the mod rc2k_test_car
=================================================

This file is the source of the sample mod's car. Open it, change it, and export it with
File > Export > Rally Championship car, naming the file cars/rc2k_test_car.toml inside the
mod's folder (mods/rc2k_test_car). Exported unchanged it writes the mod's files exactly as they
are: models/, the car's pictures, cars/rc2k_test_car.toml and assets.toml.
To make your own car, save this file under another name, keep the names and properties below,
and export into your own mod's folder as cars/<your id>.toml.

AXES: metres. The ground is z = 0, the car's front looks towards -Y, its left side is +X (its right -X), up is Z.

THE MESHES (the collection rc2k_test_car). A mesh's name begins with its role; anything after it
is fine (wheel_fl.001), and a mesh named none of these is part of the body.
  body            the shell. Its shape key "dent" is the car crumpled (the same points and faces,
                  moved: a few named pushes at the nose, the bonnet edge, a side and a rear corner); the
                  game blends towards it by the damage.
                  To make one: Object Data > Shape Keys, + (Basis), + again and rename it exactly
                  "dent", edit its points in Edit Mode (move only, add or delete none), and leave
                  its Value at 0: the exporter reads the shape itself, the value is only the view.
  interior        seats, dashboard: drawn only near the car and from inside
  windows         the glass, drawn see-through; keep the driver's eye outside it
  wheel_fl, wheel_fr, wheel_rl, wheel_rr
                  front/rear, left/right (left is +X); each centred on its axle. The exporter
                  measures the track, the axles and the wheels' height from them. All four needed.
  front_bumper, bonnet, rear_bumper, spoiler, lamps, mirror_a, mirror_b
                  the parts that come off in a crash (each optional)
  hull            what the car hits walls with: 2 to 55 points, none lower than 0.14 m (drawn
                  here as wire; the game does not draw it)

PICTURES: each face's material has an Image Texture node feeding Base Color (the images
"paint" and "tyre", 256 x 256, packed in this file). At most 8 images; UVs give the place.

THE COLLECTION'S CUSTOM PROPERTIES (Properties editor > Collection > Custom Properties):
  rc2k_name               "Box Racer"  the name in the menus (up to 21 characters)
  rc2k_base               3            the game's car whose sounds, lights and pages it takes
  rc2k_driver_eye         the driver's eye (x sideways, y up, z forward, metres)
  rc2k_interior_eye       the interior view's eye
  rc2k_icon, rc2k_icon_mask              the HUD icon's pictures (in assets.toml)
  rc2k_sound_revs, rc2k_sound_throttle, rc2k_sound_announcer   WAV files of the mod
  rc2k_picture_service, rc2k_pictures_pages, rc2k_picture_results  menu pictures of the mod
The sounds and menu pictures are files of the mod's folder (media/), not of this file: the
exporter checks they are there, so export into the mod's folder or a copy of it.

Wiki: Making a car, Car files. This file was made by tools/test_assets/make_car.py.
"""


def load_exporter():
    path = os.path.join(HERE, "..", "blender", "rc2k_car.py")
    spec = importlib.util.spec_from_file_location("rc2k_car", path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    module.register()
    return module


def run_script(name, folder):
    """Runs one of the test asset scripts beside this one on the mod's folder."""
    saved = sys.argv
    sys.argv = [name, folder]
    try:
        runpy.run_path(os.path.join(HERE, name), run_name="__main__")
    finally:
        sys.argv = saved


def picture(name, colour_at):
    image = bpy.data.images.new(name, SIDE, SIDE, alpha=False)
    pixels = []
    for row in range(SIDE):
        y = SIDE - 1 - row
        for x in range(SIDE):
            r, g, b = colour_at(x, y)
            pixels += (r, g, b, 1.0)
    image.pixels = pixels
    image.pack()
    return image


def paint(x, y):
    """Bright orange with a white stripe along the middle of the picture."""
    return (1.0, 1.0, 1.0) if 112 <= y < 144 else (0.95, 0.35, 0.05)


def tyre(x, y):
    return (0.9, 0.9, 0.9) if (x // 16) % 2 == 0 else (0.08, 0.08, 0.08)


def material(name, image):
    mat = bpy.data.materials.new(name)
    if bpy.app.version < (5, 0, 0):  # from 5.0 a material has its node tree (the property is deprecated)
        mat.use_nodes = True
    # The game draws a face from its front side only: the same in Blender's view.
    mat.use_backface_culling = True
    node = mat.node_tree.nodes.new("ShaderNodeTexImage")
    node.image = image
    mat.node_tree.links.new(node.outputs["Color"], mat.node_tree.nodes["Principled BSDF"].inputs["Base Color"])
    return mat


def box(bm, centre, size):
    result = bmesh.ops.create_cube(bm, size=1.0)
    verts = result["verts"]
    bmesh.ops.scale(bm, vec=size, verts=verts)
    bmesh.ops.translate(bm, vec=centre, verts=verts)


def shell(bm, centre, size, cuts):
    """A box cut into a grid on each face (`cuts` new edges along each edge), so that the dent has points to bend."""
    box(bm, centre, size)
    bmesh.ops.subdivide_edges(bm, edges=bm.edges[:], cuts=cuts, use_grid_fill=True)


def wheel(bm, centre):
    result = bmesh.ops.create_cone(bm, cap_ends=True, segments=12, radius1=0.3, radius2=0.3, depth=0.22)
    verts = result["verts"]
    bmesh.ops.rotate(bm, cent=(0, 0, 0), matrix=Matrix.Rotation(math.radians(90), 3, "Y"), verts=verts)
    bmesh.ops.translate(bm, vec=centre, verts=verts)


def build(name, fill, mat, collection):
    mesh = bpy.data.meshes.new(name)
    bm = bmesh.new()
    fill(bm)
    bm.to_mesh(mesh)
    bm.free()
    mesh.materials.append(mat)
    obj = bpy.data.objects.new(name, mesh)
    collection.objects.link(obj)
    return obj


def unwrap(obj):
    bpy.ops.object.select_all(action="DESELECT")
    obj.select_set(True)
    bpy.context.view_layer.objects.active = obj
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.cube_project(cube_size=1.0, scale_to_bounds=True)
    bpy.ops.object.mode_set(mode="OBJECT")


def main():
    args = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    if not args:
        sys.exit("usage: blender -b --python make_car.py -- <mod folder>")
    folder = os.path.abspath(args[0])
    blend = os.path.abspath(args[1]) if len(args) > 1 else os.path.join(HERE, "..", "blender", "samples", CAR_ID + ".blend")
    os.makedirs(os.path.join(folder, "cars"), exist_ok=True)
    with open(os.path.join(folder, "mod.toml"), "w") as f:
        f.write(MOD_TOML)
    load_exporter()
    for obj in list(bpy.data.objects):
        bpy.data.objects.remove(obj)
    for old in list(bpy.data.collections):
        bpy.data.collections.remove(old)
    # The car's collection: its meshes, and its custom properties for the exporter.
    collection = bpy.data.collections.new(CAR_ID)
    bpy.context.scene.collection.children.link(collection)
    bpy.context.view_layer.active_layer_collection = bpy.context.view_layer.layer_collection.children[CAR_ID]
    skin = material("paint", picture("paint", paint))
    rubber = material("tyre", picture("tyre", tyre))
    # Blender's axes: the car's front is -Y, its left +X (its right -X), the ground z = 0. Length 4 m, width 1.7 m.
    parts = [
        ("body", skin, lambda bm: shell(bm, (0, 0, 0.55), (1.6, 3.6, 0.5), 5)),
        ("interior", rubber, lambda bm: box(bm, (0, 0.2, 0.85), (1.3, 1.6, 0.3))),
        ("windows", skin, lambda bm: box(bm, (0, -0.5, 1.0), (1.4, 0.05, 0.35))),
        ("wheel_fl", rubber, lambda bm: wheel(bm, (0.8, -1.3, 0.3))),
        ("wheel_fr", rubber, lambda bm: wheel(bm, (-0.8, -1.3, 0.3))),
        ("wheel_rl", rubber, lambda bm: wheel(bm, (0.8, 1.3, 0.3))),
        ("wheel_rr", rubber, lambda bm: wheel(bm, (-0.8, 1.3, 0.3))),
        ("front_bumper", skin, lambda bm: box(bm, (0, -1.95, 0.45), (1.7, 0.3, 0.3))),
        ("bonnet", skin, lambda bm: box(bm, (0, -1.1, 0.85), (1.5, 1.2, 0.15))),
        ("rear_bumper", skin, lambda bm: box(bm, (0, 1.95, 0.45), (1.7, 0.3, 0.3))),
        ("spoiler", rubber, lambda bm: box(bm, (0, 1.75, 0.88), (1.5, 0.3, 0.08))),
        ("lamps", skin, lambda bm: box(bm, (0, -1.85, 0.7), (1.5, 0.1, 0.12))),
        ("mirror_a", skin, lambda bm: box(bm, (-0.85, -0.35, 0.95), (0.12, 0.1, 0.1))),
        ("mirror_b", skin, lambda bm: box(bm, (0.85, -0.35, 0.95), (0.12, 0.1, 0.1))),
        ("hull", skin, lambda bm: box(bm, (0, 0, 0.6), (1.7, 4.0, 0.7))),
    ]
    objects = {}
    for name, mat, fill in parts:
        obj = build(name, fill, mat, collection)
        unwrap(obj)
        objects[name] = obj
    # The crumpled shape: the same points moved, each by a named push. A push moves the points within `radius` metres
    # of `centre` by `move` (x, y, z in metres), the most at the centre and less towards the edge. The car's front
    # is -Y and its left +X, so the pushes go back along +Y at the front and forwards along -Y at the rear.
    pushes = [
        # name,                 centre,              radius, move
        ("front left corner", (0.8, -1.8, 0.55), 0.7, (-0.12, 0.20, -0.03)),  # a hit on the left of the nose
        ("front right corner", (-0.8, -1.8, 0.55), 0.6, (0.06, 0.14, -0.02)),  # a lighter touch on the right
        ("bonnet edge", (0.1, -1.8, 0.8), 0.6, (0.0, 0.10, -0.12)),  # the bonnet's front edge folds down
        ("left side", (0.8, -0.2, 0.55), 0.6, (-0.10, 0.0, 0.0)),  # a scrape along the left door
        ("rear right corner", (-0.8, 1.8, 0.55), 0.65, (0.10, -0.20, -0.04)),  # a crushed rear corner
    ]
    body = objects["body"]
    body.shape_key_add(name="Basis")
    dent = body.shape_key_add(name="dent")
    # Value 0: Blender shows the car whole (as the game draws it); the key is the crumpled shape at value 1.
    dent.value = 0.0
    for point, v in zip(dent.data, body.data.vertices):
        moved = Vector(v.co)
        for _, centre, radius, move in pushes:
            distance = (v.co - Vector(centre)).length
            if distance < radius:
                share = 1.0 - (distance / radius) ** 2
                moved += Vector(move) * share
        point.co = moved
    # The hull is only points the car hits with: drawn as wire, so the car shows through it.
    objects["hull"].display_type = "WIRE"
    collection["rc2k_name"] = "Box Racer"
    collection["rc2k_base"] = 3
    # The HUD icon and the car's own sounds and menu pictures: files made by make_car_icon.py and make_car_media.py,
    # named by the collection's properties for the exporter.
    run_script("make_car_media.py", folder)
    # The driver's eye behind the windscreen, not inside the glass: glass drawn around the eye covers the whole view.
    collection["rc2k_driver_eye"] = (0.0, 1.1, 0.0)
    collection["rc2k_interior_eye"] = (0.0, 1.1, 0.0)
    collection["rc2k_icon"] = "box_icon"
    collection["rc2k_icon_mask"] = "box_icon_mask"
    collection["rc2k_sound_revs"] = "media/box_revs.wav"
    collection["rc2k_sound_throttle"] = "media/box_throttle.wav"
    collection["rc2k_sound_announcer"] = "media/box_name.wav"
    collection["rc2k_picture_service"] = "media/box_service.png"
    collection["rc2k_pictures_pages"] = ",".join("media/box_page%d.png" % n for n in range(1, 5))
    collection["rc2k_picture_results"] = "media/box_small.pcx"
    text = sample_blend.readme("README", README)
    sample_blend.show(text, (0.0, 0.0, 0.6), 7.5, objects["body"], "COLLECTION")
    os.makedirs(os.path.dirname(blend), exist_ok=True)
    sample_blend.save(blend)
    # The export as a modder does it: nothing selected, so the active collection's meshes.
    bpy.ops.export_scene.rc2k_car(filepath=os.path.join(folder, "cars", CAR_ID + ".toml"))
    # The icon's pictures (the exporter listed them in assets.toml).
    run_script("make_car_icon.py", folder)


main()
