//! The debug window's teleport: the first player's car put on a checkpoint of the line, at rest,
//! facing along the line, between two steps of the race.
//!
//! The race does not count afterwards (no time, record figure or split times, as with the
//! computer at the wheel) and its replay is not saved by itself: the tape holds the inputs, not
//! the jump, so it would play back another race.

use crate::errors::Refused;
use crate::physics::step_inputs::StepInputs;
use crate::race::owner::Race;
use rc2k_core::drive::replay_frames::plays_inputs;
use rc2k_core::drive::teleport::{splits_passed_at, usable_checkpoint};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

/// The checkpoint asked for, until the race's next step of the first player's car takes it.
static PENDING: Mutex<Option<u32>> = Mutex::new(None);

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
