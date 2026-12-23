//! The answer to `rc2k_init`: the handlers a program registers.

use super::text::check_piece_id;
use super::{open_block, read_record, too_many};
use crate::programs::Refusal;
use rc2k_program::event::{Event, ParamKind};
use rc2k_program::kind::Kind;
use rc2k_program::limits::{MAX_INTERFACE_OUTPUT_BYTES, MAX_REGISTRATIONS};
use rc2k_program::registration::{Param, Registration};
use rc2k_program::tags::interface as tag;
use std::collections::HashSet;

/// What a program registered, checked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Registered {
    pub registrations: Vec<Registration>,
}

/// Said after a registration the game cannot read: the usual cause is a program built with an
/// older `rc2k_program` than the game's (the API number stays the same between builds of the
/// game, the records' fields do not).
const STALE_PROGRAM_HINT: &str =
    " (was the program built with an older rc2k_program than this game's? Build it again)";

/// Checks a program's answer to `rc2k_init` for a program of `kind`. Refused: an event of another
/// kind of program (a class mismatch), a parameter the event does not take (the handler would
/// never be called), the same handler number twice, the same event and parameter twice, more than
/// the limits, odd ids.
pub fn decode_registrations(bytes: &[u8], kind: Kind) -> Result<Registered, Refusal> {
    let block = open_block(bytes, MAX_INTERFACE_OUTPUT_BYTES, tag::REGISTRATION_TAGS)?;
    let mut registrations: Vec<Registration> = Vec::new();
    let mut handlers = HashSet::new();
    let mut seen = HashSet::new();
    for data in block.all(tag::OUT_REGISTER) {
        if registrations.len() == MAX_REGISTRATIONS {
            return Err(too_many("registrations", MAX_REGISTRATIONS));
        }
        let registration = read_record(tag::OUT_REGISTER, data, 1, Registration::read)
            .map_err(|why| Refusal::new(format!("{}{STALE_PROGRAM_HINT}", why.0)))?;
        let event = registration.event;
        if !event.belongs_to(kind) {
            return Err(Refusal::new(format!(
                "registers {}, which is not an event of a program of the kind {}",
                event.name(),
                kind.name()
            )));
        }
        if let Param::Piece(piece) = &registration.param {
            check_piece_id("a HUD piece", piece)?;
        }
        if !event.takes(registration.param.kind()) {
            return Err(Refusal::new(format!(
                "registers {} {}, but it {}",
                event.name(),
                carried(registration.param.kind()),
                wanted(event)
            )));
        }
        if !registration.inputs.is_empty() && event != Event::HudFrame {
            return Err(Refusal::new(format!(
                "registers {} with HUD inputs ({}), which only a HUD piece's handler (hud.frame) is told of",
                event.name(),
                registration
                    .inputs
                    .iter()
                    .map(rc2k_program::hud::HudInput::name)
                    .collect::<Vec<_>>()
                    .join(", ")
            )));
        }
        if !handlers.insert(registration.handler) {
            return Err(Refusal::new(format!(
                "registers handler {} twice",
                registration.handler
            )));
        }
        if !seen.insert((event, param_key(&registration.param))) {
            return Err(Refusal::new(format!(
                "registers {} twice for the same {}",
                event.name(),
                match registration.param {
                    Param::None => "purpose",
                    Param::Place(_) => "place",
                    Param::Piece(_) => "piece",
                    Param::AllRaces => "purpose",
                }
            )));
        }
        registrations.push(registration);
    }
    Ok(Registered { registrations })
}

/// Checks the list of registrations an interface program gave while it runs (`set_handlers`): as
/// `decode_registrations` checks the answer to `rc2k_init`, and refused as well when it holds an
/// editor mode (a program's modes are those of its start).
pub fn decode_changed_registrations(bytes: &[u8]) -> Result<Registered, Refusal> {
    let registered = decode_registrations(bytes, Kind::Interface)?;
    let block = open_block(bytes, MAX_INTERFACE_OUTPUT_BYTES, tag::REGISTRATION_TAGS)?;
    if block.all(tag::OUT_EDITOR_MODE).next().is_some() {
        return Err(Refusal::new(
            "registers an editor mode after its start (a program's editor modes are the ones it registers when it starts)",
        ));
    }
    Ok(registered)
}

/// How a registration that carries a parameter of `kind` is said.
fn carried(kind: ParamKind) -> &'static str {
    match kind {
        ParamKind::None => "with no parameter",
        ParamKind::Place => "with a place",
        ParamKind::Piece => "with a HUD piece",
        ParamKind::AllRaces => "for all races",
    }
}

/// What a registration of `event` has to carry, as the program's author writes it.
fn wanted(event: Event) -> &'static str {
    match event.param() {
        ParamKind::Place => "wants the place its entries go to (Param::Place)",
        ParamKind::Piece => "wants the id of the HUD piece it draws (Param::Piece)",
        ParamKind::None if event.is_race_event() => {
            "takes no parameter (Param::None), or all races (Param::AllRaces)"
        }
        ParamKind::None | ParamKind::AllRaces => "takes no parameter (Param::None)",
    }
}

/// A registration's parameter as a key to compare.
fn param_key(param: &Param) -> (u8, String) {
    match param {
        Param::None => (0, String::new()),
        Param::Place(place) => (1, place.name().to_string()),
        Param::Piece(piece) => (2, piece.clone()),
        // A race event is for the program's own races or for all, not both.
        Param::AllRaces => (0, String::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rc2k_program::block::BlockWriter;
    use rc2k_program::menu::Place;
    use rc2k_program::registration::InitOut;

    fn reg(event: Event, handler: u32, param: Param) -> Registration {
        Registration::new(event, handler, param)
    }

    #[test]
    fn a_registration_cut_short_says_the_program_may_be_stale() {
        let mut block = BlockWriter::new();
        block.record(tag::OUT_REGISTER, &[0, 0, 1]).unwrap();
        let why = decode_registrations(&block.finish(), Kind::Interface).unwrap_err();
        assert!(why.0.contains("Build it again"), "{why}");
    }

    #[test]
    fn only_a_hud_piece_is_told_of_inputs() {
        use rc2k_program::hud::{HudInput, HudInputs};
        let inputs = HudInputs::of(&[HudInput::Engine, HudInput::Map]);
        let mut init = good();
        init.registrations[3].inputs = inputs;
        let got = decode_registrations(&bytes(&init), Kind::Interface).unwrap();
        assert_eq!(got.registrations[3].inputs, inputs);
        init.registrations[2].inputs = inputs;
        let why = decode_registrations(&bytes(&init), Kind::Interface).unwrap_err();
        assert!(
            why.0.contains("menu.pick") && why.0.contains("engine, map"),
            "{why}"
        );
    }

    fn bytes(init: &InitOut) -> Vec<u8> {
        let mut block = BlockWriter::new();
        init.write(&mut block).unwrap();
        block.finish()
    }

    fn good() -> InitOut {
        InitOut {
            registrations: vec![
                reg(Event::MenuEntries, 1, Param::Place(Place::ModsPages)),
                reg(Event::MenuEntries, 2, Param::Place(Place::RallyModes)),
                reg(Event::MenuPick, 3, Param::None),
                reg(Event::HudFrame, 4, Param::Piece("damage".into())),
            ],
            modes: Vec::new(),
        }
    }

    #[test]
    fn a_good_registration_passes() {
        let init = good();
        let got = decode_registrations(&bytes(&init), Kind::Interface).unwrap();
        assert_eq!(got.registrations, init.registrations);
    }

    #[test]
    fn mismatches_and_repeats_are_refused() {
        let mut init = good();
        init.registrations
            .push(reg(Event::CourseBuild, 9, Param::None));
        let why = decode_registrations(&bytes(&init), Kind::Interface).unwrap_err();
        assert!(why.0.contains("course.build"), "{why}");

        let mut init = good();
        init.registrations
            .push(reg(Event::PageBuild, 1, Param::None));
        assert!(
            decode_registrations(&bytes(&init), Kind::Interface).is_err(),
            "same handler"
        );

        let mut init = good();
        init.registrations
            .push(reg(Event::MenuPick, 8, Param::None));
        assert!(
            decode_registrations(&bytes(&init), Kind::Interface).is_err(),
            "same event"
        );

        let mut init = good();
        init.registrations
            .push(reg(Event::MenuEntries, 8, Param::Place(Place::ModsPages)));
        assert!(
            decode_registrations(&bytes(&init), Kind::Interface).is_err(),
            "same place"
        );

        let mut init = good();
        init.registrations
            .push(reg(Event::RaceFinished, 8, Param::None));
        init.registrations
            .push(reg(Event::RaceFinished, 9, Param::AllRaces));
        assert!(
            decode_registrations(&bytes(&init), Kind::Interface).is_err(),
            "own races and all races of one event"
        );

        let mut init = good();
        init.registrations[0].param = Param::AllRaces;
        assert!(
            decode_registrations(&bytes(&init), Kind::Interface).is_err(),
            "all races for a menu event"
        );

        let mut init = good();
        init.registrations
            .push(reg(Event::RallyService, 8, Param::AllRaces));
        assert!(decode_registrations(&bytes(&init), Kind::Interface).is_ok());

        let mut init = good();
        init.registrations
            .push(reg(Event::StageFinished, 8, Param::AllRaces));
        assert!(decode_registrations(&bytes(&init), Kind::Interface).is_ok());

        let mut init = good();
        init.registrations[3].param = Param::Piece("bad name".into());
        assert!(decode_registrations(&bytes(&init), Kind::Interface).is_err());
    }

    #[test]
    fn a_hud_piece_is_registered_by_any_id_the_manifest_may_give_it() {
        // The manifest's rule for a piece's id is the registration's: every id a manifest may
        // list can be registered, and no other.
        for id in ["damage", "speed_line", "hud.speed", "a:b/c-2"] {
            let manifest = crate::programs::interface::text::check_piece_id("piece id", id);
            let init = InitOut::new().on(Event::HudFrame, 1, Param::Piece(id.into()));
            let registered = decode_registrations(&bytes(&init), Kind::Interface);
            assert!(manifest.is_ok() && registered.is_ok(), "{id}");
        }
        let long = "p".repeat(crate::programs::interface::text::MOST_PIECE_ID_BYTES + 1);
        for id in ["", "Damage", "bad name", long.as_str()] {
            let manifest = crate::programs::interface::text::check_piece_id("piece id", id);
            let init = InitOut::new().on(Event::HudFrame, 1, Param::Piece(id.into()));
            let registered = decode_registrations(&bytes(&init), Kind::Interface);
            assert!(manifest.is_err() && registered.is_err(), "{id:?}");
        }
    }

    #[test]
    fn a_parameter_the_event_does_not_take_is_refused_by_name() {
        let refusal = |event, param| {
            let init = InitOut::new().on(event, 1, param);
            decode_registrations(&bytes(&init), Kind::Interface)
                .unwrap_err()
                .0
        };
        assert_eq!(
            refusal(Event::MenuEntries, Param::None),
            "registers menu.entries with no parameter, but it wants the place its entries go to \
             (Param::Place)"
        );
        assert_eq!(
            refusal(Event::HudFrame, Param::Place(Place::RallyModes)),
            "registers hud.frame with a place, but it wants the id of the HUD piece it draws \
             (Param::Piece)"
        );
        assert_eq!(
            refusal(Event::MenuPick, Param::Piece("damage".into())),
            "registers menu.pick with a HUD piece, but it takes no parameter (Param::None)"
        );
        assert_eq!(
            refusal(Event::PageBuild, Param::AllRaces),
            "registers page.build for all races, but it takes no parameter (Param::None)"
        );
        assert_eq!(
            refusal(Event::RaceFinished, Param::Place(Place::RallyModes)),
            "registers race.finished with a place, but it takes no parameter (Param::None), or \
             all races (Param::AllRaces)"
        );
    }

    #[test]
    fn the_limits_are_held() {
        let mut init = InitOut::default();
        for n in 0..=MAX_REGISTRATIONS as u32 {
            init.registrations
                .push(reg(Event::PageEvent, n, Param::None));
        }
        assert!(decode_registrations(&bytes(&init), Kind::Interface).is_err());
    }

    #[test]
    fn foreign_tags_and_bad_blocks_are_refused() {
        let mut block = BlockWriter::new();
        block
            .record(rc2k_program::tags::interface::OUT_ACTION, &[1, 0, 0])
            .unwrap();
        assert!(decode_registrations(&block.finish(), Kind::Interface).is_err());
        assert!(decode_registrations(b"nope", Kind::Interface).is_err());
        let mut block = BlockWriter::new();
        block.record(tag::OUT_REGISTER, &[1, 0, 99]).unwrap();
        assert!(decode_registrations(&block.finish(), Kind::Interface).is_err());
        assert!(
            decode_registrations(&vec![0; MAX_INTERFACE_OUTPUT_BYTES + 1], Kind::Interface)
                .is_err()
        );
        assert_eq!(
            decode_registrations(&BlockWriter::new().finish(), Kind::Interface).unwrap(),
            Registered {
                registrations: vec![]
            }
        );
    }

    #[test]
    fn a_list_given_while_the_program_runs_is_checked_as_the_first_and_takes_no_editor_mode() {
        let init = good();
        let got = decode_changed_registrations(&bytes(&init)).unwrap();
        assert_eq!(got.registrations, init.registrations);
        // No registration at all is a list too: the program is called for nothing.
        let none = InitOut {
            registrations: Vec::new(),
            modes: Vec::new(),
        };
        assert!(
            decode_changed_registrations(&bytes(&none))
                .unwrap()
                .registrations
                .is_empty()
        );
        // The checks of the first list hold.
        let mut twice = good();
        twice
            .registrations
            .push(reg(Event::PageBuild, 1, Param::None));
        let why = decode_changed_registrations(&bytes(&twice)).unwrap_err();
        assert!(why.0.contains("handler 1 twice"), "{why}");
        let mut unfit = good();
        unfit
            .registrations
            .push(reg(Event::MenuEntries, 9, Param::None));
        let why = decode_changed_registrations(&bytes(&unfit)).unwrap_err();
        assert!(why.0.contains("Param::Place"), "{why}");
        // An editor mode comes only with the first list.
        let mut with_mode = good();
        with_mode
            .modes
            .push(rc2k_program::editor::mode::ModeSpec::new(
                "joins:late",
                "Late",
            ));
        let why = decode_changed_registrations(&bytes(&with_mode)).unwrap_err();
        assert!(why.0.contains("editor mode after its start"), "{why}");
        assert!(decode_changed_registrations(&[1, 2, 3]).is_err());
    }
}
