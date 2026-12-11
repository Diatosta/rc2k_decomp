//! What a race on a course made of several stages (one a course program built) keeps of the
//! places it times, beyond what a car can hold.
//!
//! A car holds sixteen split figures and ten kept times to compare with in each of sixteen rows,
//! and the game's tables past them hold 0x40 splits at most. A course a program builds may time
//! up to `programs::limits::MOST_PLACES`, so the race notes here, for each car, the stage time and
//! the figure of every place it crossed (the comparison, the course's own drives and the results
//! read them back), and gives the physics steps the highest split they may take.
//!
//! The record is emptied when a race is set up and kept after it, for the results that follow.

use crate::errors::{BadInput, Refused};
use crate::race::owner::Race;
use rc2k_core::race::route_reference::{Run, metres_along};
use rc2k_program::built::{TIMED_MARK, TimedPlace};
use std::sync::{Arc, Mutex, MutexGuard};

/// The cars a race has.
const CARS: usize = 8;

/// What a car crossed a place with: the stage time and the split's figure (the place in the field
/// in the arcade, the place among the rivals or the kept times otherwise).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Crossing {
    pub time: u32,
    pub figure: u32,
}

/// The places the engine times on the course, from the first (the start line) to the finish.
#[derive(Debug, PartialEq)]
pub struct Places {
    /// Each place with the stage it belongs to.
    pub places: Vec<TimedPlace>,
    /// The metres along the course of each place from the first.
    pub at: Vec<f64>,
}

static LEDGER: Mutex<[Vec<Crossing>; CARS]> = Mutex::new([const { Vec::new() }; CARS]);

/// The lengths in metres of the courses built so far, by `Chosen::course_key`: what the menus
/// say of a drive's length once it has been driven.
static LENGTHS: Mutex<Vec<(String, f64)>> = Mutex::new(Vec::new());

/// The length in metres the course asked for with `key` had when it was last built in this run.
pub fn built_length(key: &str) -> Option<f64> {
    LENGTHS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .iter()
        .find(|(kept, _)| kept == key)
        .map(|&(_, metres)| metres)
}

fn remember_length(key: String, metres: f64) {
    let mut kept = LENGTHS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    match kept.iter_mut().find(|(known, _)| *known == key) {
        Some(known) => known.1 = metres,
        None => kept.push((key, metres)),
    }
}

/// The course's places, set up with the race.
static PLACES: Mutex<Option<Arc<Places>>> = Mutex::new(None);

/// The places (their numbers) that bound the parts of the progress bar (`rc2k_core::race::route_bar`).
static BAR: Mutex<Option<Arc<Vec<usize>>>> = Mutex::new(None);

/// The metres along the course of each checkpoint number from the course's first place: the
/// engine's own distances are 32-bit and wrap on a course as long as a rally's.
static ALONG: Mutex<Option<Arc<Vec<f64>>>> = Mutex::new(None);

/// The drives made for the course's time trial (worked out when the first split is compared).
static MADE: Mutex<Option<Arc<Vec<Run>>>> = Mutex::new(None);

fn ledger() -> MutexGuard<'static, [Vec<Crossing>; CARS]> {
    LEDGER
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// A race is set up: nothing is crossed yet, and no places are known.
pub fn clear() {
    for car in ledger().iter_mut() {
        car.clear();
    }
    *PLACES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
    *MADE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
    *BAR.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
    *ALONG
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
}

/// How far along the course checkpoint `checkpoint` is, in metres from the first place (0 before
/// it and when the race has no places).
pub fn metres_at(checkpoint: u32) -> f64 {
    let along = ALONG
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    along
        .and_then(|a| a.get(checkpoint as usize).copied())
        .unwrap_or(0.0)
        .max(0.0)
}

/// The places that bound the progress bar's parts, when the course's places are known: the bar has
/// a part from each to the next.
pub fn bar_boundaries() -> Option<Arc<Vec<usize>>> {
    BAR.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
}

/// The lengths, in the course's own distances, of the progress bar's parts: from each place that
/// bounds a part to the next. None for a race whose course has no places.
pub fn bar_spans(race: &Race) -> Result<Option<Vec<u32>>, Refused> {
    let Some(bounds) = bar_boundaries() else {
        return Ok(None);
    };
    let list = race.physics.split_tables().checkpoints;
    let checkpoints = race.checkpoints();
    let distance = |place: usize| -> Result<u32, BadInput> {
        let checkpoint = list
            .get(place)
            .ok_or(BadInput("a bar part past the split list"))?;
        checkpoints
            .read(|tables| tables.distances.get(*checkpoint as usize).copied())
            .ok_or(BadInput("a bar part's checkpoint past the distances"))
    };
    let at = bounds
        .iter()
        .map(|&place| distance(place))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Some(
        at.windows(2).map(|w| w[1].wrapping_sub(w[0])).collect(),
    ))
}

/// The course's places, when the race has them.
pub fn places() -> Option<Arc<Places>> {
    PLACES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
}

/// The drives made for the course's time trial: `make` works them out the first time they are
/// asked for.
pub fn made_runs<E>(make: impl FnOnce() -> Result<Vec<Run>, E>) -> Result<Arc<Vec<Run>>, E> {
    let mut made = MADE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(runs) = made.as_ref() {
        return Ok(runs.clone());
    }
    let runs = Arc::new(make()?);
    *made = Some(runs.clone());
    Ok(runs)
}

/// Car `car` crossed place `split` (the split's number: the place after the start) at `time` with
/// `figure`. A split that is not the next one cuts the record back to it, as a race restarted
/// would.
pub fn record(car: usize, split: usize, time: u32, figure: u32) {
    let mut all = ledger();
    let Some(list) = all.get_mut(car) else {
        return;
    };
    list.truncate(split);
    list.push(Crossing { time, figure });
    drop(all);
    crate::program_log::log(&format!(
        "race::course_splits: car {car} crossed place {} at {time} (figure {})",
        split + 1,
        figure as i32
    ));
}

/// Everything car `car` crossed so far, in order (empty for a car there is not).
pub fn crossings(car: usize) -> Vec<Crossing> {
    ledger().get(car).cloned().unwrap_or_default()
}

/// The highest split a race may take: a stage's own tables hold 0x40; a course a program builds
/// has the engine's list, whose last place is the finish.
pub fn last_split() -> u32 {
    if crate::race::program_course::is_active() {
        rc2k_core::programs::limits::MOST_PLACES as u32 - 2
    } else {
        rc2k_core::physics::progress::LAST_SPLIT
    }
}

/// The metres along the course of each checkpoint, and of the engine's `count + 1` timed places
/// (the checkpoints `list` names), from the first place.
fn engine_metres(
    race: &Race,
    list: [u32; 257],
    count: usize,
) -> Result<(Vec<f64>, Vec<f64>), Refused> {
    let last = race.shared.vars().last_checkpoint;
    let unit = f64::from(race.course.numbers.k65536.get());
    let along = metres_along(
        last,
        list[0],
        |n| crate::race::checkpoints_store::distance_run_on(race.checkpoints(), n as usize),
        unit,
    );
    let at = list[..=count]
        .iter()
        .map(|&checkpoint| {
            along
                .get(checkpoint as usize)
                .copied()
                .ok_or(BadInput("a place past the course's checkpoints"))
        })
        .collect::<Result<Vec<f64>, _>>()?;
    Ok((along, at))
}

/// The metres along the stage of the engine's timed places, from the start line to the finish
/// line: what a stage's legs are measured from.
pub fn timed_places_metres(race: &Race) -> Result<Vec<f64>, Refused> {
    let (list, count) = {
        let tables = race.physics.split_tables();
        (tables.checkpoints, tables.split_colour_count as usize)
    };
    Ok(engine_metres(race, list, count)?.1)
}

/// Sets up the course's places once the engine has listed them: the record emptied, the places the
/// program built with where each lies along the course. Refused: the engine's places are not the
/// course's (the engine lists the flagged checkpoints it finds, the program's list is what it
/// meant).
pub fn set_up(race: &Race) -> Result<(), Refused> {
    clear();
    let Some(built) = crate::race::program_course::built() else {
        return Ok(());
    };
    // The start mark is no place the engine times (it lists the checkpoints after the first).
    let timed: Vec<TimedPlace> = built
        .result
        .parts
        .timed
        .iter()
        .copied()
        .filter(|place| place.role != TIMED_MARK)
        .collect();
    if timed.is_empty() {
        return Ok(());
    }
    let (list, count) = {
        let tables = race.physics.split_tables();
        (tables.checkpoints, tables.split_colour_count as usize)
    };
    if timed.len() != count + 1 {
        crate::program_log::log(&format!(
            "race::course_splits: the engine times {} places, the course has {}",
            count + 1,
            timed.len()
        ));
        return Err(BadInput("the engine's places are not the course's").into());
    }
    let (along, at) = engine_metres(race, list, count)?;
    if at.windows(2).any(|w| w[1] < w[0]) {
        return Err(BadInput("the course's places are not in order").into());
    }
    crate::program_log::log(&format!(
        "race::course_splits: {} timed places over {:.0} m",
        count + 1,
        at.last().copied().unwrap_or(0.0)
    ));
    if let (Some(key), Some(&end)) = (crate::race::program_course::chosen_key(), at.last()) {
        remember_length(key, end);
    }
    let roles: Vec<u8> = timed.iter().map(|place| place.role).collect();
    *BAR.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) =
        Some(Arc::new(rc2k_core::race::route_bar::boundaries(
            &roles,
            rc2k_core::race::panel::MOST_OVERLAY_PARTS as usize,
        )));
    *ALONG
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(Arc::new(along));
    *PLACES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) =
        Some(Arc::new(Places { places: timed, at }));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The tests share the record: one test at a time.
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

    #[test]
    fn crossings_are_kept_in_order_and_a_restart_cuts_them_back() {
        let _one = ONE_AT_A_TIME
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        clear();
        record(2, 0, 100, 3);
        record(2, 1, 250, 2);
        record(2, 2, 400, 2);
        assert_eq!(crossings(2).len(), 3);
        assert_eq!(
            crossings(2)[1],
            Crossing {
                time: 250,
                figure: 2
            }
        );
        record(2, 1, 260, 1);
        assert_eq!(crossings(2).len(), 2);
        assert!(crossings(0).is_empty());
        clear();
        assert!(crossings(2).is_empty());
        record(CARS, 0, 1, 1);
    }

    #[test]
    fn a_stage_keeps_the_games_split_limit() {
        assert_eq!(last_split(), 0x3F);
    }
}
