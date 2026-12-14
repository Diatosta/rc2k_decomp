//! Puts one message received from a player into that player's car block, logging the step and
//! the sender first. Players 8 and up are ignored.
//! - 'JGSM': the four input dwords.
//! - 'XGSM': nine extra dwords.
//! - 'PGSM': the position the car should be at, then the remaining dwords. After the car's first
//!   1000 steps, if the received position is 10 or more away from the car's, the car jumps there;
//!   otherwise the target is set to a 32nd of the way and 32 glide steps are armed for
//!   `net::follow_remote`.
//! - Anything else: nothing.

use crate::errors::BadInput;
use crate::logfile::log_int::log_int;
use crate::net::owner::Net;
use crate::net::send_inputs::fields;
use crate::physics::car_store::Car;
use crate::race::owner::Race;
use rc2k_core::net::message::Payload;
use rc2k_core::net::race::{self, Arrival, Kind, Limit};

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

/// Where a place received goes, to be glided to (`glide_target`).
pub fn wanted(car: &Car) -> &[f32; 3] {
    &car.glide_target
}

/// Where a place received goes, to write.
pub fn wanted_mut(car: &mut Car) -> &mut [f32; 3] {
    &mut car.glide_target
}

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
    for (n, (&(field, _), &value)) in table.iter().zip(&values).enumerate() {
        // The place received goes where the car is to be.
        if kind == Kind::Position && n < 3 {
            wanted_mut(&mut car)[n] = f32::from_bits(value);
        } else {
            field(&mut car).set_bits(value);
        }
    }
    if kind != Kind::Position {
        return Ok(());
    }
    let wanted_place = bits3(wanted(&car));
    let now = bits3(place(&car));
    let steps = car.step_clock;
    let arrival = race::arrival(wanted_place, now, steps, race::SNAP_FROM);
    crate::net::health::met_position(
        player,
        distance(wanted_place, now),
        matches!(arrival, Arrival::Jump),
    );
    match arrival {
        Arrival::Jump => {
            *place_mut(&mut car) = wanted_place.map(f32::from_bits);
            // The glide target now holds a place, not a step: a glide under way ends.
            car.glide_steps_left = 0;
        }
        Arrival::Glide(step) => {
            *wanted_mut(&mut car) = step.map(f32::from_bits);
            car.glide_steps_left = race::GLIDE;
        }
    }
    Ok(())
}

/// How far apart two places are, in the places' units (1/65536 of a metre).
fn distance(a: [u32; 3], b: [u32; 3]) -> f32 {
    let d = |k: usize| f64::from(a[k] as i32) - f64::from(b[k] as i32);
    (d(0) * d(0) + d(1) * d(1) + d(2) * d(2)).sqrt() as f32
}

/// The bits of a place's three floats.
fn bits3(place: &[f32; 3]) -> [u32; 3] {
    place.map(f32::to_bits)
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
        assert_eq!(
            offset_changed_by(|c| wanted_mut(c)[0] = f32::from_bits(1)),
            0xFC0
        );
        assert_eq!(offset_changed_by(|c| c.glide_steps_left = 1), 0xFCC);
        assert_eq!(offset_changed_by(|c| c.step_clock = 1), 8);
    }
}
