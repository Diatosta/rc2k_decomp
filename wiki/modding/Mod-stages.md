# Stages of a mod

*Category: [Modding](Modding)*

A mod can add whole **stages** (a folder `stages/<id>/`) and can **edit the game's own stages** (an edit list under
`srclvls/`). This page is the reference of the files of both: what each file is, every key, every limit and the
words the game uses to refuse a wrong one. The editor that writes most of them is the [stage editor](Stage-editor);
every file here can also be written by hand. The sample mod `mods/sample_track` has one small stage.

## The two kinds of stage content

| Kind | Where |
| --- | --- |
| A stage of the mod: a new course driven as one of the game's 36 stages (its base) | `stages/<id>/` |
| An edit of a game stage: faces deleted, points moved, faces added | `srclvls/level<NN>/cdat00c.edit.toml` |
| Sections for a game stage | `srclvls/level<NN>/sections.toml`, `<name>.look` |
| The editor's lines of a stage of the mod | `stage_lines/<id>/lines.base`, `lines.toml`, `lines.laid` |

`<NN>` is the game stage's course number in two digits (`21` .. `26`, `31` .. `36`, `41` .. `46`, `51` .. `56`,
`61` .. `66`, `71` .. `76`). All of these files belong to the mod's data files, so they are part of its fingerprint: a
replay or a saved game made on the stage plays back only with the same files ([Mods in play](Mods-in-play)). A replay of
a race on another stage does not keep the mod for these files: changing them leaves that replay playable.

## The stage folder

```text
mods/my_stages/
  mod.toml
  stages/
    flat/
      stage.toml        needed
      cdat00c           needed: the course
      localdat          optional: the stage's settings over the base stage's
      map.sq            optional: the stage's own route map
      menu.png          optional: the stage's own picture for the stage page
      sections.toml     optional: the stage cut into sections
      pacenotes.toml    optional: the co-driver's calls
      night.look        optional: a section's look (any number, any names)
      tx0902.pcx        optional: the stage's own pictures (even numbers 0902 .. 0988)
```

The folder's name is the stage's **id**. It is 1 to 48 characters of lower-case letters, digits, `_` and `-`
(the same rule as any content name inside a mod). The game names the stage `my_stages:flat` (the mod's id, a colon,
the id); a rally of the mod names it as `stage = "flat"`, a rally of another mod as `stage = "my_stages:flat"`
([Rallies and cars of a mod](Mod-rallies-and-cars)). The editor lists it as `Flat Test (my_stages)`: the stage's `name`, then the mod's id.

The stage is **driven as its base stage**: its texts, route map (unless it has its own `map.sq`), pictures,
settings (`localdat`: textures, objects, light, fog and sky) and class times are the base stage's. Only the course
is the stage's own, and what the files below lay over the base.

The **co-driver's calls** are not the base stage's: they are the stage's `pacenotes.toml` ([Pace notes](#pace-notes)),
and for a direction that file does not list (or with no file) the calls the course's own route markers hold (each
checkpoint's eight pace-note slots, [Course files](Course-files#checkpoints-the-route)), whichever stage it is driven as.
So a stage made from a road line (New stage, the Lines tool's road) with no `pacenotes.toml` has none and the co-driver is
silent but for the count-down; a copy of a game stage ("New stage of a mod from this one", or a game's `cdat00c` copied
by hand) keeps the calls its markers hold, which are right as long as the road under them is not moved.

### What a stage folder may hold

| File | Needed | What it is |
| --- | --- | --- |
| `stage.toml` | yes | The stage's name, base and page details. |
| `cdat00c` | yes | The course, in the game's own file format. |
| `localdat` | no | Settings laid over the base stage's. |
| `map.sq` | no | The stage's own route map. |
| `menu.png` | no | The stage's own picture for the stage page. |
| `sections.toml` | no | The sections. |
| `pacenotes.toml` | no | The co-driver's calls ([Pace notes](#pace-notes)). |
| `<name>.look` | no | A look a section names. |
| `tx0902.pcx` .. `tx0988.pcx` | no | The stage's own pictures. |

Any other file inside `stages/<id>/` refuses the whole mod. The words:

- A file that is none of the above:
  ``stages/x/y.txt is not a file of a stage (a stage has stage.toml, cdat00c, localdat, map.sq, menu.png, sections.toml, pacenotes.toml, looks `name.look` and pictures tx0902.pcx, tx0904.pcx ... tx0988.pcx)``
- A file directly in `stages/`:
  `stages/y.txt is not inside a stage's folder (stages/<name>/...)`
- The folder has no manifest:
  `the stage flat has no stage.toml`
- The folder has no course:
  `the stage flat has no cdat00c`

## `stage.toml`

The keys `name` and `base` are needed; the others are optional and, left out, are the base stage's. An unknown key
refuses the stage (TOML's own words, for example `unknown field ...`), as does a missing needed key
(`missing field ...`). Every refusal begins with the file: `stages/flat/stage.toml: `.

| Key | Type | Range | Meaning |
| --- | --- | --- | --- |
| `name` | text | 1 to 28 characters, plain ASCII, no control characters | What the stage is called: the stage choice and the stage page's heading ("es 1/1: Flat Test"), the itinerary, the results, the best times and records pages and a launch's `--stage "Flat Test"` ([Running and options](Running-and-options)) all use it, not the base stage's name. Two stages (a game's and a mod's, or two mods') with one name make `--stage` refuse by name, listing their numbers, and `--stage 7-1` (rally and stage) picks one. |
| `base` | number | one of the 36 course numbers above | The game stage it is driven as. |
| `description` | text | 0 to 400 characters; `\n` is a line break | The stage page's text. Left out, the base stage's text; `""` (empty) shows no text, which is how the editor starts a new stage. |
| `length_m` | number | 100 to 500000 | The page's length, in metres (the page shows the player's units). Left out, it is the stage's own route, measured from the start line to the finish (the figure the editor's "Use the route's length" gives), never the base stage's; a stage whose course has no timed route, or that a program builds, has the base's. Everything that follows the length follows it: the page's extension, the fitted class times, the total, the rivals' times and the arcade's clock. |
| `surfaces` | four numbers | each 0 to 100, adding up to 100 | Per cent of tarmac, gravel, mud and snow. Left out, the page shows the shares of the stage's own route (below), not the base stage's. |
| `temperature` | number | -40 to 60 | The page's temperature, degrees Celsius. |
| `start` | text | `"H:MM"`, hours 0-23, minutes 0-59 | The time of day it starts at (the page's times follow). |
| `duration` | text or number | `"H:MM"`, or whole minutes; 1 minute to under 24 hours | The page's **total** time, and the finish time is the start plus it. A total past 99 minutes shows right (`"2:00"` is 2:00, and the finish is the start plus 2 hours). Left out, it is made from the stage's class times (below), not the base stage's. |

<!-- example: stage mod=my_stages id=flat -->

```toml
name = "Flat Test"
base = 41
description = "A flat test road.\nTwo lines."
length_m = 960
surfaces = [90, 10, 0, 0]
temperature = 12
start = "16:20"
duration = "0:25"
```

**The total time.** The game's own stages' totals are a fixed table (14 minutes for a stage whose slowest class takes 9 minutes 18 seconds); a stage of a mod has no table entry, so unless it sets `duration` the page's total is made the way the game's follow their class times: the slowest of the stage's four class times (`[times]`, or the base stage's fitted to `length_m`) times one and a half, to the nearest minute (at least one). A 10 km stage with class times of 14 minutes at the slowest shows a total of 0:21, and its finish is the start plus that.

**The road's surfaces.** Unless `surfaces` is set, the page shows the share of the stage's route on each surface, worked out from the faces the route is driven on: each stretch between two route markers, from the start line to the finish, lies on the face the first marker names, and the face's texture has a surface in each of its four cells (each counts a quarter). Tarmac is tarmac; gravel, dust, rough ground and cattle grids are gravel; mud is mud; snow, thick snow, snow gravel and ice are snow; water, grass and no surface count for nothing. The shares are rounded to whole per cents that add up to 100 (the largest remainders take the extra cents). A stage with no route on a road surface, or whose course a program builds, shows the base stage's. The stage editor's Stage details shows the figures and a **Fill from the road** button that writes them into `stage.toml`.

### The computer drivers' times (`[times]`)

A stage is driven as its base stage, and the computer drivers' times are the base stage's **fitted to the stage's
length and road**: each of the base's four class times (the pace of each class: A8, A7, A6, A5) is multiplied by
`length_m` over the base's length, and then by how much slower a metre of the stage's route is for that class than a
metre of the base's. That second figure comes from the route's shape: a car of the class is given a speed at each point
of the route (no more than the class's top speed, no more than a bend's radius lets it take, gained from a standing start
and out of each bend, shed before each bend), and the time that speed takes over a kilometre of the route is set against
the same over the base stage's route (the game's 36 stages' figures are built in). A stage as twisty as its base is as
fast a metre; one with more hairpins is slower; a straighter one is faster. The base's own times carry what the shape
does not tell: the surface, the climbs. (Without a route in a file, as a stage a program builds, the length alone.)
The class times make the stage's ten made-up best times (the lists of the single rally and the time trial: the first class time
plus a slack of 4 minutes that is scaled by the length the same way) and are the computer drivers' stage times where a championship uses them. A stage that sets no `length_m` is as long as its route, so its times are fitted to that. The optional table `[times]` sets them by hand: the rivals by timed place, whose first ten rows make the stage's ten best
times (the finish time of a row and, in a time trial, the car's time against it at each timed place). **All times are in
hundredths of a second** (a car's stage time: a 1657 m stage takes about 5400), each 100 to 8640000, and a row of times rises from
one timed place to the next. The stage editor's "Time the stage" fills the whole table from runs of the game's own
computer driver ([below](#what-the-stage-editor-timed-measured)).

| Key | Value | Meaning |
| --- | --- | --- |
| `class` | four times | The class times, in place of the base's fitted; they rise from the fastest class to the slowest (an equal or falling pair is refused). |
| `fastest` | 1 to 15 times | The fastest rival's time at each timed place of the stage, the splits in order and the finish last. The other 89 rivals follow it. |
| `gap` | 0 to 60000 | The step between two rivals next to each other, after `fastest` (not without it). Blank: a twelfth of the finish time, the proportion of the game's own rivals (12000 and a step of 1000). |
| `[[times.rival]]` | `rival` (0 to 89) and `at` (one time for each timed place) | One rival's own times, laid over the ones `fastest` and `gap` make. A rival is set once, and its finish may not be before the finish of the rival above it (the rivals finish in order: a row set by hand that passes the next rival's finish refuses the stage). |

The per-place rows (`fastest`, `gap`, `[[times.rival]]`) are counted from the start, so they are laid only in the tables of a stage driven the way its road was built (forward); where a rally or the arcade drives the stage the other way round, the stage page and the rivals use the class times' fitted ones, as the stage page of a stage with no `[times]` does.

With `fastest`, the rivals' rows are the table's, at the fastest class's (A8's) pace, and they make the stage's ten best times
instead of the made-up ones (a drive's last time is its best time, the others its time at each timed place). A time trial
compares a car's time at a split with the best drives of its own car class only, so the ten are drives of every class:
drives 1 to 10 are of the classes A8, A7, A6, A5, A8, A7, A6, A5, A8, A7, each in a car of its class (one of the game's
drivers of that class), and the n-th drive of a class drives as the table's n-th rival does at that class's pace (its
row's times scaled by the class's time over the first class's); the ten are then listed by their finishes. So in an A7
car you meet the A7 drives, the fastest of them at the A7 class time. The times are for the timed places
the course has (its splits and its finish): times made for another number of places are left out when the mod is read
(below), and the editor's save refuses them. A row of rival times without `fastest` is refused. The stage editor's "Stage details" window shows and edits all of these.
A stage's best times are kept once made (in `var/mods/records.toml`): a list made before the stage's times changed keeps
its drives until a file of the mod's stages changes (its course, its `stage.toml`: timing it again is such a change).

<!-- example: stage mod=my_stages id=timed -->

```toml
name = "Timed Test"
base = 41
length_m = 1657

[times]
class = [4727, 5100, 5300, 5500]
fastest = [1500, 3100, 4727]
gap = 20

[[times.rival]]
rival = 12
at = [1700, 3500, 5200]
```

- A time out of range: `` `[times]`: `class`, class 1 is 1: a time is 100 to 8640000 (hundredths of a second) ``
- Times that do not rise: `` `[times]`: `fastest`: time 2 (400) is not after time 1 (500): the times rise along the stage ``
- A row with no time or more than 15: `` `[times]`: `fastest` has 0 times: one for each timed place of the stage, 1 to 15 (the splits and the finish) ``
- `gap` without `fastest`: `` `[times]`: `gap` is the step after `fastest`, which is not there ``
- A rival past the 90, or set twice, or a row of another length than the others.
- A rival whose finish is before the one above it (checked against the stage's course): `[times]: rival 3's finish (4787) is before rival 2's (6000): the rivals' finishes rise from the fastest rival to the slowest, so move or change the rows set by hand`
- A course whose timed places lie at one point (a leg of no length) is refused.

**Times made for other splits are left out, not refused.** The rows by timed place (`fastest` with `gap` and the
`[[times.rival]]` rows), the arcade clock (`[arcade]`) and the measured runs (`[measured]`) are each made for the
splits the course had then. When the mod is read and one of them is for another number of timed places than the course
has now (the splits were changed after the stage was timed), that one is left out: the stage is raced with its fitted
times there, as a stage that sets none, the mod stays on, and the player is told by a notice naming the mod; the mod's
page in the mods menu and the log give the file and the reason:
`` my_mod left out: stages/my-stage/stage.toml: the rivals' times (`fastest`, `gap`, `[[times.rival]]`), the measured runs (`[measured]`) left out: they are for 14 timed places and the stage has 6 (the splits changed); the stage has its fitted times instead: time the stage again (Stage details) ``.
The class times stay (they are for the whole stage). The stage editor does not write such a stage: its save leaves
them out itself ([Stage details](Stage-editor-stages#stage-details)). A table that is wrong whatever the splits (times
that do not rise, a rival's finish before the one above it) still refuses the mod.

### What the stage editor timed (`[measured]`)

The stage editor's "Time the stage" (Stage details) drives the stage with the game's own computer driver: once in a
car of each of the four classes as a single rally drives it, and once as the arcade drives it (in an A8 car). It keeps
what each run took, so the runs are not made again.

A run in which the driver did not drive every stretch (it got stuck for good, or took one stretch far longer than its
pace elsewhere) is made again in the class's next car:

| Class | Cars, in order |
| --- | --- |
| A8 | Seat Cordoba WRC, Subaru Impreza WRC, Mitsubishi Lancer Evo V |
| A7 | Renault Mégane, Skoda Octavia, Vauxhall Astra |
| A6 | Peugeot 106 Maxi, Skoda Felicia, Citroën Saxo |
| A5 | Nissan Micra Maxi, Ford Puma |

What the editor does when a class's run comes out slower than the next class's:
[Time the stage](Stage-editor-stages#time-the-stage).

The table is written by the editor; the game reads it only to check it, and a stage works the same without it. `arcade`
is needed, and `class` and `cars` have four entries each.

| Key | Value | Meaning |
| --- | --- | --- |
| `class` | four rows of 1 to 15 times (hundredths of a second), each rising | Each class's run (A8 first): the driver's stage time at each split and the finish, as a single rally drives the stage. |
| `cars` | four numbers, one for each `class` row | The car each class's run was made in: its place in the class's list above, from 0. |
| `arcade` | as many times as a `class` row | The same as the arcade drives the stage (in an A8 car). |

<!-- example: stage mod=my_stages id=measured -->

```toml
name = "Measured Test"
base = 21

[measured]
class = [[1500, 3100, 5400], [1600, 3300, 5700], [1700, 3500, 6000], [1800, 3700, 6300]]
cars = [0, 1, 0, 0]
arcade = [1480, 3050, 5300]
```

- `arcade` of another length than the runs: `` `[measured]`: `class`, run 1 has 3 times and `arcade` 2: both are for the same splits and finish ``
- Runs for some classes only: `` `[measured]`: `class` has 2 runs: one for each of the 4 classes ``
- A car past the class's list: `` `[measured]`: `cars`, the A5 class's car 2 is not one of its 2 (0 to 1) ``

### The arcade clock (`[arcade]`)

The arcade gives a stage a start time and, at each split, more time: the stage's own line of numbers in the game's cars data text (the start time, then the extension each split gives, in seconds; the difficulty adds its percentage to the start time). A game stage's line fits its own length and splits, so a stage of a mod, driven as its base, would be given a clock that fits neither its length nor its number of splits. Unless the stage says otherwise its numbers are made from its route: the base stage's seconds a metre (its whole line over its length) laid over each **leg** of the stage (the start line to the first split, each split to the next, the last split to the finish line), each rounded and kept to 1 to 999. The optional table `[arcade]` sets them by hand:

| Key | Value | Meaning |
| --- | --- | --- |
| `start` | 1 to 999, needed | Seconds for the first leg, before the difficulty's share. |
| `extensions` | up to 14 numbers, each 1 to 999; may be left out | The seconds each split gives for the way on from it: one for each split (none for a stage with no split). |

<!-- example: stage mod=my_stages id=clocked -->

```toml
name = "Clocked Test"
base = 21
length_m = 1578

[arcade]
start = 70
extensions = [45, 60]
```

This stage has two splits (four timed places: the start line, the two splits and the finish line).

- **When the mod is read** the numbers' count is checked against the splits the stage's course has. A clock made for
  other splits is left out, as the rows by timed place are (above), and the stage has its base's pace over its own
  legs.
- **When the editor saves, and when an arcade race starts**, a clock that does not fit is refused, naming the numbers
  and the splits: `[arcade]: the arcade clock gives 2 extension(s) but the stage has 3 split(s): give the start time
  and one extension for each split`.
- Only the arcade reads the clock; the game's own stages are unchanged.
- A rally's arcade level may scale whatever clock its stages have (`clock` in the rally's `[arcade]`,
  [Rallies and cars](Mod-rallies-and-cars#arcade-the-rivals-and-the-clock-of-the-arcade-level)).
- The stage editor's Stage details window shows and sets it ([Stage editor](Stage-editor-stages#stage-details)).

- A number out of range: `` `[arcade]`: `start` is 0: a time is 1 to 999 seconds ``
- More than 14 extensions: `` `[arcade]`: `extensions` has 15 numbers: a stage has at most 14 splits ``

The words of the refusals:

- The folder's name is not an id (also: `a content name cannot be empty`, `a content name is at most 48 characters`):
  `` the stage's name: ids and names hold only lower-case letters, digits, `_` and `-` ``
- `name` is blank:
  `` `name` is empty ``
- `name` is too long:
  `` `name` is longer than 28 characters ``
- A non-ASCII or control character:
  `` `name` holds a character the game's menus cannot draw (plain ASCII only) ``
- `base` is not a course number:
  `` `base` 40 is not one of the game's 36 stages ``
- A long description:
  `` `description` is longer than 400 characters ``
- A control character other than the line break:
  `` `description` holds a control character ``
- `length_m` out of range:
  `` `length_m` is 50: a stage is between 100 and 500000 metres long ``
- Shares that do not add up to 100 (or one over 100):
  `` `surfaces` (tarmac, gravel, mud, snow, per cent) add up to 90, not 100 ``
- `temperature` out of range:
  `` `temperature` is 80: between -40 and 60 degrees Celsius ``
- `start` is not a time of day:
  `` `start`: "25:00" is not a time of day (hours:minutes, like 16:20) ``
- `duration` is not a time, or is out of range:
  `` `duration`: 0:00 is 0 minutes: a stage's total is 1 to 1439 minutes ``

## `cdat00c`: the course

`stages/<id>/cdat00c` is the stage's course. It is the game's own course format
([Course files](Course-files#checkpoints-the-route)), or, when the stage needs more than 256 textures (up to 1024), the
[extended course format](Course-files#the-extended-course-format); the two are told apart by the file's first four
bytes. The stage editor writes the plain format unless something in the stage needs the extended one: a texture numbered
256 or more, an object slot or a picture the stage sets, a face with picture corners of its own. The Format line under
Save says which and why ([What is saved](Stage-editor-objects-and-pictures#what-is-saved)).

A course is refused (the whole mod is, naming the file) when it is not one the game can run:

- The file is over 67 108 864 bytes (64 MB, the room for a mod's course; the game's own stages have 15 MB, and a
  mod's course past that is held whole in memory, as a course a mod's program builds is):
  `stages/flat/cdat00c: the course is N bytes, more than the 67108864 the game has room for`
- The file cannot be read as a course:
  `stages/flat/cdat00c: not a course file: ...`
- No faces, or too many:
  `stages/flat/cdat00c: the course has N faces, the game takes 1 to 524287`
- Faces, but none of them drawn:
  `stages/flat/cdat00c: the course has only markers, no drawn face (a triangle or quad): there is no ground to race on`
- A route with no first checkpoint or fewer than two (also for `backwards`):
  `stages/flat/cdat00c: the route forwards has N checkpoint(s); it needs a first one (marked 1) and a chain of at least two`
- A route longer than 24 576 checkpoints:
  `stages/flat/cdat00c: the route forwards has N checkpoints, more than the game's 24576`
- A route with no timed place:
  `stages/flat/cdat00c: the route forwards has no timed place (start or finish)`
- A face names a texture past the first 256 that the course's own table does not list:
  `stages/flat/cdat00c: face N uses ...`
- The course lists one of the stage's own pictures that the folder lacks:
  `stages/flat/cdat00c: the course names the stage's own picture 902, but the stage's folder has no tx0902.pcx`

Each of the two routes (forwards, marker `0x3E`, and backwards, `0x3D`) needs a first checkpoint (byte `0x26` of the
marker is 1), a chain of at least two and at most 24 576, and a timed place (byte `0x26` is 2) on it. The first 256
textures of a face's table are the base stage's (`localdat`); textures past 255 must be listed in the extended
course's `TKND`.

## `localdat`: the settings

`stages/<id>/localdat` is optional. It is the stage's settings file (8300 bytes: textures, objects, light, fog, sky;
[the layout](Course-files#the-stages-settings-localdat)) and is laid over the base stage's, field by field: a file
shorter than 8300 bytes sets only the fields it reaches. The stage editor does not write one; a section's look file
(`.look`) is a copy of the same layout.

## `map.sq`: the route map

`stages/<id>/map.sq` is optional: the route map the race and the overview draw, in the game's packed map format
(`SQSM`: 128 x 128 tiles of 16 x 16 pixels, only the tiles the route is near kept, each tile's pixels as blue,
green, red; [the layout](Map-files)). While the stage is selected the game reads it in place of the base stage's map.
Where the car is on the map comes from the places the course's route markers carry, so a map is right only for the
course it was made for. A file the game cannot read shows no map. The stage editor writes one for a stage made around
a road line, and "Make the map" in its Stage details window draws it fuller: coloured land (grass, rough ground, gravel, snow and so on as the game's minimaps colour them), contour lines from the stage's heights, the water of the stage's faces, the side roads yellow with a black casing, and the route red with a yellow glow, as the game's own maps draw theirs ([Stage editor](Stage-editor-stages#the-stages-map)).

## `menu.png`: the stage's picture on the stage page

`stages/<id>/menu.png` is optional: a PNG of exactly 401 x 502 pixels with alpha. The stage page (where the stage is
chosen) lays it over its picture of the country, at the top left where the game's own stage maps go, in place of the
base stage's map; a pixel is mixed in by its alpha, so the picture's edge can fade into the page. Without the file the
page shows the base stage's picture. A file that is not such a PNG is left out (the page shows the
base's) and the reason is in `rc2k.log`. The two flags that mark the stage's start and finish on the page are put where a text chunk of the PNG named `rc2k-markers` says (four whole numbers, `x y x y`: the top left corner of each flag's picture, in the picture's pixels); a file without the chunk gets the base stage's flags. The game never makes the file by itself: the stage editor's "Make the map" button draws it from the stage (the same map as the minimap, fitted to the page) and writes it, after showing it and, when the stage already has one, asking.

## The stage's own pictures

`stages/<id>/tx0902.pcx`, `tx0904.pcx` .. `tx0988.pcx`: the picture numbers 902 to 988, even numbers only, four digits
in the name. While the stage is selected the game reads `files/a/tx0902.pcx` and the like from the stage's folder (the
game's own files have no picture with these numbers), so the stage's course can name one of them in a texture's kind
and list it in `PICS` ([Course files](Course-files#the-extended-course-format)). They are PCX files, checked like any
other picture of a mod ([Replacement textures](Replacement-textures)). The stage editor makes them from a PCX or PNG
file ([More than 256 textures](Stage-editor-objects-and-pictures#more-than-256-textures)). A picture the course names and the folder lacks
refuses the mod (see the table above).

## Sections

`stages/<id>/sections.toml` cuts the stage into sections with their own looks and weather; the format, every key and
what the game does with it are on [Course sections](Course-sections). The look files are plain copies of `localdat`;
a look's file name is 1 to 24 characters of lower-case letters, digits, `_` and `-`, then `.look`. A stage with no
`sections.toml` is one section. A complete pair of files (a second file `night.look` of 8300 bytes goes beside it):

<!-- example: sections id=flat -->

```toml
[[section]]
name = "Coast"
start = 0

[[section]]
name = "Mountain"
start = 70
look = "night.look"
sky = 2
blend = [40, 70]
```

The file and each look it names are checked when the mod is read: a file that is not right, a look that is missing or
not 8300 bytes, refuses the whole mod, naming the file. A mod that edits a stage of the game keeps its sections beside
the edit list: `srclvls/level<NN>/sections.toml` and `srclvls/level<NN>/<name>.look`, with the same rules.

## Pace notes

`stages/<id>/pacenotes.toml` gives the stage its co-driver's calls ("100, left 3 into right 2 over crest"). Each call is
written by name, at its place along the route; the game puts them on the route's markers when the stage loads and then
calls them exactly as it calls its own stages': it groups the notes that follow closely, joins them with "into", says
the distance to each group ("30" .. "400"), grades the `auto` corners from the road and shows the corner signs on the
HUD. The words are the game's own recordings, so they are spoken in the language the game is installed in, by the
player's choice of co-driver.

<!-- example: pace_notes id=flat -->

```toml
[[forward]]
at = 60                     # metres along the route from the start line
call = "auto"               # a corner the game grades itself (left or right, 1 to 5, "long")

[[forward]]
at = 180
to = 230                    # the note runs to 230 m: its corner is that long
call = "right 3"
long = true                 # "long right 3"
then = ["tightens", "don't cut"]

[[forward]]
at = 300
call = "caution"
then = ["over crest"]
apart = true                # never joined to the next note with "into"

[[forward]]
at = 1580
call = "finish"             # "over, finish, to stop"

[[backward]]                # the reversed race has calls of its own
at = 40
call = "square left"
then = ["past junction"]
```

### The notes

Each `[[forward]]` table is a note of the route driven forwards, each `[[backward]]` one of the reversed race, in the
order driven.

| Key | Needed | What it is |
| --- | --- | --- |
| `at` | yes | Where the note starts: metres along the route from the start line (the game's own measure, the route's checkpoints' distances). The game takes the first checkpoint at or after it. |
| `to` | no | Where the note ends, in metres; at most 2000 m after `at`. Left out, the note ends just after its words. An `auto` corner is graded from the turn between `at` and `to`, so give a corner its length. |
| `call` | yes | The note's first phrase: a corner, a word, or a preposition with its thing (the lists below). |
| `long` | no | `true`: "long" before a graded corner (`left 1` .. `right 5`). An `auto` corner is called long by the game when it is 120 m or more. |
| `then` | no | The phrases said after `call`, in order: any phrase but a corner (a note has one corner). |
| `apart` | no | `true`: the note is never joined to the next with "into"; the next one is a call of its own. |
| `anchor` | no | `{ point = 7, from = 12500 }`: the stage editor's (the main road's point and millimetres along the road from it, so a note stays on its piece of road when the road changes). The game only checks that both are whole numbers of 0 or more. |

The phrases:

- **Corners** (the HUD shows a sign for each): `auto` (the game works out its grade and side from the road, as for
  nearly all of its own corners), `left 1` .. `left 5`, `right 1` .. `right 5`, `square left`, `square right`,
  `hairpin left`, `hairpin right`, `tight hairpin left`, `tight hairpin right`. In this game **5 is the sharpest**: an
  `auto` corner is 1 below about 0.3 degrees a metre (a radius over about 190 m), 2 to 0.6, 3 to 0.9, 4 to 1.2, 5 above.
- **Words**: `long`, `straight`, `finish` (said "over, finish, to stop"), `opens`, `narrows`, `tightens`, `don't cut`,
  `caution`, and the things on the road: `ice`, `logs`, `loose gravel`, `road dips`, `rocks`, `rough surface`,
  `slippery surface`, `chicane`, `crest`, `jump`, `gate`, `junction`, `water`, `bank`, `bridge`, `ditch`, `hay bales`.
- **A preposition and a thing**: `over`, `under`, `through` or `past`, a space, and one of the things on the road:
  `over crest`, `past junction`, `through water`.

"into" and the distances are never written: the game makes them from the gaps between the notes. A note closer than
30 m to the one before is joined to it with "into" (not before `over`, `under`, `through`, `past`, `caution`,
`road dips` or `finish`); a farther one begins a call of its own, said with the distance to it. A call is made about a
second of driving before the end of the note before it, so a note's call comes before the car reaches it.

### Directions and the course's own calls

- A file that lists a direction replaces **all** that route's calls with its notes. `forward = []` (before any table)
  silences the forward route.
- A direction the file does not list keeps the calls the course's markers hold (none on a road the stage editor
  laid, the copied stage's on a copy of a game stage).
- A stage with no `pacenotes.toml` keeps its course's calls both ways.
- In a connected rally (a course the connected rally's builder joins of several stages) a stage's file is placed on
  the stage before it is joined, the same way, and the stage's calls are said in its stretch of the joined course
  as when it is driven alone; its "finish" is said only at the drive's last finish line
  ([The connected rally, internals](Connected-rally-internals#the-co-drivers-calls)).
- `anchor` is the stage editor's: it keeps a note on its piece of the main road when the road is applied again
  ([Pace notes in the editor](Stage-editor-stages#pace-notes)). The game only checks that its two numbers are whole
  numbers.

### Places and room

A route checkpoint is about 8 m long and holds eight slots: a note takes one slot for each word it says (a
preposition and its thing are two), and one for its end (two for a note `apart`). A note starts in the first slot of
its checkpoint, or in the next free one when the note before ends in the same checkpoint; its words run on into the
next checkpoints' slots when they are many.

- The first note starts at the second checkpoint after the start line or later (about 16 m): the game's calls begin
  there.
- Notes go in the order driven and do not overlap: a note's `at` is not before the `at` of the note before, nor before
  its `to`.
- A note says at most 12 words; a direction has at most 4094 notes (the game's tables).

The file is checked against the course when the mod is read: a file that is not right refuses the whole mod
([Why a mod is refused](Mod-refusals#stages)). A direction whose notes the route cannot take (notes written for the road
before it was changed) is left out, the mod staying on: the stage is driven with its course's own calls that way, and the
notice, the mod's page and the log say which direction and why (`` stages/<id>/pacenotes.toml: the forward notes left out
(the stage is driven with the course's own): note 3: `at` 1900 m is past the route's end, 1800.0 m from the start line ``).

## The edit list

An edit list changes one of the game's own stages without replacing its course file: the game applies it as it reads
the course. It is the file `srclvls/level<NN>/cdat00c.edit.toml` of the mod (`<NN>` the stage's number, two digits,
all lower case). With the mod off, or with no mod, the stage loads as the game has it, byte for byte. The list is
**only for the game's stages**: a stage of the mod (`stages/<id>/`) holds its changes in its own course, and while
one is driven the lists are not applied (a list is for the game's stage of its number).

A mod's **course builder program** reads the game's stages with the lists of the mods in force applied, as a race
sees them, and the stage page names those mods ([Course builders](Program-course-builders#the-stages-as-they-will-be-raced)).

Face and point numbers are those of the course file as the game holds it. A face belongs to the cell of its first
corner, and the course's points are shared by the faces that meet at them, so moving a point moves every face that
uses it. Places are whole numbers of 16.16 fixed point: 65536 is one unit (a metre), y is up, x and z may be negative.

The numbers are found with the [stage editor](Stage-editor), which writes the list, or by reading the course
file: unpack `files/levels/LEVELnn/CDAT00C.SQ` ([Packed files (.SQ)](Packed-files-SQ)); face `n` is the 64
bytes at `0x100` + cells x `0x20` + `n` x `0x40`, point `n` the 12 bytes after the last face at `n` x 12
([Course files](Course-files#overall-layout)). A face's `kind` is its byte 0, `texture` its byte 1, `switches`
the 16 bits at 2, `second_kind` and `second_texture` its bytes `0x20` and `0x21`; an object's `object` is its
byte 1. When the stage loads, `rc2k.log` says what the lists did: `editor: stage 41: by the mods' edit lists 6
face(s) deleted, 2 point(s) moved, 0 face(s) and 0 point(s) added, 15 face(s) changed`.

The file is plain TOML and can be written by hand. Every list is checked against the course as it is read, so a list
only fits the file it was made for: a number that names nothing, or a check that differs, refuses the whole list.

### The tables

The root keys: `format` (1, or 2 when an added face has a `rest`; a list without one is written as format 1),
`stage` (the course number), and, when the list adds faces or points,
`file_faces` and `file_points` (how many faces and points the stage's own file has). Every other key is in a table.
An unknown key anywhere in the file refuses it.

- `[[remove]]`: `face`, `kind`, and `object` (markers only). Deletes a face. `kind` is the face's first byte, which
  must match. For an object (first byte 255) `object` is its second byte, the slot it stands for.
- `[[move]]`: `point`, `from`, `to`. Moves a point. `from` is where the file has it (x, y, z), which must match.
- `[[change]]`: `face`, `from`, `to`. Changes a face's look; `from` is the look the file has (below).
- `[[light]]`: `face`, `from`, `to`. Changes a face's four corner lights (0 to 255 each).
- `[[opacity]]`: `face`, `from`, `to`. Changes the opacity of a face's second picture at its four corners (0 clear,
  255 full).
- `[[add_point]]`: `place`. Adds a point after the file's own, numbered `file_points`, `file_points + 1` ...
- `[[add_face]]`: `look`, `points`, `lights`, `fog`, `back_lights`, `back_fog`, `picture` and `over_picture` (where
  the face's corners lie on its picture and on the picture over it), for objects `marker`, and (format 2)
  `rest`. Adds a face after the file's own, numbered `file_faces` ...
- `[[object_slot]]`: `slot`, and `kind` or `model`. Makes a slot of the stage's table of objects hold an object kind.
- `[[object_skin]]`: `texture_kind`, and `picture` or `asset`. Puts a picture in a place of the stage's picture lists
  that the stage leaves empty.
- `[[object_picture]]`: `picture` or `asset`. Lists a picture the stage loads besides its own.
- `[[texture]]`: `kind`, `record`. Makes a texture of the stage's own, numbered 256, 257 ... in the entries' order.
- `[[line]]`: see [Lines](#lines). The editor's lines (fences, walls, rows of objects, roads).
- `[[junction]]`: `road`, `way_mm`, `runs_through`. A place told which road runs through it
  ([Line files](Line-files#a-place-told-which-road-runs-through-it-junction)).

Details of the keys:

- A **look** (in `from`, `to` and `look`) is a table `{ kind, texture, switches, second_kind, second_texture }`, all
  five keys needed. `kind` is the face's type byte (below 16: a drawn face; its low three bits say how the picture
  lies on the face, bit 3, value 8, makes it two-sided). `texture` and `second_texture` are numbers of the stage's
  table of textures (the second is the picture over the first). `switches` holds the face's bits: 128 the car does not
  drive on it, 3072 a solid wall, 4096 a wet surface (values are added).
- `[[change]]`, `[[light]]` and `[[opacity]]` entries whose `from` and `to` are equal are refused.
- `[[add_face]]`: `points` are four point numbers, the file's own or added; a triangle names its third corner twice
  (the fourth equals the third). The four corners of a quad must be at different points. `lights`, `fog`, `back_lights`
  and `back_fog` are four bytes each. An object standing on the course has a `marker`: the 64 bytes of its record as
  128 hexadecimal digits (first byte 255, second byte the object's slot, the point it stands at in bytes 4 to 7, its
  turn in byte 8, the ground face under it in bytes 60 to 63); its first `points` entry is the point it stands at, and
  its `look` has no part in it. A drawn face may have a `rest`: the 64 bytes of its record as 128 hexadecimal digits,
  with 0 in every byte the other keys hold (bytes 0 to 23, 32 to 38 and 40 to 47) and the face's other bytes where
  they are (its normals, and the byte at 39 that a face copied from a stage may carry); a rest of all 0 is left out.
  The editor writes one when a face it keeps came with such bytes.
- `[[object_slot]]`: `slot` is 2 to 55, `kind` is 1 to 9999. A slot is set once.
- `[[object_skin]]`: `texture_kind` is 0 to 51, 64 to 111 or 128 to 135 (the kinds the stage's three picture lists
  give a place), `picture` is 1 to 3999. The picture goes in that place only when the stage leaves it empty. A kind is
  set once.
- `[[object_picture]]` names a picture the stage loads: the pictures an added object's model names outright (a face
  whose texture word has bit 16 set takes the picture of that number, as the game's trees do). A picture is listed once.
  The stage loads at most 60 pictures this way.
- `[[texture]]`: `kind` is the game's texture number (its picture times 16, plus the place on it) that the new
  texture shows; `record` is its 128-byte info record as 256 hexadecimal digits, a copy of the kind's with the picture
  laid another way ([Object and texture tables](Object-and-texture-tables)). Bytes `0x30` to `0x37` of a record may hold
  a window the coordinates wrap in, and bit 0 and bit 1 of the u32 at `0x38` make the picture repeat mirrored across and up
  and down (each copy flipped against its neighbour, so the edges meet; they need the window; see
  [Course files](Course-files#the-extended-course-format) for the record's layout). A face's look may name the new texture.
- `model`, `asset`: the game's own numbers are `kind` (models) and `picture` (pictures). A model or picture a mod
  adds ([Adding models and pictures](Adding-models-and-pictures)) is named by its id, `model = "mod/id"` or
  `asset = "mod/id"`, and never by a number; give a key by number or by id, not both and not neither. Numbers 800 to
  1199 (models) and 3000 to 3999 (pictures) are the added ones, so a list that names one of them by number is refused.
  The mod that holds the asset must be in force (name it in `depends`).
- A list that has `[[object_slot]]`, `[[object_skin]]`, `[[object_picture]]` or `[[texture]]` entries makes the stage
  load from an extended course file made with them.

### Limits

| What | Most |
| --- | --- |
| The file, as a mod's list | 33 554 432 bytes (32 MB; a larger one: `the edit list is longer than 33554432 bytes`) |
| The file, opened in the stage editor | 16 777 215 bytes (a larger one: `it is too large`) |
| `[[remove]]`, `[[move]]`, `[[change]]`, `[[light]]`, `[[opacity]]` entries | 1 048 576 each |
| `[[add_point]]`, `[[add_face]]` entries | 65 536 each |
| `[[object_slot]]`, `[[object_skin]]`, `[[object_picture]]` entries | 256 each |
| `[[texture]]` entries | 768 (a stage has 1024 textures, 256 of them the base's) |
| `[[line]]` entries | 256, with at most 4096 points each |

A list over a count is refused with `the edit list names too many faces or points`; more than 256 lines with `the
edit list has too many lines`, and a line of more than 4096 points with `<the line> has more than 4096 points`.

### What refuses a list

A file the reader cannot take refuses the mod that holds it (the reason is on the mods page and in the Console). The
words begin `the edit list: ` for a file TOML or the keys do not fit (the line of the file and the first line of
TOML's own words follow, for example `line 12: unknown field ...`), and then:

- `format` is not 1 or 2:
  `the edit list is of format 3, this program reads formats 1 and 2`
- `stage` is not the number in the file's name (the whole line, with no `the edit list: ` before it):
  `the file srclvls/level42/cdat00c.edit.toml is an edit list of stage 41, not of stage 42`
- An added face's `rest` given to an object, of all 0, or with a byte the other keys hold (or in a list of format 1):
  `the edit list's added face 4: a rest has a byte the face's own fields hold`
- The counts and the added things do not go together (give both counts or neither; a list that adds needs both):
  `an edit list that adds says how many faces and points the stage's file has (file_faces and file_points), and one that does not add leaves them out`
- A face, point, slot or picture named twice (also `moves point`, `changes face`, `lights face`, `sets object slot`,
  `gives texture kind`, `loads picture`, `has line`):
  `the edit list removes face 12 twice`
- A change, light or opacity whose `from` equals its `to` (and a move to the place it has):
  `the edit list changes face 5 to the look it has`
- Both keys, or neither (`names no model or picture`):
  `an entry of the edit list names a model or picture by number and by id`
- A number in the added range:
  `the edit list names the number 800, which is one of an added model: name it by its id`
- An id no mod in force holds (also for `picture`):
  `the model mod/id is not held by a mod in force`
- A slot, kind, picture or skin out of range, or listed twice:
  `the edit list's objects: ...`
- The list is for another file (for instance, another mod replaced the stage's course):
  `the edit list for stage 42 adds to a course file of A faces and B points, but the course has C faces and D points`
- A `kind` that does not match:
  `the edit list for stage 42 removes face 12 as 0x0003, but the course's face is 0x0000`
- A point not where `from` says:
  `the edit list for stage 42 moves point 700 from [..], but the course has it at [..]`
- A number past the file's end (also for `changes`, `lights`, `moves point`):
  `the edit list for stage 42 removes face 12, but the course has only N faces`
- A face that is neither a drawn face nor an object, deleted:
  `the edit list for stage 42 removes face 12, which is neither a drawn face nor an object`
- A face of a type byte of 16 or more, added or made by a change (a drawn face is below 16):
  `the edit list for stage 42 adds face 0 of type 20, which is not a drawn face`
- A corner past the points (the file's and the added ones):
  `the edit list for stage 42 adds face 0 with a corner that names a point that is not there`
- A face whose corners are not three or four different points:
  `the edit list for stage 42 adds face 0 with two corners at one point`

A list that fails when the stage loads (a course the mod replaced since, a number that no longer fits) does not
apply: the stage does not load, the game goes back to the menus and the reason is in `rc2k.log`.

The list is applied as the course file is read, before the game takes it apart: the points are added, the faces added,
the looks, lights and opacities changed, the points moved and the faces taken out; then the cells' records are rebuilt (a
face belongs to the cell of its first corner, a point to its own) and the faces' and points' numbers made anew, so the
route's markers keep to their faces.

### Several mods

If several mods hold a list for the same stage, they are all applied, in the mods' order, as long as no two of them
change the same thing. Every number is the stage file's own, so lists that touch different faces and points give the
same stage whichever comes first. The mod whose list overlaps an earlier one is **refused whole**, with the reason
(on the mods page and in the Console):

```text
its edit list of stage 42 and the mod a's both delete face 12: two mods cannot change the same thing, so the later one is refused
```

Overlaps: both delete a face, both move a point, both change a face's look, corner lights or opacity, both give an
object slot different kinds, both give a skin different pictures, and both add faces, points, lines or textures (the
added ones are numbered after the file's own, so two lists that add would number them alike). A list that adds can sit
beside lists that only delete, move or change. The mod comes back when the earlier one is switched off.

### A complete example

The assets this list names (a model and a picture of a mod `roadside`, see
[Adding models and pictures](Adding-models-and-pictures)):

<!-- example: assets mod=roadside files=models/post.ro3,pictures/stripes.pcx -->

```toml
[[model]]
name = "post"
file = "models/post.ro3"
pictures = ["stripes"]

[[picture]]
name = "stripes"
file = "pictures/stripes.pcx"
```

The list (all the numbers are invented; a list is only good for a course file it was made for):

<!-- example: edits assets=roadside -->

```toml
format = 1
stage = 42
file_faces = 5000
file_points = 4000

[[remove]]
face = 1200
kind = 3

[[remove]]               # an object: its marker's type byte 255 with the object it stands for
face = 1300
kind = 255
object = 25

[[move]]
point = 700
from = [2097152, 327680, 4194304]
to = [2097152, 393216, 4194304]

[[change]]
face = 1210
from = { kind = 4, texture = 12, switches = 0, second_kind = 0, second_texture = 0 }
to = { kind = 4, texture = 30, switches = 4096, second_kind = 0, second_texture = 0 }

[[light]]
face = 1211
from = [255, 255, 255, 255]
to = [255, 120, 255, 255]

[[opacity]]
face = 1212
from = [0, 0, 0, 0]
to = [0, 100, 255, 255]

[[add_point]]            # numbered 4000
place = [6553600, 0, 13107200]

[[add_point]]            # 4001
place = [6553600, 65536, 13107200]

[[add_point]]            # 4002
place = [6684672, 65536, 13107200]

[[add_point]]            # 4003
place = [6684672, 0, 13107200]

[[add_face]]             # numbered 5000: a quad
points = [4000, 4001, 4002, 4003]
lights = [255, 255, 255, 255]
fog = [0, 0, 0, 0]
back_lights = [255, 255, 255, 255]
back_fog = [0, 0, 0, 0]
[add_face.look]
kind = 12                # two-sided
texture = 30
switches = 128
second_kind = 0
second_texture = 0

[[add_face]]             # 5001: a triangle (the fourth corner is the third)
points = [4000, 4001, 4002, 4002]
lights = [255, 255, 255, 255]
fog = [0, 0, 0, 0]
back_lights = [255, 255, 255, 255]
back_fog = [0, 0, 0, 0]
[add_face.look]
kind = 4
texture = 30
switches = 0
second_kind = 0
second_texture = 0

[[add_face]]             # 5002: an object standing at point 4003
points = [4003, 4003, 4003, 4003]
lights = [255, 255, 255, 255]
fog = [0, 0, 0, 0]
back_lights = [255, 255, 255, 255]
back_fog = [0, 0, 0, 0]
marker = "ff050000a30f00004000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000"
[add_face.look]
kind = 0
texture = 0
switches = 0
second_kind = 0
second_texture = 0

[[object_slot]]          # slot 5 holds the added model; slot 6 holds the game's object kind 205
slot = 5
model = "roadside/post"

[[object_slot]]
slot = 6
kind = 205

[[object_skin]]          # the place of texture kind 18 in the picture lists gets picture 311
texture_kind = 18
picture = 311

[[object_picture]]       # the stage loads the added picture too
asset = "roadside/stripes"

[[texture]]              # texture 256: the game's texture number 4000 with a record that windows it
kind = 4000
record = "0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000400040000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000"

[[line]]                 # a wall line that made faces 5000 and 5001
id = 1
kind = "wall"
texture = 30
height = 1500
spacing = 4000
solid = true
snap = false
owned = [[5000, 2]]
hashes = "0a1b2c3d4e5f6071"

[[line.points]]
x = 105000
z = 210000

[[line.points]]
x = 107000
z = 210000
smooth = true
```

### Lines

A `[[line]]` keeps a line the stage editor's Lines tool made: the points laid on the ground and the settings that
the faces it built come from (a wall, a row of poles, a stream or a road). What a line built is in plain
`[[add_face]]` entries; the line is data for the editor alone and the game builds nothing from it. A game or a
program that does not know `[[line]]` refuses the file. The keys of a line, a point, each kind, a section, a ford and a
tie, with their ranges and defaults, and checked examples, are on [Line files](Line-files).

## What the stage editor writes into a mod

The editor writes into the mod named in the tool shelf's Mod field (`mods/<name>/`; a mod kept in a `.zip` is refused, archives are
never written).

- The manifest, `mod.toml`, and a `README.md`: when the mod's folder is not there yet. By hand: yes (see below).
- The edit list of a game stage, `srclvls/level<NN>/cdat00c.edit.toml`: on Save (Ctrl+S); a list with nothing in it
  removes the file. By hand: yes.
- A stage's course, `stages/<id>/cdat00c`: "Create the stage in the mod", then Save (Ctrl+S). Binary.
- A stage's manifest, `stages/<id>/stage.toml`: with the course and "Save the details" (its `[times]` and `[arcade]` tables too, when the Stage
  details set them: [the computer drivers' times](#the-computer-drivers-times-times) and
  [the arcade clock](#the-arcade-clock-arcade)). A hand-written one is kept unless what it says differs from the
  editor's; one that does not parse is not written over: the save is refused with the parse's reason. By hand: yes.
- A stage's route map, `stages/<id>/map.sq`, and its stage-page picture, `stages/<id>/menu.png`: "Make the map" in the
  Stage details writes the two together (each through a temporary file), and a road-line stage's map is made with the
  course. Both are binary / PNG.
- A stage's rally, `rallies/<id>.toml`: the Rallies window writes it, after the game's own reader has accepted it
  (a rally of the first form: one to six stages; [Rallies and cars of a mod](Mod-rallies-and-cars)). A rally with a
  course program or drives is not written or changed by the editor.
- A stage's own picture, `stages/<id>/tx09NN.pcx`: "Add it as a texture". A PCX.
- Sections, `stages/<id>/sections.toml` and `<name>.look` (for a game stage in `srclvls/level<NN>/`): Save (Ctrl+S) in
  the Sections window; a stage with no sections has neither file. By hand: the toml; a look is a copy of `localdat`.
- Pace notes, `stages/<id>/pacenotes.toml`: Save (Ctrl+S), with the stage ([Pace notes](#pace-notes)). By hand: yes.
- The properties of a model the mod adds (what it does when hit, its sound, how far it is drawn), in the mod's
  `assets.toml`: Save, when the Item panel's object properties were changed
  ([Object properties](Stage-editor-objects-and-pictures#object-properties)). By hand: yes.
- Lines of a stage, `stage_lines/<id>/lines.base`, `lines.toml` and `lines.laid` (what the road lines laid at the last Apply, a course file, which hand work is told from): with the course, when the stage has lines. Not by
  hand: the first line of `lines.toml` is a check number of the course. A wall line with a pattern of pictures along it has a `pattern` table in its settings
  (the columns, the textures of the columns after the first by layer, and the orders of the pictures).
- Reference pictures are not written into a mod at all: they may hold personal things, so the editor keeps the list and
  copies of the pictures on your machine, in `var/editor/reference/<mod id>/<place>/` (`references.toml` and the
  picture files; the place is `stage-<id>`, `level<NN>` or `course-<mode>-<target>`; `game` stands for no mod). A
  `views.toml` (`stages/<id>/views.toml`, `srclvls/level<NN>/cdat00c.views.toml`, `editor/<mode>/<target>.views.toml`)
  found in a mod is a refusal: ``<key> is a list of reference pictures, which are kept on the player's machine and not
  in a mod (they may hold personal things): take the file out of the mod (the editor keeps its reference pictures in
  var/editor/reference)``. Nothing moves such a list for you: take the file out of the mod's folder (a picture that lay
  inside the mod's folder is a copy to take out before the mod is shared).

The `mod.toml` the editor makes is:

<!-- example: manifest -->

```toml
id = "my_stages"
name = "my_stages"
version = "0.1.0"
author = "Unknown"
description = "Stage edits made with the stage editor."
```

It has no `game` key. Change `name` (what the mods page shows), `version`, `author` and `description` to your own, and
add `game = ">= 0.1"` to say which program versions the mod needs ([Mod manifest](Mod-manifest)).

- The editor knows the mods made on this machine from the game's list `var/mods/own.toml`. A folder that is not in it
  (a sample, a downloaded mod) is asked about before the first save into it: "Save into it anyway", "Choose another
  name" or "Cancel". "Save into it anyway" adds it to the list, so it is asked once.
- A new mod is switched on when the editor is closed.
- Refused: `<id>.zip is an archive: edits are saved into a folder`, and `the folder mods/<id> has no mod.toml, so it
  is not a mod`.

The reference pictures file has `format = 1` and `[[reference]]` entries with the keys `side` (`"front"`, `"back"`,
`"right"`, `"left"`, `"top"` or `"bottom"`), `path` (the file name of the picture's copy in the same folder),
`centre` (two numbers, metres), `width` (0.01 to 1000000 metres), `rotation` (degrees, 0 when left out),
`opacity` (0 to 1; 1), `visible` (true), `behind` and `perspective` (false) and `depth` (0). The file is at most 65536
bytes.
