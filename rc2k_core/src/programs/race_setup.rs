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
use crate::mods::id::{ContentId, ModId};
use crate::mods::rally::Rally;
use crate::race::snapshot::{GAUGES, TYRE_GAUGES};
use rc2k_program::action::{FallKind, Look, Modifiers, Opponents, StageRef, StartState};
use rc2k_program::kind::Kind;
use rc2k_program::limits::{
    DAMAGE_GAUGES, DURABILITY_MIN, FIRST_MOD_STAGE_PLACE, MAX_HUD_CARS, MAX_ID_BYTES,
    MAX_OPPONENTS, MAX_PATH_BYTES, MAX_SKILL, MODIFIER_MAX, MODIFIER_MIN, MODIFIER_NEUTRAL, WHEELS,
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
    /// How well the car stands wear and hits: each step's rise of its gauges is counted at a
    /// thousand over this (`race::course_rules::car_divisor`). Never 0.
    pub durability: u16,
}

impl Boosts {
    pub const NEUTRAL: Boosts = Boosts {
        power: MODIFIER_NEUTRAL,
        grip: MODIFIER_NEUTRAL,
        brakes: MODIFIER_NEUTRAL,
        durability: MODIFIER_NEUTRAL,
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
/// a durability below `DURABILITY_MIN` (the gauges' rise is divided by it).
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
    if !(DURABILITY_MIN..=*MODIFIER_RANGE.end()).contains(&m.durability) {
        return Err(format!(
            "a durability modifier of {}: it may be {DURABILITY_MIN} to {} thousandths of the car's own (a thousand is the car as it is); a car cannot stand nothing at all",
            m.durability,
            MODIFIER_RANGE.end()
        ));
    }
    Ok(Boosts {
        power: m.power,
        grip: m.grip,
        brakes: m.brakes,
        durability: m.durability,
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
    /// The look and the rain or snow the race is run in, in place of the stage's own.
    pub conditions: Conditions,
    /// Set for a race on a rally made for it from the program's own list of stages.
    pub made: Option<MadeRally>,
    /// Set for a series of rallies (`CourseRef::Series`): `rally` and `made` are then its first
    /// rally's, and each next rally's in turn as the series goes on.
    pub series: Option<SeriesPlan>,
}

/// A series a program started (`CourseRef::Series`), checked: the game's championship flow runs
/// its rallies one after another, each a rally made of its stages (`MadeRally`) in a section of
/// its own, with the services where the series puts them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SeriesPlan {
    pub rallies: Vec<SeriesRallyPlan>,
    /// The points by place, the winner's first.
    pub points: Vec<u32>,
    /// Which classes of the game's drivers race (bit `n` for class `n`).
    pub classes: ClassMask,
    /// The series' welcome picture, a path in the program's mod.
    pub welcome: Option<String>,
    /// The speech played on the welcome, a path in the program's mod.
    pub welcome_speech: Option<String>,
    /// The table of the mod's best scores the players' points go into at the end (its key and
    /// its title, the mod's text resolved).
    pub best_scores: Option<rc2k_program::action::SeriesScores>,
    /// The players race together on one split screen (two to four of them); otherwise they take
    /// turns.
    pub split_screen: bool,
    /// The kept state to go on from.
    pub resume: Option<Vec<u8>>,
}

/// One rally of a series.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SeriesRallyPlan {
    /// The rally's name, the mod's text resolved.
    pub name: String,
    /// Its welcome picture and its head in the tables: paths in the program's mod.
    pub picture: Option<String>,
    pub logo: Option<String>,
    /// The speech played on its welcome screen: a path in the program's mod.
    pub speech: Option<String>,
    /// The game's finish scene the rally ends with (its rally's place, 0 to 5); none: the scene
    /// of the rally's own place.
    pub finish_scene: Option<u8>,
    /// The stages and services in order.
    pub legs: Vec<rc2k_program::action::Leg>,
}

impl SeriesRallyPlan {
    /// The rally's stages, in order.
    pub fn stages(&self) -> Vec<StageRef> {
        self.legs
            .iter()
            .filter_map(|leg| match leg {
                rc2k_program::action::Leg::Stage(stage) => Some(*stage),
                rc2k_program::action::Leg::Service { .. } => None,
            })
            .collect()
    }
}

/// A set of the four classes of the game's drivers: bit `n` is class `n`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct ClassMask(pub u8);

impl ClassMask {
    /// The classes the game's own championship ranks overall: all but class 0, whose drivers race
    /// in the A8 championship.
    pub const CHAMPIONSHIP: ClassMask = ClassMask(0b1110);
    /// Every class.
    pub const ALL: ClassMask = ClassMask(0b1111);

    /// The mask of `classes` (each 0 to 3).
    pub fn of(classes: &[u8]) -> ClassMask {
        ClassMask(classes.iter().fold(0, |mask, &c| mask | (1 << (c & 3))))
    }

    /// Whether class `class` is in the set.
    pub fn has(self, class: u32) -> bool {
        class < 4 && self.0 & (1 << class) != 0
    }

    /// The first class in the set (0 for an empty set).
    pub fn first(self) -> u32 {
        (0..4).find(|&c| self.has(c)).unwrap_or(0)
    }
}

/// One record of a section of a series' rally: its welcome, a service with its time allowed in
/// seconds, the stage `n` of the rally (from 0), in order. The section's end follows them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeriesSlot {
    Welcome,
    Service { seconds: u32 },
    Stage(usize),
}

/// The records of a series rally's section: the welcome, then its legs in order.
pub fn series_section(legs: &[rc2k_program::action::Leg]) -> Vec<SeriesSlot> {
    use rc2k_program::action::Leg;
    let mut stage = 0;
    std::iter::once(SeriesSlot::Welcome)
        .chain(legs.iter().map(|leg| match leg {
            Leg::Stage(_) => {
                stage += 1;
                SeriesSlot::Stage(stage - 1)
            }
            Leg::Service { minutes } => SeriesSlot::Service {
                seconds: minutes * 60,
            },
        }))
        .collect()
}

/// How many stages of a series rally's section are before its record `index`.
pub fn stages_before(slots: &[SeriesSlot], index: u32) -> u32 {
    slots
        .iter()
        .take(index as usize)
        .filter(|slot| matches!(slot, SeriesSlot::Stage(_)))
        .count() as u32
}

/// Why a series' kept state cannot go on with the start that gives it back: it was kept with
/// `kept_players` players on an event of `kept_kind` (as its saved game's head has them), and
/// the series is started with `players` players, on one split screen when `split`. None: the
/// state goes on.
pub fn resume_problem(
    kept_players: u32,
    kept_kind: crate::menu::event::EventKind,
    players: u32,
    split: bool,
) -> Option<String> {
    if kept_players != players {
        return Some(format!(
            "the state was kept with {kept_players} players, and the series is started with {players}"
        ));
    }
    let way = |split: bool| {
        if split {
            "on one split screen"
        } else {
            "taking turns"
        }
    };
    // One player is alone on the screen either way.
    let kept_split = kept_kind.split_players(kept_players).is_some();
    (players > 1 && kept_split != split).then(|| {
        format!(
            "the state was kept with the players {}, and the series is started with them {}",
            way(kept_split),
            way(split)
        )
    })
}

/// The minutes from one stage's start to the next's in a series' rally, a service between them
/// adding its own.
pub const SERIES_STAGE_GAP: u32 = 55;
/// How long before the stage after it a service of a series' rally opens, in minutes.
pub const SERIES_SERVICE_LEAD: u32 = 15;

/// The times of day (hours * 100 + minutes) of a series rally's records, in order: the first stage
/// starts at `first`, each later stage `SERIES_STAGE_GAP` minutes after the one before plus the
/// minutes of a service between them, and a service opens `SERIES_SERVICE_LEAD` minutes before the
/// stage after it. None for the welcome, and for a service with no stage after it.
pub fn series_times(slots: &[SeriesSlot], first: u32) -> Vec<Option<u32>> {
    let minutes = |hhmm: u32| hhmm / 100 * 60 + hhmm % 100;
    let hhmm = |minutes: u32| (minutes / 60 % 24) * 100 + minutes % 60;
    let mut starts = vec![None; slots.len()];
    let mut clock = minutes(first);
    let mut any_stage = false;
    for (at, slot) in slots.iter().enumerate() {
        match *slot {
            SeriesSlot::Stage(_) => {
                starts[at] = Some(clock);
                clock += SERIES_STAGE_GAP;
                any_stage = true;
            }
            SeriesSlot::Service { seconds } if any_stage => clock += seconds / 60,
            _ => {}
        }
    }
    let mut times = vec![None; slots.len()];
    for at in 0..slots.len() {
        times[at] = match slots[at] {
            SeriesSlot::Welcome => None,
            SeriesSlot::Stage(_) => starts[at].map(hhmm),
            SeriesSlot::Service { .. } => starts[at + 1..]
                .iter()
                .flatten()
                .next()
                .map(|&start| hhmm(start.saturating_sub(SERIES_SERVICE_LEAD))),
        };
    }
    times
}

/// The points of place `place` (from 1) by the table `points` (the winner's first); a place
/// past the table scores 0.
pub fn place_points(points: &[u32], place: u32) -> u32 {
    (place as usize)
        .checked_sub(1)
        .and_then(|n| points.get(n))
        .copied()
        .unwrap_or(0)
}

/// The conditions a program gives its race in place of the stage's own: a look (a stage's
/// preferences, of which the light, fog, sun, lamps, rain or snow and the sky's turn are taken) and
/// a rain or snow over the look's. Checked: the stage named is there, the file's path is one of the
/// mod's own; the files themselves are the game's to read when the race is asked for.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Conditions {
    /// Where the look comes from; none: the stage's own.
    pub look: Option<Look>,
    /// The rain or snow; none: the look's own.
    pub fall: Option<FallRecord>,
}

impl Conditions {
    /// Whether any condition is given (a race with none is run in the stage's own look).
    pub fn is_given(&self) -> bool {
        self.look.is_some() || self.fall.is_some()
    }
}

impl FallRecord {
    /// The rain or snow the engine runs: the amount the same all along the course.
    pub fn engine_fall(self) -> crate::race::look::Fall {
        crate::race::look::Fall::even(self.amount, self.kind == FallKind::Snow)
    }
}

/// Whether a race's times are kept out of the best times. `asked` is what a program asked of the
/// race, if a program started it: a race the game's menus could not have started (not
/// `RaceSetup::is_plain`: changed cars, a field, a look or a rain or snow of the program's) is kept
/// out of every best times. The look and the rain or snow a mod's rally file gives one of its
/// stages (`mods::rally::Stage::conditions`) are not asked of the race: they are the rally's own,
/// the same for every driver of it, so the race counts in that rally's records. Only a stage of a
/// mod's rally has them, and its records are the rally's, never the game's own stages'.
pub fn kept_out_of_records(asked: Option<&RaceSetup>) -> bool {
    asked.is_some_and(|setup| !setup.is_plain())
}

/// A rally made in memory for one run from a program's list of stages: a table of the mods'
/// rallies' kind, after theirs, that no menu lists and whose times enter no records. It is there
/// from the pick to the end of the run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MadeRally {
    /// The stages in the order they are driven, each with its way: one to `MOST_MOD_STAGES` for a
    /// rally of them, one to `MOST_COURSE_STAGES` for the stages a course is built from.
    pub stages: Vec<StageRef>,
    /// The table's place among the mods' rallies' tables, from 0: the one after the rallies of
    /// the mods in force.
    pub table: u32,
    /// Set when the rally is one drive whose course a mod's course builder makes of the stages
    /// (`CourseRef::Source`).
    pub course: Option<MadeCourse>,
}

/// The course builder a program's race names, and the numbers it gives it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MadeCourse {
    /// The builder as the program names it: `<mod>:course_builder`, or the kind alone for the
    /// program's own mod.
    pub program: String,
    /// The named numbers, in the program's order.
    pub args: Vec<(String, i64)>,
}

/// The mod whose course builder `program` names, for a race the program of mod `own` asks for:
/// `<mod>:<kind>`, or the kind alone for `own`. Refused, in words: a mod's id that is not one, a
/// kind that is not a program's, a kind that builds no course.
pub fn course_builder_of(program: &str, own: &ModId) -> Result<ModId, String> {
    let (mod_id, kind_text) = match program.split_once(':') {
        Some((mod_text, kind_text)) => (
            ModId::new(mod_text)
                .map_err(|e| format!("the course program {program:?}: the mod's id: {}", e.0))?,
            kind_text,
        ),
        None => (own.clone(), program),
    };
    match Kind::from_name(kind_text) {
        Some(Kind::CourseBuilder) => Ok(mod_id),
        Some(_) => Err(format!(
            "the course program {program:?}: only a course builder builds a course"
        )),
        None => Err(format!(
            "the course program {program:?}: {kind_text:?} is no kind of program"
        )),
    }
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

/// The rally that `made` describes, named `name`, for a race the program of mod `own` asks for:
/// its stages in the list's order, each one of the game's (by its course number) or the stage of
/// a mod at that place past `FIRST_MOD_STAGE_PLACE` in `mod_stages` (the stages of the mods in
/// force, in the registry's order), each driven the way the list says. It has no drives and the
/// standard arcade rivals. With a course (`MadeRally::course`) it is the one drive of a rally with
/// a course program: the course builder makes it of the stages with the numbers given, under the
/// standard rules of play and with no hand work. Refused, in words: a list of no stage or of
/// more than the rally holds, a number no stage has, and a course program that is not a course
/// builder (`course_builder_of`).
pub fn made_rally(
    name: &str,
    own: &ModId,
    made: &MadeRally,
    mod_stages: &[ContentId],
) -> Result<Rally, String> {
    use crate::mods::rally::{
        Arg, CourseProgram, CourseRules, Direction, MOST_COURSE_STAGES, Place, Stage,
        track_of_course,
    };
    let course = made
        .course
        .as_ref()
        .map(|course| {
            Ok::<_, String>(CourseProgram {
                mod_id: course_builder_of(&course.program, own)?,
                kind: Kind::CourseBuilder,
                args: course
                    .args
                    .iter()
                    .map(|(name, value)| (name.clone(), Arg::Fixed(*value)))
                    .collect(),
                rules: CourseRules::default(),
                document: None,
            })
        })
        .transpose()?;
    let (most, what) = match course {
        Some(_) => (MOST_COURSE_STAGES, "a course is built from"),
        None => (MOD_RALLY_STAGES, "a rally made of a list has"),
    };
    if !(1..=most).contains(&made.stages.len()) {
        return Err(format!(
            "a list of {} stages: {what} one to {most}",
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
        Ok(Stage::new(
            place.ok_or_else(|| format!("the stage {} is not there", listed.place))?,
            if listed.backwards {
                Direction::Reverse
            } else {
                Direction::Forward
            },
        ))
    };
    Ok(Rally {
        id: MADE_RALLY_ID.to_owned(),
        name: name.to_owned(),
        stages: made
            .stages
            .iter()
            .map(stage)
            .collect::<Result<_, String>>()?,
        course,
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
    /// results). A set-up is the menus' in a time trial alone; a rally made of a program's list
    /// is no rally of the menus, and a look or a rain or snow of the race's own is never the
    /// menus'.
    pub fn is_plain(&self) -> bool {
        self.field.is_none()
            && self.rally.is_none()
            && self.made.is_none()
            && !self.conditions.is_given()
            && self.cars.iter().all(|c| {
                c.boosts.is_neutral()
                    && c.start.is_empty()
                    && (self.time_trial || !c.setup.is_given())
            })
    }

    /// What a replay of the race keeps, the race's look being `look` (as the game read it: a
    /// file's fingerprint is known once the file is read).
    pub fn play_record(&self, look: Option<LookRecord>) -> PlayRecord {
        PlayRecord {
            boosts: self.cars.iter().map(|c| c.boosts).collect(),
            look,
            fall: self.conditions.fall,
        }
    }
}

/// What changes the play of a race, which a replay keeps to play it as it was: each car's boosts
/// (its durability among them), and the look and the rain or snow the race was given in place of
/// the stage's own.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlayRecord {
    pub boosts: Vec<Boosts>,
    /// The look the race ran in; none: the stage's own.
    pub look: Option<LookRecord>,
    /// The rain or snow the race ran in; none: the look's own.
    pub fall: Option<FallRecord>,
}

/// The look a race was given, as its replay names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LookRecord {
    /// Another stage's look, by the stage's number.
    OfStage(u32),
    /// A look file of a mod.
    File {
        /// The mod's id.
        mod_id: String,
        /// The file's path in the mod.
        path: String,
        /// The fingerprint of the file's bytes as the race read them, so that a file changed
        /// since is found.
        hash: u64,
    },
}

/// The rain or snow a race was given, as its replay keeps it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FallRecord {
    /// Rain or snow.
    pub kind: FallKind,
    /// How much falls at most, 0 to 255.
    pub amount: u8,
}

/// The record's first version: the cars' three boosts (power, grip, brakes), two bytes each.
/// Still read: its cars have the durability they come with.
const RECORD_VERSION_BOOSTS: u32 = 1;
/// The version written: a car's four boosts (the durability last), then the look and the fall.
const RECORD_VERSION: u32 = 2;

/// The look's kinds in the record.
const LOOK_NONE: u8 = 0;
const LOOK_OF_STAGE: u8 = 1;
const LOOK_FILE: u8 = 2;

impl PlayRecord {
    /// Whether the race is changed (a race with nothing changed is recorded as it always was,
    /// with no record at all).
    pub fn changes_play(&self) -> bool {
        self.boosts.iter().any(|b| !b.is_neutral()) || self.look.is_some() || self.fall.is_some()
    }

    /// The record's bytes, every number little-endian: the version (`RECORD_VERSION`), the
    /// number of cars, the four boosts of each (power, grip, brakes, durability; two bytes
    /// each), then the look (a byte for its kind: 0 none; 1 a stage's, followed by the stage's
    /// number in four bytes; 2 a file's, followed by the mod's id and the file's path, each as
    /// two bytes of length and its text, and the eight bytes of the file's fingerprint), then
    /// the fall (a byte 1 when there is one, its kind, its amount; three zeros when there is
    /// none).
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = RECORD_VERSION.to_le_bytes().to_vec();
        out.extend((self.boosts.len() as u32).to_le_bytes());
        for b in &self.boosts {
            for v in [b.power, b.grip, b.brakes, b.durability] {
                out.extend(v.to_le_bytes());
            }
        }
        match &self.look {
            None => out.push(LOOK_NONE),
            Some(LookRecord::OfStage(place)) => {
                out.push(LOOK_OF_STAGE);
                out.extend(place.to_le_bytes());
            }
            Some(LookRecord::File { mod_id, path, hash }) => {
                out.push(LOOK_FILE);
                for text in [mod_id, path] {
                    out.extend((text.len() as u16).to_le_bytes());
                    out.extend(text.as_bytes());
                }
                out.extend(hash.to_le_bytes());
            }
        }
        match self.fall {
            None => out.extend([0, 0, 0]),
            Some(fall) => out.extend([1, fall.kind as u8, fall.amount]),
        }
        out
    }

    /// The record from its bytes, of either version. Refused with the reason, in words, when it
    /// is not one this game reads (a version it does not know, a number of cars past the race's,
    /// a boost outside its range, a look or a fall of no known kind, bytes missing or left
    /// over): the replay is then refused rather than played with other figures.
    pub fn from_bytes(bytes: &[u8]) -> Result<PlayRecord, String> {
        let mut bytes = Bytes(bytes);
        let version = bytes.u32()?;
        if version != RECORD_VERSION_BOOSTS && version != RECORD_VERSION {
            return Err(format!(
                "its record of what a program changed of the race is of version {version}, and this game reads versions {RECORD_VERSION_BOOSTS} and {RECORD_VERSION}: it was made by a newer game"
            ));
        }
        let cars = bytes.u32()? as usize;
        if cars > MAX_HUD_CARS {
            return Err(format!(
                "its record of what a program changed names {cars} cars, and a race has {MAX_HUD_CARS} at most"
            ));
        }
        let mut boosts = Vec::new();
        for _ in 0..cars {
            let (power, grip, brakes) = (bytes.u16()?, bytes.u16()?, bytes.u16()?);
            let durability = if version == RECORD_VERSION_BOOSTS {
                MODIFIER_NEUTRAL
            } else {
                bytes.u16()?
            };
            let modifiers = Modifiers {
                power,
                grip,
                brakes,
                durability,
            };
            boosts.push(
                boosts_of(&modifiers)
                    .map_err(|why| format!("its record of what a program changed has {why}"))?,
            );
        }
        let (look, fall) = if version == RECORD_VERSION_BOOSTS {
            (None, None)
        } else {
            (bytes.look()?, bytes.fall()?)
        };
        if !bytes.0.is_empty() {
            return Err(format!(
                "its record of what a program changed has {} bytes too many",
                bytes.0.len()
            ));
        }
        Ok(PlayRecord { boosts, look, fall })
    }
}

/// What is left to read of a record's bytes.
struct Bytes<'a>(&'a [u8]);

impl Bytes<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8], String> {
        let (head, rest) = self
            .0
            .split_at_checked(n)
            .ok_or("its record of what a program changed is cut short")?;
        self.0 = rest;
        Ok(head)
    }

    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }

    fn u16(&mut self) -> Result<u16, String> {
        let b = self.take(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }

    fn u32(&mut self) -> Result<u32, String> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn u64(&mut self) -> Result<u64, String> {
        Ok(u64::from(self.u32()?) | u64::from(self.u32()?) << 32)
    }

    /// A text of at most `most` bytes, after its length.
    fn text(&mut self, most: usize) -> Result<String, String> {
        let len = usize::from(self.u16()?);
        if len > most {
            return Err(format!(
                "its record of what a program changed has a name of {len} bytes, and one has {most} at most"
            ));
        }
        String::from_utf8(self.take(len)?.to_vec())
            .map_err(|_| "its record of what a program changed has a name that is no text".into())
    }

    fn look(&mut self) -> Result<Option<LookRecord>, String> {
        match self.u8()? {
            LOOK_NONE => Ok(None),
            LOOK_OF_STAGE => Ok(Some(LookRecord::OfStage(self.u32()?))),
            LOOK_FILE => Ok(Some(LookRecord::File {
                mod_id: self.text(MAX_ID_BYTES)?,
                path: self.text(MAX_PATH_BYTES)?,
                hash: self.u64()?,
            })),
            kind => Err(format!(
                "its record of what a program changed has a look of kind {kind}, which this game does not know"
            )),
        }
    }

    fn fall(&mut self) -> Result<Option<FallRecord>, String> {
        let (present, kind, amount) = (self.u8()?, self.u8()?, self.u8()?);
        match (present, FallKind::from_code(kind)) {
            (0, _) if kind == 0 && amount == 0 => Ok(None),
            (1, Some(kind)) => Ok(Some(FallRecord { kind, amount })),
            _ => Err(format!(
                "its record of what a program changed has a rain or snow this game does not know ({present}, {kind}, {amount})"
            )),
        }
    }
}

#[cfg(test)]
mod series_tests {
    use super::*;
    use rc2k_program::action::{Leg, StageRef};

    #[test]
    fn a_series_rally_is_its_welcome_and_its_legs_and_its_times_follow_on() {
        let legs = [
            Leg::Service { minutes: 30 },
            Leg::Stage(StageRef::new(41, false)),
            Leg::Stage(StageRef::new(1000, true)),
            Leg::Service { minutes: 15 },
            Leg::Stage(StageRef::new(42, false)),
        ];
        let slots = series_section(&legs);
        assert_eq!(
            slots,
            [
                SeriesSlot::Welcome,
                SeriesSlot::Service { seconds: 1800 },
                SeriesSlot::Stage(0),
                SeriesSlot::Stage(1),
                SeriesSlot::Service { seconds: 900 },
                SeriesSlot::Stage(2),
            ]
        );
        // The stages behind a player who stands at each record, and past the last.
        let behind: Vec<_> = (0..=7).map(|index| stages_before(&slots, index)).collect();
        assert_eq!(behind, [0, 0, 0, 1, 2, 2, 3, 3]);
        // 13:00, 13:55, then 14:50 and the service's quarter of an hour: 15:05.
        assert_eq!(
            series_times(&slots, 1300),
            [
                None,
                Some(1245),
                Some(1300),
                Some(1355),
                Some(1450),
                Some(1505)
            ]
        );
        assert_eq!(place_points(&[10, 8], 2), 8);
        assert_eq!(place_points(&[10, 8], 3), 0);
        assert_eq!(place_points(&[10, 8], 0), 0);
    }

    #[test]
    fn a_class_mask_has_its_classes_and_its_first() {
        let mask = ClassMask::of(&[3, 1]);
        assert!(mask.has(1) && mask.has(3) && !mask.has(0) && !mask.has(4));
        assert_eq!(mask.first(), 1);
        assert_eq!(ClassMask::CHAMPIONSHIP.first(), 1);
        assert!(ClassMask::ALL.has(0));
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
    fn modifiers_may_be_any_figure_and_the_durability_any_but_none() {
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
                    brakes,
                    durability: MODIFIER_NEUTRAL
                }
            );
        }
        assert!(boosts_of(&modifiers()).unwrap().is_neutral());
        for durability in [DURABILITY_MIN, 250, 1100, u16::MAX] {
            let boosts = boosts_of(&Modifiers {
                durability,
                ..modifiers()
            })
            .unwrap();
            assert_eq!(boosts.durability, durability);
            assert!(!boosts.is_neutral());
        }
        // A car that stands nothing at all is refused: the gauges' rise is divided by it.
        let why = boosts_of(&Modifiers {
            durability: 0,
            ..modifiers()
        })
        .unwrap_err();
        assert!(
            why.contains("durability modifier of 0") && why.contains("1 to 65535"),
            "{why}"
        );
    }

    #[test]
    fn a_durability_alone_puts_a_race_out_of_the_records() {
        let race = |durability: u16| RaceSetup {
            token: 0,
            cars: vec![CarSetup {
                setup: SetupValues::default(),
                boosts: Boosts {
                    durability,
                    ..Boosts::NEUTRAL
                },
                start: Vec::new(),
            }],
            field: None,
            rally: None,
            time_trial: false,
            conditions: Conditions::default(),
            made: None,
            series: None,
        };
        assert!(race(MODIFIER_NEUTRAL).is_plain());
        assert!(!race(MODIFIER_NEUTRAL).play_record(None).changes_play());
        for durability in [1, 999, 1001, u16::MAX] {
            assert!(!race(durability).is_plain());
            assert!(race(durability).play_record(None).changes_play());
        }
    }

    #[test]
    fn a_programs_look_keeps_a_race_out_of_the_records_and_a_rally_files_does_not() {
        let plain = RaceSetup {
            token: 0,
            cars: Vec::new(),
            field: None,
            rally: None,
            time_trial: false,
            conditions: Conditions::default(),
            made: None,
            series: None,
        };
        // The game's own race, with or without a look its rally's file gives the stage: counted.
        assert!(!kept_out_of_records(None));
        // A program's race the menus could have started: counted.
        assert!(!kept_out_of_records(Some(&plain)));
        // A program's race in a look or a rain of its own: kept out.
        let mut night = plain.clone();
        night.conditions.look = Some(Look::OfStage(31));
        assert!(kept_out_of_records(Some(&night)));
        let mut wet = plain;
        wet.conditions.fall = Some(FallRecord {
            kind: FallKind::Rain,
            amount: 150,
        });
        assert!(kept_out_of_records(Some(&wet)));
    }

    #[test]
    fn a_look_or_a_fall_puts_a_race_out_of_the_records_and_into_its_replays_record() {
        let plain = RaceSetup {
            token: 0,
            cars: vec![CarSetup {
                setup: SetupValues::default(),
                boosts: Boosts::NEUTRAL,
                start: Vec::new(),
            }],
            field: None,
            rally: None,
            time_trial: true,
            conditions: Conditions::default(),
            made: None,
            series: None,
        };
        assert!(plain.is_plain() && !plain.conditions.is_given());
        let rain = FallRecord {
            kind: FallKind::Rain,
            amount: 0,
        };
        let mut wet = plain.clone();
        wet.conditions.fall = Some(rain);
        assert!(!wet.is_plain());
        let record = wet.play_record(None);
        assert_eq!((&record.look, record.fall), (&None, Some(rain)));
        assert!(record.changes_play());
        let mut dusk = plain.clone();
        dusk.conditions.look = Some(Look::OfStage(45));
        assert!(!dusk.is_plain());
        let record = dusk.play_record(Some(LookRecord::OfStage(45)));
        assert_eq!(record.look, Some(LookRecord::OfStage(45)));
        assert!(record.changes_play());
        // The engine's fall is the amount all along the course, of its kind.
        let snow = FallRecord {
            kind: FallKind::Snow,
            amount: 200,
        };
        let fall = snow.engine_fall();
        assert_eq!((fall.range, fall.snow), ([200, 200], true));
        assert!(!rain.engine_fall().snow);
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
            course: None,
        };
        let rally = made_rally(
            "Probe",
            &own(),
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
        let refused =
            |stages: &[(u32, bool)]| made_rally("P", &own(), &made(stages), &[]).unwrap_err();
        assert!(refused(&[(41, false), (47, false)]).contains("the stage 47 is not there"));
        assert!(refused(&[(FIRST_MOD_STAGE_PLACE, false)]).contains("is not there"));
        assert!(refused(&[]).contains("one to 6"));
        assert!(refused(&[(41, false); 7]).contains("one to 6"));
    }

    /// The mod of the program that asks for the races of these tests.
    fn own() -> ModId {
        ModId::new("probe").unwrap()
    }

    #[test]
    fn a_course_program_is_a_course_builder_of_a_mod_or_of_the_programs_own() {
        let builder = |program: &str| course_builder_of(program, &own());
        assert_eq!(
            builder("roads:course_builder"),
            Ok(ModId::new("roads").unwrap())
        );
        assert_eq!(builder("course_builder"), Ok(own()));
        let why = builder("roads:interface").unwrap_err();
        assert!(
            why.contains("only a course builder builds a course"),
            "{why}"
        );
        let why = builder("roads:paver").unwrap_err();
        assert!(why.contains("\"paver\" is no kind of program"), "{why}");
        let why = builder("Roads!:course_builder").unwrap_err();
        assert!(why.contains("the mod's id"), "{why}");
        assert!(builder("").is_err());
    }

    #[test]
    fn a_course_made_for_the_race_is_the_one_drive_its_builder_makes_of_the_stages() {
        use crate::mods::rally::{Arg, CourseRules, Direction, MOST_COURSE_STAGES};
        let made = |stages: usize, program: &str| MadeRally {
            stages: (0..stages).map(|n| StageRef::new(41, n % 2 == 1)).collect(),
            table: 0,
            course: Some(MadeCourse {
                program: program.into(),
                args: vec![("steps".into(), 4), ("seed".into(), -7)],
            }),
        };
        let rally = made_rally("Probe", &own(), &made(8, "roads:course_builder"), &[]).unwrap();
        // One drive: the menus show one stage, which is the course of all eight.
        assert_eq!(rally.menu_stages(), 1);
        let drive = rally.drive(0).unwrap();
        assert_eq!(drive.stages.len(), 8);
        assert_eq!(drive.stages[1].direction, Direction::Reverse);
        assert!(!drive.follows_set && !rally.follows_set() && rally.drive(1).is_none());
        let course = drive.course;
        assert_eq!(course.mod_id, ModId::new("roads").unwrap());
        assert_eq!(course.kind, Kind::CourseBuilder);
        assert_eq!(
            course.args,
            [
                ("steps".to_owned(), Arg::Fixed(4)),
                ("seed".to_owned(), Arg::Fixed(-7))
            ]
        );
        // The rules of a rally file that sets none, and no hand work.
        assert_eq!(course.rules, CourseRules::default());
        assert_eq!(course.document, None);
        // The kind alone is the program's own mod's builder; one stage is a course, and so are
        // as many as a course is built from, but no more.
        let one = made_rally("Probe", &own(), &made(1, "course_builder"), &[]).unwrap();
        assert_eq!(one.course.unwrap().mod_id, own());
        assert!(
            made_rally(
                "P",
                &own(),
                &made(MOST_COURSE_STAGES, "course_builder"),
                &[]
            )
            .is_ok()
        );
        let why = made_rally(
            "P",
            &own(),
            &made(MOST_COURSE_STAGES + 1, "course_builder"),
            &[],
        )
        .unwrap_err();
        assert!(why.contains("a course is built from one to 64"), "{why}");
        let why = made_rally("P", &own(), &made(2, "roads:interface"), &[]).unwrap_err();
        assert!(why.contains("only a course builder"), "{why}");
    }

    #[test]
    fn a_made_rally_keeps_a_race_out_of_the_records() {
        let race = |made: Option<MadeRally>| RaceSetup {
            token: 0,
            cars: Vec::new(),
            field: None,
            rally: None,
            time_trial: true,
            conditions: Conditions::default(),
            made,
            series: None,
        };
        assert!(race(None).is_plain());
        assert!(
            !race(Some(MadeRally {
                stages: vec![StageRef::new(41, false)],
                table: 0,
                course: None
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
            conditions: Conditions::default(),
            made: None,
            series: None,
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
                    durability: 2500,
                },
                Boosts::NEUTRAL,
            ],
            look: None,
            fall: None,
        };
        assert!(record.changes_play());
        assert!(
            !PlayRecord {
                boosts: vec![Boosts::NEUTRAL],
                look: None,
                fall: None,
            }
            .changes_play()
        );
        let bytes = record.to_bytes();
        // The layout: version 2, two cars of four boosts, no look (one byte), no fall (three).
        let mut laid_out = Vec::new();
        for word in [2u32, 2] {
            laid_out.extend(word.to_le_bytes());
        }
        for boost in [1100u16, 900, 1000, 2500, 1000, 1000, 1000, 1000] {
            laid_out.extend(boost.to_le_bytes());
        }
        laid_out.extend([0, 0, 0, 0]);
        assert_eq!(bytes, laid_out);
        assert_eq!(PlayRecord::from_bytes(&bytes), Ok(record));
        let cut = PlayRecord::from_bytes(&bytes[..bytes.len() - 1]).unwrap_err();
        assert!(cut.contains("cut short"), "{cut}");
        let mut longer = bytes.clone();
        longer.push(0);
        let why = PlayRecord::from_bytes(&longer).unwrap_err();
        assert!(why.contains("1 bytes too many"), "{why}");
        // A version this game does not know is refused by its number.
        let mut other_version = bytes.clone();
        other_version[0] = 3;
        let why = PlayRecord::from_bytes(&other_version).unwrap_err();
        assert!(
            why.contains("version 3") && why.contains("versions 1 and 2"),
            "{why}"
        );
        // A boost at the top of the range is a boost, not a damaged record.
        let mut wild = bytes.clone();
        wild[8] = 0xFF;
        wild[9] = 0xFF;
        assert_eq!(
            PlayRecord::from_bytes(&wild).map(|r| r.boosts[0].power),
            Ok(u16::MAX)
        );
        // A durability of none is no car's.
        let mut fragile = bytes.clone();
        fragile[14] = 0;
        fragile[15] = 0;
        let why = PlayRecord::from_bytes(&fragile).unwrap_err();
        assert!(why.contains("durability modifier of 0"), "{why}");
        let mut many = bytes;
        many[4] = 200;
        assert!(
            PlayRecord::from_bytes(&many)
                .unwrap_err()
                .contains("200 cars")
        );
    }

    #[test]
    fn the_play_records_first_version_is_read_with_the_cars_own_durability() {
        // Version 1 as it was written: the version, the cars, three boosts a car.
        let mut old = Vec::new();
        for word in [1u32, 2] {
            old.extend(word.to_le_bytes());
        }
        for boost in [1100u16, 900, 1000, 0, u16::MAX, 1] {
            old.extend(boost.to_le_bytes());
        }
        let record = PlayRecord::from_bytes(&old).unwrap();
        assert_eq!(
            record.boosts,
            [
                Boosts {
                    power: 1100,
                    grip: 900,
                    brakes: 1000,
                    durability: MODIFIER_NEUTRAL,
                },
                Boosts {
                    power: 0,
                    grip: u16::MAX,
                    brakes: 1,
                    durability: MODIFIER_NEUTRAL,
                },
            ]
        );
        assert_eq!((record.look, record.fall), (None, None));
        // It has no look and no fall after its cars: bytes there are too many, bytes short of
        // its cars cut it.
        let mut longer = old.clone();
        longer.extend([0, 0, 0, 0]);
        assert!(
            PlayRecord::from_bytes(&longer)
                .unwrap_err()
                .contains("too many")
        );
        assert!(
            PlayRecord::from_bytes(&old[..old.len() - 2])
                .unwrap_err()
                .contains("cut short")
        );
    }

    #[test]
    fn the_play_record_keeps_a_look_and_a_fall_and_refuses_kinds_it_does_not_know() {
        let cars = vec![Boosts::NEUTRAL];
        for (look, fall) in [
            (Some(LookRecord::OfStage(41)), None),
            (
                Some(LookRecord::File {
                    mod_id: "race_probe".into(),
                    path: "programs/dusk.look".into(),
                    hash: 0x0123_4567_89AB_CDEF,
                }),
                Some(FallRecord {
                    kind: FallKind::Snow,
                    amount: 200,
                }),
            ),
            (
                None,
                Some(FallRecord {
                    kind: FallKind::Rain,
                    amount: 0,
                }),
            ),
        ] {
            let record = PlayRecord {
                boosts: cars.clone(),
                look,
                fall,
            };
            // Either alone changes the play (the fall changes the wheels' grip).
            assert!(record.changes_play());
            assert_eq!(PlayRecord::from_bytes(&record.to_bytes()), Ok(record));
        }
        // A stage's look: its kind, then the stage's number; the fall's three bytes last.
        let of_stage = PlayRecord {
            boosts: cars.clone(),
            look: Some(LookRecord::OfStage(0x0102)),
            fall: Some(FallRecord {
                kind: FallKind::Snow,
                amount: 9,
            }),
        }
        .to_bytes();
        assert_eq!(&of_stage[16..], &[1, 2, 1, 0, 0, 1, 1, 9]);
        // A file's look: the mod's id and the path counted, then the fingerprint.
        let of_file = PlayRecord {
            boosts: cars.clone(),
            look: Some(LookRecord::File {
                mod_id: "ab".into(),
                path: "c".into(),
                hash: 0x0807_0605_0403_0201,
            }),
            fall: None,
        }
        .to_bytes();
        assert_eq!(
            &of_file[16..],
            &[
                2, 2, 0, b'a', b'b', 1, 0, b'c', 1, 2, 3, 4, 5, 6, 7, 8, 0, 0, 0
            ]
        );
        let plain = PlayRecord {
            boosts: cars,
            look: None,
            fall: None,
        }
        .to_bytes();
        let look_at = plain.len() - 4;
        let mut unknown_look = plain.clone();
        unknown_look[look_at] = 3;
        let why = PlayRecord::from_bytes(&unknown_look).unwrap_err();
        assert!(why.contains("look of kind 3"), "{why}");
        for fall in [[1, 2, 0], [2, 0, 0], [0, 1, 0], [0, 0, 5]] {
            let mut unknown_fall = plain.clone();
            unknown_fall[look_at + 1..].copy_from_slice(&fall);
            let why = PlayRecord::from_bytes(&unknown_fall).unwrap_err();
            assert!(why.contains("rain or snow"), "{why}");
        }
    }

    #[test]
    fn a_kept_state_goes_on_only_with_its_players_raced_the_same_way() {
        use crate::menu::event::EventKind;
        assert_eq!(
            resume_problem(1, EventKind::ChampionshipOne, 1, false),
            None
        );
        assert_eq!(
            resume_problem(3, EventKind::ChampionshipThree, 3, false),
            None
        );
        assert_eq!(
            resume_problem(4, EventKind::ChampionshipSplit, 4, true),
            None
        );
        assert!(
            resume_problem(2, EventKind::ChampionshipTwo, 3, false)
                .unwrap()
                .contains("with 2 players")
        );
        assert!(
            resume_problem(2, EventKind::ChampionshipSplit, 2, false)
                .unwrap()
                .contains("on one split screen, and the series is started with them taking turns")
        );
        assert!(resume_problem(4, EventKind::ChampionshipFour, 4, true).is_some());
    }
}
