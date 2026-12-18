"""Makes the test car mod `rc2k_test_car`: a clearly made-up boxy car (body, cabin, windows, four wheels, bumpers,
bonnet, spoiler, lamps, mirrors, a hull and a dented shape) with Blender and the car exporter, from nothing but
this script:

    blender -b --python tools/test_assets/make_car.py -- <folder to write the mod into> [<folder>/rc2k_test_car]

The script also runs make_car_icon.py (the HUD icon) and make_car_media.py (the car's sounds and menu pictures) on the
folder and gives the exporter their names as the collection's properties, so the folder it writes is the repository's
`mods/rc2k_test_car`. The folder's name is the mod's id. The made `.ro3`, `.pcx`, `.png` and `.wav` files are built output.
"""

import bmesh
import bpy
import importlib.util
import math
import os
import runpy
import sys
from mathutils import Matrix

HERE = os.path.dirname(os.path.abspath(__file__))
SIDE = 256
CAR_ID = "rc2k_test_car"

MOD_TOML = """id = "rc2k_test_car"
name = "Test car"
version = "1.0.0"
author = "rc2k"
description = "A made-up boxy car with a model of its own (Blender script tools/test_assets/make_car.py): try it in the car choice."
game = ">= 0.1"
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
    node = mat.node_tree.nodes.new("ShaderNodeTexImage")
    node.image = image
    mat.node_tree.links.new(node.outputs["Color"], mat.node_tree.nodes["Principled BSDF"].inputs["Base Color"])
    return mat


def box(bm, centre, size):
    result = bmesh.ops.create_cube(bm, size=1.0)
    verts = result["verts"]
    bmesh.ops.scale(bm, vec=size, verts=verts)
    bmesh.ops.translate(bm, vec=centre, verts=verts)


def wheel(bm, centre):
    result = bmesh.ops.create_cone(bm, cap_ends=True, segments=12, radius1=0.3, radius2=0.3, depth=0.22)
    verts = result["verts"]
    bmesh.ops.rotate(bm, cent=(0, 0, 0), matrix=Matrix.Rotation(math.radians(90), 3, "Y"), verts=verts)
    bmesh.ops.translate(bm, vec=centre, verts=verts)


def build(name, fill, mat):
    mesh = bpy.data.meshes.new(name)
    bm = bmesh.new()
    fill(bm)
    bm.to_mesh(mesh)
    bm.free()
    mesh.materials.append(mat)
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.scene.collection.objects.link(obj)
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
    os.makedirs(os.path.join(folder, "cars"), exist_ok=True)
    with open(os.path.join(folder, "mod.toml"), "w") as f:
        f.write(MOD_TOML)
    load_exporter()
    for obj in list(bpy.data.objects):
        bpy.data.objects.remove(obj)
    skin = material("paint", picture("paint", paint))
    rubber = material("tyre", picture("tyre", tyre))
    # Blender's axes: the car's front is -Y, its right +X, the ground z = 0. Length 4 m, width 1.7 m.
    parts = [
        ("body", skin, lambda bm: box(bm, (0, 0, 0.55), (1.6, 3.6, 0.5))),
        ("interior", rubber, lambda bm: box(bm, (0, 0.2, 0.85), (1.3, 1.6, 0.3))),
        ("windows", skin, lambda bm: box(bm, (0, -0.5, 1.0), (1.4, 0.05, 0.35))),
        ("wheel_fl", rubber, lambda bm: wheel(bm, (-0.8, -1.3, 0.3))),
        ("wheel_fr", rubber, lambda bm: wheel(bm, (0.8, -1.3, 0.3))),
        ("wheel_rl", rubber, lambda bm: wheel(bm, (-0.8, 1.3, 0.3))),
        ("wheel_rr", rubber, lambda bm: wheel(bm, (0.8, 1.3, 0.3))),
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
        obj = build(name, fill, mat)
        unwrap(obj)
        objects[name] = obj
    # The crumpled shape: both ends pushed in and down.
    body = objects["body"]
    body.shape_key_add(name="Basis")
    dent = body.shape_key_add(name="dent")
    for point, v in zip(dent.data, body.data.vertices):
        if v.co.y < -1.0:
            point.co = (v.co.x * 0.5, v.co.y + 0.8, v.co.z - 0.3)
        elif v.co.y > 1.0:
            point.co = (v.co.x * 0.5, v.co.y - 0.8, v.co.z - 0.3)
    bpy.context.scene.collection["rc2k_name"] = "Box Racer"
    bpy.context.scene.collection["rc2k_base"] = 3
    # The HUD icon and the car's own sounds and menu pictures: files made by make_car_icon.py and make_car_media.py,
    # named by the collection's properties for the exporter.
    run_script("make_car_media.py", folder)
    collection = bpy.context.scene.collection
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
    bpy.ops.object.select_all(action="DESELECT")
    for obj in objects.values():
        obj.select_set(True)
    bpy.ops.export_scene.rc2k_car(filepath=os.path.join(folder, "cars", CAR_ID + ".toml"))
    # The icon's pictures (the exporter listed them in assets.toml).
    run_script("make_car_icon.py", folder)


main()
