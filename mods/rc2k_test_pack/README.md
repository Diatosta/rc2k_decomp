# rc2k_test_pack

A test fixture and a worked example: an asset pack of three models and three pictures. Nothing in it is from the
original game. Its source is a Blender file,
[`tools/blender/samples/rc2k_test_pack.blend`](../../tools/blender/samples/rc2k_test_pack.blend): open it to see how
models are laid out for the exporter (one mesh a model, its custom properties, the pictures' materials, and a Text
block, `README`, that says what each property does).

## What it is for

It is the hand-test mod for asset packs: models and pictures a stage maker adds to a stage through the stage's
edit list, and the rules for what a car does when it hits a model. No automated test
reads this folder.

## Structure

```
rc2k_test_pack/
  mod.toml                  the manifest
  assets.toml               the models and pictures, and what each one does
  models/crate.ro3          a crate
  models/cone.ro3           a traffic cone
  models/sign.ro3           a sign board on a post at its left end, its arrow pointing right
  pictures/checker.pcx      a checker, 256 x 256
  pictures/stripes.pcx      stripes (laid over gravel: it drives as gravel)
  pictures/arrow.pcx        an arrow pointing right
```

## How it works

`assets.toml` has a `[[model]]` for each model and a `[[picture]]` for each picture. A model says which pictures it
wears and what a car does when it hits it:

```toml
[[model]]
name = "cone"
title = "Test traffic cone"
pictures = ["stripes"]
hit = "falls"
reach = "centre"
sound = 2
```

`hit` is what happens when a car touches the model: `solid` is a wall that stops the car (the sign), `shakes`
turns the model about (the crate), `falls` knocks it away (the cone). `reach` says whether only the place it
stands on (`centre`) or every point of its model (`outline`) is tried against the car. `sound` is the sound of
a touch, 0 to 11. A model with no `hit` is passed through. A picture can name the surface it drives as:

```toml
[[picture]]
name = "stripes"
surface = "gravel"
```

## Make your own

1. In the game's folder run `rc2k --new-mod my_pack --mod-name "My pack"`. It makes `mods/my_pack/` with its `mod.toml`
   and a `README.md` that lists what a mod can hold.
2. Install Blender and the add-on ([Asset packs](../../wiki/modding/Adding-models-and-pictures.md)). Open
   `tools/blender/samples/rc2k_test_pack.blend`, save it under your own name, and change or add meshes, giving each
   the custom properties `rc2k_hit`, `rc2k_reach` and `rc2k_sound` where a car should meet it.
3. Export with File > Export > Rally Championship asset pack into `mods/my_pack/` as `assets.toml`: it writes the
   models, the pictures and the list. Exported unchanged into this folder, the sample writes this mod's files as they are.
4. `tools/test_assets/make_pack.py` is how the sample was made, by script
   (`blender -b --factory-startup --python tools/test_assets/make_pack.py -- mods/rc2k_test_pack`).
5. Switch the mod on. A stage shows a model once its edit list names it by id
   ([Asset packs](../../wiki/modding/Adding-models-and-pictures.md)).

## Wiki

- [Asset packs](../../wiki/modding/Adding-models-and-pictures.md)
- [Object files, what a kind's record does](../../wiki/contributing/Object-files.md)
- [Mod manifest](../../wiki/modding/Mod-manifest.md)
