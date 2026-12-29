# Rallies and cars

*Category: [Modding](Modding)*

A mod adds rallies with files `rallies/<id>.toml` and adds or changes cars with files `cars/<name>.toml`. This page is
the reference for the rally file and the way into the car files. Both kinds of file change how the game plays, so they
belong to the mod's fingerprint (see [Mod folder](Mod-folder)); where they show and how their records are kept is on
[Mods in play](Mods-in-play).

## Rally files

- A rally file lies directly in `rallies/`: `rallies/tour.toml`. A file in a sub-folder or with another ending is
  not a rally.
- The file's name without `.toml` is the rally's id inside the mod: lower-case letters, digits, `_` and `-`, 1 to 48
  characters. The rally's content id is `<mod id>:<id>`.
- A mod's rallies are listed in the order of their file names. The mods' own order puts the rallies of one mod
  after those of the mods before it.
- A file the game cannot run refuses the whole mod. The reason names the file, e.g.
  `rallies/tour.toml: a rally has 1 to 6 stages; this one has 7` (see [Mod refusals](Mod-refusals)).
- A key the reader does not know is refused: the reason is the first line of the TOML reader's message, e.g.
  ``rallies/tour.toml: unknown field `speed`, expected one of ...``. A key that is needed and missing is refused the
  same way (``missing field `name` ``).

The [stage editor](Stage-editor-windows#rallies)'s Rallies window writes rally files of the first form below (one to six stages), after the game's own reader has accepted them, so a stage made in the editor can be put in a rally with the stage names listed and reordered, without editing the file by hand.

A rally has one of three forms. They exclude each other.

| Form | Keys | Menus show |
| --- | --- | --- |
| One to six stages | `name`, one to six `[[stage]]` | as many stages as the file lists (six, as a game rally; one, a single stage) |
| One drive | `name`, optional `description`, `[course]`, 2 to 64 `[[stage]]` | one stage: the course a program builds |
| Six drives | `name`, six `[[drive]]`, each with 2 to 64 `[[drive.stage]]` | six stages, each a course a program builds |

A file with `[[drive]]` and any of `[[stage]]`, `[course]` or `description` is refused:
``a rally has either `[[drive]]`s or its own `[[stage]]`s (with `[course]` and `description`), not both``.

### Keys of the rally

| Key | Rule |
| --- | --- |
| `name` | needed; 1 to 28 characters after trimming; plain ASCII, no control characters |
| `description` | only with `[course]`; 1 to 400 characters after trimming; no control character but a new line |
| `[[stage]]` | 1 to 6, in the order driven (a stage may come again, even straight after itself); 2 to 64 for a rally with a `[course]` |
| `[course]` | a program that builds the course from the stages (one drive) |
| `[[drive]]` | exactly six, in the order the simulation drives them |
| `[arcade]` | optional: the rivals and the clock of the rally's arcade level (below) |

### `[arcade]`: the rivals and the clock of the arcade level

The arcade level of a rally (one of the mods' levels, items 7 on of the arcade menu) races the stages against computer drivers whose
number and strength the game's own levels set by table, and against the game's clock: each stage's start time (with
its difficulty's extra time) and the seconds each split gives. A rally of a mod has the game's level of the rally its
first stage is in and the game's clock unless its file sets them:

| Key | Rule |
| --- | --- |
| `rivals` | 3 to 89 computer drivers (the game's levels have 30 to 85; the arcade keeps two rivals on the road near the player and moves a third up, so a level needs three) |
| `pace_first`, `pace_last` | together, each 0.6 to 1.0, `pace_last` not above `pace_first`: the share of its pace the computer driver on the first and on the last place of the grid drives with (the drivers between follow in steps); the game's levels run from 0.6 to 1.0 too, a higher share is a stronger driver |
| `clock` | 0.25 to 2.0: the share of the game's clock the level gives. The start time (with the difficulty's extra time) and every split's seconds are scaled by it, each rounded to a whole second and never below one; 1.0 is the game's clock, 0.5 half of it. For a course of several stages (a `[course]` or a drive), the course's one clock is scaled ([Mods in play](Mods-in-play#a-rally-whose-course-a-program-builds)). The race's log (`rc2k.log`) says the seconds before and after. |

Any key may be left out (the pace's two together): what is left out is the game's level's, or the game's clock.
Refusals, quoted:
`` `arcade.rivals` is 2: a level has 3 to 89 rivals ``, `` `arcade.pace_first` and `arcade.pace_last` come together (the drivers between them follow) ``,
`` `arcade.pace_first` is 1.2: a pace share is 0.6 to 1 ``,
`` `arcade.pace_last` (0.8) is above `arcade.pace_first` (0.6): the first on the grid is the strongest ``,
`` `arcade.clock` is 3: a share of the clock is 0.25 to 2 ``.
The stage editor's Rallies window has the four fields (blank is the game's level's and the game's clock). For a rally
of drives the table holds for every drive, and a drive's own `[drive.arcade]` (the same keys) sets what that drive's
level has instead, key by key ([below](#drive-a-rally-of-six-drives)).

<!-- example: rally mod=my_rallies id=strong -->

```toml
name = "Strong Field"

[[stage]]
course = 41

[arcade]
rivals = 60
pace_first = 0.95
pace_last = 0.75
clock = 0.9
```

Refusals, quoted:

- `` `name` is empty ``, `` `name` is longer than 28 characters ``,
  `` `name` holds a character the game's menus cannot draw (plain ASCII only) ``
- `` `description` is for a rally with a course program (the others show their stages' own) ``
- `` `description` is empty ``, `` `description` is longer than 400 characters ``,
  `` `description` holds a control character ``
- `a rally has 1 to 6 stages; this one has N` (none, or more than six)
- `a course is built from 2 to 64 stages; this one has N` (a `[course]` rally, or `drive 3: ` before it for a drive)

### Keys of a `[[stage]]`

| Key | Rule |
| --- | --- |
| `course` | a number of one of the game's 36 stages (below) |
| `stage` | a stage of a mod: `"name"` or `"othermod:name"` |
| `direction` | `"forward"` (when left out) or `"reverse"`: the way the stage goes in the first stage set and the simulation; the second stage set and the arcade drive it the other way |
| `reversed` | `true` for a stage driven backwards, `false` (when left out) for forwards; the same as `direction = "reverse"` / `"forward"`, and the way a stage of a drive is said (below) |
| `look` | optional: the look the stage is run in, in place of its own (below): a number of one of the game's 36 stages, or `"programs/<name>.look"`, a look file of the mod |
| `rain`, `snow` | optional, one or the other: rain or snow, 0 (none: a dry road, whatever the look holds) to 255 (the heaviest), the same all along the stage |

A stage has `course` or `stage`, not both and not neither; a direction that is none of the two is refused, and so is a
stage that says both `direction` and `reversed`:

- ``stage N: it has either `course` (a stage of the game) or `stage` (a stage of a mod), not both and not neither``
- ``stage N: direction `x` is neither `forward` nor `reverse` ``
- ``stage N: it has `direction` or `reversed`, not both (they say the same)``

**The 36 course numbers.** A course number has two digits: the tens digit is the stage group, the units digit the
stage in it, 1 to 6. The numbers a `course` may be, in the order of the game's stage table, are

| Group | Courses |
| --- | --- |
| 4 | 41, 42, 43, 44, 45, 46 |
| 6 | 61, 62, 63, 64, 65, 66 |
| 3 | 31, 32, 33, 34, 35, 36 |
| 7 | 71, 72, 73, 74, 75, 76 |
| 5 | 51, 52, 53, 54, 55, 56 |
| 2 | 21, 22, 23, 24, 25, 26 |

Any other number is refused: `stage N: course 40 is not one of the game's 36 stages`.

**A stage of a mod.** `stage = "flat"` is the stage `stages/flat/` of the mod itself ([Mod stages](Mod-stages)); the
mod must have it: ``stage N: the mod has no stage `flat` ``. `stage = "othermod:flat"` is a stage of another mod. The
name after the colon follows the id rule (lower-case letters, digits, `_`, `-`, 1 to 48 characters); a bad one is
refused: ``stage N: the stage `Flat`: ...``. That mod must be in force when the rally is: if no mod in force has the
stage, the mod with the rally is left out, with
`rallies/tour.toml: stage N: the stage othermod:flat is not in a mod in force`.
Put the other mod in `depends` of the manifest ([Mod manifest](Mod-manifest)): the game then loads it first
and does not switch the rally's mod on without it. A stage of a mod is driven as its base stage, with its own course.

### A stage in another look, in rain or in snow

A rally may run a stage in another stage's light, or at night, in fog, in rain or in snow. The game has no list of
weathers or hours: every stage has its own **look** (its light and colours, fog, sun, lamps, whether the cars drive with
their lights on, the turn of its sky, and its rain or snow), and a stage of a rally may take another's.

- `look = 31` takes the look of the game's stage 31 (a dark stage: night). The road, the scenery and the picture of the
  sky stay the stage's own; only the look's figures change.
- `look = "programs/night.look"` takes a look file of the mod: a stage's settings file (8300 bytes, the form of a
  stage's `localdat` and of the look files of [Course sections](Course-sections), which lists the figures), kept in the
  mod's `programs/` folder, as the looks a program gives its race are ([Program race examples](Program-race-examples)).
- `rain = 150` or `snow = 80` makes it rain or snow the same all along the stage, over the look's own; `rain = 0` dries
  a wet look. Light below 80, heavy from 170 (the game's wet stages run from about 5 to the heaviest).

None of it changes how a car drives: the road grips the same in any look, rain and snow included; they are drawn and
heard. The stage page says what the stage will look like in place of its own weather line ("Night. Heavy rain.",
"Dusk. Thick fog. Light snow."), read from the look's own figures. The look and the rain or snow are the rally's own, the
same for every driver of it, so a race of such a stage counts in the rally's records (the mod's best times, apart from
the game's own stages' records, [Mods in play](Mods-in-play#records)); changing them in the file changes the rally's
race fingerprint and so starts its records afresh. A look or a rain or snow a *program* gives its race keeps that race
out of every best times, as before. The replay keeps the look and the rain or snow and plays in them. Only a rally of its own stages (the first form) gives them; on a stage of a
`[course]` or of a `[[drive]]` they are refused. A rally's look and fall are for the menus' races of it: a network race
of the rally's stage is run in the stage's own look.

<!-- example: rally mod=my_rallies id=weather -->

```toml
name = "Weather Tour"

[[stage]]
course = 63
rain = 150          # rain on the stage's own grey day

[[stage]]
course = 22
look = 31           # night: stage 31's dark, the cars' lights on

[[stage]]
course = 56
look = 44           # stage 44's white fog
snow = 110
```

Refusals, quoted:

- ``stage N: `look` 40 is not one of the game's 36 stages``
- ``stage N: `look` "night.look" is neither a stage of the game (its number, as `course`) nor a .look file of the mod's programs/ folder ("programs/dusk.look")``
- ``stage N: it has `rain` or `snow`, not both``, ``stage N: `rain` is 300: an amount is 0 (none) to 255 (the heaviest)``
- ``stage N: `look`, `rain` and `snow` are for the stages of a rally of its own stages, not for the stages a program builds a course from``
- `rallies/tour.toml: stage N: the look programs/night.look: the mod has no such file` (or ``it is 5 bytes, not the 8300 of a stage's settings``)

### `[course]`: a course a program builds

A rally with `[course]` is one drive: the program builds one course from its 2 to 64 stages and the race drives it.

| Key | Rule |
| --- | --- |
| `program` | needed; `<mod>:<kind>`: the mod's id and `course_builder` |
| `document` | optional; the name of the program's file of hand work for this drive (below); 1 to 43 of `a-z 0-9 _ -` |
| `args` | optional; what the program is given: at most 16 values (below) |
| `rules` | optional table `[course.rules]`, below |

`args` names are 1 to 64 characters of `a-z 0-9 _`; a value is a whole number, a switch (`true` / `false`, given to the
builder as 1 or 0) or `"@id"`: a setting of the rally's own mod. A setting's value is read when the rally is picked, and
that is what the builder is given: a switch 1 or 0, a slider its number, a choice the number of the chosen choice, from 0.
Such a value is kept with replays and with the kept build, as the rules bound to settings are
([Mod settings](Mod-settings#a-rally-rule-bound-to-a-setting)). Any other kind of program is refused: `only a course builder builds a rally's course`.

The stages of such a rally are stages of the game (`course`) or of mods (`stage`), in any order and mix. Each goes its
own way (`reversed = true` or `direction = "reverse"`, forwards when left out), so a course may go through Wales 41
forwards, 42 forwards, 41 backwards and 42 forwards. A stage may come more than once, but not straight after itself (a
join joins two different stages):

- `stage 2: course 41 is stage 1 as well (a stage may come again, but not straight after itself)`
- ``stage 2: the stage `my_mod:flat` is stage 1 as well (a stage may come again, but not straight after itself)``

A stage that comes again is another copy of the stage, laid at a place of its own in the course, so a course of 64 stages
may have only a few of the game's. The builder joins them by generated road; how the joins are named (by stage and end,
so that a join that comes again is one join) is on [The connected rally, internals](Connected-join-editor#how-a-join-is-named).

A stage of a mod is built as its own files (`stages/<name>/cdat00c`, its `localdat` over the base stage's, its `map.sq`)
and is driven as its base stage (its times, rally and difficulty are the base stage's, so a course should not also hold
the game stage the mod stage is based on). The mod with the stage must be in `depends`. The connected builder joins
courses in the game's own format only: a stage whose `cdat00c` is in the extended format is refused with
``the stage `flat` is a course in the extended format, which this builder does not join (only courses in the game's own format)``.

**The drive's document.** A course builder that lets the player shape a drive by hand (the connected rally's join
editor, [The connected rally, internals](Connected-join-editor#the-connected-rallys-join-editor)) keeps one
document for each drive and way. The game names it from the drive: `document` when the file gives one, else
`<mod>__<rally>` (a rally with a `[course]`) or `<mod>__<rally>__<n>` (the `n`th `[[drive]]`, from 1), cut to fit with
eight hexadecimal digits of a hash when it is longer than 43 bytes; then the way. A `[[drive]]` has two documents, `_fwd` (the
simulation's way) and `_back` (the arcade's); a `[course]` rally has one, `_back` when every stage of it is reversed,
else `_fwd`. The name never comes from the stages in the drive, so a mod
may reorder or change them and keep its documents. Give `document` only to keep a document a drive already has. Two drives may not share a document (the made names join the mod, rally and drive with `__`, so a rally id with `__` in it can clash with another's): when the mods are read the later drive is left out of the editor's list of targets, with a notice naming the two rallies.

Refusals of `program` and `args`, quoted:

- `` `program` "x" is not `<mod>:<kind>` ``, `` `program` "x": the mod's name: ... ``
- `` `program` "x": "k" is no kind of program ``
- `` `course.args` has N arguments, at most 16 ``
- `` `course.args` name "X" is not a short name of lower-case letters, digits and `_` ``
- `` `course.args` "x" is neither a number nor a switch (true / false) nor `@setting` ``
- `` `course.args.stage` is bound to `@which`, which the mod does not declare ``

The mod named must be in force when the race starts, or the race is not started (`the mod x is not switched on`).
List it in `depends` unless it is the rally's own mod. How a program builds a course:
[Program course builders](Program-course-builders).

### `[course.rules]`: how the race plays on the course

| Rule | Values | Default |
| --- | --- | --- |
| `damage` | `"stage"`, `"third"`, `"half"`, `"full"` or `"@id"` | `"stage"` |
| `tyres` | `true`, `false` or `"@id"` | `false` |

- `damage`: `"stage"` makes the car's wear over the whole course what one stage's would be; `"third"` and `"half"` wear
  each step at that part of a stage's; `"full"` wears as a stage's own.
- `tyres`: `true` changes the car's tyres for each stage entered, to the kind the game's automatic set-up has for it.

A rule with `@id` reads the player's choice of a setting of the rally's own mod when the race is chosen. The mod must
declare that setting in its `mod.toml` ([Mod settings](Mod-settings)); the mod is refused when it does not:

- `damage` needs a `choice` setting whose choices are all among `stage`, `third`, `half`, `full`
- `tyres` needs a `switch` setting
- `` `course.rules.damage` is bound to `@wear`, which the mod does not declare ``
- `` `course.rules.tyres` is bound to `@fit`, which is not a switch ``
- `` `course.rules.damage` is bound to `@wear`, which is not a choice whose choices are among `stage`, `third`,
  `half` and `full` ``

The setting's id after `@` follows the id rule (up to 48 characters). Other refusals:

- `` `course.rules.damage` "x" is none of "stage", "third", "half", "full" or `@setting` ``
- `` `course.rules.tyres` "x" is neither true nor false nor `@setting` ``

A setting that decides play is kept with a replay or a saved game and counts in the fingerprint.

### `[[drive]]`: a rally of six drives

Each of the six stages of the rally is a course a program builds from 2 to 64 stages (of the game or of mods).

| Key | Rule |
| --- | --- |
| `name` | optional; the stage's name in the choice; the rally's `name` rule (28 ASCII characters) |
| `description` | optional; as above; 400 characters |
| `[drive.course]` | needed; as `[course]` (`program`, `document`, `args`, `rules`) |
| `[[drive.stage]]` | 2 to 64, in the order driven; `course` or `stage` as above; `reversed = true` for a stage driven backwards; no `direction` |
| `[drive.arcade]` | optional; the keys of `[arcade]` (above) for this drive's arcade level, each over the rally's `[arcade]`; its refusals start with `drive N: ` |

A drive's stages are listed as the simulation drives them: each forwards, or backwards where it says `reversed = true`.
The stage set then decides the way the drive goes: in the simulation as listed, in the arcade every stage turned the
other way (a forwards stage goes backwards, a `reversed` one goes forwards; the order of the stages is the same). A stage
may come again, but not straight after itself. A drive's stage with a `direction` is refused (say `reversed`). A drive's
refusals start with `drive N: `:

- ``drive N: stage M: a stage of a drive has no `direction`: say `reversed = true` for a stage the drive goes through backwards (the stage set turns them all)``
- `drive 1: stage 1: course 20 is not one of the game's 36 stages`
- `drive 1: a course is built from 2 to 64 stages; this one has 1`
- `drive 2: stage 2: course 41 is stage 1 as well (a stage may come again, but not straight after itself)`

A file with other than six drives is refused:
``a rally of drives has 6 `[[drive]]`s; this one has N``.

### Limits

| What | Limit |
| --- | --- |
| rally id (file name) | 1 to 48 characters of `a-z 0-9 _ -` |
| `name` of a rally or drive | 1 to 28 plain ASCII characters |
| `description` | 1 to 400 characters |
| stages of a rally | 1 to 6 (2 to 64 for a rally with a `[course]`) |
| drives of a rally | exactly 6, each with 2 to 64 stages |
| `course.args` | at most 16; names 1 to 64 characters of `a-z 0-9 _`; numbers, switches and `"@setting"`s |
| rallies of all mods in force | 256 |

A mod whose rallies do not fit after the mods before it is left out with
`its N rallies do not fit: the mods before it add M and the game has room for 256 in all`.

### Where a rally shows

- The stage choice of the single rally and of the time trial lists the mods' rallies after the game's six. The
  championship does not list them.
- The arcade's level choice has an object on its carousel for each level the rallies make, after the game's six (up
  to 96 levels), turned through with Left and Right like the game's levels; a rally of six drives makes a level for
  each drive. `--level 7` on starts them from the command line, in the carousel's order.
- The second stage set and the arcade drive a rally's stages the other way round from its file, as they do the game's:
  a stage listed forward goes backwards there and a `reverse` one goes forwards. The records of a stage are apart by
  stage set already (the four tables of times), so the two ways keep their own.
- A network game offers the rallies of the session's mods only.

Records, the arcade's scores, replays and the maps are on [Mods in play](Mods-in-play).

### Examples

**Six game stages, mixed directions.** Mod `my_rallies`, file `rallies/tour.toml`.

<!-- example: rally mod=my_rallies id=tour -->

```toml
name = "Grand Tour"

[[stage]]
course = 41

[[stage]]
course = 66
direction = "reverse"

[[stage]]
course = 31

[[stage]]
course = 74
direction = "reverse"

[[stage]]
course = 52

[[stage]]
course = 23
```

**A rally of one stage, and one of three.** A rally need not have six stages: it has as many as its file lists, 1 to 6.
The menus count them ("stage 1/1", "stage 2/3"), the rally ends after its last stage, and its results, positions and
records are over the stages it has. In the arcade its last stage is raced like the sixth of a level of the game's: the
player can climb the whole field to the first place in it. Mod `my_rallies`, files `rallies/single.toml` and
`rallies/three.toml`.

<!-- example: rally mod=my_rallies id=single -->

```toml
name = "Single Stage"

[[stage]]
course = 41
```

<!-- example: rally mod=my_rallies id=three -->

```toml
name = "Three Stages"

[[stage]]
course = 41

[[stage]]
course = 66
direction = "reverse"

[[stage]]
course = 31
```

**A stage of the mod, a stage of another mod and four of the game.** Mod `mixed_tour`, file `rallies/mixed.toml`. The
mod holds the stage `stages/flat/`; `hills_pack` holds `stages/hills/`.

<!-- example: rally mod=mixed_tour id=mixed -->

```toml
name = "Mixed Tour"

[[stage]]
stage = "flat"

[[stage]]
stage = "hills_pack:hills"
direction = "reverse"

[[stage]]
course = 41

[[stage]]
course = 22
direction = "reverse"

[[stage]]
course = 63

[[stage]]
course = 51
```

Its `mod.toml` needs the other mod in `depends`:

<!-- example: manifest -->

```toml
id = "mixed_tour"
name = "Mixed Tour"
version = "1.0.0"
author = "A. Modder"
description = "A rally of the mod's own stage, a stage of hills_pack and four of the game's."
game = ">= 0.1"
depends = { hills_pack = ">= 1.0" }
```

**One drive** with `[course]`, args, rules, description and six stages one way. Mod `joined_tour`, file
`rallies/joined.toml`. Its own course builder is the program; the rules are bound to two settings of the mod.

<!-- example: rally mod=joined_tour id=joined -->

```toml
name = "Joined Tour"
description = "Six stages joined into one long drive, with no service between them."

[course]
program = "joined_tour:course_builder"

[course.args]
steps = 4
smooth = true

[course.rules]
damage = "@damage"
tyres = "@tyres"

[[stage]]
course = 41

[[stage]]
course = 42

[[stage]]
course = 43

[[stage]]
course = 44

[[stage]]
course = 45

[[stage]]
course = 46
```

The manifest declares the program and the two settings:

<!-- example: manifest -->

```toml
id = "joined_tour"
name = "Joined Tour"
version = "1.0.0"
author = "A. Modder"
description = "Six stages joined into one drive."
game = ">= 0.1"

[[programs]]
file = "programs/builder.wasm"
api = 1
kind = "course_builder"

[[settings]]
id = "damage"
label = "Damage"
kind = "choice"
choices = [
  { id = "stage", label = "As a stage" },
  { id = "half", label = "A half" },
  { id = "full", label = "Full" },
]
default = "stage"

[[settings]]
id = "tyres"
label = "Change tyres"
kind = "switch"
default = false
```

**A connected rally of your own.** Any mod can make its own connected rally: the road builder of the mod `connected`
joins any list of stages, of the game and of mods, in any order. This mod, `my_tour`, has one drive of three stages of
three countries (Wales 41, Kielder 63, the Isle of Man 22) and a second rally whose drive ends in a stage of the mod
`hills_pack`. The manifest names both mods in `depends` (the builder is `connected`'s, so `program` is
`connected:course_builder`); nothing else is needed, and the road is laid by the builder's own rules between each pair.

<!-- example: rally mod=my_tour id=three_lands -->

```toml
name = "Three lands"
description = "Wales, Kielder and the Isle of Man joined by generated road."

[course]
program = "connected:course_builder"

[[stage]]
course = 41

[[stage]]
course = 63

[[stage]]
course = 22
```

**A course that goes both ways and comes again.** Stages may go either way and be driven more than once. This drive
(`rallies/there_and_back.toml` of `my_tour`) goes through Wales 41 and 42 forwards, then comes back through 41
backwards and on into 42 forwards again. It is a course of its own, with its own joins document
(`my_tour__there_and_back_fwd`): the join from 41's finish to 42's start is one join wherever it comes, and the
joins from 42's finish to 41's finish and from 41's start to 42's start are two more.

<!-- example: rally mod=my_tour id=there_and_back -->

```toml
name = "There and back"

[course]
program = "connected:course_builder"

[[stage]]
course = 41

[[stage]]
course = 42

[[stage]]
course = 41
reversed = true

[[stage]]
course = 42
```

The second file, `rallies/lands_and_hills.toml`, is the same drive with a stage of another mod last. It gets its own
joins document, `my_tour__lands_and_hills_fwd` (see the drive's document under `[course]`):

<!-- example: rally mod=my_tour id=lands_and_hills -->

```toml
name = "Lands and hills"

[course]
program = "connected:course_builder"

[[stage]]
course = 41

[[stage]]
course = 63

[[stage]]
course = 22

[[stage]]
stage = "hills_pack:high_road"
```

<!-- example: manifest -->

```toml
id = "my_tour"
name = "My tour"
version = "1.0.0"
author = "A. Modder"
description = "Two connected rallies of my own."
game = ">= 0.1"
depends = { connected = ">= 1.0", hills_pack = ">= 1.0" }
```

The mod's page on the mods list (and the stage editor's list of modes) then offers "Joins: Three lands, forwards" and
"Joins: Lands and hills, forwards": the join editor opens on the built course of that drive, and what the player
changes is saved in the document named above (in the mod's folder; for a zipped mod, under `var/mods/connected/documents/`). With no hand joins yet the builder lays its
own, as it does for the connected rally.

**Six drives, 36 stages.** Mod `my_rallies`, file `rallies/six_drives.toml`. Each drive builds a course from the six
stages of one group with the builder of the mod `connected`, so the manifest has
`depends = { connected = ">= 1.0" }`. Every drive's arcade level has 85 rivals; the first drive's gives 0.85 of the
game's clock, the others the game's own.

<!-- example: rally mod=my_rallies id=six_drives -->

```toml
name = "Six Drives"

[arcade]
rivals = 85

[[drive]]
name = "Drive one"

[drive.course]
program = "connected:course_builder"

[drive.arcade]
clock = 0.85

[[drive.stage]]
course = 21
[[drive.stage]]
course = 22
[[drive.stage]]
course = 23
[[drive.stage]]
course = 24
[[drive.stage]]
course = 25
[[drive.stage]]
course = 26

[[drive]]
name = "Drive two"

[drive.course]
program = "connected:course_builder"

[[drive.stage]]
course = 31
[[drive.stage]]
course = 32
[[drive.stage]]
course = 33
[[drive.stage]]
course = 34
[[drive.stage]]
course = 35
[[drive.stage]]
course = 36

[[drive]]
name = "Drive three"

[drive.course]
program = "connected:course_builder"

[[drive.stage]]
course = 41
[[drive.stage]]
course = 42
[[drive.stage]]
course = 43
[[drive.stage]]
course = 44
[[drive.stage]]
course = 45
[[drive.stage]]
course = 46

[[drive]]
name = "Drive four"

[drive.course]
program = "connected:course_builder"

[[drive.stage]]
course = 51
[[drive.stage]]
course = 52
[[drive.stage]]
course = 53
[[drive.stage]]
course = 54
[[drive.stage]]
course = 55
[[drive.stage]]
course = 56

[[drive]]
name = "Drive five"

[drive.course]
program = "connected:course_builder"

[[drive.stage]]
course = 61
[[drive.stage]]
course = 62
[[drive.stage]]
course = 63
[[drive.stage]]
course = 64
[[drive.stage]]
course = 65
[[drive.stage]]
course = 66

[[drive]]
name = "Drive six"

[drive.course]
program = "connected:course_builder"

[[drive.stage]]
course = 71
[[drive.stage]]
course = 72
[[drive.stage]]
course = 73
[[drive.stage]]
course = 74
[[drive.stage]]
course = 75
[[drive.stage]]
course = 76
```

## Cars

| File | What it does |
| --- | --- |
| `cars/<NN>.toml`, `NN` two digits, 00 to 33 | changes one of the game's 34 cars: its figures and flags, its model, sounds and menu pictures |
| `cars/<mod>/<car>.toml` | the same for a car another mod adds |
| `cars/<id>.toml`, an id that is not only digits | adds a car made from one of the game's |

All change play. At most 14 new cars exist over all mods in force (`its N new cars do not fit: the mods before it
add M and the game has room for 14 in all`). A new car's name and description lines have text ids of their own, apart
from the rallies' 256. Every key, range and message is on [Car files](Car-files). One complete file of each:

<!-- example: car name=07 -->

```toml
# cars/07.toml: more power for car 07
[spec]
engine_top = 9000
torque_curve = [0.5, 0.55, 0.65, 0.8, 1.0, 1.0, 1.0, 0.95, 0.7]

[flags]
gets_mud = false
```

<!-- example: car name=sunrise -->

```toml
# cars/sunrise.toml: a new car made from car 3
[car]
name = "Sunrise"
model = 3
description = ["A clone of car 3", "with a bigger engine."]

[spec]
engine_top = 9500
```
