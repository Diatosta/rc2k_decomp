//! What a program says when the game starts it: which events it wants to be called for.
//!
//! The game starts an interface program by calling its `init` function once. `init` is given an
//! [`InitIn`] (what the game says of itself) and returns the program's
//! [`Handlers`](crate::handlers::Handlers). The game is told them as an [`InitOut`]: a list of
//! [`Registration`]s, each one line saying "for this event, call my handler number N", and the
//! program's editor modes.
//!
//! A program does not write these records itself. [`Handlers`](crate::handlers::Handlers) makes
//! them: each of its methods takes the function for one event, and the crate gives the function
//! a number, finds it again when the game calls, reads the input and writes the answer. This
//! module describes what the game is told, and what it refuses in it.
//!
//! [`Event`] lists the events and says, for each, what its handler is given and must answer.
//!
//! # A program with two handlers
//!
//! The handlers are plain functions, and `init` gives them to the game by their names:
//!
//! ```
//! # #[cfg(feature = "guest")] {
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
//! /// The handler of `Event::MenuEntries`: one entry, "Hello".
//! fn rally_modes_entries(_menu: EntriesIn) -> Result<EntriesOut, Failure> {
//!     let mut answer = EntriesOut::new();
//!     answer.add.push(Entry::new("hello", "Hello"));
//!     Ok(answer)
//! }
//!
//! /// The handler of `Event::MenuPick`: a message for the player.
//! fn entry_picked(_picked: PickIn) -> Result<Action, Failure> {
//!     Ok(Action::ShowMessage {
//!         text: "Hello from a mod.".into(),
//!         kind: MessageKind::Info,
//!     })
//! }
//!
//! rc2k_program::interface_program!(init);
//! # }
//! ```
//!
//! [`handlers`](crate::handlers) has the whole list of methods, and says how a program changes
//! its handlers while it runs.
//!
//! # When `init` is called
//!
//! Not when the game starts, but the first time the game needs the program after the mods are
//! read: its menu is opened, a race with its HUD piece is drawn. It is called again whenever the
//! game starts the program anew (see *session* in the [glossary](crate::docs::glossary)); a
//! program must not count on `init` running only once in a run of the game.
//!
//! # What `init` may do
//!
//! Ask the game what it has ([`guest::query`](crate::guest::query), at most
//! [`MAX_QUERIES_PER_INIT`](crate::limits::MAX_QUERIES_PER_INIT) times) and read and write the
//! mod's store. It may run [`INIT_FUEL`](crate::limits::INIT_FUEL) instructions and
//! [`INIT_MILLIS`](crate::limits::INIT_MILLIS) milliseconds.
//!
//! # What the game refuses
//!
//! The game checks the registrations ([`Handlers`](crate::handlers::Handlers) made) before it
//! calls any handler. It refuses:
//!
//! - more than [`MAX_REGISTRATIONS`](crate::limits::MAX_REGISTRATIONS) registrations;
//! - an event of the other kind of program ([`Event::CourseBuild`] in an interface program);
//! - a parameter that does not fit its event ([`Event::takes`]);
//! - a handler number used in two registrations;
//! - the same event registered twice for the same purpose (twice for one place, twice for one
//!   HUD piece; for a race event, once with [`Param::None`] and once with [`Param::AllRaces`]);
//! - a HUD piece whose id is not 1 to [`MAX_PIECE_ID_BYTES`](crate::limits::MAX_PIECE_ID_BYTES)
//!   lower-case letters, digits and `_ . : / -` (the
//!   manifest's own rule for it), a piece the mod's manifest does not list, and a piece of the manifest
//!   with no registration;
//! - inputs ([`Registration::inputs`]) on an event other than [`Event::HudFrame`].
//!
//! The same checks are made on the list a program gives after changing its handlers at run
//! time ([`guest::change_handlers`](crate::guest::change_handlers)). A HUD piece of the
//! manifest may never be left without a handler.
//!
//! A program whose registrations are refused, or whose `init` fails, is stopped as a handler
//! that fails is ([When a handler fails](Event#when-a-handler-fails)): the player reads why,
//! and the program stays off until the mods are read again.

use crate::block::{BlockError, BlockWriter, Fields};
use crate::editor::mode::ModeSpec;
use crate::event::{Event, ParamKind};
use crate::hud::HudInputs;
use crate::menu::Place;
use crate::tags::interface as tag;
use crate::wire::Out;
use alloc::string::String;
use alloc::vec::Vec;

/// What the game tells an interface program when it starts it: the argument of the program's
/// `init` function.
///
/// A program that only works with what this version of the crate describes can ignore it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct InitIn {
    /// The newest version of the program API this game has
    /// ([`API_VERSION`](crate::api::API_VERSION) is the one this crate is written for).
    pub api_version: u32,
    /// The version of what the game answers queries with: the shape of its ids and of its lists
    /// of cars, rallies and stages. It changes only when a release of the game changes that
    /// shape.
    pub content_version: u32,
}

impl InitIn {
    /// What a game with these two versions says. The game makes the one a program is started
    /// with; this is for a program's own tests of its `init`.
    pub fn new(api_version: u32, content_version: u32) -> InitIn {
        InitIn {
            api_version,
            content_version,
        }
    }
}

impl InitIn {
    #[doc(hidden)]
    pub fn write(&self, out: &mut Out) {
        out.u32(self.api_version).u32(self.content_version);
    }

    #[doc(hidden)]
    pub fn read(f: &mut Fields<'_>) -> Option<InitIn> {
        Some(InitIn {
            api_version: f.u32()?,
            content_version: f.u32()?,
        })
    }
}

/// The parameter of a registration: what narrows the event to the thing the handler is for.
///
/// Most events need none. Each event's documentation says which parameter its registration
/// carries, and [`Event::takes`] says whether a kind of parameter fits an event. The game
/// refuses a registration whose parameter does not fit.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum Param {
    /// No parameter. For every event but [`Event::MenuEntries`] and [`Event::HudFrame`].
    None,
    /// The menu the handler gives entries for. For [`Event::MenuEntries`] only.
    Place(Place),
    /// The id of the HUD piece the handler draws, as the mod's manifest names it in
    /// `[[hud_pieces]]`. For [`Event::HudFrame`] only.
    Piece(String),
    /// Every race. For the race events ([`Event::is_race_event`]), in place of
    /// [`Param::None`]: the handler is then called for every race, the ones the player starts
    /// from the game's own menus and the ones other mods start too. With [`Param::None`] a
    /// race event is only for the races the program itself started with
    /// [`Action::StartRace`](crate::action::Action::StartRace).
    AllRaces,
}

impl Param {
    /// Which kind of parameter this is, without its value: what [`Event::takes`] is asked.
    pub fn kind(&self) -> ParamKind {
        match self {
            Param::None => ParamKind::None,
            Param::Place(_) => ParamKind::Place,
            Param::Piece(_) => ParamKind::Piece,
            Param::AllRaces => ParamKind::AllRaces,
        }
    }
}

/// One registration: "for `event`, call my handler number `handler`".
///
/// A program does not make one itself: [`Handlers`](crate::handlers::Handlers) does, and the
/// game is told it as an [`InitOut`]. This is the record as the game reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct Registration {
    /// The event the handler is for.
    pub event: Event,
    /// The handler: a number that names the handler. The game gives it no meaning and passes it
    /// back each time the event happens; [`Handlers`](crate::handlers::Handlers) chooses it. Used
    /// in one registration only.
    pub handler: u32,
    /// What narrows the event to the thing the handler is for: the menu, the HUD piece. It must
    /// be of the kind the event takes ([`Event::takes`]).
    pub param: Param,
    /// The parts of the race the handler of a HUD piece is told of
    /// ([`HudInput`](crate::hud::HudInput)): what
    /// [`Handlers::hud_frame`](crate::handlers::Handlers::hud_frame) was given. Empty for
    /// every event but [`Event::HudFrame`]; a registration of another event that names inputs
    /// is refused.
    pub inputs: HudInputs,
}

impl Registration {
    /// The registration of the handler number `handler` for `event`, with `param`, told of no
    /// input (set `inputs` for a HUD piece that draws from the race).
    pub fn new(event: Event, handler: u32, param: Param) -> Registration {
        Registration {
            event,
            handler,
            param,
            inputs: HudInputs::NONE,
        }
    }

    #[doc(hidden)]
    pub fn write(&self, out: &mut Out) {
        out.u32(self.event.code()).u32(self.handler);
        match &self.param {
            Param::None => out.u8(0),
            Param::Place(place) => out.u8(1).u32(place.code()),
            Param::Piece(piece) => out.u8(2).text(piece),
            Param::AllRaces => out.u8(3),
        };
        out.u32(self.inputs.bits());
    }

    #[doc(hidden)]
    pub fn read(f: &mut Fields<'_>) -> Option<Registration> {
        let event = Event::from_code(f.u32()?)?;
        let handler = f.u32()?;
        let param = match f.u8()? {
            0 => Param::None,
            1 => Param::Place(Place::from_code(f.u32()?)?),
            2 => Param::Piece(String::from(f.text()?)),
            3 => Param::AllRaces,
            _ => return None,
        };
        Some(Registration {
            event,
            handler,
            param,
            inputs: HudInputs::from_bits(f.u32()?)?,
        })
    }
}

/// What the game is told when it starts an interface program: everything the program
/// registers.
///
/// A program does not write this itself: its `init` returns
/// [`Handlers`](crate::handlers::Handlers), which makes it. It is the wire-level form, for the
/// game and for tests of how it reads a program. The example of a program is at the top of
/// [this module](self).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct InitOut {
    /// The handlers the program registers, at most
    /// [`MAX_REGISTRATIONS`](crate::limits::MAX_REGISTRATIONS).
    pub registrations: Vec<Registration>,
    /// The modes the program adds to the stage editor ([`editor::mode`](crate::editor::mode)).
    pub modes: Vec<ModeSpec>,
}

impl InitOut {
    /// An answer that registers nothing yet. A program with nothing to register returns it as
    /// it is; the game then never calls the program.
    pub fn new() -> InitOut {
        InitOut::default()
    }

    /// Adds a registration: from now on the game calls the handler with the number `handler`
    /// each time `event` happens. This is the wire-level form: a program gives its functions
    /// to [`Handlers`](crate::handlers::Handlers), which numbers them.
    ///
    /// `param` is the parameter the event takes: [`Param::Place`] for [`Event::MenuEntries`],
    /// [`Param::Piece`] for [`Event::HudFrame`], [`Param::None`] for the others (or
    /// [`Param::AllRaces`] for a race event).
    ///
    /// ```
    /// use rc2k_program::event::Event;
    /// use rc2k_program::registration::{InitOut, Param};
    ///
    /// /// The number of the handler that builds the program's pages.
    /// const BUILD_PAGE: u32 = 3;
    ///
    /// let answer = InitOut::new().on(Event::PageBuild, BUILD_PAGE, Param::None);
    /// assert_eq!(answer.registrations.len(), 1);
    /// ```
    #[must_use]
    pub fn on(mut self, event: Event, handler: u32, param: Param) -> InitOut {
        self.registrations
            .push(Registration::new(event, handler, param));
        self
    }

    /// Adds a mode to the stage editor; see [`ModeSpec`].
    #[must_use]
    pub fn mode(mut self, mode: ModeSpec) -> InitOut {
        self.modes.push(mode);
        self
    }

    #[doc(hidden)]
    pub fn write(&self, block: &mut BlockWriter) -> Result<(), BlockError> {
        for registration in &self.registrations {
            let mut out = Out::new(1);
            registration.write(&mut out);
            block.record_out(tag::OUT_REGISTER, out)?;
        }
        for mode in &self.modes {
            let mut out = Out::new(1);
            mode.write(&mut out);
            block.record_out(tag::OUT_EDITOR_MODE, out)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::Block;
    use crate::wire::Rec;

    #[test]
    fn registrations_round_trip() {
        for registration in [
            Registration::new(Event::MenuEntries, 1, Param::Place(Place::RallyModes)),
            Registration {
                inputs: HudInputs::of(&[crate::hud::HudInput::Damage, crate::hud::HudInput::Map]),
                ..Registration::new(Event::HudFrame, 2, Param::Piece("damage".into()))
            },
            Registration::new(Event::MenuPick, 3, Param::None),
        ] {
            let mut out = Out::new(1);
            registration.write(&mut out);
            let bytes = out.finish().unwrap();
            let mut rec = Rec::open(&bytes).unwrap();
            assert_eq!(
                Registration::read(&mut rec.fields),
                Some(registration.clone())
            );
            assert!(rec.ends(1));
            assert!(registration.event.takes(registration.param.kind()));
            for cut in 2..bytes.len() {
                assert_eq!(
                    Registration::read(&mut Rec::open(&bytes[..cut]).unwrap().fields),
                    None
                );
            }
        }
    }

    #[test]
    fn an_init_answer_is_a_block_of_records() {
        let init = InitOut::new().on(Event::PageBuild, 7, Param::None);
        assert_eq!(
            init.registrations,
            [Registration::new(Event::PageBuild, 7, Param::None)]
        );
        let mut block = BlockWriter::new();
        init.write(&mut block).unwrap();
        let bytes = block.finish();
        let block = Block::parse(&bytes).unwrap();
        assert_eq!(block.all(tag::OUT_REGISTER).count(), 1);
    }

    #[test]
    fn what_init_is_told_round_trips_and_bad_registrations_are_refused() {
        let init = InitIn {
            api_version: 1,
            content_version: 9,
        };
        let mut out = Out::new(1);
        init.write(&mut out);
        let bytes = out.finish().unwrap();
        assert_eq!(
            InitIn::read(&mut Rec::open(&bytes).unwrap().fields),
            Some(init)
        );
        // An unknown event, an unknown parameter kind, an unknown place.
        for bytes in [
            [1u8, 0, 99, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0].as_slice(),
            &[1, 0, 2, 0, 0, 0, 1, 0, 0, 0, 9, 0, 0, 0, 0],
            &[1, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1],
            // Inputs there are not.
            &[1, 0, 2, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0x80],
        ] {
            assert_eq!(
                Registration::read(&mut Rec::open(bytes).unwrap().fields),
                None
            );
        }
    }
}
