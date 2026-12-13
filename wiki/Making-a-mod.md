# Making a mod

*Category: [Modding](Modding)*

Three small mods show the three kinds of content a mod can add, and how they fit together: the folders
`sample_track`, `sample_car` and `sample_rally`. They are in the repository's `mods/` folder, and a build of the game
brings them in its own `mods` folder (`./build.sh <target>`: `dist/<target>/mods/`). The repository's
`mods/README.md` lists them and the other samples.

This page says how each is made: the track with the stage editor, the other two by writing the files shown
below. A first mod, with one changed picture, is on [Your first mod](Your-first-mod); every key of every file
is on the reference pages listed on [Modding](Modding#every-page).

A mod is used by having its folder in the game's `mods` folder, starting the game and switching it on at
options, **mods**. The samples hold nothing of the original game: the track's course is made from nothing by
the editor and only names textures of the base stage by number.

```
mods/
  sample_track/                 a stage, made with the stage editor
    mod.toml
    stages/flat/stage.toml
    stages/flat/cdat00c         its course
    stages/flat/tx0902.pcx      its own texture
  sample_car/                   a new car and a stronger engine for one of the game's
    mod.toml
    cars/sunrise.toml
    cars/07.toml
  sample_rally/                 a rally of the track's stage and five of the game's
    mod.toml
    rallies/mixed.toml
```

## 1. A track mod

A mod's stage is a folder `stages/<name>/` with the stage's course, a `stage.toml` that names it and says which of
the game's stages it is driven as, and any pictures of its own ([Stages of a mod](Mod-stages)).

Made with the [stage editor](Stage-editor):

1. Open the stage editor's list of stages ([Stage editor](Stage-editor#opening-it)) and choose "new stage". The
   editor opens with the form to make a stage in.
2. Name the mod (`sample_track`), the stage (`flat`) and the game stage it is shown as (21), and create it: a flat
   ground with a straight road, in the mod's `stages/flat/`. A mod that is not there is made, off.
3. Open the textures, choose a texture in the list for the new one to be like (its surface), type the name of a PNG or a
   PCX (64 x 64 here) in "Picture file" and press "Add it as a texture": the editor writes it as `tx0902.pcx` in the
   stage's folder (a number from 902, even, the game has no picture for) and gives the stage a texture of it. Click
   faces and put the texture on some of them.
4. Save. Close the editor, switch the mod on at options, mods.

The mod's manifest, with the switch described below:

<!-- example: manifest -->
```toml
# mods/sample_track/mod.toml
id = "sample_track"
name = "Sample track"
version = "1.0.0"
author = "Sample"
description = "One short flat stage made with the stage editor, with a texture of its own."
game = ">= 0.1"          # the program's version it needs

[[settings]]
id = "blue"
label = "Blue texture"
kind = "switch"
default = false

[[files_if]]
setting = "blue"
value = true
folder = "variants/blue"   # variants/blue/stages/flat/tx0902.pcx stands for stages/flat/tx0902.pcx
```

<!-- example: stage mod=sample_track id=flat -->
```toml
# mods/sample_track/stages/flat/stage.toml
name = "Flat Sample"
base = 21                # the game's stage it is driven as: its texts, map, weather and class times
```

A stage that is only added leaves the game's own stages and records alone; what is raced on it is raced in a rally of
a mod (next).

**A switch for the texture.** The sample offers its texture in two pictures, chosen on the mods page: Enter on the mod
opens its settings, and the "Blue texture" row turns the blue picture on. The manifest declares the switch and the folder
whose picture stands in for the stage's own while it is on (the `[[settings]]` and `[[files_if]]` tables above;
[Settings and variants](Mod-settings)).

A race and its replay made with the switch on are played with it on, even if it is off when the replay is watched.

## 2. A car mod

`cars/<id>.toml` adds a car (up to 14 at a time); `cars/<NN>.toml` changes one of the game's ([Car files](Car-files)):

<!-- example: car name=sunrise -->
```toml
# mods/sample_car/cars/sunrise.toml
[car]
name = "Sunrise"
model = 3                # looks, sounds and lights of the game's car 3
description = ["A clone of car 3", "with a bigger engine", "and no mud."]

[spec]
engine_top = 9500

[flags]
gets_mud = false
```

<!-- example: car name=07 -->
```toml
# mods/sample_car/cars/07.toml: the game's car 07, with more power and grip
[spec]
engine_top = 9000
grip_scale = 1.1
```

"Sunrise" is in every car choice, after the game's cars (in a network game when the session's mods have it), with its own spec page. Both files change how
the game plays, so the game's own records are left alone while this mod is on: times go to the set of mods in
`var/rc2k_mods.toml`.

## 3. A rally mod that needs the track mod

<!-- example: manifest -->
```toml
# mods/sample_rally/mod.toml
id = "sample_rally"
name = "Sample rally"
version = "1.0.0"
author = "Sample"
game = ">= 0.1"
depends = { sample_track = ">= 1.0" }     # the track mod must be on, version 1.0 or later
```

<!-- example: rally mod=sample_rally id=mixed -->
```toml
# mods/sample_rally/rallies/mixed.toml
name = "Sample Mix"

[[stage]]                      # exactly six, in the order they are driven
stage = "sample_track:flat"    # a stage of another mod: its id, a colon, the stage's name

[[stage]]
course = 41                    # one of the game's stages

[[stage]]
course = 22
direction = "reverse"          # driven backwards

[[stage]]
course = 63

[[stage]]
course = 51

[[stage]]
stage = "sample_track:flat"
direction = "reverse"
```

Every key of a rally file is on [Rallies and cars](Mod-rallies-and-cars).

The rally is in the stage choice of a single rally and the time trial, and in the arcade's level choice, after the
game's own. With `sample_track` switched off, or older than 1.0, `sample_rally` is left out, with the reason on the
page: `needs the mod sample_track (>= 1.0.0), which is off`. A mod is always loaded after the mods it needs, whatever
the list's order is. A `game` newer than the program's (`game = ">= 9.0"`) refuses the mod: `the mod needs the game >=
9.0.0, this is the game 0.1.0`.

## 4. A stage cut into sections

A stage may have a `sections.toml` beside its `stage.toml`: two sections, the stage's own look and then a storm that
comes in between two checkpoints (a look file `storm.look` is a copy of the base stage's `localdat` with the colours,
the light, the sky's turn and the rain changed). [Course sections](Course-sections) is the reference.

<!-- example: sections id=flat -->
```toml
# stages/flat/sections.toml of your mod
[[section]]
name = "Clear"
start = 0

[[section]]
name = "Storm"
start = 70
look = "storm.look"
blend = [40, 70]       # the look changes between checkpoints 40 and 70, the rain growing from nothing
```

The stage is driven from a rally like any other stage of a mod (section 3). The race's progress bar has a part for
each section, and the log names each section a car finishes.

## 5. The other samples

- **`damage_hud`**: a HUD piece made by a program (WebAssembly, source `tools/programs/damage_hud`; its notes,
  `NOTES.md` there, say how the program is built; its labels are keys of the mod's `lang/` files, in six languages, see [Mod texts](Mod-texts)). See [Interface programs](Program-interface).
- **`connected`**: the connected rally, a course builder and a stage-editor mode, both programs
  (`tools/programs/connected_builder`, `tools/programs/connected_editor`): [Course builders](Program-course-builders),
  [Editor modes](Program-editor-modes).
- **`rc2k_test_pack`**: an asset pack of three models and three pictures ([Asset packs](Adding-models-and-pictures)).
- **`hires_sample`**: one picture of 2048 x 2048, a test card ("2048", a fine grid and rings), in place of the texture
  of the start banner. It shows that a replacement may be any size ([Replacement textures](Replacement-textures)); the
  picture is made by `tools/hires_sample/make_picture.py` and kept in the mod.

The programs are built by `./build.sh <target>` (or `build.cmd`) with the game's pinned toolchain; the
`wasm32-unknown-unknown` target must be installed for it (`rustup +1.100.0 target add wasm32-unknown-unknown`), or the
build stops saying so. By hand: `tools/programs/build_mods.sh`.

## Giving a mod away

Zip the folder's contents (`mod.toml` at the zip's root) and name the zip as the mod's id: `sample_track.zip`
([Packaging and sharing](Packaging-a-mod)).

The mod's checks run when the game starts, when a mod is added or removed on the mods page, and at the page's
"look in the mods folder again". Nothing watches the folder: after changing a file, choose that row. Whatever is
wrong is shown with the file's name and the reason, and a bad mod is switched off whole
([Why a mod is refused](Mod-refusals)).
