# rebuild_test

A test mod with two programs that work together: a mode of the stage editor whose commands make edits, and a
course builder that applies the edits to the course. It is the small sample of the editor's two-phase build.
The game's test `src/programs/rebuild_test.rs` runs the builder.

## What the player sees

On the mods page, under "Rebuild test", an entry "Edit the test course" for the mode "Rebuild test" of the stage
editor. In the mode, with faces picked, key 6 hides them, 7 gives them another texture and 8 lifts them by
1.5 m; with a corner picked, 9 adds a quad there. Each is an entry of the mode's document, with undo, redo and
saving.

The game opens a mode on a built course on the document of a rally's drive whose course the mod's builder makes
([connected](../../../mods/connected/README.md) has such a rally). This test mod has no rally, so in the game
the entry is answered with the notice "no drive of a rally in force has that document"; the game's tests give
the builder a stage and entries themselves. Read it for the code of the two phases.

## The files

```
tools/programs/rebuild_test/
  mod/mod.toml                the manifest: the two programs
  mod/programs/*.wasm         the programs (built; not kept in git)
  kinds/                      a library both programs use: the kinds of entry of the document
    src/lib.rs
  modes/                      the interface program, rebuild_modes.wasm: the mode and its commands
    src/lib.rs
  builder/                    the course builder, rebuild_builder.wasm: the course, and the entries applied
    src/lib.rs
```

A mod with two programs is two crates, each named as its `.wasm` file; what they share is a third crate, a
plain library, which each names in its `Cargo.toml` (`rebuild_kinds = { path = "../kinds" }`).

## How it works

### The manifest

```toml
[[programs]]
file = "programs/rebuild_modes.wasm"
api = 1
kind = "interface"

[[programs]]
file = "programs/rebuild_builder.wasm"
api = 1
kind = "course_builder"
```

### `kinds/src/lib.rs`: what an entry holds

An entry is one edit ("hide this face"). `kinds()` answers the four kinds of entry as `EntryKind`s: a number, a
name, the document that keeps the entries, and the fields (`Field`: a tag, a key in the saved file, the words in
the editor, the type of the value). The mode gives them to the game, which then checks, shows and saves the
entries; the builder uses them to read an entry's values. Every kind is `Phase::AfterBuild`: a new entry runs
only the builder's quick second phase.

| Kind | Number | Fields | Command |
| --- | --- | --- | --- |
| Hide a face | 10 | the face | key 6 |
| Change a texture | 11 | the face, the texture's number | key 7 |
| Lift a face | 12 | the face, the height | key 8 |
| Add a quad | 13 | the place | key 9 |

### `modes/src/lib.rs`: the mode

**1. `init`** names the functions for the menu entry, then describes the mode in a `ModeSpec`: its id
(`rebuild_test:course`), its help, its course (`ModeCourse::BuiltInTwoPhases`: the mod's course builder makes it in two
phases), its document (`edits`, the file `edits/<target>.toml` of the mod's store), the kinds, and the
four commands (`CommandSpec`: an id, the words, a key, what must be picked). The mode's own handlers are set on
an `EditorMode`:

```rust
let mut mode = EditorMode::new(spec);
// "When the editor opens in this mode, call `mode_opened`."
mode.open(mode_opened);
// "When the player runs one of the mode's commands, call `command_run`."
mode.command(command_run);
handlers.editor_mode(mode);
```

**2. `mods_page_entries` and `entry_picked`** add the entry and answer its pick with `Action::OpenEditor`: the
mode's id and a target (`plain`), a key the document's file is named after.

**3. `mode_opened`** answers one op, `Op::Status`: a line in the editor's status bar.

**4. `command_run`** is called with the command's id. It asks the editor what is picked
(`guest::editor_query(&EditorQuery::Selection, ..)`), and answers an `Op::Add` for each picked face: the kind's
number and the entry's values, written with `encode_payload`. The adds are inside an `Op::Group`, which makes
them one step of undo. The program never holds the document; the game applies the ops to it.

### `builder/src/lib.rs`: the course

**1. `build_course`** is the function the game calls (`rc2k_program::course_builder!(build_course);` at the end
of the file connects it). `job.editor` is the editor's part of the job; its `base` says which phase is asked:

```rust
match editor.base {
    None => first_phase(&job),
    Some(first_phase_course) => second_phase(first_phase_course, &editor.entries),
}
```

**2. `first_phase`** reads the stage's course file and preferences from the game (`guest::read_file`) and
answers them as a `Course`: one `Bank` (the stage's look), one `Section`, a start and a finish `Line`, and the
`Origins` of its faces (where each came from, which the editor shows and finds picked faces by).

**3. `second_phase`** is given the first phase's course back (`Course::parse`) and the document's entries. For
each entry it reads the values (`decode_payload`) and changes the course file's bytes: a face's type, its
texture, its corner points' heights, or one more face and four more points at the ends of their tables. Every
face keeps its number, so the editor's picks stay good. An entry it cannot apply ends the build with a reason,
which the editor shows.

## Building this sample

`tools/programs/build_mods.sh` builds both programs with the other samples and copies them to `mod/programs/`.
Copy `mod/` into the game's `mods` folder as `rebuild_test` and switch it on at options, mods.

## Make your own

Start from `rc2k --new-mod <id> --program` in the game's folder, and build with the new project's `build.sh` or
`build.cmd`, not with `cargo build`: cargo only compiles; the script also copies the program into the mod and
has the game check it. The project has one program. A second program is a second crate, as `modes` and
`builder` are here, a second `[[programs]]` table in `mod.toml`, and one more line in the build script that
copies its `.wasm` into the mod.

## Wiki

- [Editor modes](../../../wiki/Program-editor-modes.md)
- [Course builders](../../../wiki/Program-course-builders.md)
- [Course files](../../../wiki/Course-files.md)
