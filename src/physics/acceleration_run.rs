//! Measures the car's acceleration for its figures: from standing (the drive speeds 0, gear 1, the
//! engine 0, `gearbox_kind` 1), 5000 steps of the engine and gearbox alone (the car's speed is the
//! drive speed; `physics::count_down_timers`, `physics::gearbox_step`, `physics::engine_torque`,
//! the drive force `engine_force` x `drive_torque_figure` / the gear's ratio / `k10000` into
//! `drive_torque`, `physics::drive_torque_share`, the drag and the drive force
//! step the drive speeds, `physics::revs_from_wheels`); the steps at which the speed first reaches
//! `test_limits` and `LightsAndGear.gear.test_limits[1]` go into `test_marks` and
//! `LightsAndGear.gear.test_marks[1]`; every twentieth step the speed x `two_and_a_quarter` and the
//! gear go into `test_speeds[k]`, `test_gears[k]`; at the end the speed x `two_and_a_quarter` goes
//! into `LightsAndGear.gear.test_marks[2]` and the two steps / `hundred` (times) back into theirs.
//!
//! Refuses a gear outside -1 ..= 7 (past `gear_ratios`) and what its calls refuse; everything
//! written is put back.

use crate::errors::{BadInput, Refused};
use crate::math::cell_x87::PlainX87;
use crate::math::x87_float::int;
use crate::memory::plain_floats::FloatRowMut;
use crate::physics::car_store::Car;
use crate::physics::flow::c0;
use crate::physics::gear_store::GearFigures;
use crate::physics::tables_store::PhysicsTables;
use crate::race::numbers_store::Numbers;
use crate::race::owner_course::Course;
use crate::race::owner_shared::RaceShared;
use rc2k_core::physics::gearbox::GearboxKind;

pub const STEPS: u32 = 0x1388;

/// One step.
fn step(course: &Course, shared: &RaceShared, figures: &GearFigures) -> Result<(), Refused> {
    let speed = crate::math::x87::loaded(shared.car().drive_speed_a);
    shared.car_mut().local_velocity.set_at(2, speed);
    crate::physics::count_down_timers::count_down_timers(&mut shared.car_mut(), &shared.vars());
    crate::physics::gearbox_step::gearbox_step(&course.numbers, shared, figures)?;
    crate::physics::engine_torque::engine_torque(course, shared);
    let gear = shared.car().gear;
    if !(-1..=7).contains(&gear) {
        return Err(BadInput("a gear outside g_gearRatios (-1 ..= 7)").into());
    }
    {
        let mut tables = shared.physics_tables_mut();
        let ratio = tables.gear_ratios[gear.wrapping_add(1) as usize];
        drive_torque_from_force(&mut tables, figures, &course.numbers, ratio);
    }
    crate::physics::drive_torque_share::drive_torque_share(
        &shared.car(),
        &mut shared.physics_tables_mut(),
        &course.numbers,
    );
    step_drive_speeds(
        &mut shared.car_mut(),
        &shared.physics_tables(),
        &course.numbers,
    );
    {
        crate::physics::revs_from_wheels::revs_from_wheels(
            &mut shared.car_mut(),
            &shared.physics_tables(),
            &course.numbers,
        )
    }?;
    Ok(())
}

fn steps(course: &Course, shared: &RaceShared, figures: &mut GearFigures) -> Result<(), Refused> {
    figures.test_marks = [0; 3];
    shared.car_mut().drive_speed_a = 0.0;
    shared.car_mut().drive_speed_b = 0.0;
    shared.car_mut().engine_speed = 0.0;
    shared.car_mut().gear = 1;
    shared.car_mut().gearbox_kind = GearboxKind::SemiAutomatic;
    for n in 0..STEPS {
        step(course, shared, figures)?;
        if figures.test_marks[0] == 0 && !c0(shared.car().drive_speed_a, figures.test_limits[0]) {
            figures.test_marks[0] = n;
        }
        if figures.test_marks[1] == 0 && !c0(shared.car().drive_speed_a, figures.test_limits[1]) {
            figures.test_marks[1] = n;
        }
        if n % 20 == 0 {
            let slot = (n / 20) as usize;
            figures.test_speeds[slot] =
                crate::math::x87::mul(shared.car().drive_speed_a, course.numbers.two_and_a_quarter);
            figures.test_gears[slot] = shared.car().gear;
        }
    }
    set_test_marks(&shared.car(), figures, &course.numbers);
    Ok(())
}

pub fn acceleration_run(
    course: &Course,
    shared: &RaceShared,
    figures: &mut GearFigures,
) -> Result<(), Refused> {
    steps(course, shared, figures)
}

// ---- the x87 arithmetic ----

/// `drive_torque`: the engine force x `drive_torque_figure`, over `r`, over `k10000`.
fn drive_torque_from_force(
    tables: &mut PhysicsTables,
    figures: &GearFigures,
    numbers: &Numbers,
    r: f32,
) {
    let torque =
        tables.engine_force.ld() * figures.drive_torque_figure.ld() / r.ld() / numbers.k10000.ld();
    tables.drive_torque.st(torque);
}

/// Both drive speeds stepped by the drive torque less the drag (the air drag x the speed
/// squared over `k10000`, plus the rolling drag); the drag, negated, is returned.
fn step_drive_speeds(
    car: &mut Car,
    tables: &PhysicsTables,
    numbers: &Numbers,
) -> crate::math::x87_float::X {
    let speed = car.drive_speed_a.ld();
    let drag =
        -(speed * speed * numbers.air_drag.ld() / numbers.k10000.ld() + numbers.rolling_drag.ld());
    let stepped =
        (drag + tables.drive_torque.ld()) * numbers.step_time.ld() + car.drive_speed_a.ld();
    car.drive_speed_a.st(stepped);
    car.drive_speed_b.st(stepped);
    drag
}

/// The test marks: the third from the drive speed x `two_and_a_quarter`, the first two (whole
/// numbers) over `hundred`.
fn set_test_marks(car: &Car, figures: &mut GearFigures, numbers: &Numbers) {
    let third = car.drive_speed_a.ld() * numbers.two_and_a_quarter.ld();
    figures.test_marks[2].st(third);
    for mark in &mut figures.test_marks[..2] {
        let over_hundred = int(crate::physics::flow::whole(mark)) / numbers.hundred.ld();
        mark.st(over_hundred);
    }
}

#[cfg(test)]
mod tests;
