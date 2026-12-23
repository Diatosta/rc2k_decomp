//! What a HUD piece's handler is told each time the game asks it to draw: the view it draws in,
//! and the parts of the race it asked for.
//!
//! A HUD piece is something a mod draws over the race ([`Event::HudFrame`]). Its handler is a
//! function `fn(HudFrameIn) -> Result<Vec<DrawCmd>, Failure>`, given to
//! [`Handlers::hud_frame`] with the piece's id and the list of [`HudInput`]s the piece needs.
//!
//! # Inputs: a piece is told only what it asks for
//!
//! The game copies the race into the program's memory for every call, so a piece names the
//! parts it draws from and gets those alone. The view ([`HudFrameIn::view`], `viewed`,
//! `screen`, `bar`), the mod's settings ([`HudFrameIn::settings`]) and each car's `slot`,
//! `driver` ([`Driver`]) and `marker_color` are always given. Everything else belongs to one
//! [`HudInput`]; a field whose input was not asked for is 0, empty or `None`, as its
//! documentation says.
//!
//! | Input | Fills in | Changes |
//! | --- | --- | --- |
//! | [`HudInput::Speed`] | [`CarState`]'s `speed`, `rpm`, `gear`, `steering`, `throttle`, `brake` | every frame while the car moves |
//! | [`HudInput::Engine`] | [`CarState::engine`]: revs, gear, idle, red line and top revs, the count of gears, the car's number | the revs every frame; the rest when the view shows another car |
//! | [`HudInput::Times`] | `stage_ms`, `penalty_ms`, `splits`, [`CarState::ahead`] and `behind` | the clock every frame of the stage; the rest at a timed place |
//! | [`HudInput::Position`] | `position`, `lap`, `checkpoint` | when the car passes a checkpoint or a rival |
//! | [`HudInput::Damage`] | `damage` (the 51 gauges, [`gauge`]) | when a part wears or is hit |
//! | [`HudInput::Course`] | [`HudFrameIn::course`], and each car's `checkpoint` | when a car passes a checkpoint |
//! | [`HudInput::Map`] | [`HudFrameIn::map`]: the route and every car on the map | the cars every frame; the route never during a race |
//! | [`HudInput::PaceNotes`] | [`CarState::notes`] | when the co-driver calls a note or one is passed |
//! | [`HudInput::StartLights`] | [`CarState::start_lights`] | during the countdown of the start |
//! | [`HudInput::Messages`] | [`CarState::message`] | when the game shows or takes away a message |
//! | [`HudInput::Pause`] | [`CarState::pause`] | while the race is paused |
//! | [`HudInput::QuitQuestion`] | [`CarState::quit_question`] | while the game asks whether to retire |
//! | [`HudInput::TyreChange`] | [`CarState::tyre_change`] | during a roadside tyre change |
//!
//! # A whole piece
//!
//! The mod's manifest lists the piece (`mod.toml`):
//!
//! ```toml
//! [[hud_pieces]]
//! id = "revs"
//! name = "Revs in figures"
//! per_player = true
//! ```
//!
//! The program gives the piece's function and asks for the engine:
//!
//! ```
//! # #[cfg(feature = "guest")] {
//! use rc2k_program::draw::{DrawCmd, Font, Point, TextAlign};
//! use rc2k_program::guest::Failure;
//! use rc2k_program::handlers::Handlers;
//! use rc2k_program::hud::{HudFrameIn, HudInput};
//! use rc2k_program::registration::InitIn;
//!
//! fn init(_game: InitIn) -> Result<Handlers, Failure> {
//!     let mut handlers = Handlers::new();
//!     // "Call `draw_revs` to draw the piece `revs`, and tell it the engine of each car."
//!     handlers.hud_frame("revs", &[HudInput::Engine], draw_revs);
//!     Ok(handlers)
//! }
//!
//! fn draw_revs(frame: HudFrameIn) -> Result<Vec<DrawCmd>, Failure> {
//!     // The car this view follows, and its engine (given because the piece asked for it).
//!     let Some(engine) = frame.viewed_car().and_then(|car| car.engine.as_ref()) else {
//!         return Ok(Vec::new());
//!     };
//!     // Red at and past the red line, white below.
//!     let color = if engine.rpm >= engine.red_line_rpm {
//!         [255, 0, 0, 255]
//!     } else {
//!         [255, 255, 255, 255]
//!     };
//!     Ok(vec![DrawCmd::Text {
//!         font: Font::Game(1),
//!         text: format!("{:.0} rpm", engine.rpm),
//!         at: Point { x: 20.0, y: 500.0 },
//!         size: 24.0,
//!         align: TextAlign::Left,
//!         color,
//!     }])
//! }
//!
//! rc2k_program::interface_program!(init);
//! # }
//! ```
//!
//! # Replacing a piece of the game's own HUD
//!
//! A piece whose manifest entry says `replaces = "<id>"` is drawn instead of one of the game's
//! own pieces: while the mod's piece is switched on, the game does not draw its own.
//! [`GamePiece`] lists the pieces there are, where each sits and how large it is, and the
//! input that carries what it shows.
//!
//! [`Event::HudFrame`]: crate::event::Event::HudFrame
//! [`Handlers::hud_frame`]: crate::handlers::Handlers::hud_frame

use crate::block::{BlockError, BlockWriter, Fields};
use crate::draw::{Point, RectF};
use crate::limits::{
    DAMAGE_GAUGES, MAX_HUD_CARS, MAX_HUD_MESSAGE_CHARS, MAX_MAP_ROUTE_POINTS, MAX_MOD_SETTINGS,
    MAX_PACE_NOTES, MAX_SPLITS, WHEELS,
};
use crate::query::{SettingRecord, Settings};
use crate::tags::interface as tag;
use crate::wire::{Out, Rec};
use alloc::string::String;
use alloc::vec::Vec;

/// A part of the race a HUD piece may ask to be told of.
///
/// A piece names its inputs where it gives its handler
/// ([`Handlers::hud_frame`](crate::handlers::Handlers::hud_frame)); the game fills in those
/// parts of [`HudFrameIn`] and leaves the others empty. The [module's table](self) says which
/// fields each input fills in and when they change.
///
/// Ask for what the piece draws and no more: every input is copied for every call.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum HudInput {
    /// The 51 damage gauges of each car ([`CarState::damage`], [`gauge`]).
    Damage = 0,
    /// What the driver does and how fast the car goes: [`CarState`]'s `speed`, `rpm`, `gear`,
    /// `steering`, `throttle` and `brake`.
    Speed = 1,
    /// The clocks: [`CarState`]'s `stage_ms`, `penalty_ms`, `splits`, and the rivals ahead and
    /// behind with their time gaps ([`CarState::ahead`], [`CarState::behind`]).
    Times = 2,
    /// Where the car is in the race: [`CarState`]'s `position`, `lap` and `checkpoint`.
    Position = 3,
    /// The course's timed places and each car's way along it ([`HudFrameIn::course`]); also
    /// fills in each car's `checkpoint`.
    Course = 4,
    /// The engine of each car ([`CarState::engine`]): its revs, gear, idle revs, red line and
    /// top revs, how many gears the car has and which car it is.
    Engine = 5,
    /// The map of the stage ([`HudFrameIn::map`]): the route and where every car is on it.
    Map = 6,
    /// The pace notes the co-driver has called and the car has not passed yet
    /// ([`CarState::notes`]).
    PaceNotes = 7,
    /// The start lights of the countdown ([`CarState::start_lights`]).
    StartLights = 8,
    /// The message the game shows the car's driver ([`CarState::message`]); not the pause
    /// notice and the question to retire, which have inputs of their own.
    Messages = 9,
    /// The notice of a paused race ([`CarState::pause`]).
    Pause = 10,
    /// The question whether to retire ([`CarState::quit_question`]).
    QuitQuestion = 11,
    /// The roadside tyre change under way ([`CarState::tyre_change`]).
    TyreChange = 12,
}

impl HudInput {
    /// Every input there is, in the order of their codes.
    pub const ALL: [HudInput; 13] = [
        HudInput::Damage,
        HudInput::Speed,
        HudInput::Times,
        HudInput::Position,
        HudInput::Course,
        HudInput::Engine,
        HudInput::Map,
        HudInput::PaceNotes,
        HudInput::StartLights,
        HudInput::Messages,
        HudInput::Pause,
        HudInput::QuitQuestion,
        HudInput::TyreChange,
    ];

    /// The input's name, as the game's messages write it: `damage`, `speed`, `times`,
    /// `position`, `course`, `engine`, `map`, `pace_notes`, `start_lights`, `messages`, `pause`,
    /// `quit_question`, `tyre_change`.
    pub fn name(self) -> &'static str {
        match self {
            HudInput::Damage => "damage",
            HudInput::Speed => "speed",
            HudInput::Times => "times",
            HudInput::Position => "position",
            HudInput::Course => "course",
            HudInput::Engine => "engine",
            HudInput::Map => "map",
            HudInput::PaceNotes => "pace_notes",
            HudInput::StartLights => "start_lights",
            HudInput::Messages => "messages",
            HudInput::Pause => "pause",
            HudInput::QuitQuestion => "quit_question",
            HudInput::TyreChange => "tyre_change",
        }
    }
}

/// A set of [`HudInput`]s: the inputs a piece asked for, or the inputs a drawing waits for a
/// change of ([`Valid::UntilChange`](crate::draw::Valid::UntilChange)).
///
/// ```
/// use rc2k_program::hud::{HudInput, HudInputs};
///
/// let inputs = HudInputs::of(&[HudInput::Speed, HudInput::Engine]);
/// assert!(inputs.has(HudInput::Engine));
/// assert!(!inputs.has(HudInput::Damage));
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct HudInputs(u32);

impl HudInputs {
    /// No input: a piece that draws from the view alone.
    pub const NONE: HudInputs = HudInputs(0);
    /// Every input there is.
    pub const ALL: HudInputs = HudInputs((1 << HudInput::ALL.len()) - 1);

    /// The set of the inputs listed. An input listed twice counts once.
    pub const fn of(inputs: &[HudInput]) -> HudInputs {
        let mut bits = 0;
        let mut n = 0;
        while n < inputs.len() {
            bits |= 1 << inputs[n] as u32;
            n += 1;
        }
        HudInputs(bits)
    }

    /// Whether `input` is in the set.
    pub const fn has(self, input: HudInput) -> bool {
        self.0 & (1 << input as u32) != 0
    }

    /// Whether the set is empty.
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// The inputs of this set that are not in `other`.
    #[must_use]
    pub const fn without(self, other: HudInputs) -> HudInputs {
        HudInputs(self.0 & !other.0)
    }

    /// The inputs of the set, in the order of [`HudInput::ALL`].
    pub fn iter(self) -> impl Iterator<Item = HudInput> {
        HudInput::ALL.into_iter().filter(move |i| self.has(*i))
    }

    /// The set as the game and a program write it to each other: bit `n` for the input with
    /// code `n`.
    #[doc(hidden)]
    pub const fn bits(self) -> u32 {
        self.0
    }

    /// The set a written number stands for; `None` when it names an input there is not.
    #[doc(hidden)]
    pub const fn from_bits(bits: u32) -> Option<HudInputs> {
        if bits & !Self::ALL.0 == 0 {
            Some(HudInputs(bits))
        } else {
            None
        }
    }
}

impl From<&[HudInput]> for HudInputs {
    fn from(inputs: &[HudInput]) -> HudInputs {
        HudInputs::of(inputs)
    }
}

/// A piece of the game's own HUD, which a mod's piece may replace.
///
/// A `[[hud_pieces]]` entry of the mod's manifest names one with `replaces = "<id>"`
/// ([`GamePiece::id`]). While that piece of the mod is switched on for a player (the mod's HUD
/// page) and the mod's program runs, the game does not draw its own piece in that player's
/// view and the mod's piece is drawn. The mod's piece has the game piece's row on the HUD
/// page. Two mods in force that replace the same piece are a conflict, which the Mods page
/// shows when the mods are read: the second is not taken.
///
/// # Places and sizes
///
/// The places below are those of the game's piece with one player on the screen, in the units
/// a drawing is made in: a view 600 units high and 800 wide at 4:3, measured from the view's
/// top left corner. The game keeps the pieces of the left to the view's left edge, those of
/// the right to its right edge and the bar to its top, so in a wider view
/// ([`HudView::width`] is more than 800) add `view.width - 800` to the `x` of the pieces
/// marked *right*, and half of it to those marked *centre*; an [`Anchor`](crate::draw::Anchor)
/// at that edge does it without arithmetic. With "flat" the game means the progress bar
/// switched off: the pieces at the top then sit 32 units higher.
///
/// | Piece | `id` | x, y | Size | Kept to | Shows | Input |
/// | --- | --- | --- | --- | --- | --- | --- |
/// | [`ProgressBar`](GamePiece::ProgressBar) | `progress_bar` | 0, 0 | view's width by 32 | top, full width | the stage as a bar, the cars' markers | [`HudInput::Course`], [`HudBar`] |
/// | [`Splits`](GamePiece::Splits) | `splits` | 20, 1 and 700, 1 | 96 by 30 each | top left, top *right* | the rival behind (left cap) and ahead (right cap), with the gap | [`HudInput::Times`] |
/// | [`DriverPanel`](GamePiece::DriverPanel) | `driver_panel` | 14, 51 | 150 by 42 | top left | the car's picture and its place | [`HudInput::Position`], [`HudInput::Engine`] (`car`) |
/// | [`StageClock`](GamePiece::StageClock) | `stage_clock` | 15, 88 | 170 by 34 | top left | the stopwatch and the stage time | [`HudInput::Times`] |
/// | [`PaceNotes`](GamePiece::PaceNotes) | `pace_notes` | 272, 54 | 256 by 58 | top *centre* | up to four signs of the co-driver's notes | [`HudInput::PaceNotes`] |
/// | [`StartLights`](GamePiece::StartLights) | `start_lights` | 336, 200 | 128 by 64 | *centre* | the lights of the countdown | [`HudInput::StartLights`] |
/// | [`Messages`](GamePiece::Messages) | `messages` | 220, 132 | 360 by 25 | *centre* | the message for the driver | [`HudInput::Messages`] |
/// | [`RevCounter`](GamePiece::RevCounter) | `rev_counter` | 33, 440 | 128 by 128 | bottom left | the dial and its needle | [`HudInput::Engine`] |
/// | [`Gear`](GamePiece::Gear) | `gear` | 9, 533 | 46 by 60 | bottom left | the gear in its frame | [`HudInput::Engine`] |
/// | [`Speed`](GamePiece::Speed) | `speed` | 67, 575 | 60 by 15 | bottom left | the speed in figures | [`HudInput::Speed`] |
/// | [`Minimap`](GamePiece::Minimap) | `minimap` | 642, 440 | 126 by 128 | bottom *right* | the map round the car, turning with it, and the other players' cars | [`HudInput::Map`] |
/// | [`Pause`](GamePiece::Pause) | `pause` | 220, 132 | 360 by 25 | *centre* | the notice of a paused race, while it lasts | [`HudInput::Pause`] |
/// | [`QuitQuestion`](GamePiece::QuitQuestion) | `quit_question` | 220, 132 | 360 by 25 | *centre* | the question whether to retire, while it is asked | [`HudInput::QuitQuestion`] |
/// | [`TyreChange`](GamePiece::TyreChange) | `tyre_change` | 0, 0 | the whole view | whole view | the screen of a roadside tyre change: the wheel turning, the prompt, the time | [`HudInput::TyreChange`] |
/// | [`OverviewMap`](GamePiece::OverviewMap) | `overview_map` | the free quarter | the quarter | see below | the whole course's map in the quarter that three players leave free | [`HudInput::Map`] |
///
/// The last three rows are drawn while their moment lasts only: the program is not called for
/// `pause` while the race is not paused, for `quit_question` while the question is not asked, and
/// for `tyre_change` while no change is under way, so a piece of the mod need not look for the
/// moment. The pause notice and the question to retire are not part of the `messages` piece's
/// [`CarState::message`] while their pieces exist; a mod that replaces `messages` and not them
/// leaves the game to draw them.
///
/// The `overview_map` piece is made for the quarter of a three-player split screen that no
/// player has. Its view *is* that quarter: [`HudView::width`] and `height` are the quarter's
/// (the height is 600 units as ever), and it is drawn once for the race, not for each player
/// (the manifest's `per_player = false`; the player is 0). It is called only in a race of three
/// players. The game's own piece shows the course's map there with a square for each player's
/// car; the piece's input [`HudInput::Map`] gives the route and every car in map pixels
/// ([`RaceMap::width`], [`RaceMap::height`]).
///
/// The game has no damage diagram of its own: damage is shown as messages. The rear mirror is a
/// view of the scene, not a piece of the HUD, and cannot be replaced.
///
/// With two players the game draws each piece once for each player, smaller and in that
/// player's half; with three or four, in that player's part. A piece of the mod that replaces
/// one should be `per_player = true`, so that it is drawn for each player in the player's own
/// view, whose units are again 600 high.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum GamePiece {
    /// The bar along the top: the stage in parts, with a marker for each car on it.
    ProgressBar = 0,
    /// The rev counter: the dial's face and its needle.
    RevCounter = 1,
    /// The gear: its frame and the digit or letter in it.
    Gear = 2,
    /// The speed in figures, under the rev counter.
    Speed = 3,
    /// The stopwatch and the stage time.
    StageClock = 4,
    /// The two clocks on the progress bar's end caps: the rival behind and the rival ahead,
    /// each with the time between it and the car.
    Splits = 5,
    /// The round map at the bottom right, its frame and the markers of the other cars.
    Minimap = 6,
    /// The car's picture and the car's place in the race.
    DriverPanel = 7,
    /// The message the game shows the driver: the countdown's words, a split time, a warning
    /// of damage. Not the notice of a paused race and the question to retire, which are the
    /// pieces [`Pause`](GamePiece::Pause) and [`QuitQuestion`](GamePiece::QuitQuestion).
    Messages = 8,
    /// The signs of the co-driver's pace notes.
    PaceNotes = 9,
    /// The start lights of the countdown.
    StartLights = 10,
    /// The notice of a paused race: its text on its plate.
    Pause = 11,
    /// The question whether to retire ("Retire? (y/n)"): what is drawn of it; the keys that
    /// answer it stay the game's.
    QuitQuestion = 12,
    /// The screen of the roadside tyre change that follows a lost wheel: the wheel turning and
    /// what is written round it.
    TyreChange = 13,
    /// The map of the whole course in the part of a three-player screen no player has.
    OverviewMap = 14,
}

impl GamePiece {
    /// Every piece, in the order of the table.
    pub const ALL: [GamePiece; 15] = [
        GamePiece::ProgressBar,
        GamePiece::RevCounter,
        GamePiece::Gear,
        GamePiece::Speed,
        GamePiece::StageClock,
        GamePiece::Splits,
        GamePiece::Minimap,
        GamePiece::DriverPanel,
        GamePiece::Messages,
        GamePiece::PaceNotes,
        GamePiece::StartLights,
        GamePiece::Pause,
        GamePiece::QuitQuestion,
        GamePiece::TyreChange,
        GamePiece::OverviewMap,
    ];

    /// The piece's id, as a manifest's `replaces` names it.
    pub fn id(self) -> &'static str {
        match self {
            GamePiece::ProgressBar => "progress_bar",
            GamePiece::RevCounter => "rev_counter",
            GamePiece::Gear => "gear",
            GamePiece::Speed => "speed",
            GamePiece::StageClock => "stage_clock",
            GamePiece::Splits => "splits",
            GamePiece::Minimap => "minimap",
            GamePiece::DriverPanel => "driver_panel",
            GamePiece::Messages => "messages",
            GamePiece::PaceNotes => "pace_notes",
            GamePiece::StartLights => "start_lights",
            GamePiece::Pause => "pause",
            GamePiece::QuitQuestion => "quit_question",
            GamePiece::TyreChange => "tyre_change",
            GamePiece::OverviewMap => "overview_map",
        }
    }

    /// The piece with this id; `None` for an id that is none of them.
    pub fn from_id(id: &str) -> Option<GamePiece> {
        GamePiece::ALL.into_iter().find(|piece| piece.id() == id)
    }
}

/// The version of the view record.
const VIEW_VERSION: u16 = 1;
/// The version of a car's record.
const CAR_VERSION: u16 = 1;
/// The version of the map's record.
const MAP_VERSION: u16 = 1;
/// The version of a setting's record.
const SETTING_VERSION: u16 = 1;
/// Where the game's progress bar's parts begin, in units from the view's left edge, and how far
/// from the view's right edge they end, in a view of the layout's own shape (800 across).
const BAR_FROM_LEFT: f32 = 137.0;
const BAR_FROM_RIGHT: f32 = 113.0;

/// How much a screen's edges may fall short of the view's, in units (rounding of the pixels' sizes).
const SLACK: f32 = 1e-3;

/// What the view shows: a race being driven, or a replay being watched.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum ViewMode {
    /// A race the player drives.
    Race = 0,
    /// A replay.
    Replay = 1,
}

impl ViewMode {
    /// The mode a written code stands for.
    #[doc(hidden)]
    pub fn from_code(code: u8) -> Option<ViewMode> {
        match code {
            0 => Some(ViewMode::Race),
            1 => Some(ViewMode::Replay),
            _ => None,
        }
    }
}

/// The view a piece is drawn in: the whole screen, or one player's part of a split screen for
/// a piece that is `per_player`.
///
/// Every coordinate of a drawing is in the view's **units**, not in pixels: the view is always
/// 600 units high, and as wide as its shape makes it (800 at 4:3, about 1067 at 16:9). The
/// game scales the units to the screen, so a drawing is the same size at every resolution and
/// a program never learns the resolution.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct HudView {
    /// The player whose view it is, 0 to 3 (0 for a piece that is not `per_player`).
    pub player: u8,
    /// The view's width in units: 600 times the view's width over its height.
    pub width: f32,
    /// The view's height in units: always 600.
    pub height: f32,
    /// The left edge of the view's part of the screen, in units: always 0 (the view is the
    /// part).
    pub part_x: f32,
    /// The top edge of the view's part, in units: always 0.
    pub part_y: f32,
    /// The width of the view's part, in units: the same as `width`.
    pub part_width: f32,
    /// The height of the view's part, in units: the same as `height`.
    pub part_height: f32,
    /// How far in from every edge a piece should stay, in units, to be clear of what covers the
    /// screen's edges (a phone's notch); 0 on a plain screen.
    pub safe_inset: f32,
    /// The view's width over its height (1.333 at 4:3).
    pub aspect: f32,
    /// A count of the frames the game has drawn the mods' HUD in; it goes up by one each
    /// frame.
    pub frame: u32,
    /// Milliseconds since this handler was last called for this piece and view, at most
    /// 10 000; 0 for the first call.
    pub delta_ms: u32,
    /// Whether the view shows a race or a replay.
    pub mode: ViewMode,
    /// The camera the view looks through, by the game's number (0 is the first of the
    /// player's camera key).
    pub camera: u8,
    /// The weather: 0 clear, 1 rain, 2 snow.
    pub weather: u8,
    /// Whether the viewed car's speed is in kilometres an hour (`true`) or miles an hour: the
    /// player's own choice of units, which [`CarState::speed`] follows.
    pub metric: bool,
}

impl HudView {
    #[doc(hidden)]
    pub fn write(&self, out: &mut Out) {
        out.u8(self.player)
            .f32(self.width)
            .f32(self.height)
            .f32(self.part_x)
            .f32(self.part_y)
            .f32(self.part_width)
            .f32(self.part_height)
            .f32(self.safe_inset)
            .f32(self.aspect)
            .u32(self.frame)
            .u32(self.delta_ms)
            .u8(self.mode as u8)
            .u8(self.camera)
            .u8(self.weather)
            .bool(self.metric);
    }

    #[doc(hidden)]
    pub fn read(f: &mut Fields<'_>) -> Option<HudView> {
        Some(HudView {
            player: f.u8()?,
            width: f.f32()?,
            height: f.f32()?,
            part_x: f.f32()?,
            part_y: f.f32()?,
            part_width: f.f32()?,
            part_height: f.f32()?,
            safe_inset: f.f32()?,
            aspect: f.f32()?,
            frame: f.u32()?,
            delta_ms: f.u32()?,
            mode: ViewMode::from_code(f.u8()?)?,
            camera: f.u8()?,
            weather: f.u8()?,
            metric: f.bool()?,
        })
    }
}

/// Where the whole screen (the player's part of it) lies in the view's units.
///
/// The view is the area the HUD keeps to (the player's HUD setting), which may be narrower
/// than the screen. A piece that wants to fill the screen's width, as the game's top bar does,
/// learns here how far it reaches. Measured from the view's left and top edges (unit 0, 0),
/// whatever the [`Anchor`](crate::draw::Anchor): `left` and `top` are zero or less, and the
/// screen reaches at least over the view.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct HudScreen {
    /// The screen's left edge, in units: at or left of the view's (0 or less).
    pub left: f32,
    /// The screen's top edge, in units: at or above the view's (0 or less).
    pub top: f32,
    /// The screen's width, in units.
    pub width: f32,
    /// The screen's height, in units.
    pub height: f32,
}

impl HudScreen {
    /// Whether the numbers can be: finite, a screen with some size, reaching over the view.
    pub fn is_valid(&self, view: &HudView) -> bool {
        let finite = [self.left, self.top, self.width, self.height]
            .iter()
            .all(|v| v.is_finite());
        finite
            && self.left <= SLACK
            && self.top <= SLACK
            && self.left + self.width >= view.width - SLACK
            && self.top + self.height >= view.height - SLACK
    }

    fn write(&self, out: &mut Out) {
        out.f32(self.left)
            .f32(self.top)
            .f32(self.width)
            .f32(self.height);
    }

    fn read(f: &mut Fields<'_>) -> Option<HudScreen> {
        Some(HudScreen {
            left: f.f32()?,
            top: f.f32()?,
            width: f.f32()?,
            height: f.f32()?,
        })
    }
}

/// Where the game's own progress bar's parts lie across the view.
///
/// In units from the view's left edge (whatever the [`Anchor`](crate::draw::Anchor); with a
/// centre anchor, take half the view's width off): from the left edge of its first part to the
/// right edge of its last. Its end caps, which hold the clocks of the cars ahead and behind
/// ([`GamePiece::Splits`]), lie outside, between this and the view's edges. The game's bar
/// takes the width the view has between its caps (a wide view stretches its middle), so a
/// piece that replaces the bar draws its parts between the same two places.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct HudBar {
    /// The left edge of the bar's first part, in units from the view's left edge.
    pub left: f32,
    /// The right edge of the bar's last part, in units from the view's left edge.
    pub right: f32,
}

impl HudBar {
    /// The bar of a view in the layout's own shape stretched over its width: what a program told by
    /// a host that does not say gets.
    pub fn of_view(view: &HudView) -> HudBar {
        HudBar {
            left: BAR_FROM_LEFT,
            right: (view.width - BAR_FROM_RIGHT).max(BAR_FROM_LEFT),
        }
    }

    /// Whether the numbers can be: finite, the bar with some width, inside the view.
    pub fn is_valid(&self, view: &HudView) -> bool {
        self.left.is_finite()
            && self.right.is_finite()
            && self.left >= -SLACK
            && self.left < self.right
            && self.right <= view.width + SLACK
    }

    fn write(&self, out: &mut Out) {
        out.f32(self.left).f32(self.right);
    }

    fn read(f: &mut Fields<'_>) -> Option<HudBar> {
        Some(HudBar {
            left: f.f32()?,
            right: f.f32()?,
        })
    }
}

/// The engine of a car, as its rev counter shows it ([`HudInput::Engine`]).
///
/// The revs are in revolutions a minute. `idle_rpm`, `red_line_rpm`, `max_rpm`, `gears` and
/// `car` belong to the car and stay the same for as long as the view shows it; a piece that
/// prepares something for a car (a dial with the car's scale) does it again when `car` or
/// `max_rpm` changes, which happens when a race starts and when a replay's view goes to another
/// car.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct Engine {
    /// The engine's speed now, in revolutions a minute: what the game's needle shows. Never
    /// below `idle_rpm`; it may pass `max_rpm` for a moment, when a low gear is forced at speed.
    /// Changes every frame.
    pub rpm: f32,
    /// The gear: -1 reverse, 0 neutral, 1 to `gears`. Changes when the driver or the automatic
    /// gearbox changes gear.
    pub gear: i8,
    /// The revs the engine idles at.
    pub idle_rpm: f32,
    /// Where the red zone of a rev counter begins: the revs at which the game's automatic
    /// gearbox changes up. Between `idle_rpm` and `max_rpm`.
    pub red_line_rpm: f32,
    /// The top of the engine's revs: the game cuts the engine's power at it. From 1000 up
    /// (the game's own cars have 7000 to 9500).
    pub max_rpm: f32,
    /// How many forward gears the car has, 3 to 7.
    pub gears: u8,
    /// Which car it is: its number among the game's cars, 0 to 255, counting the cars the mods
    /// in force add (the number [`MenuObject::Car`](crate::menu::MenuObject::Car) takes).
    pub car: u8,
}

impl Engine {
    fn write(&self, out: &mut Out) {
        out.f32(self.rpm)
            .u8(self.gear as u8)
            .f32(self.idle_rpm)
            .f32(self.red_line_rpm)
            .f32(self.max_rpm)
            .u8(self.gears)
            .u8(self.car);
    }

    fn read(f: &mut Fields<'_>) -> Option<Engine> {
        Some(Engine {
            rpm: f.f32()?,
            gear: f.u8()? as i8,
            idle_rpm: f.f32()?,
            red_line_rpm: f.f32()?,
            max_rpm: f.f32()?,
            gears: f.u8()?,
            car: f.u8()?,
        })
    }
}

/// A rival of a car at the last timed place, as the game's progress bar shows one on an end
/// cap ([`HudInput::Times`], [`GamePiece::Splits`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct Rival {
    /// The rival's number as the game's bar labels it: its place in the field at that timed
    /// place, from 0 for the first, at most 22.
    pub number: u8,
    /// The time between the rival and the car at that place, in milliseconds, as the game's
    /// clock shows it: positive when the rival was there first.
    pub gap_ms: i32,
}

impl Rival {
    fn write(rival: &Option<Rival>, out: &mut Out) {
        match rival {
            None => out.bool(false),
            Some(rival) => out.bool(true).u8(rival.number).i32(rival.gap_ms),
        };
    }

    fn read(f: &mut Fields<'_>) -> Option<Option<Rival>> {
        if !f.bool()? {
            return Some(None);
        }
        Some(Some(Rival {
            number: f.u8()?,
            gap_ms: f.i32()?,
        }))
    }
}

/// Who drives a car of the race ([`CarState::driver`], [`MapCar::driver`]). Always given, whatever
/// inputs the piece asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum Driver {
    /// A player at this computer. The number is the player's, from 0: in a split screen the
    /// player whose view follows the car ([`HudView::player`]), else 0. In a replay, the car a
    /// player of this computer drove when the race was recorded.
    Player(u8),
    /// A player at another computer of a network race.
    Network,
    /// The computer: an opponent of the field, or a car the game drives for no player.
    Computer,
}

impl Driver {
    /// Whether a person drives the car: a player at this computer or at another one of a network
    /// race. `false` for the computer's cars.
    pub const fn is_human(self) -> bool {
        matches!(self, Driver::Player(_) | Driver::Network)
    }

    fn write(self, out: &mut Out) {
        match self {
            Driver::Player(player) => out.u8(0).u8(player),
            Driver::Network => out.u8(1),
            Driver::Computer => out.u8(2),
        };
    }

    fn read(f: &mut Fields<'_>) -> Option<Driver> {
        match f.u8()? {
            0 => Some(Driver::Player(f.u8()?)),
            1 => Some(Driver::Network),
            2 => Some(Driver::Computer),
            _ => None,
        }
    }
}

/// A colour as a drawing gives one ([`DrawCmd`](crate::draw::DrawCmd)'s `color`): red, green, blue
/// and alpha, 0 to 255 each.
fn write_color(color: Option<[u8; 4]>, out: &mut Out) {
    match color {
        None => out.bool(false),
        Some([r, g, b, a]) => out.bool(true).u8(r).u8(g).u8(b).u8(a),
    };
}

fn read_color(f: &mut Fields<'_>) -> Option<Option<[u8; 4]>> {
    if !f.bool()? {
        return Some(None);
    }
    Some(Some([f.u8()?, f.u8()?, f.u8()?, f.u8()?]))
}

/// A car of the race, as the game's HUD has it in this frame.
///
/// `slot`, `driver` and `marker_color` are always given. Each other field belongs to one
/// [`HudInput`] and is 0, empty or `None` when the piece did not ask for that input (each field
/// says which).
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct CarState {
    /// The car's number in the race, 0 to [`MAX_HUD_CARS`] - 1. [`HudFrameIn::viewed`] is the
    /// slot of the car the view follows.
    pub slot: u8,
    /// Who drives the car: a player at this computer, a player of a network race, or the
    /// computer. Always given.
    pub driver: Driver,
    /// The colour the game's own HUD marks the car in, on its map and on its progress bar:
    /// in a split screen each player's own (white for the first player, then red, orange and
    /// yellow), in a network race white for this computer's player and a colour of each other
    /// player's, white for the one player of a race driven alone. `None` for a car of the
    /// computer, which the game's HUD does not mark. Always given.
    pub marker_color: Option<[u8; 4]>,
    /// The car's place in the race, 1 for the first; 0 when the race has no places (a stage
    /// driven alone). With [`HudInput::Position`].
    pub position: u8,
    /// The lap: always 0, a stage has no laps. With [`HudInput::Position`].
    pub lap: u16,
    /// The last checkpoint the car passed, from 0 at the start line (a stage has a checkpoint
    /// every few metres of road). With [`HudInput::Position`] or [`HudInput::Course`].
    pub checkpoint: u16,
    /// The speed in the figures the game's HUD shows: whole miles an hour, or kilometres an
    /// hour when the player chose those ([`HudView::metric`]). With [`HudInput::Speed`].
    pub speed: f32,
    /// The engine's speed in revolutions a minute, as [`Engine::rpm`]. With
    /// [`HudInput::Speed`].
    pub rpm: f32,
    /// The gear: -1 reverse, 0 neutral, 1 to 7. With [`HudInput::Speed`].
    pub gear: i8,
    /// The steering, from -1 (full left) to 1 (full right). With [`HudInput::Speed`].
    pub steering: f32,
    /// The throttle pedal, 0 (up) to 1 (down). With [`HudInput::Speed`].
    pub throttle: f32,
    /// The brake pedal, 0 to 1. With [`HudInput::Speed`].
    pub brake: f32,
    /// The stage time so far, in milliseconds (the game counts hundredths of a second); 0
    /// before the start. With [`HudInput::Times`].
    pub stage_ms: u32,
    /// Penalty time, in milliseconds: always 0, the game adds penalties to the stage time.
    /// With [`HudInput::Times`].
    pub penalty_ms: u32,
    /// The stage time at each timed place the car has passed, in milliseconds, in order; at
    /// most [`MAX_SPLITS`], and at most 16 on a stage of the game. With [`HudInput::Times`].
    pub splits: Vec<u32>,
    /// The rival ahead at the last timed place: what the right end cap of the game's progress
    /// bar shows. `None` when there is none (before the first timed place, a stage driven
    /// alone with no times to beat). With [`HudInput::Times`].
    pub ahead: Option<Rival>,
    /// The rival behind at the last timed place: what the left end cap shows. With
    /// [`HudInput::Times`].
    pub behind: Option<Rival>,
    /// The 51 damage gauges ([`gauge`] names their places), each from 0 (whole) towards 100
    /// (gone). Empty without [`HudInput::Damage`].
    pub damage: Vec<u32>,
    /// The engine. `None` without [`HudInput::Engine`].
    pub engine: Option<Engine>,
    /// The pace notes the co-driver has called for the stretch ahead, the nearest first, at
    /// most [`MAX_PACE_NOTES`]: each the number of the game's sign for it, 0 to 15 (the picture
    /// [`GamePicture::PaceNote`](crate::picture::GamePicture::PaceNote) of the same number).
    /// Empty when none is called, for a car no player drives, and without
    /// [`HudInput::PaceNotes`].
    pub notes: Vec<u8>,
    /// The start lights that are lit in the countdown, 0 to 5 as the game's own lights show
    /// them; `None` when the lights are not shown (before the countdown, after the start,
    /// after a false start) and without [`HudInput::StartLights`].
    pub start_lights: Option<u8>,
    /// The message the game shows the car's driver now, in the game's language ("GO!", a split
    /// time's words, a warning of damage); `None` when it shows none, for a car no view
    /// follows, and without [`HudInput::Messages`]. The game's own banner blinks; the text here
    /// is given for as long as the message lasts.
    pub message: Option<String>,
    /// The words of the notice a paused race shows, in the game's language, for as long as the
    /// pause lasts; `None` when the race is not paused, for a car no view follows, and without
    /// [`HudInput::Pause`].
    pub pause: Option<String>,
    /// The words of the question whether to retire, in the game's language ("Retire? (y/n)"),
    /// for as long as it is asked; `None` otherwise, for a car no view follows, and without
    /// [`HudInput::QuitQuestion`].
    pub quit_question: Option<String>,
    /// The roadside tyre change this car is under, from its start until the game's screen of
    /// it is gone; `None` when the car is in none and without [`HudInput::TyreChange`].
    pub tyre_change: Option<TyreChange>,
}

/// What a roadside tyre change is at ([`CarState::tyre_change`]).
///
/// The change follows a lost wheel once the car has stood still for a while: the player presses
/// the button while a wheel turns on the screen, and the nearer the press is to a whole turn
/// the less time the change takes.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct TyreChange {
    /// The first wheel the change is for, 0 front left, 1 front right, 2 rear left, 3 rear
    /// right (the order of [`WHEELS`]); `None` once the wheels are on again, when the screen
    /// shows the time.
    pub wheel: Option<u8>,
    /// How far the turning wheel is, 0 up to 1 for a whole turn, from its upright place: a
    /// press is timed by how near it comes to 1. The wheel turns once in half a second, so
    /// the drawing is asked for every frame.
    pub progress: f32,
    /// Where the change is.
    pub stage: TyreStage,
    /// The time the change took, in milliseconds, once it is [`TyreStage::Done`]; 0 before.
    pub time_ms: u32,
}

/// Where a roadside tyre change is ([`TyreChange::stage`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum TyreStage {
    /// The screen is up; the wheel waits for the button to be let go.
    Waiting = 0,
    /// The wheel turns, and the next press ends the change.
    Turning = 1,
    /// The button was pressed: the time is [`TyreChange::time_ms`].
    Done = 2,
}

impl TyreStage {
    #[doc(hidden)]
    pub fn from_code(code: u8) -> Option<TyreStage> {
        match code {
            0 => Some(TyreStage::Waiting),
            1 => Some(TyreStage::Turning),
            2 => Some(TyreStage::Done),
            _ => None,
        }
    }
}

impl TyreChange {
    fn write(&self, out: &mut Out) {
        out.option_u8(self.wheel)
            .f32(self.progress)
            .u8(self.stage as u8)
            .u32(self.time_ms);
    }

    fn read(f: &mut Fields<'_>) -> Option<TyreChange> {
        let wheel = f.option_u8()?;
        if wheel.is_some_and(|w| usize::from(w) >= WHEELS) {
            return None;
        }
        Some(TyreChange {
            wheel,
            progress: f.f32()?,
            stage: TyreStage::from_code(f.u8()?)?,
            time_ms: f.u32()?,
        })
    }
}

impl CarState {
    /// A car of the computer with only its slot: every other field as a piece that asked for no
    /// input gets it. For a program's own tests.
    pub fn new(slot: u8) -> CarState {
        CarState {
            slot,
            driver: Driver::Computer,
            marker_color: None,
            position: 0,
            lap: 0,
            checkpoint: 0,
            speed: 0.0,
            rpm: 0.0,
            gear: 0,
            steering: 0.0,
            throttle: 0.0,
            brake: 0.0,
            stage_ms: 0,
            penalty_ms: 0,
            splits: Vec::new(),
            ahead: None,
            behind: None,
            damage: Vec::new(),
            engine: None,
            notes: Vec::new(),
            start_lights: None,
            message: None,
            pause: None,
            quit_question: None,
            tyre_change: None,
        }
    }

    #[doc(hidden)]
    pub fn write(&self, out: &mut Out) {
        out.u8(self.slot);
        self.driver.write(out);
        write_color(self.marker_color, out);
        out.u8(self.position)
            .u16(self.lap)
            .u16(self.checkpoint)
            .f32(self.speed)
            .f32(self.rpm)
            .u8(self.gear as u8)
            .f32(self.steering)
            .f32(self.throttle)
            .f32(self.brake)
            .u32(self.stage_ms)
            .u32(self.penalty_ms)
            .count(self.splits.len());
        for split in &self.splits {
            out.u32(*split);
        }
        Rival::write(&self.ahead, out);
        Rival::write(&self.behind, out);
        out.count(self.damage.len());
        for gauge in &self.damage {
            out.u32(*gauge);
        }
        match &self.engine {
            None => {
                out.bool(false);
            }
            Some(engine) => {
                out.bool(true);
                engine.write(out);
            }
        }
        out.count(self.notes.len());
        for note in &self.notes {
            out.u8(*note);
        }
        out.option_u8(self.start_lights);
        for text in [&self.message, &self.pause, &self.quit_question] {
            match text {
                None => out.bool(false),
                Some(text) => out.bool(true).text(text),
            };
        }
        match &self.tyre_change {
            None => {
                out.bool(false);
            }
            Some(change) => {
                out.bool(true);
                change.write(out);
            }
        }
    }

    /// Reads a car. The lists have their limits ([`MAX_SPLITS`], the gauges,
    /// [`MAX_PACE_NOTES`], [`MAX_HUD_MESSAGE_CHARS`]): a longer one is refused.
    #[doc(hidden)]
    pub fn read(f: &mut Fields<'_>) -> Option<CarState> {
        let mut car = CarState::new(f.u8()?);
        car.driver = Driver::read(f)?;
        car.marker_color = read_color(f)?;
        car.position = f.u8()?;
        car.lap = f.u16()?;
        car.checkpoint = f.u16()?;
        car.speed = f.f32()?;
        car.rpm = f.f32()?;
        car.gear = f.u8()? as i8;
        car.steering = f.f32()?;
        car.throttle = f.f32()?;
        car.brake = f.f32()?;
        car.stage_ms = f.u32()?;
        car.penalty_ms = f.u32()?;
        let n = usize::from(f.u16()?);
        if n > MAX_SPLITS {
            return None;
        }
        for _ in 0..n {
            car.splits.push(f.u32()?);
        }
        car.ahead = Rival::read(f)?;
        car.behind = Rival::read(f)?;
        let n = usize::from(f.u16()?);
        if n != 0 && n != DAMAGE_GAUGES {
            return None;
        }
        for _ in 0..n {
            car.damage.push(f.u32()?);
        }
        if f.bool()? {
            car.engine = Some(Engine::read(f)?);
        }
        let n = usize::from(f.u16()?);
        if n > MAX_PACE_NOTES {
            return None;
        }
        for _ in 0..n {
            car.notes.push(f.u8()?);
        }
        car.start_lights = f.option_u8()?;
        for place in [&mut car.message, &mut car.pause, &mut car.quit_question] {
            if f.bool()? {
                let text = f.text()?;
                if text.chars().count() > MAX_HUD_MESSAGE_CHARS {
                    return None;
                }
                *place = Some(String::from(text));
            }
        }
        if f.bool()? {
            car.tyre_change = Some(TyreChange::read(f)?);
        }
        Some(car)
    }
}

/// A car on the map ([`RaceMap::cars`]).
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct MapCar {
    /// The car's slot, as [`CarState::slot`].
    pub slot: u8,
    /// Where the car is on the map, in map pixels from the map's left edge.
    pub x: f32,
    /// Where the car is on the map, in map pixels from the map's top edge.
    pub y: f32,
    /// Which way the car points, in radians: 0 up the map, growing clockwise (a quarter turn,
    /// about 1.571, is to the map's right).
    pub heading: f32,
    /// Who drives the car, as [`CarState::driver`].
    pub driver: Driver,
    /// The colour the game's own map marks the car in, as [`CarState::marker_color`]; `None`
    /// for a car of the computer.
    pub marker_color: Option<[u8; 4]>,
}

impl MapCar {
    /// The computer's car of slot `slot` at the map place (`x`, `y`), pointing `heading`. The
    /// game makes the ones a piece is told of; this is for a program's own tests.
    pub fn new(slot: u8, x: f32, y: f32, heading: f32) -> MapCar {
        MapCar {
            slot,
            x,
            y,
            heading,
            driver: Driver::Computer,
            marker_color: None,
        }
    }
}

/// The map of the stage with the route and the cars on it ([`HudInput::Map`]).
///
/// The game's stages lie on one large map. Places on it are in **map pixels**: x from the
/// map's left edge to the right, y from its top edge down, `pixels_per_metre` of them to a
/// metre of ground (a pixel is about ten metres). The game's own round map shows the 126 map
/// pixels round the car, turned so that the car points up.
///
/// The `route` is the same for the whole of a race; the `cars` move every frame, so a drawing
/// that shows them is asked for every frame.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct RaceMap {
    /// How many map pixels a metre of ground is: 0.096 on the game's maps.
    pub pixels_per_metre: f32,
    /// The whole map's width, in map pixels (2048 for the game's maps).
    pub width: f32,
    /// The whole map's height, in map pixels.
    pub height: f32,
    /// The part of the map that the picture
    /// [`GamePicture::Map`](crate::picture::GamePicture::Map) holds for this view now, in map
    /// pixels: 128 by 128 of them round the viewed car, north up. The game moves it in steps of
    /// 16 map pixels as the car nears its edge. A rectangle of no size when the view has no
    /// map picture.
    pub window: RectF,
    /// The route: the middle of the road from the start to the finish, as points in map
    /// pixels, in the order they are driven; at most [`MAX_MAP_ROUTE_POINTS`] (a long course is
    /// thinned evenly). Empty when the course has no checkpoints.
    pub route: Vec<Point>,
    /// Every car of the race that is on the course, by slot, with who drives it and the colour
    /// the game's own map marks it in.
    pub cars: Vec<MapCar>,
}

/// The bytes of a point of [`RaceMap::route`] in a frame's input: its two numbers.
const ROUTE_POINT_BYTES: usize = 8;

impl RaceMap {
    /// A map with no route and no cars. For a program's own tests.
    pub fn new(pixels_per_metre: f32, width: f32, height: f32) -> RaceMap {
        RaceMap {
            pixels_per_metre,
            width,
            height,
            window: RectF {
                x: 0.0,
                y: 0.0,
                w: 0.0,
                h: 0.0,
            },
            route: Vec::new(),
            cars: Vec::new(),
        }
    }

    fn write(&self, out: &mut Out) {
        out.f32(self.pixels_per_metre)
            .f32(self.width)
            .f32(self.height)
            .f32(self.window.x)
            .f32(self.window.y)
            .f32(self.window.w)
            .f32(self.window.h)
            .count(self.route.len());
        for point in &self.route {
            out.f32(point.x).f32(point.y);
        }
        out.count(self.cars.len());
        for car in &self.cars {
            out.u8(car.slot).f32(car.x).f32(car.y).f32(car.heading);
            car.driver.write(out);
            write_color(car.marker_color, out);
        }
    }

    fn read(f: &mut Fields<'_>) -> Option<RaceMap> {
        let mut map = RaceMap::new(f.f32()?, f.f32()?, f.f32()?);
        map.window = RectF {
            x: f.f32()?,
            y: f.f32()?,
            w: f.f32()?,
            h: f.f32()?,
        };
        let n = usize::from(f.u16()?);
        if n > MAX_MAP_ROUTE_POINTS {
            return None;
        }
        // The points are read in one go, and the list has room for all of them at once: a HUD
        // call's instructions are counted, and a route is the longest part of its input.
        let (points, _) = f
            .bytes(n * ROUTE_POINT_BYTES)?
            .as_chunks::<ROUTE_POINT_BYTES>();
        map.route.reserve_exact(n);
        map.route.extend(points.iter().map(|p| Point {
            x: f32::from_le_bytes([p[0], p[1], p[2], p[3]]),
            y: f32::from_le_bytes([p[4], p[5], p[6], p[7]]),
        }));
        let n = usize::from(f.u16()?);
        if n > MAX_HUD_CARS {
            return None;
        }
        map.cars.reserve_exact(n);
        for _ in 0..n {
            map.cars.push(MapCar {
                slot: f.u8()?,
                x: f.f32()?,
                y: f.f32()?,
                heading: f.f32()?,
                driver: Driver::read(f)?,
                marker_color: read_color(f)?,
            });
        }
        Some(map)
    }
}

/// Everything a HUD piece's handler is told for one drawing ([`Event::HudFrame`]).
///
/// [`Event::HudFrame`]: crate::event::Event::HudFrame
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct HudFrameIn {
    /// The view the piece is drawn in.
    pub view: HudView,
    /// The slot of the car the view follows ([`CarState::slot`]): the player's car in a race,
    /// the car being watched in a replay.
    pub viewed: u8,
    /// Where the whole screen lies in the view's units.
    pub screen: HudScreen,
    /// Where the game's progress bar's parts lie in the view's units.
    pub bar: HudBar,
    /// The cars of the race, at most [`MAX_HUD_CARS`], by slot. Each is filled in as far as
    /// the piece's inputs ask.
    pub cars: Vec<CarState>,
    /// The course's timed places and the cars' ways along it. Empty without
    /// [`HudInput::Course`].
    pub course: crate::course::CourseIn,
    /// The map. `None` without [`HudInput::Map`], and when the stage has no map.
    pub map: Option<RaceMap>,
    /// The settings of the piece's own mod, with the values the player chose on the mod's page
    /// of the Mods list (or their defaults). Always given; empty for a mod that declares none.
    /// [`Settings`] says how to read one.
    pub settings: Settings,
}

impl HudFrameIn {
    /// The car the view follows: the one of `cars` whose slot is `viewed`.
    pub fn viewed_car(&self) -> Option<&CarState> {
        self.car(self.viewed)
    }

    /// The car of slot `slot` among `cars`; `None` when the race has no car of that slot.
    pub fn car(&self, slot: u8) -> Option<&CarState> {
        self.cars.iter().find(|car| car.slot == slot)
    }

    /// The input block. Refused: more cars than a view may show.
    #[doc(hidden)]
    pub fn block(&self) -> Result<Vec<u8>, BlockError> {
        if self.cars.len() > MAX_HUD_CARS {
            return Err(BlockError::TooLong);
        }
        let mut block = BlockWriter::new();
        if !self.screen.is_valid(&self.view) || !self.bar.is_valid(&self.view) {
            return Err(BlockError::BadRecord(tag::IN_HUD_VIEW));
        }
        let mut view = Out::new(VIEW_VERSION);
        self.view.write(&mut view);
        view.u8(self.viewed);
        self.screen.write(&mut view);
        self.bar.write(&mut view);
        block.record(tag::IN_HUD_VIEW, &view.finish()?)?;
        for car in &self.cars {
            let mut out = Out::new(CAR_VERSION);
            car.write(&mut out);
            block.record(tag::IN_HUD_CAR, &out.finish()?)?;
        }
        self.course.write(&mut block, MAX_HUD_CARS)?;
        if let Some(map) = &self.map {
            if map.route.len() > MAX_MAP_ROUTE_POINTS || map.cars.len() > MAX_HUD_CARS {
                return Err(BlockError::TooLong);
            }
            let mut out = Out::new(MAP_VERSION);
            map.write(&mut out);
            block.record(tag::IN_HUD_MAP, &out.finish()?)?;
        }
        if self.settings.records().len() > MAX_MOD_SETTINGS {
            return Err(BlockError::TooLong);
        }
        for setting in self.settings.records() {
            let mut out = Out::new(SETTING_VERSION);
            setting.write(&mut out);
            block.record(tag::IN_HUD_SETTING, &out.finish()?)?;
        }
        Ok(block.finish())
    }

    /// The input a `hud.frame` call got, read back (a program's side). `None` for a block that is
    /// not one: no view, a car that does not read, more cars than a view may show.
    #[doc(hidden)]
    pub fn parse(bytes: &[u8]) -> Option<HudFrameIn> {
        let block = crate::block::Block::parse(bytes).ok()?;
        // One pass over the records, each kept by its tag (`CourseReader` says why the work for
        // one record is a function of its own); the view and the map are one each.
        let (mut view, mut map) = (None, None);
        let mut cars = Vec::new();
        let mut course = crate::course::CourseReader::new(&block, MAX_HUD_CARS);
        let mut settings = Vec::new();
        for record in block.records() {
            match record.tag {
                tag::IN_HUD_VIEW => keep_one(&mut view, record.data)?,
                tag::IN_HUD_MAP => keep_one(&mut map, record.data)?,
                tag::IN_HUD_CAR => take_car(&mut cars, record.data, block.len())?,
                tag::IN_HUD_SETTING => take_setting(&mut settings, record.data)?,
                _ => course.take(record)?,
            }
        }
        let mut rec = Rec::open(view?)?;
        let view = HudView::read(&mut rec.fields)?;
        let viewed = rec.fields.u8()?;
        if rec.version != VIEW_VERSION {
            return None;
        }
        let screen = HudScreen::read(&mut rec.fields)?;
        let bar = HudBar::read(&mut rec.fields)?;
        if !screen.is_valid(&view) || !bar.is_valid(&view) {
            return None;
        }
        let map = match map {
            Some(record) => Some(RaceMap::read(&mut Rec::open(record)?.fields)?),
            None => None,
        };
        Some(HudFrameIn {
            view,
            viewed,
            screen,
            bar,
            cars,
            course: course.finish(),
            map,
            settings: Settings::new(settings),
        })
    }
}

// The readers of one record are functions of their own, not inlined into the loop over the
// block's records: the game's interpreter charges a loop the instructions of its whole body each
// time round, the branches not taken with them.

/// Keeps `data`, the contents of a record a block has one of: `None` for a second.
fn keep_one<'a>(kept: &mut Option<&'a [u8]>, data: &'a [u8]) -> Option<()> {
    kept.is_none().then(|| *kept = Some(data))
}

/// Adds a car, given its room at the first (of `records`, the block's records, at most
/// [`MAX_HUD_CARS`]). `None`: a car that does not read, or one more than a view may show.
#[inline(never)]
fn take_car(cars: &mut Vec<CarState>, data: &[u8], records: usize) -> Option<()> {
    if cars.len() == MAX_HUD_CARS {
        return None;
    }
    if cars.is_empty() {
        cars.reserve_exact(records.min(MAX_HUD_CARS));
    }
    cars.push(CarState::read(&mut Rec::open(data)?.fields)?);
    Some(())
}

/// Adds a setting. `None`: one that does not read, or one more than a mod may have.
#[inline(never)]
fn take_setting(settings: &mut Vec<SettingRecord>, data: &[u8]) -> Option<()> {
    if settings.len() == MAX_MOD_SETTINGS {
        return None;
    }
    settings.push(SettingRecord::read(&mut Rec::open(data)?.fields)?);
    Some(())
}

/// The places of the damage gauges in [`CarState::damage`], in the game's own order.
///
/// A gauge goes from 0 (the part is whole) towards 100 (gone). `damage[gauge::ENGINE]` is the
/// engine's.
pub mod gauge {
    /// The engine's heat.
    pub const ENGINE_HEAT: usize = 6;
    /// The engine.
    pub const ENGINE: usize = 7;
    /// The exhaust.
    pub const EXHAUST: usize = 8;
    /// The turbo.
    pub const TURBO: usize = 9;
    /// The cooling.
    pub const COOLING: usize = 10;
    /// The clutch.
    pub const CLUTCH: usize = 11;
    /// The differential.
    pub const DIFFERENTIAL: usize = 12;
    /// The gearbox.
    pub const GEARBOX: usize = 22;
    /// The first of the four wheels' gauges of hits, in the order front left, front right,
    /// rear left, rear right (`damage[gauge::WHEEL_HIT + 3]` is the rear right's).
    pub const WHEEL_HIT: usize = 23;
    /// The body.
    pub const BODY: usize = 28;
    /// The electrics.
    pub const ELECTRICS: usize = 29;
    /// The first of the six lights' gauges: front left, front right, rear left, rear right,
    /// the spot lights, the brake light.
    pub const LIGHT: usize = 30;
    /// The lights as a whole.
    pub const LIGHTS: usize = 36;
    /// The steering.
    pub const STEERING: usize = 37;
    /// The first of the four wheels' suspension gauges, in the wheels' order.
    pub const SUSPENSION: usize = 38;
    /// The brakes.
    pub const BRAKES: usize = 45;
    /// The first of the four tyres' wear gauges, in the wheels' order.
    pub const TYRE: usize = 46;
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(crate) fn sample_car() -> CarState {
        CarState {
            driver: Driver::Player(2),
            marker_color: Some([240, 255, 0, 255]),
            position: 3,
            lap: 1,
            checkpoint: 40,
            speed: 123.5,
            rpm: 6000.0,
            gear: -1,
            steering: -0.25,
            throttle: 1.0,
            brake: 0.0,
            stage_ms: 61_000,
            penalty_ms: 5000,
            splits: alloc::vec![20_000, 41_000],
            ahead: Some(Rival {
                number: 2,
                gap_ms: -1250,
            }),
            behind: None,
            damage: (0..DAMAGE_GAUGES as u32).collect(),
            engine: Some(Engine {
                rpm: 6000.0,
                gear: -1,
                idle_rpm: 900.0,
                red_line_rpm: 7600.0,
                max_rpm: 8500.0,
                gears: 6,
                car: 4,
            }),
            notes: alloc::vec![3, 12],
            start_lights: Some(2),
            message: Some("GO!".into()),
            pause: Some("PAUSED".into()),
            quit_question: Some("Retire? (y/n)".into()),
            tyre_change: Some(TyreChange {
                wheel: Some(3),
                progress: 0.25,
                stage: TyreStage::Turning,
                time_ms: 0,
            }),
            ..CarState::new(2)
        }
    }

    fn view() -> HudView {
        HudView {
            player: 1,
            width: 640.0,
            height: 480.0,
            part_x: 320.0,
            part_y: 0.0,
            part_width: 320.0,
            part_height: 240.0,
            safe_inset: 16.0,
            aspect: 1.333,
            frame: 99,
            delta_ms: 16,
            mode: ViewMode::Replay,
            camera: 2,
            weather: 1,
            metric: true,
        }
    }

    #[test]
    fn a_view_and_a_car_round_trip() {
        let view = view();
        let mut out = Out::new(1);
        view.write(&mut out);
        let bytes = out.finish().unwrap();
        let mut rec = Rec::open(&bytes).unwrap();
        assert_eq!(HudView::read(&mut rec.fields), Some(view));
        assert!(rec.ends(1));

        for car in [sample_car(), CarState::new(7)] {
            let mut out = Out::new(1);
            car.write(&mut out);
            let bytes = out.finish().unwrap();
            let mut rec = Rec::open(&bytes).unwrap();
            assert_eq!(CarState::read(&mut rec.fields), Some(car));
            assert!(rec.ends(1));
        }
    }

    #[test]
    fn a_car_with_odd_lists_is_refused() {
        let unread = |car: CarState| {
            let mut out = Out::new(1);
            car.write(&mut out);
            let bytes = out.finish().unwrap();
            CarState::read(&mut Rec::open(&bytes).unwrap().fields).is_none()
        };
        assert!(unread(CarState {
            splits: alloc::vec![0; MAX_SPLITS + 1],
            ..sample_car()
        }));
        assert!(unread(CarState {
            damage: alloc::vec![0; 5],
            ..sample_car()
        }));
        assert!(unread(CarState {
            notes: alloc::vec![0; MAX_PACE_NOTES + 1],
            ..sample_car()
        }));
        assert!(unread(CarState {
            message: Some("x".repeat(MAX_HUD_MESSAGE_CHARS + 1)),
            ..sample_car()
        }));
        assert!(unread(CarState {
            pause: Some("x".repeat(MAX_HUD_MESSAGE_CHARS + 1)),
            ..sample_car()
        }));
        assert!(unread(CarState {
            quit_question: Some("x".repeat(MAX_HUD_MESSAGE_CHARS + 1)),
            ..sample_car()
        }));
        // A tyre change of a wheel the car has not.
        assert!(unread(CarState {
            tyre_change: Some(TyreChange {
                wheel: Some(WHEELS as u8),
                progress: 0.0,
                stage: TyreStage::Waiting,
                time_ms: 0,
            }),
            ..sample_car()
        }));
        let mut out = Out::new(1);
        sample_car().write(&mut out);
        let bytes = out.finish().unwrap();
        for cut in 2..bytes.len() {
            assert_eq!(
                CarState::read(&mut Rec::open(&bytes[..cut]).unwrap().fields),
                None,
                "cut at {cut}"
            );
        }
        assert_eq!(ViewMode::from_code(2), None);
        assert_eq!(TyreStage::from_code(3), None);
    }

    #[test]
    fn a_tyre_change_keeps_each_stage_and_no_wheel() {
        for (wheel, stage, time_ms) in [
            (Some(0), TyreStage::Waiting, 0),
            (Some(2), TyreStage::Turning, 0),
            (None, TyreStage::Done, 1840),
        ] {
            let car = CarState {
                tyre_change: Some(TyreChange {
                    wheel,
                    progress: 0.5,
                    stage,
                    time_ms,
                }),
                ..CarState::new(0)
            };
            let mut out = Out::new(1);
            car.write(&mut out);
            let bytes = out.finish().unwrap();
            let mut rec = Rec::open(&bytes).unwrap();
            assert_eq!(CarState::read(&mut rec.fields), Some(car));
        }
    }

    #[test]
    fn a_set_of_inputs_holds_what_it_was_made_of() {
        let set = HudInputs::of(&[HudInput::Speed, HudInput::Map, HudInput::Speed]);
        assert!(set.has(HudInput::Speed) && set.has(HudInput::Map));
        assert!(!set.has(HudInput::Damage));
        assert_eq!(
            set.iter().collect::<Vec<_>>(),
            [HudInput::Speed, HudInput::Map]
        );
        assert_eq!(HudInputs::from_bits(set.bits()), Some(set));
        assert_eq!(HudInputs::from_bits(1 << HudInput::ALL.len()), None);
        assert_eq!(HudInputs::of(&HudInput::ALL), HudInputs::ALL);
        assert!(HudInputs::NONE.is_empty());
        assert_eq!(
            set.without(HudInputs::of(&[HudInput::Map])),
            HudInputs::of(&[HudInput::Speed])
        );
        for (n, input) in HudInput::ALL.into_iter().enumerate() {
            assert_eq!(input as usize, n);
            assert!(
                HudInput::ALL
                    .iter()
                    .filter(|i| i.name() == input.name())
                    .count()
                    == 1
            );
        }
    }

    #[test]
    fn every_game_piece_has_its_own_id() {
        for (n, piece) in GamePiece::ALL.into_iter().enumerate() {
            assert_eq!(piece as usize, n);
            assert_eq!(GamePiece::from_id(piece.id()), Some(piece));
        }
        assert_eq!(GamePiece::from_id("speedo"), None);
    }

    #[test]
    fn a_frame_input_is_a_view_and_a_record_for_each_car() {
        use crate::block::Block;
        let view = HudView {
            player: 0,
            width: 800.0,
            height: 600.0,
            part_x: 0.0,
            part_width: 800.0,
            part_height: 600.0,
            safe_inset: 0.0,
            frame: 1,
            mode: ViewMode::Race,
            camera: 0,
            weather: 0,
            metric: false,
            ..view()
        };
        let mut map = RaceMap::new(0.096, 2048.0, 2048.0);
        map.route = alloc::vec![Point { x: 1.0, y: 2.0 }, Point { x: 3.0, y: 4.0 }];
        map.cars = alloc::vec![
            MapCar {
                slot: 2,
                x: 1.5,
                y: 2.5,
                heading: 0.5,
                driver: Driver::Player(1),
                marker_color: Some([255, 3, 0, 255]),
            },
            MapCar::new(3, 4.0, 5.0, 0.0),
            MapCar {
                driver: Driver::Network,
                ..MapCar::new(4, 6.0, 7.0, 1.0)
            },
        ];
        let input = HudFrameIn {
            view,
            viewed: 2,
            screen: HudScreen {
                left: -200.0,
                top: 0.0,
                width: 1200.0,
                height: 600.0,
            },
            bar: HudBar {
                left: 137.0,
                right: 687.0,
            },
            cars: alloc::vec![sample_car(), sample_car()],
            course: crate::course::CourseIn {
                places: alloc::vec![crate::course::CoursePlace {
                    stage: 1,
                    role: crate::course::ROLE_START,
                    checkpoint: 0,
                    metres: 0.0,
                }],
                cars: alloc::vec![],
            },
            map: Some(map),
            settings: Settings::new(alloc::vec![
                SettingRecord::new("bots", crate::query::SettingKind::Switch, 0),
                SettingRecord::new("size", crate::query::SettingKind::Slider, -3),
            ]),
        };
        let bytes = input.block().unwrap();
        let block = Block::parse(&bytes).unwrap();
        assert_eq!(block.len(), 7);
        assert_eq!(input.settings.switch("bots"), Some(false));
        assert_eq!(input.settings.number("size"), Some(-3));
        assert_eq!(input.settings.switch("size"), None);
        assert_eq!(input.settings.choice("none"), None);
        let mut rec = Rec::open(block.required(tag::IN_HUD_VIEW).unwrap()).unwrap();
        assert_eq!(HudView::read(&mut rec.fields), Some(view));
        assert_eq!(rec.fields.u8(), Some(2));
        assert_eq!(HudScreen::read(&mut rec.fields), Some(input.screen));
        assert_eq!(HudBar::read(&mut rec.fields), Some(input.bar));
        assert_eq!(block.all(tag::IN_HUD_CAR).count(), 2);
        assert_eq!(HudFrameIn::parse(&bytes), Some(input.clone()));
        assert_eq!(input.viewed_car().map(|car| car.slot), Some(2));
        assert_eq!(HudFrameIn::parse(&bytes[..bytes.len() - 3]), None);
        assert_eq!(HudFrameIn::parse(&[]), None);
        // Without the map the block is one record shorter and reads back with none.
        let plain = HudFrameIn {
            map: None,
            ..input.clone()
        };
        assert_eq!(HudFrameIn::parse(&plain.block().unwrap()), Some(plain));
        // A screen that does not reach over the view, or is not a number, is not told or read.
        for screen in [
            HudScreen {
                left: 10.0,
                ..input.screen
            },
            HudScreen {
                width: 700.0,
                ..input.screen
            },
            HudScreen {
                top: f32::NAN,
                ..input.screen
            },
        ] {
            assert!(
                HudFrameIn {
                    screen,
                    ..input.clone()
                }
                .block()
                .is_err()
            );
        }
        // A bar that is not a stretch inside the view is not told or read.
        for bar in [
            HudBar {
                left: 300.0,
                right: 300.0,
            },
            HudBar {
                left: 100.0,
                right: 900.0,
            },
            HudBar {
                left: f32::NAN,
                right: 600.0,
            },
        ] {
            assert!(
                HudFrameIn {
                    bar,
                    ..input.clone()
                }
                .block()
                .is_err()
            );
        }
        assert_eq!(
            HudBar::of_view(&input.view),
            HudBar {
                left: 137.0,
                right: 687.0
            }
        );
        let mut long = input.clone();
        long.map.as_mut().unwrap().route =
            alloc::vec![Point { x: 0.0, y: 0.0 }; MAX_MAP_ROUTE_POINTS + 1];
        assert!(long.block().is_err());
        let too_many = HudFrameIn {
            cars: alloc::vec![sample_car(); MAX_HUD_CARS + 1],
            ..input
        };
        assert!(too_many.block().is_err());
    }
}
