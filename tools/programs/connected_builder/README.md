# connected_builder: the course builder

The course builder of the sample mod [connected](../../../mods/connected/README.md): the game gives it the six
stages of a drive, and it answers one joined course. That page says what the player sees and how to try it; this
one walks through the mod's files and the builder's code. The mod's other program, its HUD piece, is
[connected_hud](../connected_hud/README.md).

## The files

The mod has two halves: what the game loads, in `mods/connected/`, and the programs' source, here in
`tools/programs/connected_builder/` and in `tools/programs/connected_hud/`.

| File | What it is for |
| --- | --- |
| `mods/connected/mod.toml` | the manifest: the setting `damage`, the two programs (this one with `kind = "course_builder"`), the HUD piece |
| `mods/connected/rallies/connected.toml` | the rally: six drives, each a course this builder makes (`program = "connected:course_builder"`), with its stages, its document's name and its rules |
| `mods/connected/programs/joins.toml` | the hand-fixed joins the builder reads (`rc2k_joined::program::JOINS_FILE`; only the format, in comments) |
| `mods/connected/programs/joins/<drive>_fwd.toml` | the joins document of a drive, driven forwards (hand work on its joins): the builder applies its entries |
| `mods/connected/programs/joins/<drive>_back.toml` | the same, driven backwards |
| `mods/connected/programs/connected_builder.wasm` | this program, built (made by the build, not kept in git) |
| `mods/connected/programs/connected_hud.wasm` | the route bar, built from [connected_hud](../connected_hud/README.md) |
| `mods/connected/README.md` | what the player sees and how to race the rally |
| `tools/programs/connected_builder/Cargo.toml` | the crate: its name and its two dependencies, the API crate `rc2k_program` and the road builder `rc2k_joined` |
| `tools/programs/connected_builder/src/lib.rs` | the whole program: the game's files and loading bar handed to `rc2k_joined` |
| `rc2k_joined/` | the road builder itself: a library both programs use, also run in its own tests |

## How it works

### The manifest and the rally

The manifest has the program with `kind = "course_builder"`:

```toml
[[programs]]
file = "programs/connected_builder.wasm"
api = 1
kind = "course_builder"
```

`rallies/connected.toml` lists six `[[drive]]`s. A drive is a rally's stage that a program builds. Its
`[drive.course]` names the program, and the drive lists the stages it joins:

```toml
[[drive]]
name = "Wales"

[drive.course]
program = "connected:course_builder"
document = "wales"

[drive.course.rules]
damage = "@damage"

[[drive.stage]]
course = 41
```

`connected:course_builder` is the mod's id, a colon and the kind of the program. `document` names the file the
drive's hand work is kept in; the drive's way is added to it (`wales_fwd`, `wales_back`).
`[drive.course.rules] damage = "@damage"` binds the course's wear rule to the mod's setting with the id
`damage`. The menus show each drive as one stage.

### From the pick to the race

1. On the stage page the game looks for a kept build of the drive's course. With none it starts the builder on
   a worker thread and shows "building the route" with the builder's progress.
2. The game gives the builder the six stages in order, each with its way, and the name of the drive's document.
   The builder has one job and no memory of earlier builds.
3. The builder asks the game for each stage's course file and preferences, for the models and pictures the
   stages use, and for its own files under `programs/`, among them the drive's document of hand work
   (`programs/joins/wales_fwd.toml`). It reads them through `guest::read_file`.
4. `rc2k_joined` lays the stages end to end, makes the road, the land and the walls between each finish and the
   next start, applies the document's entries, and puts everything into one course with one texture table. It
   answers the course, a look (sky, light, fog) for each stage's stretch, the timed lines (each stage's start,
   splits and finish) and the route's map.
5. The game checks every part of the answer as it checks a stage's own files. It keeps the answer on disk with
   the list of the files the builder read, so the next pick is quick. If a stage, a mod's edit of a stage, the
   document or the builder changes, the course is built again.
6. The race starts: the game loads the kept course as it loads a stage. No program of the mod runs during the
   race but the interface program's HUD piece.
7. A replay holds the drive's stages, the builder's hash and a hash of the course, not the course: playing it
   reads the kept build or builds again, and refuses when the course is not the one that was raced.

### `src/lib.rs`, top to bottom

The builder has no files, no clock and no network of its own. It is written in the raw form: `program!` connects
a function that is given the game's input as a block of bytes and answers a block of bytes. A builder written
from scratch uses `course_builder!`, whose function is given a `BuildIn` and returns a `Course`
([Course builders](../../../wiki/modding/Program-course-builders.md)). This one cannot: `rc2k_joined` reads the input
block and writes the output block itself, so that its own tests outside the game give the same bytes, and before
a race it answers the game's question "which document will you read" with a plan, which is not a `Course`.

**1. `Game`** is a type with no fields that gives `rc2k_joined` the game's files and loading bar. It implements
the trait `rc2k_joined::program::Source`, which has two functions.

- `Game::read(key)` returns a file of the game or of a mod, whole, by calling `guest::read_file`. A file the game
  does not have is `ReadError::NotFound`; any other error is `ReadError::Failed` with its text.
- `Game::progress(done, total)` moves the loading bar with `guest::progress`. The game answers an error when the
  player cancelled, and the error ends the job with its reason.

**2. `init`** is called once, when the game starts the program. It answers the one job the program does:
`vec![Kind::CourseBuilder]`.

**3. `call`** is called by the game for a course, with the job's kind and the input block. It writes a line to
the game's log (`guest::log`, "building the connected rally") and calls `rc2k_joined::program::run(&mut Game,
input)`, which does all the work and answers the output block or a reason. The reason becomes a `Failure`, which
the game shows.

The last line of the file, `rc2k_program::program!(init, call);`, connects the two to the game. The road builder
`rc2k_joined` is not walked through here. Its own tests run without the game: `cargo test -p rc2k_joined` in the
repository's root.

## Building this sample

`tools/programs/build_mods.sh` builds both programs of the mod with the other samples and copies them to
`mods/connected/programs/`.

## Make your own

1. Read the smaller samples first: the course builder on
   [Course builders](../../../wiki/modding/Program-course-builders.md) and the builder of
   [markers](../markers/README.md), which reads a document of entries ([Editor modes](../../../wiki/modding/Program-editor-modes.md)). They make the same
   calls in a few lines.
2. In the game's folder run `rc2k --new-mod my_rally --mod-name "My rally" --program`. It makes the mod
   (`mods/my_rally/`) and a Rust project for its program (`mod_sources/my_rally/`).
3. Build with the project's script: `./build.sh` (Linux, macOS, Steam Deck) or `build.cmd` (Windows). Do not use
   `cargo build`: cargo only compiles. The script also copies the program into the mod and has the game check it.
4. Make the program a course builder: in the mod's `mod.toml` set the program's `kind = "course_builder"` and
   take the `[[hud_pieces]]` table out; in the project's `src/lib.rs` put a function from `BuildIn` to `Course`
   and `rc2k_program::course_builder!(build_course);` in place of `init`.
5. Add `rallies/<id>.toml` to the mod, with a `[[drive]]` whose `[drive.course]` has
   `program = "my_rally:course_builder"`, and its `[[drive.stage]]`s.
6. Keep rules that need no game in a module or a crate of their own, with tests, as `rc2k_joined` is here.
7. Start the rally and read `rc2k.log`. [Testing a mod](../../../wiki/modding/Testing-a-mod.md), part 6, is for programs.

## Wiki

- [Connected rally, internals](../../../wiki/contributing/Connected-rally-internals.md): the builder; [the joins documents](../../../wiki/modding/Connected-joins-documents.md)
- [Course builders](../../../wiki/modding/Program-course-builders.md)
- [Rallies and cars](../../../wiki/modding/Mod-rallies-and-cars.md): the drives
- [Mod programs](../../../wiki/modding/Mod-programs.md), [The API](../../../wiki/modding/Program-API.md), [Settings and variants](../../../wiki/modding/Mod-settings.md)
