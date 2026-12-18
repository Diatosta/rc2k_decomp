"""Blender add-on: exports meshes and their images as an asset pack for the game, and imports models and packs
(see the wiki page "Adding models and pictures"):
File > Export > Rally Championship asset pack, File > Import > Rally Championship model (.ro3) and
File > Import > Rally Championship asset pack (assets.toml).

Export: for the pack's folder it writes `models/<name>.ro3` for each selected mesh object (with none selected, the
active collection's meshes), `pictures/<name>.pcx` (256 x 256, 24 bit) for each image the meshes' materials use and
the image of each material whose custom property `rc2k_picture` is set, `assets.toml` and, when the folder has none, `mod.toml`. Run
without Blender (`python3 rc2k_assets.py --self-test`) it checks the file writers and readers. It is part of the
Blender extension `build_extension.py` builds, with `rc2k_car.py`.

How a mesh becomes a model:
- Metres, Blender's z up becomes the game's y up (x, z, -y); faces keep their winding (counter-clockwise from
  outside). Faces of more than 64 corners, or models of more than 4096 points or faces, are refused.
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
object on the course an instance of it, and the course's shape (no pictures). See the wiki on shipping such models.
"""

import math
import os
import struct
import sys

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
TEXTURE_ATTRIBUTE = "rc2k_texture"
# The material property of a picture of the game shown on imported faces: the word (or car picture) to write.
GAME_PICTURE = "rc2k_game_picture"
# How close a face's normal must stay to its file's to keep the file's (the cosine of about 0.08 degrees).
SAME_NORMAL = 1.0 - 1e-6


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
    (point number, u, v) with u and v in pixels, `word`, the texture word, `extra`, the high byte of the face's third word, and `normal`, the face's normal) and
    `normals`. The faces' normal numbers pick from the file's normals. A file that does not hold together is refused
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
        corners = []
        for c in range(count):
            point, u, v, _ = struct.unpack_from("<4i", data, at + 16 * c)
            if not 0 <= point < n_points:
                raise ValueError("a face names point %d of %d" % (point, n_points))
            corners.append((point, u / UNIT, v / UNIT))
        at += 16 * count
        faces.append({"corners": corners, "word": word, "extra": third >> 24 & 0xFF, "normal_number": normal})
    if at + n_normals * 12 > len(data):
        raise ValueError("the file ends inside its normals")
    normals = [struct.unpack_from("<3f", data, at + 12 * i) for i in range(n_normals)]
    for face in faces:
        n = face.pop("normal_number")
        face["normal"] = normals[n] if n < n_normals else None
    return {"points": points, "faces": faces, "normals": normals}


def kept_normal(stored, computed):
    """The normal to write for a face: its file's (`stored`, None when it has none) while it points the way the
    face's geometry does (`computed`), else the computed one."""
    if stored is None:
        return computed
    a = math.sqrt(sum(v * v for v in stored))
    b = math.sqrt(sum(v * v for v in computed))
    if a == 0 or b == 0:
        return computed
    return stored if sum(s * c for s, c in zip(stored, computed)) / (a * b) >= SAME_NORMAL else computed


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


def _self_test():
    assert game_folder_of("/nonexistent/x.ro3") is None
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
    rgb = bytes([255, 0, 0, 0, 255, 0, 0, 0, 255, 200, 200, 200] * 3)
    pcx = pcx_bytes(4, 3, rgb)
    assert pcx[0] == 10 and pcx[3] == 8 and pcx[65] == 3
    assert read_pcx(pcx) == (4, 3, rgb)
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
    print("self-test ok")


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
except ImportError:
    bpy = None

if bpy:
    from bpy_extras.io_utils import ExportHelper, ImportHelper

    def material_image(material):
        if not material or not material.node_tree or (bpy.app.version < (5, 0, 0) and not material.use_nodes):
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

    def face_attribute(mesh, name, index):
        """A face attribute's value on a face (a tuple for a vector), or None when the mesh has none."""
        attribute = mesh.attributes.get(name)
        if attribute is None or attribute.domain != "FACE":
            return None
        if attribute.data_type == "FLOAT_VECTOR":
            return tuple(attribute.data[index].vector)
        return attribute.data[index].value

    def mesh_model(obj, depsgraph, images):
        mesh = obj.evaluated_get(depsgraph).to_mesh()
        uv = mesh.uv_layers.active
        points = [(v.co.x, v.co.z, -v.co.y) for v in mesh.vertices]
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
            n = poly.normal
            normal = kept_normal(face_attribute(mesh, NORMAL_ATTRIBUTE, poly.index), (n.x, n.z, -n.y))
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
        filter_glob: bpy.props.StringProperty(default="assets.toml", options={"HIDDEN"})

        def execute(self, context):
            folder = os.path.dirname(self.filepath)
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
                with open(os.path.join(folder, "pictures", name + ".pcx"), "wb") as f:
                    f.write(pcx_bytes(PICTURE_SIDE, PICTURE_SIDE, image_rgb(image)))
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
        """A Blender image of a picture file (PCX or PNG), packed into the .blend, named `name`."""
        if path.lower().endswith(".pcx"):
            with open(path, "rb") as f:
                width, height, rgb = read_pcx(f.read())
            image = bpy.data.images.new(name, width, height, alpha=False)
            pixels = [0.0] * (width * height * 4)
            for y in range(height):
                row = (height - 1 - y) * width  # Blender keeps the bottom row first
                for x in range(width):
                    at = (y * width + x) * 3
                    to = (row + x) * 4
                    pixels[to:to + 4] = (rgb[at] / 255.0, rgb[at + 1] / 255.0, rgb[at + 2] / 255.0, 1.0)
            image.pixels = pixels
        else:
            image = bpy.data.images.load(path)
            image.name = name
        image.pack()
        return image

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

    def see_through_magenta(mat):
        """Makes the material's picture show the game's see-through colour (magenta, which the game draws as clear
        in every picture) as clear in Blender: the Principled BSDF's alpha is 0 where the picture's red and blue are
        nearly full and its green nearly none (the game keys by the top five bits of each colour, so a little under
        full still counts), and the material's render method is one that shows alpha (Dithered, hashed, so faces
        keep their order). Only what Blender shows changes: the exporter reads the Image Texture node, not alpha."""
        nodes, links = mat.node_tree.nodes, mat.node_tree.links
        picture = next(n for n in nodes if n.type == "TEX_IMAGE")
        split = nodes.new("ShaderNodeSeparateColor")
        split.location = (-200, 400)
        links.new(picture.outputs["Color"], split.inputs["Color"])

        def compare(operation, channel, limit, y):
            node = nodes.new("ShaderNodeMath")
            node.operation = operation
            node.inputs[1].default_value = limit
            node.location = (0, y)
            links.new(split.outputs[channel], node.inputs[0])
            return node

        red = compare("GREATER_THAN", "Red", 0.96, 500)
        green = compare("LESS_THAN", "Green", 0.04, 350)
        blue = compare("GREATER_THAN", "Blue", 0.96, 200)
        both = nodes.new("ShaderNodeMath")
        both.operation = "MULTIPLY"
        both.location = (200, 450)
        links.new(red.outputs[0], both.inputs[0])
        links.new(green.outputs[0], both.inputs[1])
        key = nodes.new("ShaderNodeMath")
        key.operation = "MULTIPLY"
        key.location = (350, 350)
        links.new(both.outputs[0], key.inputs[0])
        links.new(blue.outputs[0], key.inputs[1])
        opaque = nodes.new("ShaderNodeMath")
        opaque.operation = "SUBTRACT"
        opaque.inputs[0].default_value = 1.0
        opaque.location = (500, 350)
        links.new(key.outputs[0], opaque.inputs[1])
        links.new(opaque.outputs[0], nodes["Principled BSDF"].inputs["Alpha"])
        if hasattr(mat, "surface_render_method"):
            mat.surface_render_method = "DITHERED"
        else:
            mat.blend_method = "HASHED"

    def model_mesh(name, points, faces, images, to_blender, origin=(0.0, 0.0, 0.0), extra_normals=None, edges=(),
                   reverse=False):
        """A mesh of a read model's faces: `points` in the file's axes, `to_blender` turning a point into Blender's;
        `images[i]` the image of face i, or (image, value) for a picture of the game whose value the exporter writes
        (`game_picture_material`), or None (no picture: its texture word kept in `rc2k_texture`); `origin` taken
        off every point (the object stands there). `extra_normals` (name, list) adds a second normal attribute;
        `edges` are lines (a game file's faces of two corners); `reverse` takes each face's corners the other way
        round (when `to_blender` mirrors the model, as a car's does)."""
        mesh = bpy.data.meshes.new(name)
        verts = []
        for p in points:
            b = to_blender(p)
            verts.append((b[0] - origin[0], b[1] - origin[1], b[2] - origin[2]))
        order = (lambda corners: corners[::-1]) if reverse else (lambda corners: corners)
        mesh.from_pydata(verts, list(edges), [[c[0] for c in order(f["corners"])] for f in faces])
        uv = mesh.uv_layers.new(name="UVMap")
        loop = 0
        for f in faces:
            for _, u, v in order(f["corners"]):
                uv.data[loop].uv = (u / PICTURE_SIDE, 1.0 - v / PICTURE_SIDE)
                loop += 1
        slots = {}
        for i, f in enumerate(faces):
            image = images[i]
            # An image, a (picture of the game, the value kept for the exporter) pair, or None.
            key = (image[0].name, image[1]) if isinstance(image, tuple) else image.name if image else None
            if key not in slots:
                slots[key] = len(mesh.materials)
                material = (game_picture_material(*image) if isinstance(image, tuple)
                            else picture_material(image) if image else None)
                mesh.materials.append(material)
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

    def pack_axes(p):
        """The game's (x, y up, z) as Blender's (x, y, z up): the inverse of the exporter's (x, z, -y)."""
        return (p[0], -p[2], p[1])

    def mod_images(mod, names, images):
        """The images of a model's picture list (None where the picture is not found); `images` caches by name."""
        out = []
        for name in names:
            if name not in images:
                path = mod.picture_file(name) if mod else None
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
        mesh = model_mesh(name, model["points"], model["faces"], faces_images, pack_axes)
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
        filter_glob: bpy.props.StringProperty(default="assets.toml", options={"HIDDEN"})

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

    def game_axes(kind):
        """How a game model's points turn into Blender's: a car's kinds as a car's files, the rest as scenery."""
        return (lambda p: (-p[2], p[0], p[1])) if kind in CAR_KINDS else pack_axes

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
        """A model of the game's files as a mesh, with the game's pictures (`skins`: a stage's lists)."""
        with open(path, "rb") as f:
            model = read_ro3(f.read())
        cache = {} if cache is None else cache
        kind = kind_of_file(path)
        faces, edges = game_model_parts(model)
        images = [game_image(files, game_picture(f["word"], skins or {}), cache) for f in faces]
        name = "obj%04d" % kind if kind is not None else os.path.splitext(os.path.basename(path))[0].lower()
        mesh = model_mesh(name, model["points"], faces, images, game_axes(kind), edges=edges,
                         reverse=kind in CAR_KINDS)
        obj = bpy.data.objects.new(name, mesh)
        collection.objects.link(obj)
        return obj

    class ImportStage(bpy.types.Operator, ImportHelper):
        """A stage of the game: its course's shape (no pictures) and its objects, each placed and turned as the
        course has it, from the stage's table (levels/LEVELnn/LOCALDAT)"""
        bl_idname = "import_scene.rc2k_stage"
        bl_label = "Rally Championship stage"
        filename_ext = ""
        filter_glob: bpy.props.StringProperty(default="LOCALDAT;localdat", options={"HIDDEN"})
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
        course_path = find_path(folder, "cdat00c.sq")
        if course_path:
            with open(course_path, "rb") as f:
                course = read_course(unpack(f.read()))
            if with_course:
                mesh = bpy.data.meshes.new(stage + " course")
                mesh.from_pydata([pack_axes(p) for p in course["points"]], [], course["faces"])
                mesh.update()
                top.objects.link(bpy.data.objects.new(stage + " course", mesh))
            for slot, point, turns in course["objects"]:
                holder = kinds.get(slots.get(slot))
                if holder is None:
                    continue
                empty = bpy.data.objects.new("%s slot %d" % (holder.name, slot), None)
                empty.instance_type = "COLLECTION"
                empty.instance_collection = holder
                empty.location = pack_axes(course["points"][point])
                # The game turns an object by `turns` about its up axis from x towards z; Blender's y is the
                # game's -z, so in Blender the turn is the other way round.
                empty.rotation_euler = (0.0, 0.0, -turns * 2 * math.pi)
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
