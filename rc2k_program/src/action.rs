//! The verbs: what a program may ask the game to do, once, in answer to a player's pick.
//!
//! The list is closed. Starting a race is the one verb with consequences for play: the game turns
//! the description (`StartSpec`) into a race itself, looking every id up again at that moment and
//! checking every field against the mode's allowed set, and records it as the race's description.

use crate::block::Fields;
use crate::event::ActionRights;
use crate::limits::{DAMAGE_GAUGES, MODIFIER_NEUTRAL, WHEELS};
use crate::picker::CarPicker;
use crate::wire::Out;
use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;

/// A message box's look.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum MessageKind {
    Info = 0,
    Warning = 1,
}

impl MessageKind {
    pub fn from_code(code: u8) -> Option<MessageKind> {
        match code {
            0 => Some(MessageKind::Info),
            1 => Some(MessageKind::Warning),
            _ => None,
        }
    }
}

/// The modes a race may be started in. The codes are part of the API.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u32)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum Mode {
    SingleRally = 1,
    TimeTrial = 2,
    Arcade = 3,
}

impl Mode {
    pub const ALL: [Mode; 3] = [Mode::SingleRally, Mode::TimeTrial, Mode::Arcade];

    pub const fn code(self) -> u32 {
        self as u32
    }

    pub fn from_code(code: u32) -> Option<Mode> {
        Self::ALL.into_iter().find(|m| m.code() == code)
    }

    /// The mode's bit in a mask of modes (`1 << (code - 1)`).
    pub const fn bit(self) -> u32 {
        1 << (self as u32 - 1)
    }
}

/// A stage of a stage list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct StageRef {
    /// The game's course number or a mod stage's number.
    pub place: u32,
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

/// Where a race's course comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum CourseRef {
    /// A whole rally the game has (by id): its stages in order with the service between them, the
    /// field (`opponents`) ranked over the rally after each stage, as the championship runs a
    /// rally. The program is told of each stage (`stage.finished`) and of the rally's end
    /// (`rally.finished`).
    Rally(String),
    /// One stage of a rally the game has (by id and number, 1 for the first): a race of its
    /// own, the whole event (`race.finished`).
    RallyStage { rally: String, stage: u32 },
    /// One stage.
    Stage(StageRef),
    /// A rally made of these stages.
    Stages(Vec<StageRef>),
    /// A play handler of the program builds it, from these arguments.
    Source { handler: u32, args: Vec<u8> },
    /// A level of the arcade, numbered as the arcade's level choice counts them (1 for its first
    /// item, 2 to 6 for the game's other levels, 7 on for the mods' levels; the `ArcadeLevels` query
    /// lists them). Only with `Mode::Arcade`, and `Mode::Arcade` takes no other course: the game's
    /// own arcade flow runs from that level.
    ArcadeLevel(u32),
}

/// Bounded multipliers on a car's figures, in thousandths (1000 leaves it as it is).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct Modifiers {
    pub power: u16,
    pub grip: u16,
    pub brakes: u16,
    pub mass: u16,
    pub durability: u16,
}

impl Modifiers {
    /// The car as it is.
    pub const NEUTRAL: Modifiers = Modifiers {
        power: MODIFIER_NEUTRAL,
        grip: MODIFIER_NEUTRAL,
        brakes: MODIFIER_NEUTRAL,
        mass: MODIFIER_NEUTRAL,
        durability: MODIFIER_NEUTRAL,
    };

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

/// What a car starts the race with.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct StartState {
    /// The damage gauges, in the game's own terms: none, or all of them.
    pub damage: Vec<u32>,
    /// The wear of each tyre (0 to 100), or none.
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

/// A player's car and what is done to it.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct PlayerSpec {
    /// The car's id.
    pub car: String,
    /// Setup items: (the game's item number, the value). The game's limits apply.
    pub setup: Vec<(u8, i32)>,
    pub modifiers: Modifiers,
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

/// The conditions of the race, the ones the game has; `None` leaves the mode's own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct Environment {
    pub weather: Option<u8>,
    pub time_of_day: Option<u8>,
    pub surface: Option<u8>,
    pub laps: Option<u8>,
}

/// The other cars.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct Opponents {
    /// The cars' ids, one per opponent.
    pub cars: Vec<String>,
    /// 0 to `MAX_SKILL`.
    pub skill: u8,
}

impl Opponents {
    /// One opponent for each id of `cars`, all of skill `skill` (0 to `MAX_SKILL`).
    pub fn new(cars: Vec<String>, skill: u8) -> Opponents {
        Opponents { cars, skill }
    }
}

/// The rules; `None` leaves the mode's own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct Rules {
    pub damage_level: Option<u8>,
    pub assists: Option<u8>,
    pub difficulty: Option<u8>,
    pub retire_on_quit: Option<bool>,
}

/// The whole description of a race a program asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct StartSpec {
    pub mode: Mode,
    pub course: CourseRef,
    pub players: Vec<PlayerSpec>,
    pub environment: Environment,
    pub opponents: Option<Opponents>,
    pub rules: Rules,
    /// The key the race's times are kept under.
    pub records_key: String,
    /// Echoed back in the race's events.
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

/// The closed list of verbs.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum Action {
    /// Nothing happens.
    Nothing,
    /// The game's message box, titled with the mod's name.
    ShowMessage { text: String, kind: MessageKind },
    /// A page of the program's (`page.build` is called for it).
    OpenPage(u32),
    /// The page on top closes.
    ClosePage,
    /// The mod's own settings page.
    OpenModSettings,
    /// One of the mod's own settings.
    SetOwnSetting { name: String, value: i64 },
    /// A race.
    StartRace(Box<StartSpec>),
    /// The stage editor opened on one of the mod's editor modes and a target its program builds the
    /// course of. Only from the pick of a menu entry, only in the menus.
    OpenEditor { mode: String, target: String },
    /// Repairs parts of the car at the service of a program's rally: bit `n` of the mask is the
    /// part `n` of `limits::SERVICE_PARTS`, whose damage and wear are gone. Only from a page
    /// opened by `rally.service`.
    RepairParts(u16),
    /// Sets one of the car's setups at the service of a program's rally: its place in
    /// `service::SETUPS` and the value (0 to the setup's most). Only from a page opened by
    /// `rally.service`.
    SetSetup { setup: u8, value: u32 },
    /// The game's car choice screen, with these cars; the program is then told what the player
    /// chose (`car.picked`). Only from a pick or a page's event.
    PickCar(Box<CarPicker>),
    /// Sets one of the game's options (`GameOptions` lists them) as the player would on the
    /// game's options pages: the choice is the player's own and stays after the program. Only
    /// from a page's event.
    SetGameOption { name: String, value: i64 },
    /// The player presses the key the action is to be bound to, and the game's own redefining
    /// takes it (`Bindings` lists the actions); the program never sees the key. Only from a page's
    /// event.
    CaptureKey { action: String },
    /// Loads the saved game in the slot and plays on from where it stands, as the game's load
    /// screen does. Only from a page's event.
    LoadSlot { slot: u32 },
    /// Saves into the slot, under the name, as the game's save screens do. Only from a page's
    /// event.
    SaveSlot {
        kind: SlotKind,
        slot: u32,
        name: String,
    },
    /// Plays the replay in the slot with the game's replay viewer. Only from a page's event.
    PlayReplay { slot: u32 },
}

/// What a slot of the game's lists holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum SlotKind {
    SavedGame = 0,
    Replay = 1,
}

impl SlotKind {
    pub fn from_code(code: u8) -> Option<SlotKind> {
        match code {
            0 => Some(SlotKind::SavedGame),
            1 => Some(SlotKind::Replay),
            _ => None,
        }
    }
}

/// An action's verb.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum Verb {
    Nothing = 0,
    ShowMessage = 1,
    OpenPage = 2,
    ClosePage = 3,
    OpenModSettings = 4,
    SetOwnSetting = 5,
    StartRace = 6,
    OpenEditor = 7,
    RepairParts = 8,
    SetSetup = 9,
    PickCar = 10,
    SetGameOption = 11,
    CaptureKey = 12,
    LoadSlot = 13,
    SaveSlot = 14,
    PlayReplay = 15,
}

impl Verb {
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

    pub fn from_code(code: u8) -> Option<Verb> {
        Self::ALL.into_iter().find(|v| *v as u8 == code)
    }

    /// Whether an event with these `rights` may return the verb.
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

    /// Whether only the event of a page's widget may ask for the verb: it changes what the player
    /// owns (options, keys, saves), so it follows a widget the player worked.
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

    /// The output block of a call that answers with an action (a program's side).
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
