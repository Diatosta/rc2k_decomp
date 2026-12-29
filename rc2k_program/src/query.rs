//! Queries: what a program may ask the game while it handles an event, and the records the game
//! answers with.
//!
//! A handler asks with [`guest::query`](crate::guest::query). It names the record type it wants,
//! which names the [`Topic`], and gives the topic's arguments ([`QueryArgs`]). The answer is a
//! copy: a list of records as the game has them at that moment. A query changes nothing in the
//! game.
//!
//! | Topic | Record | Arguments |
//! | --- | --- | --- |
//! | [`Topic::Rallies`] | [`RallyRecord`] | none (every rally), or the ids of the rallies wanted |
//! | [`Topic::Stages`] | [`StageRecord`] | none (every stage), or the ids of the stages wanted |
//! | [`Topic::Cars`] | [`CarRecord`] | none (every car), or the ids of the cars wanted |
//! | [`Topic::Modes`] | [`ModeRecord`] | none (every mode), or the codes of the modes wanted |
//! | [`Topic::Settings`] | [`SettingRecord`] | none (every setting of the mod), or the names of the settings wanted |
//! | [`Topic::TextWidth`] | [`TextWidthRecord`] | the texts to measure as ids, and one number: the font |
//! | [`Topic::ServiceTable`] | [`ServiceTable`](crate::service::ServiceTable) | one id: the car |
//! | [`Topic::Mods`] | [`ModRecord`] | none |
//! | [`Topic::Records`] | [`RecordRow`] | two numbers: the table and its group; or a stage's best times ([`QueryArgs::stage_times`]) |
//! | [`Topic::Standings`] | [`StandingRow`] | none (every class), or one number: the class |
//! | [`Topic::Ranking`] | [`RankingRow`] | none (every class), or one number: the class |
//! | [`Topic::ArcadeLevels`] | [`ArcadeLevelRecord`] | none |
//! | [`Topic::GameOptions`] | [`GameOptionRecord`] | none |
//! | [`Topic::Bindings`] | [`BindingRecord`] | none |
//! | [`Topic::Slots`] | [`SlotRecord`] | one number: 0 the saved games, 1 the replays |
//!
//! A query with arguments its topic does not take fails with
//! [`Error::BadArgument`](crate::error::Error::BadArgument), and one for an id the game has
//! none of with [`Error::NotFound`](crate::error::Error::NotFound). Neither stops the program.
//!
//! # Ids
//!
//! The rallies, stages and cars are named by ids. An id of the game's own is `game:` and a
//! number from 0 (`game:4` is the game's fifth car); an id of a mod's is the mod's id, a
//! colon and the name the mod gave (`mymod:cup`). A program gets ids from queries and gives
//! them back in verbs ([`StartSpec`](crate::action::StartSpec),
//! [`CarPicker`](crate::picker::CarPicker)).
//!
//! # Example
//!
//! The names of the rallies a time trial can be driven on:
//!
//! ```
//! # #[cfg(feature = "guest")] {
//! use rc2k_program::action::Mode;
//! use rc2k_program::error::Error;
//! use rc2k_program::guest;
//! use rc2k_program::query::{QueryArgs, RallyRecord};
//!
//! /// The most bytes this program takes as the list of rallies.
//! const RALLIES_ROOM: usize = 64 * 1024;
//!
//! fn time_trial_rallies() -> Result<Vec<String>, Error> {
//!     // `RallyRecord` is the record of `Topic::Rallies`; no argument asks for every rally.
//!     let rallies = guest::query::<RallyRecord>(&QueryArgs::none(), RALLIES_ROOM)?;
//!     let mut names = Vec::new();
//!     for rally in rallies {
//!         if rally.playable_in & Mode::TimeTrial.bit() != 0 {
//!             names.push(rally.name);
//!         }
//!     }
//!     Ok(names)
//! }
//!
//! // No game runs the documentation's examples.
//! assert_eq!(time_trial_rallies(), Err(Error::NoGame));
//! # }
//! ```

use crate::action::{Mode, StageRef};
use crate::block::Fields;
use crate::tags::query as tag;
use crate::wire::{Out, Rec};
use alloc::string::String;
use alloc::vec::Vec;

/// What a query asks about. Each topic answers with one type of record ([`Answer`]); the
/// [module's table](self) lists them with their arguments. The numbers are the topics' codes in
/// what passes between the game and a program; a code is never given to another topic, which is
/// why they have a gap.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u32)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum Topic {
    /// The rallies ([`RallyRecord`]): the game's six, then those of the mods in force.
    /// Arguments: none for all of them, or the ids of the rallies wanted
    /// ([`QueryArgs::ids`]); the answer is then in the order of the ids.
    Rallies = 1,
    /// The stages ([`StageRecord`]): the game's 36, then those of the mods in force.
    /// Arguments: none for all of them, or the ids of the stages wanted (`game:0` to `game:35`
    /// for the game's own, in the order of its rallies).
    Stages = 2,
    /// The cars ([`CarRecord`]): the game's own, then those of the mods in force. Arguments:
    /// none for all of them, or the ids of the cars wanted.
    Cars = 3,
    /// The modes a race may be started in ([`ModeRecord`]). Arguments: none for all of them,
    /// or the codes of the modes wanted ([`Mode::code`], with [`QueryArgs::numbers`]).
    Modes = 4,
    /// The mod's own settings, as the player has set them ([`SettingRecord`]). Arguments: none
    /// for all of them, or the names of the settings wanted. [`guest::settings`](crate::guest::settings)
    /// asks for all of them and gives them as [`Settings`], to read by id.
    Settings = 5,
    /// How wide texts are when drawn in one of the game's fonts ([`TextWidthRecord`]), one
    /// record for each text, in the texts' order. Arguments: the texts as the ids, at least
    /// one, and one number: the font, as a drawing names a font of the game
    /// ([`Font::Game`](crate::draw::Font::Game)). A text with a character the font cannot draw
    /// fails with [`Error::BadArgument`](crate::error::Error::BadArgument).
    TextWidth = 7,
    /// The repair times of a car ([`ServiceTable`](crate::service::ServiceTable)), one record.
    /// Arguments: one id, the car's. Only the game's own cars have one: for another car the
    /// query fails with [`Error::BadArgument`](crate::error::Error::BadArgument).
    ServiceTable = 8,
    /// The mods the player has installed, switched on or off ([`ModRecord`]), in the order of
    /// the game's Mods page. No argument.
    Mods = 9,
    /// A table of the game's records ([`RecordRow`]), its first ten rows at most, the best
    /// first. Arguments: two numbers, the table and its group: table 0
    /// ([`RECORDS_BEST_SCORES`]) is the best scores, in groups 0 to 4; table 1
    /// ([`RECORDS_ARCADE_LEVELS`]) is the arcade's scores, one group for each level, 0 to 6.
    /// A table or a group the game has not fails with
    /// [`Error::NotKept`](crate::error::Error::NotKept).
    ///
    /// Or a stage's best times, as the information menu's best times show them: four numbers,
    /// table 2 ([`RECORDS_STAGE_TIMES`]), the stage's number ([`StageRef::place`]), 1 for the
    /// stage driven backwards (0 forwards), and the list: 0 ([`STAGE_TIMES_NORMAL`]) the times
    /// of the stage driven in a rally, 1 ([`STAGE_TIMES_TIME_TRIAL`]) the time trial's
    /// ([`QueryArgs::stage_times`] makes them). Any stage the game's stage choice offers may
    /// be asked for: the game's own and those of the mods' rallies of stages in force, each
    /// way round (driven the other way it has that way's times). One no such rally lists
    /// fails with [`Error::NotFound`](crate::error::Error::NotFound), a list the game has not
    /// read with [`Error::NotKept`](crate::error::Error::NotKept). A stage nobody has driven
    /// has the made-up times the game's pages show.
    Records = 10,
    /// The standings of the game's championship ([`StandingRow`]), one row for each driver, in
    /// the standings' order. Arguments: none for every class, or one number, the class wanted
    /// (0 to 3). Fails with [`Error::NotKept`](crate::error::Error::NotKept) when the game
    /// has no standings to read.
    Standings = 11,
    /// The times of the race or rally whose results the game last ranked ([`RankingRow`]), one
    /// row for each driver, in the ranking's order. Arguments: none for every class, or one
    /// number, the class wanted (0 to 3). Fails with
    /// [`Error::NotKept`](crate::error::Error::NotKept) when the game has no ranking to read.
    Ranking = 12,
    /// The arcade's levels, in the order of its level choice ([`ArcadeLevelRecord`]): the
    /// levels a race of [`Mode::Arcade`] may be started at. No argument.
    ArcadeLevels = 13,
    /// The game's options a program may set with
    /// [`Action::SetGameOption`](crate::action::Action::SetGameOption), each with its value now
    /// ([`GameOptionRecord`]). No argument.
    GameOptions = 14,
    /// The keys the first player drives with ([`BindingRecord`]): one record for each driving
    /// action, with the name of the key it is bound to. No argument.
    Bindings = 15,
    /// The saved games or the replays in the game's lists ([`SlotRecord`]), one record for
    /// each slot. Arguments: one number, 0 for the saved games and 1 for the replays (the
    /// codes of [`SlotKind`](crate::action::SlotKind)).
    Slots = 16,
}

impl Topic {
    /// Every topic, in the order of the codes.
    pub const ALL: [Topic; 15] = [
        Topic::Rallies,
        Topic::Stages,
        Topic::Cars,
        Topic::Modes,
        Topic::Settings,
        Topic::TextWidth,
        Topic::ServiceTable,
        Topic::Mods,
        Topic::Records,
        Topic::Standings,
        Topic::Ranking,
        Topic::ArcadeLevels,
        Topic::GameOptions,
        Topic::Bindings,
        Topic::Slots,
    ];

    /// The topic's code: its number in what passes between the game and a program.
    pub const fn code(self) -> u32 {
        self as u32
    }

    /// The topic of a code. `None` for a code no topic has.
    #[doc(hidden)]
    pub fn from_code(code: u32) -> Option<Topic> {
        Self::ALL.into_iter().find(|t| t.code() == code)
    }

    /// The tag of the topic's answer records.
    #[doc(hidden)]
    pub const fn answer_tag(self) -> u16 {
        match self {
            Topic::Rallies => tag::ANSWER_RALLY,
            Topic::Stages => tag::ANSWER_STAGE,
            Topic::Cars => tag::ANSWER_CAR,
            Topic::Modes => tag::ANSWER_MODE,
            Topic::Settings => tag::ANSWER_SETTING,
            Topic::TextWidth => tag::ANSWER_TEXT_WIDTH,
            Topic::ServiceTable => tag::ANSWER_SERVICE_TABLE,
            Topic::Mods => tag::ANSWER_MOD,
            Topic::Records => tag::ANSWER_RECORD,
            Topic::Standings => tag::ANSWER_STANDING,
            Topic::Ranking => tag::ANSWER_RANKING,
            Topic::ArcadeLevels => tag::ANSWER_ARCADE_LEVEL,
            Topic::GameOptions => tag::ANSWER_GAME_OPTION,
            Topic::Bindings => tag::ANSWER_BINDING,
            Topic::Slots => tag::ANSWER_SLOT,
        }
    }

    /// The newest version of the topic's records.
    #[doc(hidden)]
    pub const fn latest_version(self) -> u16 {
        1
    }
}

/// Reads the answer to a query of `topic` from its bytes: the topic's records in the order the
/// game gave them, each read with `read`. `None`: not a block, or a record of the topic that is
/// cut short. A program has no need of it: [`guest::query`](crate::guest::query) reads the answer
/// itself.
#[doc(hidden)]
pub fn read_answer<T>(
    bytes: &[u8],
    topic: Topic,
    read: impl Fn(&mut Fields<'_>) -> Option<T>,
) -> Option<Vec<T>> {
    let block = crate::block::Block::parse(bytes).ok()?;
    block
        .all(topic.answer_tag())
        .map(|data| read(&mut Rec::open(data)?.fields))
        .collect()
}

mod sealed {
    /// Only this crate's records are answers.
    pub trait Sealed {}
}

/// A record the game answers a query with. Each topic has one record type, and the type names
/// the topic: [`guest::query`](crate::guest::query) asks the topic of the type it is called for,
/// so `guest::query::<CarRecord>(..)` asks [`Topic::Cars`].
///
/// | Record | Topic |
/// | --- | --- |
/// | [`RallyRecord`] | [`Topic::Rallies`] |
/// | [`StageRecord`] | [`Topic::Stages`] |
/// | [`CarRecord`] | [`Topic::Cars`] |
/// | [`ModeRecord`] | [`Topic::Modes`] |
/// | [`SettingRecord`] | [`Topic::Settings`] |
/// | [`TextWidthRecord`] | [`Topic::TextWidth`] |
/// | [`ServiceTable`](crate::service::ServiceTable) | [`Topic::ServiceTable`] |
/// | [`ModRecord`] | [`Topic::Mods`] |
/// | [`RecordRow`] | [`Topic::Records`] |
/// | [`StandingRow`] | [`Topic::Standings`] |
/// | [`RankingRow`] | [`Topic::Ranking`] |
/// | [`ArcadeLevelRecord`] | [`Topic::ArcadeLevels`] |
/// | [`GameOptionRecord`] | [`Topic::GameOptions`] |
/// | [`BindingRecord`] | [`Topic::Bindings`] |
/// | [`SlotRecord`] | [`Topic::Slots`] |
///
/// The list is the crate's: a program cannot add a record type of its own.
pub trait Answer: Sized + sealed::Sealed {
    /// The topic whose answer is made of these records.
    const TOPIC: Topic;

    /// One record of the answer, from its fields.
    #[doc(hidden)]
    fn read_record(fields: &mut Fields<'_>) -> Option<Self>;
}

/// Makes a record type the answer of its topic.
macro_rules! answer_of {
    ($topic:expr, $record:ty) => {
        impl sealed::Sealed for $record {}

        impl Answer for $record {
            const TOPIC: Topic = $topic;

            fn read_record(fields: &mut Fields<'_>) -> Option<Self> {
                <$record>::read(fields)
            }
        }
    };
}

answer_of!(Topic::Rallies, RallyRecord);
answer_of!(Topic::Stages, StageRecord);
answer_of!(Topic::Cars, CarRecord);
answer_of!(Topic::Modes, ModeRecord);
answer_of!(Topic::Settings, SettingRecord);
answer_of!(Topic::TextWidth, TextWidthRecord);
answer_of!(Topic::ServiceTable, crate::service::ServiceTable);
answer_of!(Topic::Mods, ModRecord);
answer_of!(Topic::Records, RecordRow);
answer_of!(Topic::Standings, StandingRow);
answer_of!(Topic::Ranking, RankingRow);
answer_of!(Topic::ArcadeLevels, ArcadeLevelRecord);
answer_of!(Topic::GameOptions, GameOptionRecord);
answer_of!(Topic::Bindings, BindingRecord);
answer_of!(Topic::Slots, SlotRecord);

/// Reads the answer to a query for the records `T` from its bytes, as
/// [`guest::query`](crate::guest::query) does: the records in the order the game gave them.
/// `None`: not a block, or a record that is cut short.
#[doc(hidden)]
pub fn read_answer_of<T: Answer>(bytes: &[u8]) -> Option<Vec<T>> {
    read_answer(bytes, T::TOPIC, T::read_record)
}

/// A query's arguments: which items of the topic are asked for, by their ids or by small numbers.
/// What a topic takes is said at the topic ([`Topic`]); most take none
/// ([`QueryArgs::none`]) and answer with all they have.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct QueryArgs {
    /// The ids asked for (a car's, a rally's, a setting's name), at most
    /// [`MAX_QUERY_ARGS`](crate::limits::MAX_QUERY_ARGS).
    pub ids: Vec<String>,
    /// The numbers asked for (a mode, a table and its group, a class), at most
    /// [`MAX_QUERY_ARGS`](crate::limits::MAX_QUERY_ARGS).
    pub ints: Vec<i64>,
}

impl QueryArgs {
    /// No argument: for the topics that take none, and for all the items of a topic that takes
    /// ids.
    pub fn none() -> QueryArgs {
        QueryArgs::default()
    }

    /// These ids and no number.
    pub fn ids(ids: &[&str]) -> QueryArgs {
        QueryArgs {
            ids: ids.iter().map(|id| String::from(*id)).collect(),
            ints: Vec::new(),
        }
    }

    /// These numbers and no id.
    pub fn numbers(numbers: &[i64]) -> QueryArgs {
        QueryArgs {
            ids: Vec::new(),
            ints: numbers.to_vec(),
        }
    }

    /// The arguments of [`Topic::Records`] for the best times of `stage`, driven the way it
    /// names: the times of the stage driven in a rally, or with `time_trial` the time trial's.
    ///
    /// ```
    /// # #[cfg(feature = "guest")] {
    /// use rc2k_program::action::StageRef;
    /// use rc2k_program::error::Error;
    /// use rc2k_program::guest;
    /// use rc2k_program::query::{QueryArgs, RecordRow};
    ///
    /// /// The most bytes this program takes as a list of times.
    /// const TIMES_ROOM: usize = 4 * 1024;
    ///
    /// // The time trial's best times of the game's stage 41, driven forwards.
    /// let args = QueryArgs::stage_times(StageRef::new(41, false), true);
    /// // No game runs the documentation's examples.
    /// assert_eq!(guest::query::<RecordRow>(&args, TIMES_ROOM), Err(Error::NoGame));
    /// # }
    /// ```
    pub fn stage_times(stage: StageRef, time_trial: bool) -> QueryArgs {
        let list = if time_trial {
            STAGE_TIMES_TIME_TRIAL
        } else {
            STAGE_TIMES_NORMAL
        };
        QueryArgs::numbers(&[
            RECORDS_STAGE_TIMES,
            i64::from(stage.place),
            i64::from(stage.backwards),
            list,
        ])
    }
}

/// The table of [`Topic::Records`] that is the best scores (groups 0 to 4).
pub const RECORDS_BEST_SCORES: i64 = 0;
/// The table of [`Topic::Records`] that is the arcade's scores (a group for each level, 0 to 6).
pub const RECORDS_ARCADE_LEVELS: i64 = 1;
/// The table of [`Topic::Records`] that is a stage's best times
/// ([`QueryArgs::stage_times`]).
pub const RECORDS_STAGE_TIMES: i64 = 2;
/// The list of a stage's best times that holds the times of the stage driven in a rally (the
/// information menu's "normal").
pub const STAGE_TIMES_NORMAL: i64 = 0;
/// The list of a stage's best times that holds the time trial's.
pub const STAGE_TIMES_TIME_TRIAL: i64 = 1;

impl QueryArgs {
    #[doc(hidden)]
    pub fn write(&self, out: &mut Out) {
        out.count(self.ids.len());
        for id in &self.ids {
            out.text(id);
        }
        out.count(self.ints.len());
        for int in &self.ints {
            out.i64(*int);
        }
    }

    #[doc(hidden)]
    pub fn read(f: &mut Fields<'_>) -> Option<QueryArgs> {
        let n = usize::from(f.u16()?);
        let mut ids = Vec::new();
        for _ in 0..n {
            ids.push(String::from(f.text()?));
        }
        let n = usize::from(f.u16()?);
        let mut ints = Vec::new();
        for _ in 0..n {
            ints.push(f.i64()?);
        }
        Some(QueryArgs { ids, ints })
    }
}

/// A rally: one record of the answer to a query of [`Topic::Rallies`].
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct RallyRecord {
    /// The rally's id: `game:0` to `game:5` for the game's own, `modid:name` for a mod's.
    /// What [`CourseRef::Rally`](crate::action::CourseRef::Rally) takes.
    pub id: String,
    /// The rally's name, as the game's menus show it.
    pub name: String,
    /// The rally's stages in the order they are driven, each by its number
    /// ([`StageRecord::place`]) and its direction.
    pub stages: Vec<StageRef>,
    /// Always empty today.
    pub tags: Vec<String>,
    /// The key of the rally's records: what
    /// [`StartSpec::records_key`](crate::action::StartSpec::records_key) may name. The same
    /// text as `id`.
    pub records_key: String,
    /// Where the rally comes from: `game`, or the id of the mod that adds it.
    pub source: String,
    /// The modes the rally can be raced in, a bit for each ([`Mode::bit`]):
    /// `playable_in & Mode::TimeTrial.bit() != 0` for the time trial.
    pub playable_in: u32,
}

/// A stage: one record of the answer to a query of [`Topic::Stages`].
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct StageRecord {
    /// The stage's number: what a [`StageRef`] names. The game's own stages are below
    /// [`FIRST_MOD_STAGE_PLACE`](crate::limits::FIRST_MOD_STAGE_PLACE), a mod's stages from it
    /// up.
    pub place: u32,
    /// The stage's name, as the game's menus show it.
    pub name: String,
    /// The stage's length, in metres.
    pub length_m: u32,
    /// The name of the game's rally whose country the stage is in. For a mod's stage: of the
    /// stage of the game's that it is made from.
    pub country: String,
    /// The file of the stage's map picture, by its path in the game's files
    /// (`files/maps/map12.sq`).
    pub map_picture: String,
    /// Whether the stage can be driven from its start to its finish. Always `true` today.
    pub forwards: bool,
    /// Whether the stage can be driven from its finish to its start. Always `true` today.
    pub backwards: bool,
    /// The stage's id: `game:0` to `game:35` for the game's own stages, in the order of its
    /// rallies, and `modid:name` for a mod's. What a query of [`Topic::Stages`] takes to ask
    /// for some stages only.
    pub id: String,
}

/// A car: one record of the answer to a query of [`Topic::Cars`].
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct CarRecord {
    /// The car's id: `game:0` on for the game's own, `modid:name` for a mod's. What
    /// [`PlayerSpec::car`](crate::action::PlayerSpec::car) and a
    /// [`CarPicker`](crate::picker::CarPicker) take.
    pub id: String,
    /// The car's name, as the game's car choice shows it: with its class or its
    /// category, "Box Racer (BR7)".
    pub name: String,
    /// The car's class: `class0`, `class1`, `class2` or `class3`.
    pub class: String,
    /// Which wheels drive: 0 the front two, 2 all four, 1 anything else a mod's car may have.
    pub drive: u8,
    /// Always empty today.
    pub image: String,
    /// The engine's power, in brake horsepower.
    pub power_hp: u32,
    /// The car's mass, in kilograms.
    pub mass_kg: u32,
    /// One of the game's secret cars: its own car choices keep these out until a cheat or an
    /// arcade win opens them. A mod's car is never one.
    pub secret: bool,
}

/// A mode a race may be started in, and the bounds of a [`StartSpec`](crate::action::StartSpec)
/// for it: one record of the answer to a query of [`Topic::Modes`].
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct ModeRecord {
    /// The mode.
    pub mode: Mode,
    /// The mode's name in English: `Single rally`, `Time trial` or `Arcade`.
    pub name: String,
    /// The least a modifier of a car may be ([`Modifiers`](crate::action::Modifiers)), in
    /// thousandths.
    pub modifier_min: u16,
    /// The most a modifier of a car may be, in thousandths.
    pub modifier_max: u16,
    /// The most players a race of the mode has: 4 for the single rally, 2 for the time trial,
    /// 1 for the arcade.
    pub max_players: u8,
    /// The most opponents a race of the mode may be given
    /// ([`Opponents`](crate::action::Opponents)); 0 for the arcade, which has its own.
    pub max_opponents: u8,
    /// Whether a race of the mode can be started on a list of stages
    /// ([`CourseRef::Stages`](crate::action::CourseRef::Stages)): `true` for the single
    /// rally, whose whole rallies such a list is run as, `false` for the time trial and the
    /// arcade.
    pub allows_stage_lists: bool,
}

/// One of the mod's own settings (those its manifest's `[[settings]]` list) with the value the
/// player has given it, or its `default` when the player has not changed it: one record of the
/// answer to a query of [`Topic::Settings`], and one of the [`Settings`] a HUD piece is told of
/// ([`HudFrameIn::settings`](crate::hud::HudFrameIn::settings)).
///
/// A program reads its values through [`Settings`] (by the setting's id) or with the accessors
/// below; each answers `None` when the setting is of another kind.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct SettingRecord {
    /// The setting's `id` in the mod's manifest.
    pub id: String,
    /// What the setting is: its manifest's `kind`.
    pub kind: SettingKind,
    /// The value: 0 or 1 for a switch, the number for a slider, the place of the chosen choice
    /// in the manifest's `choices`, from 0, for a choice.
    pub value: i64,
}

/// What a setting is, as its manifest's `kind` says ([`SettingRecord::kind`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum SettingKind {
    /// `kind = "switch"`: on or off.
    Switch = 0,
    /// `kind = "slider"`: a whole number between the manifest's `min` and `max`.
    Slider = 1,
    /// `kind = "choice"`: one of the manifest's `choices`.
    Choice = 2,
}

impl SettingKind {
    /// The kind a code names; `None` for a code no kind has.
    #[doc(hidden)]
    pub const fn from_code(code: u8) -> Option<SettingKind> {
        match code {
            0 => Some(SettingKind::Switch),
            1 => Some(SettingKind::Slider),
            2 => Some(SettingKind::Choice),
            _ => None,
        }
    }
}

/// The settings of the program's own mod, with their values: what the player chose on the mod's
/// page of the Mods list, or each setting's `default`. A program never sees another mod's.
///
/// Every kind of interface handler reads them the same way: a HUD piece is given them in its
/// input ([`HudFrameIn::settings`](crate::hud::HudFrameIn::settings)), and any other handler
/// asks for them with [`guest::settings`](crate::guest::settings). A setting is then read by its
/// `id` in the manifest, as the kind it is: [`switch`](Settings::switch),
/// [`number`](Settings::number) or [`choice`](Settings::choice).
///
/// The values do not change while a handler runs. When the player changes a setting, the game
/// starts the mod's program again (its memory is new), so a value kept from an earlier call is
/// never an old one.
///
/// A course builder is not told its mod's settings: a rally gives it a setting's value as an
/// argument instead (`"@id"` in the rally's `[course.args]`, read with
/// [`BuildIn::arg`](crate::builder::BuildIn::arg)).
///
/// # Example
///
/// The manifest declares a switch:
///
/// ```toml
/// [[settings]]
/// id = "show_rivals"
/// label = "Show the rivals"
/// kind = "switch"
/// default = true
/// ```
///
/// and a handler reads it:
///
/// ```
/// use rc2k_program::query::{SettingKind, SettingRecord, Settings};
///
/// fn shows_rivals(settings: &Settings) -> bool {
///     // `None` only when the manifest has no switch `show_rivals`: keep its default.
///     settings.switch("show_rivals").unwrap_or(true)
/// }
///
/// // What the game gives when the player turned the switch off.
/// let settings = Settings::new(vec![SettingRecord::new("show_rivals", SettingKind::Switch, 0)]);
/// assert!(!shows_rivals(&settings));
/// ```
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Settings(Vec<SettingRecord>);

impl Settings {
    /// The settings `records`, in the manifest's order. The game makes them; this is for a
    /// program's own tests.
    pub fn new(records: Vec<SettingRecord>) -> Settings {
        Settings(records)
    }

    /// Every setting, in the order of the manifest's `[[settings]]`.
    pub fn records(&self) -> &[SettingRecord] {
        &self.0
    }

    /// The setting whose manifest `id` is `id`; `None` when the mod declares none of that id.
    pub fn get(&self, id: &str) -> Option<&SettingRecord> {
        self.0.iter().find(|setting| setting.id == id)
    }

    /// The switch `id`: `true` when it is on. `None` when the mod has no switch of that id.
    pub fn switch(&self, id: &str) -> Option<bool> {
        self.get(id)?.switch()
    }

    /// The slider `id`'s number. `None` when the mod has no slider of that id.
    pub fn number(&self, id: &str) -> Option<i64> {
        self.get(id)?.number()
    }

    /// The choice `id`: the place of the chosen one in the manifest's `choices`, from 0.
    /// `None` when the mod has no choice setting of that id.
    pub fn choice(&self, id: &str) -> Option<u32> {
        self.get(id)?.choice()
    }
}

impl SettingRecord {
    /// The setting `id` of kind `kind` with the value `value` (as [`SettingRecord::value`]
    /// says). The game makes them; this is for a program's own tests.
    pub fn new(id: &str, kind: SettingKind, value: i64) -> SettingRecord {
        SettingRecord {
            id: String::from(id),
            kind,
            value,
        }
    }

    /// A switch's value: `true` when on. `None` for a slider or a choice.
    pub fn switch(&self) -> Option<bool> {
        (self.kind == SettingKind::Switch).then_some(self.value != 0)
    }

    /// A slider's number. `None` for a switch or a choice.
    pub fn number(&self) -> Option<i64> {
        (self.kind == SettingKind::Slider).then_some(self.value)
    }

    /// A choice's place in the manifest's `choices`, from 0. `None` for a switch or a slider.
    pub fn choice(&self) -> Option<u32> {
        if self.kind == SettingKind::Choice {
            u32::try_from(self.value).ok()
        } else {
            None
        }
    }
}

/// A mod the player has installed: one record of the answer to a query of [`Topic::Mods`].
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct ModRecord {
    /// The mod's id, from its manifest.
    pub id: String,
    /// The mod's name, as the Mods page shows it.
    pub name: String,
    /// The mod's version, as its manifest writes it (`1.2.0`); empty when it gives none.
    pub version: String,
    /// The mod's author, from its manifest.
    pub author: String,
    /// The mod's switch on the Mods page: `true` when the player has switched it on.
    pub enabled: bool,
    /// Whether the mod's files are in use now: it is switched on and it passed the game's
    /// checks.
    pub in_force: bool,
}

/// A row of a table of the game's best scores: one record of the answer to a query of
/// [`Topic::Records`], the best row first.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct RecordRow {
    /// The driver's name, as the game's pages show it.
    pub name: String,
    /// What ranks the row: a score in the table of best scores (table 0), a time in hundredths
    /// of a second in the arcade's tables (table 1) and in a stage's best times (table 2).
    pub figure: u32,
    /// The driver's nationality, 0 to 39: the number of a flag, as a flag cell of a page's table
    /// takes it ([`ColumnKind::Flag`](crate::page::ColumnKind::Flag)).
    pub nation: u32,
    /// The car's id ([`CarRecord::id`]); empty when the car is not one in force.
    pub car: String,
    /// `true` for a row the player has just entered: the game's pages mark it.
    pub own: bool,
}

/// A driver's row of the standings of the game's championship: one record of the answer to a
/// query of [`Topic::Standings`], and what [`ChampionshipResults::players`](crate::results::ChampionshipResults::players)
/// holds.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct StandingRow {
    /// The driver's place in the standings of its class, from 1.
    pub position: u32,
    /// The driver's name, as the game's pages show it.
    pub name: String,
    /// The driver's nationality, 0 to 39: the number of a flag ([`RecordRow::nation`]).
    pub nation: u32,
    /// The car's id ([`CarRecord::id`]); empty when the car is not one in force.
    pub car: String,
    /// The driver's class, 0 to 3; from 4 on, a category of the mods' cars in the game's
    /// championships.
    pub class: u32,
    /// `true` for a player's row, `false` for a driver the game drives.
    pub own: bool,
    /// The points of the six rounds' overall results, then their total.
    pub overall: [u32; 7],
    /// The points of the six rounds' stage results, then their total.
    pub stages: [u32; 7],
}

impl StandingRow {
    /// A row of the standings of the driver `name`, with every other field empty. For a program's
    /// own tests, which call its handlers with inputs of their making: the game makes the ones a
    /// handler is given.
    pub fn new(name: impl Into<String>) -> StandingRow {
        StandingRow {
            position: 0,
            name: name.into(),
            nation: 0,
            car: String::new(),
            class: 0,
            own: false,
            overall: [0; 7],
            stages: [0; 7],
        }
    }
}

/// The time (in hundredths of a second) the game ranks a driver with when the driver has no
/// result: retired, crashed out or left. It is the [`RankingRow::time_hundredths`] and
/// [`RankingRow::rally_time_hundredths`] of such a driver; the game's pages show it as a word, not as a
/// clock.
pub const NO_TIME: u32 = 3_600_000;

/// A driver's row of the ranked times of a race or rally: one record of the answer to a query
/// of [`Topic::Ranking`].
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct RankingRow {
    /// The driver's place in its class, from 1; 0 when the game gives none.
    pub position: u32,
    /// The driver's name, as the game's pages show it.
    pub name: String,
    /// The driver's nationality, 0 to 39: the number of a flag ([`RecordRow::nation`]).
    pub nation: u32,
    /// The car's id ([`CarRecord::id`]); empty when the car is not one in force.
    pub car: String,
    /// The driver's class, 0 to 3; from 4 on, a category of the mods' cars in the game's
    /// championships.
    pub class: u32,
    /// `true` for a player's row, `false` for a driver the game drives.
    pub own: bool,
    /// The driver's time on the stage, in hundredths of a second; [`NO_TIME`] with no result.
    pub time_hundredths: u32,
    /// The driver's time over the rally so far, in hundredths of a second; [`NO_TIME`] with
    /// none.
    pub rally_time_hundredths: u32,
}

/// A level of the arcade: one record of the answer to a query of [`Topic::ArcadeLevels`].
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct ArcadeLevelRecord {
    /// The level's number, from 1: what
    /// [`CourseRef::ArcadeLevel`](crate::action::CourseRef::ArcadeLevel) takes.
    pub level: u32,
    /// The level's name as the level choice shows it (a rally's name).
    pub name: String,
    /// How many stages the level has.
    pub stages: u32,
    /// Whether the level can be started now (the game's levels open by winning the one before).
    pub open: bool,
    /// The key of the level's records (`arcade:` and the level's number): what
    /// [`StartSpec::records_key`](crate::action::StartSpec::records_key) may name.
    pub records_key: String,
}

/// What kind of value one of the game's options holds ([`GameOptionRecord::kind`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum OptionKind {
    /// 0 off, 1 on.
    Switch = 0,
    /// A number from the record's `min` to its `max`: a volume, a quality.
    Level = 1,
}

impl OptionKind {
    /// The kind of a code. `None` for a code no kind has.
    #[doc(hidden)]
    pub fn from_code(code: u8) -> Option<OptionKind> {
        match code {
            0 => Some(OptionKind::Switch),
            1 => Some(OptionKind::Level),
            _ => None,
        }
    }
}

/// Which of the game's options pages an option is on ([`GameOptionRecord::group`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum OptionGroup {
    /// The gameplay options: the steering, the gearbox's neutral, the saving.
    Gameplay = 0,
    /// The sound options: the volumes and the sound's switches.
    Sound = 1,
    /// The visual options: shadows, reflections, weather, and the like.
    Visual = 2,
}

impl OptionGroup {
    /// The group of a code. `None` for a code no group has.
    #[doc(hidden)]
    pub fn from_code(code: u8) -> Option<OptionGroup> {
        match code {
            0 => Some(OptionGroup::Gameplay),
            1 => Some(OptionGroup::Sound),
            2 => Some(OptionGroup::Visual),
            _ => None,
        }
    }
}

/// One of the game's own options and its value now: one record of the answer to a query of
/// [`Topic::GameOptions`].
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct GameOptionRecord {
    /// The option's name, in lower-case letters, digits and `_` (`race_music_volume`,
    /// `car_shadows`): what [`Action::SetGameOption`](crate::action::Action::SetGameOption)
    /// takes.
    pub name: String,
    /// The options page the option is on.
    pub group: OptionGroup,
    /// Whether the option is a switch or a level.
    pub kind: OptionKind,
    /// The least the value may be: 0.
    pub min: i64,
    /// The most the value may be: 1 for a switch, 64 for a volume, 3 for the audio quality.
    pub max: i64,
    /// The value now, `min` to `max`.
    pub value: i64,
}

/// One of the first player's driving actions and the key it is bound to: one record of the
/// answer to a query of [`Topic::Bindings`].
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct BindingRecord {
    /// The action's name: `left`, `right`, `accelerate`, `brake`, `gear_up`, `gear_down`,
    /// `handbrake`, `lights`, `camera`, `pause` or `reset`. What
    /// [`Action::CaptureKey`](crate::action::Action::CaptureKey) takes.
    pub action: String,
    /// The key's name, as the game's keys page shows it.
    pub key: String,
}

/// A slot of the game's list of saved games or of replays: one record of the answer to a query
/// of [`Topic::Slots`].
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct SlotRecord {
    /// The slot's number, from 0: what [`Action::LoadSlot`](crate::action::Action::LoadSlot),
    /// [`Action::SaveSlot`](crate::action::Action::SaveSlot) and
    /// [`Action::PlayReplay`](crate::action::Action::PlayReplay) take.
    pub slot: u32,
    /// The name the player gave it; empty for a slot that holds nothing.
    pub name: String,
    /// When it was saved, as `YYYY-MM-DD hh:mm`; empty for a slot that holds nothing.
    pub date: String,
    /// Whether the slot holds a file.
    pub taken: bool,
    /// Whether the player, and so a program, may save into the slot: `true` for the first
    /// hundred, `false` for the slots of the game's automatic saves after them.
    pub writable: bool,
}

/// The width of a text drawn in one of the game's fonts: one record of the answer to a query
/// of [`Topic::TextWidth`].
///
/// The letters of the game's fonts are not all as wide, and the game moves some pairs of
/// letters together, so only the game can tell how wide a text is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct TextWidthRecord {
    /// The width as thousandths of the height the text is drawn at: a text drawn `size` units
    /// high is `thousandths / 1000 * size` units wide ([`TextWidthRecord::units`]).
    pub thousandths: u32,
}

impl TextWidthRecord {
    /// The width of the text, in the units of a drawing, when it is drawn `size` units high.
    pub fn units(self, size: f32) -> f32 {
        self.thousandths as f32 / 1000.0 * size
    }

    #[doc(hidden)]
    pub fn write(&self, out: &mut Out) {
        out.u32(self.thousandths);
    }

    #[doc(hidden)]
    pub fn read(f: &mut Fields<'_>) -> Option<TextWidthRecord> {
        Some(TextWidthRecord {
            thousandths: f.u32()?,
        })
    }
}

fn write_texts(out: &mut Out, texts: &[String]) {
    out.count(texts.len());
    for t in texts {
        out.text(t);
    }
}

fn read_texts(f: &mut Fields<'_>) -> Option<Vec<String>> {
    let n = usize::from(f.u16()?);
    let mut texts = Vec::new();
    for _ in 0..n {
        texts.push(String::from(f.text()?));
    }
    Some(texts)
}

impl RallyRecord {
    #[doc(hidden)]
    pub fn write(&self, out: &mut Out) {
        out.text(&self.id).text(&self.name).count(self.stages.len());
        for stage in &self.stages {
            stage.write(out);
        }
        write_texts(out, &self.tags);
        out.text(&self.records_key)
            .text(&self.source)
            .u32(self.playable_in);
    }

    #[doc(hidden)]
    pub fn read(f: &mut Fields<'_>) -> Option<RallyRecord> {
        let id = String::from(f.text()?);
        let name = String::from(f.text()?);
        let n = usize::from(f.u16()?);
        let mut stages = Vec::new();
        for _ in 0..n {
            stages.push(StageRef::read(f)?);
        }
        Some(RallyRecord {
            id,
            name,
            stages,
            tags: read_texts(f)?,
            records_key: String::from(f.text()?),
            source: String::from(f.text()?),
            playable_in: f.u32()?,
        })
    }
}

impl StageRecord {
    #[doc(hidden)]
    pub fn write(&self, out: &mut Out) {
        out.u32(self.place)
            .text(&self.name)
            .u32(self.length_m)
            .text(&self.country)
            .text(&self.map_picture)
            .bool(self.forwards)
            .bool(self.backwards)
            .text(&self.id);
    }

    #[doc(hidden)]
    pub fn read(f: &mut Fields<'_>) -> Option<StageRecord> {
        Some(StageRecord {
            place: f.u32()?,
            name: String::from(f.text()?),
            length_m: f.u32()?,
            country: String::from(f.text()?),
            map_picture: String::from(f.text()?),
            forwards: f.bool()?,
            backwards: f.bool()?,
            id: String::from(f.text()?),
        })
    }
}

impl CarRecord {
    #[doc(hidden)]
    pub fn write(&self, out: &mut Out) {
        out.text(&self.id)
            .text(&self.name)
            .text(&self.class)
            .u8(self.drive)
            .text(&self.image)
            .u32(self.power_hp)
            .u32(self.mass_kg)
            .bool(self.secret);
    }

    #[doc(hidden)]
    pub fn read(f: &mut Fields<'_>) -> Option<CarRecord> {
        Some(CarRecord {
            id: String::from(f.text()?),
            name: String::from(f.text()?),
            class: String::from(f.text()?),
            drive: f.u8()?,
            image: String::from(f.text()?),
            power_hp: f.u32()?,
            mass_kg: f.u32()?,
            secret: f.bool()?,
        })
    }
}

impl ModRecord {
    #[doc(hidden)]
    pub fn write(&self, out: &mut Out) {
        out.text(&self.id)
            .text(&self.name)
            .text(&self.version)
            .text(&self.author)
            .bool(self.enabled)
            .bool(self.in_force);
    }

    #[doc(hidden)]
    pub fn read(f: &mut Fields<'_>) -> Option<ModRecord> {
        Some(ModRecord {
            id: String::from(f.text()?),
            name: String::from(f.text()?),
            version: String::from(f.text()?),
            author: String::from(f.text()?),
            enabled: f.bool()?,
            in_force: f.bool()?,
        })
    }
}

impl RecordRow {
    #[doc(hidden)]
    pub fn write(&self, out: &mut Out) {
        out.text(&self.name)
            .u32(self.figure)
            .u32(self.nation)
            .text(&self.car)
            .bool(self.own);
    }

    #[doc(hidden)]
    pub fn read(f: &mut Fields<'_>) -> Option<RecordRow> {
        Some(RecordRow {
            name: String::from(f.text()?),
            figure: f.u32()?,
            nation: f.u32()?,
            car: String::from(f.text()?),
            own: f.bool()?,
        })
    }
}

impl StandingRow {
    #[doc(hidden)]
    pub fn write(&self, out: &mut Out) {
        out.u32(self.position)
            .text(&self.name)
            .u32(self.nation)
            .text(&self.car)
            .u32(self.class)
            .bool(self.own);
        for v in self.overall.iter().chain(&self.stages) {
            out.u32(*v);
        }
    }

    #[doc(hidden)]
    pub fn read(f: &mut Fields<'_>) -> Option<StandingRow> {
        let position = f.u32()?;
        let name = String::from(f.text()?);
        let nation = f.u32()?;
        let car = String::from(f.text()?);
        let class = f.u32()?;
        let own = f.bool()?;
        let mut overall = [0; 7];
        for v in &mut overall {
            *v = f.u32()?;
        }
        let mut stages = [0; 7];
        for v in &mut stages {
            *v = f.u32()?;
        }
        Some(StandingRow {
            position,
            name,
            nation,
            car,
            class,
            own,
            overall,
            stages,
        })
    }
}

impl ArcadeLevelRecord {
    #[doc(hidden)]
    pub fn write(&self, out: &mut Out) {
        out.u32(self.level)
            .text(&self.name)
            .u32(self.stages)
            .bool(self.open)
            .text(&self.records_key);
    }

    #[doc(hidden)]
    pub fn read(f: &mut Fields<'_>) -> Option<ArcadeLevelRecord> {
        Some(ArcadeLevelRecord {
            level: f.u32()?,
            name: String::from(f.text()?),
            stages: f.u32()?,
            open: f.bool()?,
            records_key: String::from(f.text()?),
        })
    }
}

impl GameOptionRecord {
    #[doc(hidden)]
    pub fn write(&self, out: &mut Out) {
        out.text(&self.name)
            .u8(self.group as u8)
            .u8(self.kind as u8)
            .i64(self.min)
            .i64(self.max)
            .i64(self.value);
    }

    #[doc(hidden)]
    pub fn read(f: &mut Fields<'_>) -> Option<GameOptionRecord> {
        Some(GameOptionRecord {
            name: String::from(f.text()?),
            group: OptionGroup::from_code(f.u8()?)?,
            kind: OptionKind::from_code(f.u8()?)?,
            min: f.i64()?,
            max: f.i64()?,
            value: f.i64()?,
        })
    }
}

impl BindingRecord {
    #[doc(hidden)]
    pub fn write(&self, out: &mut Out) {
        out.text(&self.action).text(&self.key);
    }

    #[doc(hidden)]
    pub fn read(f: &mut Fields<'_>) -> Option<BindingRecord> {
        Some(BindingRecord {
            action: String::from(f.text()?),
            key: String::from(f.text()?),
        })
    }
}

impl SlotRecord {
    #[doc(hidden)]
    pub fn write(&self, out: &mut Out) {
        out.u32(self.slot)
            .text(&self.name)
            .text(&self.date)
            .bool(self.taken)
            .bool(self.writable);
    }

    #[doc(hidden)]
    pub fn read(f: &mut Fields<'_>) -> Option<SlotRecord> {
        Some(SlotRecord {
            slot: f.u32()?,
            name: String::from(f.text()?),
            date: String::from(f.text()?),
            taken: f.bool()?,
            writable: f.bool()?,
        })
    }
}

impl RankingRow {
    #[doc(hidden)]
    pub fn write(&self, out: &mut Out) {
        out.u32(self.position)
            .text(&self.name)
            .u32(self.nation)
            .text(&self.car)
            .u32(self.class)
            .bool(self.own)
            .u32(self.time_hundredths)
            .u32(self.rally_time_hundredths);
    }

    #[doc(hidden)]
    pub fn read(f: &mut Fields<'_>) -> Option<RankingRow> {
        Some(RankingRow {
            position: f.u32()?,
            name: String::from(f.text()?),
            nation: f.u32()?,
            car: String::from(f.text()?),
            class: f.u32()?,
            own: f.bool()?,
            time_hundredths: f.u32()?,
            rally_time_hundredths: f.u32()?,
        })
    }
}

impl ModeRecord {
    #[doc(hidden)]
    pub fn write(&self, out: &mut Out) {
        out.u32(self.mode.code())
            .text(&self.name)
            .u16(self.modifier_min)
            .u16(self.modifier_max)
            .u8(self.max_players)
            .u8(self.max_opponents)
            .bool(self.allows_stage_lists);
    }

    #[doc(hidden)]
    pub fn read(f: &mut Fields<'_>) -> Option<ModeRecord> {
        let mode = Mode::from_code(f.u32()?)?;
        let name = String::from(f.text()?);
        Some(ModeRecord {
            mode,
            name,
            modifier_min: f.u16()?,
            modifier_max: f.u16()?,
            max_players: f.u8()?,
            max_opponents: f.u8()?,
            allows_stage_lists: f.bool()?,
        })
    }
}

impl SettingRecord {
    #[doc(hidden)]
    pub fn write(&self, out: &mut Out) {
        out.text(&self.id).u8(self.kind as u8).i64(self.value);
    }

    #[doc(hidden)]
    pub fn read(f: &mut Fields<'_>) -> Option<SettingRecord> {
        Some(SettingRecord {
            id: String::from(f.text()?),
            kind: SettingKind::from_code(f.u8()?)?,
            value: f.i64()?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    /// Writes with `write`, reads with `read`, and checks the round trip, that every cut is refused
    /// and that a newer version may carry more.
    fn check<T: PartialEq + core::fmt::Debug>(
        value: T,
        write: impl Fn(&T, &mut Out),
        read: impl Fn(&mut Fields<'_>) -> Option<T>,
    ) {
        let mut out = Out::new(1);
        write(&value, &mut out);
        let bytes = out.finish().unwrap();
        let mut rec = Rec::open(&bytes).unwrap();
        assert_eq!(read(&mut rec.fields), Some(value));
        assert!(rec.ends(1));
        for cut in 2..bytes.len() {
            assert_eq!(
                read(&mut Rec::open(&bytes[..cut]).unwrap().fields),
                None,
                "cut at {cut} of {}",
                bytes.len()
            );
        }
        let mut longer = bytes.clone();
        longer[0] = 2;
        longer.push(0xAB);
        let mut rec = Rec::open(&longer).unwrap();
        assert!(read(&mut rec.fields).is_some());
        assert!(rec.ends(1), "a newer version may append");
    }

    #[test]
    fn the_most_settings_a_mod_has_fit_the_room_their_query_takes() {
        let mut block = crate::block::BlockWriter::new();
        let longest = "s".repeat(crate::limits::MAX_NAME_BYTES);
        for _ in 0..crate::limits::MAX_MOD_SETTINGS {
            let mut out = Out::new(Topic::Settings.latest_version());
            SettingRecord::new(&longest, SettingKind::Slider, i64::MIN).write(&mut out);
            block
                .record(Topic::Settings.answer_tag(), &out.finish().unwrap())
                .unwrap();
        }
        let bytes = block.finish();
        assert!(bytes.len() <= crate::limits::MAX_SETTINGS_ANSWER_BYTES);
        let read = read_answer_of::<SettingRecord>(&bytes).unwrap();
        assert_eq!(read.len(), crate::limits::MAX_MOD_SETTINGS);
        let settings = Settings::new(read);
        assert_eq!(settings.number(&longest), Some(i64::MIN));
        assert_eq!(settings.choice(&longest), None);
    }

    #[test]
    fn topics_have_codes_and_tags() {
        for (n, t) in Topic::ALL.into_iter().enumerate() {
            assert_eq!(Topic::from_code(t.code()), Some(t));
            for u in &Topic::ALL[..n] {
                assert_ne!(u.answer_tag(), t.answer_tag());
            }
            assert_eq!(t.latest_version(), 1);
        }
        assert_eq!(Topic::from_code(0), None);
    }

    #[test]
    fn a_text_width_scales_with_the_size() {
        let w = TextWidthRecord { thousandths: 4500 };
        assert_eq!(w.units(14.0), 63.0);
        assert_eq!(w.units(28.0), 126.0);
    }

    #[test]
    fn query_args_round_trip() {
        check(
            QueryArgs {
                ids: vec!["game:3".into(), "x:y".into()],
                ints: vec![-1, 5],
            },
            QueryArgs::write,
            QueryArgs::read,
        );
    }

    /// A stage's best times are asked for by the table, the stage's number and way, and the list.
    #[test]
    fn stage_times_name_the_table_the_stage_and_the_list() {
        assert_eq!(
            QueryArgs::stage_times(StageRef::new(41, true), false).ints,
            vec![RECORDS_STAGE_TIMES, 41, 1, STAGE_TIMES_NORMAL]
        );
        let time_trial = QueryArgs::stage_times(StageRef::new(500, false), true);
        assert_eq!(time_trial.ints, vec![2, 500, 0, 1]);
        assert!(time_trial.ids.is_empty());
    }

    #[test]
    fn content_records_round_trip() {
        check(
            RallyRecord {
                id: "game:3".into(),
                name: "Wales".into(),
                stages: vec![
                    StageRef {
                        place: 1,
                        backwards: false,
                    },
                    StageRef {
                        place: 2,
                        backwards: true,
                    },
                ],
                tags: vec!["gravel".into()],
                records_key: "game/3".into(),
                source: "game".into(),
                playable_in: Mode::SingleRally.bit() | Mode::Arcade.bit(),
            },
            RallyRecord::write,
            RallyRecord::read,
        );
        check(
            StageRecord {
                place: 4,
                name: "Stage".into(),
                length_m: 5000,
                country: "Wales".into(),
                map_picture: "maps\\w1.pcx".into(),
                forwards: true,
                backwards: false,
                id: "game:4".into(),
            },
            StageRecord::write,
            StageRecord::read,
        );
        check(
            CarRecord {
                id: "game:1".into(),
                name: "Car".into(),
                class: "A".into(),
                drive: 2,
                image: "cars\\1.pcx".into(),
                power_hp: 300,
                mass_kg: 1230,
                secret: true,
            },
            CarRecord::write,
            CarRecord::read,
        );
        check(
            ModeRecord {
                mode: Mode::TimeTrial,
                name: "Time trial".into(),
                modifier_min: 500,
                modifier_max: 2000,
                max_players: 4,
                max_opponents: 7,
                allows_stage_lists: true,
            },
            ModeRecord::write,
            ModeRecord::read,
        );
        check(
            SettingRecord::new("tyres", SettingKind::Choice, 1),
            SettingRecord::write,
            SettingRecord::read,
        );
        check(
            ModRecord {
                id: "a".into(),
                name: "A mod".into(),
                version: "1.2.0".into(),
                author: "Me".into(),
                enabled: true,
                in_force: false,
            },
            ModRecord::write,
            ModRecord::read,
        );
        check(
            RecordRow {
                name: "Makinen".into(),
                figure: 6231,
                nation: 7,
                car: "game:2".into(),
                own: true,
            },
            RecordRow::write,
            RecordRow::read,
        );
        check(
            StandingRow {
                position: 2,
                name: "Sainz".into(),
                nation: 3,
                car: "game:7".into(),
                class: 1,
                own: false,
                overall: [1, 2, 3, 4, 5, 6, 21],
                stages: [7, 6, 5, 4, 3, 2, 27],
            },
            StandingRow::write,
            StandingRow::read,
        );
        check(
            RankingRow {
                position: 1,
                name: "Auriol".into(),
                nation: 5,
                car: "game:3".into(),
                class: 0,
                own: false,
                time_hundredths: 6258,
                rally_time_hundredths: 18000,
            },
            RankingRow::write,
            RankingRow::read,
        );
        check(
            ArcadeLevelRecord {
                level: 3,
                name: "Finland".into(),
                stages: 6,
                open: false,
                records_key: "arcade:3".into(),
            },
            ArcadeLevelRecord::write,
            ArcadeLevelRecord::read,
        );
        check(
            GameOptionRecord {
                name: "general_volume".into(),
                group: OptionGroup::Sound,
                kind: OptionKind::Level,
                min: 0,
                max: 64,
                value: 40,
            },
            GameOptionRecord::write,
            GameOptionRecord::read,
        );
        check(
            BindingRecord {
                action: "accelerate".into(),
                key: "Up".into(),
            },
            BindingRecord::write,
            BindingRecord::read,
        );
        check(
            SlotRecord {
                slot: 4,
                name: "My race".into(),
                date: "2026-12-14 09:30".into(),
                taken: true,
                writable: true,
            },
            SlotRecord::write,
            SlotRecord::read,
        );
        check(
            TextWidthRecord { thousandths: 4210 },
            TextWidthRecord::write,
            TextWidthRecord::read,
        );
    }
}
