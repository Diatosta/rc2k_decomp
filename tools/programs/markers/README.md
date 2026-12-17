# markers

A sample mod with one program: a mode of the stage editor that puts named markers on a stage. It is the small
sample of everything a mode can have: a document of entries, a tool, commands, a popup menu, a section of the
panel and an overlay drawn in the world. The game's tests run it (`src/programs/interface_tests.rs`).

## What the player sees

In the stage editor, a mode "Markers" in the list of modes. In it:

- key J takes the tool "Put a marker": a click on a face puts a marker there;
- key P puts a marker at the picked corner;
- Ctrl+K opens a popup of names for the marker chosen in the list of entries;
- the panel has a section "Markers": how many there are, the height and colour of new ones, a button that
  takes all away, and a row for each marker that chooses it and turns the camera to it;
- each marker is drawn as a pole with a diamond and its name.

The markers are kept in a file of the mod's store for each stage, with undo and redo. The stage is not changed.

The mod has a second mode, "Markers (built course)", the same on a course that a course builder makes, and an
entry on the mods page for it. The game opens a mode of that kind on the document of a rally's drive whose
course the mod's builder makes ([connected](../../../mods/connected/README.md) has such a rally). This sample
has no rally, so in the game the entry is answered with the notice "no drive of a rally in force has that
document"; the game's tests open the mode themselves.

## The files

```
tools/programs/markers/
  mod/mod.toml                      the manifest: the program, and the course builder of the second mode
  mod/programs/markers.wasm         the program (built; not kept in git)
  mod/programs/rebuild_builder.wasm the course builder of the sample rebuild_test (built; not kept in git)
  Cargo.toml                        the crate: its name and its one dependency, the API crate rc2k_program
  src/lib.rs                        the whole program
```

## How it works

`src/lib.rs`, top to bottom. The program never holds the markers: the game keeps the document. A handler asks
the game what it needs to know (a query) and answers with ops, which the game checks and applies.

**1. `init`** names the functions for the mods page's entry, then describes the mode in a `ModeSpec`, part by
part:

| Part | What it gives the editor |
| --- | --- |
| `documents` (`DocumentSpec`) | the document `markers`, kept in `markers/<stage>.toml` of the mod's store |
| `kinds` (`EntryKind`, from `marker_kind`) | what a marker holds: a name, a place, a height, a colour |
| `tools` (`ToolSpec`) | the tool on the shelf: its key, and that a click picks a face |
| `commands` (`CommandSpec`) | the three commands: an id, the words, a key, what must be picked |
| `panels` (`PanelSpec`) | the section of the panel |
| `overlays` (`OverlaySpec`) | the overlay, and that its drawing stays good until the document changes |

The second mode is a copy of the first on the course the mod's course builder makes, in two phases
(`course = ModeCourse::BuiltInTwoPhases`).
Then the mode's handlers, the same for both:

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

**3. `mods_page_entries` and `entry_picked`** add the mods page's entry and answer its pick with
`Action::OpenEditor`.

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
to `mod/programs/`. Copy `mod/` into the game's `mods` folder as `markers`, switch it on at options, mods, and
open the stage editor.

## Make your own

Start from `rc2k --new-mod <id> --program` in the game's folder, and build with the new project's `build.sh` or
`build.cmd`, not with `cargo build`: cargo only compiles; the script also copies the program into the mod and
has the game check it. Then replace the HUD handler of the new program's `init` with an `EditorMode`, starting
with `open` and one command, and take the `[[hud_pieces]]` table out of the mod's `mod.toml`.

## Wiki

- [Editor modes](../../../wiki/Program-editor-modes.md)
- [Interface programs](../../../wiki/Program-interface.md): pages and widgets
