//! Which machine drives the bots for the others in a network race: the host's until its car is
//! out, then the lowest-numbered player not done, so that the bots' copies keep one authority
//! until every human has finished or left (`rc2k_core::net::bots::authority`). Every machine
//! works the same answer out from the same facts: a car out of the race on its own copy, a
//! player who left, a record that says raced. The new authority's bots are its own copies, which
//! the messages so far have corrected, so the handover is a small step.

use crate::net::owner::Net;
use crate::race::owner::Race;
use rc2k_core::net::players::State;
use rc2k_core::race::cars::DriverKind;
use rc2k_core::race::outcome::RaceOutcome;

/// Whether this machine sends the bots' messages. Outside a live race (a replay of one) it is the
/// host, as it was.
pub fn is_mine(race: &Race, net: &Net) -> bool {
    if !crate::net::left::racing() {
        return net.vars.own.state().is_host();
    }
    let mine = authority(race, net) == Some(net.race_slot.player());
    if mine != WAS_MINE.swap(mine, std::sync::atomic::Ordering::Relaxed) {
        crate::program_log::log(if mine {
            "net: this machine now sends the bots' messages"
        } else {
            "net: this machine no longer sends the bots' messages"
        });
    }
    mine
}

/// Whether this machine last sent the bots' messages (for the log's lines at its changes).
static WAS_MINE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The car whose machine sends the bots' messages now, by this machine's facts.
fn authority(race: &Race, net: &Net) -> Option<u32> {
    let players = net.race_slot.players();
    rc2k_core::net::bots::authority(
        players,
        |n| {
            net.vars
                .player_block(n)
                .is_ok_and(|block| block.record.state().is_host())
        },
        |n| done(race, net, n),
    )
}

/// Whether the player with car `n` is done: out of the race on this machine's copy, left, or
/// its record says it has raced.
fn done(race: &Race, net: &Net, n: u32) -> bool {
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

/// The player whose bot message was last taken without being the host's.
static LAST_SENDER: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(u32::MAX);

/// Logs that the bots' messages now come from `player` (not the host), once for each change.
pub fn note_sender(player: u32) {
    if LAST_SENDER.swap(player, std::sync::atomic::Ordering::Relaxed) != player {
        crate::program_log::log(&format!(
            "net: the bots' messages now come from player {player}"
        ));
    }
}
