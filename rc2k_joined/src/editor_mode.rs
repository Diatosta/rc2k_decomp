//! The join editor's mode as it is registered: its course built in two phases, the document, the
//! kinds, the commands, the panel section and the overlay. The program (`connected_editor`) returns it
//! from its init; the game checks it, and a test of the game checks it too.

use crate::doc_entries::{self, MODE, TEMPLATE};
use rc2k_program::editor::mode::{
    CHANGE_COURSE, CHANGE_DOCUMENT, DocumentSpec, HostEdits, ModeCourse, ModeSpec, OverlaySpec,
    OverlayValidity, PanelSpec, PanelWhen,
};

/// The number of the handler of the mode's editor events.
pub const EDITOR: u32 = 1;

/// The panel section's id.
pub const SECTION: &str = "join";

pub fn mode() -> ModeSpec {
    let mut mode = ModeSpec::new(MODE, "Connected rally joins");
    mode.course = ModeCourse::BuiltInTwoPhases;
    mode.handler = EDITOR;
    mode.help = "Pick faces and corner places (Tab switches), then use the editor's own keys and panels; each becomes an entry of the rally's joins:\n\
               Del deletes the picked faces from the built course (no drawing, no collision).\n\
               Ctrl+J merges the picked places (at the first, the last or the middle).\n\
               Ctrl+T gives the other selected faces the picture of the one clicked last.\n\
               The coordinates, the arrow keys, G and the handle move the picked places, or the picked faces whole (the faces that meet them at their corners follow); the Light section sets, darkens or lightens their light, and sets or clears their lamp light (the street lamps' light a night stage adds to its lit faces; the builder fades it out along a road from a lamp-lit stage end); the texture list, picture over it (and its opacity at the picked corners) and face switches (solid wall, no driving, wet) act on the picked faces too.\n\
               Ctrl+S saves the joins of this rally."
            .into();
    mode.documents = vec![DocumentSpec::new(
        doc_entries::DOCUMENT,
        TEMPLATE,
        512 << 10,
    )];
    mode.kinds = doc_entries::kinds();
    // The editor's own tools, keys and buttons (New face, New wall, New object, Del, Ctrl+J, Ctrl+T,
    // the move and light fields) do the work, as entries (`host_edits`): the mode has no tools or
    // commands of its own.
    let mut panel = PanelSpec::new(SECTION, "Joins", PanelWhen::Always);
    panel.order = 1;
    mode.panels = vec![panel];
    let mut overlay = OverlaySpec::new(
        "entries",
        "Faces the entries name",
        OverlayValidity::UntilChange(CHANGE_DOCUMENT | CHANGE_COURSE),
    );
    overlay.default_on = true;
    mode.overlays = vec![overlay];
    mode.host_edits = HostEdits(
        HostEdits::TEXTURE
            | HostEdits::SWITCHES
            | HostEdits::LIGHT
            | HostEdits::LAMP
            | HostEdits::OVER
            | HostEdits::HIDE
            | HostEdits::MOVE_CORNERS
            | HostEdits::ADD_FACES
            | HostEdits::OBJECTS
            | HostEdits::CUT
            | HostEdits::SPLIT,
    );
    mode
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
