//! The handlers of an interface program: which function the game calls for which event.
//!
//! A [`Handlers`] is the program's list of "when this happens, call this function of mine". The
//! program's `init` function makes one and returns it; from then on the game calls the
//! functions in it. There is one method for each event, and it takes the function in the
//! event's own form: the function is given the event's record and returns the event's answer.
//!
//! ```
//! use rc2k_program::action::{Action, MessageKind};
//! use rc2k_program::guest::Failure;
//! use rc2k_program::handlers::Handlers;
//! use rc2k_program::menu::{EntriesIn, EntriesOut, Entry, PickIn, Place};
//! use rc2k_program::registration::InitIn;
//!
//! /// Called once, when the game starts the program.
//! fn init(_game: InitIn) -> Result<Handlers, Failure> {
//!     let mut handlers = Handlers::new();
//!     // "Call `rally_modes_entries` each time the rally modes menu opens: I add entries to it."
//!     handlers.menu_entries(Place::RallyModes, rally_modes_entries);
//!     // "Call `entry_picked` when the player picks one of my entries."
//!     handlers.menu_pick(entry_picked);
//!     Ok(handlers)
//! }
//!
//! /// The handler of `Event::MenuEntries` for the rally modes menu: one entry, "Hello".
//! fn rally_modes_entries(_menu: EntriesIn) -> Result<EntriesOut, Failure> {
//!     let mut answer = EntriesOut::new();
//!     answer.add.push(Entry::new("hello", "Hello"));
//!     Ok(answer)
//! }
//!
//! /// The handler of `Event::MenuPick`: a message with the key of the entry picked.
//! fn entry_picked(picked: PickIn) -> Result<Action, Failure> {
//!     Ok(Action::ShowMessage {
//!         text: format!("You picked {}", picked.pick.key),
//!         kind: MessageKind::Info,
//!     })
//! }
//!
//! // Connects `init` to the game.
//! rc2k_program::interface_program!(init);
//! ```
//!
//! [`Event`] says, for each event, when its handler is called, what the record it is given
//! holds, what the answer may be and what the game refuses.
//!
//! # Changing the handlers while the program runs
//!
//! The handlers are not fixed by `init`. Any handler may add one, take one away or put another
//! function in one's place with [`guest::change_handlers`](crate::guest::change_handlers):
//!
//! ```
//! use rc2k_program::action::Action;
//! use rc2k_program::event::Event;
//! use rc2k_program::guest::{self, Failure};
//! use rc2k_program::handlers::Races;
//! use rc2k_program::menu::PickIn;
//! use rc2k_program::registration::Param;
//! use rc2k_program::results::ResultsIn;
//!
//! /// The handler of `Event::MenuPick`: the entry "watch" switches the race watching on, any
//! /// other entry switches it off.
//! fn entry_picked(picked: PickIn) -> Result<Action, Failure> {
//!     if picked.pick.key == "watch" {
//!         // From now on `race_finished` is called at the end of every race.
//!         guest::change_handlers(|handlers| handlers.race_finished(Races::All, race_finished));
//!     } else {
//!         // From now on no function is called at the end of a race.
//!         guest::change_handlers(|handlers| {
//!             handlers.remove(Event::RaceFinished, &Param::AllRaces);
//!         });
//!     }
//!     Ok(Action::Nothing)
//! }
//!
//! /// The handler of `Event::RaceFinished`.
//! fn race_finished(_race: ResultsIn) -> Result<Action, Failure> {
//!     Ok(Action::Nothing)
//! }
//! ```
//!
//! When the handler that made the change returns, the game is told the new list, checks it as
//! it checked the one `init` returned ([What the game refuses](crate::registration#what-the-game-refuses))
//! and calls only what is in it from then on. A list the game refuses stops the program, as a
//! refused `init` does. The change holds whatever the handler returns, `Err` too.
//!
//! Two things stay as `init` gave them:
//!
//! - **The HUD pieces.** Each piece of the mod's manifest has a handler for as long as the
//!   program runs. Another function may take a piece over ([`Handlers::hud_frame`] again, with
//!   the same piece), but a piece may not be left with none.
//! - **The editor modes.** A program adds its modes of the stage editor in `init` only.
//!
//! [`Event`]: crate::event::Event

use crate::action::Action;
use crate::block::{Block, BlockError, BlockWriter};
use crate::course::CourseIn;
use crate::debug::DebugSection;
use crate::draw::{DrawCmd, write_draw_list};
use crate::editor::calls::{
    CommandIn, EditorCallIn, MenuPickIn, OpenIn, PanelEventIn, PanelIn, ToolIn, TranslateIn,
};
use crate::editor::mode::ModeSpec;
use crate::editor::ops::{Op, ops_reply};
use crate::editor::overlay3::{Overlay3Cmd, OverlayIn, overlay_reply};
use crate::editor::places::{ModePlace, PlacesIn, places_reply};
use crate::event::Event;
use crate::guest::Failure;
use crate::hud::{HudFrameIn, HudInput, HudInputs};
use crate::menu::{EntriesIn, EntriesOut, PickIn, Place};
use crate::page::{Page, PageBuildIn, PageEventIn};
use crate::picker::CarPickedIn;
use crate::registration::{InitOut, Param, Registration};
use crate::results::{
    RaceRefusedIn, RallyFinishedIn, ResultsIn, SeriesProgressIn, ServiceIn, StartedIn,
};
use crate::screen::ScreenClosedIn;
use std::format;
use std::string::String;
use std::vec::Vec;

/// Which races a handler of a race event is called for.
///
/// The race events are [`Event::RaceStarted`], [`Event::StageFinished`],
/// [`Event::RaceFinished`], [`Event::RallyFinished`], [`Event::RallyService`] and
/// [`Event::SeriesProgress`]. An event has
/// one handler: for the program's own races or for all of them, not one for each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Races {
    /// The races the program itself started with
    /// [`Action::StartRace`].
    Own,
    /// Every race: the ones the player starts from the game's own menus and the ones other
    /// mods start too.
    All,
}

impl Races {
    /// The parameter a registration carries for these races.
    fn param(self) -> Param {
        match self {
            Races::Own => Param::None,
            Races::All => Param::AllRaces,
        }
    }
}

/// A handler in the form the game calls it: the event's input block in, the answer's block
/// out. The typed methods of [`Handlers`] wrap the program's function into this.
#[doc(hidden)]
pub type RawHandler = fn(&[u8]) -> Result<Vec<u8>, Failure>;

/// The function of a handler, in its event's own form.
#[derive(Clone, Copy)]
pub(crate) enum Function {
    Raw(RawHandler),
    MenuEntries(fn(EntriesIn) -> Result<EntriesOut, Failure>),
    MenuPick(fn(PickIn) -> Result<Action, Failure>),
    PageBuild(fn(PageBuildIn) -> Result<Page, Failure>),
    PageEvent(fn(PageEventIn) -> Result<Action, Failure>),
    HudFrame(fn(HudFrameIn) -> Result<Vec<DrawCmd>, Failure>),
    DebugSection(fn(CourseIn) -> Result<DebugSection, Failure>),
    RaceStarted(fn(StartedIn) -> Result<(), Failure>),
    Results(fn(ResultsIn) -> Result<Action, Failure>),
    RallyFinished(fn(RallyFinishedIn) -> Result<Action, Failure>),
    RallyService(fn(ServiceIn) -> Result<Action, Failure>),
    CarPicked(fn(CarPickedIn) -> Result<Action, Failure>),
    RaceRefused(fn(RaceRefusedIn) -> Result<Action, Failure>),
    SeriesProgress(fn(SeriesProgressIn) -> Result<Action, Failure>),
    ScreenClosed(fn(ScreenClosedIn) -> Result<Action, Failure>),
    Editor(EditorFunctions),
}

/// Why an answer could not be written as the game reads it.
fn does_not_fit(what: &str, error: BlockError) -> Failure {
    Failure(format!("{what} does not fit what the game reads: {error}"))
}

/// Why an input could not be read: the game and the program do not agree on the record.
fn cannot_be_read(event: &str) -> Failure {
    Failure(format!(
        "what the game sent for {event} cannot be read as this version of rc2k_program reads it"
    ))
}

impl Function {
    /// Calls the function: reads the game's input block as the event's record, and writes the
    /// function's answer as the block the game reads.
    pub(crate) fn call(self, input: &[u8]) -> Result<Vec<u8>, Failure> {
        let action = |answer: Action| {
            answer
                .block()
                .map_err(|e| does_not_fit("the handler's action", e))
        };
        match self {
            Function::Raw(function) => function(input),
            Function::MenuEntries(function) => {
                let menu = EntriesIn::parse(input).ok_or_else(|| cannot_be_read("menu.entries"))?;
                function(menu)?
                    .block()
                    .map_err(|e| does_not_fit("the list of entries", e))
            }
            Function::MenuPick(function) => {
                let picked = PickIn::parse(input).ok_or_else(|| cannot_be_read("menu.pick"))?;
                action(function(picked)?)
            }
            Function::PageBuild(function) => {
                let asked =
                    PageBuildIn::parse(input).ok_or_else(|| cannot_be_read("page.build"))?;
                function(asked)?
                    .block()
                    .map_err(|e| does_not_fit("the page", e))
            }
            Function::PageEvent(function) => {
                let event =
                    PageEventIn::parse(input).ok_or_else(|| cannot_be_read("page.event"))?;
                action(function(event)?)
            }
            Function::HudFrame(function) => {
                let frame = HudFrameIn::parse(input).ok_or_else(|| cannot_be_read("hud.frame"))?;
                let drawing = function(frame)?;
                let mut block = BlockWriter::new();
                write_draw_list(&drawing, &mut block)
                    .map_err(|e| does_not_fit("the drawing", e))?;
                Ok(block.finish())
            }
            Function::DebugSection(function) => {
                let course = Block::parse(input)
                    .ok()
                    .and_then(|block| CourseIn::read(&block, 0))
                    .ok_or_else(|| cannot_be_read("debug.section"))?;
                function(course)?
                    .block()
                    .map_err(|e| does_not_fit("the debug section", e))
            }
            Function::RaceStarted(function) => {
                let started =
                    StartedIn::parse(input).ok_or_else(|| cannot_be_read("race.started"))?;
                function(started)?;
                Ok(Vec::new())
            }
            Function::Results(function) => {
                let results =
                    ResultsIn::parse(input).ok_or_else(|| cannot_be_read("a race's results"))?;
                action(function(results)?)
            }
            Function::RallyFinished(function) => {
                let finished = RallyFinishedIn::parse(input)
                    .ok_or_else(|| cannot_be_read("rally.finished"))?;
                action(function(finished)?)
            }
            Function::RallyService(function) => {
                let service =
                    ServiceIn::parse(input).ok_or_else(|| cannot_be_read("rally.service"))?;
                action(function(service)?)
            }
            Function::CarPicked(function) => {
                let picked =
                    CarPickedIn::parse(input).ok_or_else(|| cannot_be_read("car.picked"))?;
                action(function(picked)?)
            }
            Function::RaceRefused(function) => {
                let refused =
                    RaceRefusedIn::parse(input).ok_or_else(|| cannot_be_read("race.refused"))?;
                action(function(refused)?)
            }
            Function::SeriesProgress(function) => {
                let progress = SeriesProgressIn::parse(input)
                    .ok_or_else(|| cannot_be_read("series.progress"))?;
                action(function(progress)?)
            }
            Function::ScreenClosed(function) => {
                let closed =
                    ScreenClosedIn::parse(input).ok_or_else(|| cannot_be_read("screen.closed"))?;
                action(function(closed)?)
            }
            Function::Editor(functions) => functions.call(input),
        }
    }
}

/// An editor mode's function for an event of input `I` that answers with changes to the
/// document.
type OpsFunction<I> = fn(I) -> Result<Vec<Op>, Failure>;

/// An editor mode's function that draws its overlays.
type OverlayFunction = fn(OverlayIn) -> Result<Vec<Overlay3Cmd>, Failure>;

/// An editor mode's function that lists its places.
type PlacesFunction = fn(PlacesIn) -> Result<Vec<ModePlace>, Failure>;

/// The functions of one editor mode, one for each of the editor's events; `None` where the
/// mode gave none.
#[derive(Clone, Copy, Default)]
pub(crate) struct EditorFunctions {
    open: Option<OpsFunction<OpenIn>>,
    tool: Option<OpsFunction<ToolIn>>,
    command: Option<OpsFunction<CommandIn>>,
    menu_pick: Option<OpsFunction<MenuPickIn>>,
    translate: Option<OpsFunction<TranslateIn>>,
    panel: Option<fn(PanelIn) -> Result<Page, Failure>>,
    panel_event: Option<OpsFunction<PanelEventIn>>,
    overlay: Option<OverlayFunction>,
    places: Option<PlacesFunction>,
}

impl EditorFunctions {
    /// Calls the function of the editor event the input is of. An event with no function (an
    /// open, a pick or a widget's change the mode does not handle) changes nothing; `init` has
    /// made sure the mode has the functions of what it made.
    fn call(self, input: &[u8]) -> Result<Vec<u8>, Failure> {
        let call = EditorCallIn::parse(input).ok_or_else(|| cannot_be_read("an editor event"))?;
        let menu_pick = self.menu_pick.is_some();
        let ops = |ops: Option<Result<Vec<Op>, Failure>>| {
            let ops = ops.transpose()?.unwrap_or_default();
            if !menu_pick && ops.iter().any(shows_a_menu) {
                return Err(Failure(
                    "the mode shows a popup menu (Op::Popup) and has no function for its pick (EditorMode::menu_pick)".into(),
                ));
            }
            ops_reply(&ops).map_err(|e| does_not_fit("the list of changes", e))
        };
        match call {
            EditorCallIn::Open(opened) => ops(self.open.map(|function| function(opened))),
            EditorCallIn::Tool(tool) => ops(self.tool.map(|function| function(tool))),
            EditorCallIn::Command(command) => ops(self.command.map(|function| function(command))),
            EditorCallIn::MenuPick(picked) => ops(self.menu_pick.map(|function| function(picked))),
            EditorCallIn::Translate(edit) => ops(self.translate.map(|function| function(edit))),
            EditorCallIn::PanelEvent(event) => {
                ops(self.panel_event.map(|function| function(event)))
            }
            EditorCallIn::Panel(panel) => {
                let function = self.panel.ok_or(
                    "the mode has a panel section and no function that fills it (EditorMode::panel)",
                )?;
                function(panel)?
                    .block()
                    .map_err(|e| does_not_fit("the panel section", e))
            }
            EditorCallIn::Overlay(overlay) => {
                let function = self.overlay.ok_or(
                    "the mode has an overlay and no function that draws it (EditorMode::overlay)",
                )?;
                overlay_reply(&function(overlay)?).map_err(|e| does_not_fit("the overlay", e))
            }
            EditorCallIn::Places(asked) => {
                let function = self.places.ok_or(
                    "the mode has places and no function that lists them (EditorMode::places)",
                )?;
                places_reply(&function(asked)?).map_err(|e| does_not_fit("the places", e))
            }
        }
    }
}

/// Whether an op, or an op of a group, shows a popup menu.
fn shows_a_menu(op: &Op) -> bool {
    match op {
        Op::Popup { .. } => true,
        Op::Group { ops, .. } => ops.iter().any(shows_a_menu),
        _ => false,
    }
}

impl EditorFunctions {
    /// The function the mode `spec` needs and has not: what the mode made (tools, commands, the
    /// editor's edits taken over, panel sections, overlays) is called for by the game, and a call
    /// with no function would do nothing.
    fn missing(&self, spec: &ModeSpec) -> Option<&'static str> {
        let needs = [
            (
                !spec.tools.is_empty() && self.tool.is_none(),
                "tools and no EditorMode::tool",
            ),
            (
                !spec.commands.is_empty() && self.command.is_none(),
                "commands and no EditorMode::command",
            ),
            (
                spec.host_edits.0 != 0 && self.translate.is_none(),
                "host_edits and no EditorMode::translate",
            ),
            (
                !spec.panels.is_empty() && self.panel.is_none(),
                "panel sections and no EditorMode::panel",
            ),
            (
                !spec.overlays.is_empty() && self.overlay.is_none(),
                "overlays and no EditorMode::overlay",
            ),
            (
                spec.places.is_some() && self.places.is_none(),
                "places and no EditorMode::places",
            ),
        ];
        needs
            .into_iter()
            .find(|(missing, _)| *missing)
            .map(|(_, what)| what)
    }
}

/// A mode a program adds to the stage editor, with the functions the game calls for it: what
/// [`Handlers::editor_mode`] takes.
///
/// The [`ModeSpec`] says what the mode is (its documents, kinds of entry, tools, commands,
/// panel sections, overlays and places); the methods here give the function for each of the editor's
/// events ([`EditorEvent`](crate::editor::event::EditorEvent)). An event that may change the
/// document (opening, a tool, a command, a pick of a popup menu, an edit of the editor's own,
/// a panel's widget) answers the list of changes ([`Op`]); with no function for it nothing
/// changes. What the mode makes needs its function: tools [`EditorMode::tool`], commands
/// [`EditorMode::command`], edits taken over ([`HostEdits`](crate::editor::mode::HostEdits))
/// [`EditorMode::translate`], panel sections [`EditorMode::panel`], overlays
/// [`EditorMode::overlay`] and places [`EditorMode::places`]; `init` fails without it, and the
/// program does not start. A mode whose answer shows a popup menu needs
/// [`EditorMode::menu_pick`], or the call fails.
///
/// ```
/// use rc2k_program::editor::calls::OpenIn;
/// use rc2k_program::editor::mode::ModeSpec;
/// use rc2k_program::editor::ops::Op;
/// use rc2k_program::guest::Failure;
/// use rc2k_program::handlers::{EditorMode, Handlers};
/// use rc2k_program::registration::InitIn;
///
/// fn init(_game: InitIn) -> Result<Handlers, Failure> {
///     // The mode `notes` of the mod `my_mod`, on a stage of the game.
///     let mut mode = EditorMode::new(ModeSpec::new("my_mod:notes", "Notes"));
///     // "Call `mode_opened` when the player opens the editor in this mode."
///     mode.open(mode_opened);
///
///     let mut handlers = Handlers::new();
///     handlers.editor_mode(mode);
///     Ok(handlers)
/// }
///
/// /// The handler of the editor's `Open` event: a line on the editor's status bar.
/// fn mode_opened(_opened: OpenIn) -> Result<Vec<Op>, Failure> {
///     Ok(vec![Op::Status {
///         text: "The notes mode is open".into(),
///         refused: false,
///     }])
/// }
///
/// rc2k_program::interface_program!(init);
/// ```
#[derive(Clone)]
pub struct EditorMode {
    spec: ModeSpec,
    functions: EditorFunctions,
}

impl EditorMode {
    /// The mode `spec` describes, with no function yet.
    pub fn new(spec: ModeSpec) -> EditorMode {
        EditorMode {
            spec,
            functions: EditorFunctions::default(),
        }
    }

    /// The function called when the player opens the editor in this mode
    /// ([`EditorEvent::Open`](crate::editor::event::EditorEvent::Open)).
    pub fn open(&mut self, function: fn(OpenIn) -> Result<Vec<Op>, Failure>) {
        self.functions.open = Some(function);
    }

    /// The function called when the player uses one of the mode's tools
    /// ([`EditorEvent::Tool`](crate::editor::event::EditorEvent::Tool)).
    pub fn tool(&mut self, function: fn(ToolIn) -> Result<Vec<Op>, Failure>) {
        self.functions.tool = Some(function);
    }

    /// The function called when the player runs one of the mode's commands
    /// ([`EditorEvent::Command`](crate::editor::event::EditorEvent::Command)).
    pub fn command(&mut self, function: fn(CommandIn) -> Result<Vec<Op>, Failure>) {
        self.functions.command = Some(function);
    }

    /// The function called when the player picks an item of a popup menu the mode showed
    /// ([`EditorEvent::MenuPick`](crate::editor::event::EditorEvent::MenuPick)).
    pub fn menu_pick(&mut self, function: fn(MenuPickIn) -> Result<Vec<Op>, Failure>) {
        self.functions.menu_pick = Some(function);
    }

    /// The function called when the player made an edit with one of the editor's own tools,
    /// for the mode to turn into entries of its document
    /// ([`EditorEvent::Translate`](crate::editor::event::EditorEvent::Translate)).
    pub fn translate(&mut self, function: fn(TranslateIn) -> Result<Vec<Op>, Failure>) {
        self.functions.translate = Some(function);
    }

    /// The function that fills the mode's panel sections
    /// ([`EditorEvent::Panel`](crate::editor::event::EditorEvent::Panel)): it returns the
    /// section as a [`Page`].
    pub fn panel(&mut self, function: fn(PanelIn) -> Result<Page, Failure>) {
        self.functions.panel = Some(function);
    }

    /// The function called when the player uses a widget of a panel section
    /// ([`EditorEvent::PanelEvent`](crate::editor::event::EditorEvent::PanelEvent)).
    pub fn panel_event(&mut self, function: fn(PanelEventIn) -> Result<Vec<Op>, Failure>) {
        self.functions.panel_event = Some(function);
    }

    /// The function that draws the mode's overlays in the editor's view
    /// ([`EditorEvent::Overlay`](crate::editor::event::EditorEvent::Overlay)).
    pub fn overlay(&mut self, function: fn(OverlayIn) -> Result<Vec<Overlay3Cmd>, Failure>) {
        self.functions.overlay = Some(function);
    }

    /// The function that lists the mode's places for the player to go to
    /// ([`EditorEvent::Places`](crate::editor::event::EditorEvent::Places)); the mode's
    /// [`ModeSpec::places`] says it has them ([`places`](crate::editor::places)).
    pub fn places(&mut self, function: fn(PlacesIn) -> Result<Vec<ModePlace>, Failure>) {
        self.functions.places = Some(function);
    }
}

/// What a handler is for.
#[derive(Clone)]
enum Purpose {
    /// An event, narrowed by its parameter.
    Event(Event, Param),
    /// The editor events of a mode (boxed: a mode's description is much larger than an
    /// event's parameter).
    Mode(Box<ModeSpec>),
}

/// One handler: the number the game calls it by, what it is for and its function.
#[derive(Clone)]
struct Handler {
    number: u32,
    purpose: Purpose,
    /// The inputs a HUD piece's handler asked for (none for every other handler).
    inputs: HudInputs,
    function: Function,
}

/// Whether two parameters of one event name the same handler: the same place, the same piece;
/// a race event has one handler, for the program's own races or for all.
fn same_purpose(a: &Param, b: &Param) -> bool {
    let races = |param: &Param| matches!(param, Param::None | Param::AllRaces);
    a == b || (races(a) && races(b))
}

/// The handlers of an interface program: which function the game calls for which event.
///
/// Make one with [`Handlers::new`] and give it a function for each event the program wants,
/// with the method named after the event. The [module's page](self) has a whole program and
/// says how the handlers are changed while the program runs.
///
/// Giving a function for an event that has one already (the same menu, the same HUD piece)
/// puts the new function in the old one's place.
#[derive(Clone, Default)]
pub struct Handlers {
    handlers: Vec<Handler>,
    /// The last number given to a handler: each new handler takes the next.
    last_number: u32,
    /// Whether the events' handlers are not what the game was last told.
    events_changed: bool,
    /// Whether an editor mode was added since the game was last told.
    modes_changed: bool,
    /// The last handler number `init` gave: a mode with a later one was added after it.
    modes_told_up_to: u32,
}

impl core::fmt::Debug for Handlers {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Handlers")
            .field("registrations", &self.registrations())
            .field("modes", &self.modes().len())
            .finish()
    }
}

impl Handlers {
    /// No handler yet. A program that returns this from `init` is never called.
    pub fn new() -> Handlers {
        Handlers::default()
    }

    /// Sets the function of `event` for `param`: in the place of the one it has, or as a new
    /// handler with the next number.
    fn set(&mut self, event: Event, param: Param, function: Function) {
        self.set_with(event, param, HudInputs::NONE, function);
    }

    /// As `set`, for a handler that is told of `inputs` (a HUD piece's).
    fn set_with(&mut self, event: Event, param: Param, inputs: HudInputs, function: Function) {
        let found = self.handlers.iter_mut().find(|handler| {
            matches!(&handler.purpose, Purpose::Event(e, p) if *e == event && same_purpose(p, &param))
        });
        match found {
            Some(handler) => {
                handler.function = function;
                // The same races and inputs as before: the game has nothing new to hear.
                if !matches!(&handler.purpose, Purpose::Event(_, p) if *p == param)
                    || handler.inputs != inputs
                {
                    handler.purpose = Purpose::Event(event, param);
                    handler.inputs = inputs;
                    self.events_changed = true;
                }
            }
            None => {
                self.last_number += 1;
                self.handlers.push(Handler {
                    number: self.last_number,
                    purpose: Purpose::Event(event, param),
                    inputs,
                    function,
                });
                self.events_changed = true;
            }
        }
    }

    /// The function called when the game builds the menu `place`: it returns the entries the
    /// program adds there ([`Event::MenuEntries`]).
    pub fn menu_entries(
        &mut self,
        place: Place,
        function: fn(EntriesIn) -> Result<EntriesOut, Failure>,
    ) {
        self.set(
            Event::MenuEntries,
            Param::Place(place),
            Function::MenuEntries(function),
        );
    }

    /// The function called when the player picks one of the program's entries, in any menu:
    /// it returns what the game does next ([`Event::MenuPick`]).
    pub fn menu_pick(&mut self, function: fn(PickIn) -> Result<Action, Failure>) {
        self.set(Event::MenuPick, Param::None, Function::MenuPick(function));
    }

    /// The function called when the game shows one of the program's pages: it returns the
    /// page ([`Event::PageBuild`]).
    pub fn page_build(&mut self, function: fn(PageBuildIn) -> Result<Page, Failure>) {
        self.set(Event::PageBuild, Param::None, Function::PageBuild(function));
    }

    /// The function called when the player uses a widget of one of the program's pages: it
    /// returns what the game does next ([`Event::PageEvent`]).
    pub fn page_event(&mut self, function: fn(PageEventIn) -> Result<Action, Failure>) {
        self.set(Event::PageEvent, Param::None, Function::PageEvent(function));
    }

    /// The function that draws the HUD piece `piece` during a race: it returns the list of
    /// what to draw ([`Event::HudFrame`]).
    ///
    /// `piece` is the piece's `id` in the `[[hud_pieces]]` of the mod's manifest; every piece
    /// of the manifest needs a function. `inputs` lists the parts of the race the function
    /// draws from ([`HudInput`]): the game fills in those parts of the [`HudFrameIn`] it calls
    /// the function with and leaves the others empty. An empty list is a piece that draws from
    /// the view alone.
    ///
    /// ```
    /// # use rc2k_program::draw::DrawCmd;
    /// # use rc2k_program::guest::Failure;
    /// # use rc2k_program::hud::HudFrameIn;
    /// use rc2k_program::handlers::Handlers;
    /// use rc2k_program::hud::HudInput;
    ///
    /// # fn draw_speed_line(_frame: HudFrameIn) -> Result<Vec<DrawCmd>, Failure> { Ok(Vec::new()) }
    /// let mut handlers = Handlers::new();
    /// // "Call `draw_speed_line` to draw the piece `speed_line`, and tell it each car's speed."
    /// handlers.hud_frame("speed_line", &[HudInput::Speed], draw_speed_line);
    /// ```
    pub fn hud_frame(
        &mut self,
        piece: &str,
        inputs: &[HudInput],
        function: fn(HudFrameIn) -> Result<Vec<DrawCmd>, Failure>,
    ) {
        self.set_with(
            Event::HudFrame,
            Param::Piece(String::from(piece)),
            HudInputs::of(inputs),
            Function::HudFrame(function),
        );
    }

    /// The function called when the game's debug window asks for the mod's section: it
    /// returns the section ([`Event::DebugSection`]).
    pub fn debug_section(&mut self, function: fn(CourseIn) -> Result<DebugSection, Failure>) {
        self.set(
            Event::DebugSection,
            Param::None,
            Function::DebugSection(function),
        );
    }

    /// The function called when a race has started ([`Event::RaceStarted`]). It has nothing
    /// to answer.
    pub fn race_started(&mut self, races: Races, function: fn(StartedIn) -> Result<(), Failure>) {
        self.set(
            Event::RaceStarted,
            races.param(),
            Function::RaceStarted(function),
        );
    }

    /// The function called when a stage of a rally is over: it may return a notice for the
    /// player, or [`Action::Nothing`] ([`Event::StageFinished`]).
    pub fn stage_finished(
        &mut self,
        races: Races,
        function: fn(ResultsIn) -> Result<Action, Failure>,
    ) {
        self.set(
            Event::StageFinished,
            races.param(),
            Function::Results(function),
        );
    }

    /// The function called when a race is over: it may return a notice for the player, or
    /// [`Action::Nothing`] ([`Event::RaceFinished`]).
    pub fn race_finished(
        &mut self,
        races: Races,
        function: fn(ResultsIn) -> Result<Action, Failure>,
    ) {
        self.set(
            Event::RaceFinished,
            races.param(),
            Function::Results(function),
        );
    }

    /// The function called when a whole rally a program started is over, and, with
    /// [`Races::All`], when the game's own championship is: it may return a notice for the
    /// player, or [`Action::Nothing`] ([`Event::RallyFinished`]).
    pub fn rally_finished(
        &mut self,
        races: Races,
        function: fn(RallyFinishedIn) -> Result<Action, Failure>,
    ) {
        self.set(
            Event::RallyFinished,
            races.param(),
            Function::RallyFinished(function),
        );
    }

    /// The function called when a rally reaches its service area: it may return a notice for
    /// the player, or [`Action::Nothing`] ([`Event::RallyService`]).
    pub fn rally_service(
        &mut self,
        races: Races,
        function: fn(ServiceIn) -> Result<Action, Failure>,
    ) {
        self.set(
            Event::RallyService,
            races.param(),
            Function::RallyService(function),
        );
    }

    /// The function called where a series the program started would be saved by the game's
    /// championship: it is given the state to keep and give back to go on another day, and may
    /// return a notice for the player, or [`Action::Nothing`] ([`Event::SeriesProgress`]). With
    /// [`Races::All`] as with [`Races::Own`] it hears of the program's own series alone.
    pub fn series_progress(
        &mut self,
        races: Races,
        function: fn(SeriesProgressIn) -> Result<Action, Failure>,
    ) {
        self.set(
            Event::SeriesProgress,
            races.param(),
            Function::SeriesProgress(function),
        );
    }

    /// The function called when the player has chosen a car on a car choice the program
    /// opened: it returns what the game does next ([`Event::CarPicked`]).
    pub fn car_picked(&mut self, function: fn(CarPickedIn) -> Result<Action, Failure>) {
        self.set(Event::CarPicked, Param::None, Function::CarPicked(function));
    }

    /// The function called when the game could not start a race the program asked for: it
    /// returns what the game does next ([`Event::RaceRefused`]).
    pub fn race_refused(&mut self, function: fn(RaceRefusedIn) -> Result<Action, Failure>) {
        self.set(
            Event::RaceRefused,
            Param::None,
            Function::RaceRefused(function),
        );
    }

    /// The function called when a game screen the program showed with
    /// [`Action::ShowScreen`] is closed: it is told the player's answer and returns what the
    /// game does next ([`Event::ScreenClosed`]).
    pub fn screen_closed(&mut self, function: fn(ScreenClosedIn) -> Result<Action, Failure>) {
        self.set(
            Event::ScreenClosed,
            Param::None,
            Function::ScreenClosed(function),
        );
    }

    /// Adds a mode to the stage editor, with its functions ([`EditorMode`]). In `init` only:
    /// the game takes a program's modes when it starts it, and a handler that adds one later
    /// fails. The game has no editor any more: the mode is taken and never opened, and only its
    /// documents are read, for a race ([`crate::editor`]).
    pub fn editor_mode(&mut self, mode: EditorMode) {
        self.last_number += 1;
        let mut spec = mode.spec;
        spec.handler = self.last_number;
        self.handlers.push(Handler {
            number: self.last_number,
            purpose: Purpose::Mode(Box::new(spec)),
            inputs: HudInputs::NONE,
            function: Function::Editor(mode.functions),
        });
        self.modes_changed = true;
    }

    /// Takes away the handler of `event` for `param` (the menu of [`Param::Place`], the piece
    /// of [`Param::Piece`], [`Param::None`] for the others; for a race event either
    /// [`Param::None`] or [`Param::AllRaces`] takes away the one handler it has). Gives
    /// whether there was one.
    pub fn remove(&mut self, event: Event, param: &Param) -> bool {
        let before = self.handlers.len();
        self.handlers.retain(|handler| {
            !matches!(&handler.purpose, Purpose::Event(e, p) if *e == event && same_purpose(p, param))
        });
        let removed = self.handlers.len() != before;
        self.events_changed |= removed;
        removed
    }

    /// The handler of `event` for `param` in the raw form: a function given the event's input
    /// block that returns the answer's block. The typed methods are this with the reading and
    /// the writing done.
    #[doc(hidden)]
    pub fn on(&mut self, event: Event, param: Param, function: RawHandler) {
        self.set(event, param, Function::Raw(function));
    }

    /// The handler of the HUD piece `piece` in the raw form, told of `inputs`.
    #[doc(hidden)]
    pub fn hud_frame_raw(&mut self, piece: &str, inputs: &[HudInput], function: RawHandler) {
        self.set_with(
            Event::HudFrame,
            Param::Piece(String::from(piece)),
            HudInputs::of(inputs),
            Function::Raw(function),
        );
    }

    /// An editor mode in the raw form: one function given every editor event's input block.
    #[doc(hidden)]
    pub fn editor_mode_raw(&mut self, spec: ModeSpec, function: RawHandler) {
        self.last_number += 1;
        let mut spec = spec;
        spec.handler = self.last_number;
        self.handlers.push(Handler {
            number: self.last_number,
            purpose: Purpose::Mode(Box::new(spec)),
            inputs: HudInputs::NONE,
            function: Function::Raw(function),
        });
        self.modes_changed = true;
    }

    /// What the game is told of the events' handlers: one [`Registration`] for each, with the
    /// number this list gave it. For a program's own tests of its `init`.
    pub fn registrations(&self) -> Vec<Registration> {
        self.handlers
            .iter()
            .filter_map(|handler| match &handler.purpose {
                Purpose::Event(event, param) => {
                    let mut registration = Registration::new(*event, handler.number, param.clone());
                    registration.inputs = handler.inputs;
                    Some(registration)
                }
                Purpose::Mode(_) => None,
            })
            .collect()
    }

    /// The editor modes the game is told of, each with the number this list gave its handler.
    /// For a program's own tests of its `init`.
    pub fn modes(&self) -> Vec<ModeSpec> {
        self.handlers
            .iter()
            .filter_map(|handler| match &handler.purpose {
                Purpose::Mode(spec) => Some(ModeSpec::clone(spec)),
                Purpose::Event(..) => None,
            })
            .collect()
    }

    /// The first function a mode needs and has not, in words, when one has.
    pub(crate) fn mode_missing(&self) -> Option<String> {
        self.handlers
            .iter()
            .find_map(|handler| match (&handler.purpose, &handler.function) {
                (Purpose::Mode(spec), Function::Editor(functions)) => functions
                    .missing(spec)
                    .map(|what| format!("the editor mode {} has {what}", spec.id)),
                _ => None,
            })
    }

    /// The answer of `rc2k_init`: every registration and every mode.
    pub(crate) fn init_block(&mut self) -> Result<Vec<u8>, BlockError> {
        let mut out = InitOut::new();
        out.registrations = self.registrations();
        out.modes = self.modes();
        let mut block = BlockWriter::new();
        out.write(&mut block)?;
        self.events_changed = false;
        self.modes_changed = false;
        self.modes_told_up_to = self.last_number;
        Ok(block.finish())
    }

    /// What changed since the game was last told, for the end of a call: the new list of
    /// registrations as a block when the events' handlers changed, nothing when they are as
    /// the game knows them. A mode added after `init` is a failure, and the mode is taken out
    /// again.
    pub(crate) fn changes(&mut self) -> Result<Option<Vec<u8>>, Failure> {
        if core::mem::take(&mut self.modes_changed) {
            let told = self.modes_told_up_to;
            self.handlers.retain(|handler| {
                !matches!(handler.purpose, Purpose::Mode(_)) || handler.number <= told
            });
            return Err(Failure(
                "an editor mode was added after init: a program adds its modes in init only".into(),
            ));
        }
        if !core::mem::take(&mut self.events_changed) {
            return Ok(None);
        }
        let mut out = InitOut::new();
        out.registrations = self.registrations();
        let mut block = BlockWriter::new();
        out.write(&mut block)
            .map_err(|e| does_not_fit("the list of handlers", e))?;
        Ok(Some(block.finish()))
    }

    /// Calls the handler the game names by `number` with the game's input block; `None` when
    /// there is no such handler. The function is copied out first, so it may change this list.
    pub(crate) fn function_of(&self, number: u32) -> Option<Function> {
        self.handlers
            .iter()
            .find(|handler| handler.number == number)
            .map(|handler| handler.function)
    }
}
