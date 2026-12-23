//! The join editor's mode as it is registered: its course built in two phases, the document, the
//! kinds, the commands, the panel section and the overlay. The program (`connected_editor`) returns it
//! from its init; the game checks it, and a test of the game checks it too.

use crate::doc_entries::{self, MODE, TEMPLATE};
use rc2k_program::editor::keys::{CTRL, Key, KeyCode};
use rc2k_program::editor::mode::{
    CHANGE_COURSE, CHANGE_DOCUMENT, CommandSpec, DocumentSpec, HostEdits, ModeCourse, ModeSpec,
    OverlaySpec, OverlayValidity, PanelSpec, PanelWhen, SelectionRule,
};
use rc2k_program::editor::places::PlacesSpec;

/// The number of the handler of the mode's editor events.
pub const EDITOR: u32 = 1;

/// The panel section's id.
pub const SECTION: &str = "join";

/// The overlays' ids: the faces the entries name, and the entries the course is built from that
/// wait for its build.
pub const ENTRIES_OVERLAY: &str = "entries";
pub const WAITING_OVERLAY: &str = "waiting";

/// The mode's commands' ids.
pub const FOOT: &str = "foot";
pub const JOIN_ENDS: &str = "join_ends";
pub const RUN_HERE: &str = "run_here";
pub const TREE_WALL_HERE: &str = "tree_wall_here";
pub const GROUND_HERE: &str = "ground_here";
pub const LIGHT_HERE: &str = "light_here";

/// The commands, with their names in the menus and on the panel's buttons and their tooltips (a
/// button's token is its command's place here).
pub const COMMANDS: [(&str, &str, &str); 6] = [
    (
        FOOT,
        "Foot to the ground",
        "Takes the two lowest corners of the picked wall or fence straight down to the ground under them. The faces that meet the wall there follow.",
    ),
    (
        JOIN_ENDS,
        "Join the ends",
        "Joins two picked fences or walls end to end: their nearest tops meet midway, and so do their feet.",
    ),
    (
        RUN_HERE,
        "Barrier run here",
        "Makes a run of barrier, wall or bank along the 20 m of road about the picked face (nothing picked: where the camera is). Set its numbers in the Entries list.",
    ),
    (
        TREE_WALL_HERE,
        "Drop the wall of trees here",
        "Drops the wall of trees beside the 20 m of road about the picked face (nothing picked: where the camera is), so the view past it opens. Choose to move it instead in the Entries list.",
    ),
    (
        GROUND_HERE,
        "Widen the road's land here",
        "Makes the land beside the 20 m of road about the picked face (nothing picked: where the camera is) wider or lower. Set how much in the Entries list.",
    ),
    (
        LIGHT_HERE,
        "Light of the land here",
        "Sets the light of the land beside the 20 m of road about the picked face (nothing picked: where the camera is), from 0 (dark) to 255 (full).",
    ),
];
/// The place in `COMMANDS` of the first that makes an entry the course is built from.
pub const FIRST_HERE: usize = 2;

fn commands() -> Vec<CommandSpec> {
    COMMANDS
        .iter()
        .map(|&(id, label, tip)| {
            let mut command = CommandSpec::new(id, label);
            command.tip = tip.into();
            match id {
                FOOT => {
                    command.key = Some(Key::with(KeyCode::Char(b'G'), CTRL));
                    command.enabled_when = SelectionRule::Faces(1);
                }
                JOIN_ENDS => {
                    command.key = Some(Key::with(KeyCode::Char(b'U'), CTRL));
                    command.enabled_when = SelectionRule::Faces(2);
                }
                _ => {}
            }
            command
        })
        .collect()
}

/// The title of the list of the course's joins in the Item panel.
pub const PLACES_TITLE: &str = "Go to a join";

pub fn mode() -> ModeSpec {
    let mut mode = ModeSpec::new(MODE, "Connected rally joins");
    mode.course = ModeCourse::BuiltInTwoPhases;
    mode.handler = EDITOR;
    mode.help = "Pick faces and corner places (Tab switches), then use the editor's own keys, tools and panels; each edit becomes an entry of the rally's joins:\n\
               Del deletes faces; Ctrl+J merges places; Ctrl+T gives the selected faces the picture of the one clicked last.\n\
               The coordinates, the arrows, G and the handle move places or faces; R turns and scales them; Shift+K cuts, Y splits off.\n\
               Light, lamp light, the texture list, the picture over, switches and Light shaft change their looks.\n\
               The Object, Sculpt, Face and Lines tools' work is kept too.\n\
               Ctrl+G takes a wall's foot down to the ground; Ctrl+U joins two fences or walls end to end.\n\
               The Joins section's buttons make a barrier run, drop the wall of trees, widen the road's land or light it about the picked face: drawn over the view until the course is built again (the banner's or the Entries section's button).\n\
               Go to a join (the list at the top of the Item panel, the marks on the map, PageDown and PageUp) puts the camera at a join.\n\
               Ctrl+S saves the joins of this rally."
            .into();
    mode.documents = vec![DocumentSpec::new(
        doc_entries::DOCUMENT,
        TEMPLATE,
        512 << 10,
    )];
    mode.kinds = doc_entries::kinds();
    // The editor's own tools, keys and buttons (New face, New wall, New object, Del, Ctrl+J, Ctrl+T,
    // the move and light fields) do most of the work, as entries (`host_edits`); the mode's own
    // commands do what is the joins' alone.
    mode.commands = commands();
    let mut panel = PanelSpec::new(SECTION, "Joins", PanelWhen::Always);
    panel.order = 1;
    mode.panels = vec![panel];
    let mut overlay = OverlaySpec::new(
        ENTRIES_OVERLAY,
        "Faces the entries name",
        OverlayValidity::UntilChange(CHANGE_DOCUMENT | CHANGE_COURSE),
    );
    overlay.default_on = true;
    overlay.tip = "Marks, in colour, the faces the rally's entries delete, move, light or give a picture, with a word for what each does.".into();
    let mut waiting = OverlaySpec::new(
        WAITING_OVERLAY,
        "Changes not built yet",
        OverlayValidity::UntilChange(CHANGE_DOCUMENT | CHANGE_COURSE),
    );
    waiting.default_on = true;
    waiting.tip = "Draws the entries you have made that the course does not show yet, where they will be, until you build the course again.".into();
    mode.overlays = vec![overlay, waiting];
    // The course's joins, in the order driven, for the editor to list, mark and go to.
    mode.places = Some(PlacesSpec::new(PLACES_TITLE));
    mode.host_edits = HostEdits(
        HostEdits::TEXTURE
            | HostEdits::SWITCHES
            | HostEdits::LIGHT
            | HostEdits::LAMP
            | HostEdits::LOOKS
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
