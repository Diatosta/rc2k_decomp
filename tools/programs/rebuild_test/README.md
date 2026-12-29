# rebuild_test: the programs

> **The game has no stage editor any more.** This mod was written as the sample of a mode of the editor the game
> used to have. Its interface program still loads and registers the mode (which names the document the course
> builder reads), but the game never opens a mode: the functions for the editor's events below (`mode_opened`,
> the tool, the commands, the panel, the overlay, `Action::OpenEditor`) are never called. What is in use is the
> document and the course builder. See [Editor modes](../../../wiki/modding/Program-editor-modes.md).

The source of the sample mod [rebuild_test](../../../mods/rebuild_test/README.md), **the sample of a course builder in
two phases**, with the mode of the stage editor whose entries it applies: faces hidden, retextured and lifted and
quads added in the editor, on the course a race on the mod's rally drives. To see it in the game: options, mods,
switch "Rebuild test" on, Enter on it, "menu entries", "Edit: Rebuild test, forwards"; click the road, press 8,
Ctrl+S; then race the rally "Rebuild test". That page says what the player sees; this one walks through the mod's
files and the programs' code.

## The files

The mod has two halves: what the game loads, in `mods/rebuild_test/`, and the programs' source, here in
`tools/programs/rebuild_test/`. The words the editor shows are plain words in the code: the mod has no language files.

| File | What it is for |
| --- | --- |
| `mods/rebuild_test/mod.toml` | the manifest: the two programs; its `id` begins the mode's id `rebuild_test:course` |
| `mods/rebuild_test/rallies/sample.toml` | the rally "Rebuild test": one drive, on a course the course builder makes (`program = "rebuild_test:course_builder"`); the mods page's entry is its document |
| `mods/rebuild_test/programs/rebuild_modes.wasm` | the built interface program (made by the build, not kept in git) |
| `mods/rebuild_test/programs/rebuild_builder.wasm` | the built course builder (made by the build, not kept in git) |
| `mods/rebuild_test/edits/<target>.toml` | the edits of a drive: the document the editor writes when the player saves (the template `edits/{target}.toml`; the mod ships none) |
| `mods/rebuild_test/README.md` | what the player sees and how to try it |
| `tools/programs/rebuild_test/kinds/src/lib.rs` | a library both programs use: the document's name and the kinds of entry it holds |
| `tools/programs/rebuild_test/modes/src/lib.rs` | the interface program, `rebuild_modes.wasm`: the mods page's entry, the mode and its commands |
| `tools/programs/rebuild_test/builder/src/lib.rs` | the course builder, `rebuild_builder.wasm`: the course (from the game's own stage files), and the entries applied |
| `tools/programs/rebuild_test/*/Cargo.toml` | the three crates: each program's name as its `.wasm` file, and the library each names |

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

### `rallies/sample.toml`: the rally

```toml
name = "Rebuild test"

[course]
program = "rebuild_test:course_builder"

[[stage]]
course = 34

[[stage]]
course = 71
```

`[course]` names the mod's course builder: the mod's id, a colon, the kind of the program. A rally with a
`[course]` is one drive: the menus show it as one stage, and the builder makes its course. The file lists at
least two stages, as a builder is meant to join stages. This builder makes its course of the first and leaves
the other alone, though the stage page's length and time are still those of both.

The drive is also what the editor mode opens on. The game opens a mode with a course builder only on the
document of a rally's drive whose course the mod's builder makes, and names that document after the mod, the
rally and the way it is driven: `rebuild_test__sample_fwd`.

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
(`rebuild_test:course`), its help, its course (`ModeCourse::BuiltInTwoPhases`: the mod's course builder makes it in
two phases), its document (`edits`, the file `edits/<target>.toml` of the mod), the kinds, and the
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

**2. `mods_page_entries` and `entry_picked`.** The first is given `menu.drive_documents`, the documents of the
drives whose course this mod's builder makes, and adds an entry for each: the entry's key is the document's
target (`rebuild_test__sample_fwd`), its label the document's title. The second answers a pick with
`Action::OpenEditor`: the mode's id and the picked entry's key as the target, which the document's file is
named after.

```rust
fn mods_page_entries(menu: EntriesIn) -> Result<EntriesOut, Failure> {
    let mut entries = EntriesOut::new();
    for document in menu.drive_documents {
        let label = format!("Edit: {}", document.title);
        entries.add.push(Entry::new(document.target, label));
    }
    Ok(entries)
}

fn entry_picked(picked: PickIn) -> Result<Action, Failure> {
    Ok(Action::OpenEditor {
        mode: MODE.into(),
        target: picked.pick.key,
    })
}
```

**3. `mode_opened`** answers one op, `Op::Status`: a line in the editor's status bar.

**4. `command_run`** is called with the command's id. It asks the editor what is picked
(`guest::editor_query(&EditorQuery::Selection, ..)`), and answers an `Op::Add` for each picked face: the kind's
number and the entry's values, written with `encode_payload`. The adds are inside an `Op::Group`, which makes
them one step of undo. The program never holds the document; the game applies the ops to it.

### `builder/src/lib.rs`: the course

**1. `build_course`** is the function the game calls (`rc2k_program::course_builder!(build_course);` at the end
of the file connects it), for the editor and for a race. `job.editor` holds the document's entries and, in its
`base`, says which phase is asked for. The editor asks for the first phase when the mode opens and for the second
after each edit; a race on the rally asks the same way when the drive's document has entries (the game reads the
document the editor saved), so the race drives the edited course. A race on a drive with no entries asks once, and
`job.editor` is `None`:

```rust
fn build_course(job: BuildIn) -> Result<Course, Failure> {
    match &job.editor {
        // A race on a drive whose document has no entries.
        None => stage_course(&job),
        Some(editor) => match editor.base {
            // The first phase, of the editor or of a race.
            None => stage_course(&job),
            // The second phase: the first phase's course, with the entries applied.
            Some(first_phase_course) => second_phase(first_phase_course, &editor.entries),
        },
    }
}
```

**2. `stage_course`** is the first phase. It reads the first stage's course file
and preferences from the game (`guest::read_file`) and answers them as a `Course`: one `Bank` (the stage's
look), one `Section` from the road's first checkpoint to its last, the timed `Line`s (the start, the splits,
the finish) and the `Origins` of its faces (where each came from, which the editor shows and finds picked
faces by). `route_of` finds the checkpoints: it walks the chain of the course file's checkpoint markers, each
of which names the next.

The second stage set and the arcade drive a rally the other way: the job's stage then says `backwards`. A
stage's course file has two chains of checkpoints, one for each way, and the game drives a builder's course
along its forwards chain. So `turn_round` makes every backwards checkpoint a forwards one and the other way,
before `route_of` walks the road.

**3. `second_phase`** is given the first phase's course back (`Course::parse`) and the document's entries. For
each entry it reads the values (`decode_payload`) and changes the course file's bytes: a face's type, its
texture, its corner points' heights, or one more face and four more points at the ends of their tables. Every
face keeps its number, so the editor's picks stay good; for a race the game files the new faces into the cells of
their places. An entry it cannot apply ends the build with a reason, which the editor shows.

## Building this sample

`tools/programs/build_mods.sh` builds both programs with the other samples and copies them to
`mods/rebuild_test/programs/`.

## Make your own

Start from `rc2k --new-mod <id> --program` in the game's folder, and build with the new project's `build.sh` or
`build.cmd`, not with `cargo build`: cargo only compiles; the script also copies the program into the mod and
has the game check it. The project has one program. A second program is a second crate, as `modes` and
`builder` are here, a second `[[programs]]` table in `mod.toml`, and one more line in the build script that
copies its `.wasm` into the mod.

## Wiki

- [Editor modes](../../../wiki/modding/Program-editor-modes.md)
- [Course builders](../../../wiki/modding/Program-course-builders.md)
- [Course files](../../../wiki/contributing/Course-files.md)
