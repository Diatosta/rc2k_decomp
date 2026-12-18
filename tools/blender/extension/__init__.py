"""Blender extension "Rally Championship mods": the car add-on and the asset pack add-on in one package. The car
add-on uses the asset pack's file writers and readers, so both are registered together."""

from . import rc2k_assets, rc2k_car


def register():
    rc2k_assets.register()
    rc2k_car.register()


def unregister():
    rc2k_car.unregister()
    rc2k_assets.unregister()
