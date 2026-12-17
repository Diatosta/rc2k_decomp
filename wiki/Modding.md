# Modding

*Category: Modding*

A mod is a folder (or a `.zip`) in the game's `mods` folder. It puts files of its own in the place of the
game's, adds stages, rallies, cars, models and pictures, and may bring programs that build courses, draw HUD
or add a mode to the stage editor. Nothing of the game's folder is changed: with every mod off the game runs
as it did.

This page is the start. It says what a mod can do, which page to read for each kind of mod, and where every
file format is written down.

## What a mod can do

| A mod can | With | Needs | Page |
| --- | --- | --- | --- |
| Replace a picture, a sound, a tune, a film, a menu screen, a text | a file of the game's name under `files/` | a paint or sound program | [Replacing the game's files](Replacing-the-games-files) |
| Replace a texture with a bigger one, with its own alpha | a PNG of the texture's name | a paint program | [Replacement textures](Replacement-textures) |
| Replace a model, a course, a table | a file of the game's name | a tool that writes the format | [Replacing the game's files](Replacing-the-games-files), [Data formats](Data-formats) |
| Change one of the game's stages: take faces and objects away, move points, change textures, add faces, walls, objects | an edit list, `srclvls/levelNN/cdat00c.edit.toml` | the stage editor | [Stage editor](Stage-editor), [Stages of a mod](Mod-stages#the-edit-list) |
| Add a stage | a folder `stages/<id>/` | the stage editor | [Stage editor](Stage-editor-stages#new-stages), [Stages of a mod](Mod-stages) |
| Give a stage sections, each with its sky, light, fog and weather | `sections.toml` and look files | the stage editor, or a text editor | [Course sections](Course-sections) |
| Add a rally of six stages | `rallies/<id>.toml` | a text editor | [Rallies and cars](Mod-rallies-and-cars) |
| Add a car, or change the figures of one of the game's | `cars/<id>.toml`, `cars/<NN>.toml` | a text editor | [Car files](Car-files) |
| Add a car with a model of its own | `cars/<id>.toml` with `[model]`, `models/`, `pictures/` | Blender and the add-on | [Making a car](Making-a-car) |
| Add models and pictures for stages to use | `assets.toml`, `models/`, `pictures/` | Blender and the add-on | [Asset packs](Adding-models-and-pictures) |
| Offer the player options, and files that go with a value | `[[settings]]`, `[[files_if]]` in `mod.toml` | a text editor | [Settings and variants](Mod-settings) |
| Need another mod | `depends` in `mod.toml` | a text editor | [mod.toml](Mod-manifest#depends) |
| Build a course by program (one stage chosen by an argument, several stages in a row, parts of each, a route decided by a seed) | a course builder, `[[programs]]` | Rust and the WebAssembly target | [Mod programs](Mod-programs), [Course builders](Program-course-builders) |
| Draw a piece of HUD, add entries to the mod's page of the mods list, add a section to the debug window's Teleport tab | an interface program | Rust and the WebAssembly target | [Interface programs](Program-interface) |
| Add a mode to the stage editor, with a document of its own | an interface program with an editor mode | Rust and the WebAssembly target; a build with the stage editor | [Editor modes](Program-editor-modes) |

## What a mod cannot do

- Hold a file under `var/` or `savedata/`. Those are the player's own; a mod that holds one is refused.
- Add a language. The game finds its language files by a list of its own folder, so a mod replaces a
  language file of the game's name and cannot add one.
- Run code outside the sandbox. A program is WebAssembly with fifteen functions of the game's and nothing else:
  no files of the system, no network, no clock ([Mod programs](Mod-programs#the-sandbox)).
- Change the championship's list of rallies. A mod's rallies are in the single rally, the time trial and the
  arcade.
- Hold a file the game does not know without a cost: a file that is not known to be a look counts as one
  that changes play ([What goes in a mod folder](Mod-folder#looks-and-behaviour)).

## Choose your path

| You want | Start at | Then |
| --- | --- | --- |
| A first mod in ten minutes | [Your first mod](Your-first-mod) | [Replacing the game's files](Replacing-the-games-files) |
| New textures, sounds, screens | [Replacing the game's files](Replacing-the-games-files) | [Replacement textures](Replacement-textures), [Settings and variants](Mod-settings) |
| A new stage, or a changed one | [Making a mod](Making-a-mod#1-a-track-mod) | [Stage editor](Stage-editor), [Stages of a mod](Mod-stages) |
| A rally | [Making a mod](Making-a-mod#3-a-rally-mod-that-needs-the-track-mod) | [Rallies and cars](Mod-rallies-and-cars) |
| A car | [Making a mod](Making-a-mod#2-a-car-mod) | [Car files](Car-files) |
| Models and pictures for stage makers | [Asset packs](Adding-models-and-pictures) | [Object files](Object-files) |
| A program | [Mod programs](Mod-programs) | [The API](Program-API), then the page of its kind |
| To give a mod away | [Packaging and sharing](Packaging-a-mod) | [Mods in play](Mods-in-play) |
| Words in several languages | [Mod texts](Mod-texts) | [mod.toml](Mod-manifest) |
| To find why a mod is refused | [Why a mod is refused](Mod-refusals) | [Testing a mod](Testing-a-mod) |

## The sample mods

The repository's `mods/` folder holds mods to read and to copy from. A build of the game brings them in its
own `mods` folder (`./build.sh <target>`: `dist/<target>/mods/`), all switched off. None holds anything of
the original game.

| Folder | What it shows | Made with |
| --- | --- | --- |
| `sample_track` | a stage with a texture of its own, and a switch for a second picture | the stage editor |
| `sample_rally` | a rally of that stage and five of the game's; `depends` | a text editor |
| `sample_car` | a new car, and more power for one of the game's | a text editor |
| `hires_sample` | one 2048 x 2048 picture in place of a texture | `tools/hires_sample/make_picture.py` |
| `rc2k_test_pack` | an asset pack: three models a car hits, three pictures | `tools/test_assets/make_pack.py` (Blender) |
| `damage_hud` | a piece of HUD drawn by an interface program | `tools/programs/damage_hud` |
| `dash_hud` | pieces that replace the game's rev counter, gear and map, with pictures and a font | `tools/programs/dash_hud` |
| `connected` | a course builder that joins a rally's stages, and an editor mode | `tools/programs/connected_builder`, `tools/programs/connected_editor` |
| `widgets_gallery` | one page of every widget a program's page can draw | `tools/programs/widgets_gallery` |
| `career_test` | a small career: a store, pages, races with upgrades and prizes | `tools/programs/career_test` |
| `markers` | a small editor mode with a document of marks, and a rally whose course it opens on | `tools/programs/markers` |
| `rebuild_test` | a course builder in two phases, its rally, and the editor mode whose entries it applies | `tools/programs/rebuild_test` |
| `rc2k_test_car` | a car with a model, pictures and sounds of its own | `tools/test_assets/make_car.py` (Blender) |

Each has a `README.md` in its folder: what the mod does and how to try it. A mod with a program has a second one beside the program's source (`tools/programs/<name>/README.md`), which walks through the code and says how to make one like it. [Sample mods](Sample-mods) lists them with the READMEs' paths.

The source of the programs, and of smaller ones made to be read, is in `tools/programs/`:

| Folder | What it is |
| --- | --- |
| `damage_hud` | a HUD piece |
| `dash_hud` | HUD pieces that replace the game's, with pictures |
| `markers` | a small editor mode with a document of marks |
| `rebuild_test` | a course builder in two phases and the editor mode whose entries it applies |
| `race_probe` | an entry that starts a race and shows how it ended (its mod folder is `tools/programs/race_probe/mod`) |
| `widgets_gallery`, `career_test` | pages; a store, races and the service between stages |
| `connected_builder`, `connected_editor` | the connected rally |
| `flat_report` | the game's test program: a course builder in the raw form that reads a file, logs and answers a report |

[Making a mod](Making-a-mod) walks through the first three samples.

## Every page

The basics:

- [Your first mod](Your-first-mod): a folder, a `mod.toml`, one changed picture; switching it on.
- [Making a mod](Making-a-mod): a track, a car and a rally, as the samples are made.
- [Sample mods](Sample-mods): the repository's mods, each with a README, and the READMEs that walk through the programs' code.
- [Mods](Mods): the player's side, the mods page of the options.
- [Packaging and sharing](Packaging-a-mod): the zip, versions, sizes.
- [Testing a mod](Testing-a-mod) and [Why a mod is refused](Mod-refusals).
- [Mods in play](Mods-in-play): records, replays, saved games and network games with mods.

The files, each with a whole example:

| File | Page |
| --- | --- |
| `mod.toml` | [mod.toml](Mod-manifest) |
| every path a mod may hold, names, checks, the zip | [What goes in a mod folder](Mod-folder) |
| `files/...`: pictures, sounds, models, texts, tables | [Replacing the game's files](Replacing-the-games-files), [Replacement textures](Replacement-textures), [Data formats](Data-formats) |
| `[[settings]]`, `[[files_if]]`, `var/mods/<id>/settings.toml` | [Settings and variants](Mod-settings) |
| `stages/<id>/stage.toml`, `cdat00c`, `localdat`, `map.sq`, the stage's pictures | [Stages of a mod](Mod-stages), [Course files](Course-files) |
| `sections.toml`, `<name>.look` | [Course sections](Course-sections) |
| `srclvls/levelNN/cdat00c.edit.toml` (the edit list) | [Stages of a mod](Mod-stages#the-edit-list) |
| `rallies/<id>.toml` | [Rallies and cars](Mod-rallies-and-cars) |
| `cars/<id>.toml`, `cars/<NN>.toml` | [Car files](Car-files) |
| `assets.toml`, `models/*.ro3`, `pictures/*.pcx` | [Asset packs](Adding-models-and-pictures), [Object files](Object-files) |

The programs:

- [Mod programs](Mod-programs): what a program is, the sandbox, a first program built outside the repository.
- [The API](Program-API): the fifteen functions, the exports, the blocks, every limit.
- [Course builders](Program-course-builders): a rally whose course a program builds from stages' files.
- [Interface programs](Program-interface): HUD pieces, menu entries, the debug window's section.
- [Editor modes](Program-editor-modes): a mode of the stage editor with its own document.
- [The connected rally, internals](Connected-rally-internals): how the largest program is made.

The tools:

- [Stage editor](Stage-editor): the manual of the editor, with [windows and keys](Stage-editor-windows), [lines, roads and streams](Stage-editor-lines) and [saving, maps, new stages and sections](Stage-editor-stages); [Line files](Line-files) has every key of a `[[line]]`.
- [The debug window](The-debug-window): its Console tab lists the mods and the log.

## Promises a mod can rely on

- A key of `mod.toml`, of a rally, a stage, a car or an asset list that the game does not know **refuses the
  mod**. A file written for a later game is never half understood. So a mod that uses a new key says
  `game = ">= x.y"`, and an older game refuses it with both versions named.
- A program's `api` is the one version the game runs; a module built for another is refused with the numbers named.
- Content keeps its name. A stage, a rally, a car is `modid:name` in replays, saved games and records, and
  an added model or picture is `modid/name` in every file. No file of a mod holds a number the game gave.
- The numbers of the original game's content never change.
