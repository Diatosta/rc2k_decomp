//! What a program says when the game starts it: which events it wants to be called for.
//!
//! The game starts an interface program by calling its `init` function once. `init` is given an
//! [`InitIn`] (what the game says of itself) and answers with an [`InitOut`]: the program's
//! registrations. A [`Registration`] is one line of that answer: "for this event, call my
//! handler number N". From then on the game calls the program's `call` function with N each
//! time the event happens.
//!
//! [`Event`] lists the events and says, for each, what its handler is given and must answer.
//!
//! # A program with two registrations
//!
//! The registrations are in `init`, and the handlers they name are in `call`. The numbers tie
//! the two together.
//!
//! ```
//! # #[cfg(feature = "guest")] {
//! use rc2k_program::action::{Action, MessageKind};
//! use rc2k_program::event::Event;
//! use rc2k_program::guest::Failure;
//! use rc2k_program::menu::{EntriesOut, Entry, Place};
//! use rc2k_program::registration::{InitIn, InitOut, Param};
//!
//! // The program's own numbers for its two handlers.
//! const RALLY_MODES_ENTRIES: u32 = 1;
//! const ENTRY_PICKED: u32 = 2;
//!
//! /// Called once, when the game starts the program.
//! fn init(_game: InitIn) -> Result<InitOut, Failure> {
//!     Ok(InitOut::new()
//!         // "Call handler 1 each time the rally modes menu opens: I add entries to it."
//!         .on(Event::MenuEntries, RALLY_MODES_ENTRIES, Param::Place(Place::RallyModes))
//!         // "Call handler 2 when the player picks one of my entries."
//!         .on(Event::MenuPick, ENTRY_PICKED, Param::None))
//! }
//!
//! /// Called for each event, with the number its registration gave.
//! fn call(handler: u32, _input: &[u8]) -> Result<Vec<u8>, Failure> {
//!     match handler {
//!         // The answer to `Event::MenuEntries`: one entry, "Hello".
//!         RALLY_MODES_ENTRIES => {
//!             let mut answer = EntriesOut::new();
//!             answer.add.push(Entry::new("hello", "Hello"));
//!             Ok(answer.block()?)
//!         }
//!         // The answer to `Event::MenuPick`: a message for the player.
//!         ENTRY_PICKED => {
//!             let answer = Action::ShowMessage {
//!                 text: "Hello from a mod.".into(),
//!                 kind: MessageKind::Info,
//!             };
//!             Ok(answer.block()?)
//!         }
//!         other => Err(Failure(format!("handler {other} was not registered"))),
//!     }
//! }
//!
//! rc2k_program::interface_program!(init, call);
//! # }
//! ```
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
//! The game checks the registrations before it calls any handler. It refuses:
//!
//! - more than [`MAX_REGISTRATIONS`](crate::limits::MAX_REGISTRATIONS) registrations;
//! - an event of the other kind of program ([`Event::CourseBuild`] in an interface program);
//! - a parameter that does not fit its event ([`Event::takes`]);
//! - a handler number used in two registrations;
//! - the same event registered twice for the same purpose (twice for one place, twice for one
//!   HUD piece; for a race event, once with [`Param::None`] and once with [`Param::AllRaces`]);
//! - a HUD piece whose id is not 1 to [`MAX_NAME_BYTES`](crate::limits::MAX_NAME_BYTES) letters,
//!   digits, `_` and `-`, a piece the mod's manifest does not list, and a piece of the manifest
//!   with no registration.
//!
//! A program whose registrations are refused, or whose `init` fails, is stopped as a handler
//! that fails is ([When a handler fails](Event#when-a-handler-fails)): the player reads why,
//! and the program stays off until the mods are read again.

use crate::block::{BlockError, BlockWriter, Fields};
use crate::editor::mode::ModeSpec;
use crate::event::{Event, ParamKind};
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
/// A program seldom makes one itself: [`InitOut::on`] adds a registration to the answer of
/// `init`.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct Registration {
    /// The event the handler is for.
    pub event: Event,
    /// The handler: a number of the program's own choice. The game gives it no meaning and
    /// passes it to the program's `call` function each time the event happens. Any number, used
    /// in one registration only.
    pub handler: u32,
    /// What narrows the event to the thing the handler is for: the menu, the HUD piece. It must
    /// be of the kind the event takes ([`Event::takes`]).
    pub param: Param,
}

impl Registration {
    /// The registration of the handler number `handler` for `event`, with `param`.
    pub fn new(event: Event, handler: u32, param: Param) -> Registration {
        Registration {
            event,
            handler,
            param,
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
        })
    }
}

/// The answer of an interface program's `init` function: everything the program registers.
///
/// Start with [`InitOut::new`] and add one registration for each event with [`InitOut::on`].
/// The example is at the top of [this module](self).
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

    /// Adds a registration: from now on the game calls the program's `call` function with the
    /// number `handler` each time `event` happens.
    ///
    /// `param` is the parameter the event takes: [`Param::Place`] for [`Event::MenuEntries`],
    /// [`Param::Piece`] for [`Event::HudFrame`], [`Param::None`] for the others (or
    /// [`Param::AllRaces`] for a race event).
    ///
    /// ```
    /// use rc2k_program::event::Event;
    /// use rc2k_program::registration::{InitOut, Param};
    ///
    /// /// This program's number for the handler that builds its pages.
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
            Registration::new(Event::HudFrame, 2, Param::Piece("damage".into())),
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
            [1u8, 0, 99, 0, 0, 0, 1, 0, 0, 0, 0],
            [1, 0, 2, 0, 0, 0, 1, 0, 0, 0, 9],
            [1, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1],
        ] {
            assert_eq!(
                Registration::read(&mut Rec::open(&bytes).unwrap().fields),
                None
            );
        }
    }
}
