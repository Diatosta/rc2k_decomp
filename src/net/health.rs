//! The health of a network race: what each player's messages did (how many, how far apart,
//! how fast their machine answers, what was refused, how their positions were met), kept for
//! the debug window's Network tab and written to the log when it turns to trouble. The rules
//! are `rc2k_core::net::health`; this is the clock, the one table the receiving thread and the
//! game's thread both feed, and the log.

use crate::net::owner::Net;
use rc2k_core::net::health::{Counted, Health, PLAYERS, Trip};
use rc2k_core::net::message::Payload;
use rc2k_core::net::players::State;
use rc2k_core::net::race::{Kind, Limit};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

static HEALTH: Mutex<Option<Health>> = Mutex::new(None);
static START: OnceLock<Instant> = OnceLock::new();

/// Until when (ms on this clock) the debug window's switch holds the race messages back (0: not).
static SENDS_STOPPED_UNTIL: AtomicU64 = AtomicU64::new(0);

/// Milliseconds since the first call.
pub fn now_ms() -> u64 {
    START.get_or_init(Instant::now).elapsed().as_millis() as u64
}

/// The table, for what feeds it and what shows it; the lines it made go to the log after.
pub fn with<R>(f: impl FnOnce(&mut Health) -> R) -> R {
    let (result, lines) = {
        let mut held = HEALTH
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let health = held.get_or_insert_with(Health::default);
        let result = f(health);
        (result, health.take_lines())
    };
    for line in lines {
        crate::program_log::log(&line);
    }
    result
}

/// The kind a payload counts as.
pub fn counted(payload: &Payload) -> Counted {
    match payload {
        Payload::Fields {
            kind: Kind::Inputs, ..
        } => Counted::Inputs,
        Payload::Fields {
            kind: Kind::Position,
            ..
        } => Counted::Position,
        Payload::Fields {
            kind: Kind::Extra, ..
        } => Counted::Extra,
        Payload::Fields {
            kind: Kind::Damage, ..
        } => Counted::Damage,
        _ => Counted::Other,
    }
}

/// A network race begins.
pub fn begin(net: &Net) {
    SENDS_STOPPED_UNTIL.store(0, Ordering::Relaxed);
    crate::net::smoothing::begin();
    let (count, own) = (net.race_slot.players(), net.race_slot.player());
    with(|h| h.begin(now_ms(), count as usize, own as usize));
    crate::program_log::log(&format!(
        "net: race begins, {count} players, this machine is player {}",
        own + 1
    ));
}

/// The network race is over: what it counted, one line a player.
pub fn end() {
    let lines = with(|h| h.summary());
    for line in lines {
        crate::program_log::log(&line);
    }
}

/// A message of `bytes` bytes came from the player in `place` (the receiving thread).
pub fn received(place: u32, kind: Counted, bytes: usize) {
    with(|h| h.received(place as usize, kind, bytes, now_ms()));
}

/// This machine sent a message.
pub fn sent(kind: Counted) {
    with(|h| h.sent(kind));
}

/// A message of the player in `place` was refused as no car could hold it.
pub fn refused(place: u32, kind: Kind, field: usize, limit: Limit, value: u32) {
    with(|h| h.refused(place as usize, (kind, field, limit, value), now_ms()));
}

/// A position message of the player in `place` met the car `off` units from its place.
pub fn met_position(place: u32, off: f32, jumped: bool) {
    with(|h| h.met_position(place as usize, off, jumped, now_ms()));
}

/// The player in `place` left the race.
pub fn left(place: u32) {
    with(|h| h.left(place as usize, now_ms()));
}

/// The game's thread, each own step: the names and the round trips are brought up to date and
/// the checks run.
pub fn tick(net: &Net) {
    let now = now_ms();
    let transport = net.link.transport();
    let names_and_trips: Vec<(String, Option<Trip>)> = (0..PLAYERS as u32)
        .map(|n| {
            let Ok(block) = net.vars.player_block(n) else {
                return (String::new(), None);
            };
            let name = rc2k_core::strings::letters::text_of(
                block
                    .name
                    .text()
                    .split(|&b| b == 0)
                    .next()
                    .unwrap_or_default(),
            );
            let measured = |id| transport.as_ref().and_then(|t| t.round_trip_of(id));
            let mut trip = block.id.get().and_then(measured);
            // The host's own players have none, as the host measures the others': a joined
            // machine's own round trip is the one to the host.
            if trip.is_none()
                && block.id.get().is_some()
                && block.id.get() == transport.as_ref().and_then(|t| t.host_player())
            {
                trip = net.link.own_player().and_then(measured);
            }
            (name, trip.map(|(last, average)| Trip { average, last }))
        })
        .collect();
    // A player whose record says its race is done sends no more race messages.
    let done: Vec<bool> = (0..PLAYERS as u32)
        .map(|n| {
            net.vars
                .player_block(n)
                .is_ok_and(|block| block.record.state().has(State::RACED))
        })
        .collect();
    with(|h| {
        for (n, (name, trip)) in names_and_trips.iter().enumerate() {
            h.set_name(n, name);
            h.set_finished(n, done[n]);
            h.round_trip(n, *trip);
        }
        h.tick(now, true);
    });
}

/// Holds this machine's race messages back for `ms` (the debug window's switch, to look at what
/// the others make of a machine that goes quiet).
#[cfg(any(debug_ui, feature = "remote"))]
pub fn stop_sends_for(ms: u64) {
    SENDS_STOPPED_UNTIL.store(now_ms() + ms, Ordering::Relaxed);
    crate::program_log::log(&format!(
        "net: debug switch: race messages held back for {ms} ms"
    ));
}

/// Whether the switch holds the race messages back now.
pub fn sends_stopped() -> bool {
    now_ms() < SENDS_STOPPED_UNTIL.load(Ordering::Relaxed)
}

/// Whether the debug switch asked for the next race message with a limited field to carry a value
/// no car could hold.
#[cfg(any(debug_ui, feature = "remote"))]
static SEND_BAD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Asks for the next message that has a limited field to carry an impossible value there (the
/// Network tab's check of the refusals on the other machines).
#[cfg(feature = "remote")]
pub fn send_bad_next() {
    SEND_BAD.store(true, Ordering::Relaxed);
    crate::program_log::log("net: debug switch: the next race message carries an impossible value");
}

/// `payload` with its first limited field spoilt when the switch is set (once).
pub fn spoilt(payload: Payload) -> Payload {
    #[cfg(any(debug_ui, feature = "remote"))]
    if let Payload::Fields {
        kind,
        mut values,
        trailing,
    } = payload.clone()
        && let Some(n) = crate::net::send_inputs::fields(kind)
            .iter()
            .position(|&(_, limit)| limit != Limit::Free)
        && SEND_BAD.swap(false, Ordering::Relaxed)
    {
        values[n] = 0x7FC0_0000;
        crate::program_log::log(&format!(
            "net: debug switch: a {kind:?} message sent with field {n} spoilt"
        ));
        return Payload::Fields {
            kind,
            values,
            trailing,
        };
    }
    payload
}
