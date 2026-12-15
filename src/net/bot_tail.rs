//! The host's race after its own car is out: while any human player is still racing, the host's
//! copies of the bots are the ones the others follow (`net::send_bot_turn`), so the race goes on
//! on the host, its own car held still, until every human has finished or left. The rule is
//! `rc2k_core::net::bots::host_keeps_bots`. Nothing outside a live network race with bots.

use crate::net::owner::Net;
use crate::race::owner::Race;
use rc2k_core::net::bots::host_keeps_bots;
use rc2k_core::net::players::State;
use rc2k_core::race::cars::DriverKind;
use rc2k_core::race::outcome::RaceOutcome;

/// Whether the live race goes on for the bots although this machine's car is out.
pub fn goes_on(race: &Race, net: &Net) -> bool {
    if !crate::net::left::racing() || !net.race_slot.is_on() {
        return false;
    }
    host_keeps_bots(
        net.vars.own.state().is_host(),
        net.race_slot.bots(),
        net.race_slot.players(),
        |n| human_done(race, net, n),
    )
}

/// Whether the human player with car `n` is done: out of the race on this machine's copy, left,
/// or its record says it has raced.
fn human_done(race: &Race, net: &Net, n: u32) -> bool {
    let blocks = race.car_blocks();
    let Some(car) = blocks.cars.get(n as usize) else {
        return true;
    };
    if car.stop_state != RaceOutcome::RACING || car.driver_kind == DriverKind::Empty {
        return true;
    }
    n != net.race_slot.player()
        && net.vars.player_block(n).is_ok_and(|block| {
            let state = block.record.state();
            state.has(State::LEFT_OUT) || (state.has(State::RACED) && !state.has(State::WAITING))
        })
}

/// Whether the own car, out, is held still for the bots' sake (`goes_on` while it is the car
/// being driven).
pub fn holds_own(race: &Race, net: &Net, car: u32) -> bool {
    net.race_slot.get().is_some_and(|n| n.player == car)
        && race
            .car_blocks()
            .cars
            .get(car as usize)
            .is_some_and(|c| c.stop_state != RaceOutcome::RACING)
        && goes_on(race, net)
}
