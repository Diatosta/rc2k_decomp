"""The car add-on's panel in the 3D view's sidebar (N, the tab "Rally"): the car seen through the game's four camera
views, with only what the game draws in each, the shine and shade of its materials (`rc2k_surface`), and its mud
(`rc2k_mud`): made, painted and shown. And the form "Car pages", there and in the Properties editor's Collection tab:
what the car choice's pages say of the car (`rc2k_pages`); and "How it drives", beside it (`rc2k_drive`)."""

import json

import bpy

if __package__:
    from . import rc2k_assets as assets
    from . import rc2k_car as car
    from . import rc2k_drive as drive
    from . import rc2k_looks as looks
    from . import rc2k_mud as mud
    from . import rc2k_pages as pages
    from . import rc2k_surface as surface
else:
    import rc2k_assets as assets
    import rc2k_car as car
    import rc2k_drive as drive
    import rc2k_looks as looks
    import rc2k_mud as mud
    import rc2k_pages as pages
    import rc2k_surface as surface

INSIDE = {"body", "interior", "bonnet", "mirror_a", "mirror_b", "inside_wiper_a", "inside_wiper_b"}
# What the game draws of the player's car in each view. The lamps are seen from the car at night only.
SEEN = {"bumper": set(), "bonnet": {"body", "bonnet", "outside"}, "driver": INSIDE, "interior": INSIDE}
VIEW_LABELS = {"bumper": "Bumper", "bonnet": "Bonnet", "driver": "Driver", "interior": "Interior"}
# The scene's property while a view is looked through: how things were before.
BEFORE = "rc2k_before_view"
# The camera made for a view the car has none for, taken away afterwards.
SPARE_CAMERA = "rc2k spare camera"


def car_of(context):
    """The collection of the car the panel is about: the one the active object or the active collection is in, else
    the scene's only car, else the active collection."""
    cars = [c for c in context.scene.collection.children_recursive if "rc2k_name" in c or "rc2k_base" in c]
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
        # What the player reads when this language has no words, else that the base car's are shown.
        english = pages.shown(collection, name, pages.DEFAULT_LANGUAGE) if translated else ""
        row.prop(collection, pages.property_of(name), text=text, placeholder=english)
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


CLASSES = (LookThrough, LookBack, ViewsPanel, ShowSurface, SurfacePanel, MakeMud, ClearMud, PaintMud, PaintingDone, MudPanel,
           PagesInLanguages, PagesPanel, CollectionPagesPanel,
           DriveAsBase, DrivePanel, CollectionDrivePanel)


def register():
    for cls in CLASSES:
        bpy.utils.register_class(cls)


def unregister():
    for cls in reversed(CLASSES):
        bpy.utils.unregister_class(cls)
