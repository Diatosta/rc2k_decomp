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
connected/
  mod.toml                          the manifest: setting, two programs, a HUD piece
  rallies/connected.toml            the rally: six drives, each a course a program builds
  programs/joins.toml               the builder's file of hand-fixed joins (only the format, in comments)
  programs/joins/<drive>_fwd.toml   the join editor's document of a drive, driven forwards
  programs/joins/<drive>_back.toml  and driven backwards (twelve files: manx, scotland, wales, ireland, kielder, jimclark)
  programs/connected_builder.wasm   the course builder (built, not kept in git)
  programs/connected_editor.wasm    the interface program with the editor mode (built, not kept in git)
tools/programs/connected_builder/   a thin crate: reads files through the game and calls rc2k_joined::program
tools/programs/connected_editor/    the join editor's program: src/program.rs, route.rs, merge.rs, ranges.rs, cheap_hash.rs
rc2k_joined/                        the road builder itself, as a library the builder links (also run natively in tests)
```

The two crates build as WebAssembly. `rc2k_joined` is the code that does the work.

## How it works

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

The builder reads each stage's course through the game (`guest::read_file`), builds one course with generated road
and answers with it. It has no files, no clock and no network of its own. `tools/programs/connected_builder/src/lib.rs`
is only the glue: a `Game` that reads files and shows progress, `init` that says it is a course builder, and
`call` that runs `rc2k_joined::program::run`.

**The join editor, a mode of the stage editor.** The second program is an interface program (`kind = "interface"`)
that registers an editor mode, `connected:joins`, with a document `joins`. The player picks faces and corners with
the editor's tools. The program turns the picks into entries of the document (hide a face, move a corner, lay a
face, merge corners, shape the ground) and draws where entries are. The program never holds the document: the game
keeps it, with undo and redo, and saves it. The builder applies the entries the next time it builds.

**The corrections file.** The hand work of a drive is a document, a TOML file named by the drive's `document` and
its way: `programs/joins/wales_fwd.toml`. In a mod in a folder it is saved there. In a zip it goes to the player's
store (`var/mods/connected/`). Here the twelve files hold only their header; the format of an entry is described
in the wiki. `programs/joins.toml` is the older single file of hand-fixed joins, which the builder still reads: its
format is in its comments.

**The HUD piece.** `route_bar` has `replaces = "progress_bar"`, so it is drawn instead of the game's bar on the
courses of this mod, and of mods that depend on it. `hud_inputs = ["course"]` gives it the course's timed places.

## What it teaches

- A rally can be made of courses a program builds, not only of stages a file holds.
- A course builder is a pure function: stages in, one course out. It can be tested natively (the crate is a
  library) and the same code runs in the sandbox.
- Keep the real code in a library crate (`rc2k_joined`). The program crate is a thin shell that gives it files.
- An editor mode is a document of entries, tools and panels. The game owns the document, undo and saving; the
  program only turns picks into ops and draws overlays.
- A setting (`@damage`) can reach into a course's rules, so one mod's option changes how a rally plays, and records
  and replays are kept apart for each value.
- A mod can replace a piece of the game's HUD (`replaces`).

## Make your own

1. Set up: `rustup toolchain install 1.100.0 --target wasm32-unknown-unknown`.
2. Start small. Read `tools/programs/flat_report` (the smallest course builder) and `tools/programs/markers` (a small
   editor mode with a document), before this mod. They show the same calls in a few lines.
3. Make a library crate with your rules, with tests. Make a thin program crate with `rc2k_program` (`features =
   ["guest"]`) and `crate-type = ["cdylib"]`. Copy `connected_builder/build.sh` and change the names.
4. Write `mod.toml` with a `[[programs]]` table of `kind = "course_builder"`, and `rallies/<id>.toml` with
   `[[drive]]`, `program = "<mod id>:course_builder"` and its stages.
5. For an editor mode, add an interface program that returns a `ModeSpec` in `InitOut::modes`
   ([Editor modes](../../wiki/Program-editor-modes.md)). Put the document's file under `programs/`.
6. Build: `tools/programs/connected_builder/build.sh` and `tools/programs/connected_editor/build.sh`, or
   `tools/programs/build_mods.sh` for every mod.
7. Test: `cargo test -p rc2k_joined` runs the builder's rules natively. Then switch the mod on, start the rally and
   read `rc2k.log`. See [Testing a mod](../../wiki/Testing-a-mod.md), part 6, for program authors.

## Wiki

- [Connected rally, internals](../../wiki/Connected-rally-internals.md): the builder, the join editor, the documents
- [Course builders](../../wiki/Program-course-builders.md)
- [Editor modes](../../wiki/Program-editor-modes.md)
- [Rallies and cars](../../wiki/Mod-rallies-and-cars.md): the drives
- [Mod programs](../../wiki/Mod-programs.md), [The API](../../wiki/Program-API.md), [Settings and variants](../../wiki/Mod-settings.md)
