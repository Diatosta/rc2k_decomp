//! What a program says at start-up: which handlers it registers (for which events, with which
//! parameter) and which editor modes; and what it is told when it starts.
//!
//! An interface program's `init` is given an [`InitIn`] and answers with an [`InitOut`]:
//!
//! ```
//! use rc2k_program::event::Event;
//! use rc2k_program::menu::Place;
//! use rc2k_program::registration::{InitOut, Param};
//!
//! // The numbers are the program's own: the game passes one back with every call.
//! const RALLY_MODES_ENTRIES: u32 = 1;
//! const ENTRY_PICKED: u32 = 2;
//!
//! let answer = InitOut::new()
//!     // The game asks handler 1 for the entries this mod adds to the rally modes menu...
//!     .on(Event::MenuEntries, RALLY_MODES_ENTRIES, Param::Place(Place::RallyModes))
//!     // ...and tells handler 2 when the player picks one of them.
//!     .on(Event::MenuPick, ENTRY_PICKED, Param::None);
//! assert_eq!(answer.registrations.len(), 2);
//! ```

use crate::block::{BlockError, BlockWriter, Fields};
use crate::editor::mode::ModeSpec;
use crate::event::{Event, ParamKind};
use crate::menu::Place;
use crate::tags::interface as tag;
use crate::wire::Out;
use alloc::string::String;
use alloc::vec::Vec;

/// What the game tells an interface program when it starts it (the argument of its `init`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct InitIn {
    /// The newest API version the game has.
    pub api_version: u32,
    /// The version of the game's content (what the topics answer from).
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

/// What a registration carries besides its handler.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum Param {
    None,
    Place(Place),
    /// The HUD piece's id (a manifest's `[[hud_pieces]]`).
    Piece(String),
    /// For a race event: the program is told of every race, not only the ones it started (the
    /// menus', other mods' and championships' too). Without it a race event is for the races
    /// the program's own `StartRace` made.
    AllRaces,
}

impl Param {
    /// Which kind of parameter this is (what `Event::takes` is asked).
    pub fn kind(&self) -> ParamKind {
        match self {
            Param::None => ParamKind::None,
            Param::Place(_) => ParamKind::Place,
            Param::Piece(_) => ParamKind::Piece,
            Param::AllRaces => ParamKind::AllRaces,
        }
    }
}

/// A handler the program registers: the game calls `handler` for `event`.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct Registration {
    pub event: Event,
    /// The number the program chose; the game passes it back in every call.
    pub handler: u32,
    /// What the event wants besides (`Event::param`): the game refuses a program that registers
    /// an event with a parameter it does not take.
    pub param: Param,
}

impl Registration {
    /// The registration of `handler` for `event` with `param`.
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

/// The answer to `rc2k_init`: the handlers and the editor modes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct InitOut {
    pub registrations: Vec<Registration>,
    /// The editor modes the program registers (`editor::mode`), written as the registration's
    /// last records.
    pub modes: Vec<ModeSpec>,
}

impl InitOut {
    /// An answer that registers nothing yet.
    pub fn new() -> InitOut {
        InitOut::default()
    }

    /// Adds a handler: the game calls `handler` for `event`. `param` is what the event wants
    /// besides (`Event::param`): the place for `MenuEntries`, the piece for `HudFrame`,
    /// `Param::None` for the others (or `Param::AllRaces` for a race event).
    #[must_use]
    pub fn on(mut self, event: Event, handler: u32, param: Param) -> InitOut {
        self.registrations
            .push(Registration::new(event, handler, param));
        self
    }

    /// Adds an editor mode.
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
