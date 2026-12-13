//! The debug window's teleport: the first player's car put on a checkpoint of the line, at rest,
//! facing along the line, between two steps of the race.
//!
//! The race does not count afterwards (no time, record figure or split times, as with the
//! computer at the wheel) and its replay is not saved by itself: the tape holds the inputs, not
//! the jump, so it would play back another race.

use crate::errors::Refused;
use crate::memory::plain_floats::FloatRowMut;
use crate::physics::step_inputs::StepInputs;
use crate::race::owner::Race;
use rc2k_core::drive::replay_frames::plays_inputs;
use rc2k_core::drive::teleport::{splits_passed_at, usable_checkpoint};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

/// The checkpoint asked for, until the race's next step of the first player's car takes it.
static PENDING: Mutex<Option<u32>> = Mutex::new(None);

/// A place asked for (x, y, z in metres, the heading in degrees), until the next step takes it.
static PENDING_AT: Mutex<Option<[f64; 4]>> = Mutex::new(None);

/// Whether a car was teleported in this race.
static TELEPORTED: AtomicBool = AtomicBool::new(false);

/// The first player's car, the one teleported.
const CAR: u32 = 0;

/// A new race: nothing asked for, nothing teleported.
pub fn new_race() {
    *PENDING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
    TELEPORTED.store(false, Ordering::Relaxed);
}

/// Asks for the first player's car to be put on checkpoint `checkpoint` at the next step.
#[cfg_attr(
    not(any(debug_ui, feature = "remote")),
    allow(dead_code, reason = "only the debug window and the test driver ask")
)]
pub fn request(checkpoint: u32) {
    *PENDING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(checkpoint);
}

/// Asks for the first player's car to be put at a place (metres, the heading in degrees as the
/// editor's car shows it), at rest, at the next step. For the test driver: the checkpoint teleport
/// cannot put a car off the line.
#[cfg_attr(
    not(feature = "remote"),
    allow(dead_code, reason = "only the test driver asks")
)]
pub fn request_at(place: [f64; 4]) {
    *PENDING_AT
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(place);
}

/// Whether a car was teleported in this race (its replay is not saved by itself).
pub fn teleported() -> bool {
    TELEPORTED.load(Ordering::Relaxed)
}

/// The asked-for teleport done, when the work car is the first player's. Nothing is done (and
/// the ask is dropped, with a note) while a replay plays or when the line holds no car.
pub fn apply(race: &Race) -> Result<(), Refused> {
    {
        let work = race.shared.work();
        if work.current_car != CAR || work.current_car >= race.shared.view().players {
            return Ok(());
        }
    }
    let at_place = PENDING_AT
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take();
    if let Some([x, y, z, degrees]) = at_place {
        if plays_inputs(race.course.replay_mode()) {
            crate::program_log::log("debug: no teleport while a replay plays");
            return Ok(());
        }
        let inputs = StepInputs::of(race).reset();
        let unit = f64::from(rc2k_core::stage_edit::image::UNIT);
        {
            let mut car = race.shared.car_mut();
            car.position
                .set_bits_at(0, (x * unit).round() as i32 as u32);
            car.position.set_bits_at(
                1,
                ((y * unit).round() as i32 as u32)
                    .wrapping_add(crate::physics::figures::GROUND_DROP),
            );
            car.position
                .set_bits_at(2, (z * unit).round() as i32 as u32);
            car.car_heading = (degrees.rem_euclid(360.0) / 360.0 * 4_294_967_296.0) as u64 as u32;
        }
        crate::race::car_starts::reset_car_motion(&inputs)?;
        crate::drive::pilot::note_uncounted(CAR, "teleported");
        TELEPORTED.store(true, Ordering::Relaxed);
        crate::program_log::log(&format!(
            "drive: car {CAR} put at {x:.2}, {y:.2}, {z:.2}, heading {degrees:.1}"
        ));
        return Ok(());
    }
    let Some(wanted) = PENDING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take()
    else {
        return Ok(());
    };
    let count = race.shared.vars().checkpoint_count;
    if plays_inputs(race.course.replay_mode()) {
        crate::program_log::log("debug: no teleport while a replay plays");
        return Ok(());
    }
    let Some(at) = usable_checkpoint(wanted, count) else {
        crate::program_log::log(&format!(
            "debug: no teleport: the line has {count} checkpoints"
        ));
        return Ok(());
    };
    crate::physics::reset_car_on_line::put_car_on_checkpoint(&StepInputs::of(race).reset(), at)?;
    // The splits the car's new place lies after, as if it had driven there: the split times and the
    // co-driver's calls (which follow the splits) carry on from it.
    let passed = splits_passed_at(crate::race::checkpoints_store::check_count_run_on(
        race.checkpoints(),
        at as usize,
    ));
    race.shared.car_mut().splits_passed = passed;
    crate::drive::pilot::note_uncounted(CAR, "teleported");
    if !TELEPORTED.swap(true, Ordering::Relaxed) {
        crate::program_log::log("drive: teleported: this race's replay is not saved by itself");
    }
    crate::program_log::log(&format!("drive: car {CAR} put on checkpoint {at}"));
    Ok(())
}
