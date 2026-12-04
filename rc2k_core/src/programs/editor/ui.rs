//! Rules of how a mode's tools, commands and panel sections show in the editor, from what is
//! selected: pure, so they are tested without a window.

use rc2k_program::editor::mode::{PanelWhen, SelectionRule};

/// What the editor has selected.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub faces: usize,
    pub places: usize,
    pub entries: usize,
}

/// Whether a command whose rule is `rule` may run with this selection.
pub fn command_enabled(rule: SelectionRule, have: Counts) -> bool {
    match rule {
        SelectionRule::Anything => true,
        SelectionRule::Faces(n) => have.faces >= usize::from(n),
        SelectionRule::Places(n) => have.places >= usize::from(n),
        SelectionRule::Entry => have.entries >= 1,
    }
}

/// Why a command is off, for its tooltip.
pub fn disabled_reason(rule: SelectionRule) -> String {
    match rule {
        SelectionRule::Anything => String::new(),
        SelectionRule::Faces(1) => "pick a face first".to_owned(),
        SelectionRule::Faces(n) => format!("pick {n} faces first"),
        SelectionRule::Places(1) => "pick a corner first".to_owned(),
        SelectionRule::Places(n) => format!("pick {n} corners first"),
        SelectionRule::Entry => "choose an entry of the document first".to_owned(),
    }
}

/// Whether a panel section shows with this selection.
pub fn section_shown(when: PanelWhen, have: Counts) -> bool {
    match when {
        PanelWhen::Always => true,
        PanelWhen::Faces => have.faces > 0,
        PanelWhen::Places => have.places > 0,
        PanelWhen::Entry => have.entries > 0,
    }
}

/// The name a section's header has: the mod's name first, so a mod's section cannot pass for the
/// editor's own.
pub fn section_header(mod_name: &str, title: &str) -> String {
    format!("Mod {mod_name} - {title}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_need_what_their_rule_says() {
        let none = Counts::default();
        let some = Counts {
            faces: 2,
            places: 1,
            entries: 0,
        };
        assert!(command_enabled(SelectionRule::Anything, none));
        assert!(!command_enabled(SelectionRule::Faces(1), none));
        assert!(command_enabled(SelectionRule::Faces(2), some));
        assert!(!command_enabled(SelectionRule::Faces(3), some));
        assert!(command_enabled(SelectionRule::Places(1), some));
        assert!(!command_enabled(SelectionRule::Places(2), some));
        assert!(!command_enabled(SelectionRule::Entry, some));
        assert!(command_enabled(
            SelectionRule::Entry,
            Counts { entries: 1, ..some }
        ));
        assert_eq!(
            disabled_reason(SelectionRule::Places(2)),
            "pick 2 corners first"
        );
        assert_eq!(
            disabled_reason(SelectionRule::Faces(1)),
            "pick a face first"
        );
    }

    #[test]
    fn sections_show_with_their_selection_and_carry_the_mods_name() {
        let none = Counts::default();
        assert!(section_shown(PanelWhen::Always, none));
        assert!(!section_shown(PanelWhen::Faces, none));
        assert!(section_shown(PanelWhen::Faces, Counts { faces: 1, ..none }));
        assert!(!section_shown(PanelWhen::Entry, none));
        assert_eq!(section_header("Markers", "List"), "Mod Markers - List");
    }
}
