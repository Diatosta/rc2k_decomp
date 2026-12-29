//! The network lobby's computer drivers ("bots"): the host's setting as the lobby shows it, the
//! race's bot cars (kinds, numbers, the computer driver's pace) and the bots' results for the
//! lobby's table. The rules are in `rc2k_core::net::bots`.

use crate::errors::{BadInput, Refused};
use crate::net::owner::Net;
use crate::race::owner::Race;
use rc2k_core::net::{bots, record};
use rc2k_core::race::cars::DriverKind;
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};

/// The host's setting as its record says (0 when no host is listed).
pub(crate) fn host_setting(net: &Net) -> u32 {
    (0..net.race_slot.players())
        .map(|n| net.vars.player_block_or_end(n))
        .find(|block| block.record.state().is_host())
        .map_or(0, |block| {
            bots::setting(block.record.get().byte(record::DIRECTION))
        })
}

/// The host's direction byte (0 when no host is listed).
fn host_direction(net: &Net) -> u8 {
    (0..net.race_slot.players())
        .map(|n| net.vars.player_block_or_end(n))
        .find(|block| block.record.state().is_host())
        .map_or(0, |block| block.record.get().byte(record::DIRECTION))
}

/// Whether the host has ghost mode on: the race's cars pass through each other.
pub(crate) fn host_ghost(net: &Net) -> bool {
    bots::ghost(host_direction(net))
}

/// The host's settings of the opponents (the original's when no host is listed, or its record
/// names none).
pub(crate) fn host_opponents(net: &Net) -> rc2k_core::race::opponents::Rules {
    (0..net.race_slot.players())
        .map(|n| net.vars.player_block_or_end(n))
        .find(|block| block.record.state().is_host())
        .and_then(|block| {
            rc2k_core::race::opponents::Rules::from_byte(block.record.get().byte(record::OPPONENTS))
        })
        .unwrap_or_default()
}

/// This machine's settings of the opponents go into its record, where the others read the
/// host's: called when the record is made and when the advanced page changes them.
pub(crate) fn publish_own_opponents(net: &Net) {
    let byte = crate::race::opponents::chosen().byte();
    net.vars.own.update(|r| r.set_byte(record::OPPONENTS, byte));
}

/// The host's car kind (0 when no host is listed).
fn host_kind(net: &Net) -> u32 {
    (0..net.race_slot.players())
        .map(|n| net.vars.player_block_or_end(n))
        .find(|block| block.record.state().is_host())
        .map_or(0, |block| block.record.get().car())
}

/// The bots a race of the listed players would have.
pub(crate) fn listed_count(net: &Net) -> u32 {
    bots::count(host_setting(net), net.race_slot.players())
}

/// The host presses the bots' button: the next setting, published at once with the record.
pub(crate) fn cycle_own_setting(net: &Net) -> Result<(), Refused> {
    let held = net.vars.own.get().byte(record::DIRECTION);
    let next = bots::next_setting(bots::setting(held));
    net.vars
        .own
        .update(|r| r.set_byte(record::DIRECTION, bots::with_setting(held, next)));
    crate::net::list_players::refresh_players(net)
}

/// The host presses the ghost mode button: on, then off, published with the record.
pub(crate) fn toggle_own_ghost(net: &Net) -> Result<(), Refused> {
    flip_own_ghost(net);
    crate::net::list_players::refresh_players(net)
}

/// Ghost mode in this machine's record switched over; the rest of its byte is kept.
fn flip_own_ghost(net: &Net) {
    let held = net.vars.own.get().byte(record::DIRECTION);
    net.vars.own.update(|r| {
        r.set_byte(
            record::DIRECTION,
            bots::with_ghost(held, !bots::ghost(held)),
        );
    });
}

/// The kinds the bots drive, as every machine works them out from the host's record and its
/// choice of the opponents (in force: `race::opponents::begin_network_race`): those the original
/// would draw for the host's car (taken from a place that depends on that car), or cars drawn
/// among those every machine has from a seed the host's record gives. All bots drive different
/// cars while there are as many: the count of different cars is the arcade's alone.
pub fn kinds(race: &Race, net: &Net, count: u32) -> Result<Vec<u32>, Refused> {
    use rc2k_core::race::opponents::Which;
    let first = host_kind(net);
    Ok(match crate::race::opponents::in_force().which {
        Which::Original => {
            let candidates = crate::race::race_cars::opponent_kinds(&race.shared, first)?;
            bots::kinds(&candidates, first, count)
        }
        Which::Category | Which::Pace | Which::Any => {
            let drawn = crate::race::opponents::drawn(first, host_seed(net), count)?
                .ok_or(BadInput("a choice of the bots' cars without a draw"))?;
            bots::kinds(&drawn, 0, count)
        }
    })
}

/// What a choice other than the original's draws the bots' cars from, the same on every machine:
/// the host's record's random byte (new with each session), its stage and its car, so that another
/// stage or another car of the host's brings other opponents.
fn host_seed(net: &Net) -> u32 {
    (0..net.race_slot.players())
        .map(|n| net.vars.player_block_or_end(n))
        .find(|block| block.record.state().is_host())
        .map_or(0, |block| {
            let record = block.record.get();
            bots::any_seed(
                record.byte(record::RANDOM),
                record.byte(record::STAGE),
                record.car(),
            )
        })
}

/// The race number the bot `k` carries (the arcade's table of numbers).
pub fn number(race: &Race, k: u32) -> u32 {
    crate::drive::start_car_on_line::car_number(&race.shared, k as usize).unwrap_or(k + 1)
}

/// Gives the race's bots their driver: the computer drives them (as it drives the arcade's
/// cars) with a pace of their own. Called when the race's cars have been set up.
pub fn make_drivers(race: &Race, net: &Net) -> Result<(), Refused> {
    let (players, count) = (net.race_slot.players(), net.race_slot.bots());
    if count != 0 {
        place_like_arcade(race, players, count)?;
    }
    for k in 0..count {
        let car = &mut race.car_blocks_mut().cars[(players + k) as usize];
        car.driver_kind = DriverKind::Computer;
        car.start_share = bots::pace_share(k);
    }
    Ok(())
}

/// Puts the bots where `bots::arcade_places` says, on the line of checkpoints, spread ahead of
/// and behind the players as the arcade's opponents are. Every machine works from the players'
/// places on the grid, which are the same.
fn place_like_arcade(race: &Race, players: u32, count: u32) -> Result<(), Refused> {
    let shared = &race.shared;
    let checkpoints: Vec<u32> = race.car_blocks().cars[..players as usize]
        .iter()
        .map(|car| car.checkpoint)
        .collect();
    let places = bots::arcade_places(
        &checkpoints,
        count,
        shared.vars().checkpoint_count,
        race.physics.split_tables().split_colour_count,
    );
    let c = crate::physics::step_inputs::StepInputs::of(race).reset();
    for (k, place) in places.into_iter().enumerate() {
        shared.work_mut().current_car = players + k as u32;
        crate::drive::load_car::load_car(shared)?;
        {
            let mut line = shared.line_and_shake_mut();
            line.line_place = place;
            line.line_fraction = 0;
        }
        crate::race::start_place::place_car_on_line(shared, &race.course)?;
        let nearest = crate::race::start_place::nearest_checkpoint(c.physics, c.course, shared)?;
        let checks = rc2k_core::race::start::start_checks(
            crate::race::checkpoints_store::check_count(shared.checkpoints(), nearest as usize),
        );
        {
            let mut car = shared.car_mut();
            car.checkpoint = nearest;
            car.reset_checkpoint = nearest;
            car.last_pace_call = nearest;
            car.splits_passed = checks;
            car.splits_recorded = checks;
        }
        crate::race::car_starts::reset_car_motion(&c)?;
        crate::drive::store_car::store_car(shared)?;
    }
    Ok(())
}

/// The sequence byte of the last bot message sent or heard.
static SEQUENCE: AtomicU8 = AtomicU8::new(0);

/// Notes the sequence byte of a bot message heard, so that this machine's own, should it become
/// the bots' authority, go on from it and are not taken for old ones.
pub fn note_sequence(sequence: u8) {
    SEQUENCE.store(sequence, Relaxed);
}

/// The next sequence byte for the bots' messages.
pub fn next_sequence() -> u8 {
    let next = rc2k_core::net::inbox::next_sequence(SEQUENCE.load(Relaxed));
    SEQUENCE.store(next, Relaxed);
    next
}

#[cfg(test)]
mod tests {
    use super::*;
    use rc2k_core::net::players::State;
    use rc2k_core::race::opponents::{Rules, Which};

    /// A machine's table of `players` players with the host's record at place `host`.
    fn machine(players: u32, host: usize, host_record: record::Record) -> Box<Net> {
        let net = Box::new(Net::new());
        net.race_slot.begin();
        net.race_slot.set_players(players);
        net.vars.received[host]
            .record
            .update(|r| r.set_bytes(&host_record.to_bytes()));
        net
    }

    /// Two machines that list the players in different orders read the same rules of the race
    /// from the host's record: its bots, ghost mode and settings of the opponents. A player's
    /// own settings that is not the host's count for nothing.
    #[test]
    fn every_machine_reads_the_hosts_rules() {
        let _lock = crate::test_support::test_lock();
        let rules = Rules::held(4, Which::Any);
        let host_record = record::Record {
            state: State::HOST,
            direction: bots::with_ghost(bots::with_setting(0, 3), true),
            opponents: rules.byte(),
            car: 9,
            ..record::Record::default()
        };
        let guest_record = record::Record {
            direction: bots::with_setting(0, 7),
            opponents: Rules::held(5, Which::Original).byte(),
            ..record::Record::default()
        };
        let (a, b) = (machine(2, 0, host_record), machine(2, 1, host_record));
        a.vars.received[1]
            .record
            .update(|r| r.set_bytes(&guest_record.to_bytes()));
        b.vars.received[0]
            .record
            .update(|r| r.set_bytes(&guest_record.to_bytes()));
        assert_eq!(host_seed(&a), host_seed(&b));
        for net in [&a, &b] {
            assert_eq!(host_setting(net), 3);
            assert!(host_ghost(net));
            assert_eq!(host_opponents(net), rules);
            assert_eq!(listed_count(net), 3);
        }
    }

    /// With no host listed, or a host's byte that names no settings, the race is the original's.
    #[test]
    fn a_race_without_a_hosts_settings_is_the_originals() {
        let _lock = crate::test_support::test_lock();
        let nobody = machine(2, 0, record::Record::default());
        assert!(!host_ghost(&nobody));
        assert_eq!(host_opponents(&nobody), Rules::default());
        let odd = machine(
            1,
            0,
            record::Record {
                state: State::HOST,
                opponents: 0xFF,
                ..record::Record::default()
            },
        );
        assert_eq!(host_opponents(&odd), Rules::default());
    }

    /// The host's button switches ghost mode in its own record and leaves the bots' count and
    /// the stage's direction as they are.
    #[test]
    fn the_ghost_button_changes_only_ghost_mode() {
        let _lock = crate::test_support::test_lock();
        let net = Box::new(Net::new());
        net.vars
            .own
            .update(|r| r.set_byte(record::DIRECTION, bots::with_setting(1, 6)));
        flip_own_ghost(&net);
        let on = net.vars.own.get().byte(record::DIRECTION);
        assert!(bots::ghost(on));
        assert_eq!((bots::setting(on), on & 1), (6, 1));
        flip_own_ghost(&net);
        assert!(!bots::ghost(net.vars.own.get().byte(record::DIRECTION)));
    }
}
