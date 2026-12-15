# rc2k_test_pack

A test fixture and a worked example: an asset pack of three models and three pictures, made from nothing by a
script. Nothing in it is from the original game.

## What it is for

It is the hand-test mod for asset packs: models and pictures a stage maker adds to a stage in the stage editor
(New object list, texture browser), and the rules for what a car does when it hits a model. No automated test
reads this folder.

## Structure

```
rc2k_test_pack/
  mod.toml                  the manifest
  assets.toml               the models and pictures, and what each one does
  models/crate.ro3          a crate
  models/cone.ro3           a traffic cone
  models/sign.ro3           a sign board on a post
  pictures/checker.pcx      a checker, 256 x 256
  pictures/stripes.pcx      stripes (laid over gravel: it drives as gravel)
  pictures/arrow.pcx        an arrow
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

## What it teaches

- An asset pack is two folders and one list. The list is checked: a file it does not name refuses the mod.
- A model says what a car does when it touches it: stop, shake or fall.
- A picture can carry a surface, so a face painted with it drives as that surface.

## Make your own

1. Install Blender and the asset exporter add-on ([Asset packs](../../wiki/Adding-models-and-pictures.md)).
2. Model the objects, export each into `mods/my_pack/models/`, and the pictures into `mods/my_pack/pictures/`.
3. List them in `mods/my_pack/assets.toml`, with `hit`, `reach` and `sound` where a car should meet them.
4. To see the whole route in one script: `blender -b --python tools/test_assets/make_pack.py -- <folder>/rc2k_test_pack`.
5. Switch the mod on and open the stage editor: the models are in New object, the pictures in the texture browser.

## Wiki

- [Asset packs](../../wiki/Adding-models-and-pictures.md)
- [Object files, what a kind's record does](../../wiki/Object-files.md)
- [Mod manifest](../../wiki/Mod-manifest.md)
