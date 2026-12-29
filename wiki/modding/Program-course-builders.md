# Course builders

*Category: [Modding](Modding)*

A course builder is a program that builds the course a race is driven on, from stages' files. The game hands it a
rally's stages, and it answers the faces, textures, objects, sections and timed places of one drive. What a builder makes
of its stages is its own business: one of them chosen by an argument, several in a row, parts of each, a route decided by
a seed. [A whole builder](#a-whole-course-builder-from-start-to-finish), at the end, goes from its files to a race. Writing and building a program is on
[Mod programs](Mod-programs); the raw API on [The API](Program-API). The largest builder, which joins six stages by road
it makes, is [the connected rally's](Connected-rally-internals).

## The rally side

A rally of a mod names a builder in its file (`rallies/<id>.toml`, every key on
[Rallies and cars](Mod-rallies-and-cars)), or an interface program starts a race on the builder's course with stages
and numbers of its own ([A course a program builds](Program-races#a-course-a-program-builds)). A rally file:

<!-- example: rally mod=long_wales id=wales -->
```toml
name = "Long Wales"
description = "The six Welsh stages as one drive, with no service between them."

[course]
program = "connected:course_builder"   # <mod>:<kind>

[course.args]                          # numbers, switches or "@setting"s the program is given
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
- The 2 to 64 stages are stages of the game or of mods, all driven the same way. A stage may come more than once,
  but not straight after itself.
- The menus show the rally as **one drive**: one stage in the stage choice, one race in the arcade.
- A rally may instead have six `[[drive]]`s, each a course a builder makes from 2 to 64 stages.
- `[course.args]` gives the builder up to 16 named values. A value may be a whole number, a switch (`true` or `false`,
  given as 1 or 0) or `"@setting"`: a setting of the rally's own mod. A bound value is the setting's value when the rally
  is picked: a switch 1 or 0, a slider its number, a choice the number of the chosen choice, counted from 0. The numbers
  the builder is given are recorded with replays and with the kept build, as the rules bound to settings are
  ([a rally rule bound to a setting](Mod-settings#a-rally-rule-bound-to-a-setting)). A setting the mod does not declare
  refuses the rally file: `` `course.args.<name>` is bound to `@<id>`, which the mod does not declare ``.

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
| A program starts a race on the builder's course (`CourseRef::Source`) | The same, when the game takes the program's answer, before the race starts. A build that fails or is stopped refuses the race: the program is told the reason in `race.refused` ([A course a program builds](Program-races#a-course-a-program-builds)). |
| The race starts | The kept build is read, or the course is built while the loading bar shows the program's `progress`. |
| A replay of such a race is played | The same: the course is built again or read, and compared with the replay's. |
| A network race on the builder's course starts | Every machine builds it (or reads its kept build) from the host's order, the loading screen showing each player's share; the race starts once every machine's course has the host's hash ([Network play](Network-play#a-course-a-mods-program-builds)). |
| An editor mode opens on the builder's course | The same, with the editor's records in the input ([Editor modes](Program-editor-modes)). |

A build runs on a worker thread, on a fresh instance of the module. A build that fails, runs out of its
limits, is cancelled or answers what the game refuses stops the race with the reason in a message and in
the log. Nothing is put in its place.

## What the builder is given

A builder is one function, `fn(BuildIn) -> Result<Course, Failure>`, made into a program by one macro,
`rc2k_program::course_builder!(build_course);`. The crate reads what the game sends into a `BuildIn` and writes the
`Course` the function returns as the game reads it. The whole of a builder is at the end of this page. A `BuildIn` has:

| Field | Holds |
| --- | --- |
| `stages` | The rally's stages, in the order of its file (2 to 64; 1 to 64 for a race a program starts), each a `StageIn`: `number`, the stage's number in the game (the course number the rally file names; for a stage of a mod, the game's stage it is driven as); `backwards`, whether it is driven from its finish to its start; `mod_stage`, for a stage of a mod the name of its folder in the mod. |
| `args` | The rally's `[course.args]` (or the numbers of the race a program starts), at most 16, each a name and a whole number. `job.arg("name")` is the value of one, if the rally gives it. Empty in the first phase of a build in two phases, which is kept by the stages, the target and the entries alone. |
| `document` | In a race built in one call: the key of the document the rally keeps this drive's hand work in, when it has one (below). In a build in two phases it is `None`, and the same key is `editor.target`. `None` for a race a program starts. |
| `editor` | The entries of a stage editor mode's document, in the editor and in a race on a drive whose document has entries: [Editor modes](Program-editor-modes#two-phases-on-a-built-course). A builder with no editor mode has `None`, and so has a race a program starts. |
| `revision` | The build revision the game asks for (1 today). A builder written for another returns `Err`. |

A stage names its files: `stage.course_file()` is the path of its course file (`srclvls/level41/cdat00c` for the game's
stage 41, `stages/<name>/cdat00c` for a stage of a mod) and `stage.preferences_file()` the path of its preferences
(`files/levels/level41/localdat`, `stages/<name>/localdat`). The builder reads what it needs with `guest::read_file`: the
stages' courses and preferences, the maps, the texture info, the object models, and the files of its own mod under
`programs/` ([what a program may read](Program-API#what-a-program-may-read)). `guest::progress(done, total)` moves the
loading bar, and answers an error when the player cancelled.

**The drive's document** is the file of hand work a drive keeps: the rally file names it (`document`) or the game makes it
from the mod, rally and drive ([Rallies and cars](Mod-rallies-and-cars#course-a-course-a-program-builds)).

### The stages as they will be raced

A builder's `read` of a game stage's course (`srclvls/level<NN>/cdat00c`) gives the course **as it will be raced**: with
the edit lists of the mods in force applied ([The edit list](Mod-stages#the-edit-list)), in the mods' order and under
the rules a race applies them. With no mod's list for the stage the course is the game's, byte for byte. A list that
does not fit the course refuses the build: the player is told `the edit lists of stage 41 do not fit its course`
with the reason, which is in `rc2k.log` too, as the same list refuses the stage's own load. The stage's `localdat`, a mod's own stage (`stages/<id>/cdat00c`) and every other file are read as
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
([Mods in play](Mods-in-play#network-games)); the arguments and rules are the host's, and the hashes of the courses
built are compared before the race starts. A builder has nothing else to read (no clock, no random numbers), so every machine builds
the same course. Only a course builder reads stages: an interface program (HUD pieces, menus) reads none.

### What the crate reads and writes for you

The input and the output are blocks of records, which a program in Rust never handles. This is the wire reference, for a
program in another language and for reading the crate's own source. The input block (tags of
`rc2k_program::tags::course_builder`):

| Record | Tag | Times | Holds |
| --- | --- | --- | --- |
| `IN_REVISION` | `0x0101` | once | `u32`: the build revision the game asks for. |
| `IN_STAGE` | `0x0102` | once for each stage, in order (2 to 64) | `u32` the stage's number (the game's course number; for a stage of a mod, the game's stage it is driven as), `u8` the way (0 forwards, 1 backwards), and for a stage of a mod `u8` the length of its folder's name and the name: the builder reads its files as `stages/<name>/cdat00c`, `localdat` and `map.sq`. |
| `IN_SETTING` | `0x0103` | once for each argument | `u8` the name's length, the name, `u8` the kind (0 switch, 1 number, 2 choice), `i64` the value. |
| `IN_TARGET`, `IN_ENTRY`, `IN_EDIT_BASE`, `IN_EDIT_PACK`, `IN_RACE_PLAN` | `0x0104`, `0x0106` .. `0x0109` | | The editor's records: [Editor modes](Program-editor-modes). A builder with no editor mode never sees them. |
| `IN_DOCUMENT` | `0x010A` | once, in a race's input, when the drive has one | The key (`a-z 0-9 _ -`, up to 48) of the document the rally keeps the drive's hand work in, the way included (`wales_fwd`): the rally file names it (`document`) or the game makes it from the mod, rally and drive ([Rallies and cars](Mod-rallies-and-cars#course-a-course-a-program-builds)). The editor's records of a build opened on a target carry the target as before; the stages are in `IN_STAGE` there too. |

The rally's `[course.args]` arrive as `IN_SETTING` records: at most 16, each a name of `a-z`, `0-9` and
`_` up to 64 characters, with a whole number (a switch is 0 or 1, and a bound setting is its number, above).

## What the builder answers

A builder returns a `Course`: make one with `Course::new(course_file)`, with the course file as read, then add to it:

| Part | How | Holds |
| --- | --- | --- |
| `banks` | `course.banks.push(Bank::new(sky_slot, &preferences))` | A look: the object slot the sky is drawn from (1 to 255) and the preferences of a stage's `localdat`. 1 to 64. |
| `sections` | `course.sections.push(Section::new(first, last, bank))` | A stretch of the road, from its first checkpoint to its last, driven with the bank of that number from 0. At least one. |
| `lines` | `course.lines.push(Line::new(LineRole::Start \| Split \| Finish, checkpoint))` | The timed lines: a start, any number of splits, a finish, at rising checkpoints. At most 256. |
| `report` | `course.report = text` | A text for the game's log about what was built. May be empty. |
| `parts` | `course.parts` | What a course of more than one stage may need beyond these: the optional records of the next table. |

### What the crate writes for you

The same, as the records of the output block. The course, the sections and the places are needed, and a bank for each
bank a section names; the rest are for a course that goes beyond one stage's tables.

| Record | Tag | Holds |
| --- | --- | --- |
| `OUT_COURSE` | `0x0181` | The course: a [course file](Course-files), plain or [extended](Course-files#the-extended-course-format). Up to 64 MB. |
| `OUT_BANK` | `0x0182` | Once for each bank, in the bank's number: a `u32` sky slot (1 to 255, an object slot of the stage's table: slot 0 is refused), then stage preferences (a `localdat`, its exact size). A bank is a look. |
| `OUT_SECTIONS` | `0x0183` | A `u32` count, then for each section three `u32`: first checkpoint, last checkpoint, bank. |
| `OUT_PLACES` | `0x0184` | The timed places: a `u32` count, then for each a `u8` role (0 start, 1 split, 2 finish) and a `u32` checkpoint. |
| `OUT_REPORT` | `0x0185` | The report: UTF-8 text, lines ended by a newline, no other control character, up to 64 KB. |
| `OUT_PREFS` | `0x0186` | The preferences the race loads, in place of the stage's `localdat` (its exact size). Left out, the first bank's are the race's. |
| `OUT_TEXTURES` | `0x0187` | The course's one texture table, up to 1024 entries. The pictures of its kinds past the first 256 are loaded with the stage, so the stage's picture lists must have room for them; the pictures the result loads itself as `OUT_PICTURES` (kinds from `EXTRA_FIRST_KIND`) need no place there. A course the lists cannot hold is refused (see [Mod refusals](Mod-refusals#programs)). |
| `OUT_SLOTS`, `OUT_PICTURES` | `0x0188`, `0x0189` | Object slots (up to 256) and pictures beyond the stage's lists (up to 192, `built::MOST_PICTURES`). |
| `OUT_SHEET` | `0x018A` | A fade sheet, once for each: up to 48, one for each picture 2000 to 2047 (`built::SHEET_PICTURES`). |
| `OUT_INFO`, `OUT_TEXTURE_RECORDS` | `0x018B`, `0x0192` | Texture info records the game's own info has none of. |
| `OUT_MAP` | `0x018C` | The route's map, as tiles. |
| `OUT_NO_MAP` | `0x0195` | Never with `OUT_MAP`: why the course has no map of its own though it should have one (`built::Parts::no_map`; one line of plain text, 1 to 240 bytes). The game shows a notice naming the mod, the course and this reason, and races the course with its first stage's map. A course with neither record lies on its first stage's ground and takes that stage's map, told only in the log. |
| `OUT_TIMED` | `0x018D` | The timed places with the stage each belongs to: when given, one for each place of `OUT_PLACES`, at the same checkpoints and in the same order. |
| `OUT_ORIGINS`, `OUT_SKIPPED`, `OUT_PLAN_TARGET`, `OUT_PLAN_ENTRY` | `0x018E` .. `0x0191` | For an editor mode: [Editor modes](Program-editor-modes). |
| `OUT_FACE_PICTURES` | `0x0194` | Faces that carry picture corners of their own (`built::FacePicture`: a `u32` count, then for each the face's number and its four corners' u, v as `u32` in 2^-24 of a page; rising, each face once): a face cut out of a tile shows its part of the picture. The game puts them in the course's `FPIC` section ([Course files](Course-files#the-extended-course-format)); with a course that is a container already they are refused. |
| `OUT_PLAN_MODE_DOCUMENTS` | `0x0193` | A plan's answer, empty, with `OUT_PLAN_TARGET` and no `OUT_PLAN_ENTRY`: the game reads the entries from the target's documents of the mod's modes on a built course (above). |

The typed forms of the optional records are in `rc2k_program::built` (`course.parts`).

What the needed records hold, to the byte:

- **Checkpoints** are counted along the route that is driven: 0 is the first checkpoint of the course's
  forwards chain (the marker whose byte `0x26` is 1), 1 the one its link names, and so on
  ([the route](Course-files#checkpoints-the-route)). A course meant to be driven backwards is answered with
  that way as its forwards chain.
- **`OUT_BANK`**: the sky slot is an object slot of the stage's table of objects, as `sky` of a section is
  ([Course sections](Course-sections)): 1 is the stage's own sky. Any slot from 1 to 255 may be named (a builder may put
  another stage's sky in a slot past 63, as the connected rally does); slot 0, no object, is refused. The
  preferences are exactly `0x206C` (8300) bytes: a `localdat` of the game's that is shorter (a few stop at
  `0x2038`) is filled up with zeros.
- **`OUT_SECTIONS`**: the sections follow each other (each begins after the one before ends), each from its
  first to its last checkpoint, both inside the route; the bank is the number of an `OUT_BANK` record, from 0.
- **`OUT_PLACES`**: at least two, at rising checkpoints: a start (role 0), any number of splits (1), a finish
  (2).

Every part is checked before any of it is used: the course as a course file is, every count against its
limit and against the bytes, every checkpoint and texture a record names against the course. A result that
is not exactly what the format says is refused, and the player reads what was wrong:
`The course of <rally> could not be built: the program returned something the game refuses: it is a result that has no sections`.

### What the game makes of a good result


- The race is a **single stage** on the built course. Its best times are the rally's own.
- The sections go to [Course sections](Course-sections): each stretch has its bank's look, which holds for
  the first half of the stretch and changes into the next one's over the second half.
- The timed places are the stage's start, splits and finish, up to 256. The progress bar has a part
  between every two (its sections do not cut it), as far as its 64 parts reach: [Mods in play](Mods-in-play).
- The stage page shows the route's map when the result has one; when it has none, the first stage's picture, with a
  notice when the result says why (`OUT_NO_MAP`).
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
| `<inputs key>.deps` | The mod and the route the build is of, the SHA-256 of its output (the course a replay names), and the game files the program read: each path with the SHA-256 of what it got, or a mark for a file that was not there. | The SHA-256 of the kind, the API version, the module, the game's host revision and the input block. |
| `<build key>.bin` | The program's output block. | The inputs key and every file read with its hash. |

- A start finds the list by the inputs key, hashes the files again, and takes the result only if each is
  what it was. Change a stage, a mod's edit list of a stage the program reads, a model, the mod's own data or the
  program, and the kept build is not used.
- A kept result is checked as a fresh one is.
- Each file ends in its own hash and names its key. A short, altered, other-version or misnamed file is a
  miss, with the reason in `rc2k.log`: never a crash, never used.
- Files are written whole or not at all, and nothing is written for a build that failed. When a build cannot
  be written (the disk is full), the player is told once and the race goes on; the course is built again next
  time.

What stays in the folder goes by **route**: the mod and what was asked of it (the rally's stages and their
ways, the arguments and settings that change the build, the document's name). The builds of one route are
versions of one course: the program, a file it reads or the join editor's entries changed between them.

- The build used last of every route is kept for as long as its mod is installed, switched on or not, however
  many routes there are. A build of the connected rally is 15 to 35 MB, so its drives, each way, take about
  400 MB together, and up to twice that where a drive's two phases are both kept.
- The older builds of a route are extras, for an undone step in the join editor or a replay of the course as
  it was: the 3 used last of each route, while the whole folder stays under 2 GB. An extra never costs a
  route its newest build, and a row of edits in the join editor leaves the last one and three before it.
- A build whose mod is no longer installed goes when the game next starts or next keeps a build; so does a
  file the game cannot read or that leads nowhere. Nothing goes for its mod while the mods folder cannot be
  read, or in a run started with `--no-mods`.
- The folder may be deleted at any time, whole or in part: the only cost is that the courses are built again.

So a builder must be **a function of its input and the files it reads**. It has no clock and no random
numbers, and each build starts from a fresh instance: the same input gives the same course, on every
machine.

Its arithmetic is the same everywhere too. A float operation has one result on every processor, and where
processors differ, in the sign and the payload of a result that is **not a number** (zero divided by zero, the
root of a negative, infinity less infinity), the game gives the program one fixed value, whichever of its two
engines runs it. So a network race's machines build the same bytes whether they are 32-bit or 64-bit, x86 or ARM.
The rule that is left to the builder: **no number that is not a number goes into the course**. The game refuses
a face normal that is not finite; a coordinate or a size made from one is a broken course on every machine alike.

## Replays

A race on a built course is recorded as any race is, with one more section in the replay (`PROG`): the
mod, the rally, the module's hash, the API version and host revision, the arguments, the stages with their
ways, and the SHA-256 of the program's output. A replay holds no course bytes.

Playing it first looks for a kept build whose output has that hash, among all those in `var/cache/programs`
(whatever module, inputs or files made it, found by the hashes the lists hold): one found is played, counts as
used (the folder keeps it as its route's newest), and nothing below is asked. Otherwise it builds the course
again, or reads the kept build of the inputs as they are now, and the hash of what is built decides: the
recorded course is played without a question, whatever else of the mod changed (another module or host
revision that builds the very course is only noted in the log, `... ; the course built decides`). It is
refused with the reason when:

| Reason shown | Cause |
| --- | --- |
| the mod is not switched on | The builder's mod is not in force. |
| `was made on a course that the program of <mod> built from other files ...` | The course built is not the recorded one: the stages, models, the program or the mod's data (the hand work of that course's documents) are not what they were. |

Instead of the last the player is asked whether to watch it anyway ("the course My Mod builds is not the one
the race was driven on"). On Yes the difference is told in the log (`... ; played as the player chose`) and
the course built now is played; on No it is refused as above.

A replay with a `PROG` section has the modded version number, so a game that does not know it refuses the
file. The format is on [Replay files](Replay-files).

Since the module is in the mod's fingerprint, a new build of the builder is another mod to saved games,
records and network games ([Mods in play](Mods-in-play)); a replay is decided by its course's hash alone.
Keep the module of a released version.

## A builder and the stage editor

An editor mode of the mod's interface program may name the builder as its source. The player then opens
the stage editor on the built course, and the mode's document changes how it is built: entries that go into
the build, and entries applied to the finished course in a second, quick call. See
[Editor modes](Program-editor-modes#two-phases-on-a-built-course).

A race on a course the builder makes is built as the editor builds it when the drive's document has entries: the
game reads the document the editor saved and calls the builder for the two phases, so the course raced is the course
edited ([Editor modes](Program-editor-modes#two-phases-on-a-built-course)). A drive whose document has no entries is
built in one call, with `job.editor` `None`.

On the wire the game first asks the builder for its plan (`IN_RACE_PLAN`, with `IN_DOCUMENT`): which document its
build reads. `course_builder!` answers it without calling the builder's function: the drive's document, with
`OUT_PLAN_MODE_DOCUMENTS` (the game reads the entries from the documents of the mod's modes on a built course). A
program in the raw form may answer the entries itself (`OUT_PLAN_ENTRY`, a document it reads from its own files), or
no target, or an empty one, to be built in one call. A program that fails while giving its plan, or answers with
something that is not a plan, is **refused**: the race does not start, and the player is told "The course of <rally>
could not be built" with the reason (the reason is in the program log too). The game does not fall back to building
the course in one call. While the plan is asked for (the first call also makes the program ready to run, which takes a
while on a slow computer), the loading screen stays up as during the build: Escape stops it, and in a network race
the others see this machine's progress.

## A whole course builder, from start to finish

A mod `pick_stage` whose builder answers one of the rally's stages as the whole course; the
rally says which with an argument. The program is built as the first program is
([Mod programs](Mod-programs#a-first-program)): the same `Cargo.toml` with the name `pick_stage`, the same build
command, and the module copied to `mods/pick_stage/programs/pick_stage.wasm`.

`mod.toml`, in the mod's folder, declares the program:

<!-- example: manifest -->
```toml
id = "pick_stage"
name = "Pick a stage"
version = "1.0.0"
author = "Your name"

[[programs]]
file = "programs/pick_stage.wasm"
api = 1
kind = "course_builder"
```

`rallies/either.toml` is a rally that names the builder, two stages and one argument:

<!-- example: rally mod=pick_stage id=either -->
```toml
name = "Either stage"
description = "One of two Welsh stages: the mod's program says which."

[course]
program = "pick_stage:course_builder"

[course.args]
stage = 2          # the builder's argument: which of the stages below is driven

[[stage]]
course = 41        # the game's stage 41

[[stage]]
course = 42
```

`src/lib.rs` is the builder. It reads its argument and its stages from the `BuildIn`, reads
the chosen stage's two files from the game, and returns them as a `Course`:

```rust
use rc2k_program::builder::{Bank, BuildIn, Course, Line, LineRole, Section};
use rc2k_program::guest::{self, Failure};

/// The object slot a stage draws its own sky from.
const STAGE_SKY: u32 = 1;

/// Called by the game when it needs the course of a rally that names this builder.
fn build_course(job: BuildIn) -> Result<Course, Failure> {
    // `[course.args] stage = 2` of the rally file: which stage to drive, counted from 1.
    let wanted = job.arg("stage").ok_or("the rally gives no `stage` argument")?;
    // The rally's `[[stage]]`s, in the file's order.
    let stage = usize::try_from(wanted - 1)
        .ok()
        .and_then(|index| job.stages.get(index))
        .ok_or_else(|| format!("the rally has no stage {wanted}"))?;

    // The loading bar: none of two steps done.
    guest::progress(0, 2)?;
    // The stage's course file (its faces, objects and checkpoints)...
    let course_file = guest::read_file(&stage.course_file())?;
    guest::progress(1, 2)?;
    // ...and its preferences (its light, its fog, its sounds).
    let preferences = guest::read_file(&stage.preferences_file())?;

    // The checkpoints along the road, and which of them are timed (the start line, the
    // splits, the finish line).
    let route = route_of(&course_file, stage.backwards)?;

    let mut course = Course::new(course_file);
    // One look for the whole course: the stage's own sky and preferences...
    course.banks.push(Bank::new(STAGE_SKY, &preferences));
    // ...from the first checkpoint to the last.
    course.sections.push(Section::new(0, route.checkpoints - 1, 0));
    // The first timed checkpoint is the start line, the last the finish, the others splits.
    for (index, checkpoint) in route.timed.iter().enumerate() {
        let role = if index == 0 {
            LineRole::Start
        } else if index + 1 == route.timed.len() {
            LineRole::Finish
        } else {
            LineRole::Split
        };
        course.lines.push(Line::new(role, *checkpoint));
    }
    // A line for the game's log.
    course.report = format!("stage {} of the rally, {} checkpoints\n", wanted, route.checkpoints);
    guest::progress(2, 2)?;
    Ok(course)
}

/// What `build_course` needs to know of a course file's road.
struct Route {
    /// How many checkpoints the road has.
    checkpoints: u32,
    /// The timed ones, counted along the road from 0.
    timed: Vec<u32>,
}

/// Walks the chain of checkpoints of a course file (the wiki's page "Course files" has the
/// format): each checkpoint is a face that names the next one.
fn route_of(course_file: &[u8], backwards: bool) -> Result<Route, Failure> {
    const HEADER_BYTES: usize = 0x100;
    const CELL_BYTES: usize = 0x20;
    const FACE_BYTES: usize = 0x40;
    /// A face that is a marker, and the two kinds of marker that are checkpoints.
    const MARKER: u8 = 0xFF;
    const CHECKPOINT_FORWARDS: u8 = 0x3E;
    const CHECKPOINT_BACKWARDS: u8 = 0x3D;
    /// Where a checkpoint's face keeps the number of the next one, and what it is.
    const NEXT_AT: usize = 0x0C;
    const ROLE_AT: usize = 0x26;
    const ROLE_FIRST: u8 = 1;
    const ROLE_TIMED: u8 = 2;

    let number_at = |at: usize| -> Result<usize, Failure> {
        let bytes = course_file.get(at..at + 4).ok_or("the course file is cut short")?;
        Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize)
    };
    let cells = number_at(4)?;
    let faces = number_at(8)?;
    let faces_at = HEADER_BYTES + cells * CELL_BYTES;
    let kind = if backwards { CHECKPOINT_BACKWARDS } else { CHECKPOINT_FORWARDS };
    let face = |n: usize| course_file.get(faces_at + n * FACE_BYTES..faces_at + (n + 1) * FACE_BYTES);
    let is_checkpoint = |n: usize| face(n).is_some_and(|f| f[0] == MARKER && f[1] == kind);

    let mut at = (0..faces)
        .find(|&n| is_checkpoint(n) && face(n).is_some_and(|f| f[ROLE_AT] == ROLE_FIRST))
        .ok_or("the course has no first checkpoint")?;
    let mut route = Route { checkpoints: 0, timed: Vec::new() };
    let mut seen = vec![false; faces];
    while at < faces && is_checkpoint(at) && !seen[at] {
        seen[at] = true;
        if face(at).is_some_and(|f| f[ROLE_AT] == ROLE_TIMED) {
            route.timed.push(route.checkpoints);
        }
        route.checkpoints += 1;
        at = number_at(faces_at + at * FACE_BYTES + NEXT_AT)?;
    }
    if route.timed.len() < 2 {
        return Err("the stage has no start and finish".into());
    }
    Ok(route)
}

// Connects `build_course` to the game.
rc2k_program::course_builder!(build_course);
```

### What the game does with it

1. **The player picks the rally.** On the stage page the game looks for a kept build of this
   course (the same program, the same stages and arguments, the same files read). With none
   it starts a fresh copy of the program on a worker thread and calls `build_course`; a panel
   says the course is being built and shows `guest::progress`.
2. **The builder returns.** The game checks every part of the `Course` (`Course` says
   what is refused) and keeps the answer on disk with the list of the files the builder read.
3. **The race starts.** The game reads the kept build and loads it as it loads a stage: no
   program runs. If a file the builder read has changed since, the course is built again.
4. **A replay of the race** holds the rally's stages and arguments and a hash of the course,
   never the course: playing it reads a kept build of that course or builds the course again,
   and refuses to play when the course is not the one that was raced (unless the player chose
   to watch it anyway).

So a builder must be a function of its `BuildIn` and of the files it reads: it has no
clock and no random numbers, and nothing stays in its memory from one build to the next.

## The samples

| Source | What it is |
| --- | --- |
| `tools/programs/rebuild_test` | A small builder in two phases (`builder/`), with the editor mode whose entries it applies (`modes/`). Its mod, `mods/rebuild_test`, has a rally that names the builder, so the course is raced and edited: the mod's `README.md` says how to try it, the source's walks through the code. `tools/programs/race_probe`'s entry "Probe built course" races the same builder's course from a program (`CourseRef::Source`). |
| `tools/programs/flat_report` | The game's test program, in the raw form: reads a file, reports, builds nothing, with the blocks written by hand. |
| `tools/programs/connected_builder` | The connected rally's builder, which joins six stages by road it makes ([internals](Connected-rally-internals)). |
