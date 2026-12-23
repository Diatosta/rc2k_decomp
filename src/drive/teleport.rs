//! The debug window's teleport: the first player's car (the own one in a network race) put on a
//! checkpoint of the line, or at a place, at rest, between two steps of the race.
//!
//! An ask waits for the car's last step before a replay frame (`rc2k_core::drive::teleport::
//! lands_on_step`, at most one second): the frame after it holds the car where it was put, and
//! the recording keeps where (`rc2k_core::race::replay_v2::TeleportRecord`), so the replay's
//! viewer puts the car there on the same step and plays the race that was driven. The race does
//! not count afterwards (no time, record figure or split times, as with the computer at the wheel).

use crate::errors::{BadInput, Refused};
use crate::memory::plain_floats::FloatRowMut;
use crate::physics::step_inputs::StepInputs;
use crate::race::owner::Race;
use rc2k_core::drive::replay_frames::{RECORDING, plays_inputs};
use rc2k_core::drive::teleport::{
    TeleportTo, is_usable_checkpoint, lands_on_step, place_units, splits_passed_at,
    usable_checkpoint,
};
use rc2k_core::race::replay_v2::TeleportRecord;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

/// The checkpoint asked for, until the step that takes it.
static PENDING: Mutex<Option<u32>> = Mutex::new(None);

/// A place asked for (x, y, z in metres, the heading in degrees), until the step that takes it.
static PENDING_AT: Mutex<Option<[f64; 4]>> = Mutex::new(None);

/// Whether a car was teleported in this race.
static TELEPORTED: AtomicBool = AtomicBool::new(false);

/// A new race: nothing asked for, nothing teleported.
pub fn new_race() {
    *PENDING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
    *PENDING_AT
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
    TELEPORTED.store(false, Ordering::Relaxed);
}

/// Asks for the car to be put on checkpoint `checkpoint` (at its last step before the next frame).
#[cfg_attr(
    not(any(debug_ui, feature = "remote")),
    allow(dead_code, reason = "only the debug window and the test driver ask")
)]
pub fn request(checkpoint: u32) {
    *PENDING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(checkpoint);
}

/// Asks for the car to be put at a place (metres, the heading in degrees as the editor's car shows
/// it), at rest (at its last step before the next frame). For the test driver: the checkpoint
/// teleport cannot put a car off the line.
#[cfg_attr(
    not(feature = "remote"),
    allow(dead_code, reason = "only the test driver asks")
)]
pub fn request_at(place: [f64; 4]) {
    *PENDING_AT
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(place);
}

/// Whether a car was teleported in this race (it does not count).
#[cfg_attr(
    not(debug_ui),
    allow(dead_code, reason = "only the debug window's Teleport tab asks")
)]
pub fn teleported() -> bool {
    TELEPORTED.load(Ordering::Relaxed)
}

/// The car a teleport puts: this machine's player's in a network race (the others' follow its
/// messages), else the first player's.
fn teleported_car(race: &Race, net: &crate::net::owner::Net) -> Option<u32> {
    if net.race_slot.is_on() {
        Some(net.race_slot.player())
    } else {
        (race.shared.view().players > 0).then_some(0)
    }
}

/// The work car's teleport for this step. While a replay plays: the replay's teleport of this car
/// on this step, when it has one (an ask is dropped, with a note). Else, on the car's last step
/// before a frame: the ask taken, the car put, and the teleport kept in the recording.
pub fn apply(race: &Race, net: &crate::net::owner::Net) -> Result<(), Refused> {
    let (car, clock) = (race.shared.work().current_car, race.shared.car().step_clock);
    if plays_inputs(race.course.replay_mode()) {
        drop_asks();
        return replay(race, car, clock);
    }
    if teleported_car(race, net) != Some(car) || !lands_on_step(clock) {
        return Ok(());
    }
    let Some(to) = take_ask(race) else {
        return Ok(());
    };
    put(race, to)?;
    crate::drive::pilot::note_uncounted(car, "teleported");
    TELEPORTED.store(true, Ordering::Relaxed);
    if race.course.replay_mode() == RECORDING
        && let Some(ext) = race.replay.v2().lock().ext.as_mut()
    {
        ext.teleports.push(TeleportRecord { clock, car, to });
    }
    crate::program_log::log(&match to {
        TeleportTo::Checkpoint(at) => {
            format!("drive: car {car} put on checkpoint {at} (step {clock})")
        }
        TeleportTo::Place([x, y, z, degrees]) => format!(
            "drive: car {car} put at {x:.2}, {y:.2}, {z:.2}, heading {degrees:.1} (step {clock})"
        ),
    });
    Ok(())
}

/// Asks dropped while a replay plays: the replay's cars go where it took them.
fn drop_asks() {
    let checkpoint = PENDING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take();
    let place = PENDING_AT
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take();
    if checkpoint.is_some() || place.is_some() {
        crate::program_log::log("debug: no teleport while a replay plays");
    }
}

/// The teleport asked for, taken: a place before a checkpoint; a checkpoint held to the line
/// (none, with a note, for a line too short to hold a car).
fn take_ask(race: &Race) -> Option<TeleportTo> {
    let place = PENDING_AT
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take();
    if let Some(place @ [x, y, z, heading]) = place {
        if place_units([x, y, z]).is_none() || !heading.is_finite() {
            crate::program_log::log(&format!(
                "debug: no teleport: {x}, {y}, {z}, heading {heading} is no place of a stage"
            ));
            return None;
        }
        return Some(TeleportTo::Place(place));
    }
    let wanted = PENDING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take()?;
    let count = race.shared.vars().checkpoint_count;
    let at = usable_checkpoint(wanted, count);
    if at.is_none() {
        crate::program_log::log(&format!(
            "debug: no teleport: the line has {count} checkpoints"
        ));
    }
    at.map(TeleportTo::Checkpoint)
}

/// The replay's teleport of car `car` on the step of clock `clock`, done (none in a replay
/// recorded before teleports were kept: its frames put the car).
fn replay(race: &Race, car: u32, clock: u32) -> Result<(), Refused> {
    if !lands_on_step(clock) {
        return Ok(());
    }
    let to = race.replay.v2().lock().ext.as_ref().and_then(|ext| {
        ext.teleports
            .iter()
            .find(|t| t.car == car && t.clock == clock)
            .map(|t| t.to)
    });
    let Some(to) = to else {
        return Ok(());
    };
    // The line is the one of the stage as it is now: a checkpoint it does not have (the stage was
    // changed, or the file damaged) is left out, and the frame after this step puts the car.
    let count = race.shared.vars().checkpoint_count;
    if let TeleportTo::Checkpoint(at) = to
        && !is_usable_checkpoint(at, count)
    {
        crate::program_log::log(&format!(
            "replay: a teleport of car {car} to checkpoint {at} left out: the line has {count}"
        ));
        return Ok(());
    }
    put(race, to)
}

/// The work car put at `to`, at rest.
fn put(race: &Race, to: TeleportTo) -> Result<(), Refused> {
    match to {
        TeleportTo::Place([x, y, z, degrees]) => {
            let inputs = StepInputs::of(race).reset();
            let [x, y, z] =
                place_units([x, y, z]).ok_or(BadInput("a teleport to no place of a stage"))?;
            {
                let mut car = race.shared.car_mut();
                car.position.set_bits_at(0, x as u32);
                car.position.set_bits_at(
                    1,
                    (y as u32).wrapping_add(crate::physics::figures::GROUND_DROP),
                );
                car.position.set_bits_at(2, z as u32);
                car.car_heading =
                    (degrees.rem_euclid(360.0) / 360.0 * 4_294_967_296.0) as u64 as u32;
            }
            crate::race::car_starts::reset_car_motion(&inputs)?;
        }
        TeleportTo::Checkpoint(at) => {
            crate::physics::reset_car_on_line::put_car_on_checkpoint(
                &StepInputs::of(race).reset(),
                at,
            )?;
            // The splits the car's new place lies after, as if it had driven there: the split
            // times and the co-driver's calls (which follow the splits) carry on from it.
            let passed = splits_passed_at(crate::race::checkpoints_store::check_count_run_on(
                race.checkpoints(),
                at as usize,
            ));
            race.shared.car_mut().splits_passed = passed;
        }
    }
    Ok(())
}
