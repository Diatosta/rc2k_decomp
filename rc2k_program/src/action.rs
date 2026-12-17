//! The verbs: what a program asks the game to do.
//!
//! A program never does anything to the game by itself. The handler of an event returns one
//! [`Action`], a **verb** with what it needs, and the game does it once the handler has
//! returned: show a message, open a page of the program's, start a race. To do nothing, the
//! handler returns [`Action::Nothing`].
//!
//! # Which event may answer which verb
//!
//! Each event allows some verbs only ([`Event::rights`](crate::event::Event::rights)). An
//! answer with a verb its event does not allow is refused, and the program stopped
//! ([When a handler fails](crate::event::Event#when-a-handler-fails)).
//!
//! | Rights of the event | Events | Verbs |
//! | --- | --- | --- |
//! | [`ActionRights::None`] | [`MenuEntries`], [`PageBuild`], [`HudFrame`], [`RaceStarted`] and the others that answer no verb | none |
//! | [`ActionRights::Notices`] | [`StageFinished`], [`RaceFinished`], [`RallyFinished`], [`RallyService`] | [`Action::Nothing`], [`Action::ShowMessage`], [`Action::OpenPage`] |
//! | [`ActionRights::Pick`] | [`MenuPick`], [`CarPicked`], [`RaceRefused`] | every verb but the five of the next row |
//! | [`ActionRights::Page`] | [`PageEvent`] | every verb, with [`Action::SetGameOption`], [`Action::CaptureKey`], [`Action::LoadSlot`], [`Action::SaveSlot`] and [`Action::PlayReplay`] |
//!
//! The five verbs of the last row change what belongs to the player (options, keys, saved
//! games), so only a widget the player worked on a page may ask for them.
//!
//! # Starting a race
//!
//! [`Action::StartRace`] takes a [`StartSpec`]: the mode, the course, the players' cars, and
//! optionally a field of opponents. The game looks every id of it up again when it starts the
//! race. A race the game cannot start as described is not a failure of the program: the game
//! starts nothing and tells the program why ([`Event::RaceRefused`](crate::event::Event::RaceRefused)).
//!
//! ```
//! use rc2k_program::action::{Action, CourseRef, Mode, PlayerSpec, StartSpec};
//!
//! // The third stage of the game's first rally, as a race of its own, in the game's car 4.
//! let course = CourseRef::RallyStage { rally: "game:0".into(), stage: 3 };
//! let mut race = StartSpec::new(Mode::SingleRally, course, PlayerSpec::new("game:4"));
//! // The program's own number for this race: it comes back in the race's events.
//! race.token = 7;
//! let answer = Action::StartRace(Box::new(race));
//! # let _ = answer;
//! ```
//!
//! The ids of the rallies and cars come from queries
//! ([`RallyRecord::id`](crate::query::RallyRecord::id),
//! [`CarRecord::id`](crate::query::CarRecord::id)).
//!
//! [`MenuEntries`]: crate::event::Event::MenuEntries
//! [`MenuPick`]: crate::event::Event::MenuPick
//! [`PageBuild`]: crate::event::Event::PageBuild
//! [`PageEvent`]: crate::event::Event::PageEvent
//! [`HudFrame`]: crate::event::Event::HudFrame
//! [`RaceStarted`]: crate::event::Event::RaceStarted
//! [`StageFinished`]: crate::event::Event::StageFinished
//! [`RaceFinished`]: crate::event::Event::RaceFinished
//! [`RallyFinished`]: crate::event::Event::RallyFinished
//! [`RallyService`]: crate::event::Event::RallyService
//! [`CarPicked`]: crate::event::Event::CarPicked
//! [`RaceRefused`]: crate::event::Event::RaceRefused

use crate::block::Fields;
use crate::event::ActionRights;
use crate::limits::{DAMAGE_GAUGES, MODIFIER_NEUTRAL, WHEELS};
use crate::picker::CarPicker;
use crate::wire::Out;
use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;

/// The kind of a message ([`Action::ShowMessage`]). The game shows both kinds the same way
/// today.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum MessageKind {
    /// Something the player may like to know.
    Info = 0,
    /// Something that went wrong.
    Warning = 1,
}

impl MessageKind {
    /// The kind of a code. `None` for a code no kind has.
    #[doc(hidden)]
    pub fn from_code(code: u8) -> Option<MessageKind> {
        match code {
            0 => Some(MessageKind::Info),
            1 => Some(MessageKind::Warning),
            _ => None,
        }
    }
}

/// The mode of the game a race is started in ([`StartSpec::mode`]). The numbers are the modes'
/// codes in what passes between the game and a program.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u32)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum Mode {
    /// The single rally: one stage as a race of its own ([`CourseRef::RallyStage`]) for 1 to 4
    /// players, or a whole rally ([`CourseRef::Rally`]) for one player.
    SingleRally = 1,
    /// The time trial: one stage ([`CourseRef::RallyStage`]) for 1 or 2 players.
    TimeTrial = 2,
    /// The arcade, from one of its levels ([`CourseRef::ArcadeLevel`]), for one player.
    Arcade = 3,
}

impl Mode {
    /// Every mode, in the order of the codes.
    pub const ALL: [Mode; 3] = [Mode::SingleRally, Mode::TimeTrial, Mode::Arcade];

    /// The mode's code: its number in what passes between the game and a program.
    pub const fn code(self) -> u32 {
        self as u32
    }

    /// The mode of a code. `None` for a code no mode has.
    #[doc(hidden)]
    pub fn from_code(code: u32) -> Option<Mode> {
        Self::ALL.into_iter().find(|m| m.code() == code)
    }

    /// The mode's bit in a mask of modes, as
    /// [`RallyRecord::playable_in`](crate::query::RallyRecord::playable_in) is one: the rally
    /// can be raced in the mode when `playable_in & mode.bit() != 0`.
    pub const fn bit(self) -> u32 {
        1 << (self as u32 - 1)
    }
}

/// A stage by its number, driven forwards or backwards: an item of [`CourseRef::Stage`] and
/// [`CourseRef::Stages`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct StageRef {
    /// The stage's number, as [`StageRecord::place`](crate::query::StageRecord::place) gives
    /// it.
    pub place: u32,
    /// `true`: the stage is driven from its finish to its start.
    pub backwards: bool,
}

impl StageRef {
    /// The stage at `place` (the stage's number, as [`StageRecord::place`](crate::query::StageRecord)
    /// gives it), driven backwards or not.
    pub fn new(place: u32, backwards: bool) -> StageRef {
        StageRef { place, backwards }
    }
}

impl StageRef {
    #[doc(hidden)]
    pub fn write(&self, out: &mut Out) {
        out.u32(self.place).bool(self.backwards);
    }

    #[doc(hidden)]
    pub fn read(f: &mut Fields<'_>) -> Option<StageRef> {
        Some(StageRef {
            place: f.u32()?,
            backwards: f.bool()?,
        })
    }
}

/// What a race is driven on ([`StartSpec::course`]).
///
/// The game starts a race on [`CourseRef::Rally`], [`CourseRef::RallyStage`] and
/// [`CourseRef::ArcadeLevel`]. It does not start one on [`CourseRef::Stage`],
/// [`CourseRef::Stages`] or [`CourseRef::Source`] yet: such a race is refused
/// ([`Event::RaceRefused`](crate::event::Event::RaceRefused)).
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum CourseRef {
    /// A whole rally, by its id ([`RallyRecord::id`](crate::query::RallyRecord::id)): its
    /// stages in order, with the service between them, as the game's championship runs a rally.
    /// The player is ranked against the field of [`StartSpec::opponents`] over the whole rally.
    ///
    /// Only in [`Mode::SingleRally`], for one player, with opponents, and for a rally of 1 to 6
    /// stages. The program is told of each stage's start
    /// ([`Event::RaceStarted`](crate::event::Event::RaceStarted)) and end
    /// ([`Event::StageFinished`](crate::event::Event::StageFinished)), of each service
    /// ([`Event::RallyService`](crate::event::Event::RallyService)) and of the rally's end
    /// ([`Event::RallyFinished`](crate::event::Event::RallyFinished)).
    Rally(String),
    /// One stage of a rally, as a race of its own. Its end is told as
    /// [`Event::StageFinished`](crate::event::Event::StageFinished) and then
    /// [`Event::RaceFinished`](crate::event::Event::RaceFinished).
    RallyStage {
        /// The rally's id ([`RallyRecord::id`](crate::query::RallyRecord::id)).
        rally: String,
        /// Which stage of the rally, counted from 1; at most the number of stages the rally
        /// has.
        stage: u32,
    },
    /// One stage by its number. Not started yet (see [`CourseRef`]).
    Stage(StageRef),
    /// A rally made of these stages, 1 to
    /// [`MAX_STAGE_LIST`](crate::limits::MAX_STAGE_LIST). Not started yet (see [`CourseRef`]).
    Stages(Vec<StageRef>),
    /// A course that a handler of the program builds. Not started yet (see [`CourseRef`]).
    Source {
        /// The program's number for the handler.
        handler: u32,
        /// What the handler is given, at most
        /// [`MAX_SOURCE_ARGS_BYTES`](crate::limits::MAX_SOURCE_ARGS_BYTES) bytes.
        args: Vec<u8>,
    },
    /// A level of the arcade, by its number in the arcade's level choice: 1 for its first item,
    /// 2 to 6 for the game's other levels, 7 on for the levels the mods add
    /// ([`ArcadeLevelRecord::level`](crate::query::ArcadeLevelRecord::level) of a query lists
    /// them). The game's own arcade runs from that level. Only with [`Mode::Arcade`], which
    /// takes no other course; a level the player has not opened yet is refused
    /// ([`Event::RaceRefused`](crate::event::Event::RaceRefused)).
    ArcadeLevel(u32),
}

/// Multipliers on a car's figures for one race ([`PlayerSpec::modifiers`]), in thousandths:
/// [`MODIFIER_NEUTRAL`] (1000) leaves the figure as the car has it, 500 halves it, 2000 doubles
/// it. Each may be [`MODIFIER_MIN`](crate::limits::MODIFIER_MIN) to
/// [`MODIFIER_MAX`](crate::limits::MODIFIER_MAX).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct Modifiers {
    /// The engine's torque.
    pub power: u16,
    /// The tyres' grip, driving and sideways.
    pub grip: u16,
    /// The force of the brakes and of the handbrake.
    pub brakes: u16,
    /// The car's mass. The game does not change it yet: any value but [`MODIFIER_NEUTRAL`] is
    /// refused ([`Event::RaceRefused`](crate::event::Event::RaceRefused)).
    pub mass: u16,
    /// How well the car stands damage. The game does not change it yet: any value but
    /// [`MODIFIER_NEUTRAL`] is refused
    /// ([`Event::RaceRefused`](crate::event::Event::RaceRefused)).
    pub durability: u16,
}

impl Modifiers {
    /// The car as it is: every modifier at [`MODIFIER_NEUTRAL`].
    pub const NEUTRAL: Modifiers = Modifiers {
        power: MODIFIER_NEUTRAL,
        grip: MODIFIER_NEUTRAL,
        brakes: MODIFIER_NEUTRAL,
        mass: MODIFIER_NEUTRAL,
        durability: MODIFIER_NEUTRAL,
    };

    /// The five modifiers in the order of the fields: power, grip, brakes, mass, durability.
    pub fn all(&self) -> [u16; 5] {
        [
            self.power,
            self.grip,
            self.brakes,
            self.mass,
            self.durability,
        ]
    }

    fn write(&self, out: &mut Out) {
        for v in self.all() {
            out.u16(v);
        }
    }

    fn read(f: &mut Fields<'_>) -> Option<Modifiers> {
        Some(Modifiers {
            power: f.u16()?,
            grip: f.u16()?,
            brakes: f.u16()?,
            mass: f.u16()?,
            durability: f.u16()?,
        })
    }
}

/// The damage and tyre wear a car starts a race with ([`PlayerSpec::start_state`]): how a
/// program carries a car's state from one race to the next.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct StartState {
    /// The car's damage gauges: empty (the car starts whole), or all
    /// [`DAMAGE_GAUGES`] of them, each 0 (whole) to 100 (gone), in the order
    /// [`hud::gauge`](crate::hud::gauge) names. [`CarResult::damage`](crate::results::CarResult::damage)
    /// of an earlier race can be given as it is.
    pub damage: Vec<u32>,
    /// How worn each tyre is, 0 (new) to 100: front left, front right, rear left, rear right.
    /// `None` leaves the tyres as `damage` has them. When both are given, the wear here must
    /// be the same as the tyres' gauges of `damage`.
    pub tyre_wear: Option<[u8; WHEELS]>,
}

impl StartState {
    /// A car that starts as new: no damage and tyres not worn. Set the fields to change it.
    pub fn new() -> StartState {
        StartState {
            damage: Vec::new(),
            tyre_wear: None,
        }
    }
}

impl Default for StartState {
    fn default() -> Self {
        StartState::new()
    }
}

/// One player of a race ([`StartSpec::players`]): the car, and what is changed of it for this
/// race.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct PlayerSpec {
    /// The car's id ([`CarRecord::id`](crate::query::CarRecord::id)), such as `game:4`. Empty:
    /// the player's own car, the one chosen in the game.
    pub car: String,
    /// Set-up items of the car, each an item's number and its value. The game does not apply
    /// them yet: a race with any is refused
    /// ([`Event::RaceRefused`](crate::event::Event::RaceRefused)). Leave it empty.
    pub setup: Vec<(u8, i32)>,
    /// Multipliers on the car's power, grip and brakes. [`PlayerSpec::new`] sets
    /// [`Modifiers::NEUTRAL`].
    pub modifiers: Modifiers,
    /// The damage and tyre wear the car starts with. `None`, which [`PlayerSpec::new`] sets:
    /// the car starts whole, on new tyres.
    pub start_state: Option<StartState>,
}

impl PlayerSpec {
    /// A player in the car `car` (the car's id) as the game has it: no setup item changed,
    /// [`Modifiers::NEUTRAL`], and the car as new. Set the fields to change it.
    pub fn new(car: impl Into<String>) -> PlayerSpec {
        PlayerSpec {
            car: car.into(),
            setup: Vec::new(),
            modifiers: Modifiers::NEUTRAL,
            start_state: None,
        }
    }
}

/// The conditions of a race ([`StartSpec::environment`]). `None` leaves a condition as the
/// stage has it.
///
/// The game does not apply any of them yet: a race with one set is refused
/// ([`Event::RaceRefused`](crate::event::Event::RaceRefused)). Leave them all `None`, which
/// [`StartSpec::new`] does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct Environment {
    /// The weather.
    pub weather: Option<u8>,
    /// The time of day.
    pub time_of_day: Option<u8>,
    /// The road's surface.
    pub surface: Option<u8>,
    /// The number of laps.
    pub laps: Option<u8>,
}

/// The field of a race ([`StartSpec::opponents`]): the drivers of the game that the player is
/// ranked against. Each opponent has a time for the stage, and the player's place
/// ([`CarResult::position`](crate::results::CarResult::position)) and a whole rally's standings
/// are worked out against those times.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct Opponents {
    /// The car of each opponent, by its id: 1 to
    /// [`MAX_OPPONENTS`](crate::limits::MAX_OPPONENTS) of the game's own cars. A car a mod adds
    /// is refused ([`Event::RaceRefused`](crate::event::Event::RaceRefused)).
    pub cars: Vec<String>,
    /// How fast the field is, 0 to [`MAX_SKILL`](crate::limits::MAX_SKILL). The first
    /// opponent's time on a stage is the game's time for its slowest class of cars at 0 and for
    /// its fastest class at [`MAX_SKILL`](crate::limits::MAX_SKILL); each next opponent is a
    /// twelfth of that time slower.
    pub skill: u8,
}

impl Opponents {
    /// One opponent for each id of `cars`, a field of skill `skill` (0 to
    /// [`MAX_SKILL`](crate::limits::MAX_SKILL)).
    pub fn new(cars: Vec<String>, skill: u8) -> Opponents {
        Opponents { cars, skill }
    }
}

/// The rules of a race ([`StartSpec::rules`]). `None` leaves a rule as the player's options
/// have it.
///
/// The game does not apply any of them yet: a race with one set is refused
/// ([`Event::RaceRefused`](crate::event::Event::RaceRefused)). Leave them all `None`, which
/// [`StartSpec::new`] does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct Rules {
    /// How much damage the cars take.
    pub damage_level: Option<u8>,
    /// The driving aids.
    pub assists: Option<u8>,
    /// The difficulty.
    pub difficulty: Option<u8>,
    /// Whether leaving the race counts as a retirement.
    pub retire_on_quit: Option<bool>,
}

/// The description of a race a program asks the game to start ([`Action::StartRace`]).
///
/// Make it with [`StartSpec::new`] and set the fields that differ. The game checks it twice:
///
/// - When it takes the answer: the counts and the numbers against their limits (1 to
///   [`MAX_PLAYERS`](crate::limits::MAX_PLAYERS) players, the opponents, the modifiers, the
///   lengths of the ids). An answer outside them is refused and the program stopped
///   ([When a handler fails](crate::event::Event#when-a-handler-fails)).
/// - When it starts the race: every id is looked up, and the description must be a race the
///   mode has. A race it cannot start is told to the program with the reason
///   ([`Event::RaceRefused`](crate::event::Event::RaceRefused)), and nothing is started.
///
/// The race's times are entered in the game's own records only when the race is one the
/// game's menus could have started: no opponents, not a whole rally, every modifier neutral
/// and no start state. The times of any other race are told to the program alone
/// ([`RaceResults`](crate::results::RaceResults)).
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct StartSpec {
    /// The mode of the game the race is run in.
    pub mode: Mode,
    /// What the race is driven on. The rally of the course must be one that can be raced in
    /// the mode ([`RallyRecord::playable_in`](crate::query::RallyRecord::playable_in)).
    pub course: CourseRef,
    /// The players, the first player first: as many as the mode has ([`Mode`]), and one for a
    /// whole rally.
    pub players: Vec<PlayerSpec>,
    /// The conditions. Not applied yet: leave it as [`StartSpec::new`] sets it.
    pub environment: Environment,
    /// The field the player is ranked against. `None`: no field. A whole rally
    /// ([`CourseRef::Rally`]) needs one; the arcade ([`Mode::Arcade`]) has its own and takes
    /// none.
    pub opponents: Option<Opponents>,
    /// The rules. Not applied yet: leave it as [`StartSpec::new`] sets it.
    pub rules: Rules,
    /// The key of the records the race's times belong to. Empty, which [`StartSpec::new`]
    /// sets: the course's own records. The only other value the game takes is that same key,
    /// written out: the rally's [`RallyRecord::records_key`](crate::query::RallyRecord::records_key),
    /// or the arcade level's
    /// [`ArcadeLevelRecord::records_key`](crate::query::ArcadeLevelRecord::records_key). At
    /// most [`MAX_RECORDS_KEY_BYTES`](crate::limits::MAX_RECORDS_KEY_BYTES) bytes.
    pub records_key: String,
    /// The program's own number for the race. The game gives it no meaning and passes it back
    /// in every event of the race ([`StartedIn::token`](crate::results::StartedIn::token),
    /// [`RaceResults::token`](crate::results::RaceResults::token), ...). 0 is also the token
    /// of the races the player starts from the game's own menus, so a program that tells its
    /// races apart uses other numbers.
    pub token: u64,
}

impl StartSpec {
    /// A race of `mode` on `course` for the one player `player`, with the mode's own conditions,
    /// opponents and rules, the course's own records key (an empty one) and the token 0. Set the
    /// fields to change it.
    pub fn new(mode: Mode, course: CourseRef, player: PlayerSpec) -> StartSpec {
        StartSpec {
            mode,
            course,
            players: alloc::vec![player],
            environment: Environment::default(),
            opponents: None,
            rules: Rules::default(),
            records_key: String::new(),
            token: 0,
        }
    }
}

const COURSE_RALLY: u8 = 0;
const COURSE_STAGE: u8 = 1;
const COURSE_STAGES: u8 = 2;
const COURSE_SOURCE: u8 = 3;
const COURSE_RALLY_STAGE: u8 = 4;
const COURSE_ARCADE_LEVEL: u8 = 5;

impl CourseRef {
    fn write(&self, out: &mut Out) {
        match self {
            CourseRef::Rally(id) => {
                out.u8(COURSE_RALLY).text(id);
            }
            CourseRef::RallyStage { rally, stage } => {
                out.u8(COURSE_RALLY_STAGE).text(rally).u32(*stage);
            }
            CourseRef::Stage(stage) => {
                out.u8(COURSE_STAGE);
                stage.write(out);
            }
            CourseRef::Stages(stages) => {
                out.u8(COURSE_STAGES).count(stages.len());
                for stage in stages {
                    stage.write(out);
                }
            }
            CourseRef::Source { handler, args } => {
                out.u8(COURSE_SOURCE).u32(*handler).blob(args);
            }
            CourseRef::ArcadeLevel(level) => {
                out.u8(COURSE_ARCADE_LEVEL).u32(*level);
            }
        }
    }

    fn read(f: &mut Fields<'_>) -> Option<CourseRef> {
        Some(match f.u8()? {
            COURSE_RALLY => CourseRef::Rally(String::from(f.text()?)),
            COURSE_RALLY_STAGE => CourseRef::RallyStage {
                rally: String::from(f.text()?),
                stage: f.u32()?,
            },
            COURSE_STAGE => CourseRef::Stage(StageRef::read(f)?),
            COURSE_STAGES => {
                let n = usize::from(f.u16()?);
                let mut stages = Vec::new();
                for _ in 0..n {
                    stages.push(StageRef::read(f)?);
                }
                CourseRef::Stages(stages)
            }
            COURSE_SOURCE => CourseRef::Source {
                handler: f.u32()?,
                args: f.blob()?.to_vec(),
            },
            COURSE_ARCADE_LEVEL => CourseRef::ArcadeLevel(f.u32()?),
            _ => return None,
        })
    }
}

impl PlayerSpec {
    fn write(&self, out: &mut Out) {
        out.text(&self.car).count(self.setup.len());
        for (item, value) in &self.setup {
            out.u8(*item).i32(*value);
        }
        self.modifiers.write(out);
        match &self.start_state {
            None => {
                out.bool(false);
            }
            Some(state) => {
                out.bool(true).count(state.damage.len());
                for gauge in &state.damage {
                    out.u32(*gauge);
                }
                out.bool(state.tyre_wear.is_some());
                for wear in state.tyre_wear.unwrap_or([0; WHEELS]) {
                    out.u8(wear);
                }
            }
        }
    }

    fn read(f: &mut Fields<'_>) -> Option<PlayerSpec> {
        let car = String::from(f.text()?);
        let n = usize::from(f.u16()?);
        let mut setup = Vec::new();
        for _ in 0..n {
            setup.push((f.u8()?, f.i32()?));
        }
        let modifiers = Modifiers::read(f)?;
        let start_state = if f.bool()? {
            let n = usize::from(f.u16()?);
            let mut damage = Vec::new();
            for _ in 0..n {
                damage.push(f.u32()?);
            }
            let has_wear = f.bool()?;
            let mut wear = [0; WHEELS];
            for w in &mut wear {
                *w = f.u8()?;
            }
            if !has_wear && wear != [0; WHEELS] {
                return None;
            }
            Some(StartState {
                damage,
                tyre_wear: has_wear.then_some(wear),
            })
        } else {
            None
        };
        Some(PlayerSpec {
            car,
            setup,
            modifiers,
            start_state,
        })
    }
}

impl StartSpec {
    #[doc(hidden)]
    pub fn write(&self, out: &mut Out) {
        out.u32(self.mode.code());
        self.course.write(out);
        out.count(self.players.len());
        for player in &self.players {
            player.write(out);
        }
        let e = &self.environment;
        out.option_u8(e.weather)
            .option_u8(e.time_of_day)
            .option_u8(e.surface)
            .option_u8(e.laps);
        match &self.opponents {
            None => {
                out.bool(false);
            }
            Some(o) => {
                out.bool(true).u8(o.skill).count(o.cars.len());
                for car in &o.cars {
                    out.text(car);
                }
            }
        }
        let r = &self.rules;
        out.option_u8(r.damage_level)
            .option_u8(r.assists)
            .option_u8(r.difficulty)
            .option_u8(r.retire_on_quit.map(u8::from));
        out.text(&self.records_key).u64(self.token);
    }

    #[doc(hidden)]
    pub fn read(f: &mut Fields<'_>) -> Option<StartSpec> {
        let mode = Mode::from_code(f.u32()?)?;
        let course = CourseRef::read(f)?;
        let n = usize::from(f.u16()?);
        let mut players = Vec::new();
        for _ in 0..n {
            players.push(PlayerSpec::read(f)?);
        }
        let environment = Environment {
            weather: f.option_u8()?,
            time_of_day: f.option_u8()?,
            surface: f.option_u8()?,
            laps: f.option_u8()?,
        };
        let opponents = if f.bool()? {
            let skill = f.u8()?;
            let n = usize::from(f.u16()?);
            let mut cars = Vec::new();
            for _ in 0..n {
                cars.push(String::from(f.text()?));
            }
            Some(Opponents { cars, skill })
        } else {
            None
        };
        let rules = Rules {
            damage_level: f.option_u8()?,
            assists: f.option_u8()?,
            difficulty: f.option_u8()?,
            retire_on_quit: match f.option_u8()? {
                None => None,
                Some(0) => Some(false),
                Some(1) => Some(true),
                Some(_) => return None,
            },
        };
        Some(StartSpec {
            mode,
            course,
            players,
            environment,
            opponents,
            rules,
            records_key: String::from(f.text()?),
            token: f.u64()?,
        })
    }
}

/// A verb and what it needs: the answer of a handler that is asked what the game should do.
///
/// The [module's table](self#which-event-may-answer-which-verb) says which events may answer
/// which verb.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum Action {
    /// The game does nothing.
    Nothing,
    /// The game shows the player a notice: the mod's name, a colon and the text.
    ShowMessage {
        /// The words, 1 to [`MAX_MESSAGE_CHARS`](crate::limits::MAX_MESSAGE_CHARS) characters;
        /// a line break (`\n`) is allowed. Write `text:<key>` to have the words of the mod's
        /// language files in the player's language.
        text: String,
        /// The kind of message.
        kind: MessageKind,
    },
    /// The game opens a page of the program's, by the program's own number for it, and asks
    /// [`Event::PageBuild`](crate::event::Event::PageBuild) for what is on it. In the answer
    /// to a race event ([`ActionRights::Notices`]) the page is shown when the player is back
    /// on the program's pages; in the answer to
    /// [`Event::RallyService`](crate::event::Event::RallyService) it is the rally's service.
    OpenPage(u32),
    /// The game closes the page of the program's that is open, and shows what was under it.
    /// With no page open, nothing happens.
    ClosePage,
    /// The game opens the mod's own settings: the page of the settings the mod's manifest
    /// lists. Only in the answer to a pick on the mod's page of the Mods list
    /// ([`Place::ModsPages`](crate::menu::Place::ModsPages)), by a mod that has settings;
    /// anywhere else the program is stopped.
    OpenModSettings,
    /// The game sets one of the mod's own settings, as the player would on the mod's settings
    /// page. A name the mod has no setting of, or a value the setting does not take, stops the
    /// program.
    SetOwnSetting {
        /// The setting's name in the mod's manifest: 1 to
        /// [`MAX_NAME_BYTES`](crate::limits::MAX_NAME_BYTES) letters, digits, `_` and `-`.
        name: String,
        /// The value: 0 or 1 for a switch, the number for a slider, the place of the choice
        /// from 0 for a list of choices.
        value: i64,
    },
    /// The game starts a race as the [`StartSpec`] describes it, or tells the program why it
    /// cannot ([`Event::RaceRefused`](crate::event::Event::RaceRefused)). Not in the answer to
    /// [`Event::RaceRefused`](crate::event::Event::RaceRefused) itself: the program is stopped
    /// for that.
    StartRace(Box<StartSpec>),
    /// The game opens the stage editor in one of the mod's own editor modes
    /// ([`editor`](crate::editor)). A mode that is not one the program registered stops the
    /// program. When the editor cannot be opened on the target, the player reads why and the
    /// program goes on.
    OpenEditor {
        /// The mode's whole id: the mod's id, a colon and the mode's own id (`mymod:place`).
        mode: String,
        /// What the mode is opened on: the name of a document, 1 to
        /// [`MAX_EDITOR_TARGET_BYTES`](crate::limits::MAX_EDITOR_TARGET_BYTES) lower-case
        /// letters, digits, `_` and `-`
        /// ([`DriveDocument::target`](crate::menu::DriveDocument::target) gives the ones the
        /// game knows).
        target: String,
    },
    /// The game repairs parts of the player's car, at the service of a whole rally the program
    /// started: bit `n` of the number is part `n` of
    /// [`ServiceIn::parts`](crate::results::ServiceIn::parts) (bit 0 the engine, bit 13 the
    /// tyres). A repaired part has no damage left, and its repair time counts towards the
    /// service's time.
    ///
    /// Only in the answer to [`Event::PageEvent`](crate::event::Event::PageEvent) of a page
    /// that is the service ([`Event::RallyService`](crate::event::Event::RallyService)).
    /// Anywhere else, with a bit past the fourteenth, or for more work than the service allows
    /// with its overrun ([`service::most_seconds`](crate::service::most_seconds)), the program
    /// is stopped.
    RepairParts(u16),
    /// The game sets one of the set-up values of the player's car, at the service of a whole
    /// rally the program started. The same rules as [`Action::RepairParts`]: only from the
    /// service's page, and within the time the service allows.
    SetSetup {
        /// Which value, by its place in [`ServiceIn::setups`](crate::results::ServiceIn::setups):
        /// 0 gear ratio, 1 tyre, 2 ride height, 3 suspension stiffness, 4 brake balance,
        /// 5 steering sensitivity.
        setup: u8,
        /// The value, 0 to the most of [`service::SETUP_MOST`](crate::service::SETUP_MOST).
        value: u32,
    },
    /// The game shows its car choice screen with the cars of the [`CarPicker`], and then tells
    /// the program which car the player chose
    /// ([`Event::CarPicked`](crate::event::Event::CarPicked)).
    PickCar(Box<CarPicker>),
    /// The game sets one of its own options, as the player would on the game's options pages.
    /// The change is the player's from then on: it stays when the program is gone.
    SetGameOption {
        /// The option's name, as [`GameOptionRecord::name`](crate::query::GameOptionRecord::name)
        /// of a query gives it.
        name: String,
        /// The value, within the option's range
        /// ([`GameOptionRecord`](crate::query::GameOptionRecord)).
        value: i64,
    },
    /// The game asks the player to press the key for one of the driving actions, and binds it,
    /// as the game's own keys page does. The program never sees the key; a query of
    /// [`Topic::Bindings`](crate::query::Topic::Bindings) tells its name afterwards.
    CaptureKey {
        /// The action's name, as [`BindingRecord::action`](crate::query::BindingRecord::action)
        /// of a query gives it.
        action: String,
    },
    /// The game loads a saved game and plays on from where it stands, as the game's load
    /// screen does. A slot that holds no saved game stops the program.
    LoadSlot {
        /// The slot, as [`SlotRecord::slot`](crate::query::SlotRecord::slot) of a query of the
        /// saved games gives it.
        slot: u32,
    },
    /// The game saves into a slot, as its save screens do.
    ///
    /// - [`SlotKind::Replay`]: the replay of the last race. With no race driven yet, nothing
    ///   is saved and the player reads why.
    /// - [`SlotKind::SavedGame`]: nothing is saved today, and the player reads why. The game
    ///   saves a game only from the screens of its own championship, and a program's page is
    ///   never shown there.
    SaveSlot {
        /// What is saved.
        kind: SlotKind,
        /// The slot, 0 to 99: the slots the player saves into. The slots after them are the
        /// game's automatic saves, which a program cannot write.
        slot: u32,
        /// The name the player reads in the list, 1 to
        /// [`MAX_SLOT_NAME_CHARS`](crate::limits::MAX_SLOT_NAME_CHARS) characters.
        name: String,
    },
    /// The game plays a replay with its replay viewer. A slot that holds no replay stops the
    /// program.
    PlayReplay {
        /// The slot, as [`SlotRecord::slot`](crate::query::SlotRecord::slot) of a query of the
        /// replays gives it.
        slot: u32,
    },
}

/// The two lists of slots the game has: what [`Action::SaveSlot`] saves, and what a query of
/// [`Topic::Slots`](crate::query::Topic::Slots) lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum SlotKind {
    /// A saved game.
    SavedGame = 0,
    /// The replay of a race.
    Replay = 1,
}

impl SlotKind {
    /// The kind of a code. `None` for a code no kind has.
    #[doc(hidden)]
    pub fn from_code(code: u8) -> Option<SlotKind> {
        match code {
            0 => Some(SlotKind::SavedGame),
            1 => Some(SlotKind::Replay),
            _ => None,
        }
    }
}

/// The name of a verb, without what it needs: one for each variant of [`Action`]
/// ([`Action::verb`]). The game writes it in the reason it gives when it refuses an answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum Verb {
    /// The verb of [`Action::Nothing`].
    Nothing = 0,
    /// The verb of [`Action::ShowMessage`].
    ShowMessage = 1,
    /// The verb of [`Action::OpenPage`].
    OpenPage = 2,
    /// The verb of [`Action::ClosePage`].
    ClosePage = 3,
    /// The verb of [`Action::OpenModSettings`].
    OpenModSettings = 4,
    /// The verb of [`Action::SetOwnSetting`].
    SetOwnSetting = 5,
    /// The verb of [`Action::StartRace`].
    StartRace = 6,
    /// The verb of [`Action::OpenEditor`].
    OpenEditor = 7,
    /// The verb of [`Action::RepairParts`].
    RepairParts = 8,
    /// The verb of [`Action::SetSetup`].
    SetSetup = 9,
    /// The verb of [`Action::PickCar`].
    PickCar = 10,
    /// The verb of [`Action::SetGameOption`].
    SetGameOption = 11,
    /// The verb of [`Action::CaptureKey`].
    CaptureKey = 12,
    /// The verb of [`Action::LoadSlot`].
    LoadSlot = 13,
    /// The verb of [`Action::SaveSlot`].
    SaveSlot = 14,
    /// The verb of [`Action::PlayReplay`].
    PlayReplay = 15,
}

impl Verb {
    /// Every verb, in the order of the codes.
    pub const ALL: [Verb; 16] = [
        Verb::Nothing,
        Verb::ShowMessage,
        Verb::OpenPage,
        Verb::ClosePage,
        Verb::OpenModSettings,
        Verb::SetOwnSetting,
        Verb::StartRace,
        Verb::OpenEditor,
        Verb::RepairParts,
        Verb::SetSetup,
        Verb::PickCar,
        Verb::SetGameOption,
        Verb::CaptureKey,
        Verb::LoadSlot,
        Verb::SaveSlot,
        Verb::PlayReplay,
    ];

    /// The verb of a code. `None` for a code no verb has.
    #[doc(hidden)]
    pub fn from_code(code: u8) -> Option<Verb> {
        Self::ALL.into_iter().find(|v| *v as u8 == code)
    }

    /// Whether an event with these `rights` ([`Event::rights`](crate::event::Event::rights))
    /// may answer the verb.
    pub const fn allowed(self, rights: ActionRights) -> bool {
        match rights {
            ActionRights::None => matches!(self, Verb::Nothing),
            ActionRights::Notices => {
                matches!(self, Verb::Nothing | Verb::ShowMessage | Verb::OpenPage)
            }
            ActionRights::Pick => !self.page_only(),
            ActionRights::Page => true,
        }
    }

    /// Whether only [`Event::PageEvent`](crate::event::Event::PageEvent) may answer the verb
    /// ([`ActionRights::Page`]): it changes what belongs to the player (options, keys, saved
    /// games), so it follows a widget the player worked.
    pub const fn page_only(self) -> bool {
        matches!(
            self,
            Verb::SetGameOption
                | Verb::CaptureKey
                | Verb::LoadSlot
                | Verb::SaveSlot
                | Verb::PlayReplay
        )
    }
}

impl Action {
    /// The action's verb: its name without what it needs.
    pub fn verb(&self) -> Verb {
        match self {
            Action::Nothing => Verb::Nothing,
            Action::ShowMessage { .. } => Verb::ShowMessage,
            Action::OpenPage(_) => Verb::OpenPage,
            Action::ClosePage => Verb::ClosePage,
            Action::OpenModSettings => Verb::OpenModSettings,
            Action::SetOwnSetting { .. } => Verb::SetOwnSetting,
            Action::StartRace(_) => Verb::StartRace,
            Action::OpenEditor { .. } => Verb::OpenEditor,
            Action::RepairParts(_) => Verb::RepairParts,
            Action::SetSetup { .. } => Verb::SetSetup,
            Action::PickCar(_) => Verb::PickCar,
            Action::SetGameOption { .. } => Verb::SetGameOption,
            Action::CaptureKey { .. } => Verb::CaptureKey,
            Action::LoadSlot { .. } => Verb::LoadSlot,
            Action::SaveSlot { .. } => Verb::SaveSlot,
            Action::PlayReplay { .. } => Verb::PlayReplay,
        }
    }

    /// The action as the bytes the game reads. A handler given to
    /// [`Handlers`](crate::handlers::Handlers) returns the `Action` itself and has no need of
    /// this. `Err`: a text of the action is longer than a block's text may be (65 535 bytes).
    #[doc(hidden)]
    pub fn block(&self) -> Result<Vec<u8>, crate::block::BlockError> {
        let mut block = crate::block::BlockWriter::new();
        let mut out = Out::new(1);
        self.write(&mut out);
        block.record(crate::tags::interface::OUT_ACTION, &out.finish()?)?;
        Ok(block.finish())
    }

    #[doc(hidden)]
    pub fn write(&self, out: &mut Out) {
        out.u8(self.verb() as u8);
        match self {
            Action::Nothing | Action::ClosePage | Action::OpenModSettings => {}
            Action::ShowMessage { text, kind } => {
                out.u8(*kind as u8).text(text);
            }
            Action::OpenPage(page) => {
                out.u32(*page);
            }
            Action::SetOwnSetting { name, value } => {
                out.text(name).i64(*value);
            }
            Action::StartRace(spec) => spec.write(out),
            Action::OpenEditor { mode, target } => {
                out.text(mode).text(target);
            }
            Action::RepairParts(parts) => {
                out.u16(*parts);
            }
            Action::SetSetup { setup, value } => {
                out.u8(*setup).u32(*value);
            }
            Action::PickCar(picker) => picker.write(out),
            Action::SetGameOption { name, value } => {
                out.text(name).i64(*value);
            }
            Action::CaptureKey { action } => {
                out.text(action);
            }
            Action::LoadSlot { slot } | Action::PlayReplay { slot } => {
                out.u32(*slot);
            }
            Action::SaveSlot { kind, slot, name } => {
                out.u8(*kind as u8).u32(*slot).text(name);
            }
        }
    }

    #[doc(hidden)]
    pub fn read(f: &mut Fields<'_>) -> Option<Action> {
        Some(match Verb::from_code(f.u8()?)? {
            Verb::Nothing => Action::Nothing,
            Verb::ShowMessage => {
                let kind = MessageKind::from_code(f.u8()?)?;
                Action::ShowMessage {
                    text: String::from(f.text()?),
                    kind,
                }
            }
            Verb::OpenPage => Action::OpenPage(f.u32()?),
            Verb::ClosePage => Action::ClosePage,
            Verb::OpenModSettings => Action::OpenModSettings,
            Verb::SetOwnSetting => Action::SetOwnSetting {
                name: String::from(f.text()?),
                value: f.i64()?,
            },
            Verb::StartRace => Action::StartRace(Box::new(StartSpec::read(f)?)),
            Verb::OpenEditor => Action::OpenEditor {
                mode: String::from(f.text()?),
                target: String::from(f.text()?),
            },
            Verb::RepairParts => Action::RepairParts(f.u16()?),
            Verb::SetSetup => Action::SetSetup {
                setup: f.u8()?,
                value: f.u32()?,
            },
            Verb::PickCar => Action::PickCar(Box::new(CarPicker::read(f)?)),
            Verb::SetGameOption => Action::SetGameOption {
                name: String::from(f.text()?),
                value: f.i64()?,
            },
            Verb::CaptureKey => Action::CaptureKey {
                action: String::from(f.text()?),
            },
            Verb::LoadSlot => Action::LoadSlot { slot: f.u32()? },
            Verb::SaveSlot => Action::SaveSlot {
                kind: SlotKind::from_code(f.u8()?)?,
                slot: f.u32()?,
                name: String::from(f.text()?),
            },
            Verb::PlayReplay => Action::PlayReplay { slot: f.u32()? },
        })
    }
}

const _: () = assert!(DAMAGE_GAUGES == 51);

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::wire::Rec;

    pub(crate) fn sample_spec() -> StartSpec {
        StartSpec {
            mode: Mode::Arcade,
            course: CourseRef::Source {
                handler: 9,
                args: alloc::vec![1, 2, 3],
            },
            players: alloc::vec![PlayerSpec {
                car: "game:4".into(),
                setup: alloc::vec![(2, -5), (7, 40)],
                modifiers: Modifiers {
                    power: 1100,
                    ..Modifiers::NEUTRAL
                },
                start_state: Some(StartState {
                    damage: (0..DAMAGE_GAUGES as u32).collect(),
                    tyre_wear: Some([1, 2, 3, 4]),
                }),
            }],
            environment: Environment {
                weather: Some(2),
                time_of_day: None,
                surface: Some(1),
                laps: None,
            },
            opponents: Some(Opponents {
                cars: alloc::vec!["game:1".into(), "game:2".into()],
                skill: 80,
            }),
            rules: Rules {
                damage_level: Some(2),
                assists: None,
                difficulty: Some(1),
                retire_on_quit: Some(true),
            },
            records_key: "connected/finland".into(),
            token: 0xDEAD_BEEF_0000_0001,
        }
    }

    fn round(action: &Action) -> Option<Action> {
        let mut out = Out::new(1);
        action.write(&mut out);
        let bytes = out.finish().unwrap();
        let mut rec = Rec::open(&bytes).unwrap();
        let read = Action::read(&mut rec.fields)?;
        rec.ends(1).then_some(read)
    }

    #[test]
    fn every_verb_round_trips() {
        let mut course_variants = alloc::vec![
            CourseRef::Rally("game:3".into()),
            CourseRef::RallyStage {
                rally: "game:3".into(),
                stage: 2,
            },
            CourseRef::ArcadeLevel(3),
            CourseRef::Stage(StageRef {
                place: 4,
                backwards: true,
            }),
            CourseRef::Stages(alloc::vec![
                StageRef {
                    place: 1,
                    backwards: false
                },
                StageRef {
                    place: 2,
                    backwards: true
                }
            ]),
        ];
        let mut actions = alloc::vec![
            Action::Nothing,
            Action::ShowMessage {
                text: "Hello".into(),
                kind: MessageKind::Warning,
            },
            Action::OpenPage(77),
            Action::ClosePage,
            Action::OpenModSettings,
            Action::SetOwnSetting {
                name: "tyres".into(),
                value: -2,
            },
            Action::StartRace(Box::new(sample_spec())),
            Action::OpenEditor {
                mode: "markers:place".into(),
                target: "plain-1".into(),
            },
            Action::RepairParts(0b10_0000_0000_0010),
            Action::SetSetup {
                setup: 2,
                value: 55
            },
            Action::SetGameOption {
                name: "general_volume".into(),
                value: 33,
            },
            Action::CaptureKey {
                action: "accelerate".into(),
            },
            Action::LoadSlot { slot: 12 },
            Action::SaveSlot {
                kind: SlotKind::Replay,
                slot: 3,
                name: "Fast lap".into(),
            },
            Action::PlayReplay { slot: 7 },
            Action::PickCar(Box::new(crate::picker::CarPicker {
                token: 5,
                title: "Cars".into(),
                start: String::new(),
                offers: alloc::vec![crate::picker::CarOffer {
                    car: "game:1".into(),
                    note: "100".into(),
                    choosable: true,
                    reason: String::new(),
                }],
            })),
        ];
        for course in course_variants.drain(..) {
            actions.push(Action::StartRace(Box::new(StartSpec {
                course,
                opponents: None,
                ..sample_spec()
            })));
        }
        for action in actions {
            assert_eq!(round(&action).as_ref(), Some(&action));
        }
        for verb in Verb::ALL {
            assert_eq!(Verb::from_code(verb as u8), Some(verb));
        }
    }

    #[test]
    fn malformed_actions_are_refused() {
        let mut out = Out::new(1);
        Action::StartRace(Box::new(sample_spec())).write(&mut out);
        let bytes = out.finish().unwrap();
        for cut in 2..bytes.len() {
            let mut rec = Rec::open(&bytes[..cut]).unwrap();
            assert_eq!(Action::read(&mut rec.fields), None, "cut at {cut}");
        }
        for bad in [[1u8, 0, 99], [1, 0, 1], [1, 0, 7]] {
            let mut rec = Rec::open(&bad).unwrap();
            assert_eq!(Action::read(&mut rec.fields), None);
        }
    }

    #[test]
    fn rights_gate_the_verbs() {
        assert!(Verb::Nothing.allowed(ActionRights::None));
        assert!(!Verb::ShowMessage.allowed(ActionRights::None));
        assert!(Verb::OpenPage.allowed(ActionRights::Notices));
        assert!(!Verb::StartRace.allowed(ActionRights::Notices));
        assert!(Verb::StartRace.allowed(ActionRights::Pick));
        // What changes the player's own options, keys and saves follows a page's widget only.
        for verb in Verb::ALL.into_iter().filter(|v| v.page_only()) {
            assert!(verb.allowed(ActionRights::Page));
            assert!(!verb.allowed(ActionRights::Pick));
            assert!(!verb.allowed(ActionRights::Notices));
            assert!(!verb.allowed(ActionRights::None));
        }
        assert!(Verb::StartRace.allowed(ActionRights::Page));
    }

    #[test]
    fn modes_have_distinct_bits() {
        let bits: u32 = Mode::ALL.iter().map(|m| m.bit()).sum();
        assert_eq!(bits, 0b111);
    }
}
