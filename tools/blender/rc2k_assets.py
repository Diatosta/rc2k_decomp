"""Blender add-on: exports meshes and their images as an asset pack for the game (see the wiki page
"Adding models and pictures"): File > Export > Rally Championship asset pack.

For the pack's folder it writes `models/<name>.ro3` for each selected mesh object, `pictures/<name>.pcx`
(256 x 256, 24 bit) for each image the meshes' materials use, `assets.toml` and, when the folder has none,
`mod.toml`. Run without Blender (`python3 rc2k_assets.py --self-test`) it checks the file writers.

How a mesh becomes a model:
- Metres, Blender's z up becomes the game's y up (x, z, -y); faces keep their winding (counter-clockwise from
  outside). Faces of more than 64 corners, or models of more than 4096 points or faces, are refused.
- A face's picture is the Image Texture node of its material (the node linked to Base Color, else the first
  one). A face without one is drawn with no picture. The model lists the images it uses, in order; each face names
  its image's place in that list (`0x18000 + place`), and the game puts the picture's number in at load.
- Texture coordinates are the UV map's, in pixels of the 256 x 256 picture (v from the top).
- Normals are the faces' (flat shading), which is how the game lights its scenery.
- What a car hits is the model's points. The object's custom property `rc2k_behaves_like` (a number of one of
  the game's object kinds, below 800) says which kind's record the model takes; without it a car passes through.
  Over that record the properties `rc2k_hit` ("none", "solid", "shakes", "falls", "rises", "touches" or
  "flashes"), `rc2k_reach` ("centre": only the place the object stands on is tried against the car, "outline":
  every point of the model), `rc2k_sound` (0 to 11) and `rc2k_fades_at` (the distance it is drawn to, 0 for
  always) set what a car's touch does by name. A response needs its reach: `shakes` and `solid` have both,
  `falls`, `rises` and `touches` only the centre.
  `rc2k_title` is the name the editor lists it by.
"""

import os
import struct
import sys

PICTURE_SIDE = 256
MOST_PARTS = 0x1000
MOST_CORNERS = 64
PICTURE_FLAG = 0x10000
LOCAL_FLAG = 0x8000
UNIT = 65536.0
HEADER_BYTES = 0x2C


def fixed(value):
    return int(round(value * UNIT))


def build_ro3(points, faces):
    """The bytes of a model file. `points`: (x, y, z) in metres, game axes. `faces`: dicts with `corners`, a list
    of (point number, u, v) (u and v in pixels of the picture), `place` (a place in the model's list of pictures,
    or None) and `normal` (x, y, z)."""
    if len(points) > MOST_PARTS or len(faces) > MOST_PARTS:
        raise ValueError("a model has at most %d points and %d faces" % (MOST_PARTS, MOST_PARTS))
    out = bytearray(HEADER_BYTES)
    struct.pack_into("<4I", out, 0, 1, len(points), len(faces), len(faces))
    for x, y, z in points:
        out += struct.pack("<3i", fixed(x), fixed(y), fixed(z))
    for n, face in enumerate(faces):
        corners = face["corners"]
        if not 3 <= len(corners) <= MOST_CORNERS:
            raise ValueError("a face has %d corners (3 to %d)" % (len(corners), MOST_CORNERS))
        place = face["place"]
        texture = 0 if place is None else PICTURE_FLAG | LOCAL_FLAG | place
        out += struct.pack("<4I", len(corners), texture, 0, n)
        for point, u, v in corners:
            out += struct.pack("<4i", point, fixed(u), fixed(v), n)
    for face in faces:
        out += struct.pack("<3f", *face["normal"])
    return bytes(out)


def pcx_bytes(width, height, rgb):
    """A 24-bit PCX (run-length coded, three planes a row). `rgb`: width * height * 3 bytes, top row first."""
    out = bytearray(128)
    struct.pack_into("<4B4H2H", out, 0, 10, 5, 1, 8, 0, 0, width - 1, height - 1, 72, 72)
    struct.pack_into("<BHH", out, 65, 3, width + (width & 1), 1)
    out[64] = 0
    stride = width + (width & 1)
    for y in range(height):
        row = rgb[y * width * 3:(y + 1) * width * 3]
        for plane in range(3):
            line = bytes(row[plane::3]) + b"\0" * (stride - width)
            i = 0
            while i < len(line):
                run = 1
                while i + run < len(line) and line[i + run] == line[i] and run < 63:
                    run += 1
                if run > 1 or line[i] >= 0xC0:
                    out.append(0xC0 | run)
                out.append(line[i])
                i += run
    return bytes(out)


def assets_toml(models, pictures):
    """`assets.toml`: `models` are (name, title, picture names, behaves_like, record properties), the
    properties a dict of `hit`, `reach`, `sound`, `fades_at` (each present when set); `pictures` are names."""
    text = ""
    for name, title, used, like, props in models:
        text += '[[model]]\nname = "%s"\n' % name
        # The title is the name the editor lists the model by; without one it is the name.
        if title and title != name:
            text += 'title = "%s"\n' % title.replace('"', "'")
        if used:
            text += "pictures = [%s]\n" % ", ".join('"%s"' % u for u in used)
        if like is not None:
            text += "behaves_like = %d\n" % like
        for key in ("hit", "reach"):
            if props.get(key):
                text += '%s = "%s"\n' % (key, props[key])
        for key in ("sound", "fades_at"):
            if props.get(key) is not None:
                text += "%s = %d\n" % (key, props[key])
        text += "\n"
    for name in pictures:
        text += '[[picture]]\nname = "%s"\n\n' % name
    return text


def clean_name(text):
    """A name the game takes: lower case letters, digits, `-` and `_`."""
    name = "".join(c if c.isalnum() and c.isascii() else "_" for c in text.lower()).strip("_")
    return name[:48] or "model"


def _self_test():
    data = build_ro3(
        [(0, 0, 0), (1, 0, 0), (0, 1, 0)],
        [{"corners": [(0, 0, 0), (1, 256, 0), (2, 0, 256)], "place": 0, "normal": (0, 0, 1)}],
    )
    n, f, nm = struct.unpack_from("<3I", data, 4)
    assert (n, f, nm) == (3, 1, 1)
    corners, texture, third, normal = struct.unpack_from("<4I", data, HEADER_BYTES + 36)
    assert (corners, texture, normal) == (3, 0x18000, 0), (corners, texture, normal)
    assert len(data) == HEADER_BYTES + 36 + 16 + 48 + 12
    pcx = pcx_bytes(2, 2, bytes([255, 0, 0] * 4))
    assert pcx[0] == 10 and pcx[3] == 8 and pcx[65] == 3
    assert clean_name("My Post.001") == "my_post_001"
    print("self-test ok")


try:
    import bpy  # noqa: F401
except ImportError:
    bpy = None

bl_info = {
    "name": "Rally Championship asset pack",
    "category": "Import-Export",
    "blender": (3, 0, 0),
    "version": (1, 0, 0),
    "description": "Exports meshes and images as models and pictures for the game's mods",
}

if bpy:
    from bpy_extras.io_utils import ExportHelper

    def material_image(material):
        if not material or not material.use_nodes:
            return None
        nodes = [n for n in material.node_tree.nodes if n.type == "TEX_IMAGE" and n.image]
        for node in nodes:
            if any(l.to_socket.name == "Base Color" for l in node.outputs[0].links):
                return node.image
        return nodes[0].image if nodes else None

    def image_rgb(image):
        """The image as 256 x 256 bytes of RGB, top row first (nearest pixel of the image for each)."""
        width, height = image.size
        if not width or not height:
            raise ValueError("the image %s has no pixels" % image.name)
        px = image.pixels[:]
        rgb = bytearray()
        for y in range(PICTURE_SIDE):
            row = height - 1 - y * height // PICTURE_SIDE
            for x in range(PICTURE_SIDE):
                at = (row * width + x * width // PICTURE_SIDE) * 4
                rgb += bytes(max(0, min(255, int(c * 255 + 0.5))) for c in px[at:at + 3])
        return bytes(rgb)

    def mesh_model(obj, depsgraph, images):
        mesh = obj.evaluated_get(depsgraph).to_mesh()
        mesh.calc_loop_triangles()
        uv = mesh.uv_layers.active
        points = [(v.co.x, v.co.z, -v.co.y) for v in mesh.vertices]
        faces = []
        for poly in mesh.polygons:
            image = material_image(obj.material_slots[poly.material_index].material) if obj.material_slots else None
            if image is not None:
                images.setdefault(image.name, image)
            corners = []
            for loop in poly.loop_indices:
                u, v = (uv.data[loop].uv if uv else (0.0, 0.0))
                corners.append((mesh.loops[loop].vertex_index, u * PICTURE_SIDE, (1.0 - v) * PICTURE_SIDE))
            n = poly.normal
            faces.append({"corners": corners, "place": None, "normal": (n.x, n.z, -n.y), "image": image})
        obj.evaluated_get(depsgraph).to_mesh_clear()
        return points, faces

    class ExportPack(bpy.types.Operator, ExportHelper):
        bl_idname = "export_scene.rc2k_assets"
        bl_label = "Rally Championship asset pack"
        filename_ext = ".toml"
        filter_glob: bpy.props.StringProperty(default="assets.toml", options={"HIDDEN"})

        def execute(self, context):
            folder = os.path.dirname(self.filepath)
            os.makedirs(os.path.join(folder, "models"), exist_ok=True)
            os.makedirs(os.path.join(folder, "pictures"), exist_ok=True)
            depsgraph = context.evaluated_depsgraph_get()
            models, written = [], {}
            for obj in [o for o in context.selected_objects if o.type == "MESH"]:
                per_model = {}
                points, faces = mesh_model(obj, depsgraph, per_model)
                order = list(per_model.keys())
                for face in faces:
                    image = face.pop("image")
                    face["place"] = None if image is None else order.index(image.name)
                name = clean_name(obj.name)
                try:
                    data = build_ro3(points, faces)
                except ValueError as why:
                    self.report({"ERROR"}, "%s: %s" % (obj.name, why))
                    return {"CANCELLED"}
                with open(os.path.join(folder, "models", name + ".ro3"), "wb") as f:
                    f.write(data)
                for key, image in per_model.items():
                    written[clean_name(os.path.splitext(key)[0])] = image
                models.append((
                    name,
                    obj.get("rc2k_title", obj.name),
                    [clean_name(os.path.splitext(k)[0]) for k in order],
                    obj.get("rc2k_behaves_like"),
                    {
                        "hit": obj.get("rc2k_hit"),
                        "reach": obj.get("rc2k_reach"),
                        "sound": obj.get("rc2k_sound"),
                        "fades_at": obj.get("rc2k_fades_at"),
                    },
                ))
            for name, image in written.items():
                with open(os.path.join(folder, "pictures", name + ".pcx"), "wb") as f:
                    f.write(pcx_bytes(PICTURE_SIDE, PICTURE_SIDE, image_rgb(image)))
            with open(os.path.join(folder, "assets.toml"), "w") as f:
                f.write(assets_toml(models, sorted(written)))
            manifest = os.path.join(folder, "mod.toml")
            if not os.path.exists(manifest):
                mod_id = clean_name(os.path.basename(folder))
                with open(manifest, "w") as f:
                    f.write('id = "%s"\nname = "%s"\nversion = "1.0.0"\nauthor = "unknown"\n' % (mod_id, mod_id))
            self.report({"INFO"}, "%d model(s), %d picture(s) written to %s" % (len(models), len(written), folder))
            return {"FINISHED"}

    def menu(self, context):
        self.layout.operator(ExportPack.bl_idname, text="Rally Championship asset pack (assets.toml)")

    def register():
        bpy.utils.register_class(ExportPack)
        bpy.types.TOPBAR_MT_file_export.append(menu)

    def unregister():
        bpy.types.TOPBAR_MT_file_export.remove(menu)
        bpy.utils.unregister_class(ExportPack)

if __name__ == "__main__" and "--self-test" in sys.argv:
    _self_test()
