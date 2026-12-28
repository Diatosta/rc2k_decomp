"""The surface of a car's faces in Blender: a material's shine and shade (`rc2k_shine`, `rc2k_shade`), shown about as
the game draws them. The Material Preview and Rendered views show it, the solid view does not. Only what Blender shows
changes: the exporter writes the two properties, and reads nothing of the nodes set here."""

import math

import bpy

if __package__:
    from . import rc2k_assets as assets
    from . import rc2k_car as car
    from . import rc2k_looks as looks
else:
    import rc2k_assets as assets
    import rc2k_car as car
    import rc2k_looks as looks

# The shine whose faces show only the sky, in a race on a clear day.
MIRROR = 16
# The most of the light a face gives back here (a whole mirror would hide the picture altogether).
MOST_REFLECTED = 0.9
GLOSSY, DULL = 0.08, 1.0
# A shade takes a colour's bytes times shade / 256; Blender's nodes work on light, which a byte is about this power of.
SHADE_WHOLE, BYTE_POWER = 256, 2.2


def refraction(shine):
    """The IOR at which a face gives back as much of what is in front of it as the game's faces of `shine` do."""
    root = math.sqrt(min(shine / MIRROR, MOST_REFLECTED))
    return (1 + root) / (1 - root)


def show(material, shine, shade):
    """Makes the material look its shine and shade."""
    tree = material.node_tree
    shader = next((n for n in tree.nodes if n.type == "BSDF_PRINCIPLED"), None) if tree else None
    if shader is None:
        return
    shader.inputs["IOR"].default_value = refraction(shine)
    shader.inputs["Roughness"].default_value = GLOSSY if shine else DULL
    darker = tree.nodes.get(assets.SHADE_NODE)
    if darker is None and shade:
        picture = assets.picture_node(material)
        if picture is None:
            return
        darker = tree.nodes.new("ShaderNodeHueSaturation")
        darker.name = darker.label = assets.SHADE_NODE
        darker.location = (picture.location.x + 40, picture.location.y + 220)
        for link in list(picture.outputs["Color"].links):
            to = link.to_socket
            tree.links.remove(link)
            tree.links.new(darker.outputs["Color"], to)
        tree.links.new(picture.outputs["Color"], darker.inputs["Color"])
    if darker:
        darker.inputs["Value"].default_value = (shade / SHADE_WHOLE) ** BYTE_POWER if shade else 1.0


def usual(obj):
    """The shine and the shade of the faces of `obj` whose material does not say."""
    found = looks.looks_of(obj.name)
    role = None if found else car.role_of(obj.name)
    return car.USUAL_SHINE.get(role, 0), car.USUAL_SHADE.get(role, 0)


def levels(obj, material):
    """The shine and the shade a mesh's faces of `material` have."""
    return tuple(int(material.get(key, level)) for key, level in zip((assets.SHINE, assets.SHADE), usual(obj)))


def show_on(objects):
    """Makes the materials of the meshes look their shines and shades (one worn by several parts, as on the first)."""
    seen = set()
    for obj in objects:
        for slot in obj.material_slots if obj.type == "MESH" else ():
            if slot.material and slot.material.name not in seen:
                seen.add(slot.material.name)
                show(slot.material, *levels(obj, slot.material))


def _level(key, place):
    """The get and the set of an object's property that is the shine or the shade of its active material."""
    def get(obj):
        return levels(obj, obj.active_material)[place] if obj.active_material else 0

    def put(obj, value):
        if obj.active_material:
            obj.active_material[key] = value
            show(obj.active_material, *levels(obj, obj.active_material))
    return get, put


# The panel's sliders: properties of the object, so that a material that says nothing shows what its part has.
SHINE_SLIDER, SHADE_SLIDER = "rc2k_active_shine", "rc2k_active_shade"


def register():
    get, put = _level(assets.SHINE, 0)
    setattr(bpy.types.Object, SHINE_SLIDER, bpy.props.IntProperty(
        name="Shine", min=0, max=255, soft_max=MIRROR, get=get, set=put,
        description="How much of the sky the faces of this material reflect: 0 dull, 3 the paint of the game's cars, 5 "
                    "their glass, 16 a mirror (the material's custom property rc2k_shine)"))
    get, put = _level(assets.SHADE, 1)
    setattr(bpy.types.Object, SHADE_SLIDER, bpy.props.IntProperty(
        name="Shade", min=0, max=255, get=get, set=put,
        description="How bright the faces of this material are where the sun does not reach: 0 not shaded, 1 black, 112 "
                    "the cockpits of the game's cars, 255 hardly darker (the material's custom property rc2k_shade)"))


def unregister():
    delattr(bpy.types.Object, SHADE_SLIDER)
    delattr(bpy.types.Object, SHINE_SLIDER)
