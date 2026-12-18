//! The interface program of the sample mod `rebuild_test`: an entry on the mods page that opens
//! the stage editor in the mod's own mode, and the mode's four commands. Each command puts
//! entries in the mode's document; the course builder (`../builder`) applies them to the course.
//!
//! How the game and this program work together:
//!
//! 1. The game calls [`init`] once. `init` answers with the program's handlers and its mode.
//! 2. The mods page asks [`mods_page_entries`] for the mod's entry, and the player's pick of it
//!    goes to [`entry_picked`], which opens the editor in the mode, on the course of the mod's
//!    rally (the file mods/rebuild_test/rallies/sample.toml).
//! 3. The editor asks the course builder for the course, shows it, and calls [`mode_opened`].
//! 4. When the player runs one of the mode's commands (its key, or its row in the editor's
//!    menu), the editor calls [`command_run`]. The answer is a list of ops: what the editor is
//!    to do. An op that adds an entry changes the document; the editor then asks the course
//!    builder for its second phase and shows the changed course.
//!
//! The program never holds the document: the game does, with its undo, redo and saving.
//!
//! The words the editor shows (the mode's name, its help, the commands' names, the status lines)
//! are plain words in this file: the mod has no language files.
#![deny(unsafe_code)]

use rc2k_program::action::Action;
use rc2k_program::editor::calls::{CommandIn, OpenIn};
use rc2k_program::editor::entry::{Value, encode_payload};
use rc2k_program::editor::keys::Key;
use rc2k_program::editor::mode::{CommandSpec, DocumentSpec, ModeCourse, ModeSpec, SelectionRule};
use rc2k_program::editor::ops::Op;
use rc2k_program::editor::query::{EditorAnswer, EditorQuery, SelectionRecord};
use rc2k_program::guest::{self, Failure};
use rc2k_program::handlers::{EditorMode, Handlers};
use rc2k_program::menu::{EntriesIn, EntriesOut, Entry, PickIn, Place};
use rc2k_program::registration::InitIn;
use rebuild_kinds::{
    DOCUMENT, F_AT, F_FACE, F_HEIGHT, F_TEXTURE, KIND_HIDE, KIND_LIFT, KIND_QUAD, KIND_TEXTURE,
};

/// The mode's id: the mod's id (`id = "rebuild_test"` of mods/rebuild_test/mod.toml), a colon,
/// a name.
const MODE: &str = "rebuild_test:course";

/// The most bytes of the document's file, and of the answer to the selection query.
const DOCUMENT_BYTES: u32 = 64 << 10;
const SELECTION_BYTES: usize = 64 << 10;

/// What the texture command puts on a face, and how far the lift command lifts one, in
/// thousandths of a metre.
const TEXTURE: i32 = 7;
const LIFT: i32 = 1500;

/// Called once, when the game starts the program. The answer is the list of what the program
/// handles.
fn init(_game: InitIn) -> Result<Handlers, Failure> {
    let mut handlers = Handlers::new();
    // "When the mods page shows this mod, call `mods_page_entries`: I add an entry to it."
    handlers.menu_entries(Place::ModsPages, mods_page_entries);
    // "When the player picks my entry, call `entry_picked`."
    handlers.menu_pick(entry_picked);

    // The mode this mod adds to the stage editor: what the editor shows for it.
    let mut spec = ModeSpec::new(MODE, "Rebuild test");
    spec.help =
        "6 hides the picked faces, 7 gives them a texture, 8 lifts them, 9 adds a quad at the picked corner."
            .into();
    // The mode's course is made by the mod's course builder, in two phases: the whole course
    // when the mode opens, then a quick second phase after each change of an entry it applies.
    spec.course = ModeCourse::BuiltInTwoPhases;
    // One document, kept in the file `edits/<target>.toml` of the mod's store, with the four
    // kinds of entry it may hold. The editor writes the file when the player saves: for a mod
    // installed as a folder, mods/rebuild_test/edits/<target>.toml. The mod ships none.
    spec.documents = vec![DocumentSpec::new(
        DOCUMENT,
        "edits/{target}.toml",
        DOCUMENT_BYTES,
    )];
    spec.kinds = rebuild_kinds::kinds();
    // The four commands: an id (what `command_run` is told), the words in the editor's menu,
    // a key, and what must be picked for the command to be offered.
    let mut hide = CommandSpec::new("hide", "Hide the picked faces");
    hide.key = Some(Key::plain(b'6'));
    hide.enabled_when = SelectionRule::Faces(1);
    let mut texture = CommandSpec::new("texture", "Change their texture");
    texture.key = Some(Key::plain(b'7'));
    texture.enabled_when = SelectionRule::Faces(1);
    let mut lift = CommandSpec::new("lift", "Lift the picked faces");
    lift.key = Some(Key::plain(b'8'));
    lift.enabled_when = SelectionRule::Faces(1);
    let mut quad = CommandSpec::new("quad", "Add a quad at the corner");
    quad.key = Some(Key::plain(b'9'));
    quad.enabled_when = SelectionRule::Places(1);
    spec.commands = vec![hide, texture, lift, quad];

    // The mode's own handlers.
    let mut mode = EditorMode::new(spec);
    // "When the editor opens in this mode, call `mode_opened`."
    mode.open(mode_opened);
    // "When the player runs one of the mode's commands, call `command_run`."
    mode.command(command_run);
    handlers.editor_mode(mode);
    Ok(handlers)
}

/// The handler of `Event::MenuEntries` for the mods page: one entry for each course the mod's
/// course builder makes for a rally. The game lists them in `menu.drive_documents`: a rally whose
/// `[course]` names this mod's builder is one drive, and a drive has one document, the file its
/// edits are kept in. This mod's rally (mods/rebuild_test/rallies/sample.toml, with
/// `name = "Rebuild test"`) gives one: "Rebuild test, forwards".
fn mods_page_entries(menu: EntriesIn) -> Result<EntriesOut, Failure> {
    let mut entries = EntriesOut::new();
    for document in menu.drive_documents {
        // The entry's key is the document's target: `entry_picked` is told it.
        let label = format!("Edit: {}", document.title);
        entries.add.push(Entry::new(document.target, label));
    }
    Ok(entries)
}

/// The handler of `Event::MenuPick`: the player picked the entry of a document. The game builds
/// that drive's course and opens the stage editor on it in the mod's mode. A target is the
/// document's key, and the document's file is named after it (`edits/<target>.toml`); the game
/// opens a mode with a course builder only on a target that is the document of a rally's drive.
fn entry_picked(picked: PickIn) -> Result<Action, Failure> {
    Ok(Action::OpenEditor {
        mode: MODE.into(),
        target: picked.pick.key,
    })
}

/// The mode's `open` handler: the editor has opened. The answer is one op, a line in the
/// editor's status bar that tells the keys.
fn mode_opened(_opened: OpenIn) -> Result<Vec<Op>, Failure> {
    Ok(vec![Op::Status {
        text: "6 hides, 7 textures, 8 lifts, 9 adds a quad".into(),
        refused: false,
    }])
}

/// The mode's `command` handler: the player ran the command `run.command`. The answer adds one
/// entry for each picked face (or one for the picked corner), all as one step of undo, and a
/// line in the status bar.
fn command_run(run: CommandIn) -> Result<Vec<Op>, Failure> {
    // Ask the editor what is picked: the faces, and the places of the picked corners.
    let answer: EditorAnswer<SelectionRecord> =
        guest::editor_query(&EditorQuery::Selection, SELECTION_BYTES)
            .map_err(|e| Failure(format!("the selection: {e}")))?;
    let picked = answer
        .items
        .into_iter()
        .next()
        .ok_or("the editor told no selection")?;

    // One `Op::Add` for each entry: the kind's number and the entry's values, each under the
    // tag of its field (`rebuild_kinds`).
    let mut adds = Vec::new();
    let label = match run.command.as_str() {
        "hide" => {
            for face in picked.faces {
                let values = [(F_FACE, Value::Face(face))];
                adds.push(Op::Add {
                    kind: KIND_HIDE,
                    payload: encode_payload(&values)?,
                });
            }
            "hide faces"
        }
        "texture" => {
            for face in picked.faces {
                let values = [
                    (F_FACE, Value::Face(face)),
                    (F_TEXTURE, Value::Int(TEXTURE)),
                ];
                adds.push(Op::Add {
                    kind: KIND_TEXTURE,
                    payload: encode_payload(&values)?,
                });
            }
            "change textures"
        }
        "lift" => {
            for face in picked.faces {
                let values = [(F_FACE, Value::Face(face)), (F_HEIGHT, Value::Milli(LIFT))];
                adds.push(Op::Add {
                    kind: KIND_LIFT,
                    payload: encode_payload(&values)?,
                });
            }
            "lift faces"
        }
        "quad" => {
            // The place of the first picked corner.
            if let Some(place) = picked.places.first() {
                let values = [(F_AT, Value::Place(*place))];
                adds.push(Op::Add {
                    kind: KIND_QUAD,
                    payload: encode_payload(&values)?,
                });
            }
            "add a quad"
        }
        other => return Err(Failure(format!("the mode has no command {other}"))),
    };

    // Nothing picked: a status line in the colour of a refusal, and no change.
    if adds.is_empty() {
        return Ok(vec![Op::Status {
            text: "nothing is picked".into(),
            refused: true,
        }]);
    }
    let count = adds.len();
    Ok(vec![
        // A group is one step of undo, under this label in the editor's history.
        Op::Group {
            label: label.into(),
            ops: adds,
        },
        Op::Status {
            text: format!("{label}: {count} entry(ies)"),
            refused: false,
        },
    ])
}

// Connects `init` to the game.
rc2k_program::interface_program!(init);
