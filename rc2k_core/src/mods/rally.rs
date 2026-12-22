//! A rally a mod adds, made of stages the game already has: `rallies/<id>.toml` in the mod.
//!
//! ```toml
//! name = "Grand Tour"          # what the stage choice shows
//!
//! [[stage]]                    # one to six, in the order they are driven
//! course = 41                  # the stage's number in the game's files (level41)
//! direction = "forward"        # or "reverse"; forward when left out (`reversed = true` says the same)
//!
//! [[stage]]
//! stage = "flat"               # or a stage a mod adds: its own (`stages/flat/`) or `mod:flat`
//!
//! [[stage]]
//! course = 63
//! look = 51                    # optional: run in another stage's look (a stage of the game, by number)
//! rain = 120                   # optional: rain all along the stage, 0 to 255 (or `snow`, not both)
//!
//! [[stage]]
//! course = 22
//! look = "programs/night.look" # or a look file of the mod's `programs/` folder
//! ```
//!
//! A stage's `look`, `rain` and `snow` are what a program's race is given with
//! `rc2k_program::action::Environment` (`Stage::conditions`, the same `Conditions` a program's race
//! carries): the look's light, fog, sun and lamps in place of the stage's own, the rain or snow the
//! same all along the stage. They change how the stage looks and sounds, not how the car drives;
//! they are the rally's own, so a race given them counts in the rally's records
//! (`programs::race_setup::kept_out_of_records`), and its replay keeps them.
//!
//! A rally of drives has six `[[drive]]`s in place of the stages: each is a stage of the rally whose
//! course a program builds from six of the game's stages, which go the way the stage set says
//! (forwards in the simulation, backwards in the arcade). The file lists the drives once, in the
//! order the simulation drives them; the second stage group and the arcade show them in the reverse
//! order, as the game's own lists go through its rallies, and a drive keeps its records wherever
//! it is listed:
//!
//! ```toml
//! [[drive]]
//! name = "Isle of Man"                  # optional: what the stage choice calls it
//! description = "..."                   # optional: what the stage page says of it
//! [drive.course]                        # as a rally's `[course]` below
//! program = "joined:course_builder"
//! [[drive.stage]]                       # 2 to 64, in the order driven
//! course = 21
//! reversed = true                       # optional: this stage goes backwards in the listed way
//! [drive.arcade]                        # optional: the drive's arcade level over the rally's
//! clock = 0.84
//! ```
//!
//! A rally's `[arcade]` (`ArcadeLevel`) sets its arcade level's rivals and the share of the game's
//! clock it gives; a drive's `[drive.arcade]` sets the drive's level, each key over the rally's.
//!
//! A rally may name a course program (`[course]`): the rally's race then asks that program for
//! the course, built from the six stages, and drives it in place of the stages' own files.
//!
//! ```toml
//! [course]
//! program = "joined:course_builder"   # `<mod>:<kind>`: a program of a mod in force
//! [course.args]                       # the numbers (or switches, or "@setting"s) the program is given, if it has any
//! steps = 4
//! [course.rules]                      # how the race plays on such a course; each rule is fixed here
//! damage = "@damage"                  # or bound to a setting of the mod (`@id`)
//! tyres = true
//! ```
//!
//! The rules of a course of several stages: `damage` is `"stage"` (the car's wear over the whole
//! course is what a stage's would be: each step counts at the part one stage is of the course;
//! the default), `"third"` or `"half"` (each step counts at that part of a stage's) or `"full"`
//! (as a stage's own); `tyres` is whether the car's tyres change for each
//! stage entered, to the kind the game's automatic set-up has for it (off by default). A rule
//! bound to a setting reads the player's choice when the race is chosen: `damage` needs a
//! choice setting whose choices are among `stage`, `third`, `half` and `full`, `tyres` a switch.
//!
//! The stage's own texts, map and pictures are the original stage's (a mod's stage has the ones
//! of its base stage, `super::stage`). The file is one of the
//! mod's data files, so it is part of the mod's fingerprint: a replay or a saved game made in
//! the rally is played back only with the same rally.

use super::id::{ContentId, ModId};
use super::setting_def::{Def, Kind as SettingKind, Value};
use crate::programs::race_setup::{Conditions, FallRecord};
use rc2k_program::action::{FallKind, Look};
use rc2k_program::kind::Kind;
use serde::Deserialize;
use std::collections::BTreeMap;

/// The stages of a rally of the game's, and the most a rally of a mod has (the menus, the tables
/// of times and the arcade have room for six).
pub const STAGES: usize = 6;
/// The fewest stages a rally of a mod's own stages has (`stage_count_problem`).
pub const LEAST_STAGES: usize = 1;
/// The stages the menus show of a rally that names a course program: the course is one drive
/// (the rally's `[[stage]]`s are what the program builds it from), a single stage of its level.
pub const COURSE_STAGES: usize = 1;
/// The fewest and the most stages a course a program builds is made of (a one-drive rally's
/// `[[stage]]`s, a drive's): the builder's inputs and the places of a route have room for this many.
pub const LEAST_COURSE_STAGES: usize = 2;
pub const MOST_COURSE_STAGES: usize = 64;
/// Why `count` is not the number of stages a rally of a mod's own stages (no course program, no
/// drives) may have, in words; none when it is `LEAST_STAGES` to `STAGES`. The one rule of how long
/// such a rally is: the reader, the stage editor's rally window and the menus all follow it.
pub fn stage_count_problem(count: usize) -> Option<String> {
    (!(LEAST_STAGES..=STAGES).contains(&count))
        .then(|| format!("a rally has {LEAST_STAGES} to {STAGES} stages; this one has {count}"))
}

/// The longest name (what the stage choice's title has room for), in characters.
pub const MOST_NAME_LEN: usize = 28;
/// The longest description of a rally of one drive, in characters (what the stage page has room
/// for, a little over).
pub const MOST_DESCRIPTION_LEN: usize = 400;
/// The folder, in a mod, whose files are rallies.
pub const FOLDER: &str = "rallies/";
/// The ending of a rally file.
pub const ENDING: &str = ".toml";

/// The course numbers of the game's 36 stages, in the order of its stage table (a stage's place
/// here is its track number).
pub const COURSES: [u32; 36] = [
    41, 42, 43, 44, 45, 46, 61, 62, 63, 64, 65, 66, 31, 32, 33, 34, 35, 36, 71, 72, 73, 74, 75, 76,
    51, 52, 53, 54, 55, 56, 21, 22, 23, 24, 25, 26,
];

/// The track (the place in the game's stage table) of a course number.
pub fn track_of_course(course: u32) -> Option<u32> {
    COURSES.iter().position(|&c| c == course).map(|n| n as u32)
}

/// The three letters the file names of each rally's route maps begin with, by rally (a tens digit
/// of the courses in `COURSES` order).
const MAP_RALLIES: [&str; 6] = ["vrw", "pir", "sc", "jc", "ul", "mnx"];

/// The game's file of the route map of the stage of course number `course`, as the files are keyed
/// (`files/g/graphics/screens/maps/vrw_001.png`); none for a number that is no stage's.
pub fn stage_map_file(course: u32) -> Option<String> {
    let track = track_of_course(course)? as usize;
    Some(format!(
        "files/g/graphics/screens/maps/{}_{:03}.png",
        MAP_RALLIES[track / 6],
        track % 6 + 1
    ))
}

/// Which way a stage is driven.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Forward,
    Reverse,
}

impl Direction {
    /// The other way.
    pub fn opposite(self) -> Direction {
        match self {
            Direction::Forward => Direction::Reverse,
            Direction::Reverse => Direction::Forward,
        }
    }

    /// The stage group (the stage choice's set) the game drives that way: 0 forward, 1 reverse.
    pub fn group(self) -> u32 {
        match self {
            Direction::Forward => 0,
            Direction::Reverse => 1,
        }
    }
}

/// The way (0 forward, 1 reverse) a stage listed as `direction` is driven in stage group `group`:
/// as listed in the first stage set (even groups), the other way in the second (odd groups, and
/// so the arcade).
pub fn direction_in_group(direction: Direction, group: u32) -> u32 {
    direction.group() ^ (group & 1)
}

/// Which stage a rally's stage is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    /// One of the game's 36.
    Game {
        course: u32,
        /// The place in the game's stage table (`track_of_course`).
        track: u32,
    },
    /// A stage a mod adds (`super::stage`): which one is known when the mods are put together.
    Mod(ContentId),
}

/// One stage of a rally.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stage {
    pub place: Place,
    pub direction: Direction,
    /// The look and the rain or snow the stage is run in, in place of its own (`look`, `rain`,
    /// `snow`); none given: its own.
    pub conditions: Conditions,
}

impl Stage {
    /// The stage `place`, driven `direction`, in its own look.
    pub fn new(place: Place, direction: Direction) -> Stage {
        Stage {
            place,
            direction,
            conditions: Conditions::default(),
        }
    }
}

/// The most arguments a course program is given, and the longest name one has.
pub const MOST_ARGS: usize = 16;
pub const MOST_ARG_NAME: usize = 64;

/// How the car wears over a course of several stages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Damage {
    /// The wear of the whole course is what a stage's is.
    AsStage,
    /// Every step wears at a third of what it does in a stage.
    Third,
    /// Every step wears at a half of what it does in a stage.
    Half,
    /// Every step wears as it does in a stage.
    Full,
}

impl Damage {
    /// The choice ids of a setting that gives the rule.
    pub const STAGE_CHOICE: &'static str = "stage";
    pub const THIRD_CHOICE: &'static str = "third";
    pub const HALF_CHOICE: &'static str = "half";
    pub const FULL_CHOICE: &'static str = "full";

    fn from_choice(id: &str) -> Option<Damage> {
        match id {
            Self::STAGE_CHOICE => Some(Damage::AsStage),
            Self::THIRD_CHOICE => Some(Damage::Third),
            Self::HALF_CHOICE => Some(Damage::Half),
            Self::FULL_CHOICE => Some(Damage::Full),
            _ => None,
        }
    }
}

/// A rule fixed by the rally or read from a setting of the mod (`@id`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Rule<T> {
    Fixed(T),
    Setting(String),
}

/// The rules of a course of several stages (see the module's header).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CourseRules {
    pub damage: Rule<Damage>,
    pub tyres: Rule<bool>,
}

impl Default for CourseRules {
    fn default() -> Self {
        CourseRules {
            damage: Rule::Fixed(Damage::AsStage),
            tyres: Rule::Fixed(false),
        }
    }
}

/// The rules in force: the settings read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResolvedRules {
    pub damage: Damage,
    pub tyres: bool,
}

impl CourseRules {
    /// The ids of the settings the rules read.
    pub fn bound_settings(&self) -> impl Iterator<Item = &str> {
        self.bound()
            .into_iter()
            .filter_map(|(_, id)| id.map(String::as_str))
    }

    /// The settings the rules are bound to, by the rules' names.
    fn bound(&self) -> [(&'static str, Option<&String>); 2] {
        [
            ("damage", self.damage.setting()),
            ("tyres", self.tyres.setting()),
        ]
    }

    /// Checks the settings the rules are bound to against the mod's. Refused, in words: a
    /// setting the mod does not declare, or one of the wrong kind.
    pub fn check_settings(&self, defs: &[Def]) -> Result<(), String> {
        for (rule, id) in self.bound() {
            let Some(id) = id else {
                continue;
            };
            let def = defs.iter().find(|d| d.id == *id).ok_or_else(|| {
                format!("`course.rules.{rule}` is bound to `@{id}`, which the mod does not declare")
            })?;
            let fits = match (rule, &def.kind) {
                ("tyres", SettingKind::Switch) => true,
                ("damage", SettingKind::Choice(choices)) => choices
                    .iter()
                    .all(|(c, _)| Damage::from_choice(c).is_some()),
                _ => false,
            };
            if !fits {
                let wanted = if rule == "tyres" {
                    "a switch"
                } else {
                    "a choice whose choices are among `stage`, `third`, `half` and `full`"
                };
                return Err(format!(
                    "`course.rules.{rule}` is bound to `@{id}`, which is not {wanted}"
                ));
            }
        }
        Ok(())
    }

    /// The rules with the settings' values (`value_of` gives a setting's value). Refused, in
    /// words: a bound setting that has no value of the right kind (`check_settings` says it
    /// cannot happen for a mod that was checked).
    pub fn resolve<'a>(
        &self,
        value_of: impl Fn(&str) -> Option<&'a Value>,
    ) -> Result<ResolvedRules, String> {
        let damage = match &self.damage {
            Rule::Fixed(damage) => *damage,
            Rule::Setting(id) => match value_of(id) {
                Some(Value::Choice(choice)) => Damage::from_choice(choice)
                    .ok_or_else(|| format!("the setting `{id}` has the value `{choice}`"))?,
                _ => return Err(format!("the setting `{id}` has no choice")),
            },
        };
        let tyres = match &self.tyres {
            Rule::Fixed(on) => *on,
            Rule::Setting(id) => match value_of(id) {
                Some(Value::Switch(on)) => *on,
                _ => return Err(format!("the setting `{id}` has no switch")),
            },
        };
        Ok(ResolvedRules { damage, tyres })
    }
}

impl<T> Rule<T> {
    fn setting(&self) -> Option<&String> {
        match self {
            Rule::Setting(id) => Some(id),
            Rule::Fixed(_) => None,
        }
    }
}

/// An argument of a course program as the rally's file gives it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Arg {
    /// A number, or a switch as 0 or 1.
    Fixed(i64),
    /// `"@id"`: the value of a setting of the rally's mod when the course is chosen.
    Setting {
        id: String,
        /// For a setting that is a choice, the ids of its choices in their order (the argument
        /// is the number of the chosen one, from 0); filled when the rally is checked against
        /// its mod's settings (`CourseProgram::bind_args`).
        choices: Vec<String>,
    },
}

/// A course program a rally names, and what it is given beside the stages.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CourseProgram {
    /// The mod whose program it is.
    pub mod_id: ModId,
    /// The kind of program (only a course builder builds a course).
    pub kind: Kind,
    /// The arguments, by name.
    pub args: Vec<(String, Arg)>,
    /// The rules of play on the course.
    pub rules: CourseRules,
    /// The name the program keeps this course's hand work under (a base name; the way is added by
    /// `super::drive_documents`), when the file gives one. None: a name made of the mod, the rally
    /// and the drive.
    pub document: Option<String>,
}

impl CourseProgram {
    /// The ids of the settings the course reads: its rules' and its arguments'.
    pub fn bound_settings(&self) -> impl Iterator<Item = &str> {
        let args = self.args.iter().filter_map(|(_, arg)| match arg {
            Arg::Setting { id, .. } => Some(id.as_str()),
            Arg::Fixed(_) => None,
        });
        self.rules.bound_settings().chain(args)
    }

    /// Checks the settings the arguments are bound to against the mod's, and keeps what reading
    /// them needs (a choice's ids). Refused, in words: a setting the mod does not declare.
    pub fn bind_args(&mut self, defs: &[Def]) -> Result<(), String> {
        for (name, arg) in &mut self.args {
            let Arg::Setting { id, choices } = arg else {
                continue;
            };
            let def = defs.iter().find(|d| d.id == *id).ok_or_else(|| {
                format!("`course.args.{name}` is bound to `@{id}`, which the mod does not declare")
            })?;
            *choices = match &def.kind {
                SettingKind::Choice(of) => of.iter().map(|(id, _)| id.clone()).collect(),
                SettingKind::Switch | SettingKind::Slider { .. } => Vec::new(),
            };
        }
        Ok(())
    }

    /// The arguments as the program is given them: a bound one is its setting's value now
    /// (`value_of`): a switch 0 or 1, a slider its number, a choice the number of the chosen one
    /// from 0. These are the numbers a replay and the kept build hold. Refused, in words: a bound
    /// setting that has no value (`bind_args` says it cannot happen for a mod that was checked).
    pub fn resolve_args<'a>(
        &self,
        value_of: impl Fn(&str) -> Option<&'a Value>,
    ) -> Result<Vec<(String, i64)>, String> {
        self.args
            .iter()
            .map(|(name, arg)| {
                let number = match arg {
                    Arg::Fixed(number) => *number,
                    Arg::Setting { id, choices } => match value_of(id) {
                        Some(Value::Switch(on)) => i64::from(*on),
                        Some(Value::Number(number)) => *number,
                        Some(Value::Choice(chosen)) => choices
                            .iter()
                            .position(|choice| choice == chosen)
                            .map(|at| at as i64)
                            .ok_or_else(|| {
                                format!("the setting `{id}` has the value `{chosen}`")
                            })?,
                        None => return Err(format!("the setting `{id}` has no value")),
                    },
                };
                Ok((name.clone(), number))
            })
            .collect()
    }
}

/// One stage of a rally of drives: a course a program builds from six of the game's stages, which go
/// the way the stage set the rally is driven in says (forwards in the simulation, backwards in the
/// arcade).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Drive {
    /// What the stage choice calls the stage (none: the name of its first stage of the game).
    pub name: Option<String>,
    /// What the stage page says of the drive (none: a line naming its stages).
    pub description: Option<String>,
    pub course: CourseProgram,
    /// The stages the course is built from, in the order driven: `LEAST_COURSE_STAGES` to
    /// `MOST_COURSE_STAGES`. Each stage's `direction` is the way it goes when the stage set is
    /// the simulation's; the arcade's set turns every stage the other way.
    pub stages: Vec<Stage>,
    /// What the drive sets of its arcade level, over what the rally sets (`ArcadeLevel::over`).
    pub arcade: ArcadeLevel,
}

/// The fewest rivals an arcade level of a rally may have: the arcade keeps two rivals on the road
/// near the player, the two starts before the player's at the start, and moves a third up as the
/// player passes; with fewer the start before the first would be asked for.
pub const LEAST_ARCADE_RIVALS: u32 = 3;
/// The most rivals an arcade level of a rally may have (the arcade's tables hold 89 cars).
pub const MOST_ARCADE_RIVALS: u32 = 89;
/// The shares of its pace a computer driver of the arcade may start with, in thousandths (the game's
/// own levels run from 0.6 to 1.0).
pub const ARCADE_PACE: std::ops::RangeInclusive<u32> = 600..=1000;
/// The shares of the game's arcade clock a level may give, in thousandths: from a quarter of its
/// seconds to twice them.
pub const ARCADE_CLOCK: std::ops::RangeInclusive<u32> = 250..=2000;
/// A share of 1 in thousandths: the game's own clock.
const WHOLE: u32 = 1000;

/// What a rally of a mod, or one drive of a rally of drives, sets of its arcade level (`[arcade]`
/// of the rally's file, `[drive.arcade]` of a drive's): its rivals and its clock. What it leaves out
/// is the game's arcade level of the rally its first stage is in, and the game's clock.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ArcadeLevel {
    /// How many computer drivers the level has (1 to `MOST_ARCADE_RIVALS`).
    pub rivals: Option<u32>,
    /// The pace share, in thousandths, of the computer driver on the first start place and of
    /// the one on the last (each `ARCADE_PACE`, the first not below the last): the others between.
    /// The drivers' strength: 1000 is a driver who drives the stage as fast as the game lets one.
    pub pace: Option<(u32, u32)>,
    /// The share, in thousandths (`ARCADE_CLOCK`), of the seconds the game's clock gives at the
    /// start and at each split: what the level's races are given instead.
    pub clock: Option<u32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawArcade {
    rivals: Option<u32>,
    pace_first: Option<f64>,
    pace_last: Option<f64>,
    clock: Option<f64>,
}

/// `v` in thousandths, when it is within `range`; the refusal names `arcade.<name>` and says what
/// the number is (`what`).
fn thousandths(
    name: &str,
    what: &str,
    v: f64,
    range: &std::ops::RangeInclusive<u32>,
) -> Result<u32, String> {
    let m = (v * 1000.0).round();
    if !m.is_finite() || m < 0.0 || !range.contains(&(m as u32)) {
        return Err(format!(
            "`arcade.{name}` is {v}: {what} is {} to {}",
            f64::from(*range.start()) / 1000.0,
            f64::from(*range.end()) / 1000.0
        ));
    }
    Ok(m as u32)
}

/// A share in thousandths as a rally's file writes it.
fn share_text(m: u32) -> String {
    format!("{}", f64::from(m) / 1000.0)
}

impl ArcadeLevel {
    fn of(raw: Option<&RawArcade>) -> Result<ArcadeLevel, String> {
        let Some(raw) = raw else {
            return Ok(ArcadeLevel::default());
        };
        if let Some(n) = raw.rivals
            && !(LEAST_ARCADE_RIVALS..=MOST_ARCADE_RIVALS).contains(&n)
        {
            return Err(format!(
                "`arcade.rivals` is {n}: a level has {LEAST_ARCADE_RIVALS} to {MOST_ARCADE_RIVALS} rivals"
            ));
        }
        let permille = |name: &str, v: f64| thousandths(name, "a pace share", v, &ARCADE_PACE);
        let pace = match (raw.pace_first, raw.pace_last) {
            (None, None) => None,
            (Some(first), Some(last)) => {
                let (first, last) = (permille("pace_first", first)?, permille("pace_last", last)?);
                if last > first {
                    return Err(format!(
                        "`arcade.pace_last` ({}) is above `arcade.pace_first` ({}): the first on the grid is the strongest",
                        f64::from(last) / 1000.0,
                        f64::from(first) / 1000.0
                    ));
                }
                Some((first, last))
            }
            _ => {
                return Err(
                    "`arcade.pace_first` and `arcade.pace_last` come together (the drivers between them follow)"
                        .into(),
                );
            }
        };
        let clock = raw
            .clock
            .map(|v| thousandths("clock", "a share of the clock", v, &ARCADE_CLOCK))
            .transpose()?;
        Ok(ArcadeLevel {
            rivals: raw.rivals,
            pace,
            clock,
        })
    }

    /// A drive's level: what the drive sets (`self`), and for what it leaves out what its rally
    /// sets (`rally`). The pace's two shares go together.
    pub fn over(self, rally: ArcadeLevel) -> ArcadeLevel {
        ArcadeLevel {
            rivals: self.rivals.or(rally.rivals),
            pace: self.pace.or(rally.pace),
            clock: self.clock.or(rally.clock),
        }
    }

    /// The seconds the level's clock gives, from the game's (`numbers`: the start time, then what
    /// each split gives): each scaled by the level's share and rounded, a number that gave time
    /// still giving at least a second. The game's own when the level sets no share.
    pub fn clock_numbers(&self, numbers: &[u32]) -> Vec<u32> {
        let Some(share) = self.clock.filter(|&share| share != WHOLE) else {
            return numbers.to_vec();
        };
        numbers
            .iter()
            .map(|&n| {
                if n == 0 {
                    return 0;
                }
                let scaled =
                    (u64::from(n) * u64::from(share) + u64::from(WHOLE / 2)) / u64::from(WHOLE);
                u32::try_from(scaled).unwrap_or(u32::MAX).max(1)
            })
            .collect()
    }

    /// The four fields of the editor (rivals, pace of the first, pace of the last, clock) as text:
    /// blank for what is not set.
    pub fn fields(&self) -> [String; 4] {
        [
            self.rivals.map_or_else(String::new, |n| n.to_string()),
            self.pace.map_or_else(String::new, |(f, _)| share_text(f)),
            self.pace.map_or_else(String::new, |(_, l)| share_text(l)),
            self.clock.map_or_else(String::new, share_text),
        ]
    }

    /// What the editor's four fields (see `fields`) set; the reason when they are not a level's.
    pub fn from_fields(fields: &[String; 4]) -> Result<ArcadeLevel, String> {
        let [rivals, first, last, clock] = fields.each_ref().map(|t| t.trim());
        let number = |name: &str, t: &str| -> Result<Option<f64>, String> {
            if t.is_empty() {
                return Ok(None);
            }
            t.parse::<f64>()
                .map(Some)
                .map_err(|_| format!("{name}: \"{t}\" is not a number"))
        };
        let rivals = match rivals {
            "" => None,
            t => Some(t.parse::<u32>().map_err(|_| {
                format!(
                    "Rivals: \"{t}\" is not a whole number ({LEAST_ARCADE_RIVALS} to {MOST_ARCADE_RIVALS})"
                )
            })?),
        };
        let raw = RawArcade {
            rivals,
            pace_first: number("Pace of the first", first)?,
            pace_last: number("Pace of the last", last)?,
            clock: number("Clock", clock)?,
        };
        ArcadeLevel::of(Some(&raw))
    }

    /// Whether nothing is set.
    pub fn is_default(&self) -> bool {
        *self == ArcadeLevel::default()
    }

    /// The `[arcade]` table as a rally's file holds it (empty when nothing is set).
    pub fn text(&self) -> String {
        if self.is_default() {
            return String::new();
        }
        let mut text = String::from("\n[arcade]\n");
        if let Some(n) = self.rivals {
            text.push_str(&format!("rivals = {n}\n"));
        }
        if let Some((first, last)) = self.pace {
            text.push_str(&format!(
                "pace_first = {}\npace_last = {}\n",
                share_text(first),
                share_text(last)
            ));
        }
        if let Some(clock) = self.clock {
            text.push_str(&format!("clock = {}\n", share_text(clock)));
        }
        text
    }
}

/// A rally, checked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rally {
    /// The file's name without its ending: the rally's name inside its mod.
    pub id: String,
    pub name: String,
    /// The stages the rally lists: its own (one to six), for a rally with a course program the stages that
    /// course is built from (`LEAST_COURSE_STAGES` to `MOST_COURSE_STAGES`), or for a rally of
    /// drives the first stage of each drive (the stage whose record, map and pictures the menus
    /// show for it).
    pub stages: Vec<Stage>,
    /// The program that builds the rally's course from its stages, when the rally names one: the
    /// rally is then one drive (see `menu_stages`).
    pub course: Option<CourseProgram>,
    /// What the stage choice says of the drive of a rally with a course program (none: a line
    /// naming its stages).
    pub description: Option<String>,
    /// The six drives of a rally of drives: each of the rally's six stages is a course a program
    /// builds. Empty for any other rally.
    pub drives: Vec<Drive>,
    /// What the rally sets of its arcade level (of each drive's, for a rally of drives, unless the
    /// drive sets it).
    pub arcade: ArcadeLevel,
}

/// What a stage of a rally is, when its course is one a program builds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DriveView<'a> {
    pub course: &'a CourseProgram,
    /// The stages the course is built from.
    pub stages: &'a [Stage],
    pub name: Option<&'a str>,
    pub description: Option<&'a str>,
    /// Whether the drive goes the way the stage set says (a rally of drives), not the way its
    /// stages' own `direction` says.
    pub follows_set: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawStage {
    course: Option<u32>,
    stage: Option<String>,
    direction: Option<String>,
    reversed: Option<bool>,
    look: Option<toml::Value>,
    rain: Option<i64>,
    snow: Option<i64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawCourse {
    program: String,
    document: Option<String>,
    #[serde(default)]
    args: BTreeMap<String, toml::Value>,
    #[serde(default)]
    rules: RawRules,
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawRules {
    damage: Option<String>,
    tyres: Option<toml::Value>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawDrive {
    name: Option<String>,
    description: Option<String>,
    course: RawCourse,
    #[serde(default)]
    stage: Vec<RawStage>,
    arcade: Option<RawArcade>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Raw {
    name: String,
    description: Option<String>,
    course: Option<RawCourse>,
    #[serde(default)]
    stage: Vec<RawStage>,
    #[serde(default)]
    drive: Vec<RawDrive>,
    arcade: Option<RawArcade>,
}

/// The setting a rule's `@id` names; none for a rule that is not bound.
fn bound_setting(text: &str, rule: &str) -> Result<Option<String>, String> {
    let Some(id) = text.strip_prefix('@') else {
        return Ok(None);
    };
    super::id::check_name(id)
        .map_err(|e| format!("`course.rules.{rule}` names the setting {id:?}: {e}"))?;
    Ok(Some(id.to_owned()))
}

/// The rules `[course.rules]` names. Refused, in words: a value that is none of the rule's.
fn course_rules(raw: &RawRules) -> Result<CourseRules, String> {
    let mut rules = CourseRules::default();
    if let Some(text) = &raw.damage {
        rules.damage = match bound_setting(text, "damage")? {
            Some(id) => Rule::Setting(id),
            None => Rule::Fixed(Damage::from_choice(text).ok_or_else(|| {
                format!("`course.rules.damage` {text:?} is none of \"stage\", \"third\", \"half\", \"full\" or `@setting`")
            })?),
        };
    }
    match &raw.tyres {
        None => {}
        Some(toml::Value::Boolean(on)) => rules.tyres = Rule::Fixed(*on),
        Some(toml::Value::String(text)) => {
            let id = bound_setting(text, "tyres")?.ok_or_else(|| {
                format!("`course.rules.tyres` {text:?} is neither true nor false nor `@setting`")
            })?;
            rules.tyres = Rule::Setting(id);
        }
        Some(_) => {
            return Err("`course.rules.tyres` is neither true nor false nor `@setting`".into());
        }
    }
    Ok(rules)
}

/// The course program `[course]` names. Refused, in words: a program that is not `<mod>:<kind>`,
/// a kind that builds no course, an argument whose name the program cannot be given.
fn course_program(raw: &RawCourse) -> Result<CourseProgram, String> {
    let (mod_text, kind_text) = raw
        .program
        .split_once(':')
        .ok_or_else(|| format!("`program` {:?} is not `<mod>:<kind>`", raw.program))?;
    let mod_id = ModId::new(mod_text)
        .map_err(|e| format!("`program` {:?}: the mod's name: {e}", raw.program))?;
    let kind = Kind::from_name(kind_text).ok_or_else(|| {
        format!(
            "`program` {:?}: {kind_text:?} is no kind of program",
            raw.program
        )
    })?;
    if kind != Kind::CourseBuilder {
        return Err(format!(
            "`program` {:?}: only a course builder builds a rally's course",
            raw.program
        ));
    }
    if raw.args.len() > MOST_ARGS {
        return Err(format!(
            "`course.args` has {} arguments, at most {MOST_ARGS}",
            raw.args.len()
        ));
    }
    let args = raw
        .args
        .iter()
        .map(|(name, value)| {
            if name.is_empty()
                || name.len() > MOST_ARG_NAME
                || !name
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
            {
                return Err(format!(
                    "`course.args` name {name:?} is not a short name of lower-case letters, digits and `_`"
                ));
            }
            let neither = || {
                format!(
                    "`course.args` {name:?} is neither a number nor a switch (true / false) nor `@setting`"
                )
            };
            let arg = match value {
                toml::Value::Boolean(on) => Arg::Fixed(i64::from(*on)),
                toml::Value::Integer(n) => Arg::Fixed(*n),
                toml::Value::String(text) => {
                    let id = text.strip_prefix('@').ok_or_else(neither)?;
                    super::id::check_name(id).map_err(|e| {
                        format!("`course.args` {name:?} names the setting {id:?}: {e}")
                    })?;
                    Arg::Setting {
                        id: id.to_owned(),
                        choices: Vec::new(),
                    }
                }
                _ => return Err(neither()),
            };
            Ok((name.clone(), arg))
        })
        .collect::<Result<_, String>>()?;
    let rules = course_rules(&raw.rules)?;
    let document = raw
        .document
        .as_deref()
        .map(|name| {
            super::drive_documents::check_base(name)
                .map_err(|why| format!("`document` {name:?}: {why}"))?;
            Ok::<_, String>(name.to_owned())
        })
        .transpose()?;
    Ok(CourseProgram {
        mod_id,
        kind,
        args,
        rules,
        document,
    })
}

/// The rally's name when `key` (a file's key in the mod, `overlay::key`) is a rally file.
pub fn id_of_key(key: &str) -> Option<&str> {
    key.strip_prefix(FOLDER)?
        .strip_suffix(ENDING)
        .filter(|id| !id.contains('/'))
}

/// How many stages a list of `[[stage]]`s must have.
#[derive(Clone, Copy)]
enum Count {
    /// A rally's own: `LEAST_STAGES` to `STAGES`.
    Rally,
    /// The stages a program builds a course from: `LEAST_COURSE_STAGES` to `MOST_COURSE_STAGES`.
    Course,
}

/// The stages `raw` lists: each a stage of the game (`course`) or of a mod (`stage`), and its
/// way (`direction`, forward when left out; a stage of a drive has none, the stage set decides).
/// Refused, in words that begin with `scope`.
fn read_stages(
    mod_id: &ModId,
    raw: &[RawStage],
    scope: &str,
    set_decides: bool,
    count: Count,
) -> Result<Vec<Stage>, String> {
    match count {
        Count::Rally if let Some(problem) = stage_count_problem(raw.len()) => {
            return Err(format!("{scope}{problem}"));
        }
        Count::Course if !(LEAST_COURSE_STAGES..=MOST_COURSE_STAGES).contains(&raw.len()) => {
            return Err(format!(
                "{scope}a course is built from {LEAST_COURSE_STAGES} to {MOST_COURSE_STAGES} stages; this one has {}",
                raw.len()
            ));
        }
        _ => {}
    }
    let mut stages = Vec::with_capacity(raw.len());
    for (n, s) in raw.iter().enumerate() {
        let fail = |why: String| format!("{scope}stage {}: {why}", n + 1);
        let place = match (s.course, &s.stage) {
            (Some(course), None) => Place::Game {
                course,
                track: track_of_course(course).ok_or_else(|| {
                    fail(format!(
                        "course {course} is not one of the game's 36 stages"
                    ))
                })?,
            },
            (None, Some(name)) => {
                let named = match name.split_once(':') {
                    Some(_) => name.parse::<ContentId>(),
                    None => ContentId::new(mod_id.clone(), name),
                };
                Place::Mod(named.map_err(|e| fail(format!("the stage `{name}`: {e}")))?)
            }
            _ => {
                return Err(fail(
                    "it has either `course` (a stage of the game) or `stage` (a stage of a mod), not both and not neither"
                        .into(),
                ));
            }
        };
        let direction = match (s.direction.as_deref(), s.reversed) {
            _ if set_decides && s.direction.is_some() => {
                return Err(fail(
                    "a stage of a drive has no `direction`: say `reversed = true` for a stage the drive goes through backwards (the stage set turns them all)"
                        .into(),
                ));
            }
            (Some(_), Some(_)) => {
                return Err(fail(
                    "it has `direction` or `reversed`, not both (they say the same)".into(),
                ));
            }
            (None | Some("forward"), None | Some(false)) => Direction::Forward,
            (Some("reverse"), None) | (None, Some(true)) => Direction::Reverse,
            (Some(other), None) => {
                return Err(fail(format!(
                    "direction `{other}` is neither `forward` nor `reverse`"
                )));
            }
        };
        let conditions = stage_conditions(s, count).map_err(fail)?;
        stages.push(Stage {
            place,
            direction,
            conditions,
        });
    }
    Ok(stages)
}

/// The lines of a `[[stage]]` that give `conditions` (`look`, `rain`, `snow`), each ending in a
/// line break; empty for none. What `stage_conditions` reads back.
pub fn conditions_text(conditions: &Conditions) -> String {
    let mut text = String::new();
    match &conditions.look {
        Some(Look::OfStage(course)) => text.push_str(&format!("look = {course}\n")),
        Some(Look::File(path)) => {
            text.push_str(&format!("look = {}\n", toml::Value::String(path.clone())));
        }
        None => {}
    }
    if let Some(fall) = conditions.fall {
        let key = match fall.kind {
            FallKind::Rain => "rain",
            FallKind::Snow => "snow",
        };
        text.push_str(&format!("{key} = {}\n", fall.amount));
    }
    text
}

/// The most rain or snow a stage is given (the heaviest the game tells apart).
pub const MOST_FALL: i64 = u8::MAX as i64;

/// The look and the rain or snow a stage of a rally's own is given (`look`, `rain`, `snow`), in
/// the form a program's race gives them. Refused, in words: a look that is neither one of the
/// game's stages by number nor a `.look` file of the mod's `programs/` folder, rain and snow
/// together, an amount outside 0 to `MOST_FALL`, or any of them on a stage a program builds a
/// course from (that course is one drive with the look its program gives it).
fn stage_conditions(raw: &RawStage, count: Count) -> Result<Conditions, String> {
    if matches!(count, Count::Course)
        && (raw.look.is_some() || raw.rain.is_some() || raw.snow.is_some())
    {
        return Err(
            "`look`, `rain` and `snow` are for the stages of a rally of its own stages, not for the stages a program builds a course from"
                .into(),
        );
    }
    let look = match &raw.look {
        None => None,
        Some(toml::Value::Integer(n)) => {
            let course = u32::try_from(*n).ok().filter(|c| COURSES.contains(c));
            Some(Look::OfStage(course.ok_or_else(|| {
                format!("`look` {n} is not one of the game's 36 stages")
            })?))
        }
        Some(toml::Value::String(path))
            if crate::programs::interface::draw::is_own_file(
                path,
                &[super::sections::LOOK_ENDING],
            ) =>
        {
            Some(Look::File(path.clone()))
        }
        Some(other) => {
            return Err(format!(
                "`look` {other} is neither a stage of the game (its number, as `course`) nor a {} file of the mod's programs/ folder (\"programs/dusk{}\")",
                super::sections::LOOK_ENDING,
                super::sections::LOOK_ENDING
            ));
        }
    };
    let amount = |name: &str, n: i64| {
        u8::try_from(n).map_err(|_| {
            format!("`{name}` is {n}: an amount is 0 (none) to {MOST_FALL} (the heaviest)")
        })
    };
    let fall = match (raw.rain, raw.snow) {
        (Some(_), Some(_)) => {
            return Err("it has `rain` or `snow`, not both".into());
        }
        (Some(n), None) => Some(FallRecord {
            kind: FallKind::Rain,
            amount: amount("rain", n)?,
        }),
        (None, Some(n)) => Some(FallRecord {
            kind: FallKind::Snow,
            amount: amount("snow", n)?,
        }),
        (None, None) => None,
    };
    Ok(Conditions { look, fall })
}

/// Refused: a stage that follows itself in a course (a course may take a stage more than once, but
/// a join joins two different stages).
fn check_neighbours(stages: &[Stage], scope: &str) -> Result<(), String> {
    for (n, pair) in stages.windows(2).enumerate() {
        if pair[0].place == pair[1].place {
            let what = match &pair[1].place {
                Place::Game { course, .. } => format!("course {course}"),
                Place::Mod(id) => format!("the stage `{id}`"),
            };
            return Err(format!(
                "{scope}stage {}: {what} is stage {} as well (a stage may come again, but not straight after itself)",
                n + 2,
                n + 1
            ));
        }
    }
    Ok(())
}

/// A name the menus show, checked: what `what` is called in the reason.
fn checked_name(text: &str, what: &str) -> Result<String, String> {
    if text.is_empty() {
        return Err(format!("{what} is empty"));
    }
    if text.chars().count() > MOST_NAME_LEN {
        return Err(format!("{what} is longer than {MOST_NAME_LEN} characters"));
    }
    if text.chars().any(char::is_control) || !text.is_ascii() {
        return Err(format!(
            "{what} holds a character the game's menus cannot draw (plain ASCII only)"
        ));
    }
    Ok(text.to_owned())
}

/// A description of a drive, checked and trimmed (none when there is none).
pub(super) fn checked_description(
    text: Option<&str>,
    scope: &str,
) -> Result<Option<String>, String> {
    match text.map(str::trim) {
        None => Ok(None),
        Some("") => Err(format!("{scope}`description` is empty")),
        Some(text) if text.chars().count() > MOST_DESCRIPTION_LEN => Err(format!(
            "{scope}`description` is longer than {MOST_DESCRIPTION_LEN} characters"
        )),
        Some(text) if text.chars().any(|c| c.is_control() && c != '\n') => {
            Err(format!("{scope}`description` holds a control character"))
        }
        Some(text) => Ok(Some(text.to_owned())),
    }
}

impl Rally {
    /// The rally `text` holds, named `id` in mod `mod_id`; the reason in words when it is not
    /// one this program can run.
    pub fn parse(mod_id: &ModId, id: &str, text: &str) -> Result<Rally, String> {
        Self::parse_with(mod_id, id, text, &|text| Ok(text.to_owned()))
    }

    /// The same, with the texts the player reads (the rally's name and description, and those of
    /// its drives) put through `resolve` first: a mod's texts in the player's language
    /// (`texts::Texts::resolve`). What it gives is held to the rules of the text it replaces.
    pub fn parse_with(
        mod_id: &ModId,
        id: &str,
        text: &str,
        resolve: &dyn Fn(&str) -> Result<String, String>,
    ) -> Result<Rally, String> {
        let file = format!("{FOLDER}{id}{ENDING}");
        let fail = |why: String| format!("{file}: {why}");
        ContentId::new(mod_id.clone(), id).map_err(|e| fail(format!("the rally's name: {e}")))?;
        super::check_text_size(text, super::MOST_TEXT_BYTES, "the file").map_err(fail)?;
        let mut raw: Raw =
            toml::from_str(text).map_err(|e| fail(crate::mods::toml_error::first_line(&e)))?;
        raw.name = resolve(&raw.name).map_err(&fail)?;
        raw.description = raw
            .description
            .as_deref()
            .map(resolve)
            .transpose()
            .map_err(&fail)?;
        for drive in &mut raw.drive {
            drive.name = drive
                .name
                .as_deref()
                .map(resolve)
                .transpose()
                .map_err(&fail)?;
            drive.description = drive
                .description
                .as_deref()
                .map(resolve)
                .transpose()
                .map_err(&fail)?;
        }
        let name = raw.name.trim().to_owned();
        if name.is_empty() {
            return Err(fail("`name` is empty".into()));
        }
        if name.chars().count() > MOST_NAME_LEN {
            return Err(fail(format!(
                "`name` is longer than {MOST_NAME_LEN} characters"
            )));
        }
        if name.chars().any(char::is_control) || !name.is_ascii() {
            return Err(fail(
                "`name` holds a character the game's menus cannot draw (plain ASCII only)".into(),
            ));
        }
        if !raw.drive.is_empty() {
            return Self::parse_drives(mod_id, id, name, &raw).map_err(&fail);
        }
        let count = if raw.course.is_some() {
            Count::Course
        } else {
            Count::Rally
        };
        let stages = read_stages(mod_id, &raw.stage, "", false, count).map_err(&fail)?;
        let course = raw
            .course
            .as_ref()
            .map(|course| course_program(course).map_err(&fail))
            .transpose()?;
        if course.is_some() {
            check_neighbours(&stages, "").map_err(&fail)?;
        }
        let description = match raw.description.as_deref() {
            Some(_) if course.is_none() => {
                return Err(fail(
                    "`description` is for a rally with a course program (the others show their stages' own)"
                        .into(),
                ));
            }
            text => checked_description(text, "").map_err(&fail)?,
        };
        Ok(Rally {
            id: id.to_owned(),
            name,
            stages,
            course,
            description,
            drives: Vec::new(),
            arcade: ArcadeLevel::of(raw.arcade.as_ref()).map_err(&fail)?,
        })
    }

    /// The rally of drives `raw` holds (see the module's text): six `[[drive]]`s, no `[[stage]]`s
    /// and no `[course]` of the rally's own.
    fn parse_drives(mod_id: &ModId, id: &str, name: String, raw: &Raw) -> Result<Rally, String> {
        if !raw.stage.is_empty() || raw.course.is_some() || raw.description.is_some() {
            return Err(
                "a rally has either `[[drive]]`s or its own `[[stage]]`s (with `[course]` and `description`), not both"
                    .into(),
            );
        }
        if raw.drive.len() != STAGES {
            return Err(format!(
                "a rally of drives has {STAGES} `[[drive]]`s; this one has {}",
                raw.drive.len()
            ));
        }
        let mut drives = Vec::with_capacity(STAGES);
        for (n, d) in raw.drive.iter().enumerate() {
            let scope = format!("drive {}: ", n + 1);
            let stages = read_stages(mod_id, &d.stage, &scope, true, Count::Course)?;
            check_neighbours(&stages, &scope)?;
            let drive_name = match d.name.as_deref().map(str::trim) {
                None => None,
                Some(text) => Some(checked_name(text, &format!("{scope}`name`"))?),
            };
            drives.push(Drive {
                name: drive_name,
                description: checked_description(d.description.as_deref(), &scope)?,
                course: course_program(&d.course).map_err(|why| format!("{scope}{why}"))?,
                stages,
                arcade: ArcadeLevel::of(d.arcade.as_ref())
                    .map_err(|why| format!("{scope}{why}"))?,
            });
        }
        Ok(Rally {
            id: id.to_owned(),
            name,
            // The menus list each drive as its first stage of the game.
            stages: drives.iter().map(|d| d.stages[0].clone()).collect(),
            course: None,
            description: None,
            drives,
            arcade: ArcadeLevel::of(raw.arcade.as_ref())?,
        })
    }

    /// Every list of stages the rally has, each with the words that place it (`""` for the
    /// rally's own, `"drive 2: "` for a drive's): the stages that are ever driven.
    pub fn stage_lists(&self) -> Vec<(String, &[Stage])> {
        if self.drives.is_empty() {
            return vec![(String::new(), &self.stages)];
        }
        self.drives
            .iter()
            .enumerate()
            .map(|(n, d)| (format!("drive {}: ", n + 1), d.stages.as_slice()))
            .collect()
    }

    /// The first stage of the rally (its own, or a drive's) that is a stage of a mod not among
    /// `held`: where it is, in words (`stage 3`, `drive 2: stage 4`), and its content id.
    pub fn first_missing_stage(&self, held: &[ContentId]) -> Option<(String, &ContentId)> {
        self.stage_lists().into_iter().find_map(|(scope, stages)| {
            stages
                .iter()
                .enumerate()
                .find_map(|(n, stage)| match &stage.place {
                    Place::Mod(named) if !held.contains(named) => {
                        Some((format!("{scope}stage {}", n + 1), named))
                    }
                    _ => None,
                })
        })
    }

    /// How many stages the menus show of the rally: its own (one to six), or one drive for a rally
    /// whose course a program builds (a rally of drives shows its six).
    pub fn menu_stages(&self) -> usize {
        if self.course.is_some() {
            COURSE_STAGES
        } else {
            self.stages.len()
        }
    }

    /// Whether each of the rally's stages is a drive (`[[drive]]`): the stage set decides which
    /// way they go.
    pub fn follows_set(&self) -> bool {
        !self.drives.is_empty()
    }

    /// What the menus' stage `n` (from 0) is when its course is one a program builds: the rally's
    /// one drive (stage 0 of a rally with a course program) or the stage's own drive.
    pub fn drive(&self, n: usize) -> Option<DriveView<'_>> {
        if let Some(drive) = self.drives.get(n) {
            return Some(DriveView {
                course: &drive.course,
                stages: &drive.stages,
                name: drive.name.as_deref(),
                description: drive.description.as_deref(),
                follows_set: true,
            });
        }
        let course = self.course.as_ref().filter(|_| n == 0)?;
        Some(DriveView {
            course,
            stages: &self.stages,
            name: None,
            description: self.description.as_deref(),
            follows_set: false,
        })
    }

    /// The rally's content id.
    pub fn content_id(&self, mod_id: &ModId) -> ContentId {
        ContentId::new(mod_id.clone(), &self.id).expect("checked when parsed")
    }
}

#[cfg(test)]
mod arcade_tests {
    use super::*;

    fn read(extra: &str) -> Result<Rally, String> {
        let text = format!("name = \"R\"\n[[stage]]\ncourse = 41\n{extra}");
        Rally::parse(&ModId::new("m").unwrap(), "r", &text)
    }

    #[test]
    fn a_rally_sets_its_arcade_rivals_or_has_the_levels() {
        assert!(read("").unwrap().arcade.is_default());
        let set = read("[arcade]\nrivals = 60\npace_first = 0.9\npace_last = 0.7\n")
            .unwrap()
            .arcade;
        assert_eq!(set.rivals, Some(60));
        assert_eq!(set.pace, Some((900, 700)));
        let back = format!("name = \"R\"\n[[stage]]\ncourse = 41\n{}", set.text());
        assert_eq!(
            Rally::parse(&ModId::new("m").unwrap(), "r", &back)
                .unwrap()
                .arcade,
            set
        );
        assert_eq!(ArcadeLevel::from_fields(&set.fields()).unwrap(), set);
        assert!(
            ArcadeLevel::from_fields(&Default::default())
                .unwrap()
                .is_default()
        );
    }

    #[test]
    fn the_connected_rally_sets_each_drives_pace_and_clock() {
        let text = include_str!("../../../mods/connected/rallies/connected.toml");
        let rally = Rally::parse(&ModId::new("connected").unwrap(), "connected", text).unwrap();
        assert_eq!(rally.drives.len(), STAGES);
        // Each drive has a number of rivals of its own (what a level may have is checked as the file
        // is read); the pace is the rally's.
        assert_eq!(rally.arcade.rivals, None);
        assert!(rally.drives.iter().all(|d| d.arcade.rivals.is_some()));
        assert_eq!(rally.arcade.pace, Some((1000, 800)));
        // Each drive's clock takes away its stages' difficulty time (the file's order: Wales to
        // the Isle of Man).
        let clocks: Vec<Option<u32>> = rally
            .drives
            .iter()
            .map(|d| d.arcade.over(rally.arcade).clock)
            .collect();
        let want = [960, 920, 910, 880, 850, 840].map(Some);
        assert_eq!(clocks, want);
    }

    #[test]
    fn a_level_gives_a_share_of_the_clock_rounded_and_never_less_than_a_second() {
        let level = read("[arcade]\nclock = 0.5\n").unwrap().arcade;
        assert_eq!(level.clock, Some(500));
        assert_eq!(
            level.clock_numbers(&[102, 27, 3, 1, 0]),
            vec![51, 14, 2, 1, 0]
        );
        let twice = ArcadeLevel {
            clock: Some(2000),
            ..ArcadeLevel::default()
        };
        assert_eq!(twice.clock_numbers(&[999]), vec![1998]);
        // No share, or a share of 1, is the game's clock.
        assert_eq!(
            ArcadeLevel::default().clock_numbers(&[53, 47]),
            vec![53, 47]
        );
        let whole = read("[arcade]\nclock = 1.0\n").unwrap().arcade;
        assert_eq!(whole.clock_numbers(&[53, 47]), vec![53, 47]);
        assert_eq!(ArcadeLevel::from_fields(&level.fields()).unwrap(), level);
        let back = format!("name = \"R\"\n[[stage]]\ncourse = 41\n{}", level.text());
        assert_eq!(
            Rally::parse(&ModId::new("m").unwrap(), "r", &back)
                .unwrap()
                .arcade,
            level
        );
    }

    #[test]
    fn a_drive_sets_its_own_level_over_its_rallys() {
        let mut text = String::from(
            "name = \"D\"\n[arcade]\nrivals = 85\npace_first = 1.0\npace_last = 0.8\nclock = 0.9\n",
        );
        for n in 0..STAGES as u32 {
            text.push_str(&format!(
                "[[drive]]\n[drive.course]\nprogram = \"j:course_builder\"\n[[drive.stage]]\ncourse = {}\n[[drive.stage]]\ncourse = {}\n",
                21 + n,
                31 + n
            ));
            if n == 2 {
                text.push_str("[drive.arcade]\nclock = 0.84\nrivals = 40\n");
            }
        }
        let rally = Rally::parse(&ModId::new("m").unwrap(), "d", &text).unwrap();
        let third = rally.drives[2].arcade.over(rally.arcade);
        assert_eq!(third.clock, Some(840));
        assert_eq!(third.rivals, Some(40));
        assert_eq!(third.pace, Some((1000, 800)));
        let first = rally.drives[0].arcade.over(rally.arcade);
        assert_eq!(first, rally.arcade);
        let bad = text.replace("clock = 0.84", "clock = 3");
        let why = Rally::parse(&ModId::new("m").unwrap(), "d", &bad).unwrap_err();
        assert!(
            why.ends_with("drive 3: `arcade.clock` is 3: a share of the clock is 0.25 to 2"),
            "{why}"
        );
    }

    #[test]
    fn arcade_rivals_out_of_the_limits_are_refused_with_the_reason() {
        let why = |t: &str| read(t).unwrap_err();
        for n in [0, 1, 2, 90] {
            assert!(why(&format!("[arcade]\nrivals = {n}")).contains("3 to 89 rivals"));
        }
        assert_eq!(read("[arcade]\nrivals = 3").unwrap().arcade.rivals, Some(3));
        assert!(why("[arcade]\npace_first = 0.9").contains("come together"));
        assert!(why("[arcade]\npace_first = 1.2\npace_last = 0.7").contains("0.6 to 1"));
        assert!(why("[arcade]\npace_first = 0.6\npace_last = 0.8").contains("strongest"));
        assert!(why("[arcade]\nspeed = 1").contains("unknown field"));
        assert!(why("[arcade]\nclock = 0.2").contains("a share of the clock is 0.25 to 2"));
        assert!(why("[arcade]\nclock = 2.5").contains("a share of the clock is 0.25 to 2"));
        let fields = ["x".to_owned(), String::new(), String::new(), String::new()];
        assert!(
            ArcadeLevel::from_fields(&fields)
                .unwrap_err()
                .contains("Rivals")
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_second_stage_set_and_the_arcade_turn_a_stage_the_other_way() {
        use Direction::{Forward, Reverse};
        assert_eq!(Forward.opposite(), Reverse);
        assert_eq!(Reverse.opposite(), Forward);
        // Groups 0 and 2 are the first set, 1 and 3 the second.
        assert_eq!(
            [0, 1, 2, 3].map(|group| direction_in_group(Forward, group)),
            [0, 1, 0, 1]
        );
        assert_eq!(
            [0, 1, 2, 3].map(|group| direction_in_group(Reverse, group)),
            [1, 0, 1, 0]
        );
    }

    const GOOD: &str = "name = \"Grand Tour\"\n\
        [[stage]]\ncourse = 41\n\
        [[stage]]\ncourse = 66\ndirection = \"reverse\"\n\
        [[stage]]\ncourse = 31\n[[stage]]\ncourse = 71\n[[stage]]\ncourse = 51\n[[stage]]\ncourse = 21\n";

    fn modid() -> ModId {
        ModId::new("tours").unwrap()
    }

    /// A fixed damage rule that is not one of the four names is refused with all four listed.
    #[test]
    fn a_bad_damage_refusal_lists_every_value() {
        let text = format!(
            "{GOOD}[course]\nprogram = \"joined:course_builder\"\n[course.rules]\ndamage = \"most\"\n"
        );
        let why = Rally::parse(&modid(), "r", &text).unwrap_err();
        for value in ["stage", "third", "half", "full"] {
            assert!(why.contains(value), "{why}");
        }
    }

    #[test]
    fn the_36_courses_are_all_different_and_in_six_tens() {
        let mut sorted = COURSES;
        sorted.sort_unstable();
        assert!(sorted.windows(2).all(|w| w[0] < w[1]));
        for rally in COURSES.chunks(6) {
            assert!(rally.iter().all(|c| c / 10 == rally[0] / 10), "{rally:?}");
        }
        assert_eq!(track_of_course(41), Some(0));
        assert_eq!(track_of_course(26), Some(35));
        assert_eq!(track_of_course(40), None);
        assert_eq!(
            stage_map_file(41).as_deref(),
            Some("files/g/graphics/screens/maps/vrw_001.png")
        );
        assert_eq!(
            stage_map_file(26).as_deref(),
            Some("files/g/graphics/screens/maps/mnx_006.png")
        );
        assert_eq!(stage_map_file(40), None);
    }

    #[test]
    fn a_rally_is_read_with_its_order_and_directions() {
        let r = Rally::parse(&modid(), "grand", GOOD).unwrap();
        assert_eq!(r.name, "Grand Tour");
        assert_eq!(r.content_id(&modid()).to_string(), "tours:grand");
        let seen: Vec<_> = r
            .stages
            .iter()
            .map(|s| match s.place {
                Place::Game { course, track } => (course, track, s.direction.group()),
                Place::Mod(_) => unreachable!("the good rally has the game's stages only"),
            })
            .collect();
        assert_eq!(
            seen,
            [
                (41, 0, 0),
                (66, 11, 1),
                (31, 12, 0),
                (71, 18, 0),
                (51, 24, 0),
                (21, 30, 0)
            ]
        );
    }

    #[test]
    fn a_stage_may_be_given_another_look_and_rain_or_snow_as_a_programs_race_is() {
        let text = GOOD
            .replacen("course = 66", "course = 66\nlook = 51\nrain = 120", 1)
            .replacen(
                "course = 31",
                "course = 31\nlook = \"programs/night.look\"",
                1,
            )
            .replacen("course = 71", "course = 71\nsnow = 0", 1);
        let r = Rally::parse(&modid(), "grand", &text).unwrap();
        let given: Vec<&Conditions> = r.stages.iter().map(|s| &s.conditions).collect();
        assert!(!given[0].is_given());
        assert_eq!(given[1].look, Some(Look::OfStage(51)));
        assert_eq!(
            given[1].fall,
            Some(FallRecord {
                kind: FallKind::Rain,
                amount: 120
            })
        );
        assert_eq!(
            given[2].look,
            Some(Look::File("programs/night.look".into()))
        );
        assert_eq!(given[2].fall, None);
        // A fall of 0 is given too: it dries a wet look.
        assert_eq!(
            given[3].fall.map(|f| (f.kind, f.amount)),
            Some((FallKind::Snow, 0))
        );
        // What the stage editor writes is read back the same.
        for stage in &r.stages {
            let back = format!(
                "name = \"R\"\n[[stage]]\ncourse = 41\n{}",
                conditions_text(&stage.conditions)
            );
            assert_eq!(
                Rally::parse(&modid(), "r", &back).unwrap().stages[0].conditions,
                stage.conditions
            );
        }
    }

    #[test]
    fn a_bad_look_or_fall_is_refused_with_the_reason() {
        let with = |extra: &str| {
            Rally::parse(
                &modid(),
                "r",
                &format!("name = \"R\"\n[[stage]]\ncourse = 41\n{extra}"),
            )
            .unwrap_err()
        };
        assert!(with("look = 40").contains("`look` 40 is not one of the game's 36 stages"));
        assert!(with("look = -1").contains("not one of the game's 36"));
        for bad in [
            "\"night.look\"",
            "\"programs/night.toml\"",
            "\"programs/../x.look\"",
            "true",
        ] {
            let why = with(&format!("look = {bad}"));
            assert!(why.contains("programs/ folder"), "{bad}: {why}");
        }
        assert!(with("rain = 1\nsnow = 1").contains("not both"));
        assert!(with("rain = 256").contains("0 (none) to 255"));
        assert!(with("snow = -1").contains("`snow` is -1"));
        assert!(with("fog = 1").contains("fog"));
        // A course a program builds is one drive, in the look its program gives it.
        let course = "name = \"R\"\n[course]\nprogram = \"joined:course_builder\"\n\
            [[stage]]\ncourse = 41\nrain = 9\n[[stage]]\ncourse = 42\n";
        assert!(
            Rally::parse(&modid(), "r", course)
                .unwrap_err()
                .contains("not for the stages a program builds a course from")
        );
    }

    #[test]
    fn a_bad_rally_is_refused_with_the_reason() {
        let with = |from: &str, to: &str| GOOD.replacen(from, to, 1);
        let cases = [
            (with("course = 41", "course = 40"), "course 40"),
            (with("reverse", "sideways"), "sideways"),
            (with("name = \"Grand Tour\"", "name = \"\""), "empty"),
            (with("Grand Tour", &"x".repeat(MOST_NAME_LEN + 1)), "longer"),
            (with("Grand Tour", "Gr\u{e4}nd"), "ASCII"),
            (with("name", "label"), "label"),
            (format!("{GOOD}[[stage]]\ncourse = 21\n"), "has 7"),
            (with("course = 41", "course = 41\nspeed = 3"), "speed"),
            ("name = \"x\"".to_owned(), "has 0"),
            ("name = \"x\"".to_owned(), "a rally has 1 to 6 stages"),
        ];
        for (text, want) in cases {
            let e = Rally::parse(&modid(), "grand", &text).unwrap_err();
            assert!(e.contains(want) && e.contains("rallies/grand.toml"), "{e}");
        }
        let e = Rally::parse(&modid(), "Grand", GOOD).unwrap_err();
        assert!(e.contains("rally's name"), "{e}");
    }

    #[test]
    fn a_rally_of_its_own_stages_has_one_to_six_and_the_menus_show_that_many() {
        let rally = |count: usize| {
            let mut text = String::from("name = \"Short\"\n");
            for k in 0..count {
                text.push_str(&format!(
                    "[[stage]]\ncourse = {}\n",
                    COURSES[k % COURSES.len()]
                ));
            }
            text
        };
        for count in 1..=STAGES {
            let r = Rally::parse(&modid(), "short", &rally(count)).unwrap();
            assert_eq!((r.stages.len(), r.menu_stages()), (count, count));
            assert_eq!(stage_count_problem(count), None);
        }
        for count in [0, STAGES + 1, 40] {
            let why = stage_count_problem(count).unwrap();
            assert_eq!(
                why,
                format!("a rally has 1 to 6 stages; this one has {count}")
            );
            let e = Rally::parse(&modid(), "short", &rally(count)).unwrap_err();
            assert!(e.contains(&why), "{e}");
        }
        // A stage may come again in a rally of its own stages, even straight after itself.
        let twice = "name = \"Short\"\n[[stage]]\ncourse = 41\n[[stage]]\ncourse = 41\n";
        assert_eq!(
            Rally::parse(&modid(), "short", twice).unwrap().stages.len(),
            2
        );
    }

    #[test]
    fn a_stage_of_a_mod_is_named_by_its_content_id() {
        let text = GOOD
            .replacen("course = 41", "stage = \"flat\"", 1)
            .replacen("course = 66", "stage = \"other:hills\"", 1);
        let r = Rally::parse(&modid(), "grand", &text).unwrap();
        assert_eq!(
            r.stages[0].place,
            Place::Mod(ContentId::new(modid(), "flat").unwrap())
        );
        assert_eq!(
            r.stages[1].place,
            Place::Mod("other:hills".parse::<ContentId>().unwrap())
        );
        assert_eq!(r.stages[1].direction, Direction::Reverse);
        let held = [ContentId::new(modid(), "flat").unwrap()];
        assert_eq!(r.first_missing_stage(&held[..0]).unwrap().0, "stage 1");
        let hills: ContentId = "other:hills".parse().unwrap();
        assert_eq!(
            r.first_missing_stage(&held),
            Some(("stage 2".to_owned(), &hills))
        );
        assert_eq!(
            r.first_missing_stage(&[held[0].clone(), hills.clone()]),
            None
        );
        for (bad, want) in [
            (
                GOOD.replacen("course = 41", "course = 41\nstage = \"a\"", 1),
                "not both",
            ),
            (
                GOOD.replacen("course = 41", "direction = \"forward\"", 1),
                "not neither",
            ),
            (
                GOOD.replacen("course = 41", "stage = \"Flat\"", 1),
                "the stage `Flat`",
            ),
        ] {
            let e = Rally::parse(&modid(), "grand", &bad).unwrap_err();
            assert!(e.contains(want), "{e}");
        }
    }

    #[test]
    fn a_rally_may_name_a_course_program_with_arguments() {
        let text = format!(
            "name = \"Joined\"\n[course]\nprogram = \"joined:course_builder\"\n[course.args]\nsteps = 4\nsmooth = true\n{}",
            GOOD.split_once('\n').unwrap().1
        );
        // GOOD has reversed stages: a program's rally may go both ways.
        let mixed = Rally::parse(&modid(), "grand", &text).unwrap();
        assert!(
            mixed
                .stages
                .iter()
                .any(|s| s.direction == Direction::Reverse)
        );
        assert!(
            mixed
                .stages
                .iter()
                .any(|s| s.direction == Direction::Forward)
        );
        let one_way = text.replace("direction = \"reverse\"\n", "");
        let r = Rally::parse(&modid(), "grand", &one_way).unwrap();
        // The menus show its one drive; a rally of the game's stages shows its six.
        assert_eq!(r.menu_stages(), COURSE_STAGES);
        assert_eq!(
            Rally::parse(&modid(), "grand", GOOD).unwrap().menu_stages(),
            STAGES
        );
        let course = r.course.unwrap();
        assert_eq!(course.mod_id.as_str(), "joined");
        assert_eq!(course.kind, Kind::CourseBuilder);
        assert_eq!(
            course.args,
            [
                ("smooth".to_owned(), Arg::Fixed(1)),
                ("steps".to_owned(), Arg::Fixed(4))
            ]
        );
        assert_eq!(Rally::parse(&modid(), "grand", GOOD).unwrap().course, None);
    }

    #[test]
    fn an_argument_bound_to_a_setting_is_the_settings_value_when_the_course_is_chosen() {
        let text = format!(
            "name = \"Joined\"\n[course]\nprogram = \"joined:course_builder\"\n[course.args]\nsteps = \"@steps\"\nwet = \"@wet\"\nlook = \"@look\"\nfixed = 7\n{}",
            GOOD.split_once('\n')
                .unwrap()
                .1
                .replace("direction = \"reverse\"\n", "")
        );
        let mut course = Rally::parse(&modid(), "grand", &text)
            .unwrap()
            .course
            .unwrap();
        let def = |id: &str, kind: SettingKind, default: Value| Def {
            id: id.into(),
            label: id.into(),
            kind,
            default,
            changes_play: true,
        };
        let defs = [
            def(
                "steps",
                SettingKind::Slider {
                    min: 1,
                    max: 9,
                    step: 1,
                },
                Value::Number(4),
            ),
            def("wet", SettingKind::Switch, Value::Switch(false)),
            def(
                "look",
                SettingKind::Choice(vec![
                    ("day".into(), "Day".into()),
                    ("dusk".into(), "Dusk".into()),
                ]),
                Value::Choice("day".into()),
            ),
        ];
        // A setting the mod does not declare is refused by name.
        let why = course.clone().bind_args(&defs[..2]).unwrap_err();
        assert!(
            why.contains("`course.args.look` is bound to `@look`"),
            "{why}"
        );
        course.bind_args(&defs).unwrap();
        let values = [
            ("steps".to_owned(), Value::Number(6)),
            ("wet".to_owned(), Value::Switch(true)),
            ("look".to_owned(), Value::Choice("dusk".into())),
        ];
        let value_of = |id: &str| values.iter().find(|(k, _)| k == id).map(|(_, v)| v);
        // In the names' order: a fixed number, a choice's place, a slider's number, a switch.
        assert_eq!(
            course.resolve_args(value_of).unwrap(),
            [
                ("fixed".to_owned(), 7),
                ("look".to_owned(), 1),
                ("steps".to_owned(), 6),
                ("wet".to_owned(), 1)
            ]
        );
        assert!(course.resolve_args(|_| None).is_err());
        // Text that is no `@setting`, and a setting's name that is none, are refused.
        for bad in ["x = \"text\"", "x = \"@Bad Name\""] {
            let text = format!(
                "name = \"J\"\n[course]\nprogram = \"joined:course_builder\"\n[course.args]\n{bad}\n{}",
                GOOD.split_once('\n').unwrap().1
            );
            assert!(Rally::parse(&modid(), "grand", &text).is_err(), "{bad}");
        }
    }

    fn program_rally(rules: &str) -> String {
        let (name, rest) = GOOD.split_once('\n').unwrap();
        format!(
            "{name}\n[course]\nprogram = \"joined:course_builder\"\n{rules}\n{}",
            rest.replace("direction = \"reverse\"\n", "")
        )
    }

    #[test]
    fn a_description_is_for_a_rally_with_a_course_program_and_is_checked() {
        let with = |text: &str| {
            let (name, rest) = program_rally("")
                .split_once('\n')
                .map(|(a, b)| (a.to_owned(), b.to_owned()))
                .unwrap();
            Rally::parse(&modid(), "grand", &format!("{name}\n{text}\n{rest}"))
        };
        let good = with("description = \"  Two stages, one drive.  \"").unwrap();
        assert_eq!(good.description.as_deref(), Some("Two stages, one drive."));
        assert_eq!(
            Rally::parse(&modid(), "grand", &program_rally(""))
                .unwrap()
                .description,
            None
        );
        for (text, why) in [
            ("description = \"\"", "is empty"),
            ("description = \"\\u0007\"", "control character"),
        ] {
            assert!(with(text).unwrap_err().contains(why), "{text}");
        }
        let long = format!("description = \"{}\"", "x".repeat(MOST_DESCRIPTION_LEN + 1));
        assert!(with(&long).unwrap_err().contains("longer than"));
        // The six stages of a rally without a program show their own.
        let plain = GOOD.replacen('\n', "\ndescription = \"x\"\n", 1);
        assert!(
            Rally::parse(&modid(), "grand", &plain)
                .unwrap_err()
                .contains("course program")
        );
    }

    fn rules_of(rules: &str) -> Result<CourseRules, String> {
        Rally::parse(&modid(), "grand", &program_rally(rules)).map(|r| r.course.unwrap().rules)
    }

    #[test]
    fn rules_are_fixed_or_bound_to_settings_and_checked_against_them() {
        assert_eq!(rules_of("").unwrap(), CourseRules::default());
        let fixed = rules_of("[course.rules]\ndamage = \"full\"\ntyres = true\n").unwrap();
        assert_eq!(fixed.damage, Rule::Fixed(Damage::Full));
        assert_eq!(fixed.tyres, Rule::Fixed(true));
        let bound = rules_of("[course.rules]\ndamage = \"@wear\"\ntyres = \"@fit\"\n").unwrap();
        assert_eq!(bound.damage, Rule::Setting("wear".into()));
        let choice = |ids: &[&str]| Def {
            id: "wear".into(),
            label: "Wear".into(),
            kind: SettingKind::Choice(ids.iter().map(|i| ((*i).into(), (*i).into())).collect()),
            default: Value::Choice(ids[0].into()),
            changes_play: true,
        };
        let switch = Def {
            id: "fit".into(),
            label: "Fit".into(),
            kind: SettingKind::Switch,
            default: Value::Switch(true),
            changes_play: true,
        };
        let defs = [choice(&["stage", "full"]), switch.clone()];
        assert_eq!(bound.check_settings(&defs), Ok(()));
        let values = [
            ("wear".to_owned(), Value::Choice("full".into())),
            ("fit".to_owned(), Value::Switch(false)),
        ];
        let got = bound
            .resolve(|id| values.iter().find(|(k, _)| k == id).map(|(_, v)| v))
            .unwrap();
        assert_eq!(
            got,
            ResolvedRules {
                damage: Damage::Full,
                tyres: false
            }
        );
        // A setting the mod lacks, a wrong kind, a choice that is no rule's.
        assert!(
            bound
                .check_settings(std::slice::from_ref(&switch))
                .unwrap_err()
                .contains("does not declare")
        );
        let wrong = [
            choice(&["stage", "full"]),
            Def {
                id: "fit".into(),
                ..choice(&["stage"])
            },
        ];
        assert!(
            bound
                .check_settings(&wrong)
                .unwrap_err()
                .contains("a switch")
        );
        let odd = [choice(&["stage", "quarter"]), switch];
        assert!(
            bound
                .check_settings(&odd)
                .unwrap_err()
                .contains("`stage`, `third`, `half` and `full`")
        );
        assert_eq!(fixed.check_settings(&[]), Ok(()));
        for bad in [
            "[course.rules]\ndamage = \"quarter\"\n",
            "[course.rules]\ndamage = \"@Bad\"\n",
            "[course.rules]\ntyres = \"yes\"\n",
            "[course.rules]\ntyres = 3\n",
            "[course.rules]\nspeed = 3\n",
        ] {
            assert!(rules_of(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_bad_course_program_is_refused_with_the_reason() {
        for (course, want) in [
            ("[course]\nprogram = \"joined\"\n", "<mod>:<kind>"),
            (
                "[course]\nprogram = \"Joined:course_builder\"\n",
                "the mod's name",
            ),
            ("[course]\nprogram = \"joined:sky\"\n", "no kind"),
            (
                "[course]\nprogram = \"joined:interface\"\n",
                "only a course builder",
            ),
            (
                "[course]\nprogram = \"joined:course_builder\"\n[course.args]\nBad = 1\n",
                "short name",
            ),
            (
                "[course]\nprogram = \"joined:course_builder\"\n[course.args]\nx = \"text\"\n",
                "x",
            ),
            (
                "[course]\nprogram = \"joined:course_builder\"\nspeed = 3\n",
                "speed",
            ),
        ] {
            // `name` comes first in the file: the table is put after it.
            let (name, rest) = GOOD.split_once('\n').unwrap();
            let one_way = rest.replace("direction = \"reverse\"\n", "");
            let e =
                Rally::parse(&modid(), "grand", &format!("{name}\n{course}{one_way}")).unwrap_err();
            assert!(
                e.contains(want) && e.contains("rallies/grand.toml"),
                "{course}: {e}"
            );
        }
    }

    /// The text of a rally with a course program and the stages `lines` (each the lines of a
    /// `[[stage]]`).
    fn stages_rally(stages: &[&str]) -> String {
        let mut text =
            String::from("name = \"Mix\"\n[course]\nprogram = \"joined:course_builder\"\n");
        for lines in stages {
            text.push_str(&format!("[[stage]]\n{lines}\n"));
        }
        text
    }

    #[test]
    fn a_program_rally_joins_any_stages_of_the_game_and_of_mods() {
        let text = stages_rally(&[
            "course = 41",
            "course = 63",
            "stage = \"flat\"",
            "course = 22",
        ]);
        let r = Rally::parse(&modid(), "mix", &text).unwrap();
        assert_eq!(r.stages.len(), 4);
        assert!(matches!(r.stages[2].place, Place::Mod(_)));
        assert_eq!(r.menu_stages(), COURSE_STAGES);
        assert_eq!(r.drive(0).unwrap().stages.len(), 4);
        // Another mod's stage, and a stage of the mod the rally is in, are looked for by the mods.
        let held = [ContentId::new(modid(), "flat").unwrap()];
        assert_eq!(r.first_missing_stage(&held), None);
        assert_eq!(r.first_missing_stage(&[]).unwrap().0, "stage 3");
    }

    #[test]
    fn a_course_has_two_to_sixty_four_stages_and_a_stage_may_come_again_but_not_at_once() {
        let many = |n: usize| -> Vec<String> {
            (0..n)
                .map(|k| format!("course = {}", COURSES[k % 36]))
                .collect()
        };
        let text = |stages: &[String]| {
            stages_rally(&stages.iter().map(String::as_str).collect::<Vec<_>>())
        };
        let mods =
            |n: usize| -> Vec<String> { (0..n).map(|k| format!("stage = \"s{k}\"")).collect() };
        let e = Rally::parse(&modid(), "mix", &text(&many(1))).unwrap_err();
        assert!(e.contains("2 to 64 stages; this one has 1"), "{e}");
        assert!(Rally::parse(&modid(), "mix", &text(&many(2))).is_ok());
        assert!(Rally::parse(&modid(), "mix", &text(&mods(64))).is_ok());
        let e = Rally::parse(&modid(), "mix", &text(&mods(65))).unwrap_err();
        assert!(e.contains("this one has 65"), "{e}");
        // A stage of the game may be driven again (here the 37th is the 1st), but not straight
        // after itself.
        let again = Rally::parse(&modid(), "mix", &text(&many(37))).unwrap();
        assert_eq!(again.stages[36].place, again.stages[0].place);
        let twice = stages_rally(&["course = 41", "course = 41"]);
        let e = Rally::parse(&modid(), "mix", &twice).unwrap_err();
        assert!(e.contains("stage 2: course 41 is stage 1 as well"), "{e}");
        let twice = stages_rally(&["stage = \"flat\"", "stage = \"flat\""]);
        let e = Rally::parse(&modid(), "mix", &twice).unwrap_err();
        assert!(
            e.contains("stage 2: the stage `tours:flat` is stage 1 as well"),
            "{e}"
        );
        let apart = stages_rally(&["course = 41", "course = 42", "course = 41"]);
        assert!(Rally::parse(&modid(), "mix", &apart).is_ok());
    }

    #[test]
    fn a_rally_of_drives_may_have_drives_of_any_size_and_stages_of_mods() {
        let mut text = drives_text();
        text = text.replacen("course = 21\n", "stage = \"flat\"\n", 1);
        let r = Rally::parse(&modid(), "all", &text).unwrap();
        assert!(matches!(r.drives[0].stages[0].place, Place::Mod(_)));
        assert_eq!(r.first_missing_stage(&[]).unwrap().0, "drive 1: stage 1");
        let lists = r.stage_lists();
        assert_eq!(lists.len(), 6);
        assert_eq!(lists[2].0, "drive 3: ");
    }

    #[test]
    fn a_document_is_a_plain_short_name() {
        let with = |name: &str| {
            format!(
                "name = \"Mix\"\n[course]\nprogram = \"joined:course_builder\"\ndocument = \"{name}\"\n[[stage]]\ncourse = 41\n[[stage]]\ncourse = 42\n"
            )
        };
        let r = Rally::parse(&modid(), "mix", &with("my-doc_1")).unwrap();
        assert_eq!(r.course.unwrap().document.as_deref(), Some("my-doc_1"));
        for bad in ["", "Doc", "a b", &"a".repeat(44)] {
            let e = Rally::parse(&modid(), "mix", &with(bad)).unwrap_err();
            assert!(e.contains("`document`"), "{bad}: {e}");
        }
    }

    fn drives_text() -> String {
        let mut text = String::from("name = \"Connected\"\n");
        for (n, first) in [21, 31, 41, 51, 61, 71].into_iter().enumerate() {
            text.push_str(&format!(
                "[[drive]]\nname = \"Drive {n}\"\ndescription = \"Six stages.\"\n[drive.course]\nprogram = \"joined:course_builder\"\n[drive.course.args]\nsteps = 4\n"
            ));
            for k in 0..STAGES as u32 {
                text.push_str(&format!("[[drive.stage]]\ncourse = {}\n", first + k));
            }
        }
        text
    }

    #[test]
    fn a_stage_may_be_said_reversed_in_a_course_and_in_a_drive() {
        // `reversed = true` is `direction = "reverse"`; both together are one too many.
        let text = stages_rally(&[
            "course = 41",
            "course = 42\nreversed = true",
            "course = 41\nreversed = true",
        ]);
        let r = Rally::parse(&modid(), "mix", &text).unwrap();
        let ways: Vec<Direction> = r.stages.iter().map(|s| s.direction).collect();
        assert_eq!(
            ways,
            [Direction::Forward, Direction::Reverse, Direction::Reverse]
        );
        let both = stages_rally(&[
            "course = 41",
            "course = 42\nreversed = true\ndirection = \"reverse\"",
        ]);
        let e = Rally::parse(&modid(), "mix", &both).unwrap_err();
        assert!(
            e.contains("stage 2: it has `direction` or `reversed`, not both"),
            "{e}"
        );
        let plain = stages_rally(&["course = 41", "course = 42\nreversed = false"]);
        assert_eq!(
            Rally::parse(&modid(), "mix", &plain).unwrap().stages[1].direction,
            Direction::Forward
        );
        // In a drive the stages are listed in the way the simulation drives them; the stage set
        // turns them all.
        let drive = drives_text().replacen("course = 22\n", "course = 22\nreversed = true\n", 1);
        let r = Rally::parse(&modid(), "all", &drive).unwrap();
        let ways: Vec<Direction> = r.drives[0].stages.iter().map(|s| s.direction).collect();
        assert_eq!(
            ways[..3],
            [Direction::Forward, Direction::Reverse, Direction::Forward]
        );
    }

    #[test]
    fn a_rally_of_drives_has_six_courses_built_from_six_stages_each() {
        let r = Rally::parse(&modid(), "all", &drives_text()).unwrap();
        assert_eq!(r.drives.len(), STAGES);
        assert!(r.follows_set());
        assert_eq!(r.menu_stages(), STAGES);
        assert_eq!(r.course, None);
        // The menus list each drive as its first stage of the game.
        assert!(matches!(r.stages[2].place, Place::Game { course: 41, .. }));
        let drive = r.drive(2).unwrap();
        assert!(drive.follows_set);
        assert_eq!(drive.name, Some("Drive 2"));
        assert_eq!(drive.description, Some("Six stages."));
        assert_eq!(drive.course.args, [("steps".to_owned(), Arg::Fixed(4))]);
        assert!(matches!(
            drive.stages[5].place,
            Place::Game { course: 46, .. }
        ));
        assert_eq!(r.drive(6), None);
        // A rally of one drive has the one drive, whose way is its stages'.
        let one = Rally::parse(&modid(), "grand", &program_rally("")).unwrap();
        let view = one.drive(0).unwrap();
        assert!(!view.follows_set);
        assert_eq!(one.drive(1), None);
        assert_eq!(
            Rally::parse(&modid(), "grand", GOOD).unwrap().drive(0),
            None
        );
    }

    #[test]
    fn a_bad_rally_of_drives_is_refused_with_the_reason() {
        let good = drives_text();
        let cases = [
            (
                good.replacen("[[drive]]", "[[drive]]\ndirection = \"reverse\"", 1),
                "direction",
            ),
            (
                good.replacen("course = 21\n", "course = 21\ndirection = \"reverse\"\n", 1),
                "reversed = true",
            ),
            (
                good.replacen("course = 21\n", "course = 20\n", 1),
                "drive 1: stage 1: course 20",
            ),
            (
                good.replacen(
                    "[[drive.stage]]\ncourse = 22\n[[drive.stage]]\ncourse = 23\n[[drive.stage]]\ncourse = 24\n[[drive.stage]]\ncourse = 25\n[[drive.stage]]\ncourse = 26\n",
                    "",
                    1,
                ),
                "drive 1: a course is built from 2 to 64 stages; this one has 1",
            ),
            (
                good.replacen(
                    "program = \"joined:course_builder\"",
                    "program = \"joined\"",
                    1,
                ),
                "drive 1: `program`",
            ),
            (good.replacen("Drive 0", "", 1), "drive 1: `name` is empty"),
            (
                good.replacen("Six stages.", "", 1),
                "drive 1: `description` is empty",
            ),
            (
                good.replacen("course = 22\n", "course = 21\n", 1),
                "drive 1: stage 2: course 21 is stage 1 as well",
            ),
            (
                format!("{good}[[drive]]\n[drive.course]\nprogram = \"joined:course_builder\"\n"),
                "has 7",
            ),
            (
                good.replacen(
                    "name = \"Connected\"\n",
                    "name = \"Connected\"\n[[stage]]\ncourse = 41\n",
                    1,
                ),
                "not both",
            ),
            (
                good.replacen(
                    "name = \"Connected\"\n",
                    "name = \"Connected\"\ndescription = \"x\"\n",
                    1,
                ),
                "not both",
            ),
        ];
        for (text, want) in cases {
            let e = Rally::parse(&modid(), "all", &text).unwrap_err();
            assert!(
                e.contains(want) && e.contains("rallies/all.toml"),
                "{want}: {e}"
            );
        }
    }

    #[test]
    fn rally_files_are_found_by_their_keys() {
        assert_eq!(id_of_key("rallies/grand.toml"), Some("grand"));
        assert_eq!(id_of_key("rallies/sub/grand.toml"), None);
        assert_eq!(id_of_key("rallies/grand.txt"), None);
        assert_eq!(id_of_key("files/grand.toml"), None);
    }
}
