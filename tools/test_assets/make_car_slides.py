"""Renders the Box Racer's slideshow and the backgrounds of its four pages, for the car choice, from the sample
Blender file:

    blender -b tools/blender/samples/rc2k_test_car.blend --python tools/test_assets/make_car_slides.py -- <mod folder> [number]

Writes `media/box_slide1.png` ... `box_page4.png` in the mod's folder (with a number: that one only, the pages after
the slides), 640 x 480 and 800 x 600, as the game's are; make_car.py runs it. The place is made here from nothing: a gravel yard, boxes and cones. The
game lays its title bar over the top of a slide, so the car stays below it. A page is one picture in shades of blue,
dim enough for the texts and the turning car over it.
"""

import bpy
import math
import numpy
import os
import random
import sys
from mathutils import Vector

SIZE, PAGE_SIZE = (640, 480), (800, 600)
SAMPLES = 96
SUN = (math.radians(50), 0.0, math.radians(-35))
DAY, NIGHT = (0.35, 0.55, 0.85), (0.02, 0.03, 0.07)

# Each picture: where the camera is and what it looks at (metres; the car's front is towards -Y), its lens in
# millimetres, and how the car is shown.
SLIDES = [
    ((4.6, -5.6, 1.9), (0.0, -0.1, 0.8), 45, "day"),
    ((-4.8, 5.4, 2.3), (0.0, 0.1, 0.8), 45, "day"),
    ((7.6, -0.4, 1.1), (0.0, 0.0, 0.9), 50, "day"),
    ((-1.9, -4.6, 0.45), (0.0, -0.6, 0.85), 32, "day"),
    ((2.6, -2.9, 6.0), (0.0, 0.1, 0.5), 45, "day"),
    ((5.6, -5.6, 2.2), (0.3, -1.1, 0.75), 38, "night"),
    ((3.9, -5.0, 2.2), (0.0, -0.2, 0.75), 45, "crashed"),
]
# The pages behind the car's description, engine, transmission and measures.
PAGES = [
    ((3.6, -4.4, 1.5), (0.4, -0.2, 0.8), 40, "day"),
    ((-1.2, -4.2, 1.1), (0.2, -0.8, 0.75), 38, "day"),
    ((2.2, -2.9, 0.5), (0.3, -1.2, 0.5), 32, "day"),
    ((-6.4, 0.3, 1.2), (0.0, 0.3, 0.75), 40, "day"),
]
# The page's darkest and lightest blue.
PAGE_BLUES = ((12, 14, 70), (74, 88, 196))


def plain(name, colour, strength=0.0):
    """A material of one colour, which gives light of its own when it has a strength."""
    mat = bpy.data.materials.new(name)
    if bpy.app.version < (5, 0, 0):
        mat.use_nodes = True
    shader = mat.node_tree.nodes["Principled BSDF"]
    shader.inputs["Base Color"].default_value = (*colour, 1.0)
    shader.inputs["Roughness"].default_value = 0.85
    shader.inputs["Emission Color"].default_value = (*colour, 1.0)
    shader.inputs["Emission Strength"].default_value = strength
    return mat


def glass(picture):
    """Glass thin enough to look through, tinted as the game draws a car's windows, with the trim of its picture."""
    mat = plain("slide_glass", (0.02, 0.04, 0.06))
    nodes, links = mat.node_tree.nodes, mat.node_tree.links
    shader = nodes["Principled BSDF"]
    shader.inputs["Roughness"].default_value = 0.05
    image = nodes.new("ShaderNodeTexImage")
    image.image = picture
    # The picture is solid at the trim and clear at the glass, which is seen this much.
    seen = nodes.new("ShaderNodeMapRange")
    seen.inputs["To Min"].default_value = 0.3
    links.new(image.outputs["Alpha"], seen.inputs["Value"])
    links.new(seen.outputs["Result"], shader.inputs["Alpha"])
    return mat


def thing(add, mat, **places):
    """An object of the yard, made by one of Blender's own `add` operators."""
    add(**places)
    obj = bpy.context.object
    obj.data.materials.append(mat)
    return obj


def yard():
    """The ground, a wall of boxes far behind on every side and a few cones."""
    chance = random.Random(4)
    thing(bpy.ops.mesh.primitive_plane_add, plain("slide_ground", (0.26, 0.21, 0.16)), size=400)
    box_colours = [plain("slide_box%d" % n, c) for n, c in enumerate(
        ((0.42, 0.28, 0.15), (0.5, 0.35, 0.2), (0.33, 0.22, 0.12)))]
    for n in range(44):
        turn = 2 * math.pi * n / 44
        side = chance.uniform(1.4, 3.0)
        away = chance.uniform(15, 21)
        thing(bpy.ops.mesh.primitive_cube_add, chance.choice(box_colours), size=side,
              location=(away * math.cos(turn), away * math.sin(turn), side / 2),
              rotation=(0, 0, chance.uniform(0, math.pi)))
    orange = plain("slide_cone", (0.9, 0.2, 0.03))
    for x, y in ((-2.9, -3.2), (-3.3, 0.6), (-2.8, 4.2), (3.6, 4.4), (-0.6, 6.2), (-1.4, -7.5)):
        thing(bpy.ops.mesh.primitive_cone_add, orange, radius1=0.2, radius2=0.03, depth=0.6, location=(x, y, 0.3))


def dress(way):
    """Shows the car as `way` says: whole by day, its lamps lit at night, or dented with its glass cracked."""
    # The list first: Blender makes `all_objects` anew while the loop changes the objects.
    for obj in list(bpy.data.collections["rc2k_test_car"].all_objects):
        name = obj.name
        hidden = name.startswith(("hull", "rain_windscreen", "number_below_10", "inside_wiper", "lit_", "crack_")) \
            or name.endswith("_fast")
        if name.startswith("lit_") and way == "night":
            hidden = name.startswith(("lit_brake", "lit_reverse"))
        if name.startswith("crack_") and way == "crashed":
            hidden = False
        obj.hide_render = hidden
        keys = obj.type == "MESH" and obj.data.shape_keys
        if keys and "dent" in keys.key_blocks:
            keys.key_blocks["dent"].value = 1.0 if way == "crashed" else 0.0


def light(way):
    """The sky, the sun and, at night, what the headlamps throw on the ground."""
    scene = bpy.context.scene
    sky = scene.world.node_tree.nodes["Background"].inputs
    sky["Color"].default_value = (*(NIGHT if way == "night" else DAY), 1.0)
    sky["Strength"].default_value = 1.0
    bpy.data.objects["slide_sun"].data.energy = 0.45 if way == "night" else 3.5
    for obj in bpy.data.objects:
        if obj.name.startswith("slide_beam"):
            obj.hide_render = way != "night"


def prepare():
    """The yard, the lights, the camera and the way the pictures are drawn."""
    scene = bpy.context.scene
    # The yard's things go beside the car's collection, not into it.
    bpy.context.view_layer.active_layer_collection = bpy.context.view_layer.layer_collection
    windows = bpy.data.objects["windows"]
    for n in range(len(windows.data.materials)):
        windows.data.materials[n] = glass(bpy.data.images["glass"])
    # The lamps' lit faces give light; the tail lamps' are red.
    for obj in bpy.data.objects:
        if obj.name.startswith("lit_"):
            red = obj.name.startswith(("lit_tail", "lit_brake"))
            lit = plain("slide_" + obj.name, (1.0, 0.03, 0.02) if red else (1.0, 0.93, 0.75), 6.0)
            for n in range(len(obj.data.materials)):
                obj.data.materials[n] = lit
    yard()
    scene.world = scene.world or bpy.data.worlds.new("World")
    if bpy.app.version < (5, 0, 0):
        scene.world.use_nodes = True
    sun = bpy.data.objects.new("slide_sun", bpy.data.lights.new("slide_sun", "SUN"))
    sun.rotation_euler, sun.data.angle = SUN, math.radians(1.5)
    scene.collection.objects.link(sun)
    for n, x in enumerate((-0.667, 0.667)):
        beam = bpy.data.objects.new("slide_beam%d" % n, bpy.data.lights.new("slide_beam%d" % n, "SPOT"))
        beam.data.energy, beam.data.spot_size, beam.data.color = 500, math.radians(55), (1.0, 0.93, 0.75)
        beam.data.spot_blend = 0.6
        beam.location = (x, -2.2, 0.72)
        beam.rotation_euler = Vector((x * 0.1, -1.0, -0.16)).to_track_quat("-Z", "Y").to_euler()
        scene.collection.objects.link(beam)
    scene.camera = bpy.data.objects.new("slide_camera", bpy.data.cameras.new("slide_camera"))
    scene.collection.objects.link(scene.camera)
    scene.camera.data.clip_start = 0.02
    render = scene.render
    render.engine = "CYCLES"
    scene.cycles.device, scene.cycles.samples, scene.cycles.seed = "CPU", SAMPLES, 1
    scene.cycles.use_denoising = True
    scene.view_settings.view_transform = "Standard"
    render.resolution_percentage = 100
    render.film_transparent = False
    render.image_settings.file_format, render.image_settings.color_mode = "PNG", "RGB"
    render.image_settings.color_depth, render.image_settings.compression = "8", 100


def tint(path):
    """Makes the picture at `path` a page's: its light and dark in shades of blue."""
    image = bpy.data.images.load(path)
    # The file's own values, neither read nor written as colours of light.
    image.colorspace_settings.name = "Non-Color"
    pixels = numpy.empty(len(image.pixels), numpy.float32)
    image.pixels.foreach_get(pixels)
    pixels = pixels.reshape(-1, 4)
    grey = (pixels[:, :3] @ numpy.array((0.3, 0.59, 0.11), numpy.float32))[:, None]
    dark, light = (numpy.array(blue, numpy.float32) / 255 for blue in PAGE_BLUES)
    pixels[:, :3] = dark + (light - dark) * grey
    image.pixels.foreach_set(pixels.ravel())
    image.save()


def main():
    args = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    if not args:
        sys.exit("usage: blender -b <sample>.blend --python make_car_slides.py -- <mod folder> [number]")
    prepare()
    camera, render = bpy.context.scene.camera, bpy.context.scene.render
    pictures = [("box_slide%d.png" % n, SIZE, slide) for n, slide in enumerate(SLIDES, 1)]
    pictures += [("box_page%d.png" % n, PAGE_SIZE, page) for n, page in enumerate(PAGES, 1)]
    for number, (name, size, (place, target, lens, way)) in enumerate(pictures, 1):
        if len(args) > 1 and int(args[1]) != number:
            continue
        camera.location, camera.data.lens = place, lens
        camera.rotation_euler = (Vector(target) - Vector(place)).to_track_quat("-Z", "Y").to_euler()
        dress(way)
        light(way)
        render.resolution_x, render.resolution_y = size
        render.filepath = os.path.join(os.path.abspath(args[0]), "media", name)
        bpy.ops.render.render(write_still=True)
        if size == PAGE_SIZE:
            tint(render.filepath)


main()
