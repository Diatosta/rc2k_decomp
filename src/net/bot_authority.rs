//! Which machine drives the bots for the others in a network race: the host's until its car is
//! out, then the lowest-numbered player not done, so that the bots' copies keep one authority
//! until every human has finished or left (`rc2k_core::net::bots::authority`). Every machine
//! works the same answer out from the same facts: a car out of the race on its own copy, a
//! player who left, a record that says raced. The new authority's bots are its own copies, which
//! the messages so far have corrected, so the handover is a small step.

use crate::errors::Refused;
use crate::net::owner::Net;
use crate::race::owner::Race;
use rc2k_core::net::bots::{HANDOVER_GRACE_MS, applies_bot_message};
use rc2k_core::net::players::State;
use rc2k_core::race::cars::DriverKind;
use rc2k_core::race::outcome::RaceOutcome;
use std::sync::Mutex;
use std::time::{Duration, Instant};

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

/// A bot message heard and not yet judged: the game thread knows the authority, the receiving
/// thread does not.
struct Staged {
    car: u8,
    sender: u32,
    sequence: u8,
    time: u32,
    bytes: Vec<u8>,
}

/// The most messages kept waiting for the game thread (the oldest go first).
const MOST_STAGED: usize = 64;

static STAGED: Mutex<Vec<Staged>> = Mutex::new(Vec::new());

/// What the game thread has seen of the authority.
struct Track {
    current: Option<u32>,
    previous: Option<u32>,
    changed_at: Option<Instant>,
    /// Whether a refused message has been logged.
    told: bool,
    /// The player whose bot message was last applied without being the host's.
    last_sender: Option<u32>,
}

static TRACK: Mutex<Track> = Mutex::new(Track {
    current: None,
    previous: None,
    changed_at: None,
    told: false,
    last_sender: None,
});

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// A race begins: nothing is waiting and no authority has been seen.
pub fn reset() {
    lock(&STAGED).clear();
    let mut track = lock(&TRACK);
    *track = Track {
        current: None,
        previous: None,
        changed_at: None,
        told: false,
        last_sender: None,
    };
}

/// The receiving thread: a bot message from player `sender` waits for the game thread.
pub fn stage(car: u8, sender: u32, sequence: u8, time: u32, bytes: Vec<u8>) {
    let mut staged = lock(&STAGED);
    if staged.len() == MOST_STAGED {
        staged.remove(0);
    }
    staged.push(Staged {
        car,
        sender,
        sequence,
        time,
        bytes,
    });
}

/// The game thread: the waiting bot messages go to their cars' inboxes when their sender is the
/// authority (or, for a moment after a handover, the previous one); the others are dropped, the
/// first with a line in the log.
pub fn apply_staged(race: &Race, net: &Net) -> Result<(), Refused> {
    let waiting = std::mem::take(&mut *lock(&STAGED));
    if waiting.is_empty() {
        return Ok(());
    }
    let current = authority(race, net);
    let (previous, in_grace) = {
        let mut track = lock(&TRACK);
        if current != track.current {
            track.previous = track.current;
            track.current = current;
            track.changed_at = Some(Instant::now());
        }
        let in_grace = track
            .changed_at
            .is_some_and(|at| at.elapsed() < Duration::from_millis(u64::from(HANDOVER_GRACE_MS)));
        (track.previous, in_grace)
    };
    for message in waiting {
        if !applies_bot_message(message.sender, current, previous, in_grace) {
            let mut track = lock(&TRACK);
            if !std::mem::replace(&mut track.told, true) {
                crate::program_log::log(&format!(
                    "net: a bot message from player {} is dropped: not the bots' authority \
                     (that is {current:?})",
                    message.sender
                ));
            }
            continue;
        }
        crate::net::bots::note_sequence(message.sequence);
        if !net
            .vars
            .player_block(message.sender)
            .is_ok_and(|block| block.record.state().is_host())
        {
            note_sender(message.sender);
        }
        crate::net::store_received::store_received(
            message.sequence,
            crate::net::store::inbox_of(&mut net.lock_received(), u32::from(message.car))?,
            message.time,
            &message.bytes,
        )?;
    }
    Ok(())
}

/// Logs that the bots' messages now come from `player` (not the host), once for each change.
fn note_sender(player: u32) {
    let mut track = lock(&TRACK);
    if track.last_sender.replace(player) != Some(player) {
        crate::program_log::log(&format!(
            "net: the bots' messages now come from player {player}"
        ));
    }
}
