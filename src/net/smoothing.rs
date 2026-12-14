//! The remote cars' smoothing in a network race: the table of each player's `smooth::Track`
//! (the message's age, the error correction) the game's thread feeds with the position messages
//! (`net::apply_message`) and takes a step of each step (`net::follow_remote`). The rules are
//! `rc2k_core::net::smooth`; this is the clock, the round trips, and the car's block.

use crate::physics::car_store::Car;
use rc2k_core::net::health::PLAYERS;
use rc2k_core::net::smooth::{Correction, Met, Shown, Snapshot, Track, turned_rows};
use std::sync::Mutex;
use std::sync::OnceLock;
use std::time::Instant;

static TRACKS: Mutex<Vec<Track>> = Mutex::new(Vec::new());
static START: OnceLock<Instant> = OnceLock::new();

/// Seconds since the first call.
fn now_s() -> f64 {
    START.get_or_init(Instant::now).elapsed().as_secs_f64()
}

fn with<R>(player: usize, f: impl FnOnce(&mut Track) -> R) -> Option<R> {
    let mut held = TRACKS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if held.len() < PLAYERS {
        held.resize_with(PLAYERS, Track::new);
    }
    held.get_mut(player).map(f)
}

/// A network race begins: nobody's stream is known.
pub fn begin() {
    TRACKS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clear();
}

/// The way's fixed delay to `player`'s machine: half the round trip as known (none known: 0,
/// so that only the jitter is made up for).
fn base_delay(player: usize) -> f64 {
    crate::net::health::with(|h| {
        h.players
            .get(player)
            .and_then(|p| p.trip)
            .map_or(0.0, |t| f64::from(t.average) / 2000.0)
    })
}

/// A position message of `player` arrived: what it came to, given the car as shown.
pub fn arrived(player: usize, snapshot: &Snapshot, shown: &Shown) -> Option<Met> {
    let base = base_delay(player);
    with(player, |t| t.arrived(now_s(), base, snapshot, shown))
}

/// One step of `player`'s correction, put into the car.
pub fn step(player: usize, car: &mut Car) {
    let Some(c) = with(player, Track::step) else {
        return;
    };
    apply(car, &c);
}

/// A correction put into a car: its place moved, its axes turned.
fn apply(car: &mut Car, c: &Correction) {
    for (k, d) in c.place.iter().enumerate() {
        let place = (car.position[k].to_bits() as i32).wrapping_add(*d);
        car.position[k] = f32::from_bits(place as u32);
    }
    if c.turn != [0.0; 3] {
        let m = &car.crash_matrix;
        let rows = std::array::from_fn(|r| std::array::from_fn(|k| f64::from(m[4 * r + k])));
        let turned = turned_rows(rows, c.turn);
        for (r, row) in turned.iter().enumerate() {
            for (k, v) in row.iter().enumerate() {
                car.crash_matrix[4 * r + k] = *v as f32;
            }
        }
    }
}
