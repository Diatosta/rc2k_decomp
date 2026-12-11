//! The "next step" strip of a stage of a mod: making a stage that can be raced takes six jobs in
//! six places (the road, the stage's details, its map, a rally that names it, the mod switched on,
//! a try on the road), and the strip says which are done and which comes next.

use crate::mods::id::ContentId;
use crate::mods::rally::{Place, Rally};
use crate::mods::stage::StageDetails;

/// A step of the strip, in the order they are usually taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// A main road is applied.
    Road,
    /// The stage's details are saved.
    Details,
    /// The stage has a route map of its own.
    Map,
    /// A rally of the mod names the stage.
    Rally,
    /// The mod is on (or is switched on when the editor is closed).
    ModOn,
    /// A try on the road: an action, never done for good.
    TestDrive,
}

/// The steps in order.
pub const STEPS: [Step; 6] = [
    Step::Road,
    Step::Details,
    Step::Map,
    Step::Rally,
    Step::ModOn,
    Step::TestDrive,
];

impl Step {
    /// The button's number and name.
    pub fn label(self) -> &'static str {
        match self {
            Step::Road => "1 Road",
            Step::Details => "2 Details",
            Step::Map => "3 Map",
            Step::Rally => "4 Rally",
            Step::ModOn => "5 Mod on",
            Step::TestDrive => "6 Test drive",
        }
    }

    /// What the step is, for the button's tooltip.
    pub fn about(self) -> &'static str {
        match self {
            Step::Road => {
                "Draw the stage's main road with the Lines tool and apply it. Done when a main road is built."
            }
            Step::Details => {
                "The stage page's description, length, surfaces and times (Stage details). Done when the stage's file sets any."
            }
            Step::Map => {
                "Make the stage's route map (Stage details, Make the map). Done when the stage has its own map."
            }
            Step::Rally => "A rally of the mod that names the stage (Rallies). Done when one does.",
            Step::ModOn => {
                "The mod switched on, so the game finds the stage. Done when it is on (a mod the editor made is switched on when the editor is closed)."
            }
            Step::TestDrive => {
                "Save, then race the stage as a time trial from the checkpoint nearest the camera (F9). Escape comes back here."
            }
        }
    }
}

/// What of the five jobs is done.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Progress {
    pub road: bool,
    pub details: bool,
    pub map: bool,
    pub rally: bool,
    pub mod_on: bool,
}

impl Progress {
    /// Whether `step` is done: the test drive never is, it is done each time it is asked.
    pub fn done(&self, step: Step) -> bool {
        match step {
            Step::Road => self.road,
            Step::Details => self.details,
            Step::Map => self.map,
            Step::Rally => self.rally,
            Step::ModOn => self.mod_on,
            Step::TestDrive => false,
        }
    }

    /// The step to take next: the first one not done, the test drive when all are.
    pub fn next(&self) -> Step {
        STEPS
            .into_iter()
            .find(|&step| step != Step::TestDrive && !self.done(step))
            .unwrap_or(Step::TestDrive)
    }
}

/// Whether the stage's file sets any detail of its page: a description with text, or any other
/// setting. An empty description (a new stage's) is not one.
pub fn details_are_set(details: &StageDetails) -> bool {
    let own = StageDetails {
        description: details.description.clone().filter(|text| !text.is_empty()),
        ..details.clone()
    };
    own != StageDetails::default()
}

/// Whether one of the `rallies` names the stage `id`.
pub fn rally_names_stage(rallies: &[Rally], id: &ContentId) -> bool {
    rallies.iter().any(|rally| {
        rally
            .stages
            .iter()
            .any(|stage| matches!(&stage.place, Place::Mod(named) if named == id))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mods::id::ModId;

    #[test]
    fn the_next_step_is_the_first_not_done_and_the_test_drive_after_all() {
        let mut progress = Progress::default();
        assert_eq!(progress.next(), Step::Road);
        progress.road = true;
        assert_eq!(progress.next(), Step::Details);
        progress.map = true;
        assert_eq!(progress.next(), Step::Details);
        progress.details = true;
        assert_eq!(progress.next(), Step::Rally);
        progress.rally = true;
        assert_eq!(progress.next(), Step::ModOn);
        progress.mod_on = true;
        assert_eq!(progress.next(), Step::TestDrive);
        assert!(!progress.done(Step::TestDrive));
    }

    #[test]
    fn an_empty_description_is_no_detail_but_any_other_setting_is() {
        let none = StageDetails::default();
        assert!(!details_are_set(&none));
        let empty = StageDetails {
            description: Some(String::new()),
            ..StageDetails::default()
        };
        assert!(!details_are_set(&empty));
        let text = StageDetails {
            description: Some("Mud.".to_owned()),
            ..StageDetails::default()
        };
        assert!(details_are_set(&text));
        let length = StageDetails {
            length_m: Some(2000),
            ..StageDetails::default()
        };
        assert!(details_are_set(&length));
    }

    #[test]
    fn a_rally_names_the_stage_of_its_own_mod_by_id() {
        let mod_id = ModId::new("mine").unwrap();
        let rally = |stage: &str| {
            let text = format!("name = \"R\"\n[[stage]]\nstage = \"{stage}\"\n");
            Rally::parse(&mod_id, "r", &text).unwrap()
        };
        let id = ContentId::new(mod_id.clone(), "glen-ford").unwrap();
        assert!(!rally_names_stage(&[], &id));
        assert!(rally_names_stage(&[rally("glen-ford")], &id));
        assert!(!rally_names_stage(&[rally("other")], &id));
    }
}
