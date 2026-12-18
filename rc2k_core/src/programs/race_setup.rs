//! What a program-started race (`Action::StartRace`) asks of its cars beyond a rally and a car:
//! a set-up (the service area's six values, set after the event's own), a start state (damage
//! gauges and tyre wear the car begins with), upgrade modifiers (bounded multipliers on a closed
//! list of the car's figures) and the field of rivals the race ranks the player against. Pure rules: the limits, the validation with its reasons, the figures the game
//! applies, and the record a replay keeps of what changes the play.
//!
//! The limits are what keeps the game sound, not what keeps a race like the game's: a gauge runs 0
//! to 100 as the damage model holds it, a modifier is any figure the physics was measured to
//! stay finite and replay identically with (`MODIFIER_RANGE`, wild as a race may be), the field
//! is up to `MAX_OPPONENTS` of the game's own cars. What cannot be applied is refused with the
//! reason.

use crate::menu::player::{Player, SetupField};
use crate::mods::id::ContentId;
use crate::mods::rally::Rally;
use crate::race::snapshot::{GAUGES, TYRE_GAUGES};
use rc2k_program::action::{Modifiers, Opponents, StageRef, StartState};
use rc2k_program::limits::{
    DAMAGE_GAUGES, FIRST_MOD_STAGE_PLACE, MAX_OPPONENTS, MAX_SKILL, MODIFIER_MAX, MODIFIER_MIN,
    MODIFIER_NEUTRAL, WHEELS,
};
use rc2k_program::service::{SETUP_MOST, SETUPS};
use std::ops::RangeInclusive;

/// The highest a damage gauge or a tyre's wear runs (the damage model's `gauge_top`).
pub const GAUGE_TOP: u32 = 100;

/// What a modifier may be, in thousandths of the car's own figure: from nothing (0) up to the
/// most the program interface carries (65535, about 65 times the car's figure). Measured on
/// tarmac, gravel and snow with a slow and a fast car, each modifier alone and together at both
/// ends and between: the car's figures, the wheel and engine speeds and the forces stayed finite
/// with no overflow or panic, the race could be finished (or, with next to no power, was left
/// unfinished by a car that cannot start), and a replay plays back as it was driven. The cars
/// themselves may come out wild: no power starts no car, a hundred times the grip spins the
/// wheels where a tenth of it slides, and the like; the wiki's modifier table says where.
pub const MODIFIER_RANGE: RangeInclusive<u16> = MODIFIER_MIN..=MODIFIER_MAX;

/// The cars a rival may drive: the game's own 34 (a mod's car has no place in a rival's row).
pub const RIVAL_CARS: usize = 34;

/// The longest a rival's time is (a day, in hundredths of a second): the rows past the field's
/// size are given it, so that no player's time ranks behind them.
pub const ABSENT_RIVAL_TIME: u32 = 8_640_000;

/// The rows of the table of rivals (`physics::splits::RIVALS`).
pub const RIVAL_ROWS: usize = 90;

/// The multipliers of one car, in thousandths, by the figure they change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Boosts {
    /// The engine's torque.
    pub power: u16,
    /// Both grips (driving and sideways).
    pub grip: u16,
    /// The brakes' force and the handbrake's.
    pub brakes: u16,
}

impl Boosts {
    pub const NEUTRAL: Boosts = Boosts {
        power: MODIFIER_NEUTRAL,
        grip: MODIFIER_NEUTRAL,
        brakes: MODIFIER_NEUTRAL,
    };

    pub fn is_neutral(&self) -> bool {
        *self == Self::NEUTRAL
    }

    /// `figure` times `thousandths` over a thousand, in double precision and rounded once to a
    /// float: the same on every machine.
    pub fn scale(figure: f32, thousandths: u16) -> f32 {
        (f64::from(figure) * f64::from(thousandths) / 1000.0) as f32
    }
}

/// The boosts the modifiers ask for. Refused: a figure outside `MODIFIER_RANGE` (none today: the
/// range is every figure a modifier can hold, so the check is the place a future bound goes), and
/// a durability other than the car's own (a car's damage is not scaled yet).
pub fn boosts_of(m: &Modifiers) -> Result<Boosts, String> {
    for (name, value) in [("power", m.power), ("grip", m.grip), ("brakes", m.brakes)] {
        if !MODIFIER_RANGE.contains(&value) {
            return Err(format!(
                "a {name} modifier of {value}: it may be {} to {} thousandths of the car's own figure (a thousand is the car as it is)",
                MODIFIER_RANGE.start(),
                MODIFIER_RANGE.end()
            ));
        }
    }
    if m.durability != MODIFIER_NEUTRAL {
        return Err(format!(
            "a durability modifier of {}: the game does not scale a car's damage yet, leave it at {MODIFIER_NEUTRAL}",
            m.durability
        ));
    }
    Ok(Boosts {
        power: m.power,
        grip: m.grip,
        brakes: m.brakes,
    })
}

/// The record's field of each set-up value, in the order of `rc2k_program::service::SETUPS`.
pub const SETUP_FIELDS: [SetupField; SETUPS] = [
    SetupField::GearRatio,
    SetupField::Tyre,
    SetupField::RideHeight,
    SetupField::Stiffness,
    SetupField::BrakeBalance,
    SetupField::SteeringSensitivity,
];

/// What each set-up value is called where one is refused, in the order of `SETUPS`.
const SETUP_NAMES: [&str; SETUPS] = [
    "gear ratio",
    "tyre",
    "ride height",
    "suspension stiffness",
    "brake balance",
    "steering sensitivity",
];

/// The set-up values a race gives one car, by their place among `SETUPS`; none: the value stays
/// as the event set it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SetupValues(pub [Option<u32>; SETUPS]);

impl SetupValues {
    /// Whether any value is given.
    pub fn is_given(&self) -> bool {
        self.0.iter().any(Option::is_some)
    }

    /// The values given written on a player's record, the others left as they are.
    pub fn install(&self, player: &mut Player) {
        for (field, value) in SETUP_FIELDS.into_iter().zip(self.0) {
            if let Some(value) = value {
                *field.of(player) = value;
            }
        }
    }
}

/// The set-up values a description lists, each as (its place among `SETUPS`, the value). Refused:
/// a place past the last, a place given twice, a value past its most (`SETUP_MOST`).
pub fn setup_values(items: &[(u8, u32)]) -> Result<SetupValues, String> {
    let mut values = SetupValues::default();
    for &(place, value) in items {
        let at = usize::from(place);
        let Some(most) = SETUP_MOST.get(at) else {
            return Err(format!(
                "the set-up value {place}: a car has {SETUPS}, counted from 0"
            ));
        };
        if value > *most {
            return Err(format!(
                "a {} of {value}: it runs 0 to {most}",
                SETUP_NAMES[at]
            ));
        }
        if values.0[at].replace(value).is_some() {
            return Err(format!("the {} given twice: say it once", SETUP_NAMES[at]));
        }
    }
    Ok(values)
}

/// The gauges a start state sets, as (the gauge's place among the 51, its value). Refused: a
/// gauge above `GAUGE_TOP`, a tyre's wear above it, tyre wear that disagrees with the tyre gauges
/// of the damage list.
pub fn start_gauges(state: &StartState) -> Result<Vec<(usize, u32)>, String> {
    let mut set: Vec<(usize, u32)> = Vec::new();
    if !state.damage.is_empty() {
        if state.damage.len() != DAMAGE_GAUGES {
            return Err(format!(
                "{} damage gauges, not {DAMAGE_GAUGES}",
                state.damage.len()
            ));
        }
        for (k, &value) in state.damage.iter().enumerate() {
            if value > GAUGE_TOP {
                return Err(format!(
                    "the gauge {} at {value}: a gauge runs 0 to {GAUGE_TOP}",
                    GAUGES[k].name
                ));
            }
            set.push((k, value));
        }
    }
    if let Some(wear) = state.tyre_wear {
        for (n, &w) in wear.iter().enumerate() {
            if u32::from(w) > GAUGE_TOP {
                return Err(format!("a tyre's wear of {w}: it runs 0 to {GAUGE_TOP}"));
            }
            let place = TYRE_GAUGES.start + n;
            match set.iter_mut().find(|(k, _)| *k == place) {
                Some((_, value)) if *value != u32::from(w) => {
                    return Err(format!(
                        "tyre {} is {} in the damage list and {w} in the tyre wear: say it once",
                        n + 1,
                        value
                    ));
                }
                Some(_) => {}
                None => set.push((place, u32::from(w))),
            }
        }
        // The overall tyre gauge is the mean of the four unless the damage list gave it.
        let overall = TYRE_GAUGES.end;
        if !set.iter().any(|(k, _)| *k == overall) {
            let mean = wear.iter().map(|&w| u32::from(w)).sum::<u32>() / WHEELS as u32;
            set.push((overall, mean));
        }
    }
    set.sort_unstable();
    Ok(set)
}

/// The field a race ranks the player against: the cars (by their number) and the skill.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field {
    pub cars: Vec<u32>,
    pub skill: u8,
}

/// The field `opponents` ask for, their cars given as numbers by `number_of` (None: the car is
/// not there). Refused: no rival or too many, a skill past `MAX_SKILL`, a car that is not one of
/// the game's own.
pub fn field_of(
    opponents: &Opponents,
    number_of: impl Fn(&str) -> Option<usize>,
) -> Result<Field, String> {
    if opponents.cars.is_empty() || opponents.cars.len() > MAX_OPPONENTS {
        return Err(format!(
            "{} opponents, not 1 to {MAX_OPPONENTS}",
            opponents.cars.len()
        ));
    }
    if opponents.skill > MAX_SKILL {
        return Err(format!(
            "an opponents' skill of {}, not 0 to {MAX_SKILL}",
            opponents.skill
        ));
    }
    let mut cars = Vec::new();
    for id in &opponents.cars {
        let number =
            number_of(id).ok_or_else(|| format!("the opponent's car {id:?} is not there"))?;
        if number >= RIVAL_CARS {
            return Err(format!(
                "the opponent's car {id:?} is a mod's: a rival drives one of the game's {RIVAL_CARS} cars"
            ));
        }
        cars.push(number as u32);
    }
    Ok(Field {
        cars,
        skill: opponents.skill,
    })
}

/// The finish times, in hundredths of a second, of the field's rivals on a stage whose four
/// classes' times are `classes` (the fastest first): the first rival's time lies from the
/// slowest class's (skill 0) to the fastest class's (`MAX_SKILL`), the next ones a twelfth of it
/// further each, as the game spaces its own computer drivers.
pub fn rival_times(field: &Field, classes: [u32; 4]) -> Vec<u32> {
    let (fastest, slowest) = (
        u64::from(classes.iter().copied().min().unwrap_or(0)),
        u64::from(classes.iter().copied().max().unwrap_or(0)),
    );
    let skill = u64::from(field.skill.min(MAX_SKILL));
    let first = slowest - (slowest - fastest) * skill / u64::from(MAX_SKILL);
    let gap = (first / 12).max(1);
    (0..field.cars.len() as u64)
        .map(|n| (first + n * gap).min(u64::from(ABSENT_RIVAL_TIME - 1)) as u32)
        .collect()
}

/// What one player's car is given.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CarSetup {
    /// The set-up values the car is given once the event has set its own.
    pub setup: SetupValues,
    pub boosts: Boosts,
    /// The gauges the car starts with, by their place among the 51 (none: as the game has them).
    pub start: Vec<(usize, u32)>,
}

/// Everything a program-started race asks of its cars and its field, checked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RaceSetup {
    /// What the program called the race, told back in its events.
    pub token: u64,
    /// One per player.
    pub cars: Vec<CarSetup>,
    pub field: Option<Field>,
    /// Set for a whole rally: the championship's flow runs it, the field being its drivers.
    pub rally: Option<RallyPlan>,
    /// Whether the race is a time trial, whose cars' set-up is the player's to choose in its
    /// service area (every other event's menus give each car the standard set-up).
    pub time_trial: bool,
    /// Set for a race on a rally made for it from the program's own list of stages.
    pub made: Option<MadeRally>,
}

/// A rally made in memory for one run from a program's list of stages: a table of the mods'
/// rallies' kind, after theirs, that no menu lists and whose times enter no records. It is there
/// from the pick to the end of the run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MadeRally {
    /// The stages in the order they are driven, each with its way: one to `MOST_MOD_STAGES`.
    pub stages: Vec<StageRef>,
    /// The table's place among the mods' rallies' tables, from 0: the one after the rallies of
    /// the mods in force.
    pub table: u32,
}

/// A whole rally a program asked for: which of the championship's sections is its rally.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RallyPlan {
    /// The section of the championship's record table the rally's stages and services are in.
    pub section: u32,
    /// How many stages the rally has.
    pub stages: u32,
    /// The rally of the mods in force (counted from 0 among them) whose stages the section is made
    /// of for the run: the first section's records are put aside and a section of that rally's
    /// stages stands in their place until the rally is over. A rally made of a program's list
    /// (`RaceSetup::made`) is the one after the mods' own. None for the game's own rallies.
    pub mod_rally: Option<u32>,
}

/// The plan for the rally at place `place` of the game's rally list (counted from 0) with
/// `stages` stages: the championship's own section for one of the game's six rallies, a section
/// made of its stages for a rally of a mod (which has one to six). None for a rally with no stage
/// or more than a section holds.
pub fn rally_plan(place: usize, stages: usize) -> Option<RallyPlan> {
    if place < CHAMPIONSHIP_RALLIES {
        return Some(RallyPlan {
            section: championship_section(place)?,
            stages: stages as u32,
            mod_rally: None,
        });
    }
    (1..=MOD_RALLY_STAGES).contains(&stages).then(|| RallyPlan {
        section: MOD_SECTION,
        stages: stages as u32,
        mod_rally: Some((place - CHAMPIONSHIP_RALLIES) as u32),
    })
}

/// The name, inside the mod of the program that asked for it, of the rally made of a program's
/// list of stages (no file has it: the rally is in memory alone).
pub const MADE_RALLY_ID: &str = "made_rally";

/// The rally that `made` describes, named `name`: its stages in the list's order, each one of
/// the game's (by its course number) or the stage of a mod at that place past
/// `FIRST_MOD_STAGE_PLACE` in `mod_stages` (the stages of the mods in force, in the registry's
/// order), each driven the way the list says. It has no course program, no drives and the
/// standard arcade rivals. Refused, in words: a list of no stage or of more than a rally holds,
/// and a number no stage has.
pub fn made_rally(name: &str, made: &MadeRally, mod_stages: &[ContentId]) -> Result<Rally, String> {
    use crate::mods::rally::{Direction, Place, Stage, track_of_course};
    if !(1..=MOD_RALLY_STAGES).contains(&made.stages.len()) {
        return Err(format!(
            "a list of {} stages: a rally made of a list has one to {MOD_RALLY_STAGES}",
            made.stages.len()
        ));
    }
    let stage = |listed: &StageRef| {
        let place = match listed.place.checked_sub(FIRST_MOD_STAGE_PLACE) {
            Some(n) => mod_stages.get(n as usize).cloned().map(Place::Mod),
            None => track_of_course(listed.place).map(|track| Place::Game {
                course: listed.place,
                track,
            }),
        };
        Ok(Stage {
            place: place.ok_or_else(|| format!("the stage {} is not there", listed.place))?,
            direction: if listed.backwards {
                Direction::Reverse
            } else {
                Direction::Forward
            },
        })
    };
    Ok(Rally {
        id: MADE_RALLY_ID.to_owned(),
        name: name.to_owned(),
        stages: made
            .stages
            .iter()
            .map(stage)
            .collect::<Result<_, String>>()?,
        course: None,
        description: None,
        drives: Vec::new(),
        arcade: Default::default(),
    })
}

/// The plan for a rally made of a program's list of `stages` stages, whose table is at `table`
/// among the mods' rallies' tables: a section made of its stages, as a mod's rally has. None for
/// a list of no stage or of more than a section holds.
pub fn made_rally_plan(table: u32, stages: usize) -> Option<RallyPlan> {
    (1..=MOD_RALLY_STAGES)
        .contains(&stages)
        .then_some(RallyPlan {
            section: MOD_SECTION,
            stages: stages as u32,
            mod_rally: Some(table),
        })
}

/// The rally the championship's table has for the game's rally number `place` (counted from 0),
/// if it has one: the first championship runs the game's six rallies, one section each.
pub fn championship_section(place: usize) -> Option<u32> {
    (place < CHAMPIONSHIP_RALLIES).then_some(place as u32)
}

/// The section of the championship's records a mod's rally takes the place of for its run.
pub const MOD_SECTION: u32 = 0;

/// The most stages a mod's rally has (a section holds six).
pub const MOST_MOD_STAGES: usize = 6;
const MOD_RALLY_STAGES: usize = MOST_MOD_STAGES;

/// One record of a section made for a mod's rally.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SectionSlot {
    /// The welcome's record.
    Welcome,
    /// A service area's record.
    Service,
    /// The stage `n` of the rally (from 0).
    Stage(usize),
    /// The section's end, which ends the rally's walk.
    End,
}

/// How many records of the championship's table the first section has, which a mod's rally takes
/// the place of.
pub const MOD_SECTION_SLOTS: usize = 10;

/// The records of a section for a mod's rally of `stages` stages: the welcome, a service area,
/// and the stages in the first section's order with a service area after each pair of stages, then
/// the section's end in the slots the rally does not need.
pub fn mod_section(stages: usize) -> [SectionSlot; MOD_SECTION_SLOTS] {
    use SectionSlot::{End, Service, Stage, Welcome};
    let full = [
        Welcome,
        Service,
        Stage(0),
        Stage(1),
        Service,
        Stage(2),
        Stage(3),
        Service,
        Stage(4),
        Stage(5),
    ];
    // Whatever follows the last stage, a service area included, is the section's end.
    let last = full
        .iter()
        .rposition(|slot| matches!(slot, Stage(n) if *n < stages));
    std::array::from_fn(|at| match (full[at], last) {
        (slot, Some(last)) if at <= last => slot,
        _ => End,
    })
}

/// Which stage (from 0) of a rally of `stages` stages the record `index` of its section is, if it
/// is a stage's.
pub fn mod_stage_at(stages: usize, index: usize) -> Option<usize> {
    match mod_section(stages).get(index)? {
        SectionSlot::Stage(n) => Some(*n),
        _ => None,
    }
}

/// The rallies the first championship is made of.
pub const CHAMPIONSHIP_RALLIES: usize = 6;

/// The place of a time among a field's: one more than the rivals strictly faster (a level time
/// is not behind), 1 for the fastest.
pub fn place_in_field(time: u32, rivals: &[u32]) -> u32 {
    1 + rivals.iter().filter(|&&rival| rival < time).count() as u32
}

impl RaceSetup {
    /// Whether the race is one the game's own menus could have started: nothing about the cars
    /// or the field is changed that the menus do not let the player change, so its times are the
    /// game's records' times. Any other race's are not kept there (the program has them in the
    /// results). A set-up is the menus' in a time trial alone, and a rally made of a program's
    /// list is no rally of the menus.
    pub fn is_plain(&self) -> bool {
        self.field.is_none()
            && self.rally.is_none()
            && self.made.is_none()
            && self.cars.iter().all(|c| {
                c.boosts.is_neutral()
                    && c.start.is_empty()
                    && (self.time_trial || !c.setup.is_given())
            })
    }

    /// What a replay of the race keeps.
    pub fn play_record(&self) -> PlayRecord {
        PlayRecord {
            boosts: self.cars.iter().map(|c| c.boosts).collect(),
        }
    }
}

/// What changes the play of a race, which a replay keeps to play it as it was: each car's boosts.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlayRecord {
    pub boosts: Vec<Boosts>,
}

const RECORD_VERSION: u32 = 1;

impl PlayRecord {
    /// Whether any car is changed (a race with none is recorded as it always was).
    pub fn changes_play(&self) -> bool {
        self.boosts.iter().any(|b| !b.is_neutral())
    }

    /// The record's bytes: a version, the number of cars and the three boosts of each.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = RECORD_VERSION.to_le_bytes().to_vec();
        out.extend((self.boosts.len() as u32).to_le_bytes());
        for b in &self.boosts {
            for v in [b.power, b.grip, b.brakes] {
                out.extend(v.to_le_bytes());
            }
        }
        out
    }

    /// The record from its bytes; None when it is not one this game reads (a version it does not
    /// know, a number of cars past the race's, a boost outside `MODIFIER_RANGE`): the replay is
    /// then refused rather than played with other figures.
    pub fn from_bytes(bytes: &[u8]) -> Option<PlayRecord> {
        let word = |at: usize| Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?));
        if word(0)? != RECORD_VERSION {
            return None;
        }
        let n = word(4)? as usize;
        if n > rc2k_program::limits::MAX_HUD_CARS || bytes.len() != 8 + 6 * n {
            return None;
        }
        let mut boosts = Vec::new();
        for k in 0..n {
            let v = |m: usize| {
                let at = 8 + 6 * k + 2 * m;
                Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?))
            };
            let b = Boosts {
                power: v(0)?,
                grip: v(1)?,
                brakes: v(2)?,
            };
            if [b.power, b.grip, b.brakes]
                .iter()
                .any(|m| !MODIFIER_RANGE.contains(m))
            {
                return None;
            }
            boosts.push(b);
        }
        Some(PlayRecord { boosts })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mods_rally_has_a_section_of_its_stages_with_a_service_between_pairs() {
        use SectionSlot::{End, Service, Stage, Welcome};
        assert_eq!(rally_plan(2, 6).unwrap().mod_rally, None);
        let plan = rally_plan(7, 3).unwrap();
        assert_eq!(
            (plan.section, plan.stages, plan.mod_rally),
            (MOD_SECTION, 3, Some(1))
        );
        assert!(rally_plan(7, 0).is_none() && rally_plan(7, 7).is_none());
        assert_eq!(
            &mod_section(3)[..5],
            &[Welcome, Service, Stage(0), Stage(1), Service]
        );
        assert_eq!(mod_section(3)[5], Stage(2));
        assert_eq!(&mod_section(3)[6..], &[End; 4]);
        // A rally of two stages ends before the service that would follow them.
        assert_eq!(mod_section(2)[4], End);
        assert_eq!(mod_stage_at(3, 5), Some(2));
        assert_eq!(mod_stage_at(3, 4), None);
        assert_eq!(mod_stage_at(3, 20), None);
    }

    fn modifiers() -> Modifiers {
        Modifiers::NEUTRAL
    }

    #[test]
    fn modifiers_may_be_any_figure_and_the_durability_stays_neutral() {
        for (power, grip, brakes) in [
            (1250, 800, 1100),
            (0, 0, 0),
            (u16::MAX, u16::MAX, u16::MAX),
            (1, 65_000, 1000),
        ] {
            let ok = Modifiers {
                power,
                grip,
                brakes,
                ..modifiers()
            };
            assert_eq!(
                boosts_of(&ok).unwrap(),
                Boosts {
                    power,
                    grip,
                    brakes
                }
            );
        }
        assert!(boosts_of(&modifiers()).unwrap().is_neutral());
        let why = boosts_of(&Modifiers {
            durability: 1100,
            ..modifiers()
        })
        .unwrap_err();
        assert!(why.contains("durability") && why.contains("1100"), "{why}");
    }

    #[test]
    fn a_set_up_is_the_values_given_by_place_and_a_bad_one_is_refused_by_name() {
        let values = setup_values(&[(1, 5), (0, 4), (5, 0)]).unwrap();
        assert_eq!(values.0, [Some(4), Some(5), None, None, None, Some(0)]);
        assert!(values.is_given());
        assert!(!setup_values(&[]).unwrap().is_given());
        // Every value at its most is taken; one past it is refused, named.
        for (place, most) in SETUP_MOST.into_iter().enumerate() {
            let place = place as u8;
            assert!(setup_values(&[(place, most)]).is_ok());
            let why = setup_values(&[(place, most + 1)]).unwrap_err();
            assert!(why.contains(&format!("0 to {most}")), "{why}");
        }
        assert!(setup_values(&[(1, 6)]).unwrap_err().contains("tyre"));
        assert!(setup_values(&[(6, 0)]).unwrap_err().contains("counted"));
        assert!(
            setup_values(&[(2, 10), (2, 10)])
                .unwrap_err()
                .contains("ride height given twice")
        );
    }

    #[test]
    fn a_set_up_is_written_over_the_events_own_and_leaves_what_it_does_not_name() {
        let mut player = Player::from_le_bytes([0; 0x28c]);
        player.controller_sensitivity = 64;
        player.default_setup();
        setup_values(&[(1, 0), (4, 80)])
            .unwrap()
            .install(&mut player);
        assert_eq!(
            SETUP_FIELDS.map(|field| field.get(player)),
            [2, 0, 0x46, 0x1E, 80, 64]
        );
        // No value given: the record as the event has it.
        let before = player.to_le_bytes();
        SetupValues::default().install(&mut player);
        assert_eq!(player.to_le_bytes(), before);
    }

    #[test]
    fn a_list_of_stages_makes_a_rally_of_them_in_order_each_its_own_way() {
        use crate::mods::rally::{Direction, Place};
        let mod_stage: ContentId = "wales:hill".parse().unwrap();
        let made = |stages: &[(u32, bool)]| MadeRally {
            stages: stages.iter().map(|&(p, b)| StageRef::new(p, b)).collect(),
            table: 2,
        };
        let rally = made_rally(
            "Probe",
            &made(&[(41, false), (FIRST_MOD_STAGE_PLACE, true), (26, true)]),
            std::slice::from_ref(&mod_stage),
        )
        .unwrap();
        assert_eq!(
            (rally.id.as_str(), rally.name.as_str()),
            ("made_rally", "Probe")
        );
        // The stage choice would show its three stages, and none is a drive.
        assert_eq!(rally.menu_stages(), 3);
        assert!(!rally.follows_set() && rally.drive(0).is_none());
        let stages: Vec<(Place, Direction)> = rally
            .stages
            .iter()
            .map(|s| (s.place.clone(), s.direction))
            .collect();
        assert_eq!(
            stages,
            [
                (
                    Place::Game {
                        course: 41,
                        track: 0
                    },
                    Direction::Forward
                ),
                (Place::Mod(mod_stage), Direction::Reverse),
                (
                    Place::Game {
                        course: 26,
                        track: 35
                    },
                    Direction::Reverse
                ),
            ]
        );
        // Its section is a mod rally's, in the table after the mods' own.
        let plan = made_rally_plan(2, 3).unwrap();
        assert_eq!(
            (plan.section, plan.stages, plan.mod_rally),
            (MOD_SECTION, 3, Some(2))
        );
        assert!(made_rally_plan(2, 0).is_none() && made_rally_plan(2, 7).is_none());
        // What is not there is refused by its number, and so is a list too long or empty.
        let refused = |stages: &[(u32, bool)]| made_rally("P", &made(stages), &[]).unwrap_err();
        assert!(refused(&[(41, false), (47, false)]).contains("the stage 47 is not there"));
        assert!(refused(&[(FIRST_MOD_STAGE_PLACE, false)]).contains("is not there"));
        assert!(refused(&[]).contains("one to 6"));
        assert!(refused(&[(41, false); 7]).contains("one to 6"));
    }

    #[test]
    fn a_made_rally_keeps_a_race_out_of_the_records() {
        let race = |made: Option<MadeRally>| RaceSetup {
            token: 0,
            cars: Vec::new(),
            field: None,
            rally: None,
            time_trial: true,
            made,
        };
        assert!(race(None).is_plain());
        assert!(
            !race(Some(MadeRally {
                stages: vec![StageRef::new(41, false)],
                table: 0
            }))
            .is_plain()
        );
    }

    #[test]
    fn a_set_up_keeps_a_time_trial_in_the_records_and_any_other_race_out_of_them() {
        let race = |time_trial: bool, items: &[(u8, u32)]| RaceSetup {
            token: 0,
            cars: vec![CarSetup {
                setup: setup_values(items).unwrap(),
                boosts: Boosts::NEUTRAL,
                start: Vec::new(),
            }],
            field: None,
            rally: None,
            time_trial,
            made: None,
        };
        assert!(race(false, &[]).is_plain());
        assert!(race(true, &[]).is_plain());
        assert!(race(true, &[(1, 2)]).is_plain());
        assert!(!race(false, &[(1, 2)]).is_plain());
    }

    #[test]
    fn the_modifier_range_is_every_figure_the_interface_carries() {
        assert_eq!(*MODIFIER_RANGE.start(), u16::MIN);
        assert_eq!(*MODIFIER_RANGE.end(), u16::MAX);
    }

    #[test]
    fn a_boost_at_either_end_of_the_range_scales_to_a_finite_float() {
        // The largest figures the physics tables hold (a torque and a force in the thousands, a
        // grip of a few) stay far inside a float at the range's top, and nothing is negative.
        for figure in [0.0f32, 1e-6, 0.8, 1.5, 4000.0, 30_000.0] {
            for thousandths in [0, 1, 1000, u16::MAX] {
                let scaled = Boosts::scale(figure, thousandths);
                assert!(
                    scaled.is_finite() && scaled >= 0.0,
                    "{figure} x {thousandths}"
                );
            }
        }
        assert_eq!(Boosts::scale(1000.0, 0), 0.0);
        assert_eq!(Boosts::scale(1.0, u16::MAX), 65.535_f64 as f32);
    }

    #[test]
    fn a_boost_scales_in_double_precision_and_rounds_once() {
        assert_eq!(Boosts::scale(2.0, 1250), 2.5);
        assert_eq!(Boosts::scale(1.0, 1000), 1.0);
        assert_eq!(Boosts::scale(0.5, 800), 0.4);
    }

    #[test]
    fn a_start_state_sets_gauges_within_the_game_s_range() {
        let mut damage = vec![0; DAMAGE_GAUGES];
        damage[7] = 40;
        let state = StartState {
            damage,
            tyre_wear: None,
        };
        let set = start_gauges(&state).unwrap();
        assert_eq!(set.len(), DAMAGE_GAUGES);
        assert!(set.contains(&(7, 40)));
        let mut high = state.clone();
        high.damage[9] = 101;
        assert!(start_gauges(&high).unwrap_err().contains("turbo"));
        let short = StartState {
            damage: vec![0; 3],
            tyre_wear: None,
        };
        assert!(
            start_gauges(&short)
                .unwrap_err()
                .contains("3 damage gauges")
        );
    }

    #[test]
    fn tyre_wear_alone_sets_the_four_tyres_and_their_mean() {
        let state = StartState {
            damage: Vec::new(),
            tyre_wear: Some([10, 20, 30, 41]),
        };
        let set = start_gauges(&state).unwrap();
        assert_eq!(set, vec![(46, 10), (47, 20), (48, 30), (49, 41), (50, 25)]);
        let too_worn = StartState {
            damage: Vec::new(),
            tyre_wear: Some([0, 0, 0, 101]),
        };
        assert!(start_gauges(&too_worn).is_err());
    }

    #[test]
    fn tyre_wear_and_the_damage_list_may_not_disagree() {
        let mut damage = vec![0; DAMAGE_GAUGES];
        damage[46] = 5;
        let clash = StartState {
            damage: damage.clone(),
            tyre_wear: Some([6, 0, 0, 0]),
        };
        assert!(start_gauges(&clash).unwrap_err().contains("tyre 1"));
        let same = StartState {
            damage,
            tyre_wear: Some([5, 0, 0, 0]),
        };
        assert!(start_gauges(&same).is_ok());
    }

    fn numbers(id: &str) -> Option<usize> {
        id.strip_prefix("game:")?.parse().ok()
    }

    #[test]
    fn a_field_is_one_to_seven_of_the_games_cars_with_a_skill() {
        let field = field_of(
            &Opponents {
                cars: vec!["game:3".into(), "game:21".into()],
                skill: 80,
            },
            numbers,
        )
        .unwrap();
        assert_eq!(field.cars, [3, 21]);
        for (why, o) in [
            (
                "1 to 7",
                Opponents {
                    cars: vec![],
                    skill: 1,
                },
            ),
            (
                "1 to 7",
                Opponents {
                    cars: vec!["game:1".into(); 8],
                    skill: 1,
                },
            ),
            (
                "skill",
                Opponents {
                    cars: vec!["game:1".into()],
                    skill: 101,
                },
            ),
            (
                "not there",
                Opponents {
                    cars: vec!["x".into()],
                    skill: 1,
                },
            ),
            (
                "mod's",
                Opponents {
                    cars: vec!["game:34".into()],
                    skill: 1,
                },
            ),
        ] {
            let e = field_of(&o, numbers).unwrap_err();
            assert!(e.contains(why), "{e}");
        }
    }

    #[test]
    fn rivals_are_faster_with_more_skill_and_spaced_by_a_twelfth() {
        let classes = [5000, 5200, 5400, 5600];
        let field = |skill| Field {
            cars: vec![1, 2, 3],
            skill,
        };
        assert_eq!(rival_times(&field(100), classes), [5000, 5416, 5832]);
        assert_eq!(rival_times(&field(0), classes), [5600, 6066, 6532]);
        let mid = rival_times(&field(50), classes);
        assert_eq!(mid[0], 5300);
        assert!(mid.windows(2).all(|w| w[0] < w[1]));
    }

    #[test]
    fn the_play_record_round_trips_and_a_damaged_one_is_refused() {
        let record = PlayRecord {
            boosts: vec![
                Boosts {
                    power: 1100,
                    grip: 900,
                    brakes: 1000,
                },
                Boosts::NEUTRAL,
            ],
        };
        assert!(record.changes_play());
        assert!(
            !PlayRecord {
                boosts: vec![Boosts::NEUTRAL]
            }
            .changes_play()
        );
        let bytes = record.to_bytes();
        assert_eq!(PlayRecord::from_bytes(&bytes), Some(record));
        assert_eq!(PlayRecord::from_bytes(&bytes[..bytes.len() - 1]), None);
        let mut other_version = bytes.clone();
        other_version[0] = 2;
        assert_eq!(PlayRecord::from_bytes(&other_version), None);
        // A boost at the top of the range is a boost, not a damaged record.
        let mut wild = bytes.clone();
        wild[8] = 0xFF;
        wild[9] = 0xFF;
        assert_eq!(
            PlayRecord::from_bytes(&wild).map(|r| r.boosts[0].power),
            Some(u16::MAX)
        );
        let mut many = bytes;
        many[4] = 200;
        assert_eq!(PlayRecord::from_bytes(&many), None);
    }
}
