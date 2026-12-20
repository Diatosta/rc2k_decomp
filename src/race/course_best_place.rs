//! The arcade's best place on a course made of several stages (`rc2k_core::race::route_best_place`):
//! the place the player can climb to follows the joined stage the player is in, the level tables'
//! six steps spread over the course's stages.
//!
//! Set up with the arcade's cars (`race::set_up_mode_2_cars`) when the race is on a course a
//! program built and its timed places are known; read before the arcade moves its rivals
//! (`drive::start_cars_behind`), which writes the step of the stage the player is in to the race's
//! best place. A race on any other course has none, and nothing here changes it.

use crate::errors::BadInput;
use crate::race::owner::Race;
use crate::race::tables_store::Listed;
use rc2k_core::race::route_best_place::{stage_at, stage_starts, table_step};
use std::sync::{Mutex, MutexGuard};

/// The course's joined stages: where each begins and the best place it allows.
struct Steps {
    starts: Vec<u32>,
    best: Vec<u32>,
}

static STEPS: Mutex<Option<Steps>> = Mutex::new(None);

fn steps() -> MutexGuard<'static, Option<Steps>> {
    STEPS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The race being set up has no joined stages of its own (yet).
pub fn clear() {
    *steps() = None;
}

/// Sets up the best place of each joined stage of the race's course, and returns the first
/// stage's: `None` for a race on a course that is no built one or has no timed places.
pub fn set_up(race: &Race) -> Result<Option<u32>, BadInput> {
    clear();
    if !crate::race::program_course::is_active() {
        return Ok(None);
    }
    let Some(places) = crate::race::course_splits::places() else {
        return Ok(None);
    };
    let at: Vec<(u32, u32)> = places
        .places
        .iter()
        .map(|place| (place.checkpoint, place.stage))
        .collect();
    let starts = stage_starts(&at);
    let tables = race.shared.tables();
    let best = (0..starts.len())
        .map(|k| tables.dword_from(Listed::BestPlaceByStage, table_step(k, starts.len())))
        .collect::<Result<Vec<u32>, BadInput>>()?;
    drop(tables);
    crate::program_log::log(&format!(
        "race::course_best_place: {} joined stages starting at checkpoints {starts:?}, best places {best:?}",
        starts.len()
    ));
    let first = best.first().copied();
    *steps() = Some(Steps { starts, best });
    Ok(first)
}

/// The best place the player's car at `checkpoint` can climb to: its joined stage's. `None` for a
/// race with no joined stages.
pub fn best_place_at(checkpoint: u32) -> Option<u32> {
    let kept = steps();
    let steps = kept.as_ref()?;
    steps.best.get(stage_at(&steps.starts, checkpoint)).copied()
}
