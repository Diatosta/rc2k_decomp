//! The `query` import: read-only snapshots of what the game has (content, the player's progress).
//!
//! A query names a topic, the newest version of its records the caller understands, and a few
//! arguments (ids, small numbers). The answer is a block of records, one per item, each starting
//! with its own version: the game answers the highest version it has that is not above the one
//! asked for, and a newer version of a record only appends fields.

use crate::action::{Mode, StageRef};
use crate::block::Fields;
use crate::event::Class;
use crate::tags::query as tag;
use crate::wire::{Out, Rec};
use alloc::string::String;
use alloc::vec::Vec;

/// A topic. The codes are part of the API.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u32)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum Topic {
    /// The rallies of the game and of the mods, one list, in the order the menus show them.
    Rallies = 1,
    Stages = 2,
    Cars = 3,
    /// The modes and what a start may set in each.
    Modes = 4,
    /// The mod's own settings and the game's gameplay options a start may name.
    Settings = 5,
    /// Where the menus are now.
    MenuState = 6,
    /// How wide texts are drawn in one of the game's fonts (`TextWidthRecord`): the ids are the
    /// texts, the one number is the font (as a draw list names it).
    TextWidth = 7,
    /// A car's service table (`service::ServiceTable`): the ids are the car, one id.
    ServiceTable = 8,
    /// The mods installed, switched on or off (`ModRecord`), in the Mods page's order.
    Mods = 9,
    /// A table of the game's best scores (`RecordRow`): the ints are the table (0 the best scores,
    /// 1 the arcade levels' scores) and its group (0 to 4, or the level 0 to 6), the first ten
    /// rows of it.
    Records = 10,
    /// The championship's standings, the history of its six rounds (`StandingRow`), one row for
    /// each driver; an int names the class to keep (none: every class).
    Standings = 11,
    /// The ranked times of the race or rally shown now (`RankingRow`), one row for each driver of
    /// the field; an int names the class to keep (none: every class).
    Ranking = 12,
    /// The arcade's levels in the order of its level choice (`ArcadeLevelRecord`): the levels a
    /// race of `Mode::Arcade` may be started at.
    ArcadeLevels = 13,
    /// The game's options a program may set (`GameOptionRecord`), with their values now: the
    /// gameplay options, the sound volumes and the visual preferences of the game's options pages.
    GameOptions = 14,
    /// The keys the player drives with now (`BindingRecord`): what each action is bound to, by the
    /// key's name.
    Bindings = 15,
    /// The saved games or replays the game lists (`SlotRecord`); the one number is the kind (0 saved
    /// games, 1 replays).
    Slots = 16,
}

/// Which handlers may ask a topic.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum Availability {
    /// Presentation and play handlers: a function of the mod set and the settings, which a replay
    /// already holds.
    Static,
    /// Presentation handlers only.
    PresentationOnly,
}

impl Topic {
    pub const ALL: [Topic; 16] = [
        Topic::Rallies,
        Topic::Stages,
        Topic::Cars,
        Topic::Modes,
        Topic::Settings,
        Topic::MenuState,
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

    pub const fn code(self) -> u32 {
        self as u32
    }

    pub fn from_code(code: u32) -> Option<Topic> {
        Self::ALL.into_iter().find(|t| t.code() == code)
    }

    pub const fn availability(self) -> Availability {
        match self {
            Topic::Rallies | Topic::Stages | Topic::Cars | Topic::Modes | Topic::Settings => {
                Availability::Static
            }
            _ => Availability::PresentationOnly,
        }
    }

    /// Whether a handler of `class` may ask the topic.
    pub const fn allowed_in(self, class: Class) -> bool {
        match (self.availability(), class) {
            (Availability::Static, _) => true,
            (Availability::PresentationOnly, Class::Presentation) => true,
            (Availability::PresentationOnly, Class::Play) => false,
        }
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
            Topic::MenuState => tag::ANSWER_MENU_STATE,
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
/// | [`MenuState`] | [`Topic::MenuState`] |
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
answer_of!(Topic::MenuState, MenuState);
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
}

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

/// A rally.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct RallyRecord {
    /// `game:3` or `modid:name`.
    pub id: String,
    pub name: String,
    pub stages: Vec<StageRef>,
    /// Surface and class tags.
    pub tags: Vec<String>,
    pub records_key: String,
    /// `game`, or the mod's id.
    pub source: String,
    /// The modes it may be played in, as a mask of `Mode::bit`.
    pub playable_in: u32,
}

/// A stage.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct StageRecord {
    pub place: u32,
    pub name: String,
    pub length_m: u32,
    pub country: String,
    /// The map's picture, by its game path.
    pub map_picture: String,
    pub forwards: bool,
    pub backwards: bool,
}

/// A car's public figures.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct CarRecord {
    pub id: String,
    pub name: String,
    pub class: String,
    /// 0 two driven wheels (the front, in every such car of the game), 1 any other drive, 2 all
    /// four wheels.
    pub drive: u8,
    pub image: String,
    pub power_hp: u32,
    pub mass_kg: u32,
}

/// A mode and what a start in it may set.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct ModeRecord {
    pub mode: Mode,
    pub name: String,
    /// The bounds of a modifier, in thousandths.
    pub modifier_min: u16,
    pub modifier_max: u16,
    pub max_players: u8,
    pub max_opponents: u8,
    pub allows_stage_lists: bool,
}

/// A setting's value as the player set it now.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct SettingRecord {
    /// Whether it is the mod's own (else one of the game's gameplay options).
    pub own: bool,
    pub name: String,
    /// `course_builder::SETTING_*`.
    pub kind: u8,
    pub value: i64,
}

/// Where the menus are.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct MenuState {
    /// The page open now (0 for a game page).
    pub page: u32,
    /// The key of the entry the player is on, empty for none.
    pub entry: String,
    pub players: u8,
    /// The cars chosen so far.
    pub cars: Vec<String>,
}

/// A mod installed.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct ModRecord {
    pub id: String,
    pub name: String,
    pub version: String,
    pub author: String,
    /// The mod's switch on the Mods page.
    pub enabled: bool,
    /// Whether its files are in use now (a switched on mod that passed its checks).
    pub in_force: bool,
}

/// A row of a table of the game's best scores: the driver and what ranks it.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct RecordRow {
    /// The name as the game's pages show it (the Latin-1 letters of its font).
    pub name: String,
    /// A score, or a time in hundredths of a second.
    pub figure: u32,
    /// The nationality, 0 to 39 (a `Flag` cell of a page).
    pub nation: u32,
    /// The car's id (`game:N`); empty for a car the game's tables do not name.
    pub car: String,
    /// The row is the player's own, made in this event.
    pub own: bool,
}

/// A driver of the championship's standings.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct StandingRow {
    /// The place in the standings of the driver's class, from 1.
    pub position: u32,
    pub name: String,
    pub nation: u32,
    pub car: String,
    /// The class (0 to 3).
    pub class: u32,
    /// A player's, not a computer driver's.
    pub own: bool,
    /// The points of the six rounds' overall results, then their total.
    pub overall: [u32; 7],
    /// The points of the six rounds' stage results, then their total.
    pub stages: [u32; 7],
}

/// The time (in hundredths of a second) the game ranks a driver with when the driver has no
/// result: retired, crashed out or left. It is the `time` and `rally_time` of such a driver's
/// `RankingRow`; a page shows it as a word, not as a clock.
pub const NO_TIME: u32 = 3_600_000;

/// A driver of the ranked times of the race or rally shown now.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct RankingRow {
    /// The place in the driver's class, from 1; 0 when the game gives none.
    pub position: u32,
    pub name: String,
    pub nation: u32,
    pub car: String,
    pub class: u32,
    pub own: bool,
    /// The driver's time in hundredths of a second on the stage (`NO_TIME` with no result).
    pub time: u32,
    /// The driver's time over the rally so far, in hundredths of a second (`NO_TIME` with none).
    pub rally_time: u32,
}

/// A level of the arcade.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct ArcadeLevelRecord {
    /// The level as `CourseRef::ArcadeLevel` names it.
    pub level: u32,
    /// The level's name as the level choice shows it (a rally's name).
    pub name: String,
    /// How many stages the level has.
    pub stages: u32,
    /// Whether the level can be started now (the game's levels open by winning the one before).
    pub open: bool,
    /// The key the level's scores are kept under, which a race of the level names.
    pub records_key: String,
}

/// What kind of value a game option holds.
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
    pub fn from_code(code: u8) -> Option<OptionKind> {
        match code {
            0 => Some(OptionKind::Switch),
            1 => Some(OptionKind::Level),
            _ => None,
        }
    }
}

/// Which options page of the game an option is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum OptionGroup {
    Gameplay = 0,
    Sound = 1,
    Visual = 2,
}

impl OptionGroup {
    pub fn from_code(code: u8) -> Option<OptionGroup> {
        match code {
            0 => Some(OptionGroup::Gameplay),
            1 => Some(OptionGroup::Sound),
            2 => Some(OptionGroup::Visual),
            _ => None,
        }
    }
}

/// One of the game's options and its value now.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct GameOptionRecord {
    /// The name `SetGameOption` takes (lower-case letters, digits and `_`).
    pub name: String,
    pub group: OptionGroup,
    pub kind: OptionKind,
    pub min: i64,
    pub max: i64,
    pub value: i64,
}

/// An action of the player's driving controls and the key it is bound to.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct BindingRecord {
    /// The action's id, as `CaptureKey` names it.
    pub action: String,
    /// The key's name as the game's keys page shows it.
    pub key: String,
}

/// A saved game or a replay in the game's list.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct SlotRecord {
    /// The slot as `LoadSlot`, `SaveSlot` and `PlayReplay` name it.
    pub slot: u32,
    /// The name the player gave it; empty for a slot that holds nothing.
    pub name: String,
    /// When it was saved, as `YYYY-MM-DD hh:mm`; empty for a slot that holds nothing.
    pub date: String,
    /// Whether the slot holds a file.
    pub taken: bool,
    /// Whether the player saves into the slot (the Auto slots only hold what the game saved).
    pub writable: bool,
}

/// The width of a text drawn in a game font, as a share of the height of its line: what the
/// text's width in HUD units is when it is drawn `size` units high is `thousandths / 1000 * size`.
/// The fonts' letters are not all as wide (and the game moves some pairs together), so only the
/// game can tell; the width follows the language the texts are in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct TextWidthRecord {
    pub thousandths: u32,
}

impl TextWidthRecord {
    /// The width in HUD units of the text when drawn `size` units high.
    pub fn units(self, size: f32) -> f32 {
        self.thousandths as f32 / 1000.0 * size
    }

    #[doc(hidden)]
    pub fn write(&self, out: &mut Out) {
        out.u32(self.thousandths);
    }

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
            .bool(self.backwards);
    }

    pub fn read(f: &mut Fields<'_>) -> Option<StageRecord> {
        Some(StageRecord {
            place: f.u32()?,
            name: String::from(f.text()?),
            length_m: f.u32()?,
            country: String::from(f.text()?),
            map_picture: String::from(f.text()?),
            forwards: f.bool()?,
            backwards: f.bool()?,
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
            .u32(self.mass_kg);
    }

    pub fn read(f: &mut Fields<'_>) -> Option<CarRecord> {
        Some(CarRecord {
            id: String::from(f.text()?),
            name: String::from(f.text()?),
            class: String::from(f.text()?),
            drive: f.u8()?,
            image: String::from(f.text()?),
            power_hp: f.u32()?,
            mass_kg: f.u32()?,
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
            .u32(self.time)
            .u32(self.rally_time);
    }

    pub fn read(f: &mut Fields<'_>) -> Option<RankingRow> {
        Some(RankingRow {
            position: f.u32()?,
            name: String::from(f.text()?),
            nation: f.u32()?,
            car: String::from(f.text()?),
            class: f.u32()?,
            own: f.bool()?,
            time: f.u32()?,
            rally_time: f.u32()?,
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
        out.bool(self.own)
            .text(&self.name)
            .u8(self.kind)
            .i64(self.value);
    }

    pub fn read(f: &mut Fields<'_>) -> Option<SettingRecord> {
        Some(SettingRecord {
            own: f.bool()?,
            name: String::from(f.text()?),
            kind: f.u8()?,
            value: f.i64()?,
        })
    }
}

impl MenuState {
    #[doc(hidden)]
    pub fn write(&self, out: &mut Out) {
        out.u32(self.page).text(&self.entry).u8(self.players);
        write_texts(out, &self.cars);
    }

    pub fn read(f: &mut Fields<'_>) -> Option<MenuState> {
        Some(MenuState {
            page: f.u32()?,
            entry: String::from(f.text()?),
            players: f.u8()?,
            cars: read_texts(f)?,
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
    fn topics_have_codes_tags_and_classes() {
        for (n, t) in Topic::ALL.into_iter().enumerate() {
            assert_eq!(Topic::from_code(t.code()), Some(t));
            for u in &Topic::ALL[..n] {
                assert_ne!(u.answer_tag(), t.answer_tag());
            }
            assert!(t.allowed_in(Class::Presentation));
            assert_eq!(
                t.allowed_in(Class::Play),
                t.availability() == Availability::Static
            );
            assert_eq!(t.latest_version(), 1);
        }
        assert_eq!(Topic::from_code(0), None);
        assert!(!Topic::MenuState.allowed_in(Class::Play));
        assert!(Topic::Rallies.allowed_in(Class::Play));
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
            SettingRecord {
                own: true,
                name: "tyres".into(),
                kind: 2,
                value: 1,
            },
            SettingRecord::write,
            SettingRecord::read,
        );
        check(
            MenuState {
                page: 3,
                entry: "joined:a".into(),
                players: 2,
                cars: vec!["game:1".into()],
            },
            MenuState::write,
            MenuState::read,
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
                time: 6258,
                rally_time: 18000,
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
