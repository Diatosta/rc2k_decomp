"""Makes the test asset pack `rc2k_test_pack` (a crate, a traffic cone and a sign board on a post, and the pictures
checker, stripes and arrow) and its Blender file, from nothing but this script:

    blender -b --factory-startup --python tools/test_assets/make_pack.py -- <folder>/rc2k_test_pack [<file>.blend]

It saves the pack as the sample Blender file (by default `tools/blender/samples/rc2k_test_pack.blend`), which is what a
modder opens: the models laid out as the exporter wants them, with a Text block that says what each property does.
Then it exports them with the add-on into the folder. The folder's name is the mod's id. The made `.ro3` and `.pcx`
files are built output, kept in git so the mod works without Blender; run this again after changing it.
Every model asks to behave like the game's object kind 3, so a car that runs into one is stopped as by a tree.
"""

import bmesh
import bpy
import importlib.util
import math
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import sample_blend  # noqa: E402

SIDE = 256
PACK_ID = "rc2k_test_pack"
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


README = """The sample asset pack rc2k_test_pack: a crate, a traffic cone, a sign board
======================================================================

This file is the source of the sample mod's models and pictures. Open it, change it, and export
it with File > Export > Rally Championship asset pack, naming the file assets.toml inside the
mod's folder (mods/rc2k_test_pack). Exported unchanged it writes the mod's files exactly as they
are: models/crate.ro3, cone.ro3, sign.ro3, pictures/checker.pcx, stripes.pcx, arrow.pcx and
assets.toml. With nothing selected the exporter takes the active collection's meshes; select
some to export only those.

AXES: metres, up is Z (the game's y), the ground is z = 0. A model's front faces -Y (what
Blender's Front view shows is what an eye looking along the game's z sees of an object with no
turn), and as you face it its right is +X: the sign's arrow points right, its post at its left
end. A model is its mesh's own points: where the object stands in this file (side by side here)
is not exported.

ONE MESH, ONE MODEL: the object's name is the model's name (crate, cone, sign: lower case
letters, digits, - and _). At most 4096 points and faces, faces of 3 to 64 corners.

PICTURES: each face's material has an Image Texture node feeding Base Color; the image's name is
the picture's name (checker, stripes, arrow; 256 x 256, packed in this file). UVs give the place.
The picture's properties are the custom properties of the material that wears it
(Properties editor > Material > Custom Properties):
  rc2k_surface   what a car drives on where the picture is laid ("gravel" on the material
                 stripes), or four names separated by commas for the picture's quarters
  rc2k_draw      how it is drawn as a face's second picture: blended, shadow or added
  rc2k_title     the name the texture browser shows
  rc2k_picture   export the material's picture even when no model wears it

THE OBJECTS' CUSTOM PROPERTIES (Properties editor > Object > Custom Properties):
  rc2k_title     the name the stage editor lists the model by ("Test crate")
  rc2k_group     the tab of the editor's Objects window it is listed in
  rc2k_hit       what a car's touch does: none, solid, shakes, falls, rises, touches, flashes
                 (crate: shakes, cone: falls, sign: solid)
  rc2k_reach     centre (only where it stands is tried against the car) or outline (every point)
  rc2k_sound     the sound of a touch, 0 to 11
  rc2k_fades_at  the distance it is drawn to (0: always)
  rc2k_behaves_like  the game's object kind whose record it starts from (below 800)

Wiki: Adding models and pictures. This file was made by tools/test_assets/make_pack.py.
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
    """A white arrow pointing right on blue: a shaft and a head (it points left when mirrored)."""
    shaft = 32 <= x < 136 and 96 <= y < 160
    head = 128 <= x < 232 and abs(y - 128) <= (232 - x) * 0.8
    return (1.0, 1.0, 1.0) if shaft or head else (0.05, 0.2, 0.8)


def material(name, image):
    mat = bpy.data.materials.new(name)
    # The game draws a face from its front side only: the same in Blender's view.
    mat.use_backface_culling = True
    if bpy.app.version < (5, 0, 0):  # from 5.0 a material has its node tree (the property is deprecated)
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
    bpy.data.collections[PACK_ID].objects.link(obj)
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


def lay_board(obj, material_index):
    """The whole picture across the front (-Y) and the back (+Y) of the faces of `material_index`, its top up and
    its right on the right as you face either side."""
    mesh = obj.data
    points = [mesh.vertices[v].co for p in mesh.polygons if p.material_index == material_index for v in p.vertices]
    low = [min(c[k] for c in points) for k in range(3)]
    high = [max(c[k] for c in points) for k in range(3)]
    uv = mesh.uv_layers.active
    for poly in mesh.polygons:
        if poly.material_index != material_index or abs(poly.normal.y) < 0.99:
            continue
        for loop in poly.loop_indices:
            co = mesh.vertices[mesh.loops[loop].vertex_index].co
            across = (co.x - low[0]) / (high[0] - low[0])
            uv.data[loop].uv = (across if poly.normal.y < 0 else 1.0 - across, (co.z - low[2]) / (high[2] - low[2]))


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
    """A board on a post at its left end (as you face its front, the -Y side), its arrow pointing right (+X): the
    way round the game shows it."""
    def fill(bm):
        box(bm, (-0.5, 0.1, 1.1), (0.12, 0.12, 2.2), 0)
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
    blend = os.path.abspath(args[1]) if len(args) > 1 else os.path.join(HERE, "..", "blender", "samples", PACK_ID + ".blend")
    os.makedirs(folder, exist_ok=True)
    with open(os.path.join(folder, "mod.toml"), "w") as f:
        f.write(MOD_TOML)
    load_exporter()
    for obj in list(bpy.data.objects):
        bpy.data.objects.remove(obj)
    for old in list(bpy.data.collections):
        bpy.data.collections.remove(old)
    bpy.context.scene.collection.children.link(bpy.data.collections.new(PACK_ID))
    bpy.context.view_layer.active_layer_collection = bpy.context.view_layer.layer_collection.children[PACK_ID]
    images = {"checker": picture("checker", checker), "stripes": picture("stripes", stripes),
              "arrow": picture("arrow", arrow)}
    mats = {n: material(n, i) for n, i in images.items()}
    objects = [make_crate(mats["checker"]), make_cone(mats["stripes"]), make_sign(mats["stripes"], mats["arrow"])]
    for obj in objects:
        for key, value in RECORDS[obj.name].items():
            obj[key] = value
        unwrap(obj)
    lay_board(objects[2], 1)
    # Stripes laid on a face drive as gravel (the picture's `surface`).
    mats["stripes"]["rc2k_surface"] = "gravel"
    # Side by side to look at: the exporter takes a mesh's own points, not where the object stands.
    for n, obj in enumerate(objects):
        obj.location.x = 2.0 * (n - 1)
    text = sample_blend.readme("README", README)
    sample_blend.show(text, (0.0, 0.0, 0.8), 7.5, objects[0], "OBJECT")
    os.makedirs(os.path.dirname(blend), exist_ok=True)
    sample_blend.save(blend)
    # The export as a modder does it: nothing selected, so the active collection's meshes.
    bpy.ops.export_scene.rc2k_assets(filepath=os.path.join(folder, "assets.toml"))

main()
