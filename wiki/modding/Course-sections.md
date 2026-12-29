# Course sections

*Category: [Modding](Modding)*

A stage can change its time of day and its weather while you drive it: a dry start, fog in the valley, snow at
the top. You say so in a text file, `sections.toml`. It cuts the stage into **sections**, each with its own **look**
(light, fog, sun, rain or snow, sky) and its own time. You need a text editor and nothing else.

A stage without the file has one look from start to finish, as every stage of the game has.

## Your first sections

1. **Copy** this into a file named `sections.toml`:

<!-- example: sections id=hills -->

```toml
[[section]]
name = "Dry start"
start_km = 0

[[section]]
name = "Foggy dusk"
start_km = 1.5
blend_km = 0.5
look = { time = "dusk", fog = "thick" }

[[section]]
name = "Snowy night"
start_km = 3
blend_km = 0.8
look = { time = "night", snow = "medium" }
```

2. **Put it where your stage is**: in a mod's stage, beside its `stage.toml` (`mods/<mod>/stages/<stage>/`); for a
   level you draw with RC2KEdit, beside the level's own files (`srclvls/level<NN>/` in the game's folder). RC2KEdit's
   test button then drives the level with it.
3. **Drive it.** The stage starts with its own look. Half a kilometre before 1.5 km it begins to get dark and
   foggy, and at 1.5 km it is a foggy dusk.
4. **Change a word or a number and save, while you drive.** The game reads the file again and shows it at once
   ([below](#seen-at-once)).

What the keys say:

- Each `[[section]]` begins at its `start_km`, in kilometres from the start line, and lasts until the next one begins.
  The first begins at 0.
- `blend_km` is how long the look takes to change: over that much of the road *before* the section begins. Leave it out and
  the look changes all at once.
- `look` says what it looks like. Leave it out and the section has the stage's own look. The words are:

| Word | Choices |
| --- | --- |
| `time` | `"day"`, `"dawn"`, `"dusk"`, `"night"` |
| `fog` | `"none"`, `"light"`, `"thick"` |
| `rain` | `"none"`, `"light"`, `"medium"`, `"heavy"` |
| `snow` | `"none"`, `"light"`, `"medium"`, `"heavy"` |

Use as many of the words as you like; what you leave out stays as in the stage's own look. A complete example to
open and change is the sample mod `sample_track` (`stages/flat/sections.toml`, [Sample mods](Sample-mods)).

**Where on the road is that?** Drive there and open [the debug window](The-debug-window): its
tab **Sections** tells how many kilometres the car is from the start line, its checkpoint, the section it is in, and
every figure of the look there.

## Seen at once

While you drive a stage as a single rally or in free play, the game looks at `sections.toml` and at the look files
it names twice a second, and reads them again when you have saved one.

- **A file that is not right changes nothing**: the last good one stays, and the reason, with the key's name, is in the
  debug window's tab Sections and in `rc2k.log`.
- **That drive does not count for the records** once the file was read again.
- **Its replay** keeps how the car was driven, not the look: it plays with the files as they are when it is
  played. The files of a mod are part of its fingerprint, so after the game has been started again the replay is
  refused unless the files are what they were when the game that drove it started. A replay of a level tested from
  RC2KEdit plays with whatever the level's `sections.toml` says then. A changed look never moves the car.
- In a championship, an online race, a replay or a race a mod's program runs, the files are read once, when the stage
  loads.
- A `sections.toml` *added* to a mod's stage that had none is seen when the game is next started (a tested level's: at the
  next race). Files inside a zip are not looked at again.

## Where a look can come from

`look` may also name a look that exists already, whole:

| `look =` | The look of |
| --- | --- |
| `{ time = "night", ... }` | the stage itself, with the words laid over it |
| `43` or `"Myherin"` | that stage of the game, by its number or its English name. It is read from the player's own copy of the game; nothing is copied into your mod |
| `"level43"` | the level `srclvls/level43/` as RC2KEdit saved it (**Window > Level Settings**): your mod's own file; in the test of a level, the one in the game's folder |
| `"stages/hills"` | another stage of your mod |
| `"night.look"` | a file beside `sections.toml` ([Look files](#what-a-look-file-changes)) |

To start from one of these and change it, put it into the table as `from`:

<!-- example: sections id=hills -->

```toml
[[section]]
start_km = 0

[[section]]
start_km = 2
look = { from = "Myherin", rain = "light" }

[section.settings]
fog_start = 40
light_colour = [200, 205, 220]
```

`srclvls/level43/localdat` in a mod also becomes the settings of the game's stage 43 while the mod is on. If you
do not want that, copy the level's `localdat` beside `sections.toml` as `<name>.look` and name that.

## Every setting

A word is a set of finer settings. Each of them can be set by itself, under `[section.settings]` right after its
section. **What is set there wins over the words, and the words win over the look they are laid on.**

| Setting | What it does | Unit | Range |
| --- | --- | --- | --- |
| `light_colour` | the colour of the course where it is fully lit: white is day, dark grey is night | red, green, blue | each 0 to 255 |
| `shade_colour` | the colour of the course where no light reaches it | red, green, blue | each 0 to 255 |
| `light_level` | how bright the cars and the objects beside the road are from every side | strength | 0 to 255 |
| `object_sun` | how much brighter the objects beside the road are on the side of the sun | strength | 0 to 255 |
| `car_sun` | how much brighter the cars are on the side of the sun | strength | 0 to 255 |
| `shadow` | how dark the cars' shadows are | strength | 0 to 255 |
| `object_shine` | how strongly shining objects reflect | strength | 0 to 255 |
| `sun_turn` | which way the sun is, counted from the sky's own turn for the glare | 256ths of a full turn (64 is a quarter) | 0 to 255 |
| `sun_height` | how high the sun is; below 0 it lights from below | height (0 the horizon, 64 high) | -255 to 255 |
| `sun_glare` | the glare over the picture when looking towards the sun | strength (0 off, 10 strong) | 0 to 255 |
| `sun_glare_colour` | the colour of that glare | red, green, blue | each 0 to 255 |
| `sun_haze` | extra fog when looking towards the sun | strength (0 off, 1 light) | 0 to 255 |
| `sky` | the object slot the sky is drawn from; 1 is the stage's own sky | object slot | 1 to 63 |
| `sky_turn` | turns the sky round | 256ths of a full turn (64 is a quarter) | 0 to 255 |
| `sky_height` | moves the sky up or down | height | -255 to 255 |
| `fog_colour` | the colour of the fog and of the background; the sky takes it as far as it is fogged | red, green, blue | each 0 to 255 |
| `fog_start` | the fog at the car itself; below 0 the fog only begins further away | fog (0 clear, 255 solid) | -4000 to 4000 |
| `fog_least` | how fast the fog thickens where it is thinnest (it varies along the course) | fog added every 32 metres | 0 to 1000 |
| `fog_most` | how fast the fog thickens where it is thickest | fog added every 32 metres | 0 to 1000 |
| `fog_sky` | added to the fog at the end of the view to give the sky's: -4000 a clear sky, 4000 a hidden one | fog (0 clear, 255 solid) | -4000 to 4000 |
| `view_distance` | how far the course is drawn | steps of 32 metres | 1 to 16 |
| `view_stretch` | draws the far end of the view a little further away | per cent (more than 10 counts as 10) | 0 to 100 |
| `car_lights` | the cars' lights are switched on here (the driver's switch works after that) | true or false | true, false |
| `rally_lights` | the cars carry the extra lamps in front, lit with their lights | true or false | true, false |
| `rear_fog_lights` | the cars' rear fog lights are lit with their lights | true or false | true, false |
| `headlight_colour` | the colour the cars' headlights light the course in; black is no light | red, green, blue | each 0 to 255 |
| `lamp_colour` | the colour of the lamps along the road, where the course has light of them painted; black is off | red, green, blue | each 0 to 255 |
| `lamp_colour_2` | the same for the course's second set of lamps | red, green, blue | each 0 to 255 |
| `fall` | what falls | "rain" or "snow" | "rain", "snow" |
| `fall_least` | the least that falls (it varies along the course) | amount (255 and more is the heaviest) | 0 to 999 |
| `fall_most` | the most that falls; 0 for both is dry | amount (255 and more is the heaviest) | 0 to 999 |
| `special_objects` | the course's objects in the slots 56 and 58 to 63 are drawn | true or false | true, false |
| `flat_depth` | draws everything with no perspective, for trying things out; off in every stage of the game | true or false | true, false |

A colour is three numbers, `[255, 155, 100]`. The settings `fog_start`, `fog_least`, `fog_most`, `fog_sky`, `view_distance`
and `view_stretch` take one number, or five in brackets, one for each step of the player's draw distance from the
nearest to the furthest. The fog at a place of the view is `fog_start` plus `fog_least` to `fog_most` for every 32 metres to it.

A key the game does not know is refused with the nearest one it knows, and a value outside its range with the range.

**To see a look as these settings**, run the game with `--describe-look`:

```text
rc2k --describe-look Myherin
rc2k --describe-look level43
rc2k --describe-look mods/my_mod/stages/hills/night.look
```

It prints the look as a `[section.settings]` ready to paste, and ends.

### What the words stand for

They are laid in the order of this table: with `time` and `fog` both given, the fog is the one of `fog`; with `rain` and
`snow` both given, it snows (a `"none"` of one of them does not stop the other).

| Word | The settings it stands for |
| --- | --- |
| `time = "day"` | `light_colour = [255, 255, 255]`, `shade_colour = [0, 0, 0]`, `light_level = 160`, `object_sun = 120`, `car_sun = 160`, `shadow = 200`, `sun_height = 48`, `fog_colour = [165, 195, 205]`, `fog_start = 0`, `fog_least = 25`, `fog_most = 25`, `fog_sky = -4000`, `view_distance = 9`, `car_lights = false`, `rally_lights = false`, `lamp_colour = [0, 0, 0]`, `lamp_colour_2 = [0, 0, 0]` |
| `time = "dawn"` | `light_colour = [150, 120, 110]`, `shade_colour = [0, 0, 10]`, `light_level = 190`, `object_sun = 120`, `car_sun = 200`, `shadow = 220`, `sun_height = 4`, `fog_colour = [95, 75, 85]`, `fog_start = 0`, `fog_least = 27`, `fog_most = 27`, `fog_sky = -110`, `view_distance = 9`, `car_lights = true`, `rally_lights = false`, `headlight_colour = [255, 255, 255]`, `lamp_colour = [255, 155, 100]`, `lamp_colour_2 = [0, 0, 0]` |
| `time = "dusk"` | `light_colour = [148, 90, 50]`, `shade_colour = [0, 0, 0]`, `light_level = 205`, `object_sun = 60`, `car_sun = 230`, `shadow = 220`, `sun_height = 2`, `fog_colour = [40, 18, 12]`, `fog_start = 0`, `fog_least = 30`, `fog_most = 30`, `fog_sky = -110`, `view_distance = 9`, `car_lights = true`, `rally_lights = false`, `headlight_colour = [255, 255, 255]`, `lamp_colour = [255, 155, 100]`, `lamp_colour_2 = [0, 0, 0]` |
| `time = "night"` | `light_colour = [20, 20, 24]`, `shade_colour = [0, 0, 0]`, `light_level = 200`, `object_sun = 0`, `car_sun = 0`, `shadow = 128`, `sun_height = 64`, `sun_glare = 0`, `sun_haze = 0`, `fog_colour = [0, 0, 3]`, `fog_start = 40`, `fog_least = 40`, `fog_most = 40`, `fog_sky = 4000`, `view_distance = 6`, `car_lights = true`, `rally_lights = true`, `headlight_colour = [255, 255, 255]`, `lamp_colour = [255, 255, 155]`, `lamp_colour_2 = [0, 0, 0]` |
| `fog = "none"` | `fog_start = -450`, `fog_least = 75`, `fog_most = 75`, `view_distance = 9`, `rear_fog_lights = false` |
| `fog = "light"` | `fog_start = 40`, `fog_least = 40`, `fog_most = 45`, `view_distance = 7`, `rear_fog_lights = false` |
| `fog = "thick"` | `fog_start = 100`, `fog_least = 180`, `fog_most = 200`, `fog_sky = 4000`, `view_distance = 4`, `sun_glare = 0`, `sun_haze = 0`, `rear_fog_lights = true` |
| `rain = "none"` | `fall_least = 0`, `fall_most = 0` |
| `rain = "light"` | `fall = "rain"`, `fall_least = 70`, `fall_most = 70`, `sun_glare = 0`, `sun_haze = 0` |
| `rain = "medium"` | `fall = "rain"`, `fall_least = 140`, `fall_most = 140`, `sun_glare = 0`, `sun_haze = 0` |
| `rain = "heavy"` | `fall = "rain"`, `fall_least = 230`, `fall_most = 230`, `sun_glare = 0`, `sun_haze = 0` |
| `snow = "none"` | `fall_least = 0`, `fall_most = 0` |
| `snow = "light"` | `fall = "snow"`, `fall_least = 70`, `fall_most = 70`, `sun_glare = 0`, `sun_haze = 0` |
| `snow = "medium"` | `fall = "snow"`, `fall_least = 140`, `fall_most = 140`, `sun_glare = 0`, `sun_haze = 0` |
| `snow = "heavy"` | `fall = "snow"`, `fall_least = 230`, `fall_most = 230`, `sun_glare = 0`, `sun_haze = 0` |

How wet the road is (RC2KEdit has a setting for it) is not part of a look: it changes how the tyres grip, and
sections change what is seen and heard only.

## All the keys of `sections.toml`

A place can also be a **checkpoint** of the course (about 8 metres apart along the road, the first 0): `start` instead of
`start_km`, and `blend`, the two checkpoints the look changes between, instead of `blend_km`. One section uses one
way or the other; two sections of a file may differ. Files written this way mean what they always did.

<!-- example: sections id=hills -->

```toml
[[section]]
name = "Coast"            # optional; shown as "Section 1" when left out (1 to 28 characters)
start = 0                 # the checkpoint the section begins at; the first section's is 0

[[section]]
name = "Mountain"
start = 70                # sections follow one another: each starts after the one before
look = "storm.look"       # optional: where its look comes from; left out, the stage's own look
sky = 2                   # optional: the object slot the sky is drawn from; left out, 1, the stage's own
blend = [40, 70]          # optional: the look changes from the previous section's to this one's between
                          # these two checkpoints; left out, all at once at `start`
```

- A `start_km` is the first checkpoint that far from the start line or after it, as the distance on the screen counts; the
  last section ends at the finish, which is the course's last checkpoint (a section must begin before it).
- A blend begins no earlier than the section before begins, no earlier than the section before's own blend ends, and
  ends no later than the section's `start`. Two sections' blends never overlap. The first section has none.
- `blend_km` is at most as long as the section before.
- `look` can name a **look file**: a file of the stage's folder, `<name>.look`. The name before `.look` is 1 to 24
  characters of lower-case letters, digits, `_` and `-`. The file is in the format of the stage's settings
  (`localdat`, exactly 8300 bytes: [the layout](Course-files#the-stages-settings-localdat)). Only the fields
  below are read from it; everything else in it is ignored and the stage's own is used.
- `sky` names an object slot of the stage's table of objects, 1 to 63; left out, 1, the stage's own sky (`sky` under `[section.settings]` says the same). Two sections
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
| ``section 2: `look` is `Night.look`: a file name of lower-case letters, digits, `_` and `-` ending in .look ("night.look"), a level ("level43"), a stage of the mod ("stages/hills") or a stage of the game (43, "Myherin")`` | |
| ``section 2: `tme` is not a word of a look (`time`, `fog`, `rain`, `snow`); the nearest is `time` `` | |
| ``section 2: `snow` is "hevy": `none`, `light`, `medium`, `heavy` are its choices; the nearest is "heavy"`` | |
| ``section 2: `fog_start` is a setting: it goes under [section.settings], not into `look` `` | |
| ``section 2: `fog_strat` is not a setting of a look; the nearest is `fog_start` `` | a value out of its range is refused with the range |
| ``section 2: both `start` (a checkpoint) and `start_km` (kilometres) are given: one of them is wanted`` | also when neither is given, or `blend` stands with `start_km` or `blend_km` with `start` |
| ``section 2: `start_km` is -1.0: one distance from 0 to 500 kilometres is wanted`` | also of `blend_km`, which is a length and not two places |
| ``section 2: `blend_km` is 1.5, longer than section 1 (1 km)`` | |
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

A key other than `name`, `start`, `start_km`, `look`, `sky`, `blend`, `blend_km` and `settings` is refused as well.

Some things are only known when the race loads, since they need the course's length: a last section that begins at or
after the finish (`the last section starts at checkpoint 300, not before the finish (300)`), a `start_km` past the end of
the route, and places in kilometres and in checkpoints that do not follow one another. What happens to a file that is not right when a race loads depends on the race:

- A **single rally or free play** tells you what is wrong and then runs with the stage's own look. Put the file right and
  save it, and the race takes it up at once.
- A **replay** plays with the stage's own look; the reason is in `rc2k.log`.
- Any **other race** ends with "The stage's sections cannot be used (see rc2k.log for the reason)."

A complete stage with a sections file and a look is the example on [Stages of a mod](Mod-stages#sections).

## What a look file changes

A look file, `<name>.look`, is a level's `localdat` under another name: set the sun, sky, fog and rain in
RC2KEdit's **Window > Level Settings** (a track editor by Dummiesman, [Making a stage](Making-a-stage)), save the level, and
copy its `localdat` beside `sections.toml`. Files of this kind play as before; the words and settings above need none.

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

## Sections for a stage of the game

A mod that edits one of the game's own stages (an [edit list](Mod-stages#the-edit-list)) can give that stage sections as
well: the same `sections.toml` and look files, kept in the mod's folder beside the edit list as
`srclvls/level<NN>/sections.toml` and `srclvls/level<NN>/<name>.look` (`<NN>` the stage's number, two digits). The race
plays them on that stage while the mod is switched on, as for a stage of the mod; with the mod off the stage has its
own look. The files are checked when the mod is read (as above) and are part of its fingerprint, so a replay made
with them plays back only with them. A stage has one set of sections: of two mods in force that give the same stage
some, the later one is left out, with the reason on the mods page. A stage of a mod (and a course a program builds)
never takes them, whatever stage it stands on.

## What the game does with a sectioned course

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

## For a program that builds a course

A mod's program that builds a course (`course_builder`) hands the game its sections in its result; the game builds the
same table from them and the race follows it as above. The table's rules are the file's:
the first section at checkpoint 0, increasing starts, blends in order.
