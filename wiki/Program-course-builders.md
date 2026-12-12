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
- The 2 to 64 stages are stages of the game (each once) or of mods, all driven the same way.
- The menus show the rally as **one drive**: one stage in the stage choice, one race in the arcade.
- A rally may instead have six `[[drive]]`s, each a course a builder makes from 2 to 64 stages.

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
| `IN_STAGE` | `0x0102` | once for each stage, in order (2 to 64) | `u32` the stage's number (the game's course number; for a stage of a mod, the game's stage it is driven as), `u8` the way (0 forwards, 1 backwards), and for a stage of a mod `u8` the length of its folder's name and the name: the builder reads its files as `stages/<name>/cdat00c`, `localdat` and `map.sq`. |
| `IN_SETTING` | `0x0103` | once for each argument | `u8` the name's length, the name, `u8` the kind (0 switch, 1 number, 2 choice), `i64` the value. |
| `IN_TARGET`, `IN_HANDLER`, `IN_ENTRY`, `IN_EDIT_BASE`, `IN_EDIT_PACK`, `IN_RACE_PLAN` | `0x0104` .. `0x0109` | | The editor's records: [Editor modes](Program-editor-modes). A builder with no editor mode never sees them. |
| `IN_DOCUMENT` | `0x010A` | once, in a race's input, when the drive has one | The key (`a-z 0-9 _ -`, up to 48) of the document the rally keeps the drive's hand work in, the way included (`wales_fwd`): the rally file names it (`document`) or the game makes it from the mod, rally and drive ([Rallies and cars](Mod-rallies-and-cars#course-a-course-a-program-builds)). The editor's records of a build opened on a target carry the target as before; the stages are in `IN_STAGE` there too. |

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
| `OUT_BANK` | `0x0182` | Once for each bank, in the bank's number: a `u32` sky slot (1 to 255, an object slot of the stage's table: slot 0 is refused), then stage preferences (a `localdat`, its exact size). A bank is a look. |
| `OUT_SECTIONS` | `0x0183` | A `u32` count, then for each section three `u32`: first checkpoint, last checkpoint, bank. |
| `OUT_PLACES` | `0x0184` | The timed places: a `u32` count, then for each a `u8` role (0 start, 1 split, 2 finish) and a `u32` checkpoint. |
| `OUT_REPORT` | `0x0185` | The report: UTF-8 text, lines ended by a newline, no other control character, up to 64 KB. |
| `OUT_PREFS` | `0x0186` | The preferences the race loads, in place of the stage's `localdat`. |
| `OUT_TEXTURES` | `0x0187` | The course's one texture table, up to 1024 entries. The pictures of its kinds past the first 256 are loaded with the stage, so the stage's picture lists must have room for them; the pictures the result loads itself as `OUT_PICTURES` (kinds from `EXTRA_FIRST_KIND`) need no place there. A course the lists cannot hold is refused (see [Mod refusals](Mod-refusals#programs)). |
| `OUT_SLOTS`, `OUT_PICTURES` | `0x0188`, `0x0189` | Object slots and pictures beyond the stage's lists. |
| `OUT_SHEET` | `0x018A` | A fade sheet, once for each. |
| `OUT_INFO`, `OUT_TEXTURE_RECORDS` | `0x018B`, `0x0192` | Texture info records the game's own info has none of. |
| `OUT_MAP` | `0x018C` | The route's map, as tiles. |
| `OUT_TIMED` | `0x018D` | The timed places with the stage each belongs to. |
| `OUT_ORIGINS`, `OUT_SKIPPED`, `OUT_PLAN_TARGET`, `OUT_PLAN_ENTRY` | `0x018E` .. `0x0191` | For an editor mode: [Editor modes](Program-editor-modes). |

The typed forms of the optional records are in `rc2k_program::built`.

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

A stage's course read with `read` is the game's file (or a mod's file of that name): the mods' edit lists
are not laid on it.

Every part is checked before any of it is used: the course as a course file is, every count against its
limit and against the bytes, every checkpoint and texture a record names against the course. A result that
is not exactly what the format says is refused, and the message says what was wrong after the word
"returned": `returned a result that has no sections`.

What the game makes of a good result:

- The race is a **single stage** on the built course. Its best times are the rally's own.
- The sections go to [Course sections](Course-sections): each stretch has its bank's look, which holds for
  three quarters of the stretch and changes into the next one's over the rest.
- The timed places are the stage's start, splits and finish, up to 256. The progress bar has a part
  between every two (its sections do not cut it), as far as its 64 parts reach: [Mods in play](Mods-in-play).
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

## A smallest builder that can be raced

A builder that answers the first of the rally's six stages as the whole course, with the five needed
records and a report: the least a race starts on. It is built as the first program is
([Mod programs](Mod-programs#a-first-program)): the same `Cargo.toml` with the name `one_stage`, the same
`cargo +1.100.0 build --release --target wasm32-unknown-unknown`, and the module copied to
`mods/one_stage/programs/one_stage.wasm`.

`src/lib.rs`:

```rust
//! A course builder that answers the first of the rally's stages as the whole course: the
//! smallest builder a race can start on.
#![deny(unsafe_code)]

use rc2k_program::block::{Block, BlockWriter};
use rc2k_program::guest::{self, Failure, Level};
use rc2k_program::kind::Kind;
use rc2k_program::tags::course_builder::{
    IN_STAGE, OUT_BANK, OUT_COURSE, OUT_PLACES, OUT_REPORT, OUT_SECTIONS,
};

/// A face's size in a course file, and the offsets the builder reads.
const FACE_SIZE: usize = 0x40;
const HEADER_SIZE: usize = 0x100;
const CELL_SIZE: usize = 0x20;
const MARKER: u8 = 0xFF;
const CHECKPOINT_FORWARDS: u8 = 0x3E;
const CHECKPOINT_BACKWARDS: u8 = 0x3D;
const NEXT_AT: usize = 0x0C;
const ROLE_AT: usize = 0x26;
const ROLE_FIRST: u8 = 1;
const ROLE_TIMED: u8 = 2;
/// The object slot a stage draws its own sky from.
const STAGE_SKY: u32 = 1;

fn init() -> Result<Vec<Kind>, Failure> {
    Ok(vec![Kind::CourseBuilder])
}

fn u32_at(bytes: &[u8], at: usize) -> Result<u32, Failure> {
    bytes
        .get(at..at + 4)
        .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .ok_or_else(|| Failure(format!("the course ends before byte {at}")))
}

/// The places along the route (counted in checkpoints from the chain's first) that are timed.
fn timed_places(course: &[u8], backwards: bool) -> Result<(Vec<u32>, u32), Failure> {
    let cells = u32_at(course, 4)? as usize;
    let faces = u32_at(course, 8)? as usize;
    let faces_at = HEADER_SIZE + cells * CELL_SIZE;
    let kind = if backwards { CHECKPOINT_BACKWARDS } else { CHECKPOINT_FORWARDS };
    let face = |n: usize| course.get(faces_at + n * FACE_SIZE..faces_at + (n + 1) * FACE_SIZE);
    let is_checkpoint = |n: usize| face(n).is_some_and(|f| f[0] == MARKER && f[1] == kind);
    let first = (0..faces)
        .find(|&n| is_checkpoint(n) && face(n).is_some_and(|f| f[ROLE_AT] == ROLE_FIRST))
        .ok_or_else(|| Failure("the course has no first checkpoint".into()))?;
    let mut seen = vec![false; faces];
    let mut timed = Vec::new();
    let mut at = first;
    let mut count = 0u32;
    while at < faces && is_checkpoint(at) && !seen[at] {
        seen[at] = true;
        let record = face(at).ok_or_else(|| Failure("a face past the course's end".into()))?;
        if record[ROLE_AT] == ROLE_TIMED {
            timed.push(count);
        }
        count += 1;
        at = u32_at(record, NEXT_AT)? as usize;
    }
    Ok((timed, count))
}

fn call(_handler: Kind, input: &[u8]) -> Result<Vec<u8>, Failure> {
    let block = Block::parse(input).map_err(|e| Failure(format!("the input: {e:?}")))?;
    let stage = block
        .records()
        .find(|r| r.tag == IN_STAGE)
        .ok_or_else(|| Failure("the input names no stage".into()))?;
    let number = u32_at(stage.data, 0)?;
    let backwards = stage.data.get(4) == Some(&1);
    guest::log(Level::Info, &format!("building from stage {number}"));
    guest::progress(0, 2)?;
    let course = guest::read_file(&format!("srclvls/level{number:02}/cdat00c"))?;
    guest::progress(1, 2)?;
    let settings = guest::read_file(&format!("files/levels/level{number:02}/localdat"))?;
    let (timed, checkpoints) = timed_places(&course, backwards)?;
    if timed.len() < 2 {
        return Err(Failure(format!("stage {number} has {} timed places", timed.len())));
    }

    let mut bank = STAGE_SKY.to_le_bytes().to_vec();
    bank.extend_from_slice(&settings);

    let mut sections = 1u32.to_le_bytes().to_vec();
    for value in [0, checkpoints - 1, 0] {
        sections.extend_from_slice(&value.to_le_bytes());
    }

    let mut places = (timed.len() as u32).to_le_bytes().to_vec();
    for (index, checkpoint) in timed.iter().enumerate() {
        let role: u8 = if index == 0 {
            0
        } else if index + 1 == timed.len() {
            2
        } else {
            1
        };
        places.push(role);
        places.extend_from_slice(&checkpoint.to_le_bytes());
    }

    let report = format!(
        "stage {number}: {} bytes, {checkpoints} checkpoints, {} timed places\n",
        course.len(),
        timed.len()
    );
    let mut out = BlockWriter::new();
    let fits = |e| Failure(format!("{e:?}"));
    out.record(OUT_COURSE, &course).map_err(fits)?;
    out.record(OUT_BANK, &bank).map_err(fits)?;
    out.record(OUT_SECTIONS, &sections).map_err(fits)?;
    out.record(OUT_PLACES, &places).map_err(fits)?;
    out.record(OUT_REPORT, report.as_bytes()).map_err(fits)?;
    guest::progress(2, 2)?;
    Ok(out.finish())
}

rc2k_program::program!(init, call);
```

`mods/one_stage/mod.toml`:

<!-- example: manifest -->
```toml
id = "one_stage"
name = "One stage builder"
version = "1.0.0"
author = "A newcomer"
description = "A course builder that answers the first stage of the rally as the whole drive."
game = ">= 0.1"

[[programs]]
file = "programs/one_stage.wasm"
api = 1
kind = "course_builder"
```

`mods/one_stage/rallies/first.toml`:

<!-- example: rally mod=one_stage id=first -->
```toml
name = "First Stage Drive"
description = "The first of six stages, answered by a program as the whole course."

[course]
program = "one_stage:course_builder"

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

With the mod on, the rally is in the stage choice of the single rally after the game's six, in the mods'
order (`rc2k --stage N-1`, `N` its place in the list), and `rc2k.log` tells what was built:

```text
program of one_stage 6d149234 ran course_builder: 2597742 instructions, 14144 KB of memory, 4 reads (3216 KB), 26 ms
race::program_course: one_stage:first stage 1 built in 26 ms (course 9fbf4272, forwards): 41502 faces, 2396 checkpoints, 0 sheets, 0 textures
race::program_course: sections start at checkpoints [0]
```

What the code shows: the input is read with `Block::parse` and its `records()` (a record has a `tag` and its
`data`); the answer is written with `BlockWriter::record`; nothing is kept between builds.

## The samples

| Source | What it is |
| --- | --- |
| `tools/programs/flat_report` | The skeleton: reads a file, reports, builds nothing. |
| `tools/programs/rebuild_test` | A small builder with an editor mode and a second phase. |
| `tools/programs/connected_builder` | The connected rally's builder ([internals](Connected-rally-internals)). |

Code: `rc2k_program/src/tags.rs` and `built.rs` (the records), `rc2k_core/src/programs/output.rs` (the
input and the result's checks), `prepared.rs` (the result made ready for the race), `key.rs` and `cache.rs`
(the kept build), `record.rs` (the replay's section), `src/programs/course_build.rs` (the build).
