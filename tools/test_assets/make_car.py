"""Makes the Box Racer's mod `rc2k_test_car` and its Blender file: a clearly made-up boxy car (body, cabin, windows, four
wheels, a steering wheel and a driver (`car_driver`), bumpers, bonnet, spoiler, lamps, mirrors, a hull and a dented shape; the race number and the rally's plate on
the doors, lamps that light, wheels that blur, glass that cracks, a rev display, wipers and the places of the lights, the exhaust
and the rain on the windscreen), from nothing but this script:

    blender -b --factory-startup --python tools/test_assets/make_car.py -- <folder>/rc2k_test_car [<file>.blend]

It saves the car as the sample Blender file (by default `tools/blender/samples/rc2k_test_car.blend`), which is what a
modder opens: the car laid out as the exporter wants it, with a Text block that says what each part is. Then it
exports that car with the add-on into the folder. It also runs make_car_media.py
(the car's sounds) and make_car_slides.py (the slideshow and the car pages, about a
minute) on the folder and gives the exporter their names as the collection's properties, so the folder it writes is the repository's
`mods/rc2k_test_car`. The icon, sounds and pictures are copied beside the Blender file too, in `media/` and
`pictures/`, where the exporter finds them for a mod that has none. The folder's name is the mod's id. The made
`.ro3`, `.pcx`, `.png` and `.wav` files are built output. The icons and the picture of the service area with its van are the
game's work (`make_car_by_game.py`): the ones beside the sample are taken.
"""

import bmesh
import bpy
import importlib.util
import math
import os
import runpy
import shutil
import subprocess
import sys
from mathutils import Matrix, Vector

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import car_driver  # noqa: E402
import car_pictures  # noqa: E402
import sample_blend  # noqa: E402

# The places on the pictures are counted on a square of this side; the pictures have twice as many pixels, so each is
# exported as a PNG too.
SIDE = 256
PIXELS = 2 * SIDE
CAR_ID = "rc2k_test_car"
# The picture of the van beside the car in the service area, beside the Blender file.
VAN_PICTURE = "media/box_van.png"
# The race icon and its mask.
ICONS = ("box_icon", "box_icon_mask")
WHEEL_CORNERS, WHEEL_RADIUS, WHEEL_WIDTH = 12, 0.3, 0.22
# How far a face that lies on another stands off it, metres, and one on that.
OFF, OFF_TWICE = 0.006, 0.012
# The game's picture of a cracked window.
GAME_CRACKS = 1826
# A dark stripe of the picture "tyre", as a cell of it.
BLACK = (20, 20, 28, 28)
# The picture "paint" (`skin_place`): pixels to a metre of the sides and the top, and of the two ends; the rows where
# the sides, the underside's strip, the top and the ends begin, and the columns.
SKIN_SCALE, END_SCALE = 56, 47
SIDE_TOP, SIDE_FOOT, ROOF_TOP, END_TOP = 2, 78, 84, 186
SKIN_LEFT, REAR_LEFT = 8, 130
# How much of the sky the paint reflects: as the game's own cars' does.
PAINT_SHINE = 3
# The wipers' length, and how much higher the free end lies than the one they turn on.
WIPER_LENGTH, WIPER_RISE = 0.47, 0.02

MOD_TOML = """id = "rc2k_test_car"
name = "Box Racer"
version = "1.13.0"
author = "rc2k"
description = "text:description"
game = ">= 0.1"
"""

# Its lines on the car choice's description page (at most 7; some 36 characters fit beside the turning car): keys of the
# mod's texts, which are written by hand in its folder `lang/`, a file for each language, and kept in the Blender file.
DESCRIPTION = ["text:box.line_%d" % n for n in range(1, 8)]
# How it drives: 150 horsepower and five short gears, so it keeps up at first and falls behind on fast roads; it
# holds the road less than its base car and slides more easily. What it does not give is car 3's.
SPEC = """[spec]
gear_count = 5
engine_top = 7000
over_top = 150
torque_curve = [0.45, 0.55, 0.7, 0.85, 0.95, 1.0, 1.0, 0.95, 0.85]
gearbox_figures = [30, 88, 40, 116]
grip_scale = 0.95
side_grip_scale = 0.9
weights = [1.3, 2.0]

"""
# What its other three pages say. The lengths are the model's own; none of it is how the car drives.
SHEET = """[sheet]
capacity = 1078
engine = "text:box.engine"
power = 150
power_rpm = 6500
torque = 160
torque_rpm = 4500
bore = 70
stroke = 70
compression = "text:box.compression"
transmission = "text:box.transmission"
drive = "text:box.drive"
steering = "text:box.steering"
front_brake_size = 280
front_brakes = "text:box.front_brakes"
rear_brake_size = 240
rear_brakes = "text:box.rear_brakes"
front_suspension = "text:box.front_suspension"
rear_suspension = "text:box.rear_suspension"
length = 4200
width = 1820
height = 1390
wheelbase = 2600
front_track = 1600
rear_track = 1600
weight = 980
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
  wiper_right, wiper_left
                  the wipers as the outside views show them, lying along the bottom of the glass
  inside_wiper_a, inside_wiper_b
                  the same as the driver sees them: they sweep in the rain and the snow. Each turns
                  about its lowest point. Hidden here with the eye: they lie where the others do
  outside         the air scoop on the roof: seen from outside and from the bonnet, never from the seats
  steering_wheel  turns as the car steers, about its own hub, which the exporter measures: a flat round
                  ring and what is on it, the column left to the interior
  driver          the body and the head. "Driver seen from inside: hidden" (the game's graphics page)
                  leaves them and the arms out
  driver_arm_left, driver_arm_right
                  each from the shoulder to the hand on the rim, model it with the wheel straight: the
                  hand goes with the wheel, the shoulder stays, the arm bends between. After these four
                  names only a full stop and what you like (driver.head): driver_seat is of the body
  rain_windscreen four corners on the glass (drawn here as wire; the game does not draw it): where the
                  drops gather, and the plane the wipers turn in
  hull            what the car hits walls and the ground with, up to its roof: 2 to 55 points,
                  none lower than 0.14 m (drawn here as wire; the game does not draw it)

The wheels, wipers, lights and the things below are in collections of their own inside the car's.

THE THINGS THAT CHANGE: a mesh named by a look is drawn only while the car shows that look; all but one look
of each are hidden with the eye in the Outliner, and are exported all the same.
  number_tens, number_units, number_below_10
                  the race number on the doors: the tens and the units of a number from 10, and the
                  one digit of a number below 10, in the middle of the board. Each is a panel: its
                  UVs lie on the digit 0 of the picture "marks", and the exporter finds the other
                  digits to its right, as wide each, then in the next row. (Ten meshes, number_tens_0 to
                  number_tens_9, do the same with a face and UVs of your own each.)
  rally_plate     the rally's plate above the number, a panel of 7: no rally (the menus), then
                  Wales, Kielder, Scotland, Jim Clark, Ulster, Isle of Man
  rev_display     the display on the dashboard, a panel of 14
  lit_head_left, lit_head_right, lit_tail_left ... lit_brake_middle
                  a lamp's lit face, over the dark one (lamp_lenses, part of the body)
  lit_spot_1 to lit_spot_4 (part of the lamps), lit_spot_5 and lit_spot_6 (of the front bumper)
                  the night stages' lamps
  wheel_fl_slow, wheel_fl_fast ...
                  a wheel's rim, and the same blurred when it turns fast
  crack_windscreen, crack_front_left, crack_rear_left, crack_back, crack_rear_right, crack_front_right
                  a window's cracks, over its glass. They show once the car's damage has moved the
                  window by a tenth of the way to its place in the shape key "dent": a window the
                  dent does not move never cracks. The same bend puts a lamp out.
Empties named light_head, light_brake ... are where the lights glow, on the car's right side (-X): the
game mirrors them. Without any the car has its base car's. The one named exhaust is where the smoke comes out.

PICTURES: each face's material has an Image Texture node feeding Base Color (the images
"paint", "tyre", "marks", "rims", "glass" and "driver", PNGs of 512 x 512 packed in this file). At most 8
images; UVs give the place. "rims" has another in its place on gravel and snow tyres, "rims_gravel": the panel
Pictures and sounds has a row for it.
Faces are lit as Blender shades them: the tyres are Shade Smooth with sharp edges, the rest is flat.
The material "paint" has the custom property rc2k_shine, 3: how much of the sky it reflects (0 when it is not
set, 5 for the windows). Another, rc2k_shade, darkens faces (1 the darkest, 255 hardly; the interior has 112 when it
is not set). The panel Surface (the 3D view's sidebar, N, the tab Rally) has sliders for both and shows them on the car.
THE GLASS: the picture "glass" is a PNG with an alpha: black trim round each window, and clear inside it, where the
game shows its own tint of the glass and what is behind it. The material's Image Texture feeds its Alpha to the
Principled BSDF's Alpha, so Blender shows the glass clear too (Material Preview, or Solid with its Color on Texture).
MUD: the pictures "paint", "tyre" and "marks" have a mud map each ("mud paint", ...; white gathers the most, black
none), made with the panel Mud of the add-on (the 3D view's sidebar, N, the tab Rally). Its slider shows the
car clean to filthy, "Paint mud" paints the maps on the car, "Make again" makes them by the car's shape.
The panel Camera views above it looks through the game's four cameras.
The cracks' material has the custom property rc2k_game_picture: in the game they are the game's own
picture of broken glass (its lower half: keep the UVs there), and the image here only shows them
in Blender.

THE COLLECTION'S CUSTOM PROPERTIES (Properties editor > Collection > Custom Properties):
  rc2k_name               "Box Racer"  the name in the menus (up to 32 characters)
  rc2k_base               3            the game's car whose sounds and pages it takes
  rc2k_category           "BR7"        what it races in: a category of its own (up to 10 characters)
  rc2k_rev_display        1000         the revs from one look of the rev display to the next
  rc2k_driver_eye         the driver's eye (x sideways, y up, z forward, metres)
  rc2k_interior_eye       the interior view's eye
  rc2k_icon, rc2k_icon_mask              the HUD icon's pictures (in assets.toml)
  rc2k_sound_revs, rc2k_sound_throttle, rc2k_sound_announcer   WAV files of the mod
  rc2k_picture_service, rc2k_pictures_pages, rc2k_picture_results  menu pictures of the mod
  (the service area's was drawn by the game: the form "Pictures and sounds", in the same Collection tab,
                          has the button, and the van beside the car, painted in media/box_van.png)
  rc2k_pictures_slides    the car choice's slideshow, as many pictures as you like (up to 100)
  rc2k_description, rc2k_figures, rc2k_texts   what its pages in the car choice say, in six languages, and how
                          it drives. Do not write in these: the forms "Rally Championship: car pages" and
                          "how it drives", in the same Collection tab, have a field for each line and figure
The icon, the sounds and the menu pictures are files, not part of this one: they lie beside it, in
media/ and pictures/. Exporting copies the ones your mod lacks into it. If you save this file somewhere
else, take the two folders along, or the car has its base car's sounds and pictures.

Wiki: Making a car, Car files. This file was made by tools/test_assets/make_car.py.
"""


def load_exporter():
    path = os.path.join(HERE, "..", "blender", "rc2k_car.py")
    spec = importlib.util.spec_from_file_location("rc2k_car", path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    module.register()
    return module



def pictures_by_the_game(folder):
    """The icons, the picture of the service area and that of its van, which the game made (`make_car_by_game.py`), put into
    the mod."""
    os.makedirs(os.path.join(folder, "pictures"), exist_ok=True)
    icons = ["pictures/%s.pcx" % name for name in ICONS]
    for name in ("media/box_service.png", "media/box_small.pcx", VAN_PICTURE, *icons):
        shutil.copyfile(os.path.join(HERE, "..", "blender", "samples", name), os.path.join(folder, name))


def list_icons(folder):
    """Lists the icons in the mod's `assets.toml`, where they are not yet."""
    path = os.path.join(folder, "assets.toml")
    text = open(path).read() if os.path.exists(path) else ""
    lines = [line.strip() for line in text.splitlines()]
    for name in ICONS:
        if 'name = "%s"' % name not in lines:
            text = text.rstrip("\n") + '\n\n[[picture]]\nname = "%s"\ntitle = "%s"\n' % (name, name)
    with open(path, "w") as f:
        f.write(text.lstrip("\n"))


def choose_van(collection):
    """The van the form "Pictures and sounds" makes the picture of the service area with: the car's own."""
    import rc2k_service
    rc2k_service.register()
    collection.rc2k_service_van = rc2k_service.OWN
    collection.rc2k_service_van_picture = "//" + VAN_PICTURE


def make_mud():
    """The car's mud maps, as the add-on's button makes them; the file shows the car clean."""
    import rc2k_panel
    rc2k_panel.mud.register()
    rc2k_panel.register()
    bpy.ops.rc2k.make_mud()
    bpy.context.scene.rc2k_mud_shown = rc2k_panel.mud.CLEAN


def run_script(name, folder):
    """Runs one of the test asset scripts beside this one on the mod's folder."""
    saved = sys.argv
    sys.argv = [name, folder]
    try:
        runpy.run_path(os.path.join(HERE, name), run_name="__main__")
    finally:
        sys.argv = saved


def lay_beside(collection, folder, beside):
    """Copies the sounds and pictures the car names, and its icon, from the mod's folder to the Blender file's."""
    list_icons(folder)
    names = [VAN_PICTURE] + ["pictures/%s.pcx" % name for name in ICONS]
    for key, value in collection.items():
        if key.startswith(("rc2k_sound_", "rc2k_picture")):
            names += value.split(",")
    for name in names:
        os.makedirs(os.path.dirname(os.path.join(beside, name)), exist_ok=True)
        shutil.copyfile(os.path.join(folder, name), os.path.join(beside, name))


def picture(name, colour_at, alpha=False):
    """The picture of a function of a place (`car_pictures`); with `alpha`, its colours have an alpha."""
    image = bpy.data.images.new(name, PIXELS, PIXELS, alpha=alpha)
    pixels = []
    for row in range(PIXELS):
        y = (PIXELS - 1 - row) * SIDE / PIXELS
        for x in range(PIXELS):
            colour = colour_at(x * SIDE / PIXELS, y)
            pixels += colour if alpha else (*colour, 1.0)
    image.pixels = pixels
    # The colour of a clear pixel is kept: the alpha is a channel of its own.
    image.alpha_mode = "STRAIGHT"
    image.pack()
    return image


def skin_place(point, facing):
    """The place on the picture "paint", in pixels, of a point of a face that looks towards `facing`: the car seen from
    its side (both sides alike), below that from above, and below that its front and its rear. So every place of the
    car's skin, but for its two sides, has its own on the picture, and mud gathers where it should."""
    x, y, z = point
    along, across = SKIN_LEFT + (y + 2.15) * SKIN_SCALE, x + 0.87
    if abs(facing.x) >= max(abs(facing.y), abs(facing.z)):
        return along, SIDE_TOP + (1.36 - z) * SKIN_SCALE
    if abs(facing.z) >= abs(facing.y):
        # The underside is a strip along the foot of the side.
        return along, ROOF_TOP + across * SKIN_SCALE if facing.z > 0 else SIDE_FOOT + across
    return (SKIN_LEFT if facing.y < 0 else REAR_LEFT) + across * END_SCALE, END_TOP + (1.36 - z) * END_SCALE


def paint(x, y):
    """Bright orange with white stripes: along the sides, over the roof and the bonnet, and round the ends."""
    white, orange = (1.0, 1.0, 1.0), (0.95, 0.35, 0.05)
    if y < SIDE_FOOT + 3:
        return white if 0.6 < 1.36 - (y - SIDE_TOP) / SKIN_SCALE < 0.7 else orange
    if y < END_TOP - 2:
        return white if 0.1 < abs((y - ROOF_TOP) / SKIN_SCALE - 0.87) < 0.3 else orange
    return white if 0.6 < 1.36 - (y - END_TOP) / END_SCALE < 0.7 else orange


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
    """A wheel with no outer side: that is its rim's, a mesh of its own for each look."""
    result = bmesh.ops.create_cone(bm, cap_ends=True, segments=WHEEL_CORNERS, radius1=WHEEL_RADIUS,
                                   radius2=WHEEL_RADIUS, depth=WHEEL_WIDTH)
    verts = result["verts"]
    bmesh.ops.rotate(bm, cent=(0, 0, 0), matrix=Matrix.Rotation(math.radians(90), 3, "Y"), verts=verts)
    # The tyre's tread is round: smooth faces, with sharp edges where it meets the sides.
    for face in bm.faces:
        face.smooth = abs(face.normal.x) < 0.5
    for edge in bm.edges:
        edge.smooth = all(face.smooth for face in edge.link_faces)
    outer = [f for f in bm.faces if f.calc_center_median().x * centre[0] > 0 and abs(f.normal.x) > 0.9]
    bmesh.ops.delete(bm, geom=outer, context="FACES_ONLY")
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


def lay_skin(obj):
    """The places of a painted part on the picture "paint" (`skin_place`)."""
    layer = obj.data.uv_layers.new(name="UVMap")
    for poly in obj.data.polygons:
        for loop in poly.loop_indices:
            u, v = skin_place(obj.data.vertices[obj.data.loops[loop].vertex_index].co, poly.normal)
            layer.data[loop].uv = (u / SIDE, 1.0 - v / SIDE)


def unwrap(obj):
    bpy.ops.object.select_all(action="DESELECT")
    obj.select_set(True)
    bpy.context.view_layer.objects.active = obj
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.cube_project(cube_size=1.0, scale_to_bounds=True)
    bpy.ops.object.mode_set(mode="OBJECT")


def flat_faces(name, faces, mat, collection):
    """A mesh of loose faces: each (corners, their places on the picture in pixels)."""
    mesh = bpy.data.meshes.new(name)
    points, rings = [], []
    for corners, _ in faces:
        rings.append(range(len(points), len(points) + len(corners)))
        points += corners
    mesh.from_pydata(points, [], rings)
    layer = mesh.uv_layers.new(name="UVMap")
    for spot, (u, v) in zip(layer.data, [uv for _, uvs in faces for uv in uvs]):
        spot.uv = (u / SIDE, 1.0 - v / SIDE)
    mesh.materials.append(mat)
    obj = bpy.data.objects.new(name, mesh)
    collection.objects.link(obj)
    return obj


def sheet(middle, right, up, cell):
    """A flat quad facing the one who sees `right` on their right and `up` above, both from its middle to its edge;
    `cell` its place on the picture."""
    middle, right, up = Vector(middle), Vector(right), Vector(up)
    left_px, top_px, right_px, bottom_px = cell
    return ([middle - right - up, middle + right - up, middle + right + up, middle - right + up],
            [(left_px, bottom_px), (right_px, bottom_px), (right_px, top_px), (left_px, top_px)])


def skin_faces(body, facing, low, high, cell):
    """The faces of the body that look towards `facing` with their middle between `low` and `high` (points; None for
    a side that does not matter), raised off it, each with the whole of `cell`: they bend as the body does."""
    out = []
    left_px, top_px, right_px, bottom_px = cell
    for poly in body.data.polygons:
        inside = all((lo is None or lo < c) and (hi is None or c < hi) for c, lo, hi in zip(poly.center, low, high))
        if inside and len(poly.vertices) == 4 and poly.normal.dot(Vector(facing)) > 0.99:
            corners = [body.data.vertices[v].co + poly.normal * OFF for v in poly.vertices]
            out.append((corners, [(left_px, bottom_px), (right_px, bottom_px), (right_px, top_px), (left_px, top_px)]))
    assert out, "no face of the body there"
    return out


def rim(side, axle, cell):
    """A wheel's outer side (`side` 1 the car's left, -1 its right): the ring of corners `wheel` left open."""
    x = side * (0.8 + WHEEL_WIDTH / 2)
    middle, half = ((cell[0] + cell[2]) / 2, (cell[1] + cell[3]) / 2), (cell[2] - cell[0]) / 2
    corners, uvs = [], []
    for n in range(WHEEL_CORNERS):
        turn = 2 * math.pi * n / WHEEL_CORNERS
        # Counted round against the clock as seen from outside the car.
        across, above = math.cos(turn), math.sin(turn)
        corners.append(Vector((x, axle + side * across * WHEEL_RADIUS, 0.3 + above * WHEEL_RADIUS)))
        uvs.append((middle[0] + across * half, middle[1] - above * half))
    return corners, uvs


# The cabin's posts (their middles, and their width), the roof over them, and the body and the bonnet they stand on.
POSTS_X, POSTS_Y, POST_WIDTH = (-0.68, 0.68), (-0.48, 0.35, 1.18), 0.08
ROOF_FOOT, BODY_TOP, BONNET_TOP = 1.25, 0.8, 0.925
# How far a pane reaches into what is around it, so that no gap shows at its edges.
PANE_OVERLAP = 0.005


def pane(name, foot, start, end):
    """A window from `foot` up to the roof, between two points (x, y) of its line, left to right as seen from outside:
    its name, middle, half to the viewer's right and half up."""
    foot, top = foot - PANE_OVERLAP, ROOF_FOOT + PANE_OVERLAP
    start, end = Vector((*start, 0)), Vector((*end, 0))
    middle, right = (start + end) / 2, (end - start) / 2
    right *= 1 + PANE_OVERLAP / right.length
    return name, middle + Vector((0, 0, (foot + top) / 2)), right, Vector((0, 0, (top - foot) / 2))


def panes():
    """The six windows, each filling the hole between two posts, the roof and the body (the bonnet, at the front)."""
    half = POST_WIDTH / 2
    inner = POSTS_X[1] - half
    front, middle, rear = POSTS_Y
    found = [pane("windscreen", BONNET_TOP, (-inner, -0.5), (inner, -0.5)),
             pane("back", BODY_TOP, (inner, 1.2), (-inner, 1.2))]
    for name, ahead, behind in (("front", front + half, middle - half), ("rear", middle + half, rear - half)):
        found.append(pane(name + "_left", BODY_TOP, (0.7, ahead), (0.7, behind)))
        found.append(pane(name + "_right", BODY_TOP, (-0.7, behind), (-0.7, ahead)))
    return found


def shape(name):
    """The shape of a window: the four at the sides are alike."""
    return name if name in ("windscreen", "back") else "side"


PANES = panes()
# Each shape's place on the picture "glass".
GLASS_CELLS = car_pictures.glass_cells({shape(name): (2 * right.length, 2 * up.length) for name, _, right, up in PANES})


# The roof: its middle and its size.
ROOF, ROOF_SIZE = (0, 0.35, 1.28), (1.5, 1.8, 0.06)


def cabin(bm):
    """The roof, its posts between the panes."""
    box(bm, ROOF, ROOF_SIZE)
    for x in POSTS_X:
        for y in POSTS_Y:
            box(bm, (x, y, 1.03), (POST_WIDTH, POST_WIDTH, 0.46))


def hull(bm):
    """What the car hits things with: a box round the body, and one round the cabin up to the roof's top, so that the
    car turned over lies on its roof."""
    middle, height = 0.6, 0.7
    box(bm, (0, 0, middle), (1.7, 4.0, height))
    foot, top = middle + height / 2, ROOF[2] + ROOF_SIZE[2] / 2
    box(bm, (ROOF[0], ROOF[1], (foot + top) / 2), (ROOF_SIZE[0], ROOF_SIZE[1], top - foot))


def cockpit(bm):
    """The dashboard, two seats and a bench behind them."""
    box(bm, (0, -0.4, 0.92), (1.3, 0.1, 0.2))
    for x in (-0.35, 0.35):
        box(bm, (x, 0.6, 0.98), (0.45, 0.12, 0.36))
    box(bm, (0, 1.08, 0.95), (1.2, 0.12, 0.3))


def bar(name, pivot, mat, collection):
    """A wiper: a black bar lying to the car's left of the end it turns on, `pivot`."""
    middle = Vector(pivot) + Vector((WIPER_LENGTH / 2, 0, 0.01))
    half = Vector((WIPER_LENGTH / 2, 0.008, 0.01))
    faces = []
    for right, up in (((1, 0, 0), (0, 0, 1)), ((-1, 0, 0), (0, 0, 1)), ((1, 0, 0), (0, 1, 0)), ((-1, 0, 0), (0, 1, 0)),
                      ((0, 1, 0), (0, 0, 1)), ((0, -1, 0), (0, 0, 1))):
        out = Vector(right).cross(Vector(up))
        reach = [Vector(a * b for a, b in zip(axis, half)) for axis in (out, right, up)]
        faces.append(sheet(middle + reach[0], reach[1], reach[2], BLACK))
    obj = flat_faces(name, faces, mat, collection)
    for v in obj.data.vertices:
        if v.co.x > middle.x:
            v.co.z += WIPER_RISE
    return obj


def rain_and_exhaust(collection, rubber):
    """The wipers, twice (for the views from outside and from inside), the windscreen's rain area, and the exhaust: a
    pipe of the body and the empty at its end."""
    # The driver sits on the right, so the wipers lie to the left, as in the game's cars of that kind.
    for names, pivot in ((("wiper_right", "inside_wiper_a"), (-0.5, -0.54, 0.935)),
                         (("wiper_left", "inside_wiper_b"), (0.02, -0.54, 0.935))):
        for name in names:
            bar(name, pivot, rubber, collection)
    middle, right, up = next(pane[1:] for pane in PANES if pane[0] == "windscreen")
    area = flat_faces("rain_windscreen", [sheet(Vector(middle), right, up, BLACK)], rubber, collection)
    area.display_type = "WIRE"
    x, z, radius = -0.5, 0.27, 0.035
    pipe = [sheet((x, 2.05, z + side * radius), (side * radius, 0, 0), (0, 0.1, 0), BLACK) for side in (1, -1)]
    pipe += [sheet((x + side * radius, 2.05, z), (0, 0.1, 0), (0, 0, side * radius), BLACK) for side in (1, -1)]
    pipe.append(sheet((x, 2.15, z), (-radius, 0, 0), (0, 0, radius), BLACK))
    flat_faces("exhaust_pipe", pipe, rubber, collection)
    end = bpy.data.objects.new("exhaust", None)
    end.empty_display_type, end.empty_display_size, end.location = "CONE", 0.05, (x, 2.16, z)
    collection.objects.link(end)


def sort_out(collection, collection_of):
    """The car's objects in the collections the add-on's importer makes (`collection_of` a mesh's name)."""
    inner = {child.name: child for child in collection.children}
    for obj in list(collection.objects):
        title = collection_of(obj.name)
        if title is None:
            continue
        if title not in inner:
            inner[title] = bpy.data.collections.new(title)
            collection.children.link(inner[title])
        inner[title].objects.link(obj)
        collection.objects.unlink(obj)


def seat_driver(collection, mat):
    """The steering wheel, the driver and the arms (`car_driver`), straight ahead."""
    for name, part in car_driver.parts().items():
        mesh = bpy.data.meshes.new(name)
        mesh.from_pydata(part.points, [], part.faces)
        layer = mesh.uv_layers.new(name="UVMap")
        for poly, colour, smooth in zip(mesh.polygons, part.colours, part.smooth):
            left, top, right, bottom = car_driver.cell(colour)
            corners = [(left, bottom), (right, bottom), (right, top), (left, top)]
            for n, loop in enumerate(poly.loop_indices):
                u, v = corners[n % 4]
                layer.data[loop].uv = (u / SIDE, 1.0 - v / SIDE)
            poly.use_smooth = smooth
        mesh.materials.append(mat)
        collection.objects.link(bpy.data.objects.new(name, mesh))


def changing_parts(collection, body, marks, rims, clear, cracks):
    """The car's things that change: their meshes, in collections of their own, and the empties of the lights."""
    inner = {}
    for title in ("numbers", "lamps", "cracks"):
        inner[title] = bpy.data.collections.new(title)
        collection.children.link(inner[title])
    colour = car_pictures.colour_cell
    # The doors' boards: for the one who looks at the car's left side its rear is on the right.
    doors = [(side, Vector((0, side, 0))) for side in (1, -1)]

    def on_doors(across, height, wide, high, cell, off):
        """A sheet on each door, `across` metres to the viewer's right of the board's middle."""
        return [sheet((side * (0.8 + off), 0.3 + side * across, height), right * wide / 2, (0, 0, high / 2), cell)
                for side, right in doors]

    boards = flat_faces("door_boards", on_doors(0, 0.55, 0.6, 0.42, colour("board"), OFF), marks, collection)
    for name, across, cell, height, size in (
        ("number_tens", -0.15, car_pictures.DIGITS, 0.49, (0.3, 0.3)),
        ("number_units", 0.15, car_pictures.DIGITS, 0.49, (0.3, 0.3)),
        ("number_below_10", 0.0, car_pictures.DIGITS, 0.49, (0.3, 0.3)),
        ("rally_plate", 0.0, car_pictures.PLATES, 0.7, (0.6, 0.095)),
    ):
        flat_faces(name, on_doors(across, height, *size, cell, OFF_TWICE), marks, inner["numbers"])
    flat_faces("rev_display", [sheet((-0.35, -0.344, 0.95), (-0.04, 0, 0), (0, 0, 0.055), car_pictures.REVS)], marks,
               collection)

    # The lamps on the body: (lamps, facing, low, high, dark, lit) of the right side; the left is its mirror.
    front, rear = (0, -1, 0), (0, 1, 0)
    lenses = []
    for name, facing, low, high, dark, lit in (
        ("head", front, (-0.8, None, 0.63), (-0.53, None, 0.8), "clear dark", "clear lit"),
        ("tail", rear, (-0.8, None, 0.71), (-0.53, None, 0.8), "red dark", "red lit"),
        ("brake", rear, (-0.8, None, 0.63), (-0.53, None, 0.72), "red dark", "red bright"),
        ("reverse", rear, (-0.54, None, 0.63), (-0.26, None, 0.72), "clear dark", "clear lit"),
        ("fog", rear, (-0.54, None, 0.71), (-0.26, None, 0.8), "red dark", "red bright"),
        ("brake_middle", rear, (-0.27, None, 0.71), (0.27, None, 0.8), "red dark", "red bright"),
    ):
        sides = [("_right", low, high), ("_left", (-high[0],) + low[1:], (-low[0],) + high[1:])]
        for side, lo, hi in [("", low, high)] if name == "brake_middle" else sides:
            lenses += skin_faces(body, facing, lo, hi, colour(dark))
            lamp = flat_faces("lit_" + name + side, skin_faces(body, facing, lo, hi, colour(lit)), marks,
                              inner["lamps"])
            for v in lamp.data.vertices:
                v.co += Vector(facing) * (OFF_TWICE - OFF)
    lenses = flat_faces("lamp_lenses", lenses, marks, collection)
    for obj in (boards, lenses):
        # Faces of the body that lie on others of it: drawn after them.
        obj.data.attributes.new("rc2k_over", "INT", "FACE").data.foreach_set("value", [1] * len(obj.data.polygons))
    # The night stages' lamps: four on the lamps' bar, two in the front bumper.
    for number, (x, y, z) in enumerate(((-0.4, -1.9, 0.7), (-0.15, -1.9, 0.7), (0.15, -1.9, 0.7), (0.4, -1.9, 0.7),
                                        (-0.55, -2.1, 0.45), (0.55, -2.1, 0.45)), 1):
        flat_faces("lit_spot_%d" % number, [sheet((x, y - OFF, z), (0.09, 0, 0), (0, 0, 0.05), colour("yellow lit"))],
                   marks, inner["lamps"])

    for wheel_name, side, axle in (("wheel_fl", 1, -1.3), ("wheel_fr", -1, -1.3), ("wheel_rl", 1, 1.3),
                                   ("wheel_rr", -1, 1.3)):
        for look, cell in (("slow", car_pictures.SLOW), ("fast", car_pictures.FAST)):
            flat_faces("%s_%s" % (wheel_name, look), [rim(side, axle, cell)], rims, collection)

    glass = [sheet(middle, right, up, GLASS_CELLS[shape(name)]) for name, middle, right, up in PANES]
    # The panes from inside, too.
    glass += [sheet(middle, -Vector(right), up, GLASS_CELLS[shape(name)]) for name, middle, right, up in PANES]
    flat_faces("windows", glass, clear, collection)
    for name, middle, right, up in PANES:
        out = Vector(right).cross(Vector(up)).normalized()
        flat_faces("crack_" + name, [sheet(Vector(middle) + out * OFF, right, up, car_pictures.CRACKS)], cracks,
                   inner["cracks"])

    for name, place in (
        ("head", (-0.667, -1.82, 0.72)), ("spot_1", (-0.4, -1.92, 0.7)), ("spot_2", (-0.15, -1.92, 0.7)),
        ("spot_3", (-0.55, -2.12, 0.45)), ("brake", (-0.667, 1.82, 0.675)), ("brake_middle", (0.0, 1.82, 0.76)),
        ("tail", (-0.667, 1.82, 0.76)), ("reverse", (-0.4, 1.82, 0.675)), ("fog", (-0.4, 1.82, 0.76)),
    ):
        light = bpy.data.objects.new("light_" + name, None)
        light.empty_display_type, light.empty_display_size, light.location = "SPHERE", 0.05, place
        collection.objects.link(light)


# The crumpled shape: the same points moved, each by a named push. A push moves the points within `radius` metres of
# `centre` by `move` (x, y, z in metres), the most at the centre and less towards the edge. The car's front is -Y and
# its left +X, so the pushes go back along +Y at the front and forwards along -Y at the rear. None reaches the doors'
# boards; each lamp and window has one, so that a lamp can fail and a window crack.
PUSHES = [
    # name,                 centre,              radius, move
    ("front left corner", (0.8, -1.8, 0.55), 0.7, (-0.12, 0.20, -0.03)),  # a hit on the left of the nose
    ("front right corner", (-0.8, -1.8, 0.55), 0.6, (0.06, 0.14, -0.02)),  # a lighter touch on the right
    ("bonnet edge", (0.1, -1.8, 0.8), 0.6, (0.0, 0.10, -0.12)),  # the bonnet's front edge folds down
    ("left side", (0.8, -0.6, 0.55), 0.5, (-0.10, 0.0, 0.0)),  # a scrape along the left wing
    ("rear left corner", (0.8, 1.8, 0.55), 0.6, (-0.06, -0.12, -0.02)),  # a touch on the other rear corner
    ("rear right corner", (-0.8, 1.8, 0.55), 0.65, (0.10, -0.20, -0.04)),  # a crushed rear corner
    ("tail edge", (0.0, 1.8, 0.8), 0.5, (0.0, -0.08, -0.05)),  # the boot's edge folds
    ("windscreen's top", (0.2, -0.5, 1.3), 0.8, (0.0, 0.08, -0.07)),  # the roof comes down at the front
    ("roof's left", (0.7, 0.4, 1.3), 0.8, (-0.08, 0.0, -0.05)),  # and is pushed in from each side
    ("roof's right", (-0.7, 0.4, 1.3), 0.8, (0.08, 0.0, -0.05)),
    ("roof's rear", (0.0, 1.2, 1.3), 0.8, (0.0, -0.08, -0.06)),
]
# The parts the pushes bend: the body with what lies on it, the glass and its cracks.
BENT = ("body", "outside", "door_boards", "lamp_lenses", "windows", "crack_", "lit_head", "lit_tail", "lit_brake", "lit_reverse",
        "lit_fog")


def crumple(objects):
    """Gives the bent parts their shape key `dent`."""
    for obj in objects:
        if not obj.name.startswith(BENT):
            continue
        obj.shape_key_add(name="Basis")
        dent = obj.shape_key_add(name="dent")
        # Value 0: Blender shows the car whole (as the game draws it); the key is the crumpled shape at value 1.
        dent.value = 0.0
        for point, v in zip(dent.data, obj.data.vertices):
            moved = Vector(v.co)
            for _, centre, radius, move in PUSHES:
                distance = (v.co - Vector(centre)).length
                if distance < radius:
                    moved += Vector(move) * (1.0 - (distance / radius) ** 2)
            point.co = moved


def main():
    args = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    if not args:
        sys.exit("usage: blender -b --python make_car.py -- <mod folder>")
    folder = os.path.abspath(args[0])
    blend = os.path.abspath(args[1]) if len(args) > 1 else os.path.join(HERE, "..", "blender", "samples", CAR_ID + ".blend")
    os.makedirs(os.path.join(folder, "cars"), exist_ok=True)
    with open(os.path.join(folder, "mod.toml"), "w") as f:
        f.write(MOD_TOML)
    exporter = load_exporter()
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
    skin["rc2k_shine"] = PAINT_SHINE
    marks = material("marks", picture("marks", car_pictures.marks))
    rims = material("rims", picture("rims", car_pictures.rims))
    # On gravel and snow tyres the wheels have rims of their own.
    exporter.assets.material_image(rims)[exporter.ON_GRAVEL] = picture("rims_gravel", car_pictures.gravel_rims)
    clear = material("glass", picture("glass", car_pictures.glass(GLASS_CELLS), alpha=True))
    exporter.assets.see_through_magenta(clear)
    cracks = material("cracks", picture("cracks", car_pictures.cracks))
    cracks["rc2k_game_picture"] = GAME_CRACKS
    # Blender's axes: the car's front is -Y, its left +X (its right -X), the ground z = 0. Length 4 m, width 1.7 m.
    parts = [
        ("body", skin, lambda bm: (shell(bm, (0, 0, 0.55), (1.6, 3.6, 0.5), 5), cabin(bm))),
        ("interior", rubber, cockpit),
        ("wheel_fl", rubber, lambda bm: wheel(bm, (0.8, -1.3, 0.3))),
        ("wheel_fr", rubber, lambda bm: wheel(bm, (-0.8, -1.3, 0.3))),
        ("wheel_rl", rubber, lambda bm: wheel(bm, (0.8, 1.3, 0.3))),
        ("wheel_rr", rubber, lambda bm: wheel(bm, (-0.8, 1.3, 0.3))),
        ("front_bumper", skin, lambda bm: box(bm, (0, -1.95, 0.45), (1.7, 0.3, 0.3))),
        ("bonnet", skin, lambda bm: box(bm, (0, -1.1, 0.85), (1.5, 1.2, 0.15))),
        ("rear_bumper", skin, lambda bm: box(bm, (0, 1.95, 0.45), (1.7, 0.3, 0.3))),
        ("spoiler", rubber, lambda bm: box(bm, (0, 1.75, 0.88), (1.5, 0.3, 0.08))),
        ("outside", skin, lambda bm: box(bm, (0, 0.2, 1.35), (0.5, 0.45, 0.08))),
        ("lamps", skin, lambda bm: box(bm, (0, -1.85, 0.7), (1.05, 0.1, 0.12))),
        ("mirror_a", skin, lambda bm: box(bm, (-0.85, -0.35, 0.95), (0.12, 0.1, 0.1))),
        ("mirror_b", skin, lambda bm: box(bm, (0.85, -0.35, 0.95), (0.12, 0.1, 0.1))),
        ("hull", skin, hull),
    ]
    objects = {}
    for name, mat, fill in parts:
        obj = build(name, fill, mat, collection)
        if mat is skin:
            lay_skin(obj)
        else:
            unwrap(obj)
        objects[name] = obj
    changing_parts(collection, objects["body"], marks, rims, clear, cracks)
    rain_and_exhaust(collection, rubber)
    seat_driver(collection, material("driver", picture("driver", car_driver.picture)))
    crumple(collection.all_objects)
    sort_out(collection, exporter.looks.collection_of)
    # The hull is only points the car hits with: drawn as wire, so the car shows through it.
    objects["hull"].display_type = "WIRE"
    collection["rc2k_name"] = "Box Racer"
    collection["rc2k_base"] = 3
    collection["rc2k_category"] = "BR7"
    collection["rc2k_rev_display"] = 1000
    # The car's own sounds and pictures: files made by make_car_media.py and by the game, named by the collection's
    # properties for the exporter.
    run_script("make_car_media.py", folder)
    pictures_by_the_game(folder)
    choose_van(collection)
    collection["rc2k_description"] = "\n".join(DESCRIPTION)
    collection["rc2k_figures"] = SPEC + SHEET
    exporter.pages.keep_texts(collection, os.path.join(HERE, "..", "..", "mods", CAR_ID))
    # The driver's eye in the right seat, and the interior view's behind the seats' middle. Neither inside the glass:
    # glass drawn around the eye covers the whole view. The dashboard is far enough from both to be drawn (what is
    # within some 0.4 m of the eye is not).
    collection["rc2k_driver_eye"] = (0.35, 1.1, -0.35)
    collection["rc2k_interior_eye"] = (0.0, 1.1, -0.45)
    collection["rc2k_icon"], collection["rc2k_icon_mask"] = ICONS
    collection["rc2k_sound_revs"] = "media/box_revs.wav"
    collection["rc2k_sound_throttle"] = "media/box_throttle.wav"
    collection["rc2k_sound_announcer"] = "media/box_name.wav"
    collection["rc2k_picture_service"] = "media/box_service.png"
    collection["rc2k_pictures_pages"] = ",".join("media/box_page%d.png" % n for n in range(1, 5))
    collection["rc2k_pictures_slides"] = ",".join("media/box_slide%d.png" % n for n in range(1, 8))
    collection["rc2k_picture_results"] = "media/box_small.pcx"
    # One look of each thing in sight, as the add-on's importer leaves them.
    for obj in collection.all_objects:
        obj.hide_set(obj.name.startswith(("lit_", "crack_", "number_below_10", "inside_wiper")) or obj.name.endswith("_fast"))
    make_mud()
    text = sample_blend.readme("README", README)
    sample_blend.show(text, (0.0, 0.0, 0.6), 7.5, objects["body"], "COLLECTION")
    os.makedirs(os.path.dirname(blend), exist_ok=True)
    sample_blend.save(blend)
    # Another Blender draws the saved car, so its yard and lights stay out of this scene.
    subprocess.run([bpy.app.binary_path, "-b", "--factory-startup", blend, "--python-exit-code", "1", "--python",
                    os.path.join(HERE, "make_car_slides.py"), "--", folder], check=True)
    lay_beside(collection, folder, os.path.dirname(blend))
    # The car's file is written from the collection alone: what an older one says does not stay.
    car_file = os.path.join(folder, "cars", CAR_ID + ".toml")
    if os.path.exists(car_file):
        os.remove(car_file)
    # The export as a modder does it: nothing selected, so the active collection's meshes.
    bpy.ops.export_scene.rc2k_car(filepath=car_file)


main()
