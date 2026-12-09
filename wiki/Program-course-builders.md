# Course builders

*Category: [Modding](Modding)*

A course builder is a program that makes a course: the game hands it a rally's stages, and it answers the
faces, textures, objects, sections and timed places of one drive. The connected rally is one: six stages
joined by road the program makes. This page says how a rally names a builder, what the builder is given and
must answer, how the build is kept, and what a replay holds. Writing and building a program is on
[Mod programs](Mod-programs); the raw API on [The API](Program-API).

## The rally side

A rally of a mod names a builder in its file (`rallies/<id>.toml`, every key on
[Rallies and cars](Mod-rallies-and-cars)):

<!-- example: rally mod=long_wales id=wales -->
```toml
name = "Long Wales"
description = "The six Welsh stages as one drive, with no service between them."

[course]
program = "connected:course_builder"   # <mod>:<kind>

[course.args]                          # numbers or switches the program is given
steps = 4

[course.rules]                         # how the race plays on the course
damage = "third"                       # "stage", "third", "half", "full", or "@setting"
tyres = true                           # the tyres change for each stage entered

[[stage]]                              # the six stages the course is built from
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

- `program` names the mod that holds the builder. That mod must be in force when the race starts, so a
  rally that uses another mod's builder lists that mod in its own `depends`.
- The six stages are the game's own, all driven the same way.
- The menus show the rally as **one drive**: one stage in the stage choice, one race in the arcade.
- A rally may instead have six `[[drive]]`s, each a course a builder makes from six stages.

The mod of the builder declares the module:

<!-- example: manifest -->
```toml
id = "my_builder"
name = "My builder"
version = "1.0.0"
author = "Your name"

[[programs]]
file = "programs/my_builder.wasm"
api = 1
kind = "course_builder"
```

## When the builder runs

| Moment | What happens |
| --- | --- |
| The stage is chosen on the stage page | The kept build is read. With none, the course is built there, a panel saying so; Escape stops it. |
| The race starts | The kept build is read, or the course is built while the loading bar shows the program's `progress`. |
| A replay of such a race is played | The same: the course is built again or read, and compared with the replay's. |
| An editor mode opens on the builder's course | The same, with the editor's records in the input ([Editor modes](Program-editor-modes)). |

A build runs on a worker thread, on a fresh instance of the module. A build that fails, runs out of its
limits, is cancelled or answers what the game refuses stops the race with the reason in a message and in
the log. Nothing is put in its place.

## What the builder is given

The input block (tags of `rc2k_program::tags::course_builder`):

| Record | Tag | Times | Holds |
| --- | --- | --- | --- |
| `IN_REVISION` | `0x0101` | once | `u32`: the build revision the game asks for. |
| `IN_STAGE` | `0x0102` | once for each stage, in order | `u32` the stage's number (the game's course number), `u8` the way (0 forwards, 1 backwards). |
| `IN_SETTING` | `0x0103` | once for each argument | `u8` the name's length, the name, `u8` the kind (0 switch, 1 number, 2 choice), `i64` the value. |
| `IN_TARGET`, `IN_HANDLER`, `IN_ENTRY`, `IN_EDIT_BASE`, `IN_EDIT_PACK`, `IN_RACE_PLAN` | `0x0104` .. `0x0109` | | The editor's records: [Editor modes](Program-editor-modes). A builder with no editor mode never sees them. |

The rally's `[course.args]` arrive as `IN_SETTING` records: at most 16, each a name of `a-z`, `0-9` and
`_` up to 64 characters, with a whole number or a switch.

The builder reads what it needs with `read`: the stages' courses and settings, the maps, the texture info,
the object models, and the files of its own mod under `programs/`
([what a program may read](Program-API#what-a-program-may-read)).

### The stages as they will be raced

A builder's `read` of a game stage's course (`srclvls/level<NN>/cdat00c`) gives the course **as it will be raced**: with
the edit lists of the mods in force applied ([The edit list](Mod-stages#the-edit-list)), in the mods' order and under
the rules a race applies them. With no mod's list for the stage the course is the game's, byte for byte. A list that
does not fit the course makes the read fail (`not found`) and the reason is in `rc2k.log`, as the same list refuses the
stage's own load. The stage's `localdat`, a mod's own stage (`stages/<id>/cdat00c`) and every other file are read as
they are; only the game's stages have edit lists.

The player is told which mods' edits a build includes, never left to guess:

- The **stage page** of the rally has a line under the description, `Built with the edits of: <mod name> (stages 41,
  43)`, naming each mod (in the mods' order) with the stages of the rally it edits; nothing when none does. The panel
  that says the route is being built carries the same line.
- The stage editor's **Item panel** (under the stage line) and its **status line** after a build or a rebuild say the
  same for the course a mode opened.
- The race's log has it too (`race::program_course: <rally>: Built with the edits of: ...`).

Turning such a mod on or off, or changing its edit list, builds the course again: the kept build holds the course
file as read (edits in), so the key changes ([The kept build](#the-kept-build)), and the stage page's map is made
again. The records of a mod's rally follow as well: an edit list is a file that decides play, so it is in the
race fingerprint the rally's records are kept under ([Mods in play](Mods-in-play#a-mods-rallies)). In a network game
the host's mods that change play are the players' set, edit lists included, so everyone builds the same course
([Mods in play](Mods-in-play#network-games)). A program of the interface kind (HUD pieces, menus) reads the stages
as they are.

## What the builder answers

The output block. The course, the sections and the places are needed, and a bank for each bank a section
names; the rest are for a course that goes beyond one stage's
tables.

| Record | Tag | Holds |
| --- | --- | --- |
| `OUT_COURSE` | `0x0181` | The course: a [course file](Course-files), plain or [extended](Course-files#the-extended-course-format). Up to 64 MB. |
| `OUT_BANK` | `0x0182` | Once for each bank, in the bank's number: a `u32` sky slot, then stage preferences (a `localdat`, its exact size). A bank is a look. |
| `OUT_SECTIONS` | `0x0183` | A `u32` count, then for each section three `u32`: first checkpoint, last checkpoint, bank. |
| `OUT_PLACES` | `0x0184` | The timed places: a `u32` count, then for each a `u8` role (0 start, 1 split, 2 finish) and a `u32` checkpoint. |
| `OUT_REPORT` | `0x0185` | The report: UTF-8 text, lines ended by a newline, no other control character, up to 64 KB. |
| `OUT_PREFS` | `0x0186` | The preferences the race loads, in place of the stage's `localdat`. |
| `OUT_TEXTURES` | `0x0187` | The course's one texture table, up to 1024 entries. |
| `OUT_SLOTS`, `OUT_PICTURES` | `0x0188`, `0x0189` | Object slots and pictures beyond the stage's lists. |
| `OUT_SHEET` | `0x018A` | A fade sheet, once for each. |
| `OUT_INFO`, `OUT_TEXTURE_RECORDS` | `0x018B`, `0x0192` | Texture info records the game's own info has none of. |
| `OUT_MAP` | `0x018C` | The route's map, as tiles. |
| `OUT_TIMED` | `0x018D` | The timed places with the stage each belongs to. |
| `OUT_ORIGINS`, `OUT_SKIPPED`, `OUT_PLAN_TARGET`, `OUT_PLAN_ENTRY` | `0x018E` .. `0x0191` | For an editor mode: [Editor modes](Program-editor-modes). |

The typed forms of the optional records are in `rc2k_program::built`.

Every part is checked before any of it is used: the course as a course file is, every count against its
limit and against the bytes, every checkpoint and texture a record names against the course. A result that
is not exactly what the format says is refused, and the message says what was wrong after the word
"returned": `returned a result that has no sections`.

What the game makes of a good result:

- The race is a **single stage** on the built course. Its best times are the rally's own.
- The sections go to [Course sections](Course-sections): each stretch has its bank's look, which holds for
  three quarters of the stretch and changes into the next one's over the rest.
- The timed places are the stage's start, splits and finish, up to 256. The progress bar has a part
  between every two.
- The stage page shows the route's map when the result has one.
- The course may be longer than a course file's room: it is held in memory, up to 64 MB.

## Rules of the race

`[course.rules]` of the rally says how the car plays over a course of several stages:

| Rule | Values | Meaning |
| --- | --- | --- |
| `damage` | `"stage"` (when left out) | The car wears over the whole course as it would over one stage. |
| | `"third"`, `"half"` | Every stage of the course wears at that part of what it does alone. |
| | `"full"` | Every stage wears as it does alone. |
| `tyres` | `false` (when left out), `true` | Whether the car's tyres change for each stage entered. |

Either may be `"@id"`: a setting of the rally's mod, read when the stage is chosen
([a rally rule bound to a setting](Mod-settings#a-rally-rule-bound-to-a-setting)).

## The kept build

A build may take half a minute, so the game keeps what a program built, in `var/cache/programs`. The
second start of the same rally reads it instead of running the program.

| File | Holds | Named by |
| --- | --- | --- |
| `<inputs key>.deps` | The game files the program read: each path with the SHA-256 of what it got, or a mark for a file that was not there. | The SHA-256 of the kind, the API version, the module, the game's host revision and the input block. |
| `<build key>.bin` | The program's output block. | The inputs key and every file read with its hash. |

- A start finds the list by the inputs key, hashes the files again, and takes the result only if each is
  what it was. Change a stage, a mod's edit list of a stage the program reads, a model, the mod's own data or the
  program, and the kept build is not used.
- A kept result is checked as a fresh one is.
- Each file ends in its own hash and names its key. A short, altered, other-version or misnamed file is a
  miss, with the reason in `rc2k.log`: never a crash, never used.
- The folder holds at most 8 builds and 1 GB; the oldest go first. Files are written whole or not at all,
  and nothing is written for a build that failed.

So a builder must be **a function of its input and the files it reads**. It has no clock and no random
numbers, and each build starts from a fresh instance: the same input gives the same course, on every
machine.

## Replays

A race on a built course is recorded as any race is, with one more section in the replay (`PROG`): the
mod, the rally, the module's hash, the API version and host revision, the arguments, the stages with their
ways, and the SHA-256 of the program's output. A replay holds no course bytes.

Playing it builds the course again, or reads the kept build, and refuses with the reason when:

| Reason shown | Cause |
| --- | --- |
| the mod is not switched on | The builder's mod is not in force. |
| `was made with another version of the program of <mod> ...` | The module is not the one the race was made with. |
| `was made with another revision of the game's program host ...` | The game's side of the API changed. |
| `was made on a course that the program of <mod> built from other files ...` | The stages, models or the mod's data are not what they were. |

A replay with a `PROG` section has the modded version number, so a game that does not know it refuses the
file. The format is on [Replay files](Replay-files).

Since the module is in the mod's fingerprint, a new build of the builder is another mod to replays, saved
games, records and network games ([Mods in play](Mods-in-play)). Keep the module of a released version.

## A builder and the stage editor

An editor mode of the mod's interface program may name the builder as its source. The player then opens
the stage editor on the built course, and the mode's document changes how it is built: entries that go into
the build, and entries applied to the finished course in a second, quick call. See
[Editor modes](Program-editor-modes#two-phases-on-a-built-course).

A race on a course the builder makes first asks the builder for its plan (`IN_RACE_PLAN`). A builder that answers with no target, or an empty one, is built in one call as usual. A builder that fails while giving its plan, or answers with something that is not a plan, is **refused**: the race does not start, and the player is told "The course of <rally> could not be built" with the reason (the reason is in the program log too). The game does not fall back to building the course in one call.

## The samples

| Source | What it is |
| --- | --- |
| `tools/programs/flat_report` | The skeleton: reads a file, reports, builds nothing. |
| `tools/programs/rebuild_test` | A small builder with an editor mode and a second phase. |
| `tools/programs/connected_builder` | The connected rally's builder ([internals](Connected-rally-internals)). |

Code: `rc2k_program/src/tags.rs` and `built.rs` (the records), `rc2k_core/src/programs/output.rs` (the
input and the result's checks), `prepared.rs` (the result made ready for the race), `key.rs` and `cache.rs`
(the kept build), `record.rs` (the replay's section), `src/programs/course_build.rs` (the build).
