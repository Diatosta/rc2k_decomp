//! What a program says at start-up: which handlers it registers (for which events, with which
//! parameter) and which pictures it will draw; and what it is told when it starts.

use crate::block::{BlockError, BlockWriter, Fields};
use crate::editor::mode::ModeSpec;
use crate::event::{Event, ParamKind};
use crate::menu::Place;
use crate::tags::interface as tag;
use crate::wire::Out;
use alloc::string::String;
use alloc::vec::Vec;

/// What `rc2k_init` is told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InitIn {
    /// The newest API version the game has.
    pub api_version: u32,
    /// The version of the game's content (what the topics answer from).
    pub content_version: u32,
}

impl InitIn {
    pub fn write(&self, out: &mut Out) {
        out.u32(self.api_version).u32(self.content_version);
    }

    pub fn read(f: &mut Fields<'_>) -> Option<InitIn> {
        Some(InitIn {
            api_version: f.u32()?,
            content_version: f.u32()?,
        })
    }
}

/// What a registration carries besides its handler.
#[derive(Clone, Debug, PartialEq, Eq)]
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
pub struct Registration {
    pub event: Event,
    /// The number the program chose; the game passes it back in every call.
    pub handler: u32,
    pub param: Param,
}

impl Registration {
    pub fn write(&self, out: &mut Out) {
        out.u32(self.event.code()).u32(self.handler);
        match &self.param {
            Param::None => out.u8(0),
            Param::Place(place) => out.u8(1).u32(place.code()),
            Param::Piece(piece) => out.u8(2).text(piece),
            Param::AllRaces => out.u8(3),
        };
    }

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

/// The answer to `rc2k_init`: the handlers and the pictures.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InitOut {
    pub registrations: Vec<Registration>,
    /// The pictures, by their paths (the game's or the mod's own), numbered in this order.
    pub resources: Vec<String>,
    /// The editor modes the program registers (`editor::mode`), written as the registration's
    /// last records.
    pub modes: Vec<ModeSpec>,
}

impl InitOut {
    pub fn write(&self, block: &mut BlockWriter) -> Result<(), BlockError> {
        for registration in &self.registrations {
            let mut out = Out::new(1);
            registration.write(&mut out);
            block.record_out(tag::OUT_REGISTER, out)?;
        }
        for path in &self.resources {
            let mut out = Out::new(1);
            out.text(path);
            block.record_out(tag::OUT_RESOURCE, out)?;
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
    use alloc::vec;

    #[test]
    fn registrations_round_trip() {
        for registration in [
            Registration {
                event: Event::MenuEntries,
                handler: 1,
                param: Param::Place(Place::SingleRallies),
            },
            Registration {
                event: Event::HudFrame,
                handler: 2,
                param: Param::Piece("damage".into()),
            },
            Registration {
                event: Event::MenuPick,
                handler: 3,
                param: Param::None,
            },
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
            assert_eq!(registration.param.kind(), registration.event.param());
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
        let init = InitOut {
            registrations: vec![Registration {
                event: Event::PageBuild,
                handler: 7,
                param: Param::None,
            }],
            resources: vec!["hud\\gauge.pcx".into()],
            modes: Vec::new(),
        };
        let mut block = BlockWriter::new();
        init.write(&mut block).unwrap();
        let bytes = block.finish();
        let block = Block::parse(&bytes).unwrap();
        assert_eq!(block.all(tag::OUT_REGISTER).count(), 1);
        assert_eq!(block.all(tag::OUT_RESOURCE).count(), 1);
    }

    #[test]
    fn what_init_is_told_round_trips_and_bad_registrations_are_refused() {
        let init = InitIn {
            api_version: 2,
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
