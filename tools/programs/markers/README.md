# markers: the program

The source of the sample mod [markers](../../../mods/markers/README.md): a mode of the stage editor that puts named
markers on a course. That page says what the player sees and how to try it; this one walks through the mod's files
and the program's code.

## The files

The mod has two halves: what the game loads, in `mods/markers/`, and the program's source, here in
`tools/programs/markers/`. The words the editor shows are plain words in the code: the mod has no language files.

| File | What it is for |
| --- | --- |
| `mods/markers/mod.toml` | the manifest: the program, and the course builder `programs/rebuild_builder.wasm` the course mode opens on |
| `mods/markers/rallies/sample.toml` | the rally "Markers sample": one drive, on a course the course builder makes; the mods page's entry is its document |
| `mods/markers/programs/markers.wasm` | the built program (made by the build, not kept in git) |
| `mods/markers/programs/rebuild_builder.wasm` | the course builder of the sample [rebuild_test](../rebuild_test/README.md), built from its source and copied here |
| `mods/markers/markers/<target>.toml`, `mods/markers/markers/course-<target>.toml` | the markers of a stage, and of the rally's course: the documents the editor writes when the player saves (the templates `markers/{target}.toml` and `markers/course-{target}.toml`; the mod ships none) |
| `mods/markers/README.md` | what the player sees and how to try it |
| `tools/programs/markers/Cargo.toml` | the crate: its name and its one dependency, the API crate `rc2k_program` |
| `tools/programs/markers/src/lib.rs` | the whole program |

## How it works

### The rally and the course builder

A mode of the stage editor works either on a stage as its files hold it, or on a course a program builds. The
game opens a mode of the second kind only on a course that a rally drives: the mode's target is the document
of a rally's drive whose course the mod's builder makes. So a mod with such a mode has three more parts.

The manifest has a course builder beside the program. This mod borrows the builder of the sample
[rebuild_test](../rebuild_test/README.md), which answers a stage of the game as the course:

```toml
[[programs]]
file = "programs/rebuild_builder.wasm"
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

### The program

`src/lib.rs`, top to bottom. The program never holds the markers: the game keeps the document. A handler asks
the game what it needs to know (a query) and answers with ops, which the game checks and applies.

**1. `init`** names the functions for the mods page's entry, then describes the mode in a `ModeSpec`, part by
part:

| Part | What it gives the editor |
| --- | --- |
| `documents` (`DocumentSpec`) | the document `markers` and its file's name, `markers/{target}.toml`: the game saves it in the mod's folder (for a mod in an archive, in the player's `var/mods/markers/documents/`) |
| `kinds` (`EntryKind`, from `marker_kind`) | what a marker holds: a name, a place, a height, a colour |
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

**2. `marker_kind`** is the kind of entry: its number, its name, its document and its four `Field`s (a tag, a
key in the saved file, the words in the editor, the type of the value, whether an entry must have it).

**3. `mods_page_entries` and `entry_picked`.** The first is given `menu.drive_documents`, the documents of the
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

**4. `mode_opened`** answers one op: `Op::Status`, a line in the editor's status bar.

**5. `tool_used`** is told what happened to the tool. On `ToolEvent::Click` it is given the place the click met
the course, and answers `add_marker(place)`.

**6. `command_run`** is told the command's id. `at_corner` asks the editor what is picked
(`EditorQuery::Selection`) and adds a marker at the first picked corner; `rename` answers `Op::Popup`, a menu at
the mouse; `clear` answers `remove_all_markers()`.

**7. `rename_picked`** is told the popup's item and the entries chosen in the editor. It answers an
`Op::Replace` for each chosen marker, inside an `Op::Group`: one step of undo.

**8. `panel_section`** answers the section's widgets as a `Page`, as a program's own page is made
([widgets_gallery](../../../mods/widgets_gallery/README.md)). **`panel_changed`** is told the token of the widget
the player changed: it keeps the new height or colour, or answers `Op::Select` and `Op::FocusCamera` for a
marker's row.

**9. `draw_pins`** answers what the overlay draws in the world, in metres: an `Overlay3Cmd::Line`, a `Marker`
and a `Label` for each marker.

**10. Three functions the handlers share.** `read_markers` asks the game for the document's entries
(`EditorQuery::Document`) and reads each payload with `decode_payload`. `add_marker` answers an `Op::Add` with
the new marker's values (`encode_payload`). `remove_all_markers` answers an `Op::Remove` for each, in one group.

## Building this sample

`tools/programs/build_mods.sh` builds the program and the course builder with the other samples and copies both
to `mods/markers/programs/`.

## Make your own

Start from `rc2k --new-mod <id> --program` in the game's folder, and build with the new project's `build.sh` or
`build.cmd`, not with `cargo build`: cargo only compiles; the script also copies the program into the mod and
has the game check it. Then replace the HUD handler of the new program's `init` with an `EditorMode`, starting
with `open` and one command, and take the `[[hud_pieces]]` table out of the mod's `mod.toml`.

## Wiki

- [Editor modes](../../../wiki/modding/Program-editor-modes.md)
- [Interface programs](../../../wiki/modding/Program-interface.md): pages and widgets
