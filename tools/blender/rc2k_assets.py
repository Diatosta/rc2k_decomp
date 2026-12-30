"""Blender add-on: exports meshes and their images as an asset pack for the game, and imports models and packs
(see the wiki page "Adding models and pictures"):
File > Export > Rally Championship asset pack, File > Import > Rally Championship model (.ro3) and
File > Import > Rally Championship asset pack (assets.toml).

Export: for the pack's folder it writes `models/<name>.ro3` for each selected mesh object (with none selected, the
active collection's meshes), `pictures/<name>.pcx` (256 x 256, 24 bit; a bigger image also as a PNG of its own size) for each image the materials use and
the image of each material whose custom property `rc2k_picture` is set, `assets.toml` and, when the folder has none, `mod.toml`. Run
without Blender (`python3 rc2k_assets.py --self-test`) it checks the file writers and readers. It is part of the
Blender extension `build_extension.py` builds, with `rc2k_car.py`.

How a mesh becomes a model:
- Metres; the model stands in Blender as the game shows it (`game_to_blender`): Z up, the model's front (the side an
  eye looking along the game's z sees of the object with no turn) facing -Y, as Blender's Front view shows it, its
  right as you face it at +X; the ground is z = 0. Faces are counter-clockwise seen from their front (Blender's
  normals point out); the game draws a face from that side only. Faces of more than 64 corners, or models of more
  than 4096 points or faces, are refused.
- A face's picture is the Image Texture node of its material (the node linked to Base Color, else the first
  one). A face without one is drawn with no picture, or with the picture its `rc2k_texture` face attribute names
  (an imported model's own texture word: a picture of the game); a material whose custom property
  `rc2k_game_picture` is set writes that word for its faces, its image only showing the game's picture. The model lists the images it uses, in order; each
  face names its image's place in that list (`0x18000 + place`), and the game puts the picture's number in at load.
- Texture coordinates are the UV map's, in pixels of the 256 x 256 picture (v from the top).
- Normals are the faces' (flat shading), which is how the game lights its scenery. An imported face keeps the normal
  its file had (the `rc2k_normal` face attribute) while it still faces the same way, so that a model imported and
  exported again is the same file.
- What a car hits is the model's points. The object's custom property `rc2k_behaves_like` (a number of one of
  the game's object kinds, below 800) says which kind's record the model takes; without it a car passes through.
  Over that record the properties `rc2k_hit` ("none", "solid", "shakes", "falls", "rises", "touches" or
  "flashes"), `rc2k_reach` ("centre": only the place the object stands on is tried against the car, "outline":
  every point of the model), `rc2k_sound` (0 to 11) and `rc2k_fades_at` (the distance it is drawn to, 0 for
  always) set what a car's touch does by name. A response needs its reach: `shakes` and `solid` have both,
  `falls`, `rises` and `touches` only the centre.
  `rc2k_title` is the name the editor lists it by, `rc2k_group` the tab of the editor's Objects window.
- A model is its mesh's own points: where the object stands in the scene is not exported.
- The custom properties of the material that wears a picture say what its `[[picture]]` says: `rc2k_title`,
  `rc2k_surface` (one surface name, or four separated by commas for the quarters) and `rc2k_draw` ("blended",
  "shadow" or "added").

Import: a model file (`.ro3`) becomes a mesh, its faces' pictures found through the `assets.toml` of the mod it is in;
an `assets.toml` becomes every model of the pack, each a mesh with the custom properties above, in a collection named
by the pack's folder. Exporting what was imported gives the same files, but for what the exporter does not write: a
`file` other than `models/<name>.ro3` or `pictures/<name>.pcx`, a picture of another pack (`pack/name`, imported
without its picture), a picture that is not 256 x 256 24-bit, and texture coordinates past twice the picture's size.

The game's own files: a model of the game (`files/a`, `files/b`, `files/g/frnt`, `files/s/extr`, `OBJnnnn.RO3`) is
imported with the game's pictures, the faces of its ordinary look only; File > Import > Rally Championship stage reads
a stage's table (`files/levels/LEVELnn/LOCALDAT`): every object kind it names drawn with the stage's pictures, every
object on the course an instance of it (in the same axes), and, when asked, the
course drawn as the game draws it: each face's two triangles wound as the game sees them, the stage's pictures laid by
its texture records, the picture over a face, the corners' light (`course_look`, `import_course`). See the wiki on
shipping such models."""

import math
import os
import struct
import sys
import zlib

try:
    import tomllib
except ImportError:  # Python before 3.11: the readers that need it say so
    tomllib = None

PICTURE_SIDE = 256
MOST_PARTS = 0x1000
MOST_CORNERS = 64
PICTURE_FLAG = 0x10000
LOCAL_FLAG = 0x8000
UNIT = 65536.0
HEADER_BYTES = 0x2C
# The face attributes an imported mesh carries for its export: the file's normal and the face's texture word.
NORMAL_ATTRIBUTE = "rc2k_normal"
DENT_NORMAL_ATTRIBUTE = "rc2k_dent_normal"
# The same for each corner of a car's faces: the way its light and its reflection are taken.
CORNER_NORMAL_ATTRIBUTE = "rc2k_corner_normal"
DENT_CORNER_NORMAL_ATTRIBUTE = "rc2k_dent_corner_normal"
TEXTURE_ATTRIBUTE = "rc2k_texture"
# Whether a car's face lies on others and is drawn after them (0 or 1).
OVER_ATTRIBUTE = "rc2k_over"
# The material property of a picture of the game shown on imported faces: the word (or car picture) to write.
GAME_PICTURE = "rc2k_game_picture"
# The material of a car's faces whose picture is not in the car's folder, for its properties.
NO_PICTURE = "rc2k no picture"
# The node of a material that shows mud over its picture (`rc2k_mud`), the picture going in at its first socket.
MUD_NODE = "rc2k mud"
# The node that shows a material's shade (`rc2k_surface`).
SHADE_NODE = "rc2k shade"
# The material properties of a car's faces: how much they reflect the sky, and how dark they are drawn.
SHINE, SHADE = "rc2k_shine", "rc2k_shade"
# How close a face's normal must stay to its file's to keep the file's (the cosine of about 0.08 degrees).
SAME_NORMAL = 1.0 - 1e-6
# The same for a corner's, which Blender keeps less exactly (about a degree).
SAME_CORNER_NORMAL = 0.99985


def fixed(value):
    return int(round(value * UNIT))


def build_ro3(points, faces):
    """The bytes of a model file. `points`: (x, y, z) in metres, game axes. `faces`: dicts with `corners`, a list
    of (point number, u, v) (u and v in pixels of the picture), `place` (a place in the model's list of pictures,
    or None), `word` (the texture word of a face with no place; default 0) and `normal` (x, y, z)."""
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
        texture = face.get("word", 0) if place is None else PICTURE_FLAG | LOCAL_FLAG | place
        out += struct.pack("<4I", len(corners), texture, 0, n)
        for point, u, v in corners:
            out += struct.pack("<4i", point, fixed(u), fixed(v), n)
    for face in faces:
        out += struct.pack("<3f", *face["normal"])
    return bytes(out)


def read_ro3(data):
    """A model file's contents: `points` (x, y, z in metres, the file's axes), `faces` (dicts of `corners`, a list of
    (point number, u, v) with u and v in pixels, `word`, the texture word, the four bytes of the face's third word
    from the lowest, `flags`, `shine`, `shade` and `extra`, `normal`, the face's normal, and `corner_normals`, one for
    each corner) and `normals`. The faces' normal numbers pick from the file's normals. A file that does not hold together is refused
    with the reason (ValueError)."""
    if len(data) < HEADER_BYTES:
        raise ValueError("the file is %d bytes, shorter than a model's header" % len(data))
    _, n_points, n_faces, n_normals = struct.unpack_from("<4I", data, 0)
    if n_points > MOST_PARTS * 16 or n_faces > MOST_PARTS * 16:
        raise ValueError("the header says %d points and %d faces: not a model" % (n_points, n_faces))
    at = HEADER_BYTES
    if at + n_points * 12 > len(data):
        raise ValueError("the file ends inside its points")
    points = [tuple(v / UNIT for v in struct.unpack_from("<3i", data, at + 12 * i)) for i in range(n_points)]
    at += n_points * 12
    faces = []
    for _ in range(n_faces):
        if at + 16 > len(data):
            raise ValueError("the file ends inside its faces")
        count, word, third, normal = struct.unpack_from("<4I", data, at)
        at += 16
        if count > MOST_CORNERS or at + 16 * count > len(data):
            raise ValueError("a face of %d corners runs past the file" % count)
        corners, corner_numbers = [], []
        for c in range(count):
            point, u, v, corner_normal = struct.unpack_from("<4i", data, at + 16 * c)
            if not 0 <= point < n_points:
                raise ValueError("a face names point %d of %d" % (point, n_points))
            corners.append((point, u / UNIT, v / UNIT))
            corner_numbers.append(corner_normal)
        at += 16 * count
        faces.append({"corners": corners, "word": word, "flags": third & 0xFF, "shine": third >> 8 & 0xFF,
                      "shade": third >> 16 & 0xFF, "extra": third >> 24 & 0xFF, "normal_number": normal,
                      "corner_numbers": corner_numbers})
    if at + n_normals * 12 > len(data):
        raise ValueError("the file ends inside its normals")
    normals = [struct.unpack_from("<3f", data, at + 12 * i) for i in range(n_normals)]
    for face in faces:
        n = face.pop("normal_number")
        face["normal"] = normals[n] if n < n_normals else None
        face["corner_normals"] = [normals[n] if 0 <= n < n_normals else face["normal"]
                                  for n in face.pop("corner_numbers")]
    return {"points": points, "faces": faces, "normals": normals}


def kept_normal(stored, computed, same=SAME_NORMAL):
    """The normal to write for a face: its file's (`stored`, None when it has none) while it points the way the
    face's geometry does (`computed`), else the computed one. `same`: the least cosine between the two."""
    if stored is None:
        return computed
    a = math.sqrt(sum(v * v for v in stored))
    b = math.sqrt(sum(v * v for v in computed))
    if a == 0 or b == 0:
        return computed
    return stored if sum(s * c for s, c in zip(stored, computed)) / (a * b) >= same else computed


# ---- the axes: one rule for every model, stage and car ----
# The game's space is x right, y up, z ahead (with no turn its eye looks along +z): a left-handed space. Blender's is
# right-handed with Z up. Everything stands in Blender as the game shows it, not as its mirror image: the game's x is
# Blender's X, its y Blender's Z, its z Blender's Y. So a model's front (the side an eye looking along the game's z
# sees of the object with no turn) faces -Y, where Blender's Front view looks from; facing it, its right is +X (a car,
# whose front is its nose, has its own left at +X). The mapping is a mirror (one axis swapped), so a face's corners go
# the other way round under it, once each way (`mirrored_corners`), for the side Blender shows as the face's front to
# be the side the game draws.


def game_to_blender(p):
    """A point or direction of the game's axes (x right, y up, z ahead) in Blender's: (x, z, y)."""
    return (p[0], p[2], p[1])


def blender_to_game(v):
    """A point or direction of Blender's axes in the game's: the inverse of `game_to_blender`, also (x, z, y)."""
    return (v[0], v[2], v[1])


def car_file_to_blender(p):
    """A car file's axes (x back, y up, z to the car's right) in Blender's: a car's front towards -Y, its left at
    +X, like any model's front and its right as you face it."""
    return (-p[2], p[0], p[1])


def blender_to_car_file(v):
    """Blender's axes in a car file's: the inverse of `car_file_to_blender`."""
    return (v[1], v[2], -v[0])


def mirrored_corners(corners):
    """A face's corners taken the other way round: what each of the mappings above (mirrors, all of them) needs for
    a face to keep the side it is drawn from. Doing it twice gives the corners back."""
    return corners[::-1]


def file_corners(corners, turned_inside_out):
    """A mesh face's corners in the order its file has them. An object with a negative scale (a mirrored one) turns
    its faces inside out; Blender makes up for it when it draws them, and so must the file (`turned_inside_out`)."""
    return list(corners) if turned_inside_out else mirrored_corners(corners)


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


def png_bytes(width, height, pixels, alpha=False):
    """A PNG of 8 bits a channel. `pixels`: width * height * 3 bytes (4 with `alpha`), top row first."""
    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
    stride = width * (4 if alpha else 3)
    rows = b"".join(b"\0" + pixels[y * stride:(y + 1) * stride] for y in range(height))
    head = struct.pack(">IIBBBBB", width, height, 8, 6 if alpha else 2, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + chunk(b"IDAT", zlib.compress(rows, 9)) + chunk(b"IEND", b"")


def scaled_rgb(width, height, rgb, side):
    """A picture's pixels at `side` x `side`: the nearest pixel of the picture for each."""
    out = bytearray()
    for y in range(side):
        row = y * height // side
        for x in range(side):
            at = (row * width + x * width // side) * 3
            out += rgb[at:at + 3]
    return bytes(out)


def read_pcx(data):
    """A PCX picture as (width, height, rgb bytes, top row first): 8-bit with its palette of 256 colours at the
    end (the game's pictures), or 24-bit in three planes (what `pcx_bytes` writes)."""
    if len(data) < 128 or data[0] != 10 or data[2] != 1:
        raise ValueError("not a run-length coded PCX")
    bits, planes = data[3], data[65]
    x0, y0, x1, y1 = struct.unpack_from("<4H", data, 4)
    stride = struct.unpack_from("<H", data, 66)[0]
    width, height = x1 - x0 + 1, y1 - y0 + 1
    if bits != 8 or planes not in (1, 3) or stride < width:
        raise ValueError("a PCX of %d bits in %d planes (8 bits in 1 or 3 planes are read)" % (bits, planes))
    need = stride * planes * height
    raw = bytearray()
    at = 128
    while len(raw) < need:
        if at >= len(data):
            raise ValueError("the PCX ends inside its pixels")
        b = data[at]
        at += 1
        if b >= 0xC0:
            if at >= len(data):
                raise ValueError("the PCX ends inside a run")
            raw += bytes([data[at]]) * (b & 0x3F)
            at += 1
        else:
            raw.append(b)
    rgb = bytearray()
    if planes == 3:
        for y in range(height):
            row = raw[y * stride * 3:(y + 1) * stride * 3]
            for x in range(width):
                rgb += bytes((row[x], row[stride + x], row[2 * stride + x]))
    else:
        if len(data) < 769 or data[-769] != 12:
            raise ValueError("an 8-bit PCX without its palette")
        palette = data[-768:]
        for y in range(height):
            for i in raw[y * stride:y * stride + width]:
                rgb += palette[3 * i:3 * i + 3]
    return width, height, bytes(rgb)


def toml_text(value):
    return '"%s"' % str(value).replace('"', "'")


def assets_toml(models, pictures):
    """`assets.toml`: `models` are (name, title, picture names, behaves_like, record properties), the
    properties a dict of `group`, `hit`, `reach`, `sound`, `fades_at` (each present when set); `pictures` are
    names, or (name, properties) with the properties a dict of `title`, `surface` (a name or a list of four) and
    `draw`."""
    text = ""
    for name, title, used, like, props in models:
        text += '[[model]]\nname = "%s"\n' % name
        # The title is the name the editor lists the model by; without one it is the name.
        if title and title != name:
            text += "title = %s\n" % toml_text(title)
        if props.get("group"):
            text += "group = %s\n" % toml_text(props["group"])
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
    for picture in pictures:
        name, props = picture if isinstance(picture, tuple) else (picture, {})
        text += '[[picture]]\nname = "%s"\n' % name
        if props.get("title") and props["title"] != name:
            text += "title = %s\n" % toml_text(props["title"])
        surface = props.get("surface")
        if isinstance(surface, (list, tuple)):
            text += "surface = [%s]\n" % ", ".join('"%s"' % s for s in surface)
        elif surface:
            text += 'surface = "%s"\n' % surface
        if props.get("draw"):
            text += 'draw = "%s"\n' % props["draw"]
        text += "\n"
    return text


def surface_text(value):
    """An `rc2k_surface` property as `assets.toml` has it: one name, or a list of four from names separated by
    commas."""
    if not value:
        return None
    names = [s.strip() for s in str(value).split(",")]
    return names[0] if len(names) == 1 else names


def clean_name(text):
    """A name the game takes: lower case letters, digits, `-` and `_`."""
    name = "".join(c if (c.isalnum() and c.isascii()) or c == "-" else "_" for c in text.lower()).strip("_")
    return name[:48] or "model"


def stem(image_name):
    """The picture name an image's name gives (without an extension or Blender's `.001`)."""
    return clean_name(os.path.splitext(image_name)[0])


# ---- a mod's files ----

def read_toml(path):
    if tomllib is None:
        raise ValueError("reading %s needs Python 3.11 or later (tomllib)" % path)
    with open(path, "rb") as f:
        try:
            return tomllib.load(f)
        except tomllib.TOMLDecodeError as why:
            raise ValueError("%s: %s" % (path, why)) from why


def check_mod_folder(folder):
    """Refuses the folder all the mods are in (`mods` itself, or one with other mods inside): the game sees a mod only in
    a folder of its own there."""
    inside = os.listdir(folder) if os.path.isdir(folder) else []
    if os.path.basename(os.path.normpath(folder)).lower() == "mods" or any(
            os.path.exists(os.path.join(folder, name, "mod.toml")) for name in inside):
        raise ValueError("%s is the folder all the mods are in: make a folder for your mod inside it, and export into that"
                         % folder)


class ModFolder:
    """A mod's folder and its `assets.toml`: the files of its models and pictures by name (a name with `pack/` is
    looked for in the folder of that mod beside this one)."""

    def __init__(self, folder):
        self.folder = folder
        path = os.path.join(folder, "assets.toml")
        listing = read_toml(path) if os.path.exists(path) else {}
        self.models = listing.get("model", [])
        self.pictures = listing.get("picture", [])

    def _file(self, kind, name):
        if "/" in name:
            pack, own = name.split("/", 1)
            other = os.path.join(os.path.dirname(self.folder), pack)
            if not os.path.isdir(other):
                return None
            return ModFolder(other)._file(kind, own)
        entries = self.models if kind == "model" else self.pictures
        entry = next((e for e in entries if e.get("name") == name), {})
        default = ("models/%s.ro3" if kind == "model" else "pictures/%s.pcx") % name
        path = os.path.join(self.folder, entry.get("file", default))
        return path if os.path.exists(path) else None

    def model_file(self, name):
        return self._file("model", name)

    def picture_file(self, name):
        return self._file("picture", name)

    def shown_picture_file(self, name):
        """The file the game shows for a picture: the big PNG beside its PCX where there is one."""
        path = self.picture_file(name)
        big = path and os.path.splitext(path)[0] + ".png"
        return big if big and os.path.exists(big) else path

    def model_entry_of(self, path):
        """The `[[model]]` whose file `path` is, or None."""
        for entry in self.models:
            mine = self.model_file(entry.get("name", ""))
            if mine and os.path.samefile(mine, path):
                return entry
        return None


def mod_folder_of(path):
    """The mod folder a model file is in (`<mod>/models/<file>`), or None."""
    folder = os.path.dirname(os.path.dirname(os.path.abspath(path)))
    return folder if os.path.exists(os.path.join(folder, "assets.toml")) else None


# ---- the game's own files (the rules the game reads them by) ----

# Object kinds to model folders: below each end, the folder (`files/<folder>/OBJnnnn.RO3`).
MODEL_FOLDERS = ((0x190, "a"), (0x258, "b"), (0x320, "g/frnt"), (None, "s/extr"))
# The kinds of the cars' models (their bodies, dented twins and hulls): modelled lying as a mod car's files are.
CAR_KINDS = range(0x190, 0x258)
# A texture word's bits: the low half a texture kind or a picture's number, the byte above it the face's
# variant (1: the low half is a picture's number; 0: a texture kind; any other a look that is not drawn).
VARIANT_SHIFT = 16
PICTURE_VARIANT = 1
# The texture kinds whose picture is the same in every stage: (kind, picture).
FIXED_PICTURES = {
    0xC3: 0x7A8, 0xC8: 0x7CF, 0xD3: 0x708, 0xD4: 0x71A, 0xCA: 0x384, 0xC4: 0x6FE, 0xC5: 0x6FF, 0xC9: 0x700,
    0xD2: 0x722, 0xDC: 0x70C, 0xDD: 0x70E, 0xDE: 0x710, 0xDF: 0x712, 0xE0: 0x714, 0xE1: 0x716, 0x21C: 0x71E,
    0x21D: 0x720, 0xC0: 0x708, 0xC1: 0x70A, 0xC2: 0x706, 0x257: 0x71C, 0xC6: 0x73A, 0xC7: 0x73C,
}
# A stage's table (`LOCALDAT`): the object slots' kinds (a dword a slot, slots 1 to 0x37), and the picture lists
# that give the texture kinds of these ranges their pictures (list, first kind, kinds).
LOCALDAT_SLOTS_AT = 0x500
OBJECT_SLOTS = range(1, 0x38)
PICTURE_LISTS = ((0x18C8, 0x00, 0x34), (0x19C8, 0x40, 0x30), (0x1AC8, 0x80, 0x08))
# The course file (`CDAT00C.SQ`, packed): a header of 0x100 bytes (+4 the cell records, +8 the faces, +0xC the
# points), 0x20-byte cell records, 0x40-byte faces, 12-byte points (16.16, metres, y up).
PACKED_MAGIC = b"SQSL"
COURSE_HEADER, COURSE_RECORD, COURSE_FACE, COURSE_POINT = 0x100, 0x20, 0x40, 12
# A course face whose first byte is below this is a drawn face (corners at +4, +8, +0xC, +0x10); 0xFF is a
# marker, its second byte its kind: 2 to 0x37 an object of that slot, its place the point at +4, its yaw
# (a turn is 256) the byte at +8.
DRAWN_BELOW, MARKER = 0x10, 0xFF
OBJECT_MARKERS = range(2, 0x38)


def find_path(root, relative):
    """`relative` (with `/`) under `root`, matched without case as the game's files are named; None if missing."""
    here = root
    for part in relative.split("/"):
        if not os.path.isdir(here):
            return None
        exact = os.path.join(here, part)
        if os.path.exists(exact):
            here = exact
            continue
        match = next((n for n in sorted(os.listdir(here)) if n.lower() == part.lower()), None)
        if match is None:
            return None
        here = os.path.join(here, match)
    return here


def game_files(folder):
    """The game's `files` folder from the folder a user names (the game's, or `files` itself); None if neither."""
    for candidate in (find_path(folder, "files"), folder):
        if candidate and find_path(candidate, "a") and find_path(candidate, "b"):
            return candidate
    return None


def game_root(path):
    """The game's `files` folder a model file of the game is in (`files/<folder>/OBJnnnn.RO3`), else None."""
    here = os.path.dirname(os.path.abspath(path))
    for _ in range(3):
        if os.path.basename(here).lower() == "files" and game_files(here):
            return here
        here = os.path.dirname(here)
    return None


def game_folder_of(path):
    """The game's folder (the one holding `files`) that a file of the game is in, else None."""
    files = game_root(path)
    return os.path.dirname(files) if files else None


def kind_of_file(path):
    """The object kind of a game model file by its name (`OBJnnnn.RO3`), or None."""
    name = os.path.splitext(os.path.basename(path))[0].lower()
    return int(name[3:]) if name.startswith("obj") and name[3:].isdigit() else None


def model_path(files, kind):
    folder = next(f for end, f in MODEL_FOLDERS if end is None or kind < end)
    return find_path(files, "%s/obj%04d.ro3" % (folder, kind))


def picture_path(files, number):
    """A picture of the game by its number: `TXnnnn.PCX` in the folder its number belongs to."""
    if number < 900 or 902 <= number < 1000:
        folder = "a"
    elif number < 1000:
        folder = "m"
    elif number < 2000:
        folder = "b"
    elif number < 3000:
        folder = "g/frnt"
    else:
        folder = "s/extr"
    return find_path(files, "%s/tx%04d.pcx" % (folder, number))


def drawn(word):
    """Whether a game model's face is drawn in its ordinary look (variant 0 or 1)."""
    return (word >> VARIANT_SHIFT & 0xFF) in (0, PICTURE_VARIANT)


def game_picture(word, skins):
    """The picture a game model's face is drawn with: a picture's number outright, else its texture kind's: the
    fixed picture, the stage's lists' (`skins`, kind to picture), else the picture of the kind's number."""
    low = word & 0xFFFF
    if word >> VARIANT_SHIFT & 0xFF == PICTURE_VARIANT:
        return low
    return FIXED_PICTURES.get(low) or skins.get(low) or low


def localdat(data):
    """A stage's table: its object slots' kinds {slot: kind} and its lists' pictures {texture kind: picture}."""
    def dword(at):
        return struct.unpack_from("<I", data, at)[0]
    if len(data) < 0x1AC8 + 4 * 8:
        raise ValueError("a stage table (LOCALDAT) of %d bytes is cut short" % len(data))
    slots = {s: dword(LOCALDAT_SLOTS_AT + 4 * s) for s in OBJECT_SLOTS}
    skins = {}
    for at, first, count in PICTURE_LISTS:
        for k in range(count):
            picture = dword(at + 4 * k)
            if picture not in (0, 0xFFFFFFFF):
                skins[first + k] = picture
    return {s: k for s, k in slots.items() if k}, skins


def unpack(data):
    """A packed ("SQSL") file unpacked: from +0x10 a stream of bits (each dword's highest first), each output dword
    by a code: 0 a zero; 10 and 8 bits n, the dword n + 1 back; 1100 and 12 bits, likewise; 1101 and 17 bits, that
    number; 1110, a sign bit and 27 bits; 1111 and 32 bits, that number."""
    if data[:4] != PACKED_MAGIC:
        raise ValueError("not a packed file")
    count = struct.unpack_from("<I", data, 0xC)[0]
    words = struct.unpack_from("<%dI" % ((len(data) - 0x10) // 4), data, 0x10)
    state = {"at": 0, "word": 0, "left": 0}

    def bits(n, value=0):
        for _ in range(n):
            if state["left"] == 0:
                if state["at"] >= len(words):
                    raise ValueError("the packed stream ends early")
                state["word"], state["left"] = words[state["at"]], 32
                state["at"] += 1
            state["left"] -= 1
            value = (value << 1 | state["word"] >> 31) & 0xFFFFFFFF
            state["word"] = state["word"] << 1 & 0xFFFFFFFF
        return value

    out = []
    for _ in range(count):
        if bits(1) == 0:
            value = 0
        elif bits(1) == 0:
            value = out[-(bits(8) + 1)]
        elif bits(1) == 0:
            value = out[-(bits(12) + 1)] if bits(1) == 0 else bits(17)
        elif bits(1) == 0:
            value = bits(27, 0xFFFFFFFF if bits(1) else 0)
        else:
            value = bits(32)
        out.append(value)
    return struct.pack("<%dI" % len(out), *out)


def read_course(data):
    """A course file unpacked: `points` (metres, the game's axes), `faces` (lists of point numbers: the drawn faces)
    and `objects` ((slot, point number, yaw in turns) of each object marker)."""
    records, faces, points = struct.unpack_from("<3I", data, 4)
    faces_at = COURSE_HEADER + records * COURSE_RECORD
    points_at = faces_at + faces * COURSE_FACE
    if points_at + points * COURSE_POINT > len(data):
        raise ValueError("a course file holds fewer than its counts")
    out_points = [tuple(v / UNIT for v in struct.unpack_from("<3i", data, points_at + COURSE_POINT * i))
                  for i in range(points)]
    out_faces, objects = [], []
    for n in range(faces):
        at = faces_at + COURSE_FACE * n
        first, kind = data[at], data[at + 1]
        corners = struct.unpack_from("<4I", data, at + 4)
        if first < DRAWN_BELOW:
            ring = []
            for c in corners:
                if c < points and c not in ring:
                    ring.append(c)
            if len(ring) >= 3:
                out_faces.append(ring)
        elif first == MARKER and kind in OBJECT_MARKERS and corners[0] < points:
            objects.append((kind, corners[0], data[at + 8] / 256.0))
    return {"points": out_points, "faces": out_faces, "objects": objects}


# ---- the course's look: what the game draws each face with ----

# A course file of a mod's stage may be the extended container: "RC2X", a section count, then each section a tag,
# its length and its bytes. Its sections read here: the course ("COUR", the game's layout), the kinds of the
# textures past the first 256 ("TKND"), their own texture records ("TINF"), their tints and animations ("TANI")
# and the faces' own picture corners ("FPIC"; a face number with `OVER_PICTURE` set gives the corners of the
# picture over the face's own).
CONTAINER_MAGIC = b"RC2X"
OVER_PICTURE = 0x80000000
# A drawn face keeps the high four bits of its two texture numbers in this byte (only in the container).
HIGH_TEXTURES_AT = 0x26
# The texture info the game builds when a stage loads: `files/a/textinfo`, `files/m/markinfo` and
# `files/b/textinfo` laid at their places of a 4 MB block (each cut to its room), three line feeds put in, then a
# run of 0x800 bytes copied (quirks of the data files, kept: the stages that swap a texture take records from the
# copy). A texture kind's record is its 0x80 bytes at kind x 0x80.
INFO_SIZE = 0x400000
INFO_FILES = (("a/textinfo", 0, 0x1F4000), ("m/markinfo", 0x1C2000, 0x8000), ("b/textinfo", 0x1F4000, 0x1F4000))
INFO_LINE_FEEDS_AT = 0x5BD21
INFO_TAIL = (0x17E800, 0x17F000, 0x800)
KIND_RECORD = 0x80
# A stage's table (`LOCALDAT`): the 256 textures' kinds (a kind is a picture's number x 16 + its place on the
# picture), their animations (eight frames a texture, a byte each, and a speed byte: 0 for none), their tints, and
# the stage's dark and lit colours (red, green, blue dwords) that the corner lights run between.
TABLE_SIZE = 0x206C
TEXTURE_KINDS_AT = 0x100
FRAMES_AT = 0x6D0
SPEEDS_AT = 0xF98
TINTS_AT = 0x1BCC
DARK_COLOUR_AT, LIT_COLOUR_AT = 0x600, 0x60C
# The stages (their folders' numbers) on which the game swaps one texture kind for another after loading the table:
# the first of the first 0xFF textures that has the old kind takes the new.
TEXTURE_SWAPS = (((0x20, 0x22, 0x24), 0x2F82, 0x2FD0), ((0x34, 0x36, 0x38), 0x2F91, 0x2FE0),
                 ((0x3D, 0x3F, 0x41), 0x2F72, 0x2FD2), ((0x3E, 0x40, 0x42), 0x2F71, 0x2FD1))
SWAP_KINDS = 0xFF
# A texture record's parts: the four corner pairs (u, v as u16 in 1/256 of a pixel of a 256-pixel page) at 0, 4, 8
# and 0xC; how the picture is drawn when it is laid over another (0x24: 0 blended, 1 shadow, 2 added, 3 not drawn);
# the mapping (0x25, signed: above 0 the picture is laid from the world's x and z); the picture's own place (0x30:
# least u, least v, then 0x34: most u, most v, u16 each, 8.8 pixels) and its mirrored repeat (0x38: bit 0 across,
# bit 1 up and down).
OVER_BLEND_AT, MAPPING_AT, PLACE_AT, MIRROR_AT = 0x24, 0x25, 0x30, 0x38
BLENDED, SHADOW, ADDED, NOT_DRAWN = 0, 1, 2, 3
MIRROR_ACROSS, MIRROR_UP_DOWN = 1, 2
# A face's corner order (its kind's low three bits) picks which corner pair of the record each corner takes.
CORNER_UV_OFFSETS = (0, 4, 8, 0xC, 4, 0, 0xC, 8, 8, 0xC, 0, 4, 0xC, 8, 4, 0, 8, 0, 0xC, 4, 0xC, 4, 8, 0, 0, 8, 4,
                     0xC, 4, 0xC, 0, 8)
# A face's back (drawn when its kind has bit 3) is drawn with its corners turned over (0 with 1, 2 with 3) and the
# first picture's order turned by this table (so each point keeps its place on the picture); the second picture's
# order is not turned.
TWO_SIDED = 8
TURNED_ORDER = (1, 0, 3, 2, 6, 7, 4, 5)
# The pictures whose corner pairs run twice as far (their texture is half the page).
DOUBLED_PICTURES = range(400, 800)
# A face record's parts: the kind (order, two-sided), the texture, the corners, the corner lights, the second
# picture's kind and texture, how strongly the second picture shows at each corner, and the back's lights and
# strengths.
LIGHTS_AT, SECOND_KIND_AT, SECOND_TEXTURE_AT, OVER_AT, BACK_LIGHTS_AT, BACK_OVER_AT = 0x14, 0x20, 0x21, 0x22, 0x28, 0x2C
# A face's two triangles: corners 0, 1, 2 and corners 3, 2, 1 (a face whose fourth corner is its third has the
# first only). The game draws a triangle only when the eye is on the side of (b - a) x (c - a), in its own axes
# (x right, y up, z ahead: a left-handed space); `game_to_blender` puts that side where Blender's front of the
# triangle taken the other way round (`mirrored_corners`) is.
TRIANGLES = ((0, 1, 2), (3, 2, 1))
# Coordinates of the picture: 2^24 is one whole page.
PAGE = float(1 << 24)


def signed(value):
    value &= 0xFFFFFFFF
    return value - (1 << 32) if value & 0x80000000 else value


def container_sections(data):
    """The sections of an extended course ({tag: bytes}), or None for a course file of the game's own layout."""
    if data[:4] != CONTAINER_MAGIC:
        return None
    count = struct.unpack_from("<I", data, 4)[0]
    at, found = 8, {}
    for _ in range(count):
        if at + 8 > len(data):
            raise ValueError("an extended course cut short in its sections")
        tag, length = data[at:at + 4], struct.unpack_from("<I", data, at + 4)[0]
        if at + 8 + length > len(data):
            raise ValueError("an extended course's section %r runs past its end" % tag)
        found[tag.decode("latin-1")] = data[at + 8:at + 8 + length]
        at += 8 + length
    if "COUR" not in found:
        raise ValueError("an extended course without its course section")
    return found


def counted(body, size, what):
    """The entries of a section that starts with its count: a list of `size`-byte entries."""
    if len(body) < 4:
        raise ValueError("%s: no count" % what)
    n = struct.unpack_from("<I", body, 0)[0]
    if 4 + n * size > len(body):
        raise ValueError("%s: fewer bytes than its count" % what)
    return [body[4 + k * size:4 + (k + 1) * size] for k in range(n)]


def course_parts(data):
    """A course file (unpacked) as (the course in the game's layout, extras): the extras hold the kinds of the
    textures past 255 (`kinds`), their own records ({place in kinds: 0x80 bytes}), their traits ({place: (tint,
    speed, frames)}), and the faces' own picture corners (`pictures`, `over`: {face: four (u, v)}). A plain file has
    none, and its faces' high texture bits (which it does not have) are read as 0."""
    extras = {"kinds": [], "records": {}, "traits": {}, "pictures": {}, "over": {}, "extended": False}
    sections = container_sections(data)
    if sections is None:
        return data, extras
    extras["extended"] = True
    if "TKND" in sections:
        extras["kinds"] = [struct.unpack("<I", e)[0] for e in counted(sections["TKND"], 4, "TKND")]
    if "TINF" in sections:
        for e in counted(sections["TINF"], 4 + KIND_RECORD, "TINF"):
            extras["records"][struct.unpack_from("<I", e)[0]] = e[4:]
    if "TANI" in sections:
        for n, e in enumerate(counted(sections["TANI"], 4 + 2 + 16, "TANI")):
            tint, speed = struct.unpack_from("<IH", e)
            extras["traits"][n] = (tint, speed, struct.unpack_from("<8H", e, 6))
    if "FPIC" in sections:
        for e in counted(sections["FPIC"], 4 + 32, "FPIC"):
            face, *uv = struct.unpack("<9I", e)
            corners = [(uv[2 * k], uv[2 * k + 1]) for k in range(4)]
            (extras["over"] if face & OVER_PICTURE else extras["pictures"])[face & ~OVER_PICTURE] = corners
    return sections["COUR"], extras


def course_info(read):
    """The texture info as the game builds it, from `read(name)` (the bytes of a file under `files`, or None)."""
    info = bytearray(INFO_SIZE)
    for name, at, room in INFO_FILES:
        data = read(name)
        if data:
            n = min(len(data), room)
            info[at:at + n] = data[:n]
    info[INFO_LINE_FEEDS_AT:INFO_LINE_FEEDS_AT + 3] = b"\n\n\n"
    source, to, length = INFO_TAIL
    info[to:to + length] = info[source:source + length]
    return bytes(info)


def stage_number_of(folder):
    """The stage's number by its folder's name (`LEVELnn`), or None."""
    name = os.path.basename(os.path.normpath(folder)).lower()
    return int(name[5:]) if name.startswith("level") and name[5:].isdigit() else None


def stage_textures(table, extras, info, stage=None):
    """Every texture of a stage, by its number: (kind, its record (0x80 bytes), tint, the texture its animation
    shows first or None). The first 256 from the stage's table (`LOCALDAT`, with the game's swap on the stages
    that have one), the rest from the extended course's kinds, records and traits."""
    kinds = list(struct.unpack_from("<256I", table, TEXTURE_KINDS_AT))
    for stages, old, new in TEXTURE_SWAPS:
        if stage in stages and old in kinds[:SWAP_KINDS]:
            kinds[kinds.index(old)] = new
    tints = struct.unpack_from("<256I", table, TINTS_AT)

    def record_of(kind):
        at = kind * KIND_RECORD
        return info[at:at + KIND_RECORD] if at + KIND_RECORD <= len(info) else bytes(KIND_RECORD)

    out = []
    for n, kind in enumerate(kinds):
        frame = table[FRAMES_AT + 8 * n] if table[SPEEDS_AT + n] else None
        out.append((kind, record_of(kind), tints[n], frame))
    for n, kind in enumerate(extras["kinds"]):
        tint, speed, frames = extras["traits"].get(n, (0, 0, (0,) * 8))
        out.append((kind, extras["records"].get(n) or record_of(kind), tint, frames[0] if speed else None))
    return out


def shown_texture(textures, number):
    """The texture a face's texture number shows (an animated texture its first frame); None for no texture."""
    if number == 0 or number >= len(textures):
        return None
    frame = textures[number][3]
    return number if frame is None or frame >= len(textures) else frame


def picture_of_kind(kind):
    """The picture (`TXnnnn.PCX`) a texture kind is a place of."""
    return kind >> 4


def window_of(record, picture, from_world):
    """The window a texture's picture repeats in, as page coordinates (least u, least v, first u past, first v
    past, mirrored across, mirrored up and down), or None: the whole page repeats (all of the game's records)."""
    u0, v0, u1, v1 = struct.unpack_from("<4H", record, PLACE_AT)
    if u1 <= u0 or v1 <= v0:
        return None
    scale = (2.0 if picture in DOUBLED_PICTURES and not from_world else 1.0) / 65536.0
    mirror = struct.unpack_from("<I", record, MIRROR_AT)[0]
    return (u0 * scale, v0 * scale, (u1 + 1) * scale, (v1 + 1) * scale,
            bool(mirror & MIRROR_ACROSS), bool(mirror & MIRROR_UP_DOWN))


def corner_uvs(record, picture, order, corner_xz, own=None):
    """The four corners' (u, v) on the picture's page (1.0 a page, v down from the top) as the game lays a
    texture on a face: the record's corner pairs in the order's arrangement, doubled for the pictures of half a
    page; with a mapping above 0 the corners' x and z (16.16, `corner_xz(k)`) shifted by (mapping & 3) + 2 instead,
    less the first corner's whole pages (by 256); with corners of the face's own (`own`, 2^-24 pages) those."""
    if own is not None:
        words = [w for pair in own for w in pair]
    else:
        words = []
        for k in range(4):
            u, v = struct.unpack_from("<2H", record, CORNER_UV_OFFSETS[(order & 7) * 4 + k])
            words += [u << 8, v << 8]
        if picture in DOUBLED_PICTURES:
            words = [w << 1 for w in words]
        mapping = struct.unpack_from("<b", record, MAPPING_AT)[0]
        if mapping > 0:
            shift = (mapping & 3) + 2
            for k in range(4):
                x, z = corner_xz(k)
                words[2 * k], words[2 * k + 1] = (x << shift) & 0xFFFFFFFF, (z << shift) & 0xFFFFFFFF
            du, dv = words[0] & 0xFF000000, words[1] & 0xFF000000
            words = [(w - (dv if i & 1 else du)) & 0xFFFFFFFF for i, w in enumerate(words)]
    return [(signed(words[2 * k]) / PAGE, signed(words[2 * k + 1]) / PAGE) for k in range(4)]


def light_colours(table):
    """The 256 corner light colours (red, green, blue bytes): from the stage's dark colour (light 0) to its lit
    colour (255), each part moved n/255 of the way (towards zero), as the game's light table."""
    dark = struct.unpack_from("<3i", table, DARK_COLOUR_AT)
    lit = struct.unpack_from("<3i", table, LIT_COLOUR_AT)

    def part(p, n):
        step = (lit[p] - dark[p]) * n
        return (abs(step) // 255 * (1 if step >= 0 else -1) + dark[p]) & 0xFF

    return [tuple(part(p, n) for p in range(3)) for n in range(256)]


def shaded(light, tint):
    """A corner's colour as the game draws it: the light times the face's colour (white, or the texture's tint
    when it has one), byte by byte (a x b) >> 8. The tint's bytes are blue, green, red from the lowest."""
    colour = (0xFF, 0xFF, 0xFF)
    if tint:
        colour = tuple(((tint >> (16 - 8 * p)) & 0xFF) * 0xFF >> 8 for p in range(3))
    return tuple(light[p] * colour[p] >> 8 for p in range(3))


def course_look(data, table, info, stage=None):
    """A course's drawn faces as the game draws them, from the course file (unpacked; plain or the container), the
    stage's table and the texture info: `points` (the game's 16.16 whole numbers), `textures` (as
    `stage_textures`), and `triangles`, each a dict: `face` (its number), `back` (a two-sided face's back),
    `points` (three point numbers), `first` and `over` (the texture shown and the picture over it laid over the
    face, or None), `blend` (how the picture over is drawn), and per corner `uv`, `over_uv` (page coordinates),
    `light` (the light byte), `strength` (how strongly the picture over shows, 0 to 255) and `colour`."""
    course, extras = course_parts(data)
    records, faces, points = struct.unpack_from("<3I", course, 4)
    faces_at = COURSE_HEADER + records * COURSE_RECORD
    points_at = faces_at + faces * COURSE_FACE
    if points_at + points * COURSE_POINT > len(course):
        raise ValueError("a course file holds fewer than its counts")
    raw = [struct.unpack_from("<3i", course, points_at + COURSE_POINT * i) for i in range(points)]
    # A table shorter than the game's reads as zeros past its end.
    table = bytes(table).ljust(TABLE_SIZE, b"\0")
    textures = stage_textures(table, extras, info, stage)
    lights = light_colours(table)
    triangles = []
    for n in range(faces):
        face = course[faces_at + COURSE_FACE * n:faces_at + COURSE_FACE * (n + 1)]
        if face[0] >= DRAWN_BELOW:
            continue
        high = face[HIGH_TEXTURES_AT] if extras["extended"] else 0
        first = face[1] | (high & 0xF) << 8
        second = face[SECOND_TEXTURE_AT] | (high >> 4) << 8
        if first == 0 and second == 0:
            continue  # the game draws a face only with a texture on it
        corners = list(struct.unpack_from("<4I", face, 4))
        quad = corners[3] != corners[2] and corners[3] < points
        if any(c >= points for c in corners[:3]):
            continue
        sides = [False, True] if face[0] & TWO_SIDED else [False]
        for back in sides:
            triangles += face_triangles(n, face, back, corners, quad, raw, textures, lights, first, second, extras)
    return {"points": raw, "textures": textures, "triangles": triangles}


def face_triangles(n, face, back, corners, quad, raw, textures, lights, first, second, extras):
    """The triangles of one side of a drawn face (`course_look`)."""
    order_a, order_b = face[0] & 7, face[SECOND_KIND_AT] & 7
    light_at, over_at = (BACK_LIGHTS_AT, BACK_OVER_AT) if back else (LIGHTS_AT, OVER_AT)
    corner_light = list(face[light_at:light_at + 4])
    strength = list(face[over_at:over_at + 4])
    slots = list(corners)
    if back:
        # Turned over: corners 0 and 1 swap places, and 2 and 3 on a quad; the lights stay with their slots.
        slots[0], slots[1] = slots[1], slots[0]
        if quad:
            slots[2], slots[3] = slots[3], slots[2]
        order_a = TURNED_ORDER[order_a]

    def xz(k):
        p = raw[slots[k]] if slots[k] < len(raw) else (0, 0, 0)
        return p[0] & 0xFFFFFFFF, p[2] & 0xFFFFFFFF

    shown_a, shown_b = shown_texture(textures, first), shown_texture(textures, second)
    blend = BLENDED
    uv_a = uv_b = [(0.0, 0.0)] * 4
    if shown_a is not None:
        kind, record = textures[shown_a][:2]
        world = struct.unpack_from("<b", record, MAPPING_AT)[0] > 0
        uv_a = corner_uvs(record, picture_of_kind(kind), order_a, xz, extras["pictures"].get(n))
        look_a = (picture_of_kind(kind), window_of(record, picture_of_kind(kind), world))
    else:
        look_a = None
    if shown_b is not None:
        kind, record = textures[shown_b][:2]
        world = struct.unpack_from("<b", record, MAPPING_AT)[0] > 0
        own = extras["over"].get(n, extras["pictures"].get(n))
        uv_b = corner_uvs(record, picture_of_kind(kind), order_b, xz, own)
        blend = record[OVER_BLEND_AT]
        look_b = (picture_of_kind(kind), window_of(record, picture_of_kind(kind), world))
    else:
        look_b = None
    tint = textures[first][2] if first < len(textures) else 0
    out = []
    for triangle in TRIANGLES[:2 if quad else 1]:
        points = [slots[k] for k in triangle]
        if len(set(points)) < 3:
            continue  # two corners at one point: nothing to draw
        out.append({
            "face": n, "back": back, "points": points, "first": look_a, "over": look_b, "blend": blend,
            "uv": [uv_a[k] for k in triangle], "over_uv": [uv_b[k] for k in triangle],
            "light": [corner_light[k] for k in triangle], "strength": [strength[k] for k in triangle],
            "colour": [shaded(lights[corner_light[k]], tint) for k in triangle],
        })
    return out


# The colour the game draws clear in a picture that has no alpha.
SEE_THROUGH = (255, 0, 255)


def keyed_alpha(rgb):
    """The see-through mask of a picture of the game (a byte a pixel, 0 clear): its magenta (red and blue's top
    five bits full, green's none) is drawn clear, every other colour solid."""
    return bytes(0 if (rgb[i] & 0xF8, rgb[i + 1] & 0xF8, rgb[i + 2] & 0xF8) == (0xF8, 0, 0xF8) else 255
                 for i in range(0, len(rgb), 3))


def _cross(a, b):
    return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])


def _self_test_axes():
    """The axis rule: each mapping and its inverse give a point back; each is a mirror, and with the corners the
    other way round the side Blender shows as a triangle's front is the side the game draws (the eye on the side of
    (b - a) x (c - a), the game's arithmetic in its own axes); the game's right is Blender's +X, its ahead +Y."""
    p = (1.0, 2.0, 3.0)
    assert blender_to_game(game_to_blender(p)) == p and car_file_to_blender(blender_to_car_file(p)) == p
    assert game_to_blender((1, 0, 0)) == (1, 0, 0) and game_to_blender((0, 0, 1)) == (0, 1, 0)
    assert car_file_to_blender((-1, 0, 0)) == (0, -1, 0) and car_file_to_blender((0, 0, -1)) == (1, 0, 0)
    triangle = [(0.0, 0.0, 0.0), (1.0, 0.0, 0.0), (0.0, 1.0, 0.0)]  # the game draws it seen from -z
    for to_blender in (game_to_blender, car_file_to_blender):
        a, b, c = triangle
        drawn = _cross([b[k] - a[k] for k in range(3)], [c[k] - a[k] for k in range(3)])
        a, b, c = mirrored_corners([to_blender(q) for q in triangle])
        front = _cross([b[k] - a[k] for k in range(3)], [c[k] - a[k] for k in range(3)])
        assert front == to_blender(drawn), (front, drawn)
        x, y, z = (to_blender(v) for v in ((1, 0, 0), (0, 1, 0), (0, 0, 1)))
        assert sum(m * n for m, n in zip(_cross(x, y), z)) == -1  # a mirror
    assert mirrored_corners(mirrored_corners([1, 2, 3])) == [1, 2, 3]


def _self_test_mod_folder():
    import tempfile
    with tempfile.TemporaryDirectory() as top:
        def refused(*names):
            try:
                check_mod_folder(os.path.join(top, *names))
            except ValueError:
                return True
            return False
        os.makedirs(os.path.join(top, "game", "mine"))
        assert not refused("game", "mine") and not refused("not", "there") and not refused("game")
        assert refused("mods") and refused("Mods", "")
        open(os.path.join(top, "game", "mine", "mod.toml"), "w").close()
        assert refused("game") and not refused("game", "mine")


def _self_test():
    assert game_folder_of("/nonexistent/x.ro3") is None
    _self_test_axes()
    _self_test_mod_folder()
    data = build_ro3(
        [(0, 0, 0), (1, 0, 0), (0, 1, 0)],
        [{"corners": [(0, 0, 0), (1, 256, 0), (2, 0, 256)], "place": 0, "normal": (0, 0, 1)}],
    )
    n, f, nm = struct.unpack_from("<3I", data, 4)
    assert (n, f, nm) == (3, 1, 1)
    corners, texture, third, normal = struct.unpack_from("<4I", data, HEADER_BYTES + 36)
    assert (corners, texture, normal) == (3, 0x18000, 0), (corners, texture, normal)
    assert len(data) == HEADER_BYTES + 36 + 16 + 48 + 12
    model = read_ro3(data)
    assert model["points"][1] == (1.0, 0.0, 0.0) and model["faces"][0]["word"] == 0x18000
    assert model["faces"][0]["corners"][1] == (1, 256.0, 0.0) and model["faces"][0]["normal"] == (0.0, 0.0, 1.0)
    again = build_ro3(model["points"], [{"corners": f["corners"], "place": None, "word": f["word"],
                                         "normal": f["normal"]} for f in model["faces"]])
    assert again == data
    try:
        read_ro3(data[:-4])
        raise AssertionError("a cut file is refused")
    except ValueError:
        pass
    assert kept_normal((0.0, 0.0, 1.0), (0.0, 1e-5, 1.0)) == (0.0, 0.0, 1.0)
    assert kept_normal((0.0, 0.0, 1.0), (0.0, 1.0, 1.0)) == (0.0, 1.0, 1.0)
    assert kept_normal(None, (1, 0, 0)) == (1, 0, 0)
    assert file_corners([1, 2, 3], False) == [3, 2, 1] and file_corners([1, 2, 3], True) == [1, 2, 3]
    rgb = bytes([255, 0, 0, 0, 255, 0, 0, 0, 255, 200, 200, 200] * 3)
    pcx = pcx_bytes(4, 3, rgb)
    assert pcx[0] == 10 and pcx[3] == 8 and pcx[65] == 3
    assert read_pcx(pcx) == (4, 3, rgb)
    png = png_bytes(4, 3, rgb)
    assert png[16:26] == struct.pack(">IIBB", 4, 3, 8, 2) and zlib.decompress(png[41:-16])[1:13] == rgb[:12]
    assert scaled_rgb(4, 3, rgb, 2) == rgb[:3] + rgb[6:9] + rgb[:3] + rgb[6:9]
    eight = bytearray(128)
    struct.pack_into("<4B4H", eight, 0, 10, 5, 1, 8, 0, 0, 1, 0)
    struct.pack_into("<BH", eight, 65, 1, 2)
    eight += bytes([0xC2, 1]) + b"\x0c" + bytes(3) + bytes([9, 8, 7]) + bytes(762)
    assert read_pcx(bytes(eight)) == (2, 1, bytes([9, 8, 7, 9, 8, 7]))
    assert clean_name("My Post.001") == "my_post_001" and clean_name("cone-2") == "cone-2"
    assert stem("checker.001") == "checker"
    text = assets_toml([("m", "M", ["p"], None, {"group": "Poles"})],
                       [("p", {"surface": ["tarmac", "tarmac", "grass", "grass"], "draw": "added"}), "q"])
    assert 'group = "Poles"\npictures = ["p"]' in text and 'surface = ["tarmac", "tarmac", "grass", "grass"]\ndraw' in text
    assert game_picture(0x10000 | 1826, {}) == 1826 and game_picture(0xC3, {}) == 0x7A8
    assert game_picture(5, {5: 77}) == 77 and game_picture(144, {}) == 144 and not drawn(2 << 16)
    packed = PACKED_MAGIC + bytes(8) + struct.pack("<I", 4)
    # 1101 + 17 bits of 5, 10 + 8 bits of 0 (the last again), 0 (a zero), 1110 + sign + 27 bits of -2
    stream = "1101" + format(5, "017b") + "10" + "0" * 8 + "0" + "1110" + "1" + format((1 << 27) - 2, "027b")
    stream += "0" * (-len(stream) % 32)
    packed += b"".join(struct.pack("<I", int(stream[i:i + 32], 2)) for i in range(0, len(stream), 32))
    assert struct.unpack("<4i", unpack(packed)) == (5, 5, 0, -2)
    assert surface_text("gravel") == "gravel" and surface_text("a, b,c,d") == ["a", "b", "c", "d"]
    if tomllib is not None:
        assert tomllib.loads(text)["picture"][1] == {"name": "q"}
        here = os.path.dirname(os.path.abspath(__file__))
        mods = os.path.join(here, "..", "..", "mods")
        pack = os.path.join(mods, "rc2k_test_pack")
        if os.path.isdir(pack):
            _self_test_pack(pack)
    _self_test_course()
    print("self-test ok")


def _self_test_course():
    """The course's look on made-up files: a stage table, a texture info and a course of one two-sided quad with a
    picture over it, then the extended container's own corners."""
    table = bytearray(TABLE_SIZE)
    struct.pack_into("<2I", table, TEXTURE_KINDS_AT + 4, 210 * 16 + 3, 420 * 16)  # textures 1 and 2
    struct.pack_into("<3I", table, DARK_COLOUR_AT, 10, 20, 30)
    struct.pack_into("<3I", table, LIT_COLOUR_AT, 210, 20, 0)
    struct.pack_into("<I", table, TINTS_AT + 4, 0x00FF8000)  # texture 1: red full, green half, blue none
    info = bytearray(INFO_SIZE)
    first = (210 * 16 + 3) * KIND_RECORD
    struct.pack_into("<8H", info, first, 0, 0, 0x7F00, 0, 0, 0x7F00, 0x7F00, 0x7F00)
    over = 420 * 16 * KIND_RECORD
    struct.pack_into("<8H", info, over, 0, 0, 0x4000, 0, 0, 0x4000, 0x4000, 0x4000)
    info[over + OVER_BLEND_AT] = SHADOW
    struct.pack_into("<2H2H", info, over + PLACE_AT, 0, 0, 0x3FFF, 0x3FFF)
    info[over + MIRROR_AT] = MIRROR_ACROSS
    textures = stage_textures(bytes(table), {"kinds": [], "records": {}, "traits": {}}, bytes(info))
    assert textures[1][0] == 210 * 16 + 3 and textures[1][2] == 0x00FF8000 and textures[0][0] == 0
    # The record's corners in order 0, turned by order 1 (corners 0 and 1 swap their pairs), doubled for 400 .. 799.
    rec = textures[1][1]
    assert corner_uvs(rec, 210, 0, None)[1] == (0x7F00 / 65536.0, 0.0)
    assert corner_uvs(rec, 210, 1, None)[0] == (0x7F00 / 65536.0, 0.0)
    assert corner_uvs(textures[2][1], 420, 0, None)[3] == (0.5, 0.5)
    assert window_of(textures[2][1], 420, False) == (0.0, 0.0, 0.5, 0.5, True, False)
    assert window_of(rec, 210, False) is None
    # Laid from the world: x and z (16.16) shifted by (mapping & 3) + 2, less the first corner's whole pages.
    world = bytearray(KIND_RECORD)
    world[MAPPING_AT] = 1
    uv = corner_uvs(bytes(world), 5, 0, lambda k: ((70 + k) << 16, 3 << 16))
    assert uv[0] == ((70 << 19) % (1 << 24) / PAGE, (3 << 19) / PAGE) and uv[1][0] - uv[0][0] == 8 / 256.0
    lights = light_colours(bytes(table))
    assert lights[0] == (10, 20, 30) and lights[255] == (210, 20, 0) and lights[128] == (110, 20, 15)
    assert shaded((255, 255, 255), 0) == (254, 254, 254) and shaded((255, 255, 255), 0x00FF8000) == (253, 126, 0)
    # A course: header, no cell records, one quad of texture 1 with texture 2 over it (two-sided), four points.
    course = bytearray(COURSE_HEADER)
    struct.pack_into("<3I", course, 4, 0, 1, 4)
    face = bytearray(COURSE_FACE)
    face[0], face[1], face[SECOND_TEXTURE_AT], face[SECOND_KIND_AT] = TWO_SIDED | 0, 1, 2, 0
    struct.pack_into("<4I", face, 4, 0, 1, 2, 3)
    face[LIGHTS_AT:LIGHTS_AT + 4] = bytes([0, 255, 128, 255])
    face[OVER_AT:OVER_AT + 4] = bytes([0, 64, 128, 255])
    face[BACK_LIGHTS_AT:BACK_LIGHTS_AT + 4] = bytes([1, 2, 3, 4])
    course += face
    for x, z in ((0, 0), (1, 0), (0, 1), (1, 1)):
        course += struct.pack("<3i", x << 16, 0, z << 16)
    look = course_look(bytes(course), bytes(table), bytes(info))
    front = [t for t in look["triangles"] if not t["back"]]
    back = [t for t in look["triangles"] if t["back"]]
    assert [t["points"] for t in front] == [[0, 1, 2], [3, 2, 1]]
    # The back: corners turned over (0 with 1, 2 with 3), each point keeping its place on the first picture; the
    # lights by slot from the back's row.
    assert [t["points"] for t in back] == [[1, 0, 3], [2, 3, 0]]
    assert back[0]["uv"][0] == front[0]["uv"][1] and back[0]["light"] == [1, 2, 3]
    assert front[0]["first"] == (210, None) and front[0]["over"] == (420, window_of(textures[2][1], 420, False))
    assert front[0]["blend"] == SHADOW and front[1]["strength"] == [255, 128, 64]
    assert front[0]["colour"][1] == shaded(lights[255], 0x00FF8000)
    # The extended container: the course in "COUR", a texture past 255 and the face's own corners (the picture
    # over its own with `OVER_PICTURE`).
    course[COURSE_HEADER + 1], course[COURSE_HEADER + HIGH_TEXTURES_AT] = 0, 0x01  # the first texture: 256
    sections = [(b"COUR", bytes(course)), (b"TKND", struct.pack("<2I", 1, 210 * 16 + 3)),
                (b"FPIC", struct.pack("<I9I9I", 2, 0, *([1 << 24] * 8), OVER_PICTURE, *([2 << 24] * 8)))]
    container = CONTAINER_MAGIC + struct.pack("<I", len(sections))
    for tag, body in sections:
        container += tag + struct.pack("<I", len(body)) + body
    look = course_look(container, bytes(table), bytes(info))
    assert look["triangles"][0]["uv"] == [(1.0, 1.0)] * 3 and look["triangles"][0]["over_uv"] == [(2.0, 2.0)] * 3
    assert len(look["textures"]) == 257 and look["triangles"][0]["first"] == (210, None)
    assert keyed_alpha(bytes([255, 3, 250, 255, 8, 255, 0, 0, 0])) == bytes([0, 255, 255])
    info = course_info(lambda name: {"a/textinfo": b"\x01" * 0x1F4000}.get(name))
    assert info[INFO_LINE_FEEDS_AT] == 0x0A and info[INFO_TAIL[1]] == 1 and info[0x1F4000] == 0


def _check_game_stages(game):
    """Every stage of the game's folder `game` read as the course import reads it (no file of the game is kept)."""
    files = game_files(game)
    if files is None:
        raise SystemExit("%s is not the game's folder" % game)

    def read(name):
        path = find_path(files, name)
        return open(path, "rb").read() if path else None

    info = course_info(read)
    levels = find_path(files, "levels")
    for name in sorted(os.listdir(levels)):
        folder = os.path.join(levels, name)
        table = find_path(folder, "localdat")
        data = find_path(folder, "cdat00c.sq")
        if not (table and data):
            continue
        look = course_look(unpack(open(data, "rb").read()), open(table, "rb").read(), info, stage_number_of(folder))
        pictures = {t[part][0] for t in look["triangles"] for part in ("first", "over") if t[part]}
        missing = sorted(n for n in pictures if picture_path(files, n) is None)
        print("%s: %d triangles, pictures missing: %s" % (name, len(look["triangles"]), missing or "none"))


def _self_test_pack(pack):
    """The sample pack's files: every model reads, and written again from what was read is the same file; every
    picture reads, and written again is the same file."""
    mod = ModFolder(pack)
    for entry in mod.models:
        path = mod.model_file(entry["name"])
        data = open(path, "rb").read()
        model = read_ro3(data)
        assert mod.model_entry_of(path) is entry
        faces = [{"corners": f["corners"], "place": None, "word": f["word"], "normal": f["normal"]} for f in model["faces"]]
        assert build_ro3(model["points"], faces) == data, path
    for entry in mod.pictures:
        data = open(mod.picture_file(entry["name"]), "rb").read()
        assert pcx_bytes(*read_pcx(data)) == data, entry["name"]


try:
    import bpy  # noqa: F401
    import numpy
except ImportError:
    bpy = None

if bpy:
    from bpy_extras.io_utils import ExportHelper, ImportHelper

    def picture_node(material):
        """The node of the picture a material's faces are drawn with: the image that feeds its Base Color (through the
        shade and the mud shown on it, if any), else its first image."""
        if not material or not material.node_tree or (bpy.app.version < (5, 0, 0) and not material.use_nodes):
            return None
        nodes = [n for n in material.node_tree.nodes
                 if n.type == "TEX_IMAGE" and n.image and not n.name.startswith(MUD_NODE)]
        for node in nodes:
            if any(l.to_socket.name == "Base Color" or l.to_node.name in (MUD_NODE, SHADE_NODE) for l in node.outputs[0].links):
                return node
        return nodes[0] if nodes else None

    def material_image(material):
        """The picture a material's faces are drawn with, or None."""
        node = picture_node(material)
        return node.image if node else None

    def image_pixels(image):
        """The image's pixels as an array of bytes: rows (the top one first), columns, RGBA."""
        width, height = image.size
        if not width or not height:
            raise ValueError("the image %s has no pixels" % image.name)
        pixels = numpy.empty(width * height * 4, dtype=numpy.float32)
        image.pixels.foreach_get(pixels)
        return numpy.clip(pixels.reshape(height, width, 4)[::-1] * 255.0 + 0.5, 0, 255).astype(numpy.uint8)

    def image_rgb(image):
        """The image's width, height and pixels (RGB bytes, the top row first)."""
        width, height = image.size
        return width, height, image_pixels(image)[:, :, :3].tobytes()

    def is_keyed(pixels):
        """Which pixels have the game's see-through colour (as `keyed_alpha`)."""
        return (pixels[:, :, :3] & 0xF8 == (0xF8, 0, 0xF8)).all(axis=2)

    def has_own_alpha(pixels):
        """Whether an image is see-through anywhere but where the game's see-through colour makes it so."""
        return bool((pixels[:, :, 3][~is_keyed(pixels)] < 255).any())

    def keyed_rgb(pixels):
        """The pixels (`image_pixels`) as RGB bytes for a file without alpha: what is more clear than solid has the
        game's see-through colour."""
        return numpy.where(pixels[:, :, 3:] < 128, numpy.uint8(SEE_THROUGH), pixels[:, :, :3]).tobytes()

    def write_picture(folder, name, image):
        """Writes an image as the mod's picture `name`: the PCX of 256 x 256 the game needs and, of an image that is
        bigger or has an alpha of its own, a PNG of its own size beside it, which the game shows in its place. Returns
        what the user should know, or None."""
        pixels = image_pixels(image)
        height, width = pixels.shape[:2]
        path = os.path.join(folder, "pictures", name)
        with open(path + ".pcx", "wb") as f:
            f.write(pcx_bytes(PICTURE_SIDE, PICTURE_SIDE, scaled_rgb(width, height, keyed_rgb(pixels), PICTURE_SIDE)))
        alpha = has_own_alpha(pixels)
        if alpha:
            # The game goes by the alpha alone in a PNG that has one: what is painted magenta is made clear in it.
            pixels[:, :, 3][is_keyed(pixels)] = 0
        if alpha or max(width, height) > PICTURE_SIDE:
            with open(path + ".png", "wb") as f:
                f.write(png_bytes(width, height, (pixels if alpha else pixels[:, :, :3]).tobytes(), alpha))
        elif os.path.exists(path + ".png"):
            return ("the image %s is no bigger than %d x %d, but the game shows pictures/%s.png, which is still in the "
                    "mod: delete it to see this image" % (image.name, PICTURE_SIDE, PICTURE_SIDE, name))
        return None

    def face_attribute(mesh, name, index):
        """A face attribute's value on a face (a tuple for a vector), or None when the mesh has none."""
        return element_attribute(mesh, name, "FACE", index)

    def element_attribute(mesh, name, domain, index):
        """The same for a face or a corner (`domain`: FACE or CORNER)."""
        attribute = mesh.attributes.get(name)
        if attribute is None or attribute.domain != domain:
            return None
        if attribute.data_type == "FLOAT_VECTOR":
            return tuple(attribute.data[index].vector)
        return attribute.data[index].value

    def mesh_model(obj, depsgraph, images):
        mesh = obj.evaluated_get(depsgraph).to_mesh()
        uv = mesh.uv_layers.active
        points = [blender_to_game(v.co) for v in mesh.vertices]
        faces = []
        for poly in mesh.polygons:
            material = obj.material_slots[poly.material_index].material if obj.material_slots else None
            # A material of a picture of the game (an imported model's) writes its word, not the image.
            kept = material.get(GAME_PICTURE) if material else None
            image = material_image(material) if kept is None else None
            if image is not None:
                # The picture's properties are the first material's that wears the image.
                images.setdefault(image.name, (image, material))
            corners = []
            for loop in poly.loop_indices:
                u, v = (uv.data[loop].uv if uv else (0.0, 0.0))
                corners.append((mesh.loops[loop].vertex_index, u * PICTURE_SIDE, (1.0 - v) * PICTURE_SIDE))
            corners = mirrored_corners(corners)
            normal = kept_normal(face_attribute(mesh, NORMAL_ATTRIBUTE, poly.index), blender_to_game(poly.normal))
            word = kept if kept is not None else face_attribute(mesh, TEXTURE_ATTRIBUTE, poly.index)
            faces.append({"corners": corners, "place": None, "word": (word or 0) & 0xFFFFFFFF, "normal": normal,
                          "image": image})
        obj.evaluated_get(depsgraph).to_mesh_clear()
        return points, faces

    def picture_props(material):
        """What a `[[picture]]` says, from the custom properties of the material that wears the picture."""
        return {"title": material.get("rc2k_title"), "surface": surface_text(material.get("rc2k_surface")),
                "draw": material.get("rc2k_draw")}

    class ExportPack(bpy.types.Operator, ExportHelper):
        bl_idname = "export_scene.rc2k_assets"
        bl_label = "Rally Championship asset pack"
        filename_ext = ".toml"
        filter_glob: bpy.props.StringProperty(default="*assets.toml", options={"HIDDEN"})

        def execute(self, context):
            folder = os.path.dirname(self.filepath)
            try:
                check_mod_folder(folder)
            except ValueError as why:
                self.report({"ERROR"}, str(why))
                return {"CANCELLED"}
            objects = [o for o in context.selected_objects if o.type == "MESH"] or [
                o for o in context.view_layer.active_layer_collection.collection.all_objects if o.type == "MESH"]
            if not objects:
                self.report({"ERROR"}, "no meshes: select the pack's meshes")
                return {"CANCELLED"}
            os.makedirs(os.path.join(folder, "models"), exist_ok=True)
            os.makedirs(os.path.join(folder, "pictures"), exist_ok=True)
            depsgraph = context.evaluated_depsgraph_get()
            models, written = [], {}
            for obj in objects:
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
                for key, worn in per_model.items():
                    written.setdefault(stem(key), worn)
                models.append((
                    name,
                    obj.get("rc2k_title", obj.name),
                    [stem(k) for k in order],
                    obj.get("rc2k_behaves_like"),
                    {
                        "group": obj.get("rc2k_group"),
                        "hit": obj.get("rc2k_hit"),
                        "reach": obj.get("rc2k_reach"),
                        "sound": obj.get("rc2k_sound"),
                        "fades_at": obj.get("rc2k_fades_at"),
                    },
                ))
            # Pictures no model wears whose material is marked to be in the pack (a road's picture, say).
            for material in bpy.data.materials:
                image = material_image(material)
                if material.get("rc2k_picture") and image is not None:
                    written.setdefault(stem(image.name), (image, material))
            for name, (image, _) in written.items():
                note = write_picture(folder, name, image)
                if note:
                    self.report({"WARNING"}, note)
            with open(os.path.join(folder, "assets.toml"), "w") as f:
                f.write(assets_toml(models, [(n, picture_props(written[n][1])) for n in sorted(written)]))
            manifest = os.path.join(folder, "mod.toml")
            if not os.path.exists(manifest):
                mod_id = clean_name(os.path.basename(folder))
                with open(manifest, "w") as f:
                    f.write('id = "%s"\nname = "%s"\nversion = "1.0.0"\nauthor = "unknown"\n' % (mod_id, mod_id))
            self.report({"INFO"}, "%d model(s), %d picture(s) written to %s" % (len(models), len(written), folder))
            return {"FINISHED"}

    # ---- import ----

    def picture_image(name, path):
        """A Blender image of a picture file (PCX or PNG), packed into the .blend, named `name`. The game's see-through
        colour (`keyed_alpha`) is clear in the image's alpha, where the picture has none of its own (a PNG of 32 bits
        keeps its alpha); the colours stay as they are, so the picture exports unchanged."""
        if path.lower().endswith(".pcx"):
            with open(path, "rb") as f:
                width, height, rgb = read_pcx(f.read())
            image = bpy.data.images.new(name, width, height, alpha=True)
            alpha = keyed_alpha(rgb)
            pixels = [0.0] * (width * height * 4)
            for y in range(height):
                row = (height - 1 - y) * width  # Blender keeps the bottom row first
                for x in range(width):
                    at = y * width + x
                    to = (row + x) * 4
                    pixels[to:to + 4] = (rgb[3 * at] / 255.0, rgb[3 * at + 1] / 255.0, rgb[3 * at + 2] / 255.0,
                                         alpha[at] / 255.0)
            image.pixels = pixels
        else:
            image = bpy.data.images.load(path)
            image.name = name
            if image.depth < 32:
                # No alpha in the file: the game keys such a picture by colour.
                width, height, rgb = image_rgb(image)
                pixels = numpy.empty(width * height * 4, dtype=numpy.float32)
                image.pixels.foreach_get(pixels)
                alpha = numpy.frombuffer(bytes(keyed_alpha(rgb)), dtype=numpy.uint8).reshape(height, width)[::-1]
                pixels[3::4] = alpha.ravel() / 255.0
                image.pixels.foreach_set(pixels)
        # The colour of a clear texel is kept: the alpha is a channel of its own, straight, not premultiplied into the colour.
        image.alpha_mode = "STRAIGHT"
        image.pack()
        return image

    def picture_rgb(path):
        """A picture file's width, height and pixels (RGB bytes, the top row first), as the file has them."""
        if path.lower().endswith(".pcx"):
            with open(path, "rb") as f:
                return read_pcx(f.read())
        image = bpy.data.images.load(path)
        try:
            return image_rgb(image)
        finally:
            bpy.data.images.remove(image)

    def picture_material(image, name=None):
        """The material of a picture: its Image Texture feeding Base Color (reused when it is there)."""
        name = name or "rc2k " + image.name
        mat = bpy.data.materials.get(name)
        if mat and material_image(mat) == image and GAME_PICTURE not in mat:
            return mat
        mat = bpy.data.materials.new(name)
        if bpy.app.version < (5, 0, 0):
            mat.use_nodes = True
        node = mat.node_tree.nodes.new("ShaderNodeTexImage")
        node.image = image
        node.interpolation = "Closest"
        node.location = (-400, 200)
        mat.node_tree.links.new(node.outputs["Color"], mat.node_tree.nodes["Principled BSDF"].inputs["Base Color"])
        see_through_magenta(mat)
        # The game draws a face from one side only (the side it winds counter-clockwise from): a car has inner and
        # outer faces at one place, so Blender must hide the back of a face too, to show what the game shows.
        mat.use_backface_culling = True
        return mat

    def game_picture_material(image, value):
        """The material of faces drawn with a picture of the game that is not to be exported with the model: it
        shows the picture, and its `rc2k_game_picture` property is what the exporter writes for its faces instead
        (the face's texture word, or a car face's picture)."""
        name = "rc2k game %s" % image.name
        mat = bpy.data.materials.get(name)
        if mat is None or mat.get(GAME_PICTURE) != value:
            mat = picture_material(image, name)
            mat[GAME_PICTURE] = value
        return mat

    def dressed_material(mat, shine, shade):
        """`mat` with a car's `shine` and `shade` as its properties: a copy named after those that are not 0, reused when
        it is there. A face with no picture (`mat` None) has a material of its own."""
        wanted = {SHINE: shine, SHADE: shade}
        if mat is None:
            mat = bpy.data.materials.get(NO_PICTURE) or bpy.data.materials.new(NO_PICTURE)
        name = " ".join([mat.name] + ["%s %d" % (key[len("rc2k_"):], value) for key, value in wanted.items() if value])
        dressed = bpy.data.materials.get(name)
        if (dressed is None or material_image(dressed) != material_image(mat)
                or dressed.get(GAME_PICTURE) != mat.get(GAME_PICTURE)
                or any(dressed.get(key, value) != value for key, value in wanted.items())):
            dressed = mat.copy()
            dressed.name = name
        for key, value in wanted.items():
            dressed[key] = value
        return dressed

    def see_through_magenta(mat):
        """Makes the material show the game's see-through colour (magenta, which the game draws as clear in every
        picture) as clear in Blender: the picture's alpha (clear where the game keys, see `picture_image`) feeds the
        Principled BSDF's alpha, and the material's render method is one that shows alpha (Dithered, hashed, so
        faces keep their order). The solid view's textures use the picture's own alpha too. Only what Blender shows
        changes: the exporter reads the picture's colours, not its alpha."""
        nodes, links = mat.node_tree.nodes, mat.node_tree.links
        picture = next(n for n in nodes if n.type == "TEX_IMAGE")
        links.new(picture.outputs["Alpha"], nodes["Principled BSDF"].inputs["Alpha"])
        if hasattr(mat, "surface_render_method"):
            mat.surface_render_method = "DITHERED"
        else:
            mat.blend_method = "HASHED"
        if hasattr(mat, "use_transparent_shadow"):
            mat.use_transparent_shadow = True  # clear texels cast no shadow

    def model_mesh(name, points, faces, images, to_blender, origin=(0.0, 0.0, 0.0), extra_normals=None, edges=(),
                   dress=None):
        """A mesh of a read model's faces: `points` in the file's axes, `to_blender` turning a point into Blender's;
        `images[i]` the image of face i, or (image, value) for a picture of the game whose value the exporter writes
        (`game_picture_material`), or None (no picture: its texture word kept in `rc2k_texture`); `origin` taken
        off every point (the object stands there). `extra_normals` (name, list) adds a second normal attribute;
        `edges` are lines (a game file's faces of two corners); `dress` a (shine, shade) of each face
        (`dressed_material`). `to_blender` is one of the axis rule's mappings (all
        mirrors), so each face's corners are taken the other way round (`mirrored_corners`)."""
        mesh = bpy.data.meshes.new(name)
        verts = []
        for p in points:
            b = to_blender(p)
            verts.append((b[0] - origin[0], b[1] - origin[1], b[2] - origin[2]))
        mesh.from_pydata(verts, list(edges), [[c[0] for c in mirrored_corners(f["corners"])] for f in faces])
        uv = mesh.uv_layers.new(name="UVMap")
        loop = 0
        for f in faces:
            for _, u, v in mirrored_corners(f["corners"]):
                uv.data[loop].uv = (u / PICTURE_SIDE, 1.0 - v / PICTURE_SIDE)
                loop += 1
        slots = {}
        for i, f in enumerate(faces):
            image = images[i]
            # An image, a (picture of the game, the value kept for the exporter) pair, or None.
            key = (image[0].name, image[1]) if isinstance(image, tuple) else image.name if image else None
            look = dress[i] if dress else None
            key = (key, look)
            if key not in slots:
                slots[key] = len(mesh.materials)
                material = (game_picture_material(*image) if isinstance(image, tuple)
                            else picture_material(image) if image else None)
                mesh.materials.append(dressed_material(material, *look) if look else material)
            mesh.polygons[i].material_index = slots[key]
        normal = mesh.attributes.new(NORMAL_ATTRIBUTE, "FLOAT_VECTOR", "FACE")
        for i, f in enumerate(faces):
            normal.data[i].vector = f["normal"] if f["normal"] is not None else (0.0, 0.0, 0.0)
        if extra_normals:
            other = mesh.attributes.new(extra_normals[0], "FLOAT_VECTOR", "FACE")
            for i, n in enumerate(extra_normals[1]):
                other.data[i].vector = n if n is not None else (0.0, 0.0, 0.0)
        if any(img is None and f["word"] for img, f in zip(images, faces)):
            word = mesh.attributes.new(TEXTURE_ATTRIBUTE, "INT", "FACE")
            for i, f in enumerate(faces):
                value = f["word"] if images[i] is None else 0
                word.data[i].value = value - (1 << 32) if value >= 1 << 31 else value
        mesh.update()
        return mesh

    def mod_images(mod, names, images):
        """The images of a model's picture list (None where the picture is not found); `images` caches by name."""
        out = []
        for name in names:
            if name not in images:
                path = mod.shown_picture_file(name) if mod else None
                images[name] = picture_image(name.replace("/", "_"), path) if path else None
            out.append(images[name])
        return out

    def import_mod_model(path, mod, entry, images, collection):
        """One model of a mod as a mesh object: its pictures by its entry's list, its properties."""
        with open(path, "rb") as f:
            model = read_ro3(f.read())
        listed = mod_images(mod, entry.get("pictures", []), images) if entry else []
        faces_images = []
        for f in model["faces"]:
            word = f["word"]
            place = word & 0x7FFF
            local = word & (PICTURE_FLAG | LOCAL_FLAG) == PICTURE_FLAG | LOCAL_FLAG
            faces_images.append(listed[place] if local and place < len(listed) else None)
        name = entry["name"] if entry else os.path.splitext(os.path.basename(path))[0]
        mesh = model_mesh(name, model["points"], model["faces"], faces_images, game_to_blender)
        obj = bpy.data.objects.new(name, mesh)
        collection.objects.link(obj)
        if entry:
            if entry.get("title") and entry["title"] != name:
                obj["rc2k_title"] = entry["title"]
            for key in ("group", "hit", "reach"):
                if key in entry:
                    obj["rc2k_" + key] = entry[key]
            for key in ("behaves_like", "sound", "fades_at"):
                if key in entry:
                    obj["rc2k_" + key] = int(entry[key])
        return obj

    def picture_entry_props(material, entry):
        """A `[[picture]]`'s title, surface and draw as the custom properties of the material that wears it."""
        if entry.get("title") and entry["title"] != entry["name"]:
            material["rc2k_title"] = entry["title"]
        surface = entry.get("surface")
        if surface:
            material["rc2k_surface"] = ", ".join(surface) if isinstance(surface, list) else surface
        if entry.get("draw"):
            material["rc2k_draw"] = entry["draw"]

    def new_collection(context, name):
        collection = bpy.data.collections.new(name)
        context.scene.collection.children.link(collection)
        return collection

    def make_active(context, collection):
        layer = context.view_layer.layer_collection.children.get(collection.name)
        if layer:
            context.view_layer.active_layer_collection = layer

    def remembered_game_folder(context):
        """The game folder kept in the extension's preferences ("" when none, or when the add-on runs on its own,
        not as the extension)."""
        entry = context.preferences.addons.get(__package__) if __package__ else None
        return entry.preferences.game_folder if entry else ""

    def remember_game_folder(context, folder):
        """Keeps `folder` as the extension's game folder (when it is the game's and not what is kept). Blender saves
        preferences by itself when it closes (if the user lets it), but a value set from Python does not mark them
        changed, so they are saved here at once, only when the user's "Auto-Save Preferences" is on."""
        entry = context.preferences.addons.get(__package__) if __package__ else None
        folder = os.path.abspath(bpy.path.abspath(folder)) if folder else ""
        if entry is None or not folder or game_files(folder) is None or entry.preferences.game_folder == folder:
            return
        entry.preferences.game_folder = folder
        if context.preferences.use_preferences_save:
            bpy.ops.wm.save_userpref()

    def remembered_program(context):
        """The game's program the user chose ("" for none): from the extension's preferences, or this session's when the
        add-on runs on its own."""
        entry = context.preferences.addons.get(__package__) if __package__ else None
        return bpy.path.abspath(entry.preferences.game_program) if entry else context.window_manager.get("rc2k_program", "")

    def remember_program(context, path):
        """Keeps `path` as the game's program, in the preferences as `remember_game_folder` does."""
        entry = context.preferences.addons.get(__package__) if __package__ else None
        if entry is None:
            context.window_manager["rc2k_program"] = path
            return
        entry.preferences.game_program = path
        if context.preferences.use_preferences_save:
            bpy.ops.wm.save_userpref()

    def pick_in_game_folder(operator, context, *inside):
        """Opens the file picker of an import in the remembered game folder (in `inside` of its `files`), when there
        is one and the picker has no place of its own yet."""
        folder = remembered_game_folder(context)
        files = game_files(folder) if folder else None
        if files and not operator.filepath:
            operator.filepath = os.path.join(files, *inside) + os.sep
        context.window_manager.fileselect_add(operator)
        return {"RUNNING_MODAL"}

    class ImportModel(bpy.types.Operator, ImportHelper):
        """A model file (.ro3) as a mesh, with its pictures from the mod's assets.toml (or the game's)"""
        bl_idname = "import_scene.rc2k_model"
        bl_label = "Rally Championship model"
        filename_ext = ".ro3"
        filter_glob: bpy.props.StringProperty(default="*.ro3;*.RO3", options={"HIDDEN"})
        files: bpy.props.CollectionProperty(type=bpy.types.OperatorFileListElement, options={"HIDDEN", "SKIP_SAVE"})
        directory: bpy.props.StringProperty(subtype="DIR_PATH", options={"HIDDEN", "SKIP_SAVE"})

        def invoke(self, context, event):
            return pick_in_game_folder(self, context, "a")

        def execute(self, context):
            paths = [os.path.join(self.directory, f.name) for f in self.files if f.name] or [self.filepath]
            try:
                collection = context.view_layer.active_layer_collection.collection
                for path in paths:
                    files = game_root(path)
                    if files:
                        import_game_model(files, path, collection)
                        remember_game_folder(context, os.path.dirname(files))
                        continue
                    folder = mod_folder_of(path)
                    mod = ModFolder(folder) if folder else None
                    import_mod_model(path, mod, mod.model_entry_of(path) if mod else None, {}, collection)
            except (ValueError, OSError) as why:
                self.report({"ERROR"}, str(why))
                return {"CANCELLED"}
            self.report({"INFO"}, "%d model(s) imported" % len(paths))
            return {"FINISHED"}

    class ImportPack(bpy.types.Operator, ImportHelper):
        """Every model and picture of a mod's assets.toml"""
        bl_idname = "import_scene.rc2k_assets"
        bl_label = "Rally Championship asset pack"
        filename_ext = ".toml"
        filter_glob: bpy.props.StringProperty(default="*assets.toml", options={"HIDDEN"})

        def execute(self, context):
            try:
                count = import_pack(context, os.path.dirname(self.filepath))
            except (ValueError, OSError) as why:
                self.report({"ERROR"}, str(why))
                return {"CANCELLED"}
            self.report({"INFO"}, "%d model(s) imported" % count)
            return {"FINISHED"}

    def import_pack(context, folder):
        """Every model of a mod's `assets.toml` into a new collection named by the folder; a picture no model wears
        is kept as a material marked `rc2k_picture`. Returns the number of models."""
        mod = ModFolder(folder)
        collection = new_collection(context, os.path.basename(os.path.normpath(folder)))
        images = {}
        for n, entry in enumerate(mod.models):
            path = mod.model_file(entry["name"])
            if path is None:
                raise ValueError("the model %s has no file in %s" % (entry["name"], folder))
            # Side by side to look at (where an object stands is not exported).
            import_mod_model(path, mod, entry, images, collection).location.x = 2.0 * n
        for entry in mod.pictures:
            name = entry["name"]
            worn = name in images
            image = mod_images(mod, [name], images)[0]
            if image is None:
                raise ValueError("the picture %s has no file in %s" % (name, folder))
            material = picture_material(image)
            picture_entry_props(material, entry)
            if not worn:
                material["rc2k_picture"] = True
                material.use_fake_user = True
        make_active(context, collection)
        return len(mod.models)

    # ---- the game's own files ----

    def game_model_parts(model):
        """A game model's faces drawn in its ordinary look (variants 0 and 1), and its faces of two corners as
        lines; the faces of the other looks are left out."""
        faces = [f for f in model["faces"] if drawn(f["word"]) and len(f["corners"]) >= 3]
        edges = [(f["corners"][0][0], f["corners"][1][0]) for f in model["faces"]
                 if len(f["corners"]) == 2 and f["corners"][0][0] != f["corners"][1][0]]
        return faces, edges

    def game_image(files, number, cache):
        """The image of the game's picture `number` (`txnnnn`), or None when the game has no such file."""
        if number not in cache:
            path = picture_path(files, number)
            cache[number] = picture_image("tx%04d" % number, path) if path else None
        return cache[number]

    def import_game_model(files, path, collection, skins=None, cache=None):
        """A model of the game's files as a mesh, with the game's pictures (`skins`: a stage's lists); a car's
        kinds in a car's axes, the rest as any model (as it stands on a stage, and as the exporter writes back)."""
        with open(path, "rb") as f:
            model = read_ro3(f.read())
        cache = {} if cache is None else cache
        kind = kind_of_file(path)
        faces, edges = game_model_parts(model)
        images = [game_image(files, game_picture(f["word"], skins or {}), cache) for f in faces]
        name = "obj%04d" % kind if kind is not None else os.path.splitext(os.path.basename(path))[0].lower()
        axes = car_file_to_blender if kind in CAR_KINDS else game_to_blender
        mesh = model_mesh(name, model["points"], faces, images, axes, edges=edges)
        obj = bpy.data.objects.new(name, mesh)
        collection.objects.link(obj)
        return obj

    # ---- a stage's course ----

    # The course mesh's layers: the first picture's and the picture over's coordinates, the corners' light (the
    # game's lit look, a colour), how strongly the picture over shows at each corner, and each triangle's face
    # number in the course file and whether it is a two-sided face's back.
    COURSE_UV, OVER_UV, LIGHT_LAYER, STRENGTH_LAYER = "UVMap", "UVOver", "Light", "rc2k_over_strength"
    FACE_LAYER, BACK_LAYER = "rc2k_face", "rc2k_back"

    def course_image(number, places, cache):
        """The image of picture `number` for the course, its magenta clear and black (as the game keys it, so that a
        smooth filter darkens the edge rather than tinting it), packed into the .blend: the
        first of `places` (folders searched: the stage's own, then the game's) that has it, or None."""
        if number not in cache:
            cache[number] = None
            for find in places:
                path = find(number)
                if not path:
                    continue
                with open(path, "rb") as f:
                    width, height, rgb = read_pcx(f.read())
                alpha = keyed_alpha(rgb)
                image = bpy.data.images.new("rc2k course tx%04d" % number, width, height, alpha=True)
                pixels = [0.0] * (width * height * 4)
                for y in range(height):
                    row = (height - 1 - y) * width  # Blender keeps the bottom row first
                    for x in range(width):
                        at = y * width + x
                        to = (row + x) * 4
                        if alpha[at]:
                            pixels[to:to + 4] = (rgb[3 * at] / 255.0, rgb[3 * at + 1] / 255.0,
                                                 rgb[3 * at + 2] / 255.0, 1.0)
                image.pixels.foreach_set(pixels)
                image.pack()
                cache[number] = image
                break
        return cache[number]

    def windowed_uv(nodes, links, uv, window, texels, x):
        """The coordinates `uv` (a socket) wrapped into the picture's own place (`window_of`), mirrored on the axes
        it says, held half a texel inside it: in the game's coordinates (v from the top), so v is turned over
        before and after."""
        split = nodes.new("ShaderNodeSeparateXYZ")
        split.location = (x, 0)
        links.new(uv, split.inputs[0])
        parts = []
        for axis in range(2):
            at = split.outputs[axis]
            if axis == 1:
                flip = nodes.new("ShaderNodeMath")
                flip.operation = "SUBTRACT"
                flip.inputs[0].default_value = 1.0
                links.new(at, flip.inputs[1])
                at = flip.outputs[0]
            least, past = window[axis], window[axis + 2]
            size = past - least
            shifted = nodes.new("ShaderNodeMath")
            shifted.operation = "SUBTRACT"
            links.new(at, shifted.inputs[0])
            shifted.inputs[1].default_value = least
            wrap = nodes.new("ShaderNodeMath")
            if window[4 + axis]:
                wrap.operation = "PINGPONG"  # turns round at each end: a period of two places
                wrap.inputs[1].default_value = size
            else:
                wrap.operation = "WRAP"
                wrap.inputs[1].default_value = size
                wrap.inputs[2].default_value = 0.0
            links.new(shifted.outputs[0], wrap.inputs[0])
            back = nodes.new("ShaderNodeMath")
            back.operation = "ADD"
            links.new(wrap.outputs[0], back.inputs[0])
            back.inputs[1].default_value = least
            margin = min(0.5 / max(texels[axis], 1.0), size * 0.5)
            clamp = nodes.new("ShaderNodeClamp")
            clamp.inputs["Min"].default_value = least + margin
            clamp.inputs["Max"].default_value = past - margin
            links.new(back.outputs[0], clamp.inputs["Value"])
            at = clamp.outputs[0]
            if axis == 1:
                flip = nodes.new("ShaderNodeMath")
                flip.operation = "SUBTRACT"
                flip.inputs[0].default_value = 1.0
                links.new(at, flip.inputs[1])
                at = flip.outputs[0]
            parts.append(at)
        join = nodes.new("ShaderNodeCombineXYZ")
        join.location = (x + 400, 0)
        links.new(parts[0], join.inputs[0])
        links.new(parts[1], join.inputs[1])
        return join.outputs[0]

    def course_layer(nodes, links, layer, image, window, y):
        """A picture of the course read at its coordinates layer: (colour, alpha) sockets, or (None, None) for a
        picture the game folder does not have (the corners' light alone is drawn)."""
        if image is None:
            return None, None
        uv = nodes.new("ShaderNodeUVMap")
        uv.uv_map = layer
        uv.location = (-1400, y)
        at = uv.outputs[0]
        if window is not None:
            at = windowed_uv(nodes, links, at, window, image.size, -1200)
        texture = nodes.new("ShaderNodeTexImage")
        texture.image = image
        texture.interpolation = "Linear"
        texture.extension = "REPEAT"
        texture.location = (-700, y)
        links.new(at, texture.inputs["Vector"])
        return texture.outputs["Color"], texture.outputs["Alpha"]

    def course_material(key, images):
        """The material of the course's triangles that `key` (first look, look over, how the over is drawn) names,
        drawn as the game draws them: unlit (an emission), the picture times the corners' light, its magenta clear;
        the picture over laid by its own coordinates, shown by the corners' strength times its own alpha: blended
        over the first, added to it, or darkening it (times one less its colour)."""
        first, over, blend = key
        name = "rc2k course %s" % "+".join(
            ["tx%04d" % look[0] + ("w" if look[1] else "") if look else "none" for look in (first, over)]
            + ["blended", "shadow", "added", "plain"][blend:blend + 1])
        mat = bpy.data.materials.get(name)
        if mat is not None and mat.get("rc2k_course_key") == repr(key):
            return mat
        mat = bpy.data.materials.new(name)
        mat["rc2k_course_key"] = repr(key)
        if bpy.app.version < (5, 0, 0):
            mat.use_nodes = True
        nodes, links = mat.node_tree.nodes, mat.node_tree.links
        nodes.clear()
        out = nodes.new("ShaderNodeOutputMaterial")
        out.location = (900, 0)
        light = nodes.new("ShaderNodeVertexColor")
        light.layer_name = LIGHT_LAYER
        light.location = (-700, -500)

        def node(kind, x, y, **inputs):
            made = nodes.new(kind)
            made.location = (x, y)
            for socket, value in inputs.items():
                if isinstance(value, bpy.types.NodeSocket):
                    links.new(value, made.inputs[socket])
                else:
                    made.inputs[socket].default_value = value
            return made

        def times(a, b, x, y):
            """Two colours multiplied (a missing one is white)."""
            if a is None or b is None:
                return a if b is None else b
            made = node("ShaderNodeMix", x, y)
            made.data_type, made.blend_type = "RGBA", "MULTIPLY"
            made.inputs["Factor"].default_value = 1.0
            links.new(a, made.inputs["A"])
            links.new(b, made.inputs["B"])
            return made.outputs["Result"]

        def emission(colour, x, y, strength=None):
            made = node("ShaderNodeEmission", x, y)
            if colour is None:
                made.inputs["Color"].default_value = (1.0, 1.0, 1.0, 1.0)
            else:
                links.new(colour, made.inputs["Color"])
            if strength is not None:
                links.new(strength, made.inputs["Strength"])
            return made.outputs[0]

        def see_through(alpha, shader, x, y, clear=None):
            """`shader` where `alpha` is 1, what is behind (times `clear`, a colour) where it is 0."""
            through = node("ShaderNodeBsdfTransparent", x - 200, y - 150)
            if clear is not None:
                links.new(clear, through.inputs["Color"])
            if alpha is None and first is not None:
                return shader
            mix = node("ShaderNodeMixShader", x, y)
            if alpha is None:
                mix.inputs["Fac"].default_value = 0.0  # no first picture: only what is behind
            else:
                links.new(alpha, mix.inputs["Fac"])
            links.new(through.outputs[0], mix.inputs[1])
            links.new(shader, mix.inputs[2])
            return mix.outputs[0]

        colour_a = alpha_a = None
        if first is not None:
            colour_a, alpha_a = course_layer(nodes, links, COURSE_UV, images.get(first[0]), first[1], 300)
        lit_a = times(colour_a, light.outputs["Color"], -300, 300) if blend != NOT_DRAWN else colour_a
        shown = None
        if over is not None and blend != NOT_DRAWN:
            colour_b, alpha_b = course_layer(nodes, links, OVER_UV, images.get(over[0]), over[1], -200)
            strength = nodes.new("ShaderNodeAttribute")
            strength.attribute_name = STRENGTH_LAYER
            strength.location = (-700, -700)
            shows = strength.outputs["Fac"]
            if blend == SHADOW:
                # What lies beneath times one less the picture's colour times the strength (its alpha unused).
                darker = node("ShaderNodeMix", -300, -400)
                darker.data_type, darker.blend_type = "RGBA", "MIX"
                links.new(shows, darker.inputs["Factor"])
                darker.inputs["A"].default_value = (0.0, 0.0, 0.0, 1.0)
                if colour_b is None:
                    darker.inputs["B"].default_value = (1.0, 1.0, 1.0, 1.0)
                else:
                    links.new(colour_b, darker.inputs["B"])
                keep = node("ShaderNodeInvert", -100, -400)
                links.new(darker.outputs["Result"], keep.inputs["Color"])
                factor = keep.outputs["Color"]
                shown = see_through(alpha_a, emission(times(lit_a, factor, 100, 300), 300, 300), 600, 100, factor)
            else:
                if alpha_b is not None:
                    product = node("ShaderNodeMath", -300, -700)
                    product.operation = "MULTIPLY"
                    links.new(alpha_b, product.inputs[0])
                    links.new(shows, product.inputs[1])
                    shows = product.outputs[0]
                lit_b = times(colour_b, light.outputs["Color"], -300, -200)
                base = see_through(alpha_a, emission(lit_a, 300, 300), 600, 300)
                if blend == ADDED:
                    add = node("ShaderNodeAddShader", 700, 0)
                    links.new(base, add.inputs[0])
                    links.new(emission(lit_b, 300, -200, shows), add.inputs[1])
                    shown = add.outputs[0]
                else:
                    mix = node("ShaderNodeMixShader", 700, 0)
                    links.new(shows, mix.inputs["Fac"])
                    links.new(base, mix.inputs[1])
                    links.new(emission(lit_b, 300, -200), mix.inputs[2])
                    shown = mix.outputs[0]
        if shown is None:
            shown = see_through(alpha_a, emission(lit_a, 300, 300), 600, 300)
        links.new(shown, out.inputs["Surface"])
        mat.use_backface_culling = True
        if hasattr(mat, "surface_render_method"):
            mat.surface_render_method = "DITHERED"
        else:
            mat.blend_method = "HASHED"
        return mat

    def read_course_file(folder):
        """The bytes of a stage folder's course file (`cdat00c.sq`, packed, or a mod stage's `cdat00c`), unpacked;
        None when the folder has none."""
        for name in ("cdat00c.sq", "cdat00c"):
            path = find_path(folder, name)
            if path:
                with open(path, "rb") as f:
                    data = f.read()
                return unpack(data) if data[:4] == PACKED_MAGIC else data
        return None

    def import_course(name, data, table, files, folder, collection):
        """The course's drawn faces as one mesh object `name` in `collection`, with the stage's pictures: each
        face's two triangles wound as the game sees them (Blender's backface culling then shows what the game
        shows), a two-sided face's back as triangles of its own, materials by picture (`course_material`), the
        corners' light as the colour attribute `Light`. Returns the object."""

        def read(relative):
            path = find_path(files, relative)
            if not path:
                return None
            with open(path, "rb") as f:
                return f.read()

        look = course_look(data, table, course_info(read), stage_number_of(folder))
        cache = {}
        places = (lambda n: find_path(folder, "tx%04d.pcx" % n), lambda n: picture_path(files, n))
        verts, faces, keys, vertex_of = [], [], {}, {}
        for triangle in look["triangles"]:
            corners = []
            for p in triangle["points"]:
                # A back has vertices of its own: Blender keeps no two faces on the same three vertices.
                at = vertex_of.setdefault((p, triangle["back"]), len(verts))
                if at == len(verts):
                    verts.append(game_to_blender([v / UNIT for v in look["points"][p]]))
                corners.append(at)
            faces.append(mirrored_corners(corners))
        mesh = bpy.data.meshes.new(name)
        mesh.from_pydata(verts, [], faces)
        images = {}
        for triangle in look["triangles"]:
            for part in (triangle["first"], triangle["over"]):
                if part is not None and part[0] not in images:
                    images[part[0]] = course_image(part[0], places, cache)
        indices = []
        for triangle in look["triangles"]:
            key = (triangle["first"], triangle["over"] if triangle["blend"] != NOT_DRAWN else None,
                   triangle["blend"] if triangle["over"] else BLENDED)
            if key not in keys:
                keys[key] = len(mesh.materials)
                mesh.materials.append(course_material(key, images))
            indices.append(keys[key])
        mesh.polygons.foreach_set("material_index", indices)
        for layer, part in ((COURSE_UV, "uv"), (OVER_UV, "over_uv")):
            uv = mesh.uv_layers.new(name=layer)
            uv.data.foreach_set("uv", [c for t in look["triangles"] for u, v in mirrored_corners(t[part])
                                       for c in (u, 1.0 - v)])
        mesh.uv_layers.active = mesh.uv_layers[COURSE_UV]
        light = mesh.color_attributes.new(LIGHT_LAYER, "BYTE_COLOR", "CORNER")
        light.data.foreach_set("color_srgb", [c for t in look["triangles"] for rgb in mirrored_corners(t["colour"])
                                              for c in (rgb[0] / 255.0, rgb[1] / 255.0, rgb[2] / 255.0, 1.0)])
        mesh.color_attributes.active_color = light
        mesh.color_attributes.render_color_index = mesh.color_attributes.active_color_index
        strength = mesh.attributes.new(STRENGTH_LAYER, "FLOAT", "CORNER")
        strength.data.foreach_set("value", [s / 255.0 for t in look["triangles"]
                                            for s in mirrored_corners(t["strength"])])
        number = mesh.attributes.new(FACE_LAYER, "INT", "FACE")
        number.data.foreach_set("value", [t["face"] for t in look["triangles"]])
        back = mesh.attributes.new(BACK_LAYER, "BOOLEAN", "FACE")
        back.data.foreach_set("value", [t["back"] for t in look["triangles"]])
        mesh.update()
        obj = bpy.data.objects.new(name, mesh)
        collection.objects.link(obj)
        return obj

    class ImportStage(bpy.types.Operator, ImportHelper):
        """A stage of the game: its objects, each placed and turned as the course has it, from the stage's table
        (levels/LEVELnn/LOCALDAT), and (when asked) its course with the stage's pictures and the corners' light"""
        bl_idname = "import_scene.rc2k_stage"
        bl_label = "Rally Championship stage"
        filename_ext = ""
        # Blender before 5.3 compares the file's whole path with the filter: a bare name would show nothing.
        filter_glob: bpy.props.StringProperty(default="*LOCALDAT", options={"HIDDEN"})
        course: bpy.props.BoolProperty(name="Course", default=True, description="The course's ground and walls")

        def invoke(self, context, event):
            return pick_in_game_folder(self, context, "levels")

        def execute(self, context):
            try:
                count = import_stage(context, self.filepath, self.course)
                remember_game_folder(context, game_folder_of(self.filepath))
            except (ValueError, OSError) as why:
                self.report({"ERROR"}, str(why))
                return {"CANCELLED"}
            self.report({"INFO"}, "the stage with %d object(s) imported" % count)
            return {"FINISHED"}

    def import_stage(context, path, with_course=True):
        """A stage's objects (and course) into a new collection named by its folder; each object kind's model is
        in the collection `<stage> models` (left out of the view), and each object on the course is an instance
        of it. Returns the number of objects."""
        folder = os.path.dirname(os.path.abspath(path))
        files = game_root(os.path.join(folder, "x"))
        if files is None:
            raise ValueError("%s is not a stage folder of the game (files/levels/LEVELnn)" % folder)
        with open(path, "rb") as f:
            slots, skins = localdat(f.read())
        stage = os.path.basename(folder).lower()
        top = new_collection(context, stage)
        models = bpy.data.collections.new(stage + " models")
        top.children.link(models)
        cache, kinds = {}, {}
        for slot, kind in sorted(slots.items()):
            if kind in kinds:
                continue
            path_of = model_path(files, kind)
            if path_of is None:
                continue
            holder = bpy.data.collections.new("obj%04d" % kind)
            models.children.link(holder)
            import_game_model(files, path_of, holder, skins, cache)
            kinds[kind] = holder
        count = 0
        data = read_course_file(folder)
        if data is not None:
            course = read_course(course_parts(data)[0])
            if with_course:
                with open(path, "rb") as f:
                    import_course(stage + " course", data, f.read(), files, folder, top)
            for slot, point, turns in course["objects"]:
                holder = kinds.get(slots.get(slot))
                if holder is None:
                    continue
                empty = bpy.data.objects.new("%s slot %d" % (holder.name, slot), None)
                empty.instance_type = "COLLECTION"
                empty.instance_collection = holder
                empty.location = game_to_blender(course["points"][point])
                # The game turns an object by `turns` about its up axis from x towards z: from Blender's x towards
                # its y under `game_to_blender`.
                empty.rotation_euler = (0.0, 0.0, turns * 2 * math.pi)
                top.objects.link(empty)
                count += 1
        layer = context.view_layer.layer_collection.children.get(top.name)
        if layer and layer.children.get(models.name):
            layer.children[models.name].exclude = True
        return count

    def menu_export(self, context):
        self.layout.operator(ExportPack.bl_idname, text="Rally Championship asset pack (assets.toml)")

    def menu_import(self, context):
        self.layout.operator(ImportModel.bl_idname, text="Rally Championship model (.ro3)")
        self.layout.operator(ImportPack.bl_idname, text="Rally Championship asset pack (assets.toml)")
        self.layout.operator(ImportStage.bl_idname, text="Rally Championship stage (LOCALDAT)")

    CLASSES = (ExportPack, ImportModel, ImportPack, ImportStage)

    def register():
        for cls in CLASSES:
            bpy.utils.register_class(cls)
        bpy.types.TOPBAR_MT_file_export.append(menu_export)
        bpy.types.TOPBAR_MT_file_import.append(menu_import)

    def unregister():
        bpy.types.TOPBAR_MT_file_import.remove(menu_import)
        bpy.types.TOPBAR_MT_file_export.remove(menu_export)
        for cls in reversed(CLASSES):
            bpy.utils.unregister_class(cls)

if __name__ == "__main__" and "--self-test" in sys.argv:
    _self_test()
    # `--self-test <game folder>` reads every stage of an installed game as well.
    if sys.argv.index("--self-test") + 1 < len(sys.argv):
        _check_game_stages(sys.argv[sys.argv.index("--self-test") + 1])
