# Replacing the game's files

*Category: [Modding](Modding)*

A mod's file replaces **any file the game reads by its path**. The mod holds the file at the game's own
path, with the mod's folder in front: the game's `files/d/snd/misc/move.wav` is replaced by
`mods/<id>/files/d/snd/misc/move.wav`. The game's own file is never touched, and comes back when the mod is
switched off.

This page is a set of recipes, one for each kind of file. Each says where the file goes, what it must be,
and whether it is a look or changes play. All of them fit in one mod:

```
mods/my_pack/
  mod.toml
  files/a/TX0740.PCX                         a texture
  files/a/TX0741.png                         a texture, larger, with its own alpha
  files/g/graphics/screens/MAIN.png          a menu screen
  files/d/snd/misc/move.wav                  a sound
  files/music/10.wav                         a tune
  files/fmv/INTRO.MPG                        a film
  files/g/frnt/OBJ0600.RO3                   a model of the menus
  files/locale/ENGLISH.TXT                   the texts
  files/a/TEXTINFO                           a table
```

<!-- example: manifest -->
```toml
id = "my_pack"
name = "My pack"
version = "1.0.0"
author = "Your name"
description = "New pictures and sounds."
game = ">= 0.1"
```

The file names above stand for the names your copy of the game has: look in the game's `files` folder for
the file to replace, and use its path. Names are matched whatever their case.

## Finding the file to replace

| Looking for | Read |
| --- | --- |
| which texture an object or a car uses | [Object and texture tables](Object-and-texture-tables) |
| the folders of the pictures | [Textures (PCX)](Textures-PCX), [Screens (PNG)](Screens-PNG) |
| which sound file is which | [Sound samples](Sound-samples) |
| which tune plays when | [Music](Music) |
| every other file | [Data formats](Data-formats) |

## A texture, as a PCX

- **Where:** the texture's own file, `files/a/TXnnnn.PCX` (scenery), `files/b/...` (cars), `files/s/extr/...`
  (extras), `files/g/frnt/...` (menu models).
- **What:** a PCX of 8 bits a pixel with a palette, or of 24 bits (3 planes). Start from a copy of the
  game's file and keep its size. A texture is 256 x 256; a smaller picture fills its top left corner.
- **Checked:** the PCX's head, when the mod is found.
- **Counts as:** a look.

A mod's PCX that is bigger than the texture is taken as a replacement texture, as a PNG is (next).

## A texture, as a PNG of any size

- **Where:** beside where the PCX would be, with the same name and `.png`: `files/a/TX0741.png`.
- **What:** a PNG of 8 bits a channel, not interlaced, of any size (512, 1024, 2048 or more), with its own
  alpha if it has one. A PNG without alpha is keyed as the game's PCX are.
- **Checked:** the PNG's header when the mod is found; the data when the picture is loaded.
- **Counts as:** a look.

The picture covers the whole texture, as the original does, so make it from the original at a larger size.
Sizes, memory, the cache and the pictures smaller than their texture are on
[Replacement textures](Replacement-textures). The sample mod `hires_sample` is one such picture.

Between a texture's files the choice goes by layers: a mod's file is above the game's, an earlier mod's
above a later one's, and within one layer the PNG is above the PCX.

## A menu screen

- **Where:** `files/g/graphics/screens/*.png` (the menus, 800 x 600), `screens/maps/` (the stage maps,
  401 x 502), `screens/cspecs/` (the cars' pages), `files/g/slides/` (the slides, 640 x 480).
- **What:** a PNG of 8 bits a channel, grey, RGB or palette, **without alpha**, not interlaced, at most
  800 x 600 ([Screens (PNG)](Screens-PNG)).
- **Checked:** the whole picture, when the mod is found. A screen with an alpha channel refuses the mod. The same
  rules hold for every other PNG of the mod: only a texture's PNG (`TXnnnn.png`), the pictures of `pictures/` and
  `programs/` and a stage's `menu.png` may have alpha or another size.
- **Counts as:** a look.

The game looks for a missing `.png` as `.pcx`. So a mod that holds the `.png` replaces the screen, and a
mod that holds only a `.pcx` does not replace a `.png` the game has.

## A sound

- **Where:** `files/d/snd/...` for the effects, `files/speech/...` for the co-driver and the announcer.
- **What:** a WAV file in PCM, 1 or 2 channels, 8 or 16 bits ([Sound samples](Sound-samples) has the rates
  the game's own files use).
- **Checked:** the head of the file, when the mod is found. A file that is not a PCM WAVE refuses the mod:
  the game would play its bytes as raw samples. The `fmt ` chunk must be in the file's first 4 KB: a WAV
  with a long list of tags before it is refused.
- **Counts as:** a look.

## A tune

- **Where:** `files/music/NN.wav`, two digits, `02` to `15` ([Music](Music) says which plays when).
- **What:** a WAV as for a sound. The game plays it from the disk a piece at a time. Every file under
  `files/music/` counts as a tune, whatever its ending.
- **Counts as:** a look.

## A film

- **Where:** `files/fmv/`, under the name of the film replaced ([Films](Films)).
- **What:** what the game's film player accepts, on that page.
- **Checked:** not when the mod is found; the player reads the film when it plays.
- **Counts as:** a look, when its name ends in `.mpg` or `.avi`. A film under another ending is a data
  file: behaviour. The game looks for a missing `.avi` as `.mpg`.

## A model

- **Where:** `files/a/OBJnnnn.RO3` (scenery), `files/s/extr/` (extras), `files/b/` (cars and their parts),
  `files/g/frnt/` (the menus).
- **What:** an object file of at most 262144 bytes ([Object files](Object-files)). The Blender add-on
  `tools/blender/rc2k_assets.py` writes the format ([Asset packs](Adding-models-and-pictures)).
- **Checked:** the whole file, when the mod is found: every count must fit inside it.
- **Counts as:** a look for a model of the menus; **behaviour** for a car's or the scenery's. A car model's
  part sizes decide how the parts fall off, and a scenery model's points are what a car hits.

To add a model instead of replacing one, see [Asset packs](Adding-models-and-pictures).

## The texts of a language

- **Where:** `files/locale/`, under the **same name** as the game's file: the `.txt` of the texts, the
  `.loc` of the language's set-up, the `.kim` of its keyboard ([Language files](Language-files)).
- **What:** as that page says: one message a line, one byte a character in the language's code page.
- **Counts as:** a look.

The game finds its language by listing its own folder, so a mod's file is used only when it has the name
of a file the game's folder has. A mod cannot add a language.

## A table

- **Where:** the table's own path: `files/a/TEXTINFO`, `files/a/OBJSINFO`, `files/b/CARSINFO`,
  `files/s/data/LDATA` and the others ([Object and texture tables](Object-and-texture-tables),
  [Built-in tables](Built-in-tables), [Stage times data](Stage-times-data), [Effects data](Effects-data)).
- **What:** the whole file, in the game's format. A mod replaces a file, not a record of it.
- **Checked:** nothing, when the mod is found.
- **Counts as:** **behaviour**, like every file whose kind is not a known look.

To change a car's figures, a [car file](Car-files) is better than a table: it changes the named figures
only, and several mods can change different cars.

## A course

- **Where:** `srclvls/levelNN/cdat00c`, the raw course the game reads before its packed one, or the packed
  files under `files/levels/` ([Course files](Course-files)).
- **Counts as:** **behaviour**, as every file under `srclvls/` and `files/levels/` does (a stage's
  settings file too).

To change a stage of the game's, an **edit list** is better than a whole course: it holds only the
changes, holds nothing of the original, and the lists of several mods are applied together. Its
format is on [the edit list](Mod-stages#the-edit-list).

## A map of a race

- **Where:** `files/maps/MAPnn.SQ` ([Map files](Map-files)).
- **Counts as:** a look.

## What replacing does to replays and records

| The mod holds | Replays and saved games | The game's own records |
| --- | --- | --- |
| looks only | play with or without the mod | stay in use |
| a model of a car or the scenery, a table, a course | are played only with the mod, unchanged | are put aside while the mod is on |

The whole rule is on [What goes in a mod folder](Mod-folder#looks-and-behaviour) and
[Mods in play](Mods-in-play).

## Two versions of a file, chosen by the player

A setting of the mod can choose between files: the mod's own, and those of a folder that stand in while the
setting has a value. See [Settings and variants](Mod-settings).
