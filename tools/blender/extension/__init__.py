"""Blender extension "Rally Championship mods": the car add-on and the asset pack add-on in one package. The car
add-on uses the asset pack's file writers and readers, so both are registered together, with the car's panel in the 3D
view's sidebar (its camera views, its shine and shade, and its mud). The extension's preferences
keep the game folder the imports of the game's cars, models and stages start from, and the game's program."""

import bpy

from . import rc2k_assets, rc2k_car, rc2k_drive, rc2k_mud, rc2k_pages, rc2k_panel, rc2k_service, rc2k_surface


class RallyChampionshipPreferences(bpy.types.AddonPreferences):
    bl_idname = __package__

    game_folder: bpy.props.StringProperty(
        name="Game folder", subtype="DIR_PATH",
        description="The game's folder (the one holding `files`): the imports of the game's cars, models and stages "
                    "start from it, and a folder chosen in one of their dialogs is kept here")
    game_program: bpy.props.StringProperty(
        name="Game program", subtype="FILE_PATH",
        description="The game's program, which draws a car's icons and its picture of the service area. Empty: the one in the folder of "
                    "the game the car's mod is in")

    def draw(self, context):
        self.layout.prop(self, "game_folder")
        self.layout.prop(self, "game_program")


def register():
    bpy.utils.register_class(RallyChampionshipPreferences)
    rc2k_assets.register()
    rc2k_car.register()
    rc2k_mud.register()
    rc2k_surface.register()
    rc2k_pages.register()
    rc2k_drive.register()
    rc2k_service.register()
    rc2k_panel.register()


def unregister():
    rc2k_panel.unregister()
    rc2k_service.unregister()
    rc2k_drive.unregister()
    rc2k_pages.unregister()
    rc2k_surface.unregister()
    rc2k_mud.unregister()
    rc2k_car.unregister()
    rc2k_assets.unregister()
    bpy.utils.unregister_class(RallyChampionshipPreferences)
