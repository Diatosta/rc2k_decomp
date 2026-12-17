//! Rules of how a mode's tools, commands and panel sections show in the editor, from what is
//! selected: pure, so they are tested without a window.

use rc2k_program::editor::mode::{ModeSpec, PanelWhen, SelectionRule};

/// The course the editor has open, as a mod's modes see it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpenCourse<'a> {
    /// A stage of the mod `mod_id`.
    ModStage { mod_id: &'a str },
    /// The course the builder of the mod `mod_id` made for its mode `mode`.
    Built { mod_id: &'a str, mode: &'a str },
    /// The edits of the game's own stages.
    GameEdits,
}

/// Why the mode `mode` of the mod `mod_id` cannot be opened on `open`, or `None` when it can: a
/// mode on a stage of its own opens on a stage of its mod, a mode on a built course only on the
/// course built for it.
pub fn mode_blocked(mod_id: &str, mode: &ModeSpec, open: OpenCourse<'_>) -> Option<&'static str> {
    const OTHER_MOD: &str = "works on courses of its mod only";
    match open {
        OpenCourse::GameEdits => Some(OTHER_MOD),
        OpenCourse::ModStage { mod_id: owner } if owner != mod_id => Some(OTHER_MOD),
        OpenCourse::ModStage { .. } => mode
            .course
            .is_built()
            .then_some("works on the course its mod's builder makes: open it from the mod's entry"),
        OpenCourse::Built { mod_id: owner, .. } if owner != mod_id => Some(OTHER_MOD),
        OpenCourse::Built {
            mode: built_for, ..
        } => (built_for != mode.id)
            .then_some("works on another course of its mod: close the editor to leave this one"),
    }
}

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
    fn a_mode_opens_only_on_the_course_it_works_on() {
        use rc2k_program::editor::mode::ModeCourse;
        let mut own = ModeSpec::new("m:own", "Own");
        own.course = ModeCourse::OwnStage;
        let mut built = ModeSpec::new("m:built", "Built");
        built.course = ModeCourse::BuiltInTwoPhases;
        let stage = OpenCourse::ModStage { mod_id: "m" };
        let course = OpenCourse::Built {
            mod_id: "m",
            mode: "m:built",
        };
        assert_eq!(mode_blocked("m", &own, stage), None);
        assert_eq!(mode_blocked("m", &built, course), None);
        // A built mode is not opened on a stage, nor a stage's mode on a built course.
        assert!(mode_blocked("m", &built, stage).is_some());
        assert!(mode_blocked("m", &own, course).is_some());
        // Another mod's courses, and the game's own stages, take no mod's mode.
        assert!(mode_blocked("other", &own, OpenCourse::ModStage { mod_id: "m" }).is_some());
        assert!(mode_blocked("m", &own, OpenCourse::GameEdits).is_some());
    }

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
