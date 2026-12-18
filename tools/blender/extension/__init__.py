"""Blender extension "Rally Championship mods": the car add-on and the asset pack add-on in one package. The car
add-on uses the asset pack's file writers and readers, so both are registered together. The extension's preferences
keep the game folder the imports of the game's cars, models and stages start from."""

import bpy

from . import rc2k_assets, rc2k_car


class RallyChampionshipPreferences(bpy.types.AddonPreferences):
    bl_idname = __package__

    game_folder: bpy.props.StringProperty(
        name="Game folder", subtype="DIR_PATH",
        description="The game's folder (the one holding `files`): the imports of the game's cars, models and stages "
                    "start from it, and a folder chosen in one of their dialogs is kept here")

    def draw(self, context):
        self.layout.prop(self, "game_folder")


def register():
    bpy.utils.register_class(RallyChampionshipPreferences)
    rc2k_assets.register()
    rc2k_car.register()


def unregister():
    rc2k_car.unregister()
    rc2k_assets.unregister()
    bpy.utils.unregister_class(RallyChampionshipPreferences)
