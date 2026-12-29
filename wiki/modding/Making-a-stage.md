# Making a stage

*Category: [Modding](Modding)*

The game no longer has a stage editor of its own. A stage is drawn with **RC2KEdit**, a track editor for this game
by **Dummiesman** (a program of its own, not part of this project), and the files a mod adds round it are written
by hand. This page says how the two fit together; RC2KEdit's own manual is the guide to its tools.

## Drawing the stage in RC2KEdit

What follows is from RC2KEdit's manual, in few words.

1. **A level.** **File > New Level**: choose the level's number (the number of one of the game's stages makes the
   game run yours in its place; the game's own files are not changed) and **Based on**, the stage yours takes its
   textures, objects, sky, light and fog from. **Create Empty** makes it.
2. **The road.** The **Create Track** tool: each click adds a point, the wheel sets the next point's height,
   **Enter** makes the road with ground on both sides. In a level with no race line yet it also makes both driving
   directions, the start and finish, checkpoints, pace notes, arrow signs and checkpoint boards. A course can also
   be read from a GPX file (**File > Import GPX**).
3. **The scenery.** Its tools sculpt the ground, paint textures and shading, and put tree walls, fences and objects.
4. **Finishing.** **Tools > Bake lighting** shades the ground under trees and along walls. The sun, sky, fog, rain
   and how wet the road is are in **Window > Level Settings**. The **Tools** menu makes pace notes, route markers,
   checkpoint boards and replay cameras; **Window > HUD map** draws the map the game shows; **Window > Validation
   report** lists what can go wrong in the game.
5. **Saving.** **Ctrl+S** writes the level into the folder `srclvls` of the game's folder, which the game reads
   before its own stage of that number. **File > Restore level** goes back to the game's stage.

## Trying it in the game

RC2KEdit's play button starts the game on the level as it is, saved or not. Its manual lists **rc2k** (this game)
from the release of 2026-12-23 on; on Linux the Linux build of rc2k goes into the game's folder. Right-click the
button for the kind of test: **Free play**, **Single rally** or **Arcade**, and the car. With rc2k every test starts
the game again.

What the test does on the game's side:

- It writes a mod `rc2k_track_test` into the game's `mods` folder: a `mod.toml`, a rally (`rallies/test.toml`) and
  the level as a stage of the mod, `stages/test/` with `cdat00c`, `localdat` and `stage.toml`. Every test writes it
  again.
- It starts the game with launch options that are on [Running and options](Running-and-options): `--instance` (the
  test runs beside a game that is open), `--only-mod` (only the test mod is in force), `--mode` and `--level` (the
  kind of event) and `--then quit` (the game ends when the race is over).

**Time and weather in the test.** RC2KEdit writes the test's mod again at every test, so the game looks for the sections
beside the level itself: put a `sections.toml` into `srclvls/level<NN>/`, the folder of the level you test. The game's
log says so (`the test of level 00 takes the sections of srclvls/level00/sections.toml`). Change it while the test runs and
save: the new look is shown at once ([Course sections](Course-sections#your-first-sections)). To give the stage to players,
copy the file (and the look files it names) into the mod's stage folder.

## Into a mod of your own

The test mod shows the whole of what a stage of a mod needs. To give a stage to players, put the same files into
your own mod ([Making a mod](Making-a-mod), [Stages of a mod](Mod-stages)):

```text
mods/my_mod/
  mod.toml
  rallies/my_rally.toml        a rally that lists the stage
  stages/my_stage/
    stage.toml                 name, base (the stage it is based on), description
    cdat00c                    the course RC2KEdit saved
    localdat                   its light, sky, fog and weather
```

- `cdat00c` and `localdat` are the files RC2KEdit saved for the level (`srclvls/level<NN>/` in the game's folder),
  or those of `mods/rc2k_track_test/stages/test/` after a test.
- `stage.toml` and the rally are text; every key is on [Stages of a mod](Mod-stages) and
  [Rallies and cars](Mod-rallies-and-cars).
- A mod that **replaces one of the game's stages** has the same two files as `srclvls/level<NN>/cdat00c` and
  `srclvls/level<NN>/localdat` in the mod's folder ([Replacing the game's files](Replacing-the-games-files)).
- `rc2k --check-mod my_mod` reads the mod as a start of the game does and says what is wrong
  ([Testing a mod](Testing-a-mod)).

## What is written by hand

These are text files of this game; RC2KEdit does not write them.

| For | File | Page |
| --- | --- | --- |
| The time of day and the weather changing along a stage | `sections.toml`: a few lines of words (`time = "night"`, `fog = "thick"`), finer figures where you want them, or the look of a level or a game stage | [Course sections](Course-sections) |
| Small changes to one of the game's stages without a new course file (faces deleted, points moved, pictures changed, faces added) | an edit list, `srclvls/level<NN>/cdat00c.edit.toml` | [Stages of a mod](Mod-stages#the-edit-list) |
| The stage's name, description, length and the times to beat | `stage.toml` | [Stages of a mod](Mod-stages) |
| The pace notes, when they are not the ones in the course file | `pacenotes.toml` | [Stages of a mod](Mod-stages#pace-notes) |
| Models and pictures of your own | an asset pack, pictures | [Adding models and pictures](Adding-models-and-pictures) |

## Mods made with the removed editor

They play as before: the game still reads their stages, edit lists (the `[[line]]` tables in them are checked and
nothing is built from them, [Line files](Line-files)), sections, pace notes, pictures and maps. What the editor wrote and what
the game does with each file now is on [Stages of a mod](Mod-stages#what-the-removed-stage-editor-wrote-into-a-mod). The last version of the game
with the editor is the tag `with-editors` of its source.
