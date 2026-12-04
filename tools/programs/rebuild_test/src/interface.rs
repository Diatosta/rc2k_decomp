//! The test mod's mode: tools and commands that put the document's four kinds of entries on the
//! picked faces and places, one key each. The course builder (`builder.rs`) applies them.

use crate::{
    DOCUMENT, F_AT, F_FACE, F_HEIGHT, F_TEXTURE, KIND_HIDE, KIND_LIFT, KIND_QUAD, KIND_TEXTURE,
    kinds,
};
use rc2k_program::editor::calls::EditorCallIn;
use rc2k_program::editor::entry::{Value, encode_payload};
use rc2k_program::editor::keys::Key;
use rc2k_program::editor::mode::{
    CommandSpec, DocumentFormat, DocumentSpec, HostEdits, ModeSpec, SelectionRule,
};
use rc2k_program::editor::ops::{Op, ops_reply};
use rc2k_program::editor::query::{EditorQuery, EditorTopic, SelectionRecord, read_answer};
use rc2k_program::guest::{Failure, editor_query};
use rc2k_program::registration::{InitOut, Param, Registration};
use rc2k_program::action::Action;
use rc2k_program::event::Event;
use rc2k_program::menu::{EntriesIn, EntriesOut, Entry, Order, PickIn, Place, Visibility};

/// The handlers of the mode's editor events and of its course builder's two phases.
const EDITOR: u32 = 1;
const COURSE: u32 = 2;
const EDIT: u32 = 3;
const ENTRIES: u32 = 4;
const PICK: u32 = 5;
/// The mode's id and the target the menu entry opens it on.
const MODE: &str = "rebuild_test:course";
const TARGET: &str = "plain";
const ROOM: usize = 64 << 10;
/// What the texture command puts on a face, and what the lift command lifts it by, in thousandths
/// of a metre.
const TEXTURE: i32 = 7;
const LIFT: i32 = 1500;

fn command(id: &str, label: &str, key: u8, rule: SelectionRule) -> CommandSpec {
    CommandSpec {
        id: id.into(),
        label: label.into(),
        key: Some(Key::plain(key)),
        enabled_when: rule,
    }
}

fn mode() -> ModeSpec {
    ModeSpec {
        id: MODE.into(),
        label: "Rebuild test".into(),
        help: "4 hides the picked faces, 5 gives them a texture, 6 lifts them, 7 adds a quad at the picked corner."
            .into(),
        course_handler: COURSE,
        edit_handler: Some(EDIT),
        handler: EDITOR,
        documents: vec![DocumentSpec {
            name: DOCUMENT.into(),
            template: "edits/{target}.toml".into(),
            format: DocumentFormat::Text,
            max_bytes: 64 << 10,
        }],
        kinds: kinds(),
        tools: Vec::new(),
        commands: vec![
            command("hide", "Hide the picked faces", b'4', SelectionRule::Faces(1)),
            command("texture", "Change their texture", b'5', SelectionRule::Faces(1)),
            command("lift", "Lift the picked faces", b'6', SelectionRule::Faces(1)),
            command("quad", "Add a quad at the corner", b'7', SelectionRule::Places(1)),
        ],
        panels: Vec::new(),
        overlays: Vec::new(),
        host_edits: HostEdits(0),
    }
}

pub fn init() -> Result<InitOut, Failure> {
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
        modes: vec![mode()],
        ..Default::default()
    })
}

fn entries(input: &[u8]) -> Result<Vec<u8>, Failure> {
    EntriesIn::parse(input).ok_or_else(|| Failure("the entries' input does not read".into()))?;
    EntriesOut {
        add: vec![Entry {
            key: "open".into(),
            label: "Edit the test course".into(),
            order: Order::Last,
            enabled: true,
            visibility: Visibility::Shown,
        }],
        ..Default::default()
    }
    .block()
    .map_err(|e| Failure(format!("the entries do not fit a block: {e:?}")))
}

fn pick(input: &[u8]) -> Result<Vec<u8>, Failure> {
    let pick =
        PickIn::parse(input).ok_or_else(|| Failure("the pick's input does not read".into()))?;
    let action = match pick.pick.key.as_str() {
        "open" => Action::OpenEditor {
            mode: MODE.into(),
            target: TARGET.into(),
        },
        _ => Action::Nothing,
    };
    action
        .block()
        .map_err(|e| Failure(format!("the action does not fit a block: {e:?}")))
}

fn selection() -> Result<SelectionRecord, String> {
    let bytes =
        editor_query(&EditorQuery::Selection, ROOM).map_err(|e| format!("the selection: {e}"))?;
    let (_, mut items) = read_answer(&bytes, EditorTopic::Selection, SelectionRecord::read)
        .ok_or("the selection does not read")?;
    items.pop().ok_or_else(|| "no selection".to_owned())
}

fn status(text: impl Into<String>, refused: bool) -> Op {
    Op::Status {
        text: text.into(),
        refused,
    }
}

fn payload(values: &[(u16, Value)]) -> Result<Vec<u8>, String> {
    encode_payload(values).map_err(|e| format!("an entry does not fit its payload: {e:?}"))
}

/// One entry for each picked face (or the picked corner's place), as one step of undo.
fn put(command: &str) -> Result<Vec<Op>, String> {
    let picked = selection()?;
    let mut ops = Vec::new();
    let (label, kind) = match command {
        "hide" => ("hide faces", KIND_HIDE),
        "texture" => ("change textures", KIND_TEXTURE),
        "lift" => ("lift faces", KIND_LIFT),
        _ => ("add a quad", KIND_QUAD),
    };
    if command == "quad" {
        let at = *picked.places.first().ok_or("pick a corner first")?;
        ops.push(Op::Add {
            kind,
            payload: payload(&[(F_AT, Value::Place(at))])?,
        });
    } else {
        for &face in &picked.faces {
            let mut values = vec![(F_FACE, Value::Face(face))];
            match command {
                "texture" => values.push((F_TEXTURE, Value::Int(TEXTURE))),
                "lift" => values.push((F_HEIGHT, Value::Milli(LIFT))),
                _ => {}
            }
            ops.push(Op::Add {
                kind,
                payload: payload(&values)?,
            });
        }
    }
    if ops.is_empty() {
        return Err("nothing is picked".into());
    }
    let n = ops.len();
    Ok(vec![
        Op::Group {
            label: label.into(),
            ops,
        },
        status(format!("{label}: {n} entry(ies)"), false),
    ])
}

fn answer(input: &[u8]) -> Result<Vec<u8>, String> {
    let call = EditorCallIn::parse(input).ok_or("an input that is not an editor event")?;
    let ops = match call {
        EditorCallIn::Open(_) => vec![status("4 hides, 5 textures, 6 lifts, 7 adds a quad", false)],
        EditorCallIn::Command(c) => match put(&c.command) {
            Ok(ops) => ops,
            Err(why) => vec![status(why, true)],
        },
        _ => Vec::new(),
    };
    ops_reply(&ops).map_err(|e| format!("the ops do not fit: {e:?}"))
}

pub fn call(handler: u32, input: &[u8]) -> Result<Vec<u8>, Failure> {
    match handler {
        EDITOR => answer(input).map_err(Failure),
        ENTRIES => entries(input),
        PICK => pick(input),
        other => Err(Failure(format!("no handler {other}"))),
    }
}
