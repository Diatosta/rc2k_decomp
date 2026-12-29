//! The interface program of the sample mod `markers`: a mode of the stage editor that puts named
//! markers on a course. A marker is an entry of the mode's document: a name, a place, a height and
//! a colour (`../kinds`). The mod's course builder (`../builder`) stands a pole at each marker, so
//! the markers are on the course in a race too.
//!
//! What the player has in the mode, and the function the editor calls for each:
//!
//! - the tool "Put a marker" (key J): a click on a face puts a marker there ([`tool_used`]);
//! - three commands ([`command_run`]): P puts a marker at the picked corner, Ctrl+K opens a
//!   popup of names for the chosen marker ([`rename_picked`] is told the name picked), and
//!   "Take every marker away";
//! - a section of the editor's panel ([`panel_section`]) that lists the markers and sets the
//!   height and colour of new ones ([`panel_changed`]);
//! - an overlay ([`draw_pins`]): each marker drawn in the world as a pole with its name;
//! - the markers as places to go to ([`marker_places`]): the editor lists them in its panel,
//!   marks them on its map and goes from one to the next with PageDown.
//!
//! [`init`] tells the game all of it. The program never holds the document: the game does, with
//! its undo, redo and saving. A handler asks the game what it needs to know (a query) and
//! answers with ops, which the game checks and applies.
#![deny(unsafe_code)]

use markers_kinds::{
    COLOURS, DEFAULT_COLOUR, DEFAULT_HEIGHT, DOCUMENT, F_AT, F_COLOUR, F_HEIGHT, F_NAME,
    KIND_MARKER, marker_kind,
};
use rc2k_program::action::Action;
use rc2k_program::editor::calls::{
    CommandIn, MenuPickIn, OpenIn, PanelEventIn, PanelIn, ToolEvent, ToolIn,
};
use rc2k_program::editor::entry::{Value, decode_payload, encode_payload};
use rc2k_program::editor::keys::{CTRL, Key, KeyCode};
use rc2k_program::editor::mode::{
    CHANGE_DOCUMENT, CommandSpec, DocumentSpec, ModeCourse, ModeSpec, OverlaySpec, OverlayValidity,
    PanelSpec, PanelWhen, PickMode, SelectionRule, ToolSpec,
};
use rc2k_program::editor::ops::{Op, PopupItem, Selection};
use rc2k_program::editor::overlay3::{MarkerShape, Overlay3Cmd, OverlayIn};
use rc2k_program::editor::places::{ModePlace, PlacesIn, PlacesSpec};
use rc2k_program::editor::query::{EditorAnswer, EditorQuery, EntryRecord, SelectionRecord};
use rc2k_program::guest::{self, Failure, Level};
use rc2k_program::handlers::{EditorMode, Handlers};
use rc2k_program::menu::{EntriesIn, EntriesOut, Entry, PickIn, Place};
use rc2k_program::page::{ListItem, Page, PageValue, Widget};
use rc2k_program::registration::InitIn;
use std::cell::Cell;

/// The ids of the two modes: the mod's id, a colon, a name. `markers:place` is offered in the
/// stage editor on a stage of the mod itself; `markers:course` is opened from the mod's entry on
/// the mods page, on the course of the mod's rally (the file mods/markers/rallies/sample.toml),
/// which the mod's course builder makes. The words the editor shows ("Markers", the help, the
/// tool's and commands' names) are plain words in this file: the mod has no language files.
const PLACE_MODE: &str = "markers:place";
const COURSE_MODE: &str = "markers:course";

/// The most bytes of the document's file.
const DOCUMENT_BYTES: u32 = 64 << 10;
/// The most markers the panel lists.
const MOST_LISTED: usize = 12;

/// The names the rename popup offers.
const NAMES: [&str; 4] = ["Start", "Finish", "Water", "Danger"];

/// The tokens of the panel section's widgets: `panel_changed` is told the token of the widget
/// the player changed. A row of the list of markers has `T_ROW` plus its marker's entry id.
const T_HEIGHT: u32 = 2;
const T_COLOUR: u32 = 3;
const T_CLEAR: u32 = 5;
const T_ROW: u32 = 1000;

/// A metre in the course's units.
const METRE: f32 = 65536.0;

// What new markers are made like: the player sets it in the panel. The program runs for as long
// as the mod is on, so its statics keep their values from one call to the next.
thread_local! {
    /// The height of a new marker, in hundredths of a metre.
    static NEW_HEIGHT: Cell<i32> = const { Cell::new(300) };
    /// The colour of a new marker: its place in `COLOURS`.
    static NEW_COLOUR: Cell<u8> = const { Cell::new(0) };
}

/// Called once, when the game starts the program. The answer is the list of what the program
/// handles, and the two modes it adds to the stage editor.
fn init(_game: InitIn) -> Result<Handlers, Failure> {
    let mut handlers = Handlers::new();
    // "When the mods page shows this mod, call `mods_page_entries`: I add an entry to it."
    handlers.menu_entries(Place::ModsPages, mods_page_entries);
    // "When the player picks my entry, call `entry_picked`."
    handlers.menu_pick(entry_picked);

    // The mode on a stage of the mod: what the editor shows for it.
    let mut place_mode = ModeSpec::new(PLACE_MODE, "Markers");
    place_mode.help = "Put named markers on the stage. J is the Put tool: click a face. P puts one at the picked corner, \
               Ctrl+K renames the chosen marker, the panel lists them and sets the height and colour of new ones."
        .into();
    // The document the markers are kept in: a file of the mod's store for each stage
    // (`{target}` is the stage's key), and the one kind of entry it holds. The editor writes
    // the file when the player saves: in the mod's folder, mods/markers/markers/<stage>.toml,
    // for a mod installed as a folder. The mod ships none.
    place_mode.documents = vec![DocumentSpec::new(
        DOCUMENT,
        "markers/{target}.toml",
        DOCUMENT_BYTES,
    )];
    place_mode.kinds = vec![marker_kind()];
    // The tool on the editor's shelf: key J, a click picks a face.
    let mut put_tool = ToolSpec::new("put", "Put a marker", PickMode::Face);
    put_tool.key = Some(Key::plain(b'J'));
    put_tool.hint = "Click a face to put a marker there".into();
    // The tooltip says what the tool is for; the hint is the status bar's line while it is in hand.
    put_tool.tip = "Puts a marker pole on the face you click. Pick its height and colour in the Markers section first.".into();
    place_mode.tools = vec![put_tool];
    // The commands: an id (what `command_run` is told), the words in the editor's menu, a key,
    // and what must be picked for the command to be offered.
    let mut at_corner = CommandSpec::new("at_corner", "Marker at the picked corner");
    at_corner.key = Some(Key::plain(b'P'));
    at_corner.enabled_when = SelectionRule::Places(1);
    at_corner.tip = "Puts a marker pole on the picked corner place, with the height and colour chosen in the Markers section.".into();
    let mut rename = CommandSpec::new("rename", "Rename the chosen marker");
    rename.key = Some(Key::with(KeyCode::Char(b'K'), CTRL));
    rename.enabled_when = SelectionRule::Entry;
    let clear = CommandSpec::new("clear", "Delete every marker");
    place_mode.commands = vec![at_corner, rename, clear];
    // The section of the editor's panel, shown whatever is picked.
    let mut list_section = PanelSpec::new("list", "Markers", PanelWhen::Always);
    list_section.order = 1;
    place_mode.panels = vec![list_section];
    // The overlay: its drawing stays good until the document changes, and it starts switched on.
    let mut pins = OverlaySpec::new(
        "pins",
        "Marker poles",
        OverlayValidity::UntilChange(CHANGE_DOCUMENT),
    );
    pins.default_on = true;
    pins.tip = "Draws a coloured pole at each marker, so you can see where they stand.".into();
    place_mode.overlays = vec![pins];
    // The markers are places to go to: the editor lists them under this title in its panel, marks
    // them on its map (Shift+M) and goes to the next with PageDown.
    place_mode.places = Some(PlacesSpec::new("Go to a marker"));

    // The same mode on the course of the mod's rally, which the mod's course builder makes
    // (`programs/markers_builder.wasm`, the second program of the manifest mods/markers/mod.toml:
    // the course of a stage of the game). It is built in two phases: after each change of the
    // markers the builder's second phase stands the poles again, and a race on the rally is
    // built the same way.
    let mut course_mode = place_mode.clone();
    course_mode.id = COURSE_MODE.into();
    course_mode.label = "Markers (built course)".into();
    course_mode.course = ModeCourse::BuiltInTwoPhases;
    // Its markers go to a file of their own, mods/markers/markers/course-<target>.toml.
    course_mode.documents[0].template = "markers/course-{target}.toml".into();

    // Both modes have the same handlers: the function the editor calls for each thing the
    // player does in the mode.
    for spec in [place_mode, course_mode] {
        let mut mode = EditorMode::new(spec);
        // "When the editor opens in the mode, call `mode_opened`."
        mode.open(mode_opened);
        // "When the player takes the mode's tool, clicks with it or puts it away, call
        // `tool_used`."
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
        // "When the editor needs the places to go to, call `marker_places`."
        mode.places(marker_places);
        handlers.editor_mode(mode);
    }
    Ok(handlers)
}

/// The handler of `Event::MenuEntries` for the mods page: one entry for each course the mod's
/// course builder makes for a rally. The game lists them in `menu.drive_documents`: a rally whose
/// `[course]` names this mod's builder is one drive, and a drive has one document, the file the
/// markers put on its course are kept in. This mod's rally, mods/markers/rallies/sample.toml
/// (`name = "Markers sample"`), gives one: "Markers sample, forwards".
fn mods_page_entries(menu: EntriesIn) -> Result<EntriesOut, Failure> {
    let mut entries = EntriesOut::new();
    for document in menu.drive_documents {
        // The entry's key is the document's target: `entry_picked` is told it.
        let label = format!("Markers on: {}", document.title);
        entries.add.push(Entry::new(document.target, label));
    }
    Ok(entries)
}

/// The handler of `Event::MenuPick`: the player picked the entry of a document. The game was to
/// build that drive's course and open its editor on it in the course mode (it has no editor any
/// more: the player reads that). A target is the
/// document's key; the game opens a mode with a course builder only on a target that is the
/// document of a rally's drive.
fn entry_picked(picked: PickIn) -> Result<Action, Failure> {
    Ok(Action::OpenEditor {
        mode: COURSE_MODE.into(),
        target: picked.pick.key,
    })
}

/// The modes' `open` handler: the editor has opened in the mode. The answer is one op, a line
/// in the editor's status bar that tells the keys.
fn mode_opened(_opened: OpenIn) -> Result<Vec<Op>, Failure> {
    Ok(vec![Op::Status {
        text: "J is the Put tool, P puts one at the picked corner, Ctrl+K renames the chosen one"
            .into(),
        refused: false,
    }])
}

/// The modes' `tool` handler: something happened to the tool `call.tool` (the mode has one,
/// "put"). A click on a face puts a marker at the place clicked.
fn tool_used(call: ToolIn) -> Result<Vec<Op>, Failure> {
    match call.event {
        // The player took the tool.
        ToolEvent::Activate => Ok(vec![Op::Status {
            text: "Put: click a face to put a marker there".into(),
            refused: false,
        }]),
        // A click: `place` is where on the face it met the course, if it met a face.
        ToolEvent::Click(click) => match click.place {
            Some(place) => add_marker(place),
            None => Ok(vec![Op::Status {
                text: "nothing there to put a marker on".into(),
                refused: true,
            }]),
        },
        // The tool put away, Enter, Escape: nothing to do.
        _ => Ok(Vec::new()),
    }
}

/// The modes' `command` handler: the player ran the command `run.command`, by its key or from
/// the editor's menu.
fn command_run(run: CommandIn) -> Result<Vec<Op>, Failure> {
    match run.command.as_str() {
        // P: a marker at the first picked corner.
        "at_corner" => {
            // Ask the editor what is picked: the faces, and the places of the picked corners.
            let answer: EditorAnswer<SelectionRecord> = guest::editor_query(
                &EditorQuery::Selection,
                EditorQuery::Selection.answer_room(),
            )?;
            let picked = answer
                .items
                .into_iter()
                .next()
                .ok_or("the editor told no selection")?;
            match picked.places.first() {
                Some(place) => add_marker(*place),
                None => Ok(vec![Op::Status {
                    text: "pick a corner first".into(),
                    refused: true,
                }]),
            }
        }
        // Ctrl+K: a popup menu at the mouse with the names. Each item has a token, here the
        // name's place in `NAMES`; the pick comes to `rename_picked`.
        "rename" => {
            let mut items = Vec::new();
            for (place, name) in NAMES.into_iter().enumerate() {
                items.push(PopupItem::new(name, place as u32));
            }
            Ok(vec![Op::Popup { items }])
        }
        "clear" => remove_all_markers(),
        other => Err(Failure(format!("the mode has no command {other}"))),
    }
}

/// The modes' `menu_pick` handler: the player picked the item `picked.token` of the rename
/// popup. The markers chosen in the editor's list of entries (`picked.entries`, by entry id)
/// get that name.
fn rename_picked(picked: MenuPickIn) -> Result<Vec<Op>, Failure> {
    let Some(name) = NAMES.get(picked.token as usize) else {
        return Err("the popup has no such name".into());
    };
    // One `Op::Replace` for each chosen marker: the entry's id and all its values again, with
    // the new name.
    let (markers, _) = read_markers()?;
    let mut replaces = Vec::new();
    for marker in markers {
        if !picked.entries.contains(&marker.id) {
            continue;
        }
        let values = [
            (F_NAME, Value::Text((*name).into())),
            (F_AT, Value::Place(marker.at)),
            (F_HEIGHT, Value::Milli(marker.height)),
            (F_COLOUR, Value::Choice(marker.colour as u8)),
        ];
        replaces.push(Op::Replace {
            id: marker.id,
            payload: encode_payload(&values)?,
        });
    }
    if replaces.is_empty() {
        return Ok(vec![Op::Status {
            text: "choose a marker first".into(),
            refused: true,
        }]);
    }
    Ok(vec![
        // A group is one step of undo, under this label in the editor's history.
        Op::Group {
            label: format!("rename to {name}"),
            ops: replaces,
        },
        Op::Status {
            text: format!("renamed to {name}"),
            refused: false,
        },
    ])
}

/// The modes' `panel` handler: the editor shows the mode's section of its panel. The answer is
/// the section's widgets, as a page's: how many markers there are, the height and colour of new
/// ones, a button that takes all away, and the first markers as rows.
fn panel_section(_asked: PanelIn) -> Result<Page, Failure> {
    let (markers, total) = read_markers()?;
    let mut widgets = vec![
        Widget::Fact {
            label: "Markers".into(),
            value: total.to_string(),
        },
        // 0.50 m to 20.00 m in steps of 0.25 m: a number with 2 decimals counts hundredths.
        Widget::Number {
            token: T_HEIGHT,
            label: "Height of new markers (m)".into(),
            min: 50,
            max: 2000,
            step: 25,
            value: NEW_HEIGHT.get(),
            decimals: 2,
        },
        // A `State` gives the tooltip of the widget with its token; a button whose label says it
        // all (the last one) has none.
        Widget::State {
            token: T_HEIGHT,
            enabled: true,
            highlight: false,
            tick: false,
            help: String::new(),
            tip: "How tall the poles of the markers you put next are, from 0.50 m to 20 m.".into(),
        },
        Widget::Choice {
            token: T_COLOUR,
            label: String::new(),
            options: vec![
                COLOURS[0].0.into(),
                COLOURS[1].0.into(),
                COLOURS[2].0.into(),
            ],
            selected: u32::from(NEW_COLOUR.get()),
        },
        Widget::State {
            token: T_COLOUR,
            enabled: true,
            highlight: false,
            tick: false,
            help: String::new(),
            tip: "The colour of the poles of the markers you put next.".into(),
        },
        Widget::Button {
            token: T_CLEAR,
            label: "Delete every marker".into(),
        },
    ];
    // A row for each marker: its name, its colour's name beside it, and a token that says
    // which marker it is.
    let mut rows = Vec::new();
    for marker in markers.iter().take(MOST_LISTED) {
        let mut row = ListItem::new(marker.name.clone(), T_ROW + marker.id);
        row.value = COLOURS[marker.colour].0.into();
        rows.push(row);
    }
    if !rows.is_empty() {
        widgets.push(Widget::List(rows));
    }
    Ok(Page::new("Markers", widgets))
}

/// The modes' `panel_event` handler: the player changed the widget `change.token` of the
/// section, or pressed it.
fn panel_changed(change: PanelEventIn) -> Result<Vec<Op>, Failure> {
    match (change.token, change.value) {
        // The height of new markers: kept for the next marker put.
        (T_HEIGHT, PageValue::Int(hundredths)) => {
            NEW_HEIGHT.set(hundredths);
            Ok(vec![Op::Status {
                text: format!(
                    "new markers are {:.2} m tall",
                    f64::from(hundredths) / 100.0
                ),
                refused: false,
            }])
        }
        // The colour of new markers: the place of the option chosen.
        (T_COLOUR, PageValue::Index(colour)) => {
            let colour = (colour as usize).min(COLOURS.len() - 1);
            NEW_COLOUR.set(colour as u8);
            Ok(vec![Op::Status {
                text: format!("new markers are {}", COLOURS[colour].0),
                refused: false,
            }])
        }
        (T_CLEAR, _) => remove_all_markers(),
        // A row of the list: its marker becomes the entry chosen in the editor, and the
        // camera looks at it.
        (row, _) if row >= T_ROW => {
            let id = row - T_ROW;
            let (markers, _) = read_markers()?;
            match markers.iter().find(|marker| marker.id == id) {
                Some(marker) => Ok(vec![
                    Op::Select(Selection::Entries(vec![id])),
                    Op::FocusCamera(marker.at),
                    Op::Status {
                        text: format!("{} chosen", marker.name),
                        refused: false,
                    },
                ]),
                None => Ok(vec![Op::Status {
                    text: "that marker is gone".into(),
                    refused: true,
                }]),
            }
        }
        _ => Ok(Vec::new()),
    }
}

/// The modes' `overlay` handler: the editor draws the overlay "Marker poles". The answer is
/// what to draw in the world, in metres: for each marker a line from its place up to its
/// height, a diamond at the top and the name beside it.
fn draw_pins(_asked: OverlayIn) -> Result<Vec<Overlay3Cmd>, Failure> {
    // The editor may ask while the mode is not the open one: then the game has no document to
    // answer from, and there is nothing to draw.
    let Ok((markers, _)) = read_markers() else {
        return Ok(Vec::new());
    };
    let mut drawing = Vec::new();
    for marker in markers {
        // The marker's place, from the course's units into metres, and the pole's top.
        let foot = [
            marker.at[0] as f32 / METRE,
            marker.at[1] as f32 / METRE,
            marker.at[2] as f32 / METRE,
        ];
        let top = [foot[0], foot[1] + marker.height as f32 / 1000.0, foot[2]];
        let colour = COLOURS[marker.colour].1;
        drawing.push(Overlay3Cmd::Line {
            a: foot,
            b: top,
            width: 3,
            rgba: colour,
        });
        drawing.push(Overlay3Cmd::Marker {
            at: top,
            shape: MarkerShape::Diamond,
            size: 12,
            rgba: colour,
        });
        drawing.push(Overlay3Cmd::Label {
            at: top,
            text: marker.name,
            rgba: [255, 255, 255, 255],
        });
    }
    Ok(drawing)
}

/// The handler of the editor's `Places` event: a place at each marker, by its name, with no
/// direction (the camera keeps its heading when it goes there) and its height as a note.
fn marker_places(_asked: PlacesIn) -> Result<Vec<ModePlace>, Failure> {
    let (markers, _) = read_markers()?;
    let mut places: Vec<ModePlace> = Vec::new();
    for marker in markers {
        // The editor tells places apart by their names: two markers renamed alike get a number.
        // A marker with no name is listed as "Marker".
        let base = if marker.name.is_empty() {
            "Marker"
        } else {
            marker.name.as_str()
        };
        let mut name = base.to_owned();
        let mut again = 1;
        while places.iter().any(|p| p.name == name) {
            again += 1;
            name = format!("{base} ({again})");
        }
        let mut place = ModePlace::new(name, marker.at, marker.at);
        place.note = format!("{:.1} m", f64::from(marker.height) / 1000.0);
        places.push(place);
    }
    Ok(places)
}

/// A marker of the document: its entry's id and what its fields hold.
struct Marker {
    id: u32,
    name: String,
    /// The place, in the course's units.
    at: [i32; 3],
    /// Thousandths of a metre.
    height: i32,
    /// The colour's place in `COLOURS`.
    colour: usize,
}

/// Asks the game for the document's entries and reads the markers out of them. Also answers
/// how many entries the document has in all.
fn read_markers() -> Result<(Vec<Marker>, u32), Failure> {
    // The query: up to 512 entries of the document, from its first.
    let query = EditorQuery::Document {
        name: DOCUMENT.into(),
        start: 0,
        count: 512,
    };
    // The answer is a header (with the count of all entries) and a record for each entry: its
    // id, its kind and its payload.
    let answer: EditorAnswer<EntryRecord> = guest::editor_query(&query, query.answer_room())?;
    let (header, entries) = (answer.header, answer.items);
    let kind = marker_kind();
    let mut markers = Vec::new();
    for entry in entries {
        if entry.kind != KIND_MARKER {
            continue;
        }
        // The payload as the values of the kind's fields, each with its field's tag.
        let Ok(values) = decode_payload(&kind, &entry.payload) else {
            guest::log(Level::Warn, "an entry of the document is not a marker");
            continue;
        };
        // A marker saved without a height or a colour has the defaults.
        let mut marker = Marker {
            id: entry.id,
            name: String::new(),
            at: [0; 3],
            height: DEFAULT_HEIGHT,
            colour: DEFAULT_COLOUR,
        };
        for (tag, value) in values {
            match (tag, value) {
                (F_NAME, Value::Text(name)) => marker.name = name,
                (F_AT, Value::Place(at)) => marker.at = at,
                (F_HEIGHT, Value::Milli(height)) => marker.height = height,
                (F_COLOUR, Value::Choice(colour)) => {
                    marker.colour = usize::from(colour).min(COLOURS.len() - 1);
                }
                _ => {}
            }
        }
        markers.push(marker);
    }
    Ok((markers, header.total))
}

/// The ops that put a new marker at `at` (the tool's click and the command P): an entry of the
/// kind "marker" named after how many there are, with the height and colour set in the panel,
/// and a line in the status bar.
fn add_marker(at: [i32; 3]) -> Result<Vec<Op>, Failure> {
    let (_, total) = read_markers()?;
    let name = format!("Marker {}", total + 1);
    // The entry's values, each under the tag of its field. The panel's height is hundredths of
    // a metre, the field's thousandths.
    let values = [
        (F_NAME, Value::Text(name.clone())),
        (F_AT, Value::Place(at)),
        (F_HEIGHT, Value::Milli(NEW_HEIGHT.get() * 10)),
        (F_COLOUR, Value::Choice(NEW_COLOUR.get())),
    ];
    Ok(vec![
        // The game adds the entry to the document and numbers it.
        Op::Add {
            kind: KIND_MARKER,
            payload: encode_payload(&values)?,
        },
        Op::Status {
            text: format!("{name} put"),
            refused: false,
        },
    ])
}

/// The ops that take every marker out of the document (the command "clear" and the panel's
/// button), as one step of undo.
fn remove_all_markers() -> Result<Vec<Op>, Failure> {
    let (markers, _) = read_markers()?;
    if markers.is_empty() {
        return Ok(vec![Op::Status {
            text: "there are no markers".into(),
            refused: false,
        }]);
    }
    let mut removes = Vec::new();
    for marker in &markers {
        removes.push(Op::Remove { id: marker.id });
    }
    Ok(vec![
        Op::Group {
            label: "delete the markers".into(),
            ops: removes,
        },
        Op::Status {
            text: format!("{} marker(s) deleted", markers.len()),
            refused: false,
        },
    ])
}

// Connects `init` to the game.
rc2k_program::interface_program!(init);
