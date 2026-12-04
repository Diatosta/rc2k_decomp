//! The rules of play on a course made of several stages (`rc2k_core::race::course_rules`): the
//! car's wear shared out over the stages (unless the rally's damage rule is `full`), the
//! stand-still rule counting in a row, and the tyres changing by themselves for each stage the car
//! enters (when the rally's tyre rule says so).
//!
//! Set up where the race's places are (after the sections' table and the course's places), and
//! let go at the next race's set-up. A race on any other course has no rules of its own: nothing
//! here changes it.

use crate::errors::Refused;
use crate::race::owner::Race;
use rc2k_core::mods::rally::Damage;
use rc2k_core::race::course_rules as rules;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard};

/// The bits of the divisor the wear is shared by, 0 where it is not shared.
static DIVISOR: AtomicU32 = AtomicU32::new(0);

/// Whether the stand-still rule counts in a row.
static IN_A_ROW: AtomicBool = AtomicBool::new(false);

/// The cars a race has.
const CARS: usize = 8;

struct Active {
    /// Whether the tyres change for each stage entered.
    tyres: bool,
    /// The stage each section of the course is driven on.
    section_stage: Vec<u32>,
    /// The section each car was last seen in.
    seen: [Option<usize>; CARS],
}

static ACTIVE: Mutex<Option<Active>> = Mutex::new(None);

fn active() -> MutexGuard<'static, Option<Active>> {
    ACTIVE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// What the race had of the rules is let go.
pub fn clear() {
    DIVISOR.store(0, Ordering::Release);
    IN_A_ROW.store(false, Ordering::Release);
    *active() = None;
}

/// The number the car's wear and damage gauges' steps are divided by (the stages of the course),
/// when they are.
pub fn wear_divisor() -> Option<f32> {
    match DIVISOR.load(Ordering::Acquire) {
        0 => None,
        bits => Some(f32::from_bits(bits)),
    }
}

/// Whether a car's steps standing still count in a row, not over the whole course.
pub fn stand_still_in_a_row() -> bool {
    IN_A_ROW.load(Ordering::Acquire)
}

/// The rules of the race being set up: nothing for a race on a course no program built, or one
/// whose program names no places.
pub fn set_up(_race: &Race) {
    clear();
    let (Some(chosen), Some(places)) = (
        crate::race::program_course::rules(),
        crate::race::course_splits::places(),
    ) else {
        return;
    };
    let stages = rules::stage_count(places.places.iter().map(|place| place.stage));
    let divisor = rules::wear_divisor(stages, chosen.damage == Damage::Full);
    DIVISOR.store(divisor.map_or(0, f32::to_bits), Ordering::Release);
    IN_A_ROW.store(rules::stand_still_in_a_row(stages), Ordering::Release);
    let section_stage = crate::race::sections::table().map_or_else(Vec::new, |table| {
        let at: Vec<(u32, u32)> = places
            .places
            .iter()
            .map(|place| (place.checkpoint, place.stage))
            .collect();
        rules::section_stages(&table, &at)
    });
    crate::program_log::log(&format!(
        "race::course_rules: {stages} stages, wear shared by {divisor:?}, stand-still in a row {}, tyres by stage {}",
        stages > 1,
        chosen.tyres
    ));
    *active() = Some(Active {
        tyres: chosen.tyres,
        section_stage,
        seen: [None; CARS],
    });
}

/// After a tick of the race: a player's car that has come into another section of the course than
/// it was last in has its tyres changed to the kind the game's automatic set-up has for the
/// stage the section is driven on, when the rally says so. Only the kind changes; the tyres' wear
/// is the car's and stays. The first section keeps the player's own choice.
pub fn after_tick(race: &Race) -> Result<(), Refused> {
    let Some(table) = crate::race::sections::table() else {
        return Ok(());
    };
    let seats = crate::race::race_cars::seats(race).min(CARS);
    for car in 0..seats {
        if !race.shared.work().has_car_block(car) {
            continue;
        }
        let checkpoint = race.shared.race_car(car)?.checkpoint;
        let here = table.section_at(checkpoint);
        let entered = {
            let mut kept = active();
            let Some(rules) = kept.as_mut().filter(|r| r.tyres) else {
                return Ok(());
            };
            let before = rules.seen[car].replace(here);
            (before.is_some() && before != Some(here))
                .then(|| rules.section_stage.get(here).copied())
                .flatten()
        };
        if let Some(stage) = entered {
            change_tyres(race, car, stage);
        }
    }
    Ok(())
}

/// Car `car`'s tyres for `stage`, entered.
fn change_tyres(race: &Race, car: usize, stage: u32) {
    let fitting = rules::tyre_for_stage(&race.course.league().auto_setups, stage);
    let mut blocks = race.car_blocks_mut();
    let Some(block) = blocks.cars.get_mut(car) else {
        return;
    };
    let tyre = rules::tyre_after_switch(true, block.tyre_kind, fitting);
    if tyre != block.tyre_kind {
        crate::program_log::log(&format!(
            "race::course_rules: stage {stage} entered: car {car}'s tyres {:?} -> {tyre:?} (wear {:?} kept)",
            block.tyre_kind, block.tyre_wears
        ));
        block.tyre_kind = tyre;
    }
}
