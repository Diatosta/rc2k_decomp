//! The join editor's mode as it is registered: the course builder's two phases, the document, the
//! kinds, the commands, the panel section and the overlay. The program (`connected_editor`) returns it
//! from its init; the game checks it, and a test of the game checks it too.

use crate::doc_entries::{self, MODE, TEMPLATE};
use rc2k_program::editor::mode::{
    CHANGE_COURSE, CHANGE_DOCUMENT, DocumentFormat, DocumentSpec, HostEdits, ModeSpec, OverlaySpec,
    OverlayValidity, PanelSpec, PanelWhen,
};

/// The handlers: the mode's editor events, and the two phases of the course builder the mod ships.
pub const EDITOR: u32 = 1;
pub const COURSE: u32 = 4;
pub const EDIT: u32 = 5;

/// The panel section's id.
pub const SECTION: &str = "join";

pub fn mode() -> ModeSpec {
    ModeSpec {
        id: MODE.into(),
        label: "Connected rally joins".into(),
        help: "Pick faces and corner places (Tab switches), then use the editor's own keys and panels; each becomes an entry of the rally's joins:\n\
               Del deletes the picked faces from the built course (no drawing, no collision).\n\
               Ctrl+J merges the picked places (at the first, the last or the middle).\n\
               Ctrl+T gives the other selected faces the picture of the one clicked last.\n\
               The coordinates, the arrow keys, G and the handle move the picked places, or the picked faces whole (the faces that meet them at their corners follow); the Light section sets, darkens or lightens their light; the texture list, picture over it (and its opacity at the picked corners) and face switches (solid wall, no driving, wet) act on the picked faces too.\n\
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
        // The editor's own tools, keys and buttons (New face, New wall, New object, Del, Ctrl+J, Ctrl+T,
        // the move and light fields) do the work, as entries (`host_edits`): the mode has no commands
        // of its own.
        commands: Vec::new(),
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
            HostEdits::TEXTURE
                | HostEdits::SWITCHES
                | HostEdits::LIGHT
                | HostEdits::OVER
                | HostEdits::HIDE
                | HostEdits::MOVE_CORNERS
                | HostEdits::ADD_FACES
                | HostEdits::OBJECTS
                | HostEdits::SCULPT,
        ),
    }
}

/// What the overlay says of the entries it did not mark: a label, which may have
/// `MAX_OVERLAY_LABEL_CHARS` characters at most (a longer one fails the whole drawing).
pub fn unmarked_note(count: u32) -> String {
    format!("{count} older entries not marked (edit the document to mark)")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_note_of_the_entries_not_marked_fits_a_label_whatever_their_number() {
        for count in [1, 99, 100, 2048, 1_000_000, u32::MAX] {
            let note = unmarked_note(count);
            assert!(
                note.chars().count() <= rc2k_program::limits::MAX_OVERLAY_LABEL_CHARS,
                "{note}"
            );
        }
    }
}
