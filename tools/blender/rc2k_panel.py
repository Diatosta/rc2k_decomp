"""The car add-on's panel in the 3D view's sidebar (N, the tab "Rally"): the car seen through the game's four camera
views, with only what the game draws in each, the shine and shade of its materials (`rc2k_surface`), and its mud
(`rc2k_mud`): made, painted and shown. The panel "The car" has its name and base car, and
counts its points and directions of light. And the form "Car pages", there and in the Properties editor's Collection tab:
what the car choice's pages say of the car (`rc2k_pages`); and beside it "Pictures and sounds" (`rc2k_media`) and "How it drives" (`rc2k_drive`)."""

import json
import os
import subprocess
import tempfile
import time

import bpy

if __package__:
    from . import rc2k_assets as assets
    from . import rc2k_car as car
    from . import rc2k_drive as drive
    from . import rc2k_looks as looks
    from . import rc2k_media as media
    from . import rc2k_mud as mud
    from . import rc2k_pages as pages
    from . import rc2k_service as service
    from . import rc2k_surface as surface
else:
    import rc2k_assets as assets
    import rc2k_car as car
    import rc2k_drive as drive
    import rc2k_looks as looks
    import rc2k_media as media
    import rc2k_mud as mud
    import rc2k_pages as pages
    import rc2k_service as service
    import rc2k_surface as surface

INSIDE = {"body", "interior", "bonnet", "mirror_a", "mirror_b", "inside_wiper_a", "inside_wiper_b", *car.cabin.PARTS}
# What the game draws of the player's car in each view. The lamps are seen from the car at night only.
SEEN = {"bumper": set(), "bonnet": {"body", "bonnet", "outside"}, "driver": INSIDE, "interior": INSIDE}
VIEW_LABELS = {"bumper": "Bumper", "bonnet": "Bonnet", "driver": "Driver", "interior": "Interior"}
# The scene's property while a view is looked through: how things were before.
BEFORE = "rc2k_before_view"
# The camera made for a view the car has none for, taken away afterwards.
SPARE_CAMERA = "rc2k spare camera"


def car_of(context):
    """The collection of the car the panel is about: the one the active object or the active collection is in, else
    the scene's only car, else the active collection. A car nobody named yet is known by its wheels."""
    inside = context.scene.collection.children_recursive
    cars = [c for c in inside if drive.NAME in c or drive.BASE in c] or [c for c in inside if is_car(c)]
    active, layer = context.view_layer.objects.active, context.view_layer.active_layer_collection.collection
    for found in cars:
        if active and active.name in found.all_objects:
            return found
    for found in cars:
        if layer == found or layer in found.children_recursive:
            return found
    if len(cars) == 1:
        return cars[0]
    return layer


def is_car(collection):
    """Whether the collection holds a car: one of its meshes is a wheel."""
    return any(o.type == "MESH" and car.role_of(o.name) in car.WHEELS for o in collection.all_objects)


def meshes_of(collection):
    """The car's meshes: all but its hull and the place of the rain, which are not seen."""
    return [o for o in collection.all_objects if o.type == "MESH" and car.role_of(o.name) != "hull"
            and not o.name.lower().startswith(car.WINDSCREEN_NAME)]


def part_of(obj):
    """The part of the car a mesh is of."""
    found = looks.looks_of(obj.name)
    return looks.part_of(found[0], obj.get("rc2k_part"), car.ROLES) if found else car.role_of(obj.name)


def to_object_mode(context):
    active = context.view_layer.objects.active
    if active and active.mode != "OBJECT":
        bpy.ops.object.mode_set(mode="OBJECT")


# ---- the views ----

def back(context):
    """Ends the look through a view: everything as it was before."""
    scene, space = context.scene, context.space_data
    if BEFORE not in scene:
        return
    before = json.loads(scene[BEFORE])
    del scene[BEFORE]
    for name, hidden in before["hidden"].items():
        obj = scene.objects.get(name)
        if obj and obj.name in context.view_layer.objects:
            obj.hide_set(hidden)
    scene.camera = scene.objects.get(before["camera"]) if before["camera"] else None
    spare = bpy.data.objects.get(SPARE_CAMERA)
    if spare:
        bpy.data.cameras.remove(spare.data)
    if space and space.type == "VIEW_3D":
        region = space.region_3d
        region.view_perspective = before["perspective"] if before["perspective"] != "CAMERA" else "PERSP"
        region.view_rotation, region.view_location = before["rotation"], before["location"]
        region.view_distance = before["distance"]
        space.shading.show_backface_culling = before["culling"]


def look_through(context, collection, view):
    """Looks through the car's camera of `view` and hides what the game does not draw in it."""
    back(context)
    scene, space = context.scene, context.space_data
    region = space.region_3d
    objects = [o for o in collection.all_objects if o.name in context.view_layer.objects]
    scene[BEFORE] = json.dumps({
        "hidden": {o.name: o.hide_get() for o in objects}, "camera": scene.camera.name if scene.camera else "",
        "perspective": region.view_perspective, "rotation": list(region.view_rotation),
        "location": list(region.view_location), "distance": region.view_distance,
        "culling": space.shading.show_backface_culling})
    scene.camera = next((o for o in objects if o.type == "CAMERA" and car.view_of(o.name) == view), None) or spare_camera(
        context, collection, view)
    seen = SEEN[view]
    parts = {o.name: part_of(o) for o in meshes_of(collection)}
    for obj in objects:
        part = parts.get(obj.name)
        # The inside wipers are hidden until they are looked at from the seats; what else is hidden is so on purpose.
        shown = part in seen and (not obj.hide_get() or part.startswith("inside_wiper"))
        obj.hide_set(not shown)
    region.view_perspective = "CAMERA"
    # The game draws a face from its front only: from a seat the car's outer side is not in the way.
    space.shading.show_backface_culling = True


def spare_camera(context, collection, view):
    """A camera for a view the car has none for: where the game would look from, its base car's eye if it gives none."""
    eye = car.view_eyes(collection).get(car.eye_key(view))
    if eye is None:
        base = int(collection.get("rc2k_base", 3))
        eye = car.game_car_eyes(base, car.GAME_CARS[base])[view]
    camera = car.view_camera(SPARE_CAMERA, eye)
    context.scene.collection.objects.link(camera)
    return camera


class LookThrough(bpy.types.Operator):
    """Look through this camera of the car, seeing only what the game draws from there"""
    bl_idname = "rc2k.look_through"
    bl_label = "Look through a camera of the car"
    bl_options = {"REGISTER", "UNDO"}
    view: bpy.props.EnumProperty(name="View", items=[(v, label, "") for v, label in VIEW_LABELS.items()])

    @classmethod
    def poll(cls, context):
        return context.space_data and context.space_data.type == "VIEW_3D" and is_car(car_of(context))

    def execute(self, context):
        to_object_mode(context)
        try:
            look_through(context, car_of(context), self.view)
        except ValueError as why:
            back(context)
            self.report({"ERROR"}, str(why))
            return {"CANCELLED"}
        if not SEEN[self.view]:
            self.report({"INFO"}, "The game draws nothing of the car in this view")
        return {"FINISHED"}


class LookBack(bpy.types.Operator):
    """Stop looking through the car's camera: show everything as it was"""
    bl_idname = "rc2k.look_back"
    bl_label = "Back"
    bl_options = {"REGISTER", "UNDO"}

    @classmethod
    def poll(cls, context):
        return BEFORE in context.scene

    def execute(self, context):
        to_object_mode(context)
        back(context)
        return {"FINISHED"}


class ViewsPanel(bpy.types.Panel):
    bl_idname = "VIEW3D_PT_rc2k_views"
    bl_label = "Camera views"
    bl_space_type, bl_region_type, bl_category = "VIEW_3D", "UI", "Rally"

    def draw(self, context):
        layout = self.layout
        if not is_car(car_of(context)):
            layout.label(text="Import a car, or click one", icon="INFO")
            return
        grid = layout.grid_flow(row_major=True, columns=2, even_columns=True, align=True)
        for view, label in VIEW_LABELS.items():
            grid.operator(LookThrough.bl_idname, text=label).view = view
        if BEFORE in context.scene:
            layout.operator(LookBack.bl_idname, icon="LOOP_BACK")


# ---- the surface ----

class ShowSurface(bpy.types.Operator):
    """Show the shine and the shade of all the car's materials, about as the game draws them, in the Material Preview
    view. Nothing that is exported changes"""
    bl_idname = "rc2k.show_surface"
    bl_label = "Show on the whole car"
    bl_options = {"UNDO"}

    def execute(self, context):
        surface.show_on(meshes_of(car_of(context)))
        show_colours(context)
        return {"FINISHED"}


class SurfacePanel(bpy.types.Panel):
    bl_idname = "VIEW3D_PT_rc2k_surface"
    bl_label = "Surface"
    bl_space_type, bl_region_type, bl_category = "VIEW_3D", "UI", "Rally"

    def draw(self, context):
        layout, obj = self.layout, context.view_layer.objects.active
        if not is_car(car_of(context)):
            layout.label(text="Import a car, or click one", icon="INFO")
            return
        if obj is None or obj.type != "MESH" or obj.active_material is None:
            layout.label(text="Click a part of the car", icon="INFO")
        else:
            layout.label(text="Materials of %s:" % obj.name)
            layout.template_list("MATERIAL_UL_matslots", "rc2k", obj, "material_slots", obj, "active_material_index",
                                 rows=3)
            column = layout.column(align=True)
            column.prop(obj, surface.SHINE_SLIDER, slider=True)
            column.prop(obj, surface.SHADE_SLIDER, slider=True)
            if context.mode == "OBJECT":
                row = layout.row(align=True)
                row.operator("object.shade_auto_smooth", text="Round")
                row.operator("object.shade_flat", text="Flat")
        layout.operator(ShowSurface.bl_idname, icon="SHADING_TEXTURE")


# ---- the mud ----

def show_colours(context):
    """The solid view shows neither the mud nor the surface: Material Preview does."""
    space = context.space_data
    if space and space.type == "VIEW_3D" and space.shading.type in {"SOLID", "WIREFRAME"}:
        space.shading.type = "MATERIAL"


def has_mud(collection):
    return any(mud.map_of(assets.material_image(m)) for m in mud.materials_of(meshes_of(collection)))


class MakeMud(bpy.types.Operator):
    """Make the car's mud maps by its shape: the most low down, behind the wheels and at the back, hardly any on the
    roof, none on the glass and inside. Maps painted before are replaced"""
    bl_idname = "rc2k.make_mud"
    bl_label = "Make mud"
    bl_options = {"REGISTER", "UNDO"}

    @classmethod
    def poll(cls, context):
        return is_car(car_of(context))

    def execute(self, context):
        to_object_mode(context)
        collection = car_of(context)
        objects = meshes_of(collection)
        try:
            with car.in_sight(context, objects):
                pieces, _ = car.car_pieces(objects)
                made = car.automatic_mud(pieces, context.evaluated_depsgraph_get())
        except ValueError as why:
            self.report({"ERROR"}, str(why))
            return {"CANCELLED"}
        order = list(dict.fromkeys(name for _, obj, _ in pieces for name in car.worn_images(obj)))
        kept, left_out = mud.chosen(order, made)
        if not kept:
            self.report({"ERROR"}, "None of the car's outer faces wears a picture: give their materials an Image Texture")
            return {"CANCELLED"}
        mud.give_maps(objects, {name: made[name] for name in kept})
        if mud.NO_MUD in collection:
            del collection[mud.NO_MUD]
        setattr(context.scene, mud.SHOWN, mud.FILTHY)
        show_colours(context)
        if left_out:
            self.report({"WARNING"}, "The game puts mud on %d of a car's pictures: %d less muddy ones stay clean" % (mud.MAPS, left_out))
        return {"FINISHED"}


class ClearMud(bpy.types.Operator):
    """Take the car's mud maps away: it stays clean in the game"""
    bl_idname = "rc2k.clear_mud"
    bl_label = "No mud"
    bl_options = {"REGISTER", "UNDO"}

    @classmethod
    def poll(cls, context):
        return is_car(car_of(context))

    def execute(self, context):
        to_object_mode(context)
        collection = car_of(context)
        mud.give_maps(meshes_of(collection), {})
        collection[mud.NO_MUD] = True
        return {"FINISHED"}


def set_brush_colour(context, level):
    """The painting brush's colour, a grey of `level`, wherever this Blender keeps it."""
    paint = context.tool_settings.image_paint
    holders = [getattr(paint, "unified_paint_settings", None), getattr(context.tool_settings, "unified_paint_settings", None),
               paint.brush]
    for holder in holders:
        if holder is not None and hasattr(holder, "color"):
            holder.color, holder.secondary_color = (level,) * 3, (1 - level,) * 3


class PaintMud(bpy.types.Operator):
    """Paint on the car where mud gathers, with the brush. Hold Ctrl for the other way round"""
    bl_idname = "rc2k.paint_mud"
    bl_label = "Paint mud"
    bl_options = {"REGISTER", "UNDO"}
    level: bpy.props.FloatProperty(name="Mud", min=0.0, max=1.0, default=1.0)

    @classmethod
    def poll(cls, context):
        return is_car(car_of(context)) and has_mud(car_of(context))

    def execute(self, context):
        objects = meshes_of(car_of(context))
        muddy = [o for o in objects if any(mud.map_of(assets.material_image(m)) for m in mud.materials_of([o]))]
        target = context.view_layer.objects.active
        if target not in muddy or not target.visible_get():
            target = next((o for o in muddy if o.visible_get() and part_of(o) == "body"), None) or next(
                (o for o in muddy if o.visible_get()), None)
        if target is None:
            self.report({"ERROR"}, "The parts that gather mud are hidden")
            return {"CANCELLED"}
        if context.view_layer.objects.active != target or target.mode != "TEXTURE_PAINT":
            to_object_mode(context)
            for obj in context.selected_objects:
                obj.select_set(False)
            target.select_set(True)
            context.view_layer.objects.active = target
        for material in mud.materials_of(objects):
            mud.choose_node(material, painting=True)
        context.tool_settings.image_paint.mode = "MATERIAL"
        if target.mode != "TEXTURE_PAINT":
            bpy.ops.object.mode_set(mode="TEXTURE_PAINT")
        set_brush_colour(context, self.level)
        if getattr(context.scene, mud.SHOWN) == mud.CLEAN:
            setattr(context.scene, mud.SHOWN, mud.FILTHY)
        show_colours(context)
        return {"FINISHED"}


class PaintingDone(bpy.types.Operator):
    """Stop painting mud"""
    bl_idname = "rc2k.painting_done"
    bl_label = "Done painting"
    bl_options = {"REGISTER", "UNDO"}

    def execute(self, context):
        to_object_mode(context)
        for material in mud.materials_of(meshes_of(car_of(context))):
            mud.choose_node(material, painting=False)
        return {"FINISHED"}


class MudPanel(bpy.types.Panel):
    bl_idname = "VIEW3D_PT_rc2k_mud"
    bl_label = "Mud"
    bl_space_type, bl_region_type, bl_category = "VIEW_3D", "UI", "Rally"

    def draw(self, context):
        layout, collection = self.layout, car_of(context)
        if not is_car(collection):
            layout.label(text="Import a car, or click one", icon="INFO")
            return
        if not has_mud(collection):
            layout.label(text="The car stays clean" if collection.get(mud.NO_MUD) else "Made by itself on export")
            layout.operator(MakeMud.bl_idname, icon="BRUSH_DATA")
            return
        layout.prop(context.scene, mud.SHOWN, slider=True, text="Clean to filthy")
        if context.mode == "PAINT_TEXTURE":
            row = layout.row(align=True)
            row.operator(PaintMud.bl_idname, text="More mud").level = 1.0
            row.operator(PaintMud.bl_idname, text="Less mud").level = 0.0
            layout.operator(PaintingDone.bl_idname, icon="CHECKMARK")
            layout.label(text="Alt+Q over another part paints that")
            return
        layout.operator(PaintMud.bl_idname, icon="BRUSH_DATA").level = 1.0
        row = layout.row(align=True)
        row.operator(MakeMud.bl_idname, text="Make again")
        row.operator(ClearMud.bl_idname)


# ---- the car itself ----

# The cars' sizes as last counted, by their collections' names: how the car was then (`shape_of`) and `car.model_size`.
COUNTED = {}


def shape_of(collection):
    """What tells that a car changed since it was counted, cheap enough for every drawing of the panel."""
    return [(o.name, len(o.data.vertices), len(o.data.polygons), len(o.modifiers)) for o in meshes_of(collection)]


class CountCar(bpy.types.Operator):
    """Count the car's points, directions of light and faces as they would be exported. Blender's own statistics have
    the vertices only"""
    bl_idname = "rc2k.count_car"
    bl_label = "Count"
    bl_options = {"INTERNAL"}

    @classmethod
    def poll(cls, context):
        return is_car(car_of(context))

    def execute(self, context):
        to_object_mode(context)
        collection = car_of(context)
        try:
            size = car.counted(context, meshes_of(collection))
        except ValueError as why:
            self.report({"ERROR"}, str(why))
            return {"CANCELLED"}
        COUNTED[collection.name] = shape_of(collection), size
        return {"FINISHED"}


def draw_size(layout, collection):
    """The car's size as last counted, each figure beside its limit and red over it."""
    box = layout.box()
    row = box.row()
    row.label(text="Size", icon="MESH_DATA")
    then, size = COUNTED.get(collection.name, (None, None))
    row.operator(CountCar.bl_idname, text="Count again" if size else "Count")
    if not size:
        return
    if then != shape_of(collection):
        box.label(text="Changed since: count again", icon="INFO")
    for label, figure, most in (("Points", size["points"], assets.MOST_PARTS),
                                ("Directions of light", size["directions"], car.MOST_NORMALS),
                                ("Faces", size["faces"], assets.MOST_PARTS),
                                ("File, in KB", -(-size["bytes"] // 1024), car.FILE_BYTES // 1024)):
        row = box.row()
        row.alert = figure > most
        row.label(text=label)
        row.label(text="%d of %d" % (figure, most))
    if size["directions"] > car.MOST_NORMALS:
        box.label(text="The export rounds the directions", icon="INFO")


def draw_car(layout, collection):
    """The car's name, base car and category, there also for a car that has neither yet."""
    name = str(collection.get(drive.NAME, ""))
    category = drive.category_of(collection)
    why, column = drive.name_problem(name), layout.column()
    category_why = drive.category_problem(category)
    column.use_property_split, column.use_property_decorate = True, False
    row = column.row()
    row.alert = bool(why)
    row.prop(collection, "rc2k_car_name")
    column.prop(collection, "rc2k_car_base")
    row = column.row()
    row.alert = bool(category_why)
    row.prop(collection, "rc2k_car_category")
    column.prop(collection, "rc2k_car_rev_display")
    if why or category_why:
        column.label(text=why or category_why, icon="ERROR")
    else:
        column.label(text="In the menus: %s (%s)" % (name or "the file's name", drive.shown_class(collection)),
                     icon="INFO")


class CarPanel(bpy.types.Panel):
    bl_idname = "VIEW3D_PT_rc2k_car"
    bl_label = "The car"
    bl_space_type, bl_region_type, bl_category = "VIEW_3D", "UI", "Rally"
    bl_order = 0

    def draw(self, context):
        if is_car(car_of(context)):
            draw_car(self.layout, car_of(context))
            draw_size(self.layout, car_of(context))
        else:
            self.layout.label(text="Import a car, or click one", icon="INFO")
            self.layout.label(text="(a car has a mesh named wheel_fl)")


class CollectionCarPanel(bpy.types.Panel):
    bl_idname = "COLLECTION_PT_rc2k_car"
    bl_label = "Rally Championship: the car"
    bl_space_type, bl_region_type, bl_context = "PROPERTIES", "WINDOW", "collection"

    @classmethod
    def poll(cls, context):
        return context.collection is not None and is_car(context.collection)

    def draw(self, context):
        draw_car(self.layout, context.collection)


# ---- the car's pages ----

class PagesInLanguages(bpy.types.Operator):
    """Make the car's words ones in several languages: those it has are the English ones, shown in every language you
    write none for"""
    bl_idname = "rc2k.pages_in_languages"
    bl_label = "Write in other languages too"
    bl_options = {"UNDO"}

    def execute(self, context):
        collection = page_car(context)
        name = "".join(c if c.isascii() and c.isalnum() else "_" for c in str(collection.get("rc2k_name", "car")).lower())
        pages.put_in_languages(collection, name)
        return {"FINISHED"}


def page_car(context):
    """The car whose form is drawn: in the Properties editor the collection it shows, else the 3D view's car."""
    if context.area and context.area.type == "PROPERTIES" and context.collection:
        return context.collection
    return car_of(context)


def draw_pages(layout, context, collection):
    """The form: a field for each line, word and figure the car's pages show."""
    language, translated = getattr(context.window_manager, pages.LANGUAGE), pages.in_languages(collection) is not None
    if translated:
        layout.prop(context.window_manager, pages.LANGUAGE)
        written = [name for code, name in pages.LANGUAGES if pages.texts_in(collection).get(code)]
        layout.label(text="Written: " + ", ".join(written))
        if not pages.texts_in(collection).get(language):
            layout.label(text="Nothing in this one: the game shows English", icon="INFO")
    else:
        layout.operator(PagesInLanguages.bl_idname, icon="WORLD")

    def field(into, name, text):
        why = pages.problem(collection, name, language)
        row = into.row(align=True)
        row.alert = bool(why)
        # In grey, what the player reads while the field is empty: the English words, else the base car's.
        instead = pages.shown(collection, name, pages.DEFAULT_LANGUAGE) if translated else ""
        if not instead and name in pages.MOST:
            is_word = pages.MOST[name] is None
            instead = "the base car's" if is_word else drive.base_page(collection, name.partition(".")[2]) or "not known"
        row.prop(collection, pages.property_of(name), text=text, placeholder=instead)
        if why:
            into.label(text=why, icon="ERROR")

    lines = layout.box().column(align=True)
    lines.label(text="Description")
    for n in range(1, pages.LINES + 1):
        field(lines, "line.%d" % n, "")
    if any(len(pages.shown(collection, "line.%d" % n, language)) > pages.SEEN_LINE for n in range(1, pages.LINES + 1)):
        lines.label(text="Some %d characters of a line fit on the page" % pages.SEEN_LINE, icon="INFO")
    for title, fields in pages.PAGES:
        box = layout.box().column()
        box.use_property_split, box.use_property_decorate = True, False
        box.label(text=title)
        for key, name, _ in fields:
            field(box, "sheet." + key, name)
    layout.label(text="Only shown: the car drives by the form below", icon="INFO")


class PagesPanel(bpy.types.Panel):
    bl_idname = "VIEW3D_PT_rc2k_pages"
    bl_label = "Car pages"
    bl_space_type, bl_region_type, bl_category = "VIEW_3D", "UI", "Rally"
    bl_options = {"DEFAULT_CLOSED"}

    def draw(self, context):
        if is_car(car_of(context)):
            draw_pages(self.layout, context, car_of(context))
        else:
            self.layout.label(text="Import a car, or click one", icon="INFO")


class CollectionPagesPanel(bpy.types.Panel):
    bl_idname = "COLLECTION_PT_rc2k_pages"
    bl_label = "Rally Championship: car pages"
    bl_space_type, bl_region_type, bl_context = "PROPERTIES", "WINDOW", "collection"

    @classmethod
    def poll(cls, context):
        return context.collection is not None and is_car(context.collection)

    def draw(self, context):
        draw_pages(self.layout, context, context.collection)


# ---- the car's pictures and sounds ----

FILTERS = {"loop": "*.wav", "speech": "*.wav", "mask": "*.pcx"}
ANY_PICTURE = "*.png;*.pcx;*.jpg;*.jpeg;*.bmp;*.tga;*.tif;*.tiff;*.webp;*.exr"


def beside_the_file():
    """The folder of the Blender file, where the car's files are kept."""
    if not bpy.data.filepath:
        raise ValueError("save the Blender file first: the car's files are kept beside it")
    return os.path.dirname(bpy.data.filepath)


def pixels_of(path):
    """The pixels of any picture Blender or the add-on reads."""
    with open(path, "rb") as f:
        data = f.read()
    if (media.picture_head(data) or [""])[0] == "pcx":
        width, height, rgb = assets.read_pcx(data)
        pixels = media.numpy.full((height, width, 4), 255, media.numpy.uint8)
        pixels[:, :, :3] = media.numpy.frombuffer(bytes(rgb), media.numpy.uint8).reshape(height, width, 3)
        return pixels
    image = bpy.data.images.load(path, check_existing=False)
    try:
        return assets.image_pixels(image)
    finally:
        bpy.data.images.remove(image)


class PickFile(bpy.types.Operator):
    """Choose the file. A picture of another size or kind is made into what the game takes; the file is copied beside
    the Blender file and goes into the mod with the next export"""
    bl_idname = "rc2k.pick_file"
    bl_label = "Use this file"
    bl_options = {"UNDO", "INTERNAL"}

    key: bpy.props.StringProperty(options={"HIDDEN"})
    kind: bpy.props.StringProperty(options={"HIDDEN"})
    place: bpy.props.IntProperty(options={"HIDDEN"})
    car: bpy.props.StringProperty(options={"HIDDEN"})
    filepath: bpy.props.StringProperty(subtype="FILE_PATH", options={"SKIP_SAVE"})
    directory: bpy.props.StringProperty(subtype="DIR_PATH", options={"HIDDEN", "SKIP_SAVE"})
    files: bpy.props.CollectionProperty(type=bpy.types.OperatorFileListElement, options={"HIDDEN", "SKIP_SAVE"})
    filter_glob: bpy.props.StringProperty(options={"HIDDEN"})

    def invoke(self, context, event):
        try:
            self.filepath = os.path.join(beside_the_file(), "")
        except ValueError as why:
            self.report({"ERROR"}, str(why))
            return {"CANCELLED"}
        self.car = page_car(context).name
        self.filter_glob = FILTERS.get(self.kind, ANY_PICTURE)
        context.window_manager.fileselect_add(self)
        return {"RUNNING_MODAL"}

    def execute(self, context):
        collection = bpy.data.collections[self.car] if self.car else page_car(context)
        # Several files go into the slideshow, one into every other place.
        several = [os.path.join(self.directory, f.name) for f in self.files if f.name] if self.key == media.SLIDE_LIST else []
        paths = sorted(several) or [self.filepath]
        try:
            beside = beside_the_file()
            if self.key == media.SLIDE_LIST:
                there = len(media.files_of(collection, self.key))
                if max(there, self.place + len(paths)) > media.MOST_SLIDES:
                    raise ValueError("a slideshow has at most %d pictures" % media.MOST_SLIDES)
            for n, path in enumerate(paths):
                if not os.path.isfile(path):
                    raise ValueError("choose a file")
                picked = media.pick(path, self.kind, beside, pixels_of)
                # The first takes the place clicked, the others come at the end.
                media.put(collection, self.key, self.place if n == 0 else media.MOST_SLIDES, picked)
        except (ValueError, OSError, RuntimeError) as why:
            self.report({"ERROR"}, str(why))
            return {"CANCELLED"}
        return {"FINISHED"}


class DropFile(bpy.types.Operator):
    """Take this one away: the car has its base car's in its place (of a slideshow: one picture less)"""
    bl_idname = "rc2k.drop_file"
    bl_label = "Take away"
    bl_options = {"UNDO", "INTERNAL"}

    key: bpy.props.StringProperty()
    place: bpy.props.IntProperty()

    def execute(self, context):
        collection = page_car(context)
        if self.key == media.SLIDE_LIST:
            files = media.files_of(collection, self.key)
            media.put_files(collection, self.key, files[:self.place] + files[self.place + 1:])
        elif self.key == media.PAGE_LIST:
            files = media.files_of(collection, self.key)
            files[self.place] = ""
            media.put_files(collection, self.key, files)
        else:
            # An icon and its shape are nothing without each other.
            for key in ("rc2k_icon", "rc2k_icon_mask") if self.key.startswith("rc2k_icon") else (self.key,):
                collection.pop(key, None)
        return {"FINISHED"}


class SlideUp(bpy.types.Operator):
    """Show this picture before the one above it"""
    bl_idname = "rc2k.slide_up"
    bl_label = "Earlier"
    bl_options = {"UNDO", "INTERNAL"}

    place: bpy.props.IntProperty()

    def execute(self, context):
        files = media.files_of(page_car(context), media.SLIDE_LIST)
        n = self.place
        files[n - 1], files[n] = files[n], files[n - 1]
        media.put_files(page_car(context), media.SLIDE_LIST, files)
        return {"FINISHED"}


# ---- the pictures the game makes ----

class FindProgram(bpy.types.Operator):
    """Choose the game's program (rc2k, on Windows rc2k.exe, on macOS the application). It is asked for once"""
    bl_idname = "rc2k.find_program"
    bl_label = "This is the game's program"
    bl_options = {"INTERNAL"}

    filepath: bpy.props.StringProperty(subtype="FILE_PATH", options={"SKIP_SAVE"})

    def invoke(self, context, event):
        folder = assets.remembered_game_folder(context)
        if folder:
            self.filepath = os.path.join(bpy.path.abspath(folder), service.PROGRAM_NAMES[0])
        context.window_manager.fileselect_add(self)
        return {"RUNNING_MODAL"}

    def execute(self, context):
        program = service.chosen_program(self.filepath)
        if not os.path.isfile(program):
            self.report({"ERROR"}, "choose the game's program itself")
            return {"CANCELLED"}
        assets.remember_program(context, program)
        self.report({"INFO"}, "the game's program is kept: press the button again")
        return {"FINISHED"}


class AskTheGame:
    """An operator that has the game make pictures and waits for them with Blender still answering: the game runs beside
    Blender, the status bar says so, and Esc stops it. In a Blender without windows it waits. What it is about is in
    `ask`: the game's folder and the program's switches, which write the files `self.pictures`; `take` gets their
    bytes, and says where it put them."""
    WAITING = "The game is making the picture (Esc stops it)"
    # Whether one is at work: a second press while the game runs is refused.
    busy = False

    def invoke(self, context, event):
        return self.start(context, waits=False)

    def execute(self, context):
        return self.start(context, waits=True)

    def start(self, context, waits):
        if AskTheGame.busy:
            self.report({"WARNING"}, "the game is making a picture already")
            return {"CANCELLED"}
        self.car = page_car(context).name
        self.game = self.timer = None
        self.outputs = []
        self.folder = tempfile.TemporaryDirectory(prefix="rc2k_")
        self.pictures = [os.path.join(self.folder.name, "picture.png")]
        try:
            game, switches = self.ask(context, bpy.data.collections[self.car])
            program = assets.remembered_program(context) or service.program_in(game)
            if not program:
                self.tidy(context)
                if bpy.app.background:
                    raise ValueError("the game's program is not in %s" % game)
                bpy.ops.rc2k.find_program("INVOKE_DEFAULT")
                return {"CANCELLED"}
            # Into files, not pipes: a pipe nobody reads would stop the game.
            for name in ("said", "warned"):
                self.outputs.append(open(os.path.join(self.folder.name, name), "w+b"))
            said, warned = self.outputs
            self.game = subprocess.Popen([program, *switches], cwd=game, stdin=subprocess.DEVNULL, stdout=said,
                                         stderr=warned)
        except (ValueError, OSError, RuntimeError) as why:
            return self.fail(context, why)
        self.until = time.monotonic() + service.LONGEST
        if waits:
            try:
                self.game.wait(service.LONGEST)
            except subprocess.TimeoutExpired:
                return self.fail(context, "the game did not end")
            return self.done(context)
        AskTheGame.busy = True
        self.timer = context.window_manager.event_timer_add(0.2, window=context.window)
        context.workspace.status_text_set(self.WAITING)
        context.window_manager.modal_handler_add(self)
        return {"RUNNING_MODAL"}

    def modal(self, context, event):
        if event.type == "ESC" and event.value == "PRESS":
            self.tidy(context)
            self.report({"INFO"}, "stopped: no picture was made")
            return {"CANCELLED"}
        if event.type != "TIMER":
            return {"PASS_THROUGH"}
        if self.game.poll() is not None:
            return self.done(context)
        if time.monotonic() > self.until:
            return self.fail(context, "the game did not end")
        return {"PASS_THROUGH"}

    def cancel(self, context):
        self.tidy(context)

    def done(self, context):
        try:
            if self.game.returncode != 0 or not all(map(os.path.isfile, self.pictures)):
                texts = []
                for file in self.outputs:
                    file.seek(0)
                    texts.append(file.read().decode("utf-8", "replace"))
                raise ValueError(service.why_not(self.game.returncode, *texts))
            made = []
            for path in self.pictures:
                with open(path, "rb") as f:
                    made.append(f.read())
            if self.car not in bpy.data.collections:
                raise ValueError("the car %s is not there any more" % self.car)
            place = self.take(context, bpy.data.collections[self.car], *made)
        except (ValueError, OSError, RuntimeError) as why:
            return self.fail(context, why)
        self.tidy(context)
        self.report({"INFO"}, "made: " + place)
        return {"FINISHED"}

    def fail(self, context, why):
        self.tidy(context)
        # What an operator called from here reported begins so.
        self.report({"ERROR"}, str(why).strip().removeprefix("Error: "))
        return {"CANCELLED"}

    def tidy(self, context):
        """Stops the game if it still runs, and takes away what waiting for it needed."""
        if self.game is not None and self.game.poll() is None:
            self.game.kill()
            self.game.wait()
        for file in self.outputs:  # closed first: Windows keeps a folder with an open file in it
            file.close()
        if self.timer is not None:
            context.window_manager.event_timer_remove(self.timer)
            context.workspace.status_text_set(None)
            self.timer = None
            AskTheGame.busy = False
        self.folder.cleanup()


def export_again(context, collection, path):
    """Exports the whole car of `collection` to the file it was exported to before; what is selected stays so."""
    def layer_of(layer):
        return layer if layer.collection == collection else next(filter(None, map(layer_of, layer.children)), None)
    to_object_mode(context)
    view = context.view_layer
    chosen, active, was = [o for o in view.objects if o.select_get()], view.objects.active, view.active_layer_collection
    layer = layer_of(view.layer_collection)
    if layer is None:
        raise ValueError("the car %s is not in this scene" % collection.name)
    try:
        for obj in chosen:
            obj.select_set(False)
        view.active_layer_collection = layer
        bpy.ops.export_scene.rc2k_car(filepath=path)
    finally:
        view.active_layer_collection = was
        for obj in chosen:
            obj.select_set(True)
        view.objects.active = active


class MakeServicePicture(AskTheGame, bpy.types.Operator):
    """Make the car's picture of the service area as the game's own cars have theirs: under the tent, with a van beside
    it. The car is exported into its mod again, the game draws it, and the picture becomes the car's"""
    bl_idname = "rc2k.make_service_picture"
    bl_label = "Make the service area picture"
    bl_options = {"UNDO", "INTERNAL"}

    def ask(self, context, collection):
        beside_the_file()
        self.target = service.Target(bpy.path.abspath(collection.rc2k_car_file))
        van = service.van_of(collection.rc2k_service_van, bpy.path.abspath(collection.rc2k_service_van_picture))
        export_again(context, collection, self.target.file)
        return self.target.game, self.target.arguments(van, *self.pictures)

    def take(self, context, collection, data):
        places = service.keep(collection, beside_the_file(), self.target.stem, [(service.PICTURE, data)], media.free_place)
        media.put(collection, service.PICTURE.key, 0, [("page", places[0])])
        export_again(context, collection, self.target.file)
        return places[0]


class MakeIcons(AskTheGame, bpy.types.Operator):
    """Make the car's icon in the race's corner and its small picture in the results as the game's own cars have theirs.
    The car is exported into its mod again, the game draws it, and the pictures become the car's"""
    bl_idname = "rc2k.make_icons"
    bl_label = "Make the race icon and the results picture"
    bl_options = {"UNDO", "INTERNAL"}

    def ask(self, context, collection):
        beside_the_file()
        self.target = service.Target(bpy.path.abspath(collection.rc2k_car_file))
        self.pictures = self.target.icon_files(self.folder.name)
        export_again(context, collection, self.target.file)
        return self.target.game, self.target.icon_arguments(self.folder.name)

    def take(self, context, collection, icon, mask, results):
        beside, stem = beside_the_file(), self.target.stem
        icon_places = service.keep(collection, beside, stem, [(service.ICON, icon), (service.ICON_MASK, mask)], media.free_place)
        results_places = service.keep(collection, beside, stem, [(service.RESULTS, results)], media.free_place)
        media.put(collection, service.ICON.key, 0, list(zip(("icon", "mask"), icon_places)))
        media.put(collection, service.RESULTS.key, 0, [("small", results_places[0])])
        export_again(context, collection, self.target.file)
        return ", ".join(icon_places + results_places)


class MakeVanPicture(AskTheGame, bpy.types.Operator):
    """Make the plain van's picture, from your game's files, to paint your team on in any painting program. It is put beside
    the Blender file and chosen here"""
    bl_idname = "rc2k.make_van_picture"
    bl_label = "Make one to paint on"
    bl_options = {"UNDO", "INTERNAL"}

    def ask(self, context, collection):
        beside_the_file()
        return service.Target(bpy.path.abspath(collection.rc2k_car_file)).game, ["--van-template", *self.pictures]

    def take(self, context, collection, data):
        beside, n = beside_the_file(), 1
        while os.path.exists(os.path.join(beside, "van%s.png" % ("" if n == 1 else "_%d" % n))):
            n += 1
        name = "van%s.png" % ("" if n == 1 else "_%d" % n)
        path = os.path.join(beside, name)
        with open(path, "wb") as f:
            f.write(data)
        collection.rc2k_service_van_picture = path
        return name


def draw_made(layout, collection):
    """What the game makes of the car: the car's file, a button for its two small pictures, and for the one of the service
    area the van and a button."""
    box = layout.box().column()
    box.use_property_split, box.use_property_decorate = True, False
    box.label(text="Made by the game", icon="RENDER_STILL")
    box.prop(collection, "rc2k_car_file")

    def button(operator):
        row = box.row()
        row.enabled = not AskTheGame.busy
        row.operator(operator.bl_idname, text="The game is making it..." if AskTheGame.busy else operator.bl_label)
    button(MakeIcons)
    box.separator()
    box.prop(collection, "rc2k_service_van")
    if collection.rc2k_service_van == service.OWN:
        box.prop(collection, "rc2k_service_van_picture")
        box.operator(MakeVanPicture.bl_idname, icon="BRUSH_DATA")
    button(MakeServicePicture)


def paint_images(collection):
    """The images the car's faces wear, which the exporter counts: each with its meshes' names."""
    found = {}
    for obj in collection.all_objects:
        if obj.type == "MESH" and not obj.name.lower().startswith(car.WINDSCREEN_NAME) and car.role_of(obj.name) != "hull":
            for name in car.worn_images(obj):
                found.setdefault(name, []).append(obj.name)
    return found


class PickPaint(bpy.types.Operator):
    """Choose another image: every material of the car that shows this one shows that instead"""
    bl_idname = "rc2k.pick_paint"
    bl_label = "Paint with this image"
    bl_options = {"UNDO", "INTERNAL"}

    image: bpy.props.StringProperty(options={"HIDDEN"})
    car: bpy.props.StringProperty(options={"HIDDEN"})
    filepath: bpy.props.StringProperty(subtype="FILE_PATH", options={"SKIP_SAVE"})
    filter_glob: bpy.props.StringProperty(default=ANY_PICTURE.replace("*.pcx;", ""), options={"HIDDEN"})

    def invoke(self, context, event):
        self.car = page_car(context).name
        context.window_manager.fileselect_add(self)
        return {"RUNNING_MODAL"}

    def execute(self, context):
        collection, old = bpy.data.collections[self.car] if self.car else page_car(context), bpy.data.images[self.image]
        try:
            if not os.path.isfile(self.filepath):
                raise ValueError("choose a file")
            new = bpy.data.images.load(self.filepath, check_existing=True)
        except (ValueError, RuntimeError) as why:
            self.report({"ERROR"}, str(why))
            return {"CANCELLED"}
        if new == old:
            new.reload()
            return {"FINISHED"}
        # The mud painted for the picture stays that of its place.
        if mud.MUD in old and mud.MUD not in new:
            new[mud.MUD] = old[mud.MUD]
        # And so does the picture for the other tyres.
        other = car.gravel_image(old)
        if other not in (None, new) and car.gravel_image(new) is None:
            new[car.ON_GRAVEL] = other
        materials = {slot.material for obj in collection.all_objects for slot in obj.material_slots if slot.material}
        for material in materials:
            if assets.GAME_PICTURE not in material and assets.material_image(material) == old:
                for node in material.node_tree.nodes:
                    if node.type == "TEX_IMAGE" and node.image == old:
                        node.image = new
        return {"FINISHED"}


class PickGravelPaint(bpy.types.Operator):
    """Choose the image the car wears in this one's place on gravel and snow tyres: the same picture with other wheels on
    it, laid out alike"""
    bl_idname = "rc2k.pick_gravel_paint"
    bl_label = "Use this on gravel and snow tyres"
    bl_options = {"UNDO", "INTERNAL"}

    image: bpy.props.StringProperty(options={"HIDDEN"})
    filepath: bpy.props.StringProperty(subtype="FILE_PATH", options={"SKIP_SAVE"})
    filter_glob: bpy.props.StringProperty(default=ANY_PICTURE.replace("*.pcx;", ""), options={"HIDDEN"})

    def invoke(self, context, event):
        context.window_manager.fileselect_add(self)
        return {"RUNNING_MODAL"}

    def execute(self, context):
        image = bpy.data.images[self.image]
        try:
            if not os.path.isfile(self.filepath):
                raise ValueError("choose a file")
            other = bpy.data.images.load(self.filepath, check_existing=True)
            if other == image:
                raise ValueError("%s is the image the car wears on the other tyres: choose another" % image.name)
        except (ValueError, RuntimeError) as why:
            self.report({"ERROR"}, str(why))
            return {"CANCELLED"}
        if car.gravel_image(image) == other:
            other.reload()
        image[car.ON_GRAVEL] = other
        return {"FINISHED"}


class DropGravelPaint(bpy.types.Operator):
    """Wear the same picture on all tyres"""
    bl_idname = "rc2k.drop_gravel_paint"
    bl_label = "The same on all tyres"
    bl_options = {"UNDO", "INTERNAL"}

    image: bpy.props.StringProperty()

    def execute(self, context):
        bpy.data.images[self.image].pop(car.ON_GRAVEL, None)
        return {"FINISHED"}


class PaintToFile(bpy.types.Operator):
    """Save the image, which is kept in the Blender file, as a file of the folder `textures` beside it, to change it in
    a paint program"""
    bl_idname = "rc2k.paint_to_file"
    bl_label = "Save as a file"
    bl_options = {"INTERNAL"}

    image: bpy.props.StringProperty()

    def execute(self, context):
        image = bpy.data.images[self.image]
        try:
            folder, name = os.path.join(beside_the_file(), "textures"), assets.stem(image.name)
            pixels = assets.image_pixels(image)
            height, width = pixels.shape[:2]
            alpha = bool((pixels[:, :, 3] < 255).any())
            data = assets.png_bytes(width, height, (pixels if alpha else pixels[:, :, :3]).tobytes(), alpha)
            place = media.keep(beside_the_file(), "textures", name, ".png", data)
        except (ValueError, OSError) as why:
            self.report({"ERROR"}, str(why))
            return {"CANCELLED"}
        if image.packed_file:
            image.unpack(method="REMOVE")
        image.source, image.filepath = "FILE", "//" + place
        image.reload()
        self.report({"INFO"}, "%s: change it there, save it, then press the arrows" % os.path.join(folder, os.path.basename(place)))
        return {"FINISHED"}


class PaintAgain(bpy.types.Operator):
    """Read the image's file again, after it was changed in a paint program"""
    bl_idname = "rc2k.paint_again"
    bl_label = "Read again"
    bl_options = {"INTERNAL"}

    image: bpy.props.StringProperty()

    def execute(self, context):
        image = bpy.data.images[self.image]
        if not os.path.isfile(bpy.path.abspath(image.filepath)):
            self.report({"ERROR"}, "%s is not there" % bpy.path.abspath(image.filepath))
            return {"CANCELLED"}
        image.reload()
        return {"FINISHED"}


def draw_paint(layout, collection):
    """The images of the model: how many of those a car may have, and what changes each."""
    found = paint_images(collection)
    box = layout.box().column()
    head = box.row()
    head.alert = len(found) > car.MOST_PICTURES
    head.label(text="On the car: %d of %d images" % (len(found), car.MOST_PICTURES), icon="ERROR" if head.alert else "TEXTURE")
    if head.alert:
        box.label(text="Join some, or give a part another's")

    def file_button(row, image):
        if image.packed_file or image.source != "FILE":
            row.operator(PaintToFile.bl_idname, text="", icon="EXPORT").image = image.name
        else:
            row.operator(PaintAgain.bl_idname, text="", icon="FILE_REFRESH").image = image.name

    for name, parts in found.items():
        image, row = bpy.data.images[name], box.row(align=True)
        row.label(text="%s (%s%s)" % (name, ", ".join(parts[:2]), "" if len(parts) < 3 else " and %d more" % (len(parts) - 2)))
        file_button(row, image)
        row.operator(PickPaint.bl_idname, text="", icon="FILE_FOLDER").image = name
        # The wheels are what other tyres change; an image that has another for them already shows it wherever it is worn.
        other = car.gravel_image(image)
        if other is None and not any(part.lower().startswith("wheel_") for part in parts):
            continue
        row = box.row(align=True).split(factor=0.42, align=True)
        row.label(text="On gravel", icon="BLANK1")
        right = row.row(align=True)
        right.operator(PickGravelPaint.bl_idname, text=other.name if other else "The same", icon="FILE_FOLDER").image = name
        if other is not None:
            file_button(right, other)
            right.operator(DropGravelPaint.bl_idname, text="", icon="X").image = name


def draw_media(layout, collection):
    """The form: a row for each file, with a button that picks one and one that takes it away."""
    draw_paint(layout, collection)

    def file_row(box, label, value, key, kind, place=0):
        row = box.row(align=True).split(factor=0.42, align=True)
        row.label(text=label)
        right = row.row(align=True)
        pick = right.operator(PickFile.bl_idname, text=value.rpartition("/")[2] or "The base car's", icon="FILE_FOLDER")
        pick.key, pick.kind, pick.place = key, kind, place
        if key == media.SLIDE_LIST and place:
            right.operator(SlideUp.bl_idname, text="", icon="TRIA_UP").place = place
        if value:
            drop = right.operator(DropFile.bl_idname, text="", icon="X")
            drop.key, drop.place = key, place

    box = layout.box().column(align=True)
    box.label(text="Car choice", icon="IMAGE_DATA")
    pages_there = media.files_of(collection, media.PAGE_LIST)
    for n, name in enumerate(media.PAGE_NAMES):
        file_row(box, name, pages_there[n], media.PAGE_LIST, "page", n)
    if any(pages_there) and not all(pages_there):
        row = box.row()
        row.alert = True
        row.label(text="Give all four, or none", icon="ERROR")
    box = layout.box().column(align=True)
    slides = media.files_of(collection, media.SLIDE_LIST)
    box.label(text="Slideshow: %s" % (len(slides) or "the base car's"), icon="RENDER_ANIMATION")
    for n, file in enumerate(slides):
        file_row(box, str(n + 1), file, media.SLIDE_LIST, "slide", n)
    if len(slides) < media.MOST_SLIDES:
        more = box.operator(PickFile.bl_idname, text="Add pictures", icon="ADD")
        more.key, more.kind, more.place = media.SLIDE_LIST, "slide", len(slides)
    for title, icon, fields in (("Other pictures", "IMAGE_DATA", media.PICTURES), ("Sounds", "SOUND", media.SOUNDS)):
        box = layout.box().column(align=True)
        box.label(text=title, icon=icon)
        for key, name, kind, _ in fields:
            file_row(box, name, str(collection.get(key) or ""), key, kind)
    draw_made(layout, collection)
    if not bpy.data.filepath:
        layout.label(text="Save the Blender file to pick files", icon="INFO")


class MediaPanel(bpy.types.Panel):
    bl_idname = "VIEW3D_PT_rc2k_media"
    bl_label = "Pictures and sounds"
    bl_space_type, bl_region_type, bl_category = "VIEW_3D", "UI", "Rally"
    bl_options = {"DEFAULT_CLOSED"}

    def draw(self, context):
        if is_car(car_of(context)):
            draw_media(self.layout, car_of(context))
        else:
            self.layout.label(text="Import a car, or click one", icon="INFO")


class CollectionMediaPanel(bpy.types.Panel):
    bl_idname = "COLLECTION_PT_rc2k_media"
    bl_label = "Rally Championship: pictures and sounds"
    bl_space_type, bl_region_type, bl_context = "PROPERTIES", "WINDOW", "collection"

    @classmethod
    def poll(cls, context):
        return context.collection is not None and is_car(context.collection)

    def draw(self, context):
        draw_media(self.layout, context.collection)


# ---- how it drives ----

class DriveAsBase(bpy.types.Operator):
    """Take the base car's figure again"""
    bl_idname = "rc2k.drive_as_base"
    bl_label = "As the base car"
    bl_options = {"UNDO", "INTERNAL"}

    name: bpy.props.StringProperty()
    place: bpy.props.IntProperty(default=-1)

    def execute(self, context):
        drive.put_base(page_car(context), self.name, None if self.place < 0 else self.place)
        return {"FINISHED"}


def draw_drive(layout, collection):
    """The form: a field for each figure, with a button beside one that is not the base car's."""
    base = drive.base_of(collection)
    layout.label(text="The base car: %02d %s" % (base, drive.cars()[base]["name"]))
    layout.label(text="A figure with an arrow is this car's own", icon="LOOP_BACK")
    for title, fields in drive.FORM:
        if title == "Hit box" and base < drive.OWN_BOX_FROM:
            continue
        box = layout.box().column()
        box.use_property_split, box.use_property_decorate = True, False
        box.label(text=title)
        shown = [(name, place) for name, place, *_ in fields]
        for name, place in ([(drive.DRIVE, None)] if title == "Gears" else []) + shown:
            row = box.row(align=True)
            row.prop(collection, drive.property_of(name, place))
            if drive.is_own(collection, name, place):
                back = row.operator(DriveAsBase.bl_idname, text="", icon="LOOP_BACK")
                back.name, back.place = name, -1 if place is None else place
            if name == drive.HEIGHT:
                for n, line in enumerate(drive.height_note(collection)):
                    box.label(text=line, icon="BLANK1" if n else "INFO")


class DrivePanel(bpy.types.Panel):
    bl_idname = "VIEW3D_PT_rc2k_drive"
    bl_label = "How it drives"
    bl_space_type, bl_region_type, bl_category = "VIEW_3D", "UI", "Rally"
    bl_options = {"DEFAULT_CLOSED"}

    def draw(self, context):
        if is_car(car_of(context)):
            draw_drive(self.layout, car_of(context))
        else:
            self.layout.label(text="Import a car, or click one", icon="INFO")


class CollectionDrivePanel(bpy.types.Panel):
    bl_idname = "COLLECTION_PT_rc2k_drive"
    bl_label = "Rally Championship: how it drives"
    bl_space_type, bl_region_type, bl_context = "PROPERTIES", "WINDOW", "collection"

    @classmethod
    def poll(cls, context):
        return context.collection is not None and is_car(context.collection)

    def draw(self, context):
        draw_drive(self.layout, context.collection)


CLASSES = (CountCar, CarPanel, CollectionCarPanel, LookThrough, LookBack, ViewsPanel, ShowSurface, SurfacePanel, MakeMud, ClearMud, PaintMud, PaintingDone, MudPanel,
           PagesInLanguages, PagesPanel, CollectionPagesPanel,
           FindProgram, MakeServicePicture, MakeIcons, MakeVanPicture, PickFile, DropFile, SlideUp, PickPaint, PickGravelPaint, DropGravelPaint,
           PaintToFile, PaintAgain, MediaPanel, CollectionMediaPanel,
           DriveAsBase, DrivePanel, CollectionDrivePanel)


def register():
    for cls in CLASSES:
        bpy.utils.register_class(cls)


def unregister():
    for cls in reversed(CLASSES):
        bpy.utils.unregister_class(cls)
