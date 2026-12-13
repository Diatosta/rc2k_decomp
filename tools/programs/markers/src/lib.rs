//! Markers: a sample editor mod. In the stage editor it puts named markers on a stage: a tool
//! (key J) puts one where a face is clicked, a command (P) puts one at the picked corner, another
//! (Ctrl+K) renames the chosen marker from a popup menu, a panel section lists them and sets what
//! new ones look like, and an overlay draws each as a pole with its name. It knows nothing of any
//! rally: it is made of the editor extension API alone.
//!
//! The program never holds the document. It is called with an event, asks the game what it needs
//! (queries) and answers with ops; the game checks and applies them, keeps undo and redo, and tells
//! the player about unsaved entries.
#![deny(unsafe_code)]

use rc2k_program::action::Action;
use rc2k_program::editor::calls::{ClickIn, EditorCallIn, ToolEvent};
use rc2k_program::editor::entry::{
    EntryKind, Field, FieldType, Phase, Value, decode_payload, encode_payload,
};
use rc2k_program::editor::keys::{CTRL, Key, KeyCode};
use rc2k_program::editor::mode::{
    CHANGE_DOCUMENT, CommandSpec, DocumentFormat, DocumentSpec, HostEdits, ModeSpec, OverlaySpec,
    OverlayValidity, PanelSpec, PanelWhen, PickMode, SelectionRule, ToolSpec,
};
use rc2k_program::editor::ops::{Op, PopupItem, Selection, ops_reply};
use rc2k_program::editor::overlay3::{MarkerShape, Overlay3Cmd, overlay_reply};
use rc2k_program::editor::query::{
    EditorQuery, EditorTopic, EntryRecord, SelectionRecord, read_answer,
};
use rc2k_program::event::Event;
use rc2k_program::guest::{Failure, Level, editor_query, log};
use rc2k_program::menu::{EntriesIn, EntriesOut, Entry, Order, PickIn, Place, Visibility};
use rc2k_program::page::{ListItem, Page, PageValue, Widget};
use rc2k_program::registration::{InitOut, Param, Registration};
use std::cell::RefCell;

/// The one handler the mode's editor events go to.
const EDITOR: u32 = 1;
/// The handlers of the menu's entries and picks, and the numbers the course mode's two phases are
/// asked for by (the course builder the mod ships reads them from its input).
const ENTRIES: u32 = 2;
const PICK: u32 = 3;
const COURSE: u32 = 4;
const EDIT: u32 = 5;
/// The course mode's id and the target its menu entry opens it on.
const COURSE_MODE: &str = "markers:course";
const COURSE_TARGET: &str = "course";
/// The entry kind of a marker, and its fields' tags.
const KIND_MARKER: u16 = 1;
const F_NAME: u16 = 1;
const F_AT: u16 = 2;
const F_HEIGHT: u16 = 3;
const F_COLOUR: u16 = 4;
/// The document the markers are kept in.
const DOCUMENT: &str = "markers";
/// Room for an answer to a query.
const ROOM: usize = 128 << 10;
/// The most markers the document may hold, and the most a panel list shows.
const MOST_MARKERS: u32 = 200;
const MOST_LISTED: usize = 12;
/// What the colours are called and drawn as.
const COLOURS: [(&str, [u8; 4]); 3] = [
    ("red", [255, 70, 60, 255]),
    ("yellow", [255, 220, 40, 255]),
    ("blue", [80, 150, 255, 255]),
];
/// The names the rename popup offers.
const NAMES: [&str; 4] = ["Start", "Finish", "Water", "Danger"];
/// The panel's tokens, and the first of the list rows (a row's token is this plus the entry's id).
const T_HEIGHT: u32 = 2;
const T_COLOUR: u32 = 3;
const T_CLEAR: u32 = 5;
const T_ROW: u32 = 1000;
/// The course's units in a metre.
const UNITS: f32 = 65536.0;

/// What new markers are made like: a taste of the player's, kept while the program lives.
struct Taste {
    /// Hundredths of a metre.
    height: i32,
    colour: u8,
}

thread_local! {
    static TASTE: RefCell<Taste> = const { RefCell::new(Taste { height: 300, colour: 0 }) };
}

fn field(tag: u16, key: &str, label: &str, ty: FieldType, required: bool) -> Field {
    Field {
        tag,
        key: key.into(),
        label: label.into(),
        ty,
        required,
    }
}

fn marker_kind() -> EntryKind {
    EntryKind {
        id: KIND_MARKER,
        name: "Marker".into(),
        phase: Phase::AfterBuild,
        document: DOCUMENT.into(),
        fields: vec![
            field(
                F_NAME,
                "name",
                "Name",
                FieldType::Text { max_chars: 24 },
                true,
            ),
            field(F_AT, "at", "Place", FieldType::Place, true),
            field(
                F_HEIGHT,
                "height",
                "Height",
                FieldType::Metres {
                    min: 500,
                    max: 20_000,
                    decimals: 2,
                },
                false,
            ),
            field(
                F_COLOUR,
                "colour",
                "Colour",
                FieldType::Enum {
                    options: COLOURS.iter().map(|(n, _)| (*n).into()).collect(),
                },
                false,
            ),
        ],
        face_refs: 0,
        max_entries: MOST_MARKERS,
    }
}

fn mode() -> ModeSpec {
    ModeSpec {
        id: "markers:place".into(),
        label: "Markers".into(),
        help: "Put named markers on the stage. J is the Put tool: click a face. P puts one at the picked corner, \
               Ctrl+K renames the chosen marker, the panel lists them and sets the height and colour of new ones."
            .into(),
        course_handler: 0,
        edit_handler: None,
        handler: EDITOR,
        documents: vec![DocumentSpec {
            name: DOCUMENT.into(),
            template: "markers/{target}.toml".into(),
            format: DocumentFormat::Text,
            max_bytes: 64 << 10,
        }],
        kinds: vec![marker_kind()],
        tools: vec![ToolSpec {
            id: "put".into(),
            label: "Put a marker".into(),
            key: Some(Key::plain(b'J')),
            pick: PickMode::Face,
            hint: "Click a face to put a marker there".into(),
            multi: true,
        }],
        commands: vec![
            CommandSpec {
                id: "at_corner".into(),
                label: "Marker at the picked corner".into(),
                key: Some(Key::plain(b'P')),
                enabled_when: SelectionRule::Places(1),
            },
            CommandSpec {
                id: "rename".into(),
                label: "Rename the chosen marker".into(),
                key: Some(Key::with(KeyCode::Char(b'K'), CTRL)),
                enabled_when: SelectionRule::Entry,
            },
            CommandSpec {
                id: "clear".into(),
                label: "Take every marker away".into(),
                key: None,
                enabled_when: SelectionRule::Anything,
            },
        ],
        panels: vec![PanelSpec {
            id: "list".into(),
            title: "Markers".into(),
            when: PanelWhen::Always,
            order: 1,
        }],
        overlays: vec![OverlaySpec {
            id: "pins".into(),
            label: "Marker poles".into(),
            default_on: true,
            valid_for: OverlayValidity::UntilChange(CHANGE_DOCUMENT),
        }],
        host_edits: HostEdits(0),
    }
}

/// The same mode on a course the mod's builder makes (the course of a stage of the game): the
/// markers are the document's, the second phase has nothing to change in the course.
fn course_mode() -> ModeSpec {
    let mut mode = mode();
    mode.id = COURSE_MODE.into();
    mode.label = "Markers (built course)".into();
    mode.course_handler = COURSE;
    mode.edit_handler = Some(EDIT);
    mode.documents[0].template = "markers/course-{target}.toml".into();
    mode
}

fn init() -> Result<InitOut, Failure> {
    Ok(InitOut {
        registrations: vec![
            Registration {
                event: Event::MenuEntries,
                handler: ENTRIES,
                param: Param::Place(Place::ModsPages),
            },
            Registration {
                event: Event::MenuPick,
                handler: PICK,
                param: Param::None,
            },
        ],
        modes: vec![mode(), course_mode()],
        ..Default::default()
    })
}

/// The mod's page lists one entry: the editor on the built course.
fn entries(input: &[u8]) -> Result<Vec<u8>, Failure> {
    EntriesIn::parse(input).ok_or_else(|| Failure("the entries' input does not read".into()))?;
    EntriesOut {
        add: vec![Entry {
            key: "edit_course".into(),
            label: "Edit markers on a built course".into(),
            order: Order::Last,
            enabled: true,
            visibility: Visibility::Shown,
        }],
    }
    .block()
    .map_err(|e| Failure(format!("the entries do not fit a block: {e:?}")))
}

fn pick(input: &[u8]) -> Result<Vec<u8>, Failure> {
    let pick =
        PickIn::parse(input).ok_or_else(|| Failure("the pick's input does not read".into()))?;
    let action = match pick.pick.key.as_str() {
        "edit_course" => Action::OpenEditor {
            mode: COURSE_MODE.into(),
            target: COURSE_TARGET.into(),
        },
        _ => Action::Nothing,
    };
    action
        .block()
        .map_err(|e| Failure(format!("the action does not fit a block: {e:?}")))
}

/// A marker of the document: its entry's id and what its fields say.
struct Marker {
    id: u32,
    name: String,
    at: [i32; 3],
    /// Thousandths of a metre.
    height: i32,
    colour: usize,
}

/// The markers of the document, and how many there are in all.
fn markers() -> Result<(Vec<Marker>, u32), String> {
    let query = EditorQuery::Document {
        name: DOCUMENT.into(),
        start: 0,
        count: 512,
    };
    let bytes = editor_query(&query, ROOM).map_err(|e| format!("the document's entries: {e}"))?;
    let (header, records) = read_answer(&bytes, EditorTopic::Document, EntryRecord::read)
        .ok_or("the document's entries do not read")?;
    let kind = marker_kind();
    let mut found = Vec::new();
    for record in records.into_iter().filter(|r| r.kind == KIND_MARKER) {
        let Ok(values) = decode_payload(&kind, &record.payload) else {
            log(Level::Warn, "an entry of the document is not a marker");
            continue;
        };
        let mut marker = Marker {
            id: record.id,
            name: String::new(),
            at: [0; 3],
            height: 3000,
            colour: 0,
        };
        for (tag, value) in values {
            match (tag, value) {
                (F_NAME, Value::Text(t)) => marker.name = t,
                (F_AT, Value::Place(p)) => marker.at = p,
                (F_HEIGHT, Value::Milli(v)) => marker.height = v,
                (F_COLOUR, Value::Choice(c)) => marker.colour = usize::from(c),
                _ => {}
            }
        }
        found.push(marker);
    }
    Ok((found, header.total))
}

fn payload(name: &str, at: [i32; 3], height: i32, colour: usize) -> Result<Vec<u8>, String> {
    encode_payload(&[
        (F_NAME, Value::Text(name.into())),
        (F_AT, Value::Place(at)),
        (F_HEIGHT, Value::Milli(height)),
        (F_COLOUR, Value::Choice(colour as u8)),
    ])
    .map_err(|e| format!("a marker does not fit its payload: {e:?}"))
}

fn status(text: impl Into<String>, refused: bool) -> Op {
    Op::Status {
        text: text.into(),
        refused,
    }
}

/// A marker put at `at`, named after how many there are.
fn put(at: [i32; 3]) -> Vec<Op> {
    let made = markers().and_then(|(_, total)| {
        let (height, colour) =
            TASTE.with(|t| (t.borrow().height * 10, usize::from(t.borrow().colour)));
        let name = format!("Marker {}", total + 1);
        payload(&name, at, height, colour).map(|p| (name, p))
    });
    match made {
        Ok((name, payload)) => vec![
            Op::Add {
                kind: KIND_MARKER,
                payload,
            },
            status(format!("{name} put"), false),
        ],
        Err(why) => vec![status(why, true)],
    }
}

fn click(click: &ClickIn) -> Vec<Op> {
    match click.place {
        Some(at) => put(at),
        None => vec![status("nothing there to put a marker on", true)],
    }
}

fn selection() -> Result<SelectionRecord, String> {
    let bytes =
        editor_query(&EditorQuery::Selection, ROOM).map_err(|e| format!("the selection: {e}"))?;
    let (_, mut items) = read_answer(&bytes, EditorTopic::Selection, SelectionRecord::read)
        .ok_or("the selection does not read")?;
    items.pop().ok_or_else(|| "no selection".to_owned())
}

fn at_corner() -> Vec<Op> {
    match selection() {
        Ok(s) => match s.places.first() {
            Some(at) => put(*at),
            None => vec![status("pick a corner first", true)],
        },
        Err(why) => vec![status(why, true)],
    }
}

fn clear() -> Vec<Op> {
    match markers() {
        Ok((found, _)) if found.is_empty() => vec![status("there are no markers", false)],
        Ok((found, _)) => vec![
            Op::Group {
                label: "take the markers away".into(),
                ops: found.iter().map(|m| Op::Remove { id: m.id }).collect(),
            },
            status(format!("{} marker(s) taken away", found.len()), false),
        ],
        Err(why) => vec![status(why, true)],
    }
}

fn rename_menu() -> Vec<Op> {
    vec![Op::Popup {
        items: NAMES
            .iter()
            .enumerate()
            .map(|(n, name)| PopupItem {
                label: (*name).into(),
                token: n as u32,
            })
            .collect(),
    }]
}

fn rename_to(token: u32, chosen: &[u32]) -> Vec<Op> {
    let Some(name) = NAMES.get(token as usize) else {
        return vec![status("no such name", true)];
    };
    let renamed = markers().and_then(|(found, _)| {
        let mut ops = Vec::new();
        for m in found.iter().filter(|m| chosen.contains(&m.id)) {
            let p = payload(name, m.at, m.height, m.colour)?;
            ops.push(Op::Replace {
                id: m.id,
                payload: p,
            });
        }
        Ok(ops)
    });
    match renamed {
        Ok(ops) if ops.is_empty() => vec![status("choose a marker first", true)],
        Ok(ops) => vec![
            Op::Group {
                label: format!("rename to {name}"),
                ops,
            },
            status(format!("renamed to {name}"), false),
        ],
        Err(why) => vec![status(why, true)],
    }
}

fn tool(id: &str, event: &ToolEvent) -> Vec<Op> {
    if id != "put" {
        return vec![status(format!("no tool {id}"), true)];
    }
    match event {
        ToolEvent::Activate => vec![status("Put: click a face to put a marker there", false)],
        ToolEvent::Click(c) => click(c),
        ToolEvent::Deactivate | ToolEvent::Confirm | ToolEvent::Cancel => Vec::new(),
    }
}

/// The panel section's page: counts, the taste of new markers, a way to take them all away, and
/// the first markers as rows that choose and show them.
fn panel() -> Result<Page, String> {
    let (found, total) = markers()?;
    let (height, colour) = TASTE.with(|t| (t.borrow().height, t.borrow().colour));
    let mut widgets = vec![
        Widget::Fact {
            label: "Markers".into(),
            value: total.to_string(),
        },
        Widget::Number {
            token: T_HEIGHT,
            label: "Height of new markers (m)".into(),
            min: 50,
            max: 2000,
            step: 25,
            value: height,
            decimals: 2,
        },
        Widget::Choice {
            token: T_COLOUR,
            label: String::new(),
            options: COLOURS.iter().map(|(n, _)| (*n).into()).collect(),
            selected: u32::from(colour),
        },
        Widget::Button {
            token: T_CLEAR,
            label: "Take every marker away".into(),
        },
    ];
    if !found.is_empty() {
        widgets.push(Widget::List(
            found
                .iter()
                .take(MOST_LISTED)
                .map(|m| ListItem {
                    label: m.name.clone(),
                    value: COLOURS[m.colour.min(COLOURS.len() - 1)].0.into(),
                    enabled: true,
                    token: T_ROW + m.id,
                })
                .collect(),
        ));
    }
    Ok(Page {
        title: "Markers".into(),
        widgets,
    })
}

fn panel_event(token: u32, value: PageValue) -> Vec<Op> {
    match (token, value) {
        (T_HEIGHT, PageValue::Int(v)) => {
            TASTE.with(|t| t.borrow_mut().height = v);
            vec![status(
                format!("new markers are {:.2} m tall", f64::from(v) / 100.0),
                false,
            )]
        }
        (T_COLOUR, PageValue::Index(n)) => {
            TASTE.with(|t| t.borrow_mut().colour = n as u8);
            vec![status(
                format!("new markers are {}", COLOURS[(n as usize).min(2)].0),
                false,
            )]
        }
        (T_CLEAR, _) => clear(),
        (row, _) if row >= T_ROW => {
            let id = row - T_ROW;
            match markers() {
                Ok((found, _)) => match found.iter().find(|m| m.id == id) {
                    Some(m) => vec![
                        Op::Select(Selection::Entries(vec![id])),
                        Op::FocusCamera(m.at),
                        status(format!("{} chosen", m.name), false),
                    ],
                    None => vec![status("that marker is gone", true)],
                },
                Err(why) => vec![status(why, true)],
            }
        }
        _ => Vec::new(),
    }
}

/// The pole of each marker, its top marked and named.
fn pins() -> Result<Vec<Overlay3Cmd>, String> {
    // The document is the open mode's: with the mode not open the game has none to answer from,
    // and there is nothing to draw.
    let Ok((found, _)) = markers() else {
        return Ok(Vec::new());
    };
    let mut drawing = Vec::new();
    for m in found {
        let at = m.at.map(|c| c as f32 / UNITS);
        let top = [at[0], at[1] + m.height as f32 / 1000.0, at[2]];
        let rgba = COLOURS[m.colour.min(COLOURS.len() - 1)].1;
        drawing.push(Overlay3Cmd::Line {
            a: at,
            b: top,
            width: 3,
            rgba,
        });
        drawing.push(Overlay3Cmd::Marker {
            at: top,
            shape: MarkerShape::Diamond,
            size: 12,
            rgba,
        });
        drawing.push(Overlay3Cmd::Label {
            at: top,
            text: m.name,
            rgba: [255, 255, 255, 255],
        });
    }
    Ok(drawing)
}

fn answer(input: &[u8]) -> Result<Vec<u8>, String> {
    let call = EditorCallIn::parse(input).ok_or("an input that is not an editor event")?;
    let ops = match call {
        EditorCallIn::Open(_) => vec![status(
            "J is the Put tool, P puts one at the picked corner, Ctrl+K renames the chosen one",
            false,
        )],
        EditorCallIn::Tool(t) => tool(&t.tool, &t.event),
        // This mode keeps its document as the game writes it: nothing of its own is read from text.
        EditorCallIn::DocParse(_) => Vec::new(),
        // The markers are not edits of the course's faces: the editor's own edits make no ops here.
        EditorCallIn::Translate(_) => Vec::new(),
        EditorCallIn::Command(c) => match c.command.as_str() {
            "at_corner" => at_corner(),
            "rename" => rename_menu(),
            "clear" => clear(),
            other => vec![status(format!("no command {other}"), true)],
        },
        EditorCallIn::MenuPick(m) => rename_to(m.token, &m.entries),
        EditorCallIn::PanelEvent(e) => panel_event(e.token, e.value),
        EditorCallIn::Panel(_) => {
            let page = panel()?;
            let mut block = rc2k_program::block::BlockWriter::new();
            page.write(&mut block)
                .map_err(|e| format!("the panel does not fit: {e:?}"))?;
            return Ok(block.finish());
        }
        EditorCallIn::Overlay(_) => {
            return overlay_reply(&pins()?).map_err(|e| format!("the drawing does not fit: {e:?}"));
        }
    };
    ops_reply(&ops).map_err(|e| format!("the ops do not fit: {e:?}"))
}

fn call(handler: u32, input: &[u8]) -> Result<Vec<u8>, Failure> {
    match handler {
        EDITOR => answer(input).map_err(Failure),
        ENTRIES => entries(input),
        PICK => pick(input),
        other => Err(Failure(format!("no handler {other}"))),
    }
}

rc2k_program::interface_program!(init, call);
