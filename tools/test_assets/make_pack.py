"""Makes the test asset pack `rc2k_test_pack` (a crate, a traffic cone and a sign board on a post, and the pictures
checker, stripes and arrow) with Blender and the asset exporter, from nothing but this script:

    blender -b --python tools/test_assets/make_pack.py -- <folder to write the mod into> [<folder>/rc2k_test_pack]

The folder's name is the mod's id. The made `.ro3` and `.pcx` files are built output, kept in git so the mod works without Blender; run this again after changing it.
Every model asks to behave like the game's object kind 3, so a car that runs into one is stopped as by a tree.
"""

import bmesh
import bpy
import importlib.util
import math
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
SIDE = 256
# What a car's touch does with each model (the add-on's `rc2k_hit` and `rc2k_reach`): the crate shakes where
# any point of it is under the car, the cone is knocked away when the car is over its foot, the sign is a wall.
RECORDS = {
    "crate": {"rc2k_hit": "shakes", "rc2k_reach": "outline", "rc2k_sound": 4},
    "cone": {"rc2k_hit": "falls", "rc2k_reach": "centre", "rc2k_sound": 2},
    "sign": {"rc2k_hit": "solid", "rc2k_reach": "outline", "rc2k_sound": 1},
}

MOD_TOML = """id = "rc2k_test_pack"
name = "Test asset pack"
version = "1.0.0"
author = "rc2k"
description = "Three simple models (a crate, a traffic cone, a sign board on a post) and three pictures (a checker, stripes, an arrow) to try the asset packs with."
game = ">= 0.1"
"""


def load_exporter():
    path = os.path.join(HERE, "..", "blender", "rc2k_assets.py")
    spec = importlib.util.spec_from_file_location("rc2k_assets", path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    module.register()
    return module


def picture(name, colour_at):
    """A 256 x 256 image; `colour_at(x, y)` (y from the top) gives the pixel's (r, g, b) in 0..1."""
    image = bpy.data.images.new(name, SIDE, SIDE, alpha=False)
    pixels = []
    for row in range(SIDE):  # Blender stores the bottom row first
        y = SIDE - 1 - row
        for x in range(SIDE):
            r, g, b = colour_at(x, y)
            pixels += (r, g, b, 1.0)
    image.pixels = pixels
    image.pack()
    return image


def checker(x, y):
    dark = ((x // 32) + (y // 32)) % 2 == 0
    return (0.05, 0.05, 0.05) if dark else (1.0, 0.8, 0.0)


def stripes(x, y):
    return (0.9, 0.1, 0.05) if ((x + y) // 32) % 2 == 0 else (1.0, 1.0, 1.0)


def arrow(x, y):
    """A white arrow pointing up on blue: a shaft and a head."""
    shaft = 96 <= x < 160 and 120 <= y < 224
    head = 24 <= y < 128 and abs(x - 128) <= (y - 24) * 0.8
    return (1.0, 1.0, 1.0) if shaft or head else (0.05, 0.2, 0.8)


def material(name, image):
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    tree = mat.node_tree
    node = tree.nodes.new("ShaderNodeTexImage")
    node.image = image
    tree.links.new(node.outputs["Color"], tree.nodes["Principled BSDF"].inputs["Base Color"])
    return mat


def box(bm, centre, size, material_index):
    """A box (metres, Blender axes) whose faces are cut into squares at most half a metre wide, so it has points
    along its sides where a car meets it."""
    cx, cy, cz = centre
    sx, sy, sz = size
    result = bmesh.ops.create_cube(bm, size=1.0)
    verts = result["verts"]
    bmesh.ops.scale(bm, vec=(sx, sy, sz), verts=verts)
    bmesh.ops.translate(bm, vec=(cx, cy, cz), verts=verts)
    faces = {f for v in verts for f in v.link_faces}
    for f in faces:
        f.material_index = material_index
    edges = list({e for f in faces for e in f.edges})
    cuts = max(1, int(max(sx, sy, sz) / 0.5) - 1)
    bmesh.ops.subdivide_edges(bm, edges=edges, cuts=cuts, use_grid_fill=True)


def build(name, fill):
    mesh = bpy.data.meshes.new(name)
    bm = bmesh.new()
    fill(bm)
    bm.to_mesh(mesh)
    bm.free()
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.scene.collection.objects.link(obj)
    return obj


def unwrap(obj):
    """Box-projected UVs, each face's picture as large as the face is wide."""
    bpy.ops.object.select_all(action="DESELECT")
    obj.select_set(True)
    bpy.context.view_layer.objects.active = obj
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.cube_project(cube_size=1.0, scale_to_bounds=True)
    bpy.ops.object.mode_set(mode="OBJECT")


def make_crate(mat):
    def fill(bm):
        box(bm, (0, 0, 0.6), (1.2, 1.2, 1.2), 0)
    obj = build("crate", fill)
    obj.data.materials.append(mat)
    obj["rc2k_title"] = "Test crate"
    return obj


def make_cone(mat):
    def fill(bm):
        bmesh.ops.create_cone(bm, cap_ends=True, segments=12, radius1=0.35, radius2=0.04, depth=0.8)
        bmesh.ops.translate(bm, vec=(0, 0, 0.4), verts=bm.verts[:])
        for f in bm.faces:
            f.material_index = 0
        bmesh.ops.subdivide_edges(bm, edges=bm.edges[:], cuts=1, use_grid_fill=True)
        # the plate the cone stands on
        box(bm, (0, 0, 0.02), (0.8, 0.8, 0.04), 0)
    obj = build("cone", fill)
    obj.data.materials.append(mat)
    obj["rc2k_title"] = "Test traffic cone"
    return obj


def make_sign(post_mat, board_mat):
    def fill(bm):
        box(bm, (0, 0, 1.1), (0.12, 0.12, 2.2), 0)
        box(bm, (0, 0, 1.7), (1.2, 0.08, 0.9), 1)
    obj = build("sign", fill)
    obj.data.materials.append(post_mat)
    obj.data.materials.append(board_mat)
    obj["rc2k_title"] = "Test sign board"
    return obj


def main():
    args = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    if not args:
        sys.exit("usage: blender -b --python make_pack.py -- <mod folder>")
    folder = os.path.abspath(args[0])
    os.makedirs(folder, exist_ok=True)
    with open(os.path.join(folder, "mod.toml"), "w") as f:
        f.write(MOD_TOML)
    load_exporter()
    for obj in list(bpy.data.objects):
        bpy.data.objects.remove(obj)
    images = {"checker": picture("checker", checker), "stripes": picture("stripes", stripes),
              "arrow": picture("arrow", arrow)}
    mats = {n: material(n, i) for n, i in images.items()}
    objects = [make_crate(mats["checker"]), make_cone(mats["stripes"]), make_sign(mats["stripes"], mats["arrow"])]
    for obj in objects:
        for key, value in RECORDS[obj.name].items():
            obj[key] = value
        unwrap(obj)
    bpy.ops.object.select_all(action="DESELECT")
    for obj in objects:
        obj.select_set(True)
    listing = os.path.join(folder, "assets.toml")
    bpy.ops.export_scene.rc2k_assets(filepath=listing)
    # The stripes say what a car drives on where they are laid (the exporter does not write it).
    with open(listing) as f:
        text = f.read()
    text = text.replace('name = "stripes"\ntitle = "stripes"\n', 'name = "stripes"\ntitle = "stripes"\nsurface = "gravel"\n')
    with open(listing, "w") as f:
        f.write(text)


main()
