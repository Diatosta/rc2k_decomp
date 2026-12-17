# connected

The connected rally. Six drives, each of six of the game's stages joined into one long road with generated road
between them. It is the largest mod, and it shows a course builder program, an interface program, a rally of
"drives" and a mode of the stage editor working together. This page gives the concepts. The details are in
[Connected rally, internals](../../wiki/Connected-rally-internals.md); they are not repeated here.

## What the player sees

- A rally called "Connected" in the single rally and the time trial, with six drives: Wales, Kielder, Scotland,
  Jim Clark, Ireland and Isle of Man. Each drive is one country, its six stages driven whole as a single course.
- The simulation drives each one forwards, the arcade backwards.
- A setting, "Damage", says how fast the car wears over the six stages: as one stage (a sixth, the default), a
  third, a half, or in full.
- A "Route bar" on the HUD instead of the game's progress bar: a window of the course with the car a third in,
  and a thin bar of the whole.
- On the mods page, one entry for each drive and way ("Joins: Connected: Wales, forwards") opens the stage editor in
  the join editor.

## Structure

```
mods/connected/                     the mod: what the game loads
  mod.toml                          the manifest: setting, two programs, a HUD piece
  rallies/connected.toml            the rally: six drives, each a course a program builds
  programs/joins.toml               the builder's file of hand-fixed joins (only the format, in comments)
  programs/joins/<drive>_fwd.toml   the join editor's document of a drive, driven forwards
  programs/joins/<drive>_back.toml  and driven backwards (twelve files: manx, scotland, wales, ireland, kielder, jimclark)
  programs/connected_builder.wasm   the course builder (built, not kept in git)
  programs/connected_editor.wasm    the interface program with the editor mode (built, not kept in git)
tools/programs/connected_builder/   the course builder's program
  src/lib.rs                        gives rc2k_joined the game's files and loading bar, and makes the program of it
tools/programs/connected_editor/    the interface program
  src/program.rs                    `init`, the mods page's entries, the join editor's mode
  src/route.rs                      the HUD piece (the route bar) and the debug window's section
  src/merge.rs, ranges.rs, cheap_hash.rs   helpers of the join editor
rc2k_joined/                        the road builder itself: a library both programs use, also run in its own tests
```

## How it works, step by step

What happens from the player picking the rally to the race, and which file does each part:

1. **The rally is listed.** `rallies/connected.toml` has six `[[drive]]`s. Each names the mod's course builder
   (`program = "connected:course_builder"`) and the six stages of the game it is made from. The menus show each
   drive as one stage.
2. **The player picks a drive.** On the stage page the game looks for a kept build of that drive's course. With
   none it starts the builder (`programs/connected_builder.wasm`) on a worker thread and shows "building the
   route" with the builder's progress.
3. **The builder is told what to build.** The game gives it the six stages in order, each with its way, and the
   name of the drive's document (`wales_fwd`). The builder has one job, and no memory of earlier builds.
4. **The builder reads.** It asks the game for each stage's course file and preferences (`guest::read_file`),
   for the models and pictures the stages use, and for its own files under `programs/`: the drive's document
   of hand work (`programs/joins/wales_fwd.toml`).
5. **The builder joins.** `rc2k_joined` lays the six stages end to end, makes the road, the land and the walls
   between each finish and the next start, applies the document's entries, and puts everything into one course
   with one texture table. It answers the course, a look (sky, light, fog) for each stage's stretch, the timed
   lines (each stage's start, splits and finish) and the route's map.
6. **The game checks and keeps.** Every part of the answer is checked as a stage's own files are. The answer is
   kept on disk with the list of the files the builder read, so the next pick is quick. If a stage, a mod's edit
   of a stage, the document or the builder changes, the course is built again.
7. **The race starts.** The game loads the kept course as it loads a stage. No program runs during the race but
   the interface program's HUD piece, which draws the route bar from the course's timed lines.
8. **The wear rule.** `[drive.course.rules] damage = "@damage"` is read when the drive is picked: the value of
   the mod's "Damage" setting then is the rule the race is driven under, and it is kept with the replay.
9. **A replay** holds the drive's stages, the builder's hash and a hash of the course, not the course: playing
   it reads the kept build or builds again, and refuses when the course is not the one that was raced.

The join editor is the other half. An entry of the mods page opens the stage editor on a drive's built course
(steps 2 to 6, with the editor's records). What the player does there becomes entries of the drive's document;
the game keeps the document and its undo, and the builder applies the entries the next time it builds.

## The parts

**Stages joined into one.** A rally's stage is normally one course. In this mod a stage is a `[[drive]]` whose
`[drive.course]` names a program, and a list of the stages it joins:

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

`connected:course_builder` is the mod's id, a colon and the kind of the program. `[drive.course.rules]
damage = "@damage"` binds the course's wear rule to the mod's setting of that id. The game calls the builder
when a race starts (or when the stage is chosen) and keeps the answer, so the next start is quick.

**A builder in WebAssembly.** The manifest has the program with `kind = "course_builder"`:

```toml
[[programs]]
file = "programs/connected_builder.wasm"
api = 1
kind = "course_builder"
```

The builder reads each stage's course through the game (`guest::read_file`), builds one course with generated
road and answers with it. It has no files, no clock and no network of its own.
`tools/programs/connected_builder/src/lib.rs` is short: a `Game` that reads files and moves the loading bar for
`rc2k_joined`, and `call`, which runs `rc2k_joined::program::run` on the game's input. It is written in the raw
form (`program!`: the game's block of bytes in, a block of bytes out), because `rc2k_joined` reads the input and
writes the course itself, so that its own tests outside the game give the same bytes. A builder written from
scratch uses `course_builder!`, whose function is given a `BuildIn` and returns a `Course`:
[Course builders](../../wiki/Program-course-builders.md).

**The interface program.** `init` in `tools/programs/connected_editor/src/program.rs` names what the second
program handles:

```rust
fn init(_game: InitIn) -> Result<Handlers, Failure> {
    let mut handlers = Handlers::new();
    // "When the mods page shows this mod, call `mods_page_entries`: I add entries to it."
    handlers.menu_entries(Place::ModsPages, mods_page_entries);
    // "When the player picks one of my entries, call `entry_picked`."
    handlers.menu_pick(entry_picked);
    // "While a race is on the screen, call `route::draw_route_bar` to draw the piece route_bar ..."
    handlers.hud_frame(ROUTE_BAR_PIECE, &[HudInput::Course], route::draw_route_bar);
    // "When the debug window opens in a race, call `route::debug_section` for my section of it."
    handlers.debug_section(route::debug_section);
    // The join editor, a mode of the stage editor ...
    handlers.editor_mode_raw(editor_mode::mode(), join_editor);
    Ok(handlers)
}
```

`mods_page_entries` adds one entry for each drive's document, and `entry_picked` answers a pick with
`Action::OpenEditor`: the stage editor in the mode `connected:joins`, on that document.

**The join editor, a mode of the stage editor.** The mode `connected:joins` has a document `joins`. The player picks faces and corners with
the editor's tools. The program turns the picks into entries of the document (hide a face, move a corner, lay a
face, merge corners, shape the ground) and draws where entries are. The program never holds the document: the game
keeps it, with undo and redo, and saves it. The builder applies the entries the next time it builds. The mode
is given to the game in the raw form (`editor_mode_raw`: one function, `join_editor`, for every editor event,
the game's bytes in and out), because its overlay keeps each entry's marks as written bytes between calls and
puts them together, which keeps a document of hundreds of entries within what a call may run. A mode written
from scratch uses `EditorMode`, with a function for each event: [markers](../../tools/programs/markers/README.md).

**The corrections file.** The hand work of a drive is a document, a TOML file named by the drive's `document` and
its way: `programs/joins/wales_fwd.toml`. In a mod in a folder it is saved there. In a zip it goes to the player's
store (`var/mods/connected/documents/`). Here the twelve files hold only their header; the format of an entry is described
in the wiki. `programs/joins.toml` is the older single file of hand-fixed joins, which the builder still reads: its
format is in its comments.

**The HUD piece.** `route_bar` has `replaces = "progress_bar"`, so it is drawn instead of the game's bar on the
courses of this mod, and of mods that depend on it. Its program asks for `HudInput::Course`, which gives it the course's timed places. `races = "own"` keeps it to those courses.

## Building this sample

The two programs are part of the game's repository: `tools/programs/build_mods.sh` builds them with the other
samples and copies them to `mods/connected/programs/`. `cargo test -p rc2k_joined`, in the repository's root,
runs the road builder's own tests without the game.

## Make your own

1. Read the smaller samples first: the course builder on
   [Course builders](../../wiki/Program-course-builders.md) and the editor mode [markers](../../tools/programs/markers/README.md)
   ([Editor modes](../../wiki/Program-editor-modes.md)). They make the same calls in a few lines.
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
7. Start the rally and read `rc2k.log`. [Testing a mod](../../wiki/Testing-a-mod.md), part 6, is for programs.

## Wiki

- [Connected rally, internals](../../wiki/Connected-rally-internals.md): the builder, the join editor, the documents
- [Course builders](../../wiki/Program-course-builders.md)
- [Editor modes](../../wiki/Program-editor-modes.md)
- [Rallies and cars](../../wiki/Mod-rallies-and-cars.md): the drives
- [Mod programs](../../wiki/Mod-programs.md), [The API](../../wiki/Program-API.md), [Settings and variants](../../wiki/Mod-settings.md)
