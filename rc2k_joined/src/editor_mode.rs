//! The join editor's mode as it is registered: the course builder's two phases, the document, the
//! kinds, the commands, the panel section and the overlay. The program (`connected_editor`) returns it
//! from its init; the game checks it, and a test of the game checks it too.

use crate::doc_entries::{self, MODE, TEMPLATE};
use rc2k_program::editor::keys::{CTRL, Key, KeyCode};
use rc2k_program::editor::mode::{
    CHANGE_COURSE, CHANGE_DOCUMENT, CommandSpec, DocumentFormat, DocumentSpec, HostEdits, ModeSpec,
    OverlaySpec, OverlayValidity, PanelSpec, PanelWhen, SelectionRule,
};

/// The handlers: the mode's editor events, and the two phases of the course builder the mod ships.
pub const EDITOR: u32 = 1;
pub const COURSE: u32 = 4;
pub const EDIT: u32 = 5;

/// The commands' ids and the panel section's.
pub const C_MERGE: &str = "merge";
pub const C_HIDE: &str = "hide";
pub const C_PICTURE: &str = "picture";
pub const C_MOVE: &str = "move";
pub const C_LIGHT_SET: &str = "light_set";
pub const C_LIGHT_DARKEN: &str = "light_darken";
pub const C_LIGHT_LIGHTEN: &str = "light_lighten";
pub const SECTION: &str = "join";

fn command(id: &str, label: &str, key: Option<Key>, rule: SelectionRule) -> CommandSpec {
    CommandSpec {
        id: id.into(),
        label: label.into(),
        key,
        enabled_when: rule,
    }
}

pub fn mode() -> ModeSpec {
    ModeSpec {
        id: MODE.into(),
        label: "Connected rally joins".into(),
        help: "Pick faces and corner places (Tab switches), then:\n\
               Ctrl+J merges the picked places (at the first, the last or the middle).\n\
               Ctrl+H hides the picked faces.\n\
               Ctrl+T gives the other picked faces the first one's picture.\n\
               The editor's own texture list, picture over it (and its opacity at the picked corners), light and face switches (solid wall, no driving, wet) act on the picked faces as entries too.\n\
               The panel moves the picked corners by the numbers set there, or sets, darkens or lightens their light (the shade each face's corner is drawn with).\n\
               Ctrl+S saves the joins of this rally."
            .into(),
        course_handler: COURSE,
        edit_handler: Some(EDIT),
        handler: EDITOR,
        documents: vec![DocumentSpec {
            name: doc_entries::DOCUMENT.into(),
            template: TEMPLATE.into(),
            format: DocumentFormat::Text,
            max_bytes: 512 << 10,
        }],
        kinds: doc_entries::kinds(),
        tools: Vec::new(),
        commands: vec![
            command(
                C_MERGE,
                "Merge the picked places",
                Some(Key::with(KeyCode::Char(b'J'), CTRL)),
                SelectionRule::Places(2),
            ),
            command(
                C_HIDE,
                "Hide the picked faces",
                Some(Key::with(KeyCode::Char(b'H'), CTRL)),
                SelectionRule::Faces(1),
            ),
            command(
                C_PICTURE,
                "Give the picked faces the first one's picture",
                Some(Key::with(KeyCode::Char(b'T'), CTRL)),
                SelectionRule::Faces(2),
            ),
            command(C_MOVE, "Move the picked places", None, SelectionRule::Places(1)),
            command(
                C_LIGHT_SET,
                "Set the light of the picked places",
                None,
                SelectionRule::Places(1),
            ),
            command(
                C_LIGHT_DARKEN,
                "Darken the picked places",
                None,
                SelectionRule::Places(1),
            ),
            command(
                C_LIGHT_LIGHTEN,
                "Lighten the picked places",
                None,
                SelectionRule::Places(1),
            ),
        ],
        panels: vec![PanelSpec {
            id: SECTION.into(),
            title: "Joins".into(),
            when: PanelWhen::Always,
            order: 1,
        }],
        overlays: vec![OverlaySpec {
            id: "entries".into(),
            label: "Faces the entries name".into(),
            default_on: true,
            valid_for: OverlayValidity::UntilChange(CHANGE_DOCUMENT | CHANGE_COURSE),
        }],
        host_edits: HostEdits(
            HostEdits::TEXTURE | HostEdits::SWITCHES | HostEdits::LIGHT | HostEdits::OVER,
        ),
    }
}
