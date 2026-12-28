# Sample Blender files

Two Blender files a modder opens to see how a car and an asset pack are laid out for the add-ons in
`tools/blender/` (`rc2k_car.py` and `rc2k_assets.py`). They are the sources of the sample mods: exported unchanged,
each writes its mod's files exactly as they are in `mods/`.

| File | What it is | Export it with | Into |
| --- | --- | --- | --- |
| `rc2k_test_car.blend` | Box Racer, a made-up boxy car: every part as a mesh named by its role, the wheels on their axles, the hull (drawn as wire), the `dent` shape key, the race number, plate, lamps, blurred rims, rev display and window cracks, the wipers, the rain area of the windscreen, the lights and the exhaust as empties, packed pictures, and the car's custom properties on its collection | File > Export > Rally Championship car, as `cars/rc2k_test_car.toml` | `mods/rc2k_test_car/` |
| `rc2k_test_pack.blend` | A crate, a traffic cone and a sign board on a post, each a mesh with the custom properties of what a car's touch does, and three packed pictures (one says its surface is gravel) | File > Export > Rally Championship asset pack, as `assets.toml` | `mods/rc2k_test_pack/` |

Each file has a Text block, `README`, that says what every part is, its name rule and the custom properties. It is
in the bottom area of the Layout workspace (drag the area larger, or hover it and press Ctrl+Space) and in the
Scripting workspace's text editor.

## Start from a sample

1. Install the add-ons as one Blender extension: get `rc2k_blender-<version>.zip` from the game's release page (or
   make it in `dist/` with `python3 tools/blender/build_extension.py`); in Blender (4.2 or later, tested with 5.3) Edit > Preferences > Get Extensions, the
   arrow menu at the top right > Install from Disk, and choose the zip.
2. Open the sample, save it under your own name, and change the meshes, pictures and properties. Keep the names'
   roles (`body`, `wheel_fl`, ...) and the axes (metres, the ground at z = 0, the car's front towards -Y).
3. Make your mod (`rc2k --new-mod my_car` in the game's folder) and export into its folder. With nothing selected
   the exporters take the active collection's meshes.

The car's icon, sounds, menu pictures and texts are files of their own, in `pictures/`, `media/` and `lang/` (a file for
each language, written by hand) beside the `.blend`. The
exporter copies those your mod lacks into it. Take the three folders along when you save the file somewhere else:
without them the exporter says what is missing, and the car has its base car's.

## How they are made

`tools/test_assets/make_car.py` and `tools/test_assets/make_pack.py` build the scenes, save these files and export
them into the mod folder they are given:

```
blender -b --factory-startup --python tools/test_assets/make_car.py -- mods/rc2k_test_car
blender -b --factory-startup --python tools/test_assets/make_pack.py -- mods/rc2k_test_pack
```

The `.blend` files are about 110 to 200 KB each (compressed, the pictures packed as PNG).

## Importing

The add-ons also read what they write: File > Import > Rally Championship car (a mod's `cars/<id>.toml`), asset pack
(`assets.toml`) and model (`.ro3`). Importing a sample mod and exporting it again gives the same files. They read the
game's own models too (from your install: a car by its number, a model file, a stage's objects); see the wiki pages
"Making a car" and "Adding models and pictures".
