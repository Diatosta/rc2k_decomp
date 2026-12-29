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
//! | [`ActionRights::Notices`] | [`StageFinished`], [`RaceFinished`], [`RallyFinished`], [`RallyService`], [`SeriesProgress`] | [`Action::Nothing`], [`Action::ShowMessage`], [`Action::OpenPage`] |
//! | [`ActionRights::Pick`] | [`MenuPick`], [`CarPicked`], [`RaceRefused`], [`ScreenClosed`] | every verb but the five of the next row |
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
//! A stage can also be named by its number alone
//! ([`StageRecord::place`](crate::query::StageRecord::place)), each player's car set up and
//! given a gearbox:
//!
//! ```
//! use rc2k_program::action::{CourseRef, Gearbox, Mode, PlayerSpec, StageRef, StartSpec};
//!
//! // The game's stage 34, driven backwards, as a time trial.
//! let course = CourseRef::Stage(StageRef::new(34, true));
//! let mut player = PlayerSpec::new("game:4");
//! // Set-up values by their place: 1 is the tyre (0 slicks), 4 the brake balance (0 to 100).
//! player.setup = vec![(1, 0), (4, 60)];
//! player.gearbox = Some(Gearbox::Automatic);
//! let race = StartSpec::new(Mode::TimeTrial, course, player);
//! # let _ = race;
//! ```
//!
//! A race can be run in another look than its stage's own, and in rain or snow:
//!
//! ```
//! use rc2k_program::action::{CourseRef, Fall, FallKind, Look, Mode, PlayerSpec, StartSpec};
//!
//! // The game's stage 41 in the look of its stage 45, in heavy rain.
//! let course = CourseRef::Stage(rc2k_program::action::StageRef::new(41, false));
//! let mut race = StartSpec::new(Mode::TimeTrial, course, PlayerSpec::new("game:4"));
//! race.environment.look = Some(Look::OfStage(45));
//! race.environment.fall = Some(Fall::new(FallKind::Rain, 200));
//! # let _ = race;
//! ```
//!
//! # What the game starts today
//!
//! | Part of the description | Today |
//! | --- | --- |
//! | [`CourseRef::Rally`], [`CourseRef::RallyStage`], [`CourseRef::Stage`], [`CourseRef::ArcadeLevel`] | started |
//! | [`CourseRef::Stages`] | started: a rally made for the race from the list, run whole, with no records |
//! | [`CourseRef::Source`] | started: the course a mod's course builder makes of the stages, raced alone, with no records |
//! | [`CourseRef::Series`] | started: rallies made of the program's stages and services, run one after another as the game's championship, with the game's drivers, the series' points, no records |
//! | [`PlayerSpec::car`], [`PlayerSpec::gearbox`], [`PlayerSpec::start_state`] | applied |
//! | [`PlayerSpec::setup`] | applied; refused in [`Mode::Arcade`], which sets its cars up itself |
//! | [`Modifiers::power`], [`Modifiers::grip`], [`Modifiers::brakes`] | applied |
//! | [`Modifiers::durability`] | applied; 0 is refused (the least is [`DURABILITY_MIN`](crate::limits::DURABILITY_MIN)) |
//! | [`StartSpec::opponents`] | applied |
//! | [`StartSpec::environment`] ([`Environment::look`], [`Environment::fall`]) | applied, in every mode; a look of a stage that is not there, or a look file the mod does not have or that is not a stage's settings, is refused |
//!
//! "Refused" is [`Event::RaceRefused`](crate::event::Event::RaceRefused): the game starts
//! nothing, tells the program the reason in words, and the program goes on. The game never
//! starts a race that leaves a part of the description out.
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
//! [`SeriesProgress`]: crate::event::Event::SeriesProgress
//! [`ScreenClosed`]: crate::event::Event::ScreenClosed

use crate::block::Fields;
use crate::event::ActionRights;
use crate::limits::{DAMAGE_GAUGES, MODIFIER_NEUTRAL, WHEELS};
use crate::picker::CarPicker;
use crate::screen::ScreenSpec;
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
    /// players, a whole rally ([`CourseRef::Rally`]) for one player, or a series of rallies
    /// ([`CourseRef::Series`]) for 1 to 4 players taking turns.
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

/// One leg of a rally of a series ([`SeriesRally::legs`]): a stage, or a service area before the
/// next stage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum Leg {
    /// A stage, by its number and the way it is driven ([`StageRef`]).
    Stage(StageRef),
    /// A service area: the game's own service screen, where the player repairs the car and
    /// changes its set-up before the next stage, as in the game's championship. `minutes` is the
    /// time the service allows, 1 to [`MAX_SERVICE_MINUTES`](crate::limits::MAX_SERVICE_MINUTES)
    /// (the screen's "time available"). Work past it is allowed, and the next stage starts with
    /// a penalty for it, by the service area's own rule
    /// ([`service::penalty_seconds`](crate::service::penalty_seconds)).
    Service {
        /// The time the service allows, in minutes.
        minutes: u32,
    },
}

/// One rally of a series ([`Series::rallies`]): its name, its pictures and its legs in order.
///
/// Make it with [`SeriesRally::new`] and push the legs.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct SeriesRally {
    /// The rally's name on the game's screens (the stage details, the stage pages, the results):
    /// a `text:` key of the mod's language files or the words themselves, 1 to
    /// [`MAX_SERIES_NAME_CHARS`](crate::limits::MAX_SERIES_NAME_CHARS) characters.
    pub name: String,
    /// The picture of the rally's welcome screen, shown before its first stage as the game shows
    /// a rally's sponsor picture: a PNG of the mod's `programs/` folder, by its path in the mod
    /// (`programs/forest_welcome.png`), 800 by 600 pixels (another size is stretched to the
    /// screen). `None`: no welcome screen for this rally.
    pub picture: Option<String>,
    /// The speech played on the rally's welcome screen, as the game's co-driver names its own
    /// rallies there: a WAVE sound of the mod's `programs/` folder (`programs/forest_speech.wav`),
    /// mono, 16 bits, 8000 to 48000 samples a second, at most
    /// [`MAX_SPEECH_FILE_BYTES`](crate::limits::MAX_SPEECH_FILE_BYTES). It needs the welcome
    /// screen: a speech with no `picture` is refused. `None`: the screen is silent.
    ///
    /// A speech may be given in several languages, as the mod's texts are: its version in a
    /// language is the same path under that language's folder, `lang/<code>/` (the Portuguese
    /// of `programs/forest_speech.wav` is `lang/pt/programs/forest_speech.wav`). The game plays
    /// the version in the player's language, else in the mod's default language, else the file
    /// itself, else any other language's; one file with no language is enough.
    pub speech: Option<String>,
    /// The rally's head in the championship tables (the column of its points): a PNG of the
    /// mod's `programs/` folder, drawn in a box of 40 by 72 pixels of the 800 by 600 screen.
    /// `None`: the column has no head.
    pub logo: Option<String>,
    /// The game's finish scene shown at the end of this rally when the player won it (and at the
    /// series' end, after its last rally, when the player leads the series): the car driven up
    /// the finish ramp of the game's rally `game:N` for `Some(N)`, N from 0 to
    /// [`MAX_FINISH_SCENE`](crate::limits::MAX_FINISH_SCENE). `None`, which [`SeriesRally::new`]
    /// sets: the scene of the game's rally at the same place in its championship (the first
    /// rally of the series ends at the game's first rally's ramp).
    pub finish_scene: Option<u8>,
    /// The stages and the services, in the order they come: 1 to
    /// [`MAX_STAGE_LIST`](crate::limits::MAX_STAGE_LIST) stages, and at most one service before
    /// each stage (a service after the last stage is refused: the rally ends there). At most
    /// [`MAX_SERIES_LEGS`](crate::limits::MAX_SERIES_LEGS) legs.
    pub legs: Vec<Leg>,
}

impl SeriesRally {
    /// A rally called `name` (a `text:` key or words), with no pictures and no legs yet.
    pub fn new(name: impl Into<String>) -> SeriesRally {
        SeriesRally {
            name: name.into(),
            picture: None,
            speech: None,
            logo: None,
            finish_scene: None,
            legs: Vec::new(),
        }
    }

    /// How many stages the rally has: its [`Leg::Stage`] legs.
    pub fn stages(&self) -> usize {
        self.legs
            .iter()
            .filter(|leg| matches!(leg, Leg::Stage(_)))
            .count()
    }
}

/// A series of whole rallies, run one after another as the game runs its championship
/// ([`CourseRef::Series`]): each rally with its welcome, its stage details, its services and
/// stages, the results after each stage and the standings over the rally; after each rally the
/// points of the series' table go to every driver by place, in their class and overall, and the
/// game shows its class and overall championship tables, the finish of a player who won the
/// rally and the review menu; after the last rally the finish of a player who leads the series
/// and the end review.
///
/// The field is the game's own championship drivers (their names, nationalities, cars and the
/// times the game gives them on each stage) of the classes in [`Series::classes`]. The player
/// races in the class of the car.
///
/// Make it with [`Series::new`] and set the fields.
///
/// ```
/// use rc2k_program::action::{
///     CourseRef, Leg, Mode, PlayerSpec, Series, SeriesRally, StageRef, StartSpec,
/// };
///
/// // One rally: a 40 minute service, two stages of the game, a 15 minute service, a third.
/// let mut forest = SeriesRally::new("text:forest_rally");
/// forest.picture = Some("programs/forest_welcome.png".into());
/// // The co-driver's words on that welcome screen.
/// forest.speech = Some("programs/forest_speech.wav".into());
/// forest.legs = vec![
///     Leg::Service { minutes: 40 },
///     Leg::Stage(StageRef::new(41, false)),
///     Leg::Stage(StageRef::new(42, false)),
///     Leg::Service { minutes: 15 },
///     Leg::Stage(StageRef::new(43, false)),
/// ];
/// let mut series = Series::new(vec![forest]);
/// // The points by place: 10 for the winner, then 8, 6, 5, 4, 3, 2 and 1.
/// series.points = vec![10, 8, 6, 5, 4, 3, 2, 1];
/// let race = StartSpec::new(
///     Mode::SingleRally,
///     CourseRef::Series(Box::new(series)),
///     PlayerSpec::new("game:11"),
/// );
/// # let _ = race;
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct Series {
    /// The rallies, in the order they are run: 1 to
    /// [`MAX_SERIES_RALLIES`](crate::limits::MAX_SERIES_RALLIES).
    pub rallies: Vec<SeriesRally>,
    /// The points by place, the winner's first: the place `n` (from 1) scores `points[n - 1]`, a
    /// place past the list scores 0. The same table scores the class standings (each driver by
    /// its place in its class) and the overall standings (by its place among every driver), as
    /// the game's own championship does with its own table (20 for the winner, 19 for the second,
    /// down to 1 for the twentieth). 1 to [`MAX_SERIES_POINTS`](crate::limits::MAX_SERIES_POINTS)
    /// places, each at most [`MAX_PLACE_POINTS`](crate::limits::MAX_PLACE_POINTS).
    /// [`Series::new`] sets the game's table.
    pub points: Vec<u32>,
    /// The classes of the game's drivers that race (the class numbers of
    /// [`CarRecord::class`](crate::query::CarRecord::class), `class0` to `class3`, as 0 to 3),
    /// each once. The player's car must be of one of them. [`Series::new`] sets all four.
    pub classes: Vec<u8>,
    /// The picture of the series' welcome, shown before its first rally as the game shows its
    /// championship's welcome: a PNG of the mod's `programs/` folder, 800 by 600 pixels. `None`:
    /// no welcome.
    pub welcome: Option<String>,
    /// The speech played on the series' welcome, as the game's announcer opens its own
    /// championship: a WAVE sound of the mod's `programs/` folder, as
    /// [`SeriesRally::speech`] (in several languages as it may be). It needs the welcome: a
    /// speech with no `welcome` is refused.
    /// `None`: the welcome is silent.
    pub welcome_speech: Option<String>,
    /// The series' own best scores: at its end the game enters each player's points into the
    /// table [`SeriesScores::key`] of the mod, as its championship enters the best scores (each
    /// class's stage points, and the overall points), and the game's best scores page shows the
    /// table beside the game's own pages. The table is kept in the mod's own file
    /// (`var/mods/<id>/best_scores.toml`), never in the game's. `None`: the series keeps no
    /// best scores.
    pub best_scores: Option<SeriesScores>,
    /// Whether the players race together on one split screen, as the game's championship of two
    /// players on a split screen: each stage is one race of every player's car, each player's
    /// time going into the tables as when they take turns. It needs two to four players
    /// ([`StartSpec::players`]); with one the start is refused. The players' choice on
    /// [`GameScreen::Players`](crate::screen::GameScreen::Players) with
    /// [`PlayersScreen::split_screen`](crate::screen::PlayersScreen::split_screen) gives it. A
    /// [`Series::resume`] must be played the same way as the state was kept
    /// ([`SeriesProgressIn::split_screen`](crate::results::SeriesProgressIn::split_screen)).
    /// `false` (as [`Series::new`] sets): the players take turns, each alone on the screen.
    pub split_screen: bool,
    /// Where to go on from: the state a [`SeriesProgressIn`](crate::results::SeriesProgressIn)
    /// gave for this same series (the same rallies and legs), as it was given. `None`: the series
    /// starts at its first rally. A state that is not one the game made, or not of this series, is
    /// refused ([`Event::RaceRefused`](crate::event::Event::RaceRefused)). At most
    /// [`MAX_SERIES_STATE_BYTES`](crate::limits::MAX_SERIES_STATE_BYTES).
    pub resume: Option<Vec<u8>>,
}

/// The game's own championship's points by place: 20 for the winner, then one fewer for each
/// place down to 1 for the twentieth.
pub const GAME_POINTS: [u32; 20] = [
    20, 19, 18, 17, 16, 15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1,
];

impl Series {
    /// A series of `rallies`, scored with the game's own points ([`GAME_POINTS`]), with every
    /// class of drivers, no welcome and from its start.
    pub fn new(rallies: Vec<SeriesRally>) -> Series {
        Series {
            rallies,
            points: GAME_POINTS.to_vec(),
            classes: alloc::vec![0, 1, 2, 3],
            welcome: None,
            welcome_speech: None,
            best_scores: None,
            split_screen: false,
            resume: None,
        }
    }
}

/// The table of best scores a series enters its players' points into ([`Series::best_scores`]).
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct SeriesScores {
    /// The table's name among the mod's tables: 1 to
    /// [`MAX_RECORDS_KEY_BYTES`](crate::limits::MAX_RECORDS_KEY_BYTES) bytes of letters, digits
    /// and `_ - . /`, as a records key. Two series of one key share their table.
    pub key: String,
    /// The table's title on the best scores page, before the game's name of each page (the
    /// class, or the overall): a `text:` key of the mod's language files or the words, 1 to
    /// [`MAX_SERIES_NAME_CHARS`](crate::limits::MAX_SERIES_NAME_CHARS) characters. The words of the
    /// player's language at the series' end are kept.
    pub title: String,
}

impl SeriesScores {
    /// The table `key`, titled `title`.
    pub fn new(key: impl Into<String>, title: impl Into<String>) -> SeriesScores {
        SeriesScores {
            key: key.into(),
            title: title.into(),
        }
    }
}

const LEG_STAGE: u8 = 0;
const LEG_SERVICE: u8 = 1;

impl Series {
    fn write(&self, out: &mut Out) {
        out.count(self.rallies.len());
        for rally in &self.rallies {
            out.text(&rally.name);
            write_option_text(out, rally.picture.as_deref());
            write_option_text(out, rally.speech.as_deref());
            write_option_text(out, rally.logo.as_deref());
            out.option_u8(rally.finish_scene);
            out.count(rally.legs.len());
            for leg in &rally.legs {
                match leg {
                    Leg::Stage(stage) => {
                        out.u8(LEG_STAGE);
                        stage.write(out);
                    }
                    Leg::Service { minutes } => {
                        out.u8(LEG_SERVICE).u32(*minutes);
                    }
                }
            }
        }
        out.count(self.points.len());
        for points in &self.points {
            out.u32(*points);
        }
        out.count(self.classes.len());
        for class in &self.classes {
            out.u8(*class);
        }
        write_option_text(out, self.welcome.as_deref());
        write_option_text(out, self.welcome_speech.as_deref());
        match &self.best_scores {
            None => {
                out.bool(false);
            }
            Some(scores) => {
                out.bool(true).text(&scores.key).text(&scores.title);
            }
        }
        out.bool(self.split_screen);
        match &self.resume {
            None => {
                out.bool(false);
            }
            Some(state) => {
                out.bool(true).blob(state);
            }
        }
    }

    fn read(f: &mut Fields<'_>) -> Option<Series> {
        let n = usize::from(f.u16()?);
        let mut rallies = Vec::new();
        for _ in 0..n {
            let name = String::from(f.text()?);
            let picture = read_option_text(f)?;
            let speech = read_option_text(f)?;
            let logo = read_option_text(f)?;
            let finish_scene = f.option_u8()?;
            let legs_n = usize::from(f.u16()?);
            let mut legs = Vec::new();
            for _ in 0..legs_n {
                legs.push(match f.u8()? {
                    LEG_STAGE => Leg::Stage(StageRef::read(f)?),
                    LEG_SERVICE => Leg::Service { minutes: f.u32()? },
                    _ => return None,
                });
            }
            rallies.push(SeriesRally {
                name,
                picture,
                speech,
                logo,
                finish_scene,
                legs,
            });
        }
        let n = usize::from(f.u16()?);
        let mut points = Vec::new();
        for _ in 0..n {
            points.push(f.u32()?);
        }
        let n = usize::from(f.u16()?);
        let mut classes = Vec::new();
        for _ in 0..n {
            classes.push(f.u8()?);
        }
        let welcome = read_option_text(f)?;
        let welcome_speech = read_option_text(f)?;
        let best_scores = if f.bool()? {
            Some(SeriesScores {
                key: String::from(f.text()?),
                title: String::from(f.text()?),
            })
        } else {
            None
        };
        let split_screen = f.bool()?;
        let resume = if f.bool()? {
            Some(f.blob()?.to_vec())
        } else {
            None
        };
        Some(Series {
            rallies,
            points,
            classes,
            welcome,
            welcome_speech,
            best_scores,
            split_screen,
            resume,
        })
    }
}

pub(crate) fn write_option_text(out: &mut Out, text: Option<&str>) {
    match text {
        None => {
            out.bool(false);
        }
        Some(text) => {
            out.bool(true).text(text);
        }
    }
}

pub(crate) fn read_option_text(f: &mut Fields<'_>) -> Option<Option<String>> {
    Some(if f.bool()? {
        Some(String::from(f.text()?))
    } else {
        None
    })
}

/// What a race is driven on ([`StartSpec::course`]).
///
/// The game starts a race on every kind of course. What the game cannot start as described
/// (an id or a stage that is not there, a mode the course is not raced in) is refused
/// ([`Event::RaceRefused`](crate::event::Event::RaceRefused)), and the program goes on.
///
/// # A rally made for the race
///
/// [`CourseRef::Stages`] names no rally of the game: the game makes one in memory from the
/// list, for this race alone, and takes it away when the race is over. So does
/// [`CourseRef::Stage`] for a stage that no rally lists, and [`CourseRef::Source`], whose rally
/// is the one course a course builder makes. A made rally is in no menu of the game and in no
/// file. On the game's screens it has the name of the program's mod.
///
/// It has **no records**. [`StartSpec::records_key`] must be empty (any other key is refused).
/// The game's stage pages show made-up record holders and times for its stages, as for a rally
/// nobody has driven yet, made anew for each race; no time of the race is entered anywhere.
/// The program gets the times in the race's results
/// ([`RaceResults`](crate::results::RaceResults),
/// [`RallyResults`](crate::results::RallyResults)) and keeps what it wants of them itself.
///
/// The replay of a stage of a made rally is a replay of that stage: the player saves and plays
/// it as any other ([`Action::SaveSlot`], [`Action::PlayReplay`]), and it plays whether or not
/// the program is there. The replay keeps its stage (the number and the way), not the made
/// rally; the game's replay viewer shows no rally's name, for this replay or any other. The
/// replay of a built course keeps what the course was built by and from
/// ([`CourseRef::Source`] says what).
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
        /// Which stage of the rally, counted from 1; at most the number of stages the game's
        /// stage choice shows of the rally (a rally whose course a program builds shows one).
        stage: u32,
    },
    /// One stage by its number and the way it is driven, as a race of its own: the race
    /// [`CourseRef::RallyStage`] starts, without the program having to know which rally the
    /// stage is in. In [`Mode::SingleRally`] and [`Mode::TimeTrial`].
    ///
    /// The game looks for the stage in the rallies of its stage choice, the game's own first
    /// and then the mods' in their order, and starts it in the first rally that lists it
    /// ([`RallyRecord::stages`](crate::query::RallyRecord::stages)); a stage of the game is
    /// always found in the game's own rally. Every stage of a rally can be driven both ways:
    /// the way the rally lists it in the stage choice's first set, and the other way in its
    /// second set. The race's records are those of that rally and set
    /// ([`StartSpec::records_key`] may name that rally's key, or be empty).
    ///
    /// A stage that is in no rally of the stage choice (a mod's stage that no rally lists, or
    /// one that is only a part of a course a program builds) is raced all the same, as the one
    /// stage of a rally the game makes for the race
    /// ([A rally made for the race](CourseRef#a-rally-made-for-the-race)): the race has no
    /// records then, and [`StartSpec::records_key`] must be empty.
    ///
    /// Refused ([`Event::RaceRefused`](crate::event::Event::RaceRefused)): a number no stage
    /// has.
    Stage(StageRef),
    /// A rally made for this race from a list of stages
    /// ([A rally made for the race](CourseRef#a-rally-made-for-the-race)): 1 to
    /// [`MAX_STAGE_LIST`](crate::limits::MAX_STAGE_LIST) stages, each by its number and the
    /// way it is driven ([`StageRef`]), in the order they are raced. Stages of the game and of
    /// mods may be mixed, and a stage may be listed more than once (there and back, say).
    ///
    /// The game runs it as it runs a whole rally ([`CourseRef::Rally`]), under the same rules:
    /// only in [`Mode::SingleRally`], for one player, with opponents
    /// ([`StartSpec::opponents`]). There is a service before the first stage and after every
    /// second stage. The field is ranked after each stage and over the rally. The program is
    /// told of each stage's start
    /// ([`Event::RaceStarted`](crate::event::Event::RaceStarted)) and end
    /// ([`Event::StageFinished`](crate::event::Event::StageFinished)), of each service
    /// ([`Event::RallyService`](crate::event::Event::RallyService)) and of the rally's end
    /// ([`Event::RallyFinished`](crate::event::Event::RallyFinished)). As in any whole rally a
    /// program starts, the player cannot save the game inside it.
    ///
    /// A list of one stage is a rally of one stage, with its service and its ranking; for one
    /// stage as a plain race, use [`CourseRef::Stage`].
    ///
    /// ```
    /// use rc2k_program::action::{CourseRef, Mode, Opponents, PlayerSpec, StageRef, StartSpec};
    ///
    /// // The game's stage 41 there and back, then its stage 62.
    /// let course = CourseRef::Stages(vec![
    ///     StageRef::new(41, false),
    ///     StageRef::new(41, true),
    ///     StageRef::new(62, false),
    /// ]);
    /// let mut race = StartSpec::new(Mode::SingleRally, course, PlayerSpec::new("game:4"));
    /// race.opponents = Some(Opponents::new(vec!["game:3".into(), "game:7".into()], 60));
    /// # let _ = race;
    /// ```
    ///
    /// Refused ([`Event::RaceRefused`](crate::event::Event::RaceRefused)): a number no stage
    /// has, a mode other than [`Mode::SingleRally`], no opponents, more than one player, and a
    /// records key that is not empty. A list of no stage or of more than
    /// [`MAX_STAGE_LIST`](crate::limits::MAX_STAGE_LIST) is refused when the game takes the
    /// answer, and the program is stopped
    /// ([When a handler fails](crate::event::Event#when-a-handler-fails)).
    Stages(Vec<StageRef>),
    /// A course that a mod's course builder makes for this race from stages
    /// ([`Kind::CourseBuilder`](crate::kind::Kind::CourseBuilder), written with
    /// [`course_builder!`](crate::course_builder); the [`builder`](crate::builder) module says
    /// what it is given). The race is driven on what the builder makes, in place of the stages'
    /// own files, as the race of a mod's rally with a course program is. The builder may be of
    /// any mod switched on, the program's own or another's.
    ///
    /// The game makes a rally for the race whose one stage is the course
    /// ([A rally made for the race](CourseRef#a-rally-made-for-the-race)), and races that stage
    /// alone, as [`CourseRef::Stage`] races a stage: in [`Mode::SingleRally`] or
    /// [`Mode::TimeTrial`], with as many players as the mode has, and with or without
    /// [`StartSpec::opponents`]. Its end is told as
    /// [`Event::StageFinished`](crate::event::Event::StageFinished) and then
    /// [`Event::RaceFinished`](crate::event::Event::RaceFinished). It has no records:
    /// [`StartSpec::records_key`] must be empty.
    ///
    /// **When the course is built.** As soon as the game takes the answer, before the race
    /// starts: the game shows the player that the course is being built (Escape stops it), or
    /// reads the build it kept of the same builder given the same stages and numbers (a second
    /// race on the same course starts at once). The race then starts on the course, as every
    /// race a program starts does, without the game's stage page.
    ///
    /// **What the builder is given** ([`BuildIn`](crate::builder::BuildIn)): the stages in this
    /// list's order, each with its way ([`StageIn`](crate::builder::StageIn)), and the numbers
    /// by their names ([`ArgIn`](crate::builder::ArgIn), [`BuildIn::arg`](crate::builder::BuildIn::arg)),
    /// as a rally file's `[course.args]` gives them; no document of hand work
    /// ([`BuildIn::document`](crate::builder::BuildIn::document) is `None`). The race is played
    /// under the standard rules of such a course: the car wears over the whole course as over
    /// one stage, and its tyres stay as they are from stage to stage.
    ///
    /// **Its replay** keeps the builder (its mod and a fingerprint of its module), the numbers,
    /// the stages with their ways and a fingerprint of the course built. A replay plays with the
    /// mods it was made with (the game switches to them for it), so it plays wherever the
    /// builder's mod is installed, whether or not the program that started the race is on:
    /// the course is built again (or read from the kept build), and the replay is refused with
    /// the reason if the module or the course is not the same.
    ///
    /// ```
    /// use rc2k_program::action::{CourseRef, Mode, PlayerSpec, StageRef, StartSpec};
    ///
    /// // The course the builder of the mod `roads` makes of the game's stage 41 and stage 62
    /// // backwards, given the number `steps`.
    /// let course = CourseRef::Source {
    ///     program: "roads:course_builder".into(),
    ///     stages: vec![StageRef::new(41, false), StageRef::new(62, true)],
    ///     args: vec![("steps".into(), 4)],
    /// };
    /// let race = StartSpec::new(Mode::TimeTrial, course, PlayerSpec::new("game:4"));
    /// # let _ = race;
    /// ```
    ///
    /// Refused ([`Event::RaceRefused`](crate::event::Event::RaceRefused)), with the reason in
    /// words: a `program` that names no course builder (another kind, or no kind at all), a
    /// builder whose mod is not switched on or has no course builder, a number no stage has, a
    /// mode other than the two above, a records key that is not empty, and a builder that fails,
    /// answers what the game does not take as a course, or is stopped by the player (the reason
    /// begins "The course of" and the name of the program's mod). A `program` longer than
    /// [`MAX_ID_BYTES`](crate::limits::MAX_ID_BYTES), a list of no stage or of more than
    /// [`MAX_SOURCE_STAGES`](crate::limits::MAX_SOURCE_STAGES), more than
    /// [`MAX_SOURCE_ARGS`](crate::limits::MAX_SOURCE_ARGS) numbers, and a name that is not 1 to
    /// [`MAX_SOURCE_ARG_NAME_BYTES`](crate::limits::MAX_SOURCE_ARG_NAME_BYTES) lower-case
    /// letters, digits and `_`, or is given twice, are refused when the game takes the answer,
    /// and the program is stopped
    /// ([When a handler fails](crate::event::Event#when-a-handler-fails)).
    Source {
        /// The course builder, as a rally's file names one: `modid:course_builder` (the mod's
        /// id, a colon, then the program's kind), or `course_builder` alone for the program's
        /// own mod. At most [`MAX_ID_BYTES`](crate::limits::MAX_ID_BYTES) bytes.
        program: String,
        /// The stages the course is built from, in order: 1 to
        /// [`MAX_SOURCE_STAGES`](crate::limits::MAX_SOURCE_STAGES).
        stages: Vec<StageRef>,
        /// What the builder is given besides the stages: named whole numbers, at most
        /// [`MAX_SOURCE_ARGS`](crate::limits::MAX_SOURCE_ARGS) of them, each name 1 to
        /// [`MAX_SOURCE_ARG_NAME_BYTES`](crate::limits::MAX_SOURCE_ARG_NAME_BYTES) lower-case
        /// letters, digits and `_`, and given once. What each means is the builder's to say
        /// (its mod's documentation).
        args: Vec<(String, i64)>,
    },
    /// A level of the arcade, by its number in the arcade's level choice: 1 for its first item,
    /// 2 to 6 for the game's other levels, 7 on for the levels the mods add
    /// ([`ArcadeLevelRecord::level`](crate::query::ArcadeLevelRecord::level) of a query lists
    /// them). The game's own arcade runs from that level. Only with [`Mode::Arcade`], which
    /// takes no other course; a level the player has not opened yet is refused
    /// ([`Event::RaceRefused`](crate::event::Event::RaceRefused)).
    ArcadeLevel(u32),
    /// A series of whole rallies scored by points ([`Series`]), run as the game runs its
    /// championship: the series' welcome, then each rally with its welcome, its stage details,
    /// its services and stages, the results after each stage, the rally's standings, the class
    /// and overall tables of the series' points, the finish of a player who won and the review
    /// menu; after the last rally the finish of a player who leads the series and the end review.
    /// The game's screens show the series' names, pictures and points.
    ///
    /// Only in [`Mode::SingleRally`], with no [`StartSpec::opponents`] (the field is the game's
    /// own drivers of [`Series::classes`]) and an empty
    /// [`StartSpec::records_key`] (a series keeps no records: its stages' best times and record
    /// holders are made up anew, as for [a rally made for the race](CourseRef#a-rally-made-for-the-race)).
    /// Each player's car is the one of its [`PlayerSpec::car`], whose class must be one of
    /// [`Series::classes`]; between two rallies it is repaired, as the game's championship
    /// repairs it.
    ///
    /// **Players.** One to [`MAX_PLAYERS`](crate::limits::MAX_PLAYERS), as in the game's own
    /// championship: with more than one, the players drive each stage in turn, each alone on
    /// the screen, in the order of [`StartSpec::players`]; each player has a row in the
    /// standings and the tables, and is scored as the game scores its championship's players.
    /// A series that goes on from a kept state ([`Series::resume`]) takes the players the state
    /// was kept with: the same number of players is given again, or the race is refused.
    ///
    /// **What the program is told.** [`Event::RaceStarted`](crate::event::Event::RaceStarted) and
    /// [`Event::StageFinished`](crate::event::Event::StageFinished) for each stage;
    /// [`Event::RallyFinished`](crate::event::Event::RallyFinished) with
    /// [`RallyFinishedIn::Rally`](crate::results::RallyFinishedIn::Rally) at the end of each rally
    /// (`position` is the player's place among every driver over the rally), and with
    /// [`RallyFinishedIn::Championship`](crate::results::RallyFinishedIn::Championship) when the
    /// series is over (finished or left); and
    /// [`Event::SeriesProgress`](crate::event::Event::SeriesProgress) wherever the game's
    /// championship saves (before a service, at the end of each rally, and when the player picks
    /// the review's save item), with the state to give back in [`Series::resume`] to go on from
    /// there another day. The service is always the game's own:
    /// [`Event::RallyService`](crate::event::Event::RallyService) is not raised in a series.
    ///
    /// Refused ([`Event::RaceRefused`](crate::event::Event::RaceRefused)): a stage that is not
    /// there, a mode other than [`Mode::SingleRally`], opponents, no player or more than
    /// [`MAX_PLAYERS`](crate::limits::MAX_PLAYERS), a records key, a car of a class the series
    /// does not have, a picture file the mod does not have, and a
    /// [`Series::resume`] that is not a state of this series. A series outside the limits of its
    /// fields' docs is refused when the game takes the answer, and the program is stopped
    /// ([When a handler fails](crate::event::Event#when-a-handler-fails)).
    Series(Box<Series>),
}

/// Multipliers on a car's figures for one race ([`PlayerSpec::modifiers`]), in thousandths:
/// [`MODIFIER_NEUTRAL`] (1000) leaves the figure as the car has it, 500 halves it, 2000 doubles
/// it. Each may be [`MODIFIER_MIN`](crate::limits::MODIFIER_MIN) to
/// [`MODIFIER_MAX`](crate::limits::MODIFIER_MAX), but [`durability`](Modifiers::durability),
/// which starts at [`DURABILITY_MIN`](crate::limits::DURABILITY_MIN).
///
/// A race with any modifier away from [`MODIFIER_NEUTRAL`] is not one the game's own menus
/// could have started: its times stay out of the game's records (the program has them in the
/// race's results), and its replay keeps the modifiers and plays back with them, whether or not
/// the program is still installed.
///
/// The game's cars have no mass to change: what a lighter car would do is what more
/// [`power`](Modifiers::power) and stronger [`brakes`](Modifiers::brakes) do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct Modifiers {
    /// The engine's torque.
    pub power: u16,
    /// The tyres' grip, driving and sideways.
    pub grip: u16,
    /// The force of the brakes and of the handbrake.
    pub brakes: u16,
    /// How well this car stands wear and hits, from
    /// [`DURABILITY_MIN`](crate::limits::DURABILITY_MIN) (1) up.
    ///
    /// A car's state is a list of **gauges** ([`hud::gauge`](crate::hud::gauge) names them:
    /// engine, gearbox, suspension, each tyre's wear and so on), each 0 (whole) to 100 (gone).
    /// Driving raises them a little every moment (wear) and a knock raises some of them at
    /// once (a hit). With a durability of `d`, every such rise counts `1000 / d` times what it
    /// would for the car as it is:
    ///
    /// | `durability` | A rise of 6 in a gauge becomes |
    /// | --- | --- |
    /// | 2000 | 3: the car lasts twice as long |
    /// | 1000 ([`MODIFIER_NEUTRAL`]) | 6: the car as it is |
    /// | 500 | 12: the car lasts half as long |
    /// | 1 | the whole gauge: the first knock breaks what it touches |
    ///
    /// It scales how fast the gauges rise, not what a gauge at a given height does to the car,
    /// and not the gauges the car starts with ([`PlayerSpec::start_state`]). The game holds a
    /// gauge at 100 as always. It is per car: give every player the same figure for a race
    /// that is harder or kinder to all of them.
    ///
    /// 0 would be a car that stands nothing at all: a race that asks for it is refused
    /// ([`Event::RaceRefused`](crate::event::Event::RaceRefused)), and the reason names the
    /// player.
    ///
    /// ```
    /// use rc2k_program::action::PlayerSpec;
    ///
    /// // A fragile car: wear and hits count twice.
    /// let mut player = PlayerSpec::new("game:4");
    /// player.modifiers.durability = 500;
    /// # let _ = player;
    /// ```
    pub durability: u16,
}

impl Modifiers {
    /// The car as it is: every modifier at [`MODIFIER_NEUTRAL`].
    pub const NEUTRAL: Modifiers = Modifiers {
        power: MODIFIER_NEUTRAL,
        grip: MODIFIER_NEUTRAL,
        brakes: MODIFIER_NEUTRAL,
        durability: MODIFIER_NEUTRAL,
    };

    /// The four modifiers in the order of the fields: power, grip, brakes, durability.
    pub fn all(&self) -> [u16; 4] {
        [self.power, self.grip, self.brakes, self.durability]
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

/// The gearbox of a player's car ([`PlayerSpec::gearbox`]): the three choices of the game's
/// car choice screen. It is the only driving aid a race has; the steering's options are the
/// player's own ([`Action::SetGameOption`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum Gearbox {
    /// The player changes gear, and nothing is done for them.
    Manual = 0,
    /// The player changes gear; the gearbox helps at the start line and when the engine's
    /// speed runs out of the gear's range.
    SemiAutomatic = 1,
    /// The gearbox changes gear; the player's two gear controls choose forwards and reverse.
    Automatic = 2,
}

impl Gearbox {
    /// Every gearbox, in the order of the codes and of the car choice screen.
    pub const ALL: [Gearbox; 3] = [Gearbox::Manual, Gearbox::SemiAutomatic, Gearbox::Automatic];

    /// The gearbox's code: its number in what passes between the game and a program.
    pub const fn code(self) -> u8 {
        self as u8
    }

    /// The gearbox of a code. `None` for a code no gearbox has.
    #[doc(hidden)]
    pub fn from_code(code: u8) -> Option<Gearbox> {
        Self::ALL.into_iter().find(|g| g.code() == code)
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
    /// Set-up values of the car, each a value's place and the value: the places and the most
    /// of each are those of a service ([`service::SETUPS`](crate::service::SETUPS): 0 gear
    /// ratio, 1 tyre, 2 ride height, 3 suspension stiffness, 4 brake balance, 5 steering
    /// sensitivity; [`service::SETUP_MOST`](crate::service::SETUP_MOST)). Empty, which
    /// [`PlayerSpec::new`] sets: the car is set up as the event sets it.
    ///
    /// The game first sets the car up as the event does, then sets the values given here; a
    /// value not given stays as the event has it. A single rally and a whole rally begin with
    /// the game's standard set-up (gear ratio 2, tyre 3, ride height 70, suspension stiffness
    /// 30, brake balance 50, and the steering sensitivity of the player's controller); a time
    /// trial does not set the car up, and leaves it as the player's car last was. In a whole rally
    /// ([`CourseRef::Rally`]) the values are in force from before the first service, and
    /// [`Action::SetSetup`] changes them at the services.
    ///
    /// A place given twice, a place past the last or a value past its most is refused when
    /// the game takes the answer, and the program stopped
    /// ([When a handler fails](crate::event::Event#when-a-handler-fails)). In
    /// [`Mode::Arcade`], which sets every car up itself, a race with any is refused
    /// ([`Event::RaceRefused`](crate::event::Event::RaceRefused)).
    pub setup: Vec<(u8, u32)>,
    /// The car's gearbox. `None`, which [`PlayerSpec::new`] sets: the one the player chose in
    /// the game. A gearbox given here becomes the player's choice, as if set on the game's car
    /// choice screen: it stays after the race.
    pub gearbox: Option<Gearbox>,
    /// Multipliers on the car's power, grip and brakes. [`PlayerSpec::new`] sets
    /// [`Modifiers::NEUTRAL`].
    pub modifiers: Modifiers,
    /// The damage and tyre wear the car starts with. `None`, which [`PlayerSpec::new`] sets:
    /// the car starts whole, on new tyres.
    pub start_state: Option<StartState>,
}

impl PlayerSpec {
    /// A player in the car `car` (the car's id) as the game has it: no set-up value changed,
    /// the player's own gearbox, [`Modifiers::NEUTRAL`], and the car as new. Set the fields to
    /// change it.
    pub fn new(car: impl Into<String>) -> PlayerSpec {
        PlayerSpec {
            car: car.into(),
            setup: Vec::new(),
            gearbox: None,
            modifiers: Modifiers::NEUTRAL,
            start_state: None,
        }
    }
}

/// Where a race's look comes from ([`Environment::look`]).
///
/// A **look** is how a stage looks and what falls on it: the light and its colours, the fog,
/// the sun's place and glare, the lamps and whether the cars drive with their lights on, the
/// turn and height of the sky, and the rain or snow. Every stage has its own; the game has no
/// list of weathers or hours to choose from, so night, dusk, rain and snow are the look of some
/// stage, or a look file made for them.
///
/// A race given a look is drawn with it from start to finish. The road, the scenery and the
/// sky's picture stay the stage's own: only the figures above change. None of them changes how
/// a car drives: the road grips the same in any look, rain and snow included.
///
/// The game reads the look when it takes the race ([`Action::StartRace`]) and again when a
/// replay of the race is opened, so the replay plays in the same look. A replay whose look file
/// has changed since, or whose stage is not there, is not played.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum Look {
    /// The look of another stage, by the stage's number
    /// ([`StageRecord::place`](crate::query::StageRecord::place)): one of the game's own
    /// stages, or a stage a mod adds (numbered from
    /// [`FIRST_MOD_STAGE_PLACE`](crate::limits::FIRST_MOD_STAGE_PLACE)). A number no stage has
    /// is refused ([`Event::RaceRefused`](crate::event::Event::RaceRefused)).
    OfStage(u32),
    /// A look file of the mod's own `programs/` folder, by its path in the mod
    /// (`programs/dusk.look`: lower-case letters, digits and `_ - .`, with `/` between folders,
    /// ending in `.look`). The file is in the form of a stage's settings file, the same as the
    /// look files of a mod stage's sections: a copy of a stage's settings with the look's
    /// figures changed (the wiki's "Course sections" page lists them). A path that is not of
    /// that form stops the program; a file the mod does not have, or that is not the size of a
    /// stage's settings, refuses the race ([`Event::RaceRefused`](crate::event::Event::RaceRefused)).
    File(String),
}

/// Rain or snow ([`Fall::kind`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum FallKind {
    /// Rain.
    Rain = 0,
    /// Snow.
    Snow = 1,
}

impl FallKind {
    /// The kind of a code. `None` for a code no kind has.
    #[doc(hidden)]
    pub fn from_code(code: u8) -> Option<FallKind> {
        match code {
            0 => Some(FallKind::Rain),
            1 => Some(FallKind::Snow),
            _ => None,
        }
    }
}

/// The rain or snow of a race ([`Environment::fall`]), in place of the look's own.
///
/// The game draws it (the drops or flakes, and on the windscreen) and plays its sound, the
/// more the heavier it is. Like the rest of a look it does not change how a car drives: the
/// road grips the same. The race's replay keeps it, so that the replay looks as the race did.
///
/// A stage's own rain or snow varies along the road; a race's own falls the same all along it.
///
/// ```
/// use rc2k_program::action::{Fall, FallKind};
///
/// // Light snow; a fall of 0 takes the look's rain or snow away.
/// let snow = Fall::new(FallKind::Snow, 60);
/// let dry = Fall::new(FallKind::Rain, 0);
/// # let _ = (snow, dry);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct Fall {
    /// Rain or snow.
    pub kind: FallKind,
    /// How much falls, the same all along the stage: 0 (none: a dry race, whatever the look
    /// holds) to 255 (the heaviest the game tells apart). The game's own wet stages run from
    /// about 5 to the heaviest.
    pub amount: u8,
}

impl Fall {
    /// A fall of `kind`, `amount` all along the stage (0 none to 255 the heaviest).
    pub fn new(kind: FallKind, amount: u8) -> Fall {
        Fall { kind, amount }
    }
}

/// The conditions of a race ([`StartSpec::environment`]): the look it is run in and the rain
/// or snow that falls. `None` leaves a condition as the stage has it, which [`StartSpec::new`]
/// does for both.
///
/// The fall is laid over the look: a look of a wet stage with a fall of 0 is that stage's light
/// on a dry road. A race given either is not one the game's menus could have started, so its
/// times are not entered in the game's records (the program has them in
/// [`RaceResults`](crate::results::RaceResults)). In a whole rally ([`CourseRef::Rally`]) every
/// stage is run in them.
///
/// A stage has no surface or number of laps to set: the surface belongs to each piece of the
/// road (the tyres for it are a set-up value, [`PlayerSpec::setup`]), and every stage runs
/// once from its start to its finish.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct Environment {
    /// The look the race is run in, in place of the stage's own ([`Look`]).
    pub look: Option<Look>,
    /// The rain or snow, in place of the look's ([`Fall`]).
    pub fall: Option<Fall>,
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
/// game's menus could have started: no opponents, not a whole rally, not a rally made for the
/// race ([A rally made for the race](CourseRef#a-rally-made-for-the-race)), every modifier
/// neutral, no start state, the stage's own conditions, and no set-up value given in a single rally (whose cars the menus always
/// give the standard set-up; a time trial's set-up is the player's to choose, so one given
/// there keeps the race in the records, and so does a gearbox in any mode). The times of any
/// other race are told to the program alone ([`RaceResults`](crate::results::RaceResults)).
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct StartSpec {
    /// The mode of the game the race is run in.
    pub mode: Mode,
    /// What the race is driven on. The rally of the course must be one that can be raced in
    /// the mode ([`RallyRecord::playable_in`](crate::query::RallyRecord::playable_in)).
    pub course: CourseRef,
    /// The players, the first player first: as many as the mode has ([`Mode`]), one for a
    /// whole rally ([`CourseRef::Rally`], [`CourseRef::Stages`]), and one to four taking turns
    /// for a series ([`CourseRef::Series`]).
    pub players: Vec<PlayerSpec>,
    /// The conditions: the look and the rain or snow ([`Environment`]). [`StartSpec::new`]
    /// sets the stage's own.
    pub environment: Environment,
    /// The field the player is ranked against. `None`: no field. A whole rally
    /// ([`CourseRef::Rally`], [`CourseRef::Stages`]) needs one; the arcade ([`Mode::Arcade`])
    /// has its own and takes none.
    pub opponents: Option<Opponents>,
    /// The key of the records the race's times belong to. Empty, which [`StartSpec::new`]
    /// sets: the course's own records. The only other value the game takes is that same key,
    /// written out: the rally's [`RallyRecord::records_key`](crate::query::RallyRecord::records_key)
    /// (for [`CourseRef::Stage`], of the rally the stage is found in), or the arcade level's
    /// [`ArcadeLevelRecord::records_key`](crate::query::ArcadeLevelRecord::records_key). A
    /// rally the game makes for the race has no records and takes the empty key alone
    /// ([A rally made for the race](CourseRef#a-rally-made-for-the-race)). At most
    /// [`MAX_RECORDS_KEY_BYTES`](crate::limits::MAX_RECORDS_KEY_BYTES) bytes.
    pub records_key: String,
    /// The program's own number for the race. The game gives it no meaning and passes it back
    /// in every event of the race ([`StartedIn::token`](crate::results::StartedIn::token),
    /// [`RaceResults::token`](crate::results::RaceResults::token), ...). 0 is also the token
    /// of the races the player starts from the game's own menus, so a program that tells its
    /// races apart uses other numbers.
    pub token: u64,
}

impl StartSpec {
    /// A race of `mode` on `course` for the one player `player`, with the stage's own conditions,
    /// no opponents, the course's own records key (an empty one) and the token 0. Set the fields
    /// to change it.
    pub fn new(mode: Mode, course: CourseRef, player: PlayerSpec) -> StartSpec {
        StartSpec {
            mode,
            course,
            players: alloc::vec![player],
            environment: Environment::default(),
            opponents: None,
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
const COURSE_SERIES: u8 = 6;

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
            CourseRef::Source {
                program,
                stages,
                args,
            } => {
                out.u8(COURSE_SOURCE).text(program).count(stages.len());
                for stage in stages {
                    stage.write(out);
                }
                out.count(args.len());
                for (name, value) in args {
                    out.text(name).i64(*value);
                }
            }
            CourseRef::ArcadeLevel(level) => {
                out.u8(COURSE_ARCADE_LEVEL).u32(*level);
            }
            CourseRef::Series(series) => {
                out.u8(COURSE_SERIES);
                series.write(out);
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
            COURSE_STAGES => CourseRef::Stages(read_stages(f)?),
            COURSE_SOURCE => {
                let program = String::from(f.text()?);
                let stages = read_stages(f)?;
                let n = usize::from(f.u16()?);
                let mut args = Vec::new();
                for _ in 0..n {
                    args.push((String::from(f.text()?), f.i64()?));
                }
                CourseRef::Source {
                    program,
                    stages,
                    args,
                }
            }
            COURSE_ARCADE_LEVEL => CourseRef::ArcadeLevel(f.u32()?),
            COURSE_SERIES => CourseRef::Series(Box::new(Series::read(f)?)),
            _ => return None,
        })
    }
}

/// A counted list of stages.
fn read_stages(f: &mut Fields<'_>) -> Option<Vec<StageRef>> {
    let n = usize::from(f.u16()?);
    let mut stages = Vec::new();
    for _ in 0..n {
        stages.push(StageRef::read(f)?);
    }
    Some(stages)
}

impl PlayerSpec {
    fn write(&self, out: &mut Out) {
        out.text(&self.car).count(self.setup.len());
        for (place, value) in &self.setup {
            out.u8(*place).u32(*value);
        }
        out.option_u8(self.gearbox.map(Gearbox::code));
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
            setup.push((f.u8()?, f.u32()?));
        }
        let gearbox = match f.option_u8()? {
            None => None,
            Some(code) => Some(Gearbox::from_code(code)?),
        };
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
            gearbox,
            modifiers,
            start_state,
        })
    }
}

const LOOK_NONE: u8 = 0;
const LOOK_OF_STAGE: u8 = 1;
const LOOK_FILE: u8 = 2;

impl Environment {
    fn write(&self, out: &mut Out) {
        match &self.look {
            None => {
                out.u8(LOOK_NONE);
            }
            Some(Look::OfStage(place)) => {
                out.u8(LOOK_OF_STAGE).u32(*place);
            }
            Some(Look::File(name)) => {
                out.u8(LOOK_FILE).text(name);
            }
        }
        match self.fall {
            None => {
                out.bool(false);
            }
            Some(fall) => {
                out.bool(true).u8(fall.kind as u8).u8(fall.amount);
            }
        }
    }

    fn read(f: &mut Fields<'_>) -> Option<Environment> {
        let look = match f.u8()? {
            LOOK_NONE => None,
            LOOK_OF_STAGE => Some(Look::OfStage(f.u32()?)),
            LOOK_FILE => Some(Look::File(String::from(f.text()?))),
            _ => return None,
        };
        let fall = if f.bool()? {
            Some(Fall {
                kind: FallKind::from_code(f.u8()?)?,
                amount: f.u8()?,
            })
        } else {
            None
        };
        Some(Environment { look, fall })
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
        self.environment.write(out);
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
        let environment = Environment::read(f)?;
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
        Some(StartSpec {
            mode,
            course,
            players,
            environment,
            opponents,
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
    /// page. An id the mod has no setting of, or a value the setting does not take, stops the
    /// program.
    SetOwnSetting {
        /// The setting's `id` in the mod's manifest: 1 to
        /// [`MAX_NAME_BYTES`](crate::limits::MAX_NAME_BYTES) letters, digits, `_` and `-`.
        id: String,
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
    /// program goes on. The game has no editor any more: the player reads that, whatever the
    /// target, and the program goes on.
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
    /// The game shows one of its own screens with what the [`ScreenSpec`] gives it, and then
    /// tells the program how the player closed it
    /// ([`Event::ScreenClosed`](crate::event::Event::ScreenClosed)). The screens, and what may
    /// stop the program, are in [`screen`](crate::screen).
    ShowScreen(Box<ScreenSpec>),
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
    /// The verb of [`Action::ShowScreen`].
    ShowScreen = 16,
}

impl Verb {
    /// Every verb, in the order of the codes.
    pub const ALL: [Verb; 17] = [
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
        Verb::ShowScreen,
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
            Action::ShowScreen(_) => Verb::ShowScreen,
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
            Action::SetOwnSetting { id, value } => {
                out.text(id).i64(*value);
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
            Action::ShowScreen(spec) => spec.write(out),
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
                id: String::from(f.text()?),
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
            Verb::ShowScreen => Action::ShowScreen(Box::new(ScreenSpec::read(f)?)),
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
                program: "roads:course_builder".into(),
                stages: alloc::vec![StageRef::new(41, false), StageRef::new(1000, true)],
                args: alloc::vec![("laps".into(), 3), ("shift".into(), -40)],
            },
            players: alloc::vec![PlayerSpec {
                car: "game:4".into(),
                setup: alloc::vec![(2, 5), (5, 40)],
                gearbox: Some(Gearbox::SemiAutomatic),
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
                look: Some(Look::File("looks/dusk.look".into())),
                fall: Some(Fall::new(FallKind::Snow, 200)),
            },
            opponents: Some(Opponents {
                cars: alloc::vec!["game:1".into(), "game:2".into()],
                skill: 80,
            }),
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
            CourseRef::Series(Box::new({
                let mut rally = SeriesRally::new("text:forest");
                rally.picture = Some("programs/forest.png".into());
                rally.speech = Some("programs/forest.wav".into());
                rally.legs = alloc::vec![
                    Leg::Service { minutes: 40 },
                    Leg::Stage(StageRef::new(41, false)),
                    Leg::Stage(StageRef::new(1000, true)),
                ];
                let mut other = SeriesRally::new("Coast");
                other.logo = Some("programs/coast_logo.png".into());
                other.finish_scene = Some(5);
                other.legs = alloc::vec![Leg::Stage(StageRef::new(50, false))];
                let mut series = Series::new(alloc::vec![rally, other]);
                series.classes = alloc::vec![3, 2];
                series.welcome = Some("programs/welcome.png".into());
                series.welcome_speech = Some("programs/welcome.wav".into());
                series.best_scores = Some(SeriesScores::new("cup", "text:cup"));
                series.split_screen = true;
                series.resume = Some(alloc::vec![9, 8, 7]);
                series
            })),
            CourseRef::Series(Box::new(Series::new(alloc::vec![SeriesRally::new("x")]))),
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
                id: "tyres".into(),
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
                player: 1,
            })),
            Action::ShowScreen(Box::new(crate::screen::ScreenSpec::new(
                9,
                crate::screen::GameScreen::Question(crate::screen::Question::new("Sure?")),
            ))),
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
    fn a_race_round_trips_with_each_gearbox_look_and_fall_and_an_unknown_one_is_refused() {
        let looks = [
            None,
            Some(Look::OfStage(1000)),
            Some(Look::File("programs/dusk.look".into())),
        ];
        let falls = [
            None,
            Some(Fall::new(FallKind::Rain, 0)),
            Some(Fall::new(FallKind::Snow, 255)),
        ];
        let gearboxes = [None].into_iter().chain(Gearbox::ALL.into_iter().map(Some));
        for gearbox in gearboxes {
            for look in &looks {
                for fall in falls {
                    let mut spec = sample_spec();
                    spec.players[0].gearbox = gearbox;
                    spec.environment = Environment {
                        look: look.clone(),
                        fall,
                    };
                    let action = Action::StartRace(Box::new(spec));
                    assert_eq!(round(&action).as_ref(), Some(&action));
                }
            }
        }
        assert_eq!(Gearbox::ALL.map(Gearbox::code), [0, 1, 2]);
        assert_eq!(Gearbox::from_code(3), None);
        assert_eq!(FallKind::from_code(2), None);
        // A gearbox, a look or a kind of fall the game does not know is not read as another.
        let written = |spec: StartSpec| {
            let mut out = Out::new(1);
            Action::StartRace(Box::new(spec)).write(&mut out);
            out.finish().unwrap()
        };
        let reads = |bytes: &[u8]| {
            let mut rec = Rec::open(bytes).unwrap();
            Action::read(&mut rec.fields).is_some()
        };
        let mut spec = sample_spec();
        spec.players[0].gearbox = Some(Gearbox::Automatic);
        spec.environment = Environment {
            look: Some(Look::OfStage(0x0605_0403)),
            fall: Some(Fall::new(FallKind::Snow, 0x77)),
        };
        let good = written(spec);
        assert!(reads(&good));
        let at = |pattern: &[u8]| {
            good.windows(pattern.len())
                .position(|w| w == pattern)
                .unwrap()
        };
        // The look's kind is the byte before the stage's number; the fall's kind the byte
        // before its amount.
        let look_kind = at(&[3, 4, 5, 6]) - 1;
        let fall_kind = at(&[FallKind::Snow as u8, 0x77]);
        for (place, value) in [(look_kind, 9), (fall_kind, 2)] {
            let mut bad = good.clone();
            bad[place] = value;
            assert!(!reads(&bad), "byte {place} as {value}");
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
