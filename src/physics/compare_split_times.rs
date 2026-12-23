//! Race mode 3: the car's time against the ten kept for this split (a replay's own table when it
//! has one). The place counts down from 11
//! for each faster time (11 or more becomes -1); the nearest gap behind (times 10, the largest
//! below 0) goes to one field with its name in another; the nearest ahead (times 10, the smallest)
//! negated goes to the next pair; `car_time` is the time; for car 0 or 1 the time is kept in the
//! results' data for the split.
//!
//! Refuses (before anything) a split past 27 (each kept table is 28 dwords).
use crate::errors::{BadInput, Refused};
use crate::physics::car_store::Car;
use crate::race::league_store::League;
use crate::race::state_store::RaceState;
use crate::race::work_store::RaceWork;
use rc2k_core::drive::replay_frames::plays_inputs;
use rc2k_core::physics::splits::{LAST_COMPARED_SPLIT, compare_known};

// Core: `rc2k_core::physics::splits::compare_split`.
pub fn compare_split_times(
    o: crate::owners::Owners<'static>,
    league: &mut League,
    work: &RaceWork,
    state: &RaceState,
    car: &mut Car,
) -> Result<(), Refused> {
    let course = crate::race::program_course::is_active();
    if car.splits_recorded > LAST_COMPARED_SPLIT && !course {
        return Err(BadInput("a split past 27").into());
    }
    // A replay compares against the table its race had; one written before it was kept, against
    // the table the game holds. A race compares a car with the drives of its own car class only;
    // a replay written before that compares with all ten, as its race did.
    let mut by_class = true;
    if plays_inputs(o.race.course.replay_mode()) {
        let kept = o
            .race
            .replay
            .v2()
            .lock()
            .ext
            .as_ref()
            .and_then(|e| e.league.clone());
        by_class = kept.as_ref().is_some_and(|k| k.by_class);
        if let Some(kept) = kept {
            league.names = kept.names;
            league.rows = kept.rows;
        }
    }
    let time = car.stage_time;
    league.car_time = time;
    // Splits 16 .. 27 read past the sixteen rows (a slip kept as is); the places of a program's
    // course are compared with the drives made for it, by place.
    let first = car.splits_recorded.wrapping_mul(10) as usize;
    let mut nations = league.names;
    let mut kept = [Some(0u32); 10];
    if course {
        let made =
            crate::race::course_splits::made_runs(|| crate::race::route_made_runs::made_runs(o))?;
        let ten =
            rc2k_core::race::route_reference::kept_at(made.iter(), car.splits_recorded as usize);
        for (k, one) in ten.iter().enumerate() {
            kept[k] = one.map(|kept| kept.time);
            nations[k] = one.map_or(u32::MAX, |kept| kept.nation);
        }
    } else {
        for (k, part) in kept.iter_mut().enumerate() {
            *part = Some(league.kept_time(first + k)?);
        }
    }
    if by_class && !course {
        let class_of = |car: u32| {
            crate::game_data::cars_store::description(
                &o.data.cars.table,
                crate::game_data::cars_store::car_handle(car as usize),
            )
            .ok()
            .map(|d| d.class)
        };
        let own = class_of(car.car_kind)
            .ok_or(BadInput("a racing car with no description of its class"))?;
        rc2k_core::physics::splits::keep_class(&mut kept, own, |k| class_of(league.names[k]));
        crate::program_log::log(&format!(
            "physics::compare_split_times: split {} at {time} against the class {own} drives {:?}",
            car.splits_recorded + 1,
            kept.iter().flatten().collect::<Vec<_>>()
        ));
    }
    let c = compare_known(time, &kept, |c| nations[c]);
    let f = c.figures;
    if course {
        crate::program_log::log(&format!(
            "race::course_splits: place {} at {time} against {} drives: place {}, {} behind, {} ahead",
            car.splits_recorded + 1,
            kept.iter().flatten().count(),
            f.place as i32,
            f.gap_behind as i32,
            f.gap_ahead as i32
        ));
    }
    for (k, v) in [
        f.place,
        f.gap_ahead,
        f.gap_behind,
        f.name_ahead,
        f.name_behind,
    ]
    .into_iter()
    .enumerate()
    {
        car.split_gaps[k] = v;
    }
    let current = work.current_car;
    // The players' cars (the first four); the computer's have no record.
    if current > 3 {
        return Ok(());
    }
    // From the record's data on, and no further than the record; a course's later places are in
    // the race's own record of the crossings.
    let mut data = state.data_mut();
    let result = data.result_mut(current as usize);
    if course && car.splits_recorded as usize >= result.split_times_in_data() {
        return Ok(());
    }
    result.set_split_time(car.splits_recorded as usize, time)?;
    Ok(())
}
