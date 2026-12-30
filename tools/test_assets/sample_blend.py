"""Saves a scene made by make_car.py or make_pack.py as a sample .blend for modders (`tools/blender/samples/`): a
Text block that says what each part is, shown in the Layout workspace's bottom area in place of the timeline and in
the Scripting workspace's text editor, the 3D view drawing the objects with their pictures, and the pictures packed
in the file.
"""

import bpy


def readme(name, body):
    """A Text block `name` holding `body`."""
    text = bpy.data.texts.get(name) or bpy.data.texts.new(name)
    text.clear()
    text.write(body)
    text.cursor_set(0)
    return text


def show(text, location, distance, active, properties):
    """The Layout workspace's timeline and the Scripting workspace's text editor show `text`; the Layout's 3D view
    draws the pictures and looks at `location` from `distance` metres, from the front and above; `active` is the
    active object and `properties` the tab the Properties editor shows (OBJECT, COLLECTION, ...)."""
    bpy.context.view_layer.objects.active = active
    scripting = bpy.data.screens.get("Scripting")
    for area in scripting.areas if scripting else []:
        if area.type == "TEXT_EDITOR":
            area.spaces.active.text = text
    screen = bpy.data.screens.get("Layout")
    if screen is None:
        return
    for area in screen.areas:
        if area.ui_type == "TIMELINE":
            area.type = "TEXT_EDITOR"
            space = area.spaces.active
            space.text = text
            space.top = 0
            space.show_word_wrap = True
            space.show_line_numbers = False
        elif area.type == "PROPERTIES":
            area.spaces.active.context = properties
        elif area.type == "VIEW_3D":
            space = area.spaces.active
            space.shading.type = "SOLID"
            space.shading.color_type = "TEXTURE"
            space.overlay.show_floor = True
            view = space.region_3d
            view.view_location = location
            view.view_distance = distance
            # From the car's front left, a little above (the front is -Y).
            view.view_rotation = (0.82, 0.43, -0.17, -0.33)
            view.view_perspective = "PERSP"


def save(path):
    """Nothing selected (the exporter then takes the active collection's meshes), the file saved compressed."""
    for obj in bpy.context.view_layer.objects:
        obj.select_set(False)
    # A file window's last folder is one of this machine's.
    for screen in bpy.data.screens:
        for area in screen.areas:
            for space in area.spaces:
                if space.type == "FILE_BROWSER" and space.params:
                    space.params.directory = b"//"
    # No .blend1 backup beside the sample; the user's preference is put back.
    paths = bpy.context.preferences.filepaths
    versions, paths.save_version = paths.save_version, 0
    try:
        bpy.ops.wm.save_as_mainfile(filepath=path, compress=True, relative_remap=True)
    finally:
        paths.save_version = versions
