# Modding

*Category: Modding*

A mod is a folder (or a `.zip`) in the game's `mods` folder. It puts files of its own in the place of the
game's, adds stages, rallies, cars, models and pictures, and may bring programs that build courses, draw HUD
or add a mode to the stage editor. Nothing of the game's folder is changed: with every mod off the game runs
as it did.

## What a mod can do

| A mod can | With | Needs | Page |
| --- | --- | --- | --- |
| Replace a picture, a sound, a tune, a film, a menu screen, a text | a file of the game's name under `files/` | a paint or sound program | [Replacing the game's files](Replacing-the-games-files) |
| Replace a texture with a bigger one, with its own alpha | a PNG of the texture's name | a paint program | [Replacement textures](Replacement-textures) |
| Replace a model, a course, a table | a file of the game's name | a tool that writes the format | [Replacing the game's files](Replacing-the-games-files), [Data formats](Data-formats) |
| Change one of the game's stages: delete faces and objects, move points, change textures, add faces, walls, objects | an edit list, `srclvls/levelNN/cdat00c.edit.toml` | the stage editor | [Stage editor](Stage-editor), [Stages of a mod](Mod-stages#the-edit-list) |
| Add a stage | a folder `stages/<id>/` | the stage editor | [Stage editor](Stage-editor-stages#new-stages), [Stages of a mod](Mod-stages) |
| Give a stage sections, each with its sky, light, fog and weather | `sections.toml` and look files | the stage editor, or a text editor | [Course sections](Course-sections) |
| Add a rally of one to six stages | `rallies/<id>.toml` | a text editor | [Rallies and cars](Mod-rallies-and-cars) |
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
- Change the game's own championships' lists of rallies. A mod's rallies are in the single rally, the time trial
  and the arcade; a championship of a mod's rallies is run by a program
  ([Interface programs](Program-races#a-series-of-rallies)).
- Hold a file the game does not know without a cost: a file that is not known to be a look counts as one
  that changes play ([What goes in a mod folder](Mod-folder#looks-and-behaviour)).

## Choose your path

| You want | Start at | Then |
| --- | --- | --- |
| A first mod in ten minutes | [Your first mod](Your-first-mod) | [Replacing the game's files](Replacing-the-games-files) |
| New textures, sounds, screens | [Replacing the game's files](Replacing-the-games-files) | [Replacement textures](Replacement-textures), [Settings and variants](Mod-settings) |
| A new stage, or a changed one | [Making a mod](Making-a-mod#1-a-track-mod) | [Stage editor](Stage-editor), [Stages of a mod](Mod-stages) |
| A rally | [Making a mod](Making-a-mod#3-a-rally-mod-that-needs-the-track-mod) | [Rallies and cars](Mod-rallies-and-cars) |
| A car that borrows a game car's model | [Making a mod](Making-a-mod#2-a-car-mod) | [Car files](Car-files) |
| A car with a model of its own | [Making a car](Making-a-car) | [Car files](Car-files) |
| Models and pictures for stage makers | [Asset packs](Adding-models-and-pictures) | [Object files](Object-files) |
| A program | [Mod programs](Mod-programs) | [The API](Program-API), then the page of its kind |
| To give a mod away | [Packaging and sharing](Packaging-a-mod) | [Mods in play](Mods-in-play) |
| Words in several languages | [Mod texts](Mod-texts) | [mod.toml](Mod-manifest) |
| To find why a mod is refused | [Why a mod is refused](Mod-refusals) | [Testing a mod](Testing-a-mod) |

## The sample mods

The repository's `mods/` folder holds fifteen mods to read and to copy from: a track, a rally and a car made with
the stage editor and a text editor, a replacement picture, an asset pack and a car made in Blender, and mods with
programs (HUD pieces, pages, races, a championship, course builders, editor modes). A build of the game brings
them in its own `mods` folder (`./build.sh <target>`: `dist/<target>/mods/`), all switched off; a release has
the connected rally and the Box Racer as a zip each and the others in one zip ([The mods](Installing-the-game#the-mods)). None holds anything of the original game.

[Sample mods](Sample-mods) lists them, says which to read for what you want to make, and gives the path of each
one's `README.md` and of the programs' source in `tools/programs/`. [Making a mod](Making-a-mod) walks through the
first three.

## Every page

The basics:

- [Your first mod](Your-first-mod): a folder, a `mod.toml`, one changed picture; switching it on.
- [Making a mod](Making-a-mod): a track, a car and a rally, as the samples are made.
- [Sample mods](Sample-mods): the repository's mods, each with a README, and the READMEs that walk through the programs' code.
- [Mods](Mods): the player's side, the mods page of the options.
- [Packaging and sharing](Packaging-a-mod): the zip, versions, sizes.
- [Testing a mod](Testing-a-mod) and [Why a mod is refused](Mod-refusals).
- [Mods in play](Mods-in-play): records, replays, saved games and network games with mods.
- [Changes for mod makers](Mod-changes): what each version added for mods, the newest first.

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
| `cars/<id>.toml`, `cars/<NN>.toml` | [Car files](Car-files); a car with a model made in Blender: [Making a car](Making-a-car) |
| `assets.toml`, `models/*.ro3`, `pictures/*.pcx` | [Asset packs](Adding-models-and-pictures), [Object files](Object-files) |
| `lang/<language>.toml`: the mod's words in several languages | [Mod texts](Mod-texts) |
| `[[line]]` in an edit list: roads, walls, fences, streams | [Line files](Line-files) |

The programs:

- [Mod programs](Mod-programs): what a program is, the sandbox, a first program made with `--new-mod`.
- [The API](Program-API): the fifteen functions, the exports, the blocks, every limit.
- [Course builders](Program-course-builders): a rally whose course a program builds from stages' files.
- [Interface programs](Program-interface): events, menu entries, the store, two whole examples; then [starting races](Program-races), [pages and the game's screens](Program-pages), [drawing and HUD pieces](Program-hud), [limits](Program-limits).
- [Editor modes](Program-editor-modes): a mode of the stage editor with its own document.
- [The connected rally, internals](Connected-rally-internals): how the largest program's road builder is made; [its join editor](Connected-join-editor): the editor mode it brings.

The tools:

- [Stage editor](Stage-editor): the manual of the editor, with [windows and keys](Stage-editor-windows), [objects, painting and textures](Stage-editor-objects-and-pictures), [lines, walls and streams](Stage-editor-lines), [roads](Stage-editor-roads), [junctions](Stage-editor-junctions) and [saving, maps, new stages, sections and pace notes](Stage-editor-stages); [Line files](Line-files) has every key of a `[[line]]`.
- The Blender extension: [installing it](Adding-models-and-pictures#installing-the-blender-extension); it makes [cars](Making-a-car) and [asset packs](Adding-models-and-pictures).
- [The debug window](The-debug-window): its Console tab lists the mods and the log.

## Promises a mod can rely on

- A key of `mod.toml`, of a rally, a stage, a car or an asset list that the game does not know **refuses the
  mod**. A file written for a later game is never half understood. So a mod that uses a new key says
  `game = ">= x.y"`, and an older game refuses it with both versions named.
- A program's `api` is the one version the game runs; a module built for another is refused with the numbers named.
- Content keeps its name. A stage, a rally, a car is `modid:name` in replays, saved games and records, and
  an added model or picture is `modid/name` in every file. No file of a mod holds a number the game gave.
- The numbers of the original game's content never change.
