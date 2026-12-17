//! The test mod's mode: tools and commands that put the document's four kinds of entries on the
//! picked faces and places, one key each. The course builder (`builder.rs`) applies them.

use crate::{
    DOCUMENT, F_AT, F_FACE, F_HEIGHT, F_TEXTURE, KIND_HIDE, KIND_LIFT, KIND_QUAD, KIND_TEXTURE,
    kinds,
};
use rc2k_program::action::Action;
use rc2k_program::editor::calls::{CommandIn, OpenIn};
use rc2k_program::editor::entry::{Value, encode_payload};
use rc2k_program::editor::keys::Key;
use rc2k_program::editor::mode::{CommandSpec, DocumentSpec, ModeSpec, SelectionRule};
use rc2k_program::editor::ops::Op;
use rc2k_program::editor::query::{EditorQuery, EditorTopic, SelectionRecord, read_answer};
use rc2k_program::guest::{Failure, editor_query};
use rc2k_program::handlers::{EditorMode, Handlers};
use rc2k_program::menu::{EntriesIn, EntriesOut, Entry, PickIn, Place};
use rc2k_program::registration::InitIn;

/// The numbers the course builder is told for the mode's two phases: the course, and the edits
/// applied to it after each change.
const COURSE: u32 = 2;
const EDIT: u32 = 3;
/// The mode's id and the target the menu entry opens it on.
const MODE: &str = "rebuild_test:course";
const TARGET: &str = "plain";
const ROOM: usize = 64 << 10;
/// What the texture command puts on a face, and what the lift command lifts it by, in thousandths
/// of a metre.
const TEXTURE: i32 = 7;
const LIFT: i32 = 1500;

fn command(id: &str, label: &str, key: u8, rule: SelectionRule) -> CommandSpec {
    let mut command = CommandSpec::new(id, label);
    command.key = Some(Key::plain(key));
    command.enabled_when = rule;
    command
}

fn mode() -> ModeSpec {
    // The mode's course is built by the course builder: first as COURSE, and as EDIT again after
    // each edit.
    let mut mode = ModeSpec::new(MODE, "Rebuild test");
    mode.course_handler = COURSE;
    mode.help = "6 hides the picked faces, 7 gives them a texture, 8 lifts them, 9 adds a quad at the picked corner."
        .into();
    mode.edit_handler = Some(EDIT);
    mode.documents = vec![DocumentSpec::new(DOCUMENT, "edits/{target}.toml", 64 << 10)];
    mode.kinds = kinds();
    mode.commands = vec![
        command(
            "hide",
            "Hide the picked faces",
            b'6',
            SelectionRule::Faces(1),
        ),
        command(
            "texture",
            "Change their texture",
            b'7',
            SelectionRule::Faces(1),
        ),
        command(
            "lift",
            "Lift the picked faces",
            b'8',
            SelectionRule::Faces(1),
        ),
        command(
            "quad",
            "Add a quad at the corner",
            b'9',
            SelectionRule::Places(1),
        ),
    ];
    mode
}

/// Called once, when the game starts the program.
pub fn init(_game: InitIn) -> Result<Handlers, Failure> {
    let mut handlers = Handlers::new();
    // The mods page asks `mods_page_entries` for this mod's entries, and a pick of one goes to
    // `entry_picked`.
    handlers.menu_entries(Place::ModsPages, mods_page_entries);
    handlers.menu_pick(entry_picked);
    // The mode this mod adds to the stage editor: a hint when it opens, and the four commands.
    let mut mode = EditorMode::new(mode());
    mode.open(mode_opened);
    mode.command(command_run);
    handlers.editor_mode(mode);
    Ok(handlers)
}

/// The mod's page lists one entry: the editor on the test course.
fn mods_page_entries(_menu: EntriesIn) -> Result<EntriesOut, Failure> {
    let mut entries = EntriesOut::new();
    entries.add.push(Entry::new("open", "Edit the test course"));
    Ok(entries)
}

/// The player picked the entry: the editor opens on the test course.
fn entry_picked(picked: PickIn) -> Result<Action, Failure> {
    let action = match picked.pick.key.as_str() {
        "open" => Action::OpenEditor {
            mode: MODE.into(),
            target: TARGET.into(),
        },
        _ => Action::Nothing,
    };
    Ok(action)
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

/// The mode opened: a status line tells the keys.
fn mode_opened(_opened: OpenIn) -> Result<Vec<Op>, Failure> {
    Ok(vec![status(
        "6 hides, 7 textures, 8 lifts, 9 adds a quad",
        false,
    )])
}

/// One of the four commands ran: it puts entries on the picked faces or the picked corner, or says
/// why it cannot.
fn command_run(run: CommandIn) -> Result<Vec<Op>, Failure> {
    match put(&run.command) {
        Ok(ops) => Ok(ops),
        Err(why) => Ok(vec![status(why, true)]),
    }
}
