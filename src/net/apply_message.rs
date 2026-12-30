//! Puts one message received from a player into that player's car block, logging the step and
//! the sender first. Players 8 and up are ignored.
//! - 'JGSM': the four input dwords.
//! - 'XGSM': nine extra dwords.
//! - 'DGSM': the wear and damage as its own machine has them, over what this copy added up. The sums
//!   of the gauges, the failures and the smoke follow at the car's next step.
//! - 'PGSM': the position the car should be at, its axes, its motion, then the remaining dwords.
//!   The place and the axes go through `net::smoothing`: carried forward by the message's age, and
//!   after the car's first 1000 steps, if they are 10 or more away from the car's, the car jumps
//!   there; otherwise `net::follow_remote` corrects the shown car toward them a step at a time.
//! - Anything else: nothing.

use crate::errors::BadInput;
use crate::logfile::log_int::log_int;
use crate::net::owner::Net;
use crate::net::send_inputs::fields;
use crate::physics::car_store::Car;
use crate::race::owner::Race;
use rc2k_core::net::message::Payload;
use rc2k_core::net::race::{self, Kind, Limit};
use rc2k_core::net::smooth::{Shown, Snapshot};

/// The log text before the sender's number.
const TEXT: &std::ffi::CStr = c"rcvd fm plyr";

/// A car's place (`position`).
pub fn place(car: &Car) -> &[f32; 3] {
    &car.position
}

/// A car's place, to write.
pub fn place_mut(car: &mut Car) -> &mut [f32; 3] {
    &mut car.position
}

/// The position message's fields: the place, the matrix's twelve (rows of four), the velocity
/// in the world, the velocity in the car's frame, the spin.
const PLACE: usize = 0;
const MATRIX: usize = 3;
const VELOCITY: usize = 15;
const VELOCITY_LAST: usize = VELOCITY + 2;
const SPIN: usize = 21;

/// How many refusals are told one by one before they are only counted.
const TOLD_EACH: u32 = 5;
/// How often the count of the refusals after those is told.
const COUNT_EVERY: std::time::Duration = std::time::Duration::from_secs(10);

/// What the refusals so far have told: how many, and when the count was last told.
struct Refusals {
    total: u32,
    untold: u32,
    last_count: Option<std::time::Instant>,
}

/// A message no car could send: the first few told in the log with the field, its value and
/// its limit, then the count every ten seconds.
fn note_unbelievable(player: u32, kind: Kind, field: usize, limit: Limit, value: u32) {
    static REFUSALS: std::sync::Mutex<Refusals> = std::sync::Mutex::new(Refusals {
        total: 0,
        untold: 0,
        last_count: None,
    });
    let Ok(mut r) = REFUSALS.lock() else { return };
    r.total += 1;
    if r.total <= TOLD_EACH {
        crate::program_log::log(&format!(
            "net: player {player}'s {kind:?} message has values no car could hold: field {field} \
             is {value:#010x} ({}), past the {limit:?} limit: not applied",
            f32::from_bits(value)
        ));
        return;
    }
    r.untold += 1;
    let now = std::time::Instant::now();
    if r.last_count
        .is_none_or(|t| now.duration_since(t) >= COUNT_EVERY)
    {
        crate::program_log::log(&format!(
            "net: {} more messages not applied for values no car could hold ({} in all; the last \
             from player {player}, {kind:?} field {field})",
            r.untold, r.total
        ));
        r.untold = 0;
        r.last_count = Some(now);
    }
}

pub fn apply_message(race: &Race, net: &Net, player: u32, message: &[u8]) -> Result<(), BadInput> {
    log_int(net.race_slot.player() as i32, false, 1);
    log_int(race.shared.view().local_car as i32, false, 1);
    log_int(
        *message.first().ok_or(BadInput("a received message"))? as i32,
        false,
        1,
    );
    crate::logfile::log_write::log_nul(&TEXT, false, 1);
    log_int(player as i32, true, 1);
    if player >= 8 {
        return Ok(());
    }
    // The block is looked up after the message is read and believed: a null one refuses at the
    // first write.
    let (kind, values) = match Payload::parse(message) {
        Payload::Fields { kind, values, .. } => (kind, values),
        Payload::Unknown(_) => return Ok(()),
        Payload::Truncated(_) => return Err(BadInput("a received message")),
    };
    let table = fields(kind);
    if let Some((field, limit, value)) =
        race::first_refused(table.iter().map(|&(_, limit)| limit), &values)
    {
        note_unbelievable(player, kind, field, limit, value);
        crate::net::health::refused(player, kind, field, limit, value);
        return Ok(());
    }
    let mut car = race.shared.race_car_mut(player as usize)?;
    if kind != Kind::Position {
        for (&(field, _), &value) in table.iter().zip(&values) {
            field(&mut car).set_bits(value);
        }
        return Ok(());
    }
    // The place and the car's axes are not put into the car: they go through the smoothing, which
    // carries them forward by the message's age and corrects the shown car toward them.
    let float = |n: usize| f32::from_bits(values[n]);
    let snapshot = Snapshot {
        place: std::array::from_fn(|k| values[PLACE + k] as i32),
        velocity: std::array::from_fn(|k| float(VELOCITY + k)),
        spin: std::array::from_fn(|k| float(SPIN + k)),
        rows: std::array::from_fn(|r| std::array::from_fn(|k| float(MATRIX + 4 * r + k))),
    };
    let shown = Shown {
        place: place(&car).map(|v| v.to_bits() as i32),
        rows: std::array::from_fn(|r| std::array::from_fn(|k| car.crash_matrix[4 * r + k])),
        steps: car.step_clock,
    };
    let met = crate::net::smoothing::arrived(player as usize, &snapshot, &shown)
        .ok_or(BadInput("a received message"))?;
    crate::net::health::met_position(player, met.off as f32, met.jump);
    for (n, (&(field, _), &value)) in table.iter().zip(&values).enumerate() {
        let in_matrix = (MATRIX..MATRIX + 12).contains(&n) && (n - MATRIX) % 4 != 3;
        if (PLACE..PLACE + 3).contains(&n) || in_matrix {
            continue;
        }
        let value = match n {
            VELOCITY..=VELOCITY_LAST => met.velocity[n - VELOCITY].to_bits(),
            _ => value,
        };
        field(&mut car).set_bits(value);
    }
    if met.jump {
        *place_mut(&mut car) = met.place.map(|v| f32::from_bits(v as u32));
    }
    if met.snap_rows {
        for (r, row) in met.rows.iter().enumerate() {
            car.crash_matrix[4 * r..4 * r + 3].copy_from_slice(row);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The places sit where the core's constants put them in the car's block.
    #[test]
    fn the_places_sit_where_the_offsets_were() {
        use crate::physics::car_offsets_1999::offset_changed_by;
        assert_eq!(
            offset_changed_by(|c| place_mut(c)[0] = f32::from_bits(1)),
            0x134
        );
        assert_eq!(offset_changed_by(|c| c.step_clock = 1), 8);
    }
}
