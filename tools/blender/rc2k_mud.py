"""Where a car gathers mud, for the car add-on (`rc2k_car.py`).

A car's mud map says how strongly each place of a picture gathers mud, 0 (none) to 255. The game has one for each of
the first four of a car's eight pictures, 128 x 128 places over the 256 x 256 pixels; as the player drives, mud is
thrown and splashed on those pictures by it. A mod's car has the four in one picture of 256 x 256, white the most mud,
the first picture's map in the upper left quarter, then the upper right, the lower left and the lower right.

In Blender a map is an image of its own ("mud <picture>"), which the car's picture remembers (`rc2k_mud`), painted like
any texture. `automatic` makes the maps of a car nobody painted: low down, behind the wheels and at the tail the most.
The car's materials show the mud as the game would put it on, as much of it as the scene's `rc2k_mud_shown` says.
"""

import math

if __package__:
    from . import rc2k_assets as assets
else:
    import rc2k_assets as assets

MAP_SIDE = 128
MAP_BYTES = MAP_SIDE * MAP_SIDE
MAPS = 4  # the pictures of a car that take mud
FILE_SIDE = 2 * MAP_SIDE
# The parts that take none: what is inside the car, the glass and what wipes it.
CLEAN_PARTS = {"interior", "windows", "wiper_right", "wiper_left", "inside_wiper_a", "inside_wiper_b",
               "steering_wheel", "driver", "driver_arm_left", "driver_arm_right"}
WHEEL_PARTS = {"wheel_fl", "wheel_fr", "wheel_rl", "wheel_rr"}
# The game's cars that gather mud and the numbers of their files (`files/b/mudfile.0NN`).
GAME_FILES = {**{n: n for n in range(23)}, 6: 11, 33: 33}
# A full race throws mud at every place of a picture about this many times, each time covering up to half of what is
# still clean.
THROWS = 6
CLEAN, FILTHY = 0.0, 1.0


def file_rgb(maps):
    """The pixels of a car's mud picture (256 x 256, RGB) from its pictures' maps; None for a picture without."""
    out = bytearray(FILE_SIDE * FILE_SIDE * 3)
    for n, strengths in enumerate(maps[:MAPS]):
        if strengths is None:
            continue
        left, top = n % 2 * MAP_SIDE, n // 2 * MAP_SIDE
        for y in range(MAP_SIDE):
            at = ((top + y) * FILE_SIDE + left) * 3
            row = strengths[y * MAP_SIDE:(y + 1) * MAP_SIDE]
            out[at:at + 3 * MAP_SIDE] = bytes(v for v in row for _ in range(3))
    return bytes(out)


def file_maps(width, height, rgb):
    """The four maps of a car's mud picture."""
    if (width, height) != (FILE_SIDE, FILE_SIDE):
        raise ValueError("the mud picture is %d x %d (it is %d x %d)" % (width, height, FILE_SIDE, FILE_SIDE))
    maps = []
    for n in range(MAPS):
        left, top = n % 2 * MAP_SIDE, n // 2 * MAP_SIDE
        rows = (((top + y) * FILE_SIDE + left) * 3 for y in range(MAP_SIDE))
        maps.append(bytes(sum(rgb[at + 3 * x:at + 3 * x + 3]) // 3 for at in rows for x in range(MAP_SIDE)))
    return maps


def game_maps(data):
    """The four maps of a game car's mud file (what a short file does not reach has no mud)."""
    data = data.ljust(MAPS * MAP_BYTES, b"\0")
    return [data[n * MAP_BYTES:(n + 1) * MAP_BYTES] for n in range(MAPS)]


def chosen(order, maps):
    """The pictures that take the car's four places for mud, of the car's pictures `order` with their `maps` (by name;
    a picture may have none): those with some mud, the muddiest four if there are more, in their order; and how many
    were left out."""
    total = {name: sum(maps[name]) for name in order if maps.get(name)}
    muddy = [name for name in order if total.get(name)]
    kept = set(sorted(muddy, key=lambda name: -total[name])[:MAPS])
    return [name for name in muddy if name in kept], len(muddy) - len(kept)


# ---- the automatic map ----

def _held(value, low=0.0, high=1.0):
    return min(high, max(low, value))


class _Noise:
    """Smooth, always the same unevenness: 0 to 1 at a place."""

    def __init__(self):
        self.known = {}

    def corner(self, x, y, z):
        if (x, y, z) not in self.known:
            mixed = (x * 73856093 ^ y * 19349663 ^ z * 83492791) & 0xFFFFFFFF
            mixed = (mixed ^ mixed >> 13) * 1274126177 & 0xFFFFFFFF
            self.known[x, y, z] = (mixed ^ mixed >> 16) % 1024 / 1023
        return self.known[x, y, z]

    def at(self, p):
        cell = [math.floor(v) for v in p]
        x, y, z = ((v - c) * (v - c) * (3 - 2 * (v - c)) for v, c in zip(p, cell))
        i, j, k = cell
        rows = []
        for dz in (0, 1):
            for dy in (0, 1):
                a, b = self.corner(i, j + dy, k + dz), self.corner(i + 1, j + dy, k + dz)
                rows.append(a + (b - a) * x)
        near, far = rows[0] + (rows[1] - rows[0]) * y, rows[2] + (rows[3] - rows[2]) * y
        return near + (far - near) * z


class Shape:
    """What the automatic map asks of a car: the middles of its `wheels` (Blender's axes: the front towards -Y),
    their radius and where the car ends (`tail`, the largest y)."""

    def __init__(self, wheels, radius, tail):
        self.wheels, self.radius, self.tail, self.noise = wheels, radius, tail, _Noise()


def strength(shape, part, p, normal):
    """How strongly (0 to 1) the place `p` of the car's part, facing `normal`, gathers mud."""
    x, y, z = p
    if part in WHEEL_PARTS:
        mud = 0.3
    else:
        low = _held((0.95 - z) / 0.7)
        mud = 0.02 + 0.35 * low * low
        for wx, wy, wz in shape.wheels:
            if x * wx < 0:
                continue
            # What a wheel throws up lands behind it, thinning out over a metre, and all round its arch.
            behind = y - wy - 0.5 * shape.radius
            if behind > 0:
                mud += 0.4 * _held(behind / 0.15) * _held(1.1 - behind) * _held((1.0 - z) / 0.7)
            off = math.hypot(y - wy, z - wz) - shape.radius
            mud += 0.28 * _held(1 - abs(off) / 0.2)
        # The air behind the car draws the dirt onto its back.
        mud += 0.4 * max(0.0, normal[1]) * _held(1 - (shape.tail - y) / 0.6) * _held((1.25 - z) / 0.8)
        if normal[2] > 0:
            mud *= 1 - 0.6 * normal[2]
        else:
            mud = max(mud, -0.5 * normal[2])
    uneven = 0.65 * shape.noise.at((x * 5, y * 5, z * 7)) + 0.35 * shape.noise.at((x * 23 + 9, y * 23, z * 23))
    return _held(mud * (0.4 + 1.2 * uneven), 0.0, 0.95)


def _triangle(shape, part, normal, corners, given):
    """Puts the mud of a triangle, `corners` ((x, y, z), u, v) with u and v in places of the map, into `given`: the
    sum of what the faces that share a place gather there, and how many they are."""
    (a, au, av), (b, bu, bv), (c, cu, cv) = corners
    area = (bu - au) * (cv - av) - (cu - au) * (bv - av)
    if abs(area) < 1e-9:
        return
    lowest_u, lowest_v = math.floor(min(au, bu, cu)), math.floor(min(av, bv, cv))
    for row in range(lowest_v, math.ceil(max(av, bv, cv))):
        for column in range(lowest_u, math.ceil(max(au, bu, cu))):
            u, v = column + 0.5, row + 0.5
            wb = ((u - au) * (cv - av) - (cu - au) * (v - av)) / area
            wc = ((bu - au) * (v - av) - (u - au) * (bv - av)) / area
            wa = 1 - wb - wc
            if min(wa, wb, wc) < -1e-6:
                continue
            at = row % MAP_SIDE * MAP_SIDE + column % MAP_SIDE
            here = tuple(wa * i + wb * j + wc * k for i, j, k in zip(a, b, c))
            total, faces = given.get(at, (0.0, 0))
            given[at] = total + strength(shape, part, here, normal), faces + 1


def automatic(shape, faces):
    """The maps of a car's pictures: {picture: 128 x 128 strengths}. `faces` are (picture, part, normal, corners
    ((x, y, z), u, v)), the places in Blender's axes in metres, u and v in pixels of the picture from its top left."""
    maps, covered = {}, {}  # `covered`: of each picture, what `_triangle` gathers
    for picture, part, normal, corners in faces:
        if part in CLEAN_PARTS:
            continue
        given = covered.setdefault(picture, {})
        corners = [(p, u / 2, v / 2) for p, u, v in corners]
        for k in range(1, len(corners) - 1):
            _triangle(shape, part, normal, (corners[0], corners[k], corners[k + 1]), given)
    for picture, given in covered.items():
        strengths = maps[picture] = bytearray(MAP_BYTES)
        for at, (total, count) in given.items():
            # A place several faces show gathers what suits them all.
            strengths[at] = int(total / count * 255 + 0.5)
        # The places beside a face's edge show through where its pixels are only partly its own.
        for at in given:
            x, y = at % MAP_SIDE, at // MAP_SIDE
            for nx, ny in ((x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)):
                beside = ny * MAP_SIDE + nx
                if 0 <= nx < MAP_SIDE and 0 <= ny < MAP_SIDE and beside not in given:
                    strengths[beside] = max(strengths[beside], strengths[at])
    return {picture: bytes(strengths) for picture, strengths in maps.items()}


def self_test():
    maps = [bytes((n * 60 + i) % 256 for i in range(MAP_BYTES)) for n in range(MAPS)]
    rgb = file_rgb(maps)
    assert file_maps(FILE_SIDE, FILE_SIDE, rgb) == maps
    assert file_maps(*assets.read_pcx(assets.pcx_bytes(FILE_SIDE, FILE_SIDE, rgb))) == maps
    assert file_maps(FILE_SIDE, FILE_SIDE, file_rgb([None, maps[1]]))[:2] == [bytes(MAP_BYTES), maps[1]]
    assert game_maps(b"\1" * (MAP_BYTES + 1))[1] == b"\1" + bytes(MAP_BYTES - 1)
    try:
        file_maps(128, 512, rgb)
        raise AssertionError("a mud picture of another size is refused")
    except ValueError:
        pass
    # Five muddy pictures: the least muddy one is left out, and the order stays.
    some = {name: bytes([level]) for name, level in (("a", 5), ("b", 1), ("c", 9), ("d", 0), ("e", 7), ("f", 6))}
    assert chosen(["f", "a", "b", "c", "d", "e", "glass"], some) == (["f", "a", "c", "e"], 1)
    # A door: muddy at the sill, hardly at the window, and more behind the front wheel than ahead of the rear one.
    shape = Shape([(0.8, -1.2, 0.3), (0.8, 1.3, 0.3)], 0.3, 2.0)
    door = [((0.8, -0.7, 1.2), 0, 0), ((0.8, 0.7, 1.2), 256, 0), ((0.8, 0.7, 0.2), 256, 256), ((0.8, -0.7, 0.2), 0, 256)]
    made = automatic(shape, [("paint", "body", (1, 0, 0), door), ("paint", "windows", (1, 0, 0), door)])["paint"]

    def average(columns, rows):
        return sum(made[y * MAP_SIDE + x] for y in rows for x in columns) / len(columns) / len(rows)

    assert average(range(128), range(100, 128)) > 5 * average(range(128), range(20))
    assert average(range(30), range(90, 128)) > average(range(98, 128), range(90, 128)) + 20
    assert "glass" not in automatic(shape, [("glass", "windows", (1, 0, 0), door)])


# ---- Blender ----

try:
    import bpy
except ImportError:
    bpy = None

# The property of a car's picture that is its mud map, and the mark of an image that is one.
MUD, IS_MUD = "rc2k_mud", "rc2k_is_mud"
# The property of a car (its collection) that gathers no mud.
NO_MUD = "rc2k_no_mud"
# The scene's property: how much mud the car shows in Blender.
SHOWN = "rc2k_mud_shown"
# The nodes that show the mud in a material: the map, and the group that mixes it in.
MAP_NODE, GROUP_NODE = assets.MUD_NODE + " map", assets.MUD_NODE
# The mud's colour in Blender (the game takes it from the stage).
BROWN = (0.115, 0.068, 0.033, 1.0)

if bpy:
    def map_of(image):
        """The image that is `image`'s mud map, or None."""
        found = image.get(MUD)
        return found if isinstance(found, bpy.types.Image) else None

    def strengths_of(mud):
        """A mud image's 128 x 128 strengths, the top row first (the nearest place of an image of another size)."""
        width, height = mud.size
        if not width or not height:
            raise ValueError("the image %s has no pixels" % mud.name)
        pixels = mud.pixels[:]
        channels = mud.channels
        out = bytearray()
        for y in range(MAP_SIDE):
            row = height - 1 - y * height // MAP_SIDE
            for x in range(MAP_SIDE):
                at = (row * width + x * width // MAP_SIDE) * channels
                colour = pixels[at:at + min(3, channels)]
                out.append(int(_held(sum(colour) / len(colour)) * 255 + 0.5))
        return bytes(out)

    def give_map(image, strengths):
        """Makes `strengths` the mud map of the picture `image`."""
        mud = map_of(image)
        if mud is None or tuple(mud.size) != (MAP_SIDE, MAP_SIDE):
            mud = bpy.data.images.new("mud " + image.name, MAP_SIDE, MAP_SIDE, alpha=False)
            mud.colorspace_settings.name = "Non-Color"
            mud[IS_MUD] = True
            image[MUD] = mud
        pixels = []
        for y in reversed(range(MAP_SIDE)):  # Blender keeps the bottom row first
            for v in strengths[y * MAP_SIDE:(y + 1) * MAP_SIDE]:
                pixels += (v / 255, v / 255, v / 255, 1.0)
        mud.pixels = pixels
        mud.update()
        mud.pack()

    def group():
        """The node group that puts mud over a colour, shared by all materials: one slider for the whole car."""
        found = bpy.data.node_groups.get(GROUP_NODE)
        if found:
            return found
        tree = bpy.data.node_groups.new(GROUP_NODE, "ShaderNodeTree")
        for name, kind, way in (("Color", "NodeSocketColor", "INPUT"), ("Mud", "NodeSocketFloat", "INPUT"),
                                ("Color", "NodeSocketColor", "OUTPUT")):
            tree.interface.new_socket(name, in_out=way, socket_type=kind)
        nodes, links = tree.nodes, tree.links
        given, out = nodes.new("NodeGroupInput"), nodes.new("NodeGroupOutput")
        shown = nodes.new("ShaderNodeValue")
        shown.name = shown.label = SHOWN

        def math_node(operation, a, b, left):
            node = nodes.new("ShaderNodeMath")
            node.operation, node.location = operation, (left, 0)
            for socket, value in zip(node.inputs, (a, b)):
                if isinstance(value, (int, float)):
                    socket.default_value = value
                else:
                    links.new(value, socket)
            return node.outputs[0]

        # Each throw covers up to half of what is still clean: (1 - strength / 2) ^ throws of it stays so.
        clean = math_node("SUBTRACT", 1.0, math_node("MULTIPLY", given.outputs["Mud"], 0.5, -600), -450)
        clean = math_node("POWER", clean, math_node("MULTIPLY", shown.outputs[0], THROWS, -450), -300)
        mix = nodes.new("ShaderNodeMix")
        mix.data_type = "RGBA"
        # The sockets of a mix of colours: how much of B, A, B and the outcome, by their places (their names are
        # those of the other kinds of mix too).
        much, brown, colour, mixed = mix.inputs[0], mix.inputs[6], mix.inputs[7], mix.outputs[2]
        links.new(clean, much)
        brown.default_value = BROWN
        links.new(given.outputs["Color"], colour)
        links.new(mixed, out.inputs["Color"])
        given.location, shown.location, out.location = (-800, 0), (-800, -200), (200, 0)
        return tree

    def show_amount(amount):
        """Shows `amount` of mud (0 clean to 1 filthy) on the cars that have maps."""
        tree = bpy.data.node_groups.get(GROUP_NODE)
        if tree:
            tree.nodes[SHOWN].outputs[0].default_value = amount

    def take_off_material(material):
        """The material as it was before `put_on_material`."""
        tree = material.node_tree
        mixed = tree.nodes.get(GROUP_NODE) if tree else None
        if mixed:
            source = next((link.from_socket for link in mixed.inputs["Color"].links), None)
            for link in list(mixed.outputs["Color"].links):
                to = link.to_socket
                tree.links.remove(link)
                if source:
                    tree.links.new(source, to)
        for name in (GROUP_NODE, MAP_NODE):
            node = tree.nodes.get(name) if tree else None
            if node:
                tree.nodes.remove(node)

    def put_on_material(material, mud):
        """Makes the material show the mud map `mud` over its picture."""
        tree = material.node_tree
        node = tree.nodes.get(MAP_NODE)
        if node:
            node.image = mud
            return
        shader = next((n for n in tree.nodes if n.type == "BSDF_PRINCIPLED"), None)
        source = next((link.from_socket for link in shader.inputs["Base Color"].links), None) if shader else None
        if source is None:
            return
        node = tree.nodes.new("ShaderNodeTexImage")
        node.name = node.label = MAP_NODE
        node.image, node.interpolation, node.location = mud, "Closest", (-400, -120)
        mixed = tree.nodes.new("ShaderNodeGroup")
        mixed.node_tree = group()
        mixed.name, mixed.location = GROUP_NODE, (-170, 120)
        tree.links.new(source, mixed.inputs["Color"])
        tree.links.new(node.outputs["Color"], mixed.inputs["Mud"])
        tree.links.new(mixed.outputs["Color"], shader.inputs["Base Color"])
        choose_node(material, painting=False)

    def choose_node(material, painting):
        """Makes the map (`painting`) or else the picture the material's active image: what Blender paints on, and
        what its solid view shows."""
        nodes = material.node_tree.nodes
        picture = assets.material_image(material)
        chosen_node = nodes.get(MAP_NODE) if painting else next(
            (n for n in nodes if n.type == "TEX_IMAGE" and n.image == picture), None)
        if chosen_node:
            for node in nodes:
                node.select = node == chosen_node
            nodes.active = chosen_node

    def materials_of(objects):
        """The materials the objects' faces wear that show a picture of the car, each once."""
        found = {}
        for obj in objects:
            for slot in obj.material_slots if obj.type == "MESH" else ():
                if slot.material and assets.GAME_PICTURE not in slot.material and assets.material_image(slot.material):
                    found[slot.material.name] = slot.material
        return list(found.values())

    def show_on(objects):
        """Makes the objects' materials show the mud maps their pictures have, and only those."""
        for material in materials_of(objects):
            mud = map_of(assets.material_image(material))
            if mud:
                put_on_material(material, mud)
            else:
                take_off_material(material)
        show_amount(getattr(bpy.context.scene, SHOWN, CLEAN))

    def give_maps(objects, maps):
        """Makes `maps` ({picture's name: strengths}) the mud maps of the objects' pictures; one with none loses its."""
        for image in {assets.material_image(m) for m in materials_of(objects)}:
            if maps.get(image.name) is not None:
                give_map(image, maps[image.name])
            elif MUD in image:
                del image[MUD]
        show_on(objects)

    def maps_of(objects):
        """The mud maps the objects' pictures have, {picture's name: strengths}."""
        found = {}
        for image in {assets.material_image(m) for m in materials_of(objects)}:
            mud = map_of(image)
            if mud:
                found[image.name] = strengths_of(mud)
        return found

    @bpy.app.handlers.persistent
    def keep_painted(*_):
        """Before a file is saved: what was painted on the maps goes in it (Blender itself leaves it out)."""
        for image in bpy.data.images:
            if image.get(IS_MUD) and image.is_dirty:
                image.pack()

    def register():
        setattr(bpy.types.Scene, SHOWN, bpy.props.FloatProperty(
            name="Mud", min=CLEAN, max=FILTHY, default=CLEAN, subtype="FACTOR",
            description="How dirty the car is shown here: 0 at the start of a stage, 1 after a long muddy one. Only "
                        "Blender's picture changes, nothing that is exported",
            update=lambda scene, context: show_amount(getattr(scene, SHOWN))))
        bpy.app.handlers.save_pre.append(keep_painted)

    def unregister():
        if keep_painted in bpy.app.handlers.save_pre:
            bpy.app.handlers.save_pre.remove(keep_painted)
        delattr(bpy.types.Scene, SHOWN)
