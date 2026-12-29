# markers: the programs

> **The game has no stage editor any more.** This mod was written as the sample of a mode of the editor the game
> used to have. Its interface program still loads and registers the mode (which names the document the course
> builder reads), but the game never opens a mode: the functions for the editor's events below (`mode_opened`,
> the tool, the commands, the panel, the overlay, `Action::OpenEditor`) are never called. What is in use is the
> document and the course builder. See [Editor modes](../../../wiki/modding/Program-editor-modes.md).

The source of the sample mod [markers](../../../mods/markers/README.md), **the sample of a stage editor mode**: a
tool, commands, a popup, a section of the panel and an overlay put named markers on a course, and the mod's course
builder stands a pole at each marker, so the markers are on the course in a race too. To see it in the game:
options, mods, switch "Markers" on, Enter on it, "menu entries", "Markers on: Markers sample, forwards"; press J
and click the road, Ctrl+S; then race the rally "Markers sample". That page says what the player sees; this one
walks through the mod's files and the code.

## The files

The mod has two halves: what the game loads, in `mods/markers/`, and the programs' source, here in
`tools/programs/markers/`. The words the editor shows are plain words in the code: the mod has no language files.

| File | What it is for |
| --- | --- |
| `mods/markers/mod.toml` | the manifest: the interface program, and the course builder `programs/markers_builder.wasm` the course mode opens on |
| `mods/markers/rallies/sample.toml` | the rally "Markers sample": one drive, on a course the course builder makes; the mods page's entry is its document |
| `mods/markers/programs/markers.wasm`, `mods/markers/programs/markers_builder.wasm` | the built programs (made by the build, not kept in git) |
| `mods/markers/markers/<target>.toml`, `mods/markers/markers/course-<target>.toml` | the markers of a stage, and of the rally's course: the documents the editor writes when the player saves (the templates `markers/{target}.toml` and `markers/course-{target}.toml`; the mod ships none) |
| `mods/markers/README.md` | what the player sees and how to try it |
| `tools/programs/markers/kinds/src/lib.rs` | what the two programs share: the kind of entry "marker" and its colours |
| `tools/programs/markers/modes/src/lib.rs` | the interface program: the mods page's entry and the editor modes |
| `tools/programs/markers/builder/src/lib.rs` | the course builder: the stage's course, and a pole at each marker |

Each folder is a crate (`Cargo.toml`): `markers_kinds` a plain library, `markers` and `markers_builder` the two
programs (`programs/markers.wasm`, `programs/markers_builder.wasm`), each with the kinds built in.

## How it works

### The rally and the course builder

A mode of the stage editor works either on a stage as its files hold it, or on a course a program builds. The
game opens a mode of the second kind only on a course that a rally drives: the mode's target is the document
of a rally's drive whose course the mod's builder makes. So a mod with such a mode has three more parts.

The manifest has a course builder beside the interface program:

```toml
[[programs]]
file = "programs/markers_builder.wasm"
api = 1
kind = "course_builder"
```

`rallies/sample.toml` is a rally whose `[course]` names that builder. Such a rally is one drive. Its file
lists at least two stages, as a builder is meant to join stages; this one makes its course of the first (the
stage page's length and time are still those of both):

```toml
name = "Markers sample"

[course]
program = "markers:course_builder"

[[stage]]
course = 71

[[stage]]
course = 34
```

The drive has one document, which the game names after the mod, the rally and the way it is driven:
`markers__sample_fwd`. The game tells the program its drives' documents when it asks for the mods page's
entries (step 3 below), and the program opens the editor on one.

### The kinds

`kinds/src/lib.rs` holds what both programs must agree on: the document's name (`DOCUMENT`), the kind's number
(`KIND_MARKER`) and its fields' tags (`F_NAME`, `F_AT`, `F_HEIGHT`, `F_COLOUR`), the colours (`COLOURS`: a name for
the editor and the colour itself) and `marker_kind`, the kind of entry: its number, its name, its phase
(`Phase::AfterBuild`: a marker put runs only the builder's quick second phase), its document and its four `Field`s
(a tag, a key in the saved file, the words in the editor, the type of the value, whether an entry must have it).

### The interface program

`modes/src/lib.rs`, top to bottom. The program never holds the markers: the game keeps the document. A handler asks
the game what it needs to know (a query) and answers with ops, which the game checks and applies.

**1. `init`** names the functions for the mods page's entry, then describes the mode in a `ModeSpec`, part by
part:

| Part | What it gives the editor |
| --- | --- |
| `documents` (`DocumentSpec`) | the document `markers` and its file's name, `markers/{target}.toml`: the game saves it in the mod's folder (for a mod in an archive, in the player's `var/mods/markers/documents/`) |
| `kinds` (`EntryKind`, from `markers_kinds::marker_kind`) | what a marker holds: a name, a place, a height, a colour |
| `tools` (`ToolSpec`) | the tool on the shelf: its key, and that a click picks a face |
| `commands` (`CommandSpec`) | the three commands: an id, the words, a key, what must be picked |
| `panels` (`PanelSpec`) | the section of the panel |
| `overlays` (`OverlaySpec`) | the overlay, and that its drawing stays good until the document changes |

The mode on a built course is a copy of the first with the course `ModeCourse::BuiltInTwoPhases` (the mod's course
builder makes it, in two phases) and a file name of its own for the document. Then the mode's handlers, the same for
both:

```rust
let mut mode = EditorMode::new(spec);
// "When the editor opens in the mode, call `mode_opened`."
mode.open(mode_opened);
// "When the player takes the mode's tool, clicks with it or puts it away, call `tool_used`."
mode.tool(tool_used);
// "When the player runs one of the mode's commands, call `command_run`."
mode.command(command_run);
// "When the player picks an item of a popup a command opened, call `rename_picked`."
mode.menu_pick(rename_picked);
// "When the panel shows the mode's section, call `panel_section` for its widgets, and
// `panel_changed` when the player changes one."
mode.panel(panel_section);
mode.panel_event(panel_changed);
// "When the overlay is to be drawn, call `draw_pins`."
mode.overlay(draw_pins);
handlers.editor_mode(mode);
```

The functions follow in the file in this order.

**2. `mods_page_entries` and `entry_picked`.** The first is given `menu.drive_documents`, the documents of the
drives whose course this mod's builder makes, and adds an entry for each: the entry's key is the document's
target (`markers__sample_fwd`), its label the document's title. The second answers a pick with
`Action::OpenEditor`: the mode's id and the picked entry's key as the target.

```rust
fn mods_page_entries(menu: EntriesIn) -> Result<EntriesOut, Failure> {
    let mut entries = EntriesOut::new();
    for document in menu.drive_documents {
        let label = format!("Markers on: {}", document.title);
        entries.add.push(Entry::new(document.target, label));
    }
    Ok(entries)
}

fn entry_picked(picked: PickIn) -> Result<Action, Failure> {
    Ok(Action::OpenEditor {
        mode: COURSE_MODE.into(),
        target: picked.pick.key,
    })
}
```

**3. `mode_opened`** answers one op: `Op::Status`, a line in the editor's status bar.

**4. `tool_used`** is told what happened to the tool. On `ToolEvent::Click` it is given the place the click met
the course, and answers `add_marker(place)`.

**5. `command_run`** is told the command's id. `at_corner` asks the editor what is picked
(`EditorQuery::Selection`) and adds a marker at the first picked corner; `rename` answers `Op::Popup`, a menu at
the mouse; `clear` answers `remove_all_markers()`.

**6. `rename_picked`** is told the popup's item and the entries chosen in the editor. It answers an
`Op::Replace` for each chosen marker, inside an `Op::Group`: one step of undo.

**7. `panel_section`** answers the section's widgets as a `Page`, as a program's own page is made
([widgets_gallery](../../../mods/widgets_gallery/README.md)). **`panel_changed`** is told the token of the widget
the player changed: it keeps the new height or colour, or answers `Op::Select` and `Op::FocusCamera` for a
marker's row.

**8. `draw_pins`** answers what the overlay draws in the world, in metres: an `Overlay3Cmd::Line`, a `Marker`
and a `Label` for each marker.

**9. Three functions the handlers share.** `read_markers` asks the game for the document's entries
(`EditorQuery::Document`) and reads each payload with `decode_payload`. `add_marker` answers an `Op::Add` with
the new marker's values (`encode_payload`). `remove_all_markers` answers an `Op::Remove` for each, in one group.

### The course builder

`builder/src/lib.rs`. The game calls `build_course` for each phase; `job.editor` says which:

```rust
fn build_course(job: BuildIn) -> Result<Course, Failure> {
    match &job.editor {
        // A race on a drive whose document has no markers.
        None => stage_course(&job),
        Some(editor) => match editor.base {
            // The first phase, of the editor or of a race.
            None => stage_course(&job),
            // The second phase: the first phase's course, with the poles.
            Some(first_phase_course) => with_poles(first_phase_course, &editor.entries),
        },
    }
}
```

The editor asks for the first phase when the mode opens and for the second after each change of the markers. A
race on the rally asks the same way when the drive's document has markers (the game reads the document the editor
saved), so the poles stand in the race as in the editor; with no markers it asks once, and `job.editor` is `None`.

**1. `stage_course`** (the first phase) reads the first stage's course file and preferences, turns the road round
when the rally is driven the other way (`turn_round`), walks the checkpoints for the timed lines (`route_of`) and
answers the course with one bank, one section and the lines. Beside the stage's own table of 256 textures
(`stage_textures`, read from the preferences) it puts three of its own, 256 to 258: the white top of the game's
picture 323, laid by a record of the builder's (`pole_record`) and tinted with each of `COLOURS`.

**2. `with_poles`** (the second phase) reads the first phase's course back (`Course::parse`) and, for each entry of
the kind `KIND_MARKER`, reads its place, height and colour (`decode_payload`) and calls `add_pole`.

**3. `add_pole`** adds eight points (the foot and the top of a square column 0.4 m wide) and four faces, its sides,
after the last ones, so every face of the stage keeps its number. Each side is drawn from both sides
(`TWO_SIDED`), names the texture of the marker's colour (a number past 255: its low eight bits in the face's
texture byte, its high bits at `0x26`) and its four corners in the order a texture lays its picture. For a race the
game files the new faces into the cells of their places.

## Building this sample

`tools/programs/build_mods.sh` builds the two programs with the other samples and copies both to
`mods/markers/programs/`.

## Make your own

Start from `rc2k --new-mod <id> --program` in the game's folder, and build with the new project's `build.sh` or
`build.cmd`, not with `cargo build`: cargo only compiles; the script also copies the program into the mod and
has the game check it. Then replace the HUD handler of the new program's `init` with an `EditorMode`, starting
with `open` and one command, and take the `[[hud_pieces]]` table out of the mod's `mod.toml`.

## Wiki

- [Editor modes](../../../wiki/modding/Program-editor-modes.md)
- [Course builders](../../../wiki/modding/Program-course-builders.md)
- [Course files](../../../wiki/contributing/Course-files.md)
- [Interface programs](../../../wiki/modding/Program-interface.md): pages and widgets
