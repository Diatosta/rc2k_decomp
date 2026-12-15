# sample_track

A stage mod. It adds one short, flat stage, "Flat Sample", with a texture of its own. It also has a switch
on the mods page that swaps that texture for a blue one.

## What the player sees

- The mod is in the mods list, off. Switch it on at options, mods.
- The stage is not in the game's stage list by itself. A rally of a mod can drive it. [sample_rally](../sample_rally/README.md)
  does.
- Enter on the mod opens its settings. The row "Blue texture" turns the second picture on.

## Structure

```
sample_track/
  mod.toml                          the manifest: id, name, version, the switch
  stages/flat/
    stage.toml                      the stage's name and which game stage it is driven as
    cdat00c                         the course, in the game's own format (made by the stage editor)
    tx0902.pcx                      the stage's own texture, 64 x 64
  variants/blue/stages/flat/
    tx0902.pcx                      the blue picture, used instead while the switch is on
```

## How it works

**The stage.** A stage is a folder `stages/<id>/`. It has two files that are needed, `stage.toml` and
`cdat00c`. Here `stage.toml` is the whole of its manifest:

```toml
name = "Flat Sample"
base = 21
```

`base = 21` means the stage is driven as the game's stage 21. Its texts, route map, weather and class times
are stage 21's. Only the course (`cdat00c`) and the pictures are the mod's own.

**The texture.** `tx0902.pcx` is a picture of the stage. Pictures of a stage are numbered from 902, even
numbers only, the numbers the game has no picture for. A face of the course picks it by that number.

**The switch.** `mod.toml` declares a setting and a folder that goes with one of its values:

```toml
[[settings]]
id = "blue"
label = "Blue texture"
kind = "switch"
default = false

[[files_if]]
setting = "blue"
value = true
folder = "variants/blue"
```

While `blue` is on, the files under `variants/blue/` stand in the place of the mod's own files of the same path.
So `variants/blue/stages/flat/tx0902.pcx` replaces `stages/flat/tx0902.pcx`. A stage's pictures are part of the
stage, so the switch changes how the game plays. A race and its replay keep the value they were made with.

## What it teaches

- A stage of a mod is a folder with a course and a small manifest. It borrows its look and its texts from a
  stage of the game (`base`).
- The stage editor writes the course. You do not write `cdat00c` by hand.
- A stage's own pictures are numbered files in the stage's folder.
- A setting can switch files: `[[settings]]` makes the row, `[[files_if]]` says which folder it turns on.

## Make your own

1. Make a folder `mods/my_track/` in the game's folder, or in a checkout of the repository.
2. Start the game and open the stage editor. Choose "new stage". Name the mod (`my_track`), the stage, and the
   game stage it is shown as. The editor writes `mod.toml` and `stages/<name>/` for you, with the mod off.
3. Open the textures. Add a 64 x 64 PNG or PCX with "Add it as a texture". The editor writes it as
   `tx09NN.pcx` in the stage's folder. Put it on some faces and save.
4. For a switch, copy the `[[settings]]` and `[[files_if]]` tables above into `mod.toml`. Put the second
   picture in `variants/<value>/stages/<name>/tx09NN.pcx`, the same path as the first.
5. Switch the mod on at options, mods. Choose "look in the mods folder again" after each change on disk.
6. To race it, add it to a rally ([sample_rally](../sample_rally/README.md)).
7. To give it away, zip the folder's contents (`mod.toml` at the zip's root) and name the zip by the id:
   `cd mods/my_track && zip -r ../../my_track.zip . -x '.*'`.

## Wiki

- [Making a mod](../../wiki/Making-a-mod.md), part 1
- [Stages of a mod](../../wiki/Mod-stages.md)
- [Settings and variants](../../wiki/Mod-settings.md)
- [Mod manifest](../../wiki/Mod-manifest.md)
- [Stage editor, new stages](../../wiki/Stage-editor-stages.md)
- [Packaging and sharing](../../wiki/Packaging-a-mod.md), [Testing a mod](../../wiki/Testing-a-mod.md)
