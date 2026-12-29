# Course sections

*Category: [Modding](Modding)*

A course can be cut into **sections**: stretches between two checkpoints, each with its own look (light, fog,
sun, rain or snow, sky) and its own time. A stage of the game is one section and plays exactly as it always
did. A **mod stage** becomes a sectioned course by
carrying a `sections.toml`; a mod's [program](Mod-programs) that builds a course can hand the game the same table
as its result. The files of a stage as a whole are on [Stages of a mod](Mod-stages).

What the game does with a sectioned course:

- **The look follows the car.** The light, fog, sun, lamps, rain or snow are the section's own. The look depends
  only on the checkpoint the car is at, so a replay, a split screen and another machine read the same numbers.
- **A blend changes the look little by little.** Where a section names a **blend**, the look changes from the
  section before's to its own between two checkpoints:
  - the colours and figures move in proportion;
  - the sun's and the sky's turn go the short way round;
  - a switch (the cars' lights, the marks and lamps, the flat depth) changes half way;
  - the fog is the two looks' fogs mixed in proportion, each worked out from its own look and its own view depth,
    not a fog made from mixed figures;
  - at either end of the blend the look is one section's own, byte for byte.
- **The sky follows each view.** In a split screen each player's view draws the sky of its own car's place. Inside
  a blend the old sky is drawn whole and the new one over it, more and more solid, each under its own look's fog
  and fog colour (a night sky is as dark as its own fog makes it). The cars' lights switch on half way, and the
  scene they light (trees, a snow bank) brightens at that moment. The rest of the look (light, fog, weather)
  follows the first player: the scene's light tables are made once for the screen.
- **The progress bar is not cut at the sections.** Its parts are divided at the timed gates, as on every course: the
  start, the splits and the finish, one part between each two, coloured as the game's own stages' bars are when the
  car crosses a gate (a stage of the game keeps exactly the bar it has). A course can have up to 64 sections.
- **The time at the end of each section** is kept for every car (a section ends at the next one's first
  checkpoint, the last one at the finish), beside the sixteen splits the car holds; a car that goes back behind an end
  keeps its first time. They are named in the log (`race::sections: car 0 finished Clear at 1523`).

Nothing of this changes how a car drives: the rain or snow a look holds is drawn (the drops or flakes, the
windscreen) and heard, and the road grips the same. A stage with no `sections.toml` runs none of this.

## A course of several stages

A course a mod's program builds from a rally's six stages (see [Mods](Mod-rallies-and-cars#course-a-course-a-program-builds)) is
one drive with no service between the stages, so besides the sections the race plays by these rules:

- **Up to 256 timed lines** (the start, the splits, the finish); a program's course of more is refused. A stage's
  tables hold 64 places; the game keeps
  what a car crossed past them in a record of its own, with the car's time and the figure of the place, so a course
  may time as many places as its program lists. The time trial compares a car's time at each place with the drives
  that have a time there (the place is one past the number of those ahead, counting only them); with no drive of its
  own yet, the course compares with ten drives made from the stages' own ten best times (the drive of rank `r` takes
  each stage's rank `r` time and its split times, and the road between two stages at the stage's average speed).
- **The car wears over the whole course as over a stage**: the wear and damage gauges of the engine, gearbox, brakes,
  tyres, suspension, body and lights rise by 1/N of what they would on a stage, N the number of stages, so the car
  lasts the course as it lasts one stage. The rally's `damage` changes it (a course of one stage wears as a stage
  whatever it says):

  | `damage` | The gauges rise by |
  | --- | --- |
  | `"stage"` (or left out) | 1/N of a stage's wear, N the number of stages |
  | `"third"` | a third of a stage's wear |
  | `"half"` | half of a stage's wear |
  | `"full"` | a stage's wear |
- **Standing still counts in a row.** On a stage the game adds up the steps a car goes slowly over the whole stage
  and stops it at three seconds; on a course of several stages the count starts again when the car moves.
- **Tyres follow the stage**, when the rally says so: as the car comes into the section of the next stage its tyres
  change to the kind the game's automatic set-up has for that stage (the first stage keeps the player's choice), the
  wear of the tyres staying as it is.
- **The map** the overview and the in-race map show is the course's own: the map the program hands over in its result
  (as large as the course needs) replaces the stage's. A map such as the connected mod's puts each stage's
  picture where the stage lies; where two pictures (or a stage's and a road's) overlap, each pixel is
  their blend, weighted by how near the pixel is to each one's own route, so no picture's square
  edge cuts across another's contour lines and labels.

## Making the sections

Both files are written by hand. `sections.toml` is the text above. A look is a level's `localdat`: set the
sun, sky, fog, rain and how wet the road is in RC2KEdit's **Window > Level Settings** (a track editor by Dummiesman,
[Making a stage](Making-a-stage)), save the level, and copy its `localdat` beside `sections.toml` under the look's
name (`night.look`). Only the fields listed under [What a look file changes](#what-a-look-file-changes) are read from it, so a `localdat`
of the same stage with another light and weather is all a look needs. (The stage editor the game used to have wrote
both files from its Sections window.)

## Sections for a stage of the game

A mod that edits one of the game's own stages (an [edit list](Mod-stages#the-edit-list)) can give that stage sections as
well: the same `sections.toml` and look files, kept in the mod's folder beside the edit list as
`srclvls/level<NN>/sections.toml` and `srclvls/level<NN>/<name>.look` (`<NN>` the stage's number, two digits). The race
plays them on that stage while the mod is switched on, as for a stage of the mod; with the mod off the stage has its
own look. The files are checked when the mod is read (as above) and are part of its fingerprint, so a replay made
with them plays back only with them. A stage has one set of sections: of two mods in force that give the same stage
some, the later one is left out, with the reason on the mods page. A stage of a mod (and a course a program builds)
never takes them, whatever stage it stands on.

## `stages/<name>/sections.toml`

<!-- example: sections id=hills -->

```toml
[[section]]
name = "Coast"            # optional; shown as "Section 1" when left out (1 to 28 characters)
start = 0                 # the checkpoint the section begins at; the first section's is 0

[[section]]
name = "Mountain"
start = 70                # sections follow one another: each starts after the one before
look = "storm.look"       # optional: a file of the stage's folder; left out, the stage's own look
sky = 2                   # optional: the object slot the sky is drawn from; left out, 1, the stage's own
blend = [40, 70]          # optional: the look changes from the previous section's to this one's between
                          # these two checkpoints; left out, all at once at `start`
```

- The checkpoints are the course's own (about 8 metres apart along the road, the first 0); the last section ends at
  the finish, which is the course's last checkpoint (a section must begin before it).
- A blend begins no earlier than the section before begins, no earlier than the section before's own blend ends, and
  ends no later than the section's `start`. Two sections' blends never overlap. The first section has none.
- `look` names a **look file**: a file of the stage's folder, `<name>.look`. The name before `.look` is 1 to 24
  characters of lower-case letters, digits, `_` and `-`. The file is in the format of the stage's settings
  (`localdat`, exactly 8300 bytes: [the layout](Course-files#the-stages-settings-localdat)). Only the fields
  below are read from it; everything else in it is ignored and the stage's own is used.
- `sky` names an object slot of the stage's table of objects, 1 to 63; left out, 1, the stage's own sky. Two sections
  with the same sky and a different sky turn also cross-fade (the sky turns into the other). A sky of a mod's own:
  [Adding models and pictures](Adding-models-and-pictures#a-sky-of-your-own).
- The sections' file and every look file are among the mod's data files, so they are part of the mod's
  fingerprint: a replay or a saved game made on the stage plays back only with the same sections.

### What refuses a sections file

The file is checked when the mod is read. A file that is not right refuses the whole mod, with the file's name
(`stages/<name>/sections.toml: `) and one of these reasons (the numbers are examples):

| The reason | What is wrong |
| --- | --- |
| ``section 2: `name` is empty`` | `name = ""`: leave the key out instead |
| ``section 2: `name` is longer than 28 characters`` | |
| ``section 2: `name` holds a control character`` | |
| ``section 2: `look` is `Night.look`: a file name of lower-case letters, digits, `_` and `-` ending in .look`` | |
| ``section 2: `sky` is 70: an object slot from 1 to 63`` | |
| `the folder has no night.look` | a look the file names is not in the stage's folder |
| `night.look: 100 bytes; a look is a stage's settings file of 8300` | |
| `a course with sections has at least one` | the file has no `[[section]]` |
| `65 sections: a course has at most 64` | |
| `the first section starts at checkpoint 0` | |
| `the first section has nothing to change from: no blend` | |
| `section 2 starts at checkpoint 30, not after section 1 (40)` | |
| `section 2: the look changes from checkpoint 60 to 40, backwards` | |
| `section 2: the look changes from checkpoint 10, before section 1 begins (20)` | |
| `section 3: the look changes from checkpoint 50, while the change into section 2 lasts to 70` | two blends overlap |
| `section 2: the look reaches its own at checkpoint 80, after the section has begun (70)` | the blend ends after `start` |

A key other than `name`, `start`, `look`, `sky` and `blend` is refused as well.

One thing is only known when the race loads, since it needs the course's length: a last section that begins at or
after the finish (`the last section starts at checkpoint 300, not before the finish (300)`). The race then shows
"The stage's sections cannot be used (see rc2k.log for the reason)." and the reason is in `rc2k.log`.

A complete stage with a sections file and a look is the example on [Stages of a mod](Mod-stages#sections).

## What a look file changes

A look file is a copy of the stage's `localdat` (the base stage's, or the stage's own) with the fields it should change
altered. These fields of it are read, at these offsets of the 8300 bytes
(the layout of every field is in [Course files](Course-files#the-stages-settings-localdat)):

| Offsets | What |
| --- | --- |
| `0x600` .. `0x623` | The dark, lit and fog colours (nine values) |
| `0x630`, `0x634` | The light's level and strength |
| `0x654` .. `0x65F` | Fog figures (three values) |
| `0x664` | The sky's height |
| `0x66C` .. `0x677` | The fog's high figure, the shine and the shadow (three values) |
| `0x678`, `0x67C` | The flat-depth and shown switches (change half way through a blend) |
| `0x680`, `0x684` | The sky's turn and the sun's turn (a turn takes the short way round) |
| `0x688` | The sun's height |
| `0x690`, `0x694`, `0x698` | The rain or snow: least, most (each held to 255 in the race), and whether it is snow |
| `0x69C`, `0x6A0` | The flags of the cars' lights, marks and lamps (change half way through a blend) |
| `0x6A4` .. `0x6AF` | The fog's start, the objects' light strength and the fog's far figure |
| `0x1898` .. `0x18C7` | The lamps', the car's light and the sun glare's colours |
| `0x1FD4` .. `0x204B` | The tables the draw distance picks its fog and reach figures from (five levels each) |

The stage's lighting switch (`0x668`) is not read: a race is always lit with the stage's own colours.

## For a program that builds a course

A mod's program that builds a course (`course_builder`) hands the game its sections in its result; the game builds the
same table from them and the race follows it as above. The table's rules are the file's:
the first section at checkpoint 0, increasing starts, blends in order.
