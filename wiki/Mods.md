# Mods

*Category: Getting started*

A mod is a folder in `mods` (beside `files` and `var`), or a `.zip` archive there, that puts files of its
own in the place of the game's: pictures, sounds, music, models, courses, tables. The game reads a mod's file where it
would have read its own file of the same name. Nothing of the game's folder is changed or copied,
and a game with no mod in force runs exactly as it did.

Models and pictures a mod adds (not only replaces) are on [Adding models and pictures](Adding-models-and-pictures).

This page is the first step: the folder, the manifest, the order, and what can be replaced. Making
new stages, cars and rallies out of a mod's files comes in later steps. The [stage editor](Stage-editor)
makes a mod's first kinds of edit: an edit list that takes faces and objects away from one of the game's own stages, moves its points, changes faces' textures and adds faces and walls. Several mods' edit lists for one stage are all applied, in the mods' order, unless two of them change the same thing: the later mod is then left out, with the reason shown here and in the Console (and comes back if the earlier one is switched off).

## A mod's folder, or its archive

```
mods/
  wales-night/
    mod.toml
    files/a/TX0900.PCX          replaces the game's files/a/TX0900.PCX
    files/d/snd/misc/move.wav   replaces files/d/snd/misc/move.wav
    srclvls/level05/cdat00c     a raw course the game reads before its packed one
```

The folder is named by the mod's id. Under it the tree is the game's own: a file is the game's path
from its folder (`files\d\snd\misc\move.wav`) with the mod's folder in front. Names are matched
without regard to case and with `/` or `\` alike, as the game matches its own.

### A `.zip` instead of a folder

`mods/wales-night.zip` holds the same tree, with `mod.toml` at its root (not inside a folder of its
own). A folder is the way to make a mod, an archive the way to give one away: both are read the same
way, and the game reads a file straight out of the archive when it is asked for, so nothing is
unpacked to the disk. The archive's name without `.zip` is the mod's id.

- Files stored or deflated are read. An archive that is encrypted, packed another way, in several
  parts, in the 64-bit form, whose checksum fails, or that holds a name that could leave the mod's
  folder (`..`, a name that starts with `/`, a drive, a `\`) is refused with the reason. So is one whose
  directory is not whole: a file whose data reaches into or past the directory, a stored file with two lengths,
  a comment that holds another end record. A name the game cannot ask for (see the files' names above) refuses
  the archive, as it refuses a folder.
- A folder and an archive with the same id (`mods/x` and `mods/x.zip`) are **both refused**: the
  program never guesses which is meant. Remove one.
- A film in an archive is played like any other: the player reads a film whole into memory (the
  game's own `INTRO.MPG` is 24 MB), from a folder, from the game's folder or, unpacked once when it
  opens, from an archive. Nothing is written to the disk.
- The names may use the same letters as a folder's; the archive is read with the same checks.

### `mod.toml`

```toml
id = "wales-night"
name = "Wales at night"
version = "1.2.0"
author = "A. Driver"
description = "Night versions of the Welsh stages."   # optional
game = ">= 0.1"                                       # optional: the program's version it needs
depends = { wales = ">= 1.0" }                        # optional: mods it needs, with their versions
```

| Key | Meaning |
| --- | --- |
| `id` | The mod's name inside files (options, and later replays and saved games): lower case letters, digits, `_` and `-`, up to 32 characters. It must be the folder's name (or the archive's, without `.zip`). |
| `name` | What the mods page shows. |
| `version` | `major.minor.patch`, three numbers. |
| `author` | Who made it. |
| `description` | What it holds, in a line (optional). |
| `game` | `">= 0.1"` or `">= 0.1.2"`: the least version of this program (the number in its `Cargo.toml`) the mod needs. A mod that asks for more than the running program is refused, with both versions. Optional. |
| `depends` | A table of mod ids and what each must be: `{ wales = ">= 1.0" }`: that mod, at that version or later, must be in force for this one to be. Optional; see below. |
| `settings`, `files_if` | The options the mod offers and the files that go with a value of one: see [A mod's settings](#a-mods-settings). Optional. |
| `programs` | `[[programs]]` tables, each a `file` (a WebAssembly module in the mod), the `api` version it was built for and optionally a `kind` (`course_builder`, the default, or `interface`, which needs api 2 and is held to one a mod): see [Mod programs](Mod-programs). Optional. The game checks the module and shows "1 programs" on the mods page; an `interface` program is started and called by the game, though nothing draws or adds from what it returns yet. |
| `hud_pieces` | `[[hud_pieces]]` tables, the pieces of HUD an `interface` program draws, each an `id`, a `name` and optionally `per_player` (drawn once for each player's view; else once over the whole screen) and `default_on` (true unless said), `replaces` (the game's piece it is drawn instead of) and `options` (the rows its page offers, a list of `players`, `scale`, `x`, `y`: all four unless said, the players' alone for a piece that `replaces` one, as it sits where that one sits; the connected mod's route bar offers the players' alone): its rows with the page's defaults row must fit twelve, and the program must have a handler for each (see [Mod programs](Mod-programs#the-mods-hud)). A `[[programs]]` entry of an interface program may also say `hud_inputs`, the parts of the race its pieces are told of (`damage`, `speed`, `times`, `position`). Optional. |
| `legacy_import` | `[[legacy_import]]` tables, each a `from = "var/<name>"` (one of the game's own older files whose content moved into a mod, up to 4 MB; today only `var/rc2k_joins.toml`, the connected rally's joins: never the player's settings, records or other files) and the editor `targets` (up to 64) it is read for: an old file of the player's that an earlier version of the mod's work kept, read once into the documents of the mod's editor mode (see [Mod programs](Mod-programs#the-editor-on-a-course-a-program-builds)). The mod needs an `interface` program. Optional. |
| `wasm` | Reserved for a later version (a mod's code). A mod that sets it is refused. |

A key the program does not know is refused, so a manifest written for a later version is never half
understood.

### A mod's settings

A mod may offer up to five options, shown on a page of their own and kept for each mod. Each is a `[[settings]]` table
in `mod.toml`:

```toml
[[settings]]
id = "night"                # what the saved values and the replays call it (as a content name)
label = "Night texture"     # what the settings page shows
kind = "switch"             # "switch", "slider" or "choice"
default = false

[[settings]]
id = "grip"
label = "Grip"
kind = "slider"
min = 0
max = 10
step = 2                    # optional, 1 when missing; `max` is a whole number of steps from `min`
default = 4

[[settings]]
id = "sky"
label = "Sky"
kind = "choice"             # 2 to 16 choices, stepped through in this order
choices = [{ id = "dry", label = "Dry" }, { id = "wet", label = "Wet" }]
default = "dry"
```

A setting that is not like this is refused with its id and the reason: an unknown kind, a field the kind does not have,
a default that is not one of its values, a repeated id, more than five settings.

**Files that go with a value.** A `[[files_if]]` table names a folder of the mod whose files stand in for the mod's own
(and for the game's) while a setting has a value:

```toml
[[files_if]]
setting = "night"
value = true                # true / false for a switch, a number for a slider, a choice's id
folder = "variants/night"   # lower case, `/`; `variants/night/files/a/tx0001.pcx` stands for `files/a/tx0001.pcx`
```

The folder holds files laid out as the mod's own tree (`files/...`, `srclvls/...`, or a picture of one of the mod's
stages: `stages/<name>/tx0902.pcx`); a file of it that stands for another kind of file is refused. Of two files for a name
the variant's comes first. A variant file is counted as the kind of file it stands for, so one that decides how the game
plays (a stage's own pictures are among them, being part of the stage) makes its setting one that changes play.

**The page.** On the mods page, Enter on a mod that offers settings opens its page (a mod without settings is switched on
or off by Enter, as ever). The first row is the mod itself (Enter or left and right switch it), then a row for each
setting: left and right (or Enter) step the value, a switch turning over, a slider stopping at its ends, a choice going
round. A mod that draws HUD has a last row, "HUD pieces", whose value says how many of its pieces are shown ("1 of 1 shown");
Enter opens their page (who sees each piece, and the size and the place of those that offer them), and the help line under the rows says so. The button "defaults" beside the page's bottom button, on a mod's page and on its HUD page, asks a question and then sets every setting and HUD choice of the mod to its default. A setting whose values only the rules read is not a reason to read the game's files again, so stepping it or setting it back to its default is at once; only a setting that picks files (a variant folder) reads the mod's files again. A mod whose program adds menu entries to the mods list ([Mod programs](Mod-programs#menu-entries)) has a row after those, "menu entries" ("5 entries"): Enter opens a page of them (the help line is under the last row of the page, however many there are), and Enter on an entry does what the mod's program answers (a message, a change of one of its own settings, its settings page). The page opens with its first row highlighted. The button under the rows, or Escape, goes back to the list. The mod's `description` is under the rows, wrapped into at most three lines and ended with `..` when it is longer. A value takes effect at once: what the mod's files were read for
is read again, as when a mod is switched. Values are kept for each mod in `var/rc2k_mod_settings.toml`, a table for each
mod:

```toml
[sample_track]
blue = true
```

A value the mod no longer allows is not used (the setting has its default; the program log says so) and stays in the
file; a file that is not values is kept as `rc2k_mod_settings.toml.bad` and every setting has its default until a value
is changed.

**Settings that change play.** A setting changes play when a folder of its `files_if` holds a file that decides how the game plays (textures, sounds and films do not; anything else does), or when no `files_if` uses it (a setting with no files to switch is taken to decide play). It is worked out from the files; a manifest does not say it. It counts three ways: the
declaration (kind, range, choices, default) is in the mod's [fingerprint](#names-of-content-and-fingerprints), so a mod
whose options changed is not the mod a replay was made with; the value is kept with a replay or a saved game, which is played
with that value whatever the player has chosen (set for it, the others unchanged, and the player's own back afterwards);
and rallies and stages of the mod keep their records for each combination of values.

## Switching mods on, and their order

A new folder or archive is found at the next start (or is added from the page, see below) and listed **off**: a mod is never switched on by itself.
The **mods** page is the last item of the options menu, before "back". Its button goes through the parts of the list,
ten mods to a part, then to a last part with the actions (add, look again, remove: see below), then back to the
first part. There is no "apply" button on this page: a change counts at once. Each row has the number and the name
on the left, which has room for 30 characters (a longer name ends with two dots), and the version and the state
on the right, as `version - state`:

| State | Meaning |
| --- | --- |
| `on` | switched on, and its checks passed |
| `off` | switched off |
| `refused` | its checks failed; the reason is written under the rows and in the debug window's Console tab |
| `folder missing` | the list names it but its folder (or archive) is not there; it keeps its place for when the folder comes back |

Keys on a row: **Enter** switches the mod on or off, **left** and **right** move it earlier or later
in the order. The highlight follows the mod. Changes are kept with the other options and take effect **at
once**, in the menus (see below); while a rally, a time trial, an arcade game or a championship is being played
the change waits for its end (the row has a star until then), so the files of a race never change underneath it.

The order is the order files are looked in: when two mods hold a file of the same name, the first of
the two wins; a file no mod holds is the game's.

### Adding and removing a mod from the page

The actions are the rows of the last part of the page (its button reads "add or remove" from the last part of
the list). "Remove a mod" goes back to the list, where the next mod chosen with Enter is the one removed (Escape
stops).

Under the rows of mods the page has its action rows (add a zip, add a folder where there is a dialog for one, look again, remove):

- **add a mod** opens the system's file dialog for a `.zip` (Windows, Linux, macOS, the Steam Deck,
  Android's picker; on the web, the browser's file dialog, or a zip dropped on the page before the row is
  chosen). **add a mod folder** does the same for a folder, where the system has a dialog for one (the desktop
  systems; not Android, iOS, the handheld nor the web). The handheld and iOS have no dialog and so no add rows: a mod is put in the `mods` folder by hand
  (in Files on iOS) and found with the next row.
- **look in the mods folder again** (every system) reads `mods` again at once, no restart: mods copied there by hand are listed (off),
  those whose files are gone leave the list (switched off first, cleanly), and a mod whose files changed is read again.
- The mod picked is **checked as a mod of the folder would be** (a readable `mod.toml` at its top, its
  files, at most 32 MB and 2048 files, the program's version it asks for), and every mod it `depends` on must be
  installed already (a missing or too old one is named). If it passes, an archive is copied as it is to
  `mods/<id>.zip` and a folder to `mods/<id>` (the id is the manifest's, whatever the picked file is called), and the
  mod is on the page at once, **off**, with the highlight on it; switch it on as any mod. Anything else gets a
  message with the reason and nothing is copied.
- If a mod of the same id is installed, the page asks, showing both versions (and whether the one picked is
  newer or older); on yes it replaces the installed one (the old files are put aside and deleted only once the new ones are in place; it keeps its place and its switch, and is read again if it
  is in force), on no nothing happens.
- **remove a mod** makes the next mod chosen with Enter the one to remove (Escape, the row again, or the page's button
  stops it). The page asks, naming the mod and the mods that need it, which are **switched off** with it; on yes the
  mod is switched off, its folder or archive is deleted from `mods` and it leaves the page, at once. The mods a
  network game received (`mods/.received`) are not on the page and are not touched.
- While a replay's or a saved game's mods are in force, or an event is being played, mods are neither added nor
  removed (the page says so): the files of a race never change underneath it.

### Mods that need other mods

`depends = { sample_track = ">= 1.0" }` in a mod's `mod.toml` says that the mod needs `sample_track`, at version 1.0.0 or
later, switched on. The requirement is "at least" (`>= major.minor` or `>= major.minor.patch`; a part left out is 0).
When the mod is switched on and a mod it needs is not installed, is off, is refused, is older than asked for or was itself
left out, **the mod is left out** (it shows as refused on the page, with the reason: `needs the mod sample_track (>= 1.0.0),
which is off`), and it comes back when the need is met. A mod is always **loaded after the mods it needs**, whatever the
list's order is (the list's order decides the rest), so its files come after theirs and its rallies can name their stages.
Mods that need each other in a ring are all left out, with the ring named (`a -> b -> a`). A mod cannot need itself.
A mod's pieces of HUD that replace one of the game's (`Mod-programs`) and its section of the debug window reach the courses of
the mod itself and of every mod that needs it, directly or through others: depending on a mod is also taking its progress bar on
one's own courses. They never reach the game's own stages or the courses of unrelated mods.
The manifest is not part of a mod's fingerprint: `game` and `depends` decide whether a mod is in force, and what it
holds decides how it plays.

The list is kept in `var/rc2k.toml`:

```toml
[[mods.list]]
id = "wales-night"
enabled = true
```

### What is read again when the mods change

Switching a mod swaps the files the game looks in and reads again only what the changed mods have files for; a
loading picture shows while it happens, and a change of pictures, models or data files reloads the menu's scene.

| Area of the mod's files | Read again |
| --- | --- |
| language files | the language: texts, units (the player's choice of units is kept), keyboard, letter cases |
| pictures | the fonts and the buttons' sprites, and the menu's scene (its textures) |
| menu models, car models, scenery models, course files, data files | the menu's scene: the menu and car-choice models, the kinds' tables; the course list for course files |
| sounds | the menus' sounds (the sounds of a race are loaded by the race) |
| rallies a mod adds (data files) | the stage choice's rallies, their best times and records (the file `var/rc2k_mods.toml` is written first) |
| car patches, new cars, other behaviour files | the game's records in use (see below) |
| tunes, films, maps, unused files | nothing: each is read when it is played or shown |
| screens (pictures) | read each time the screen is shown, so they are seen at once |

A race loads its course, models, tables and sounds when it starts, so it always sees the mods in force then.
The rallies of all mods in force may add at most 256 in all (each has a text id of its own for its name): a mod that
would pass that is left out, shown as refused with the reason.

## What a mod may hold, and what the game does

A mod's file replaces **any file the game reads by name** that is read as a file by its path. What
each kind of file is, where it lies in the tree, and whether replacing it is a *look* (a replay made
without the mod still plays the same) or *behaviour* (it changes how the game plays, so it is part of
the mod's fingerprint):

| Kind | Where | Replaced | Counts as |
| --- | --- | --- | --- |
| Textures (cars, scenery, menu objects, sprites, fonts) | `files/a`, `files/b`, `files/g/frnt`, `files/d/gfx`, `files/d/fnt`, ... `.pcx` | yes | look |
| Menu screens, stage maps, car pages, slides | `files/g/graphics/screens`, `files/g/slides` `.png` | yes | look |
| Sounds and speech | `files/d/snd`, `files/speech` `.wav` | yes | look |
| Music | `files/music` `.wav` | yes | look |
| Films | `files/fmv` `.mpg`, `.avi` | yes | look |
| Models of the cars and their parts | `files/b/objNNNN.ro3` | yes | **behaviour** |
| Models of the scenery and the extras | `files/a/objNNNN.ro3`, `files/s/extr/objNNNN.ro3` | yes | **behaviour** |
| Models of the menus | `files/g/frnt/objNNNN.ro3` | yes | look |
| The other copies of models (`.lwo`, `.ro4`) | beside the `.ro3` files | yes, but the game never opens them | nothing |
| Language texts | `files/locale/*.txt`, `.loc`, `.kim` | by the same name only | look |
| In-race maps | `files/maps/mapNN.sq` | yes | look |
| Courses | `files/levels/...`, `srclvls/levelNN/...` | yes | **behaviour** |
| Tables and any other file (`TEXTINFO`, `CARSINFO`, `LDATA`, mud and mark data, ...) | anywhere else | yes | **behaviour** |

Why a model counts: the game reads a car model's part sizes to decide how the parts fall off, and
a scenery model's points and size to decide whether a car has hit it (a tree, a post, a sign), so a
different shape is a different race. A menu model, a texture, a sound, a picture is only drawn or
heard. A file whose kind the program does not know counts as behaviour, so a replay is only ever
refused too soon, never too late.

A mod that holds only looks has the empty fingerprint (`cbf29ce484222325`), and a replay made with it
plays with or without it.

### What the game takes, and the checks

A mod is looked at when it is found, and a **picture, sound or model the game could not use refuses
the whole mod**, with the file's name and the reason, instead of a missing picture, a silence or the
program ending later with no word of which file it was:

- **PCX**: the first byte 10, 8 bits a pixel, 1 plane (a palette at the end) or 3 planes (full
  colour), a right edge not before the left. The game takes at most 800 x 600 pixels of one and
  cuts the rest.
- **PNG of a screen** (the menus' screens, the slides, the maps): 8 bits a channel, grey, RGB or
  palette (a picture with alpha is refused: the game would read it as one byte a pixel), not
  interlaced, at most 800 x 600, one data chunk. The rule that a
  missing `.png` is looked for as `.pcx` holds, so a mod that holds the `.png` of a screen replaces
  it, and one that holds only a `.pcx` does not replace a `.png` the game has.
- **PNG of a texture** (`tx0900.png`, any folder): read as the [replacement textures](Replacement-textures) are, so
  of any size and with its own alpha, and a PCX of a texture may be bigger than the texture too. Which of a
  texture's files is used is decided by layers: a mod's file is above the game's (a replacement PNG installed
  beside the game's pictures included), an earlier mod's above a later one's, and a PNG above the PCX of its own
  layer. So a mod's `tx0005.pcx` replaces a texture even when the game has a `tx0005.png` beside the original, and a
  mod may bring its own PNGs. A mod's pictures may be in its archive.
- **WAV** (sounds and music): a RIFF WAVE file in PCM, 1 or 2 channels, 8 or 16 bits, its `fmt `
  chunk in the first 4 KB. Any other bytes the game would play as raw samples; that is never meant,
  so it is refused.
- **RO3** (models): at most 262144 bytes, and every count in the head, the points, the faces and
  the normals fitting inside the file ([Object files](Object-files)).

The sizes are the game's own limits (a texture is 256 x 256: a smaller picture fills its top left
corner). Films are not looked at when the mod is found; the player reads them when they play.

Not replaced:

- `var/` and `savedata/`: a mod that holds a file there is refused. These are the player's own.
- Files the game looks for by a wildcard (a list of the language files, the screenshot numbers): the
  game's own folder is searched, so a mod can replace a language file of the game's name but not add
  a language. The built-in texts of the pages this game adds are in the program, not in a file.

A sample (a gradient menu picture, a checker texture, a beep and a cube for a menu object, all made
by a script from nothing of the game's) is how the tests prove that the files are taken.

### A stage's sections

A stage's folder may hold a `sections.toml` and the look files (`<name>.look`) it names: the stage is then a course
of sections, each with its own sky, light, fog and weather (changing from one place to another) and its own time, shown in
the progress bar. The file and the looks are part of the stage's fingerprint, as its course is. The format is on
[Course sections](Course-sections); the [stage editor](Stage-editor#sections-look-and-weather-along-a-stage) makes them.

### A stage's manifest

`stages/<name>/stage.toml` names the stage and what it is driven as; the rest is optional and, left out, is the base stage's:

```toml
name = "Flat Test"                 # at most 28 plain ASCII characters
base = 41                          # one of the game's 36 stages
description = "A flat test road."  # the stage page's text: up to 400 characters, five lines of the page
length_m = 960                     # the page's length, in metres
surfaces = [100, 0, 0, 0]          # the page's road surface in per cent: tarmac, gravel, mud, snow (adding up to 100)
temperature = 12                   # the page's temperature, degrees Celsius
start = "16:20"                    # the time of day the stage starts at
```

`length_m` is from 100 to 500000, `temperature` from -40 to 60; a value outside, surfaces that do not add up to 100 or
a `start` that is not a time of day refuses the stage, naming the key. The stage page shows these in place of its
base stage's (its start and finish times follow `start`). The [stage editor](Stage-editor#stage-details) writes the file.

### A stage's own route map

A stage's folder may hold `map.sq`, the route map of the race in the game's packed map format (`SQSM`: a table of 128 x 128 tiles of 16 x 16 pixels,
only the tiles the route is near kept, then each kept tile's pixels as blue, green, red). While the stage is selected the game reads it as
`files/maps/map<NN>.sq` of its base stage, in place of the base stage's map (the in-race map is drawn from it; where the car is on it comes from the places the
course's route markers carry, so a map is right only for the course it was made for). The [stage editor](Stage-editor#the-road-line) writes one for a stage made around a road line;
the file is part of the stage's fingerprint like the course.

### A stage's own pictures

A stage's folder may hold pictures of its own: `tx0902.pcx`, `tx0904.pcx` ... `tx0988.pcx` (even numbers 902 to 988, the
four digits as shown). While the stage is selected the game reads `files/a/tx0902.pcx` and the like from the stage's folder (the numbers have no
picture in the game's own files), so the stage's [extended course](Course-files#the-extended-course-format) can name one of them in its
textures' kinds and list it in `PICS`. They are PCX files and checked like any other of a mod's; the [stage editor](Stage-editor#more-than-256-textures)
makes them from a PCX or PNG. They are part of the stage's fingerprint, as its course is.

## Rallies made of the game's stages

A mod adds a rally with a file `rallies/<id>.toml` (the id: lower-case letters, digits, `_` and `-`; a mod may have
many, listed in the order of their file names):

```toml
name = "Grand Tour"          # at most 28 characters, plain ASCII

[[stage]]                    # exactly six, in the order they are driven
course = 63                  # the number of the stage's files (level63): one of the game's 36
direction = "reverse"        # or "forward" (left out: forward); the game runs every stage both ways

[[stage]]
course = 22
# ... four more
```

A stage may instead be one a mod adds (`stages/<name>/`, made in the [Stage editor](Stage-editor#new-stages)):

```toml
[[stage]]
stage = "flat"               # a stage of this mod, or `othermod:flat` of another in force
direction = "forward"
```

A stage has either `course` or `stage`. A stage of a mod is driven as its base stage (`base` in its `stage.toml`):
its name, weather and pictures, and its map unless it has [a map of its own](#a-stages-own-route-map), are the base's (its description, length, road surfaces, temperature and start time are too, unless its [manifest](#a-stages-manifest) sets them), its course is the mod's (a course with more than 256 textures is in the [extended course format](Course-files#the-extended-course-format), the same file name). A mod whose rally names a
stage no mod in force has is refused whole, with the reason; the best times of a rally's stage are the rally's own,
as for the game's stages. A stage of a mod is part of the mod's fingerprint, and a replay made on one keeps its
content id (`mod:name`) in its own format's `STGE` section, with the file marked as modded so that a program that
does not know mods refuses it: played back, the stage's course is the mod's (a replay of a stage whose mod is not
switched on, but installed, is played with the set it was made with, as any replay is: the mod of the stage, and its edit lists, are in force for it and the player's own set comes back after; a replay of a stage of a mod that is not installed is refused, naming it).

### Rallies whose course a program builds

A rally may name a course builder of a mod in force; the race on it then drives the course that program builds from the
rally's six stages (see [Mod programs](Mod-programs#a-rally-whose-course-a-program-builds)):

```toml
name = "Wales joined"

[course]
program = "connected:course_builder"   # <mod>:<kind>; only a course builder builds a course

[course.args]                          # numbers or switches the program is given (none needed by most)
steps = 4

[course.rules]                         # how the race plays on the course; every rule is optional
damage = "@damage"                     # "stage" (the default), "third", "half", "full", or `@id`: a setting of the mod
tyres = "@tyres"                       # true, false (the default), or `@id`: a setting of the mod

[[stage]]
course = 41                            # the stages of the game's own, all driven one way
```

`[course.rules]` says how the car plays on a course of several stages (see [Course sections](Course-sections#a-course-of-several-stages)):
`damage` is `"stage"` (the car wears over the whole course as it would over one stage), `"third"` or `"half"` (every
step wears at that part of what it does in a stage) or `"full"` (every step wears as in a stage); `tyres` is whether the car's tyres change for each stage entered. A rule may name a setting of the
mod instead (`"@damage"`): the player's choice is read when the stage is chosen, the mod must declare the setting (a
choice whose choices are among `stage`, `third`, `half` and `full` for `damage`, a switch for `tyres`), and the rally is refused with the
reason when it does not. These settings change how the game plays, so they are kept with a replay or a saved game and
count in the mod's fingerprint.

The stages must be the game's own and all go the same way (`direction` the same in all six). The mod named must be in
force when the race starts; the build takes 10 to 40 seconds, with the loading bar showing the program's progress. The
rally appears in the stage choice as any rally of a mod does.

**One drive, one stage.** The six stages are what the program builds the course from, so the menus show the rally as
one drive: in the stage choice it has one stage ("stage 1/1", the rally's name in place of a stage's), in the arcade it
is a level of one race, fought from the back of the field up the whole field
(as the last of a level's six stages is). The arcade's clock is one for the whole drive: the first stage's start time,
each split's extension of the stage it is in, and for the road between two stages its length at the rate of the stage
before it (each stage grown by its own difficulty's percentage). The command line starts such a level with `--level 7` to
`12` (the mods' rallies, in the level screen's order).

The stage page says what the whole drive is, not what its first stage is: the **length** is the built course's (the
stages and the roads between them) once the course has been built in this run of the game, and the stages' own lengths
added up before that; the **time** is the stages' times with the roads' share (at the stages' pace) when the length is
the course's; the **road surface** shares are the stages', weighted by their lengths; the **description** is the
rally file's `description` (below), or a line naming the six stages; the **best time and top speed** rows are the
drive's own records, and say "none" until a drive has been recorded in that table. The weather and the map are the
first stage's (the map is the original stage's, with its two markers).

The rally file may have a `description` (a line or a few, up to 400 characters; the page wraps it into at most five lines
of 50 characters and ends a longer one with `..`), only for a rally with a `[course]`:

```toml
name = "Wales joined"
description = "Six Welsh stages joined into one long drive, with no service between them."
```

### Rallies of drives

A rally may instead have six `[[drive]]`s: each of the rally's six stages is then a course a program builds, from six of
the game's stages, so a rally of six built stages exists, listed in the menus as a rally of the game's is:

```toml
name = "Connected"

[[drive]]                              # exactly six, in the order the simulation drives them
name = "Isle of Man"                   # optional, at most 28 plain ASCII characters: the stage's name in the choice
description = "..."                    # optional, as a rally of one drive's

[drive.course]                         # as `[course]` above (a program, its arguments and rules)
program = "connected:course_builder"

[[drive.stage]]                        # six stages of the game, in the order driven: no `direction`
course = 21
```

The stage set decides the way each drive goes, as it does for the game's own rallies: forwards in the simulation,
backwards in the arcade (the cheat that turns the arcade's stages round turns the drives round too). The file lists the
drives once, in the simulation's order; the arcade and the second stage set list them the other way round (the last
drive is stage 1), as the game's own lists go through its rallies, and a drive keeps its records, map and pictures
wherever it is listed. The file has either
`[[drive]]`s or its own `[[stage]]`s (with `[course]` and `description`), not both, and a drive's stages are the game's
own. The menus list the stage by the first of its six stages (its record, its pictures and weather), with the drive's name
as its heading, its length, time and road surfaces (the six stages' own, or the built course's once it was built in this
run) and its own map: the stage page shows the course's map, the map tiles the program made for the whole course, as large as it can be in the room the game's own maps are drawn in (turned, in steps of five degrees up to a quarter turn either way, where a turn lets it be larger), shrunk with a Lanczos filter and lightly sharpened, its edge fading out into the page, with the start and finish markers where the course starts and ends. The page asks for the course when the stage is chosen: the kept build on disk is read, and a course with none is built there (a panel says "the route is being built, one moment..."; Escape stops it) and kept, so the race starts from it. Every stage keeps its own table of ten best times in each of the four sets, and the stage page's records,
the time trial and the single rally work as for any rally; the arcade has a level for each drive (below), each with
the one clock of a drive (see above). A race on a drive keeps the time it had at every place the course times, as a
rally of one drive does, for each stage (`[[rally.drive]]` with the stage's place, `stage = 2`, in version 3 of the
records file; versions 1 and 2 are still read). The progress bar of the race shows a part between every two places the
course times (the stage starts, splits and finishes), or one part a stage when the course times more than the bar's 64
parts.

**Records of a drive.** The rally keeps one set of the four tables of ten best times (and the two record holders and the
ten best arcade scores) for the whole drive, and with each best time of the time trial the stage time the drive had at
every place the course times (the starts, splits and finishes of its stages), in `var/rc2k_mods.toml` under `[rally.route]` and
`[[rally.route.drive]]` (version 2 of the file; version 1 is still read). The time trial compares the car at each place with
the ten best drives: the kept ones where there are any, ranked among the drives made for the course out of the stages' own
tables of times otherwise. A rally's kept records that do not fit it (it had six stages, or one, when they were kept) are
not used: its records are made up again. The times made up for a drive are the six stages' made-up times added up (a first stage's alone could never be beaten by a whole drive); the stage page shows "none" until a drive is recorded.

A stage keeps the original's name, description, map, weather and pictures (a rally of one drive: see above). The file is one of the mod's data files,
so it is part of the mod's fingerprint, and a file that is not a rally the game can run (a course that is not one of
the 36, a direction that is neither, not six stages, a name too long or not ASCII, a `description` on a rally without a `[course]` or too long) refuses its mod, naming the file
and the reason. The rally's content id is `<mod id>:<id>`.

Where it shows: in the stage choice of a single rally and of the time trial, after the game's six rallies (the same
in both stage sets; the stage panel's "stage 3/6" is the original stage's own number in its rally). The stage page's
direction for each stage is the rally's, not the set's (but for a rally of drives, below, which goes the set's way). The championship is the game's own: it does not list mod
rallies.

**In the arcade**: the level choice has an object for each of the first six levels the rallies of the mods in force make, after the
game's six (the numbers 1 to 6 again, the level's name under them). A rally makes one level, named as the rally; a rally of
drives makes a level of each of its drives, named "<rally> <n>" ("Connected 1" to "Connected 6"), n counting in the arcade's
order (the last drive of the rally's file is 1) and each level one stage, the whole drive, driven backwards on its joined
course. Such a level is open from the start, sets no "level won" mark and gives no secret car; its stages are played in the order and direction the rally has (the cheat that
turns the arcade's stages round turns them round too), and winning or losing it ends the event, as the game's last
level does (a lost one can be retried first). Its rivals and start shares are those of the game's arcade level of the
rally its first stage is in. Its ten best arcade scores are kept, with the rally's stage times, in `var/rc2k_mods.toml`
(see below); the stage times are the rally's own, shared with the single rally and the time trial. The file keeps the
scores of a rally's first level only: the other levels of a rally of drives start each run with made-up scores. More than six
levels are in the stage choice but not in the arcade.

Records: `var/rc2k_mods.toml` keeps, for each rally, the ten best times of each stage in the four tables the stage
pages and races use, and the stage's two record holders, and the ten best arcade scores (`scores`, a file without them
makes them up), under the content id and the mod's fingerprint. A rally of a
mod with other behaviour files starts with fresh made-up records, as the game does at first; the old ones are
replaced when the new are saved, and the game's own `hst.dat` and options are never touched. The file is written
with the game's other records and kept with the web build's saves.

## Records while mods change play

(A stage a mod adds, `stages/<name>/`, does not change how the game's own stages play: a mod that has only stages and
rallies leaves the game's records in use.)

A mod changes how the game's own stages and cars play when it has a car patch, a new car, or any file of the kinds
that decide play (courses, scenery and car models, data files) other than its rally files. While such mods are in
force, nothing is written into the game's own record files (`var/hst.dat` and the record tables of the options): the
best times, scores, championship rally times and record holders of the stages are the set's own, kept in
`var/rc2k_mods.toml` (one `[[game]]` for each set: the mods in force that change play, in order, with their
fingerprints) and shown in place of the game's. The file's tables of bytes are text of the form `z:` and base 64 of
the deflated bytes (or `b:` and base 64 of the bytes, when deflating would not make them shorter): one set of the game's
records is some 260 KB, which as hexadecimal digits (the first form of the file, still read) made the file over 500 KB
for each set; a text file in one piece is written in one go, so a binary file beside it, which could be left half
written, was not chosen. A set that was never played starts with made-up records, as the game's
did at its first run; a mod with other behaviour files is another set. The game's own records come back, as they were,
when the set is empty. A mod's rally keeps its records under its own fingerprint mixed with those of the other mods
in force that change play. Codes of the save-code page carry the game's own records. A mod that only adds rallies or
changes looks and sounds leaves the game's records in use. The table of a time keeps the car that set it, a new car
included; its picture is its model's.

## Mods in a network game

A network game is played with **the host's mods that change play** (the mods in force on the host with files or settings of
the kinds that decide play, and the mods they need), in the host's order and with the values of their play settings. Mods of
looks only (pictures, sounds, texts) stay each player's own and are never sent. At the join, host and client compare:

- A mod the client has with the same behaviour files (the same fingerprint, any version) is switched in for the session.
- A mod the client lacks, or has with other behaviour files, is **sent by the host if the player agrees**: a notice names
  each mod with its version and size, and asks. Refusing is not joining, with the reason. What arrives is kept in
  `mods/.received/<host>/<id>/` (the host's folder is named from its address), apart from the player's own mods, which are
  never touched; it is checked like any mod (it must be accepted, and its fingerprint must be the one the host offered), and
  it stands in the place of the player's mod of the same id for the session only. A mod received once is not sent again
  while the host's files are the same. The folders of the eight hosts used last are kept.
- The player's own other mods that change play are switched off for the session, and the player's own set (list, order and
  values) comes back when the session ends, however it ends.

**The stage of a mod** the host chooses in the lobby is the course every machine races: the host tells its content id as well as the
stage's number (its base stage's), and each machine puts the mod's course, edit lists and sections in force for the race and takes them away
after it, so the next race of a stage of the game is the game's. A machine that has not the host's version of a mod is refused or sent it as
above; a machine of an older version of the game is refused at the join, with the reason.

The lobby shows the session's mods ("mods: a, b", or "no mods") above the players' table. The cars the session's mods add are in the
network car choice, and a mod's rallies come only from the session's set: what a machine can pick is the session's.

Limits, which hold whatever a host says: at most 16 mods, 32 MB and 2048 files for a mod and 96 MB in all from one host in one
joining; a mod over them is not sent and a machine that lacks it cannot join (the notice says so). A mod is sent in pieces of
32 KB, only after the player agreed and only the mods the host offered; pieces that are out of order, past the size announced or
for a mod not asked for end the transfer. A file's name is checked as a mod's file names are (no `..`, no drive, no `\`, no
hidden file, nothing of the player's `var` or `savedata`), and nothing is written outside the host's folder. The host sends to
two machines at a time and reads the mod's files when asked.

## Cars

A mod's `cars/<NN>.toml` changes figures of one of the game's cars (power, grip, gears, lights, mud), and a `cars/<id>.toml`
adds a car made from one of the game's (its name, its figures): [Car files](Car-files). Both change play, so they are part
of the fingerprint. A mod's new cars are up to 14 in all, with the rallies' limit of 256 as the texts' room.

## Why a mod is refused

A refused mod is switched off whole; none of its files is looked at. The reasons are in words: the
manifest cannot be read or is wrong (an unknown or reserved key, a bad id or version, a bad `game` or `depends`, a folder named
other than the id), it needs a newer program than this one (`game`), a stage whose course names a picture of its own that
its folder does not hold, the mod holds no files or more than 2048 files or 32 MB (a mod in `mods` as one added by the page), a text file over its size (64 KB for `mod.toml`, 1 MB for the other text files of a mod), more `depends`, `programs` or `files_if` than a manifest may list, a folder and an archive of one name, a file name the game cannot ask for (non-ASCII letters,
`: * ? " < > |`, `..`, a Windows device name such as `con`, `nul`, `aux`, `prn`, `com1` to `com9` or `lpt1` to `lpt9`, with or without an extension; a mod's id may not be one either), two files that differ only in case, a name too long for the game's path buffer
once the mod's folder is in front of it, a link in the folder, a file that cannot be read, a picture, sound
or model the game could not use (the file is named, see the checks above). Names that
begin with a dot, `Thumbs.db` and `desktop.ini` are not looked at.

## Names of content and fingerprints

Content of the original game keeps its numbers. Content a mod makes (later steps) is named
`modid:name`, the mod's id and a name inside the mod, both written with the same letters as an id
(a name up to 48 characters). Replays and saved games of later versions will name content this way,
not by a slot.

A mod's **fingerprint** is a 64-bit hash of the files that decide how the game plays: its courses,
the models of cars (the parts' sizes decide how they fall off), the models of the scenery (their
points are what a car hits) and every data file that is not known to be a look. Pictures, sounds, music,
films, the menus' models, maps and language files are looks and do not count, so a different texture does not spoil a replay of a race. The hash is of the files'
names (in lower case, `/`) and bytes, in the order of the names, so the order a folder is read in
does not matter and it is the same on every system. The Console tab of the debug window shows it.

## Replays and saved games made with mods

A replay or a saved game made with mods keeps them: each mod in force with its id, version, the fingerprint of its
behaviour files and the areas it has files in (nothing is kept of a race made with no mod, so those files are as
ever), and, for a mod with settings that change play, their values as text after the records (`<mod id> <setting>=<value>`
lines; a file without any is as it was). A mod that **changes play** is one with files in the courses, car models, scenery
models or data files, or with a setting that changes play; a **looks only** mod has pictures, sounds, tunes, films, menu
models, maps or language files.

- A replay or a saved game is played with **exactly its own mods**: the mods it was made with are switched in for it
  (even if they are off) and the player's other mods are switched out, in the order the replay has; afterwards the
  player's own list is back. A replay is watched with the menus as they are (only the files of the race change);
  a saved game's championship switches the menus too. It is refused, with the mod named, only when a mod that changes
  play is not installed or its behaviour files differ (by fingerprint; another version with the same files is the
  same). A mod of looks only that is not installed is simply left out. The values of a mod's settings that change play
  are the replay's own while it is played, whatever the player chose; a value the installed mod does not allow refuses it
  with the mod and setting named. The checker lists them: `set to blue = true for the replay`.
- What a mod's stages and edit lists make is part of the set too: a replay made on a stage of a mod, or on a stage that
  a mod's edit list changed, is played with that mod in force even if the player's list has it off or has another mod
  that edits the same stage (the other is switched out for the replay), and the mod's stages and lists are the player's
  own again afterwards. A mod whose edit lists clash with an earlier mod's, or whose rally names a stage no mod in force
  has, is left out of the set with the reason on its row, and comes back when the mod before it is switched off.
- A mod saved into by the [stage editor](Stage-editor) (an edit list, or a stage of its own) is read again when the editor
  is closed: the saved stage is in the stage choice and can be raced from its rally at once.
- A replay of a race with a mod that changes play has the version `0x00020001`, so an older program refuses it; it is
  never written in the original's format. A saved game with one is written in the own format only.
- A race in a rally a mod adds also keeps the rally's content id (`mod:rally`), shown by the checker.
- The viewer's **mods** button opens the replay checker: "Unmodified", or each mod, its version, looks or play (and
  which areas), whether this install has the same (installed, on or off), the rally of a mod it was made in, and what
  is missing or different.

See [Replay files](Replay-files) and [Saved games](Saved-games) for the bytes.

## The debug window's Console tab

The tab lists each mod with its state, what it holds, its fingerprint and, for a refused one, the
reason; under it are the last 400 lines of the program's log (`rc2k.log`), where the load is
written too.

Code: `rc2k_core/src/mods/` (the rules, `record.rs` what replays and saves keep and the check, `looks.rs` the checks of pictures, sounds and models, `zip.rs` the archive reader on `miniz_oxide`: no new library, so it builds on every platform including the web), `src/mods/` (reading the folders and archives), `src/files/resolve_path.rs`
and `rc2k_core/src/files/paths.rs` (the overlay), `src/menu/advanced_items.rs`,
`src/screens/advanced_page.rs` (the page), `src/debug/console.rs`.
