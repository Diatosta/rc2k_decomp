//! The work car's handling figures from its kind's record (kind at most 0x21; records of 0xB0
//! bytes, the first named "00 renault maxi megane"): the drive kind; four whole figures as floats
//! into `figures` (each at least 8.0) and the engine's top (at least `thousand`); the shift points
//! `LightsAndGear.gear.shift_up_point` .. `shift_ratio_figure`; `drive_torque_figure`; `rev_limit`;
//! the torque curve (nine dwords) at `spec_torque`; the gear count (3 ..= 7) and nine more words;
//! three whole figures x 65536 / `thousand`, rounded, into `spec_ints` (for kinds below 0x17 from
//! `spec_default_bc0` instead); `spec_grip` from `spec_default_ba0` and two more defaults (the
//! record's first written, then these); two floats x `gravity`; `scratch`, `downforce_spec`; and by
//! the drive kind `idle_engine_speed` and it + 100 into `stall_engine_speed`.
//!
//! The x87 runs are plain Rust over `X` (`math/x87_float.rs`); the compares and the integer steps
//! are Rust.
//!
//! Refuses (before anything) a drive kind past 3 (`rev_limits` holds two floats; kinds 0 ..= 2 are
//! read, kind 2 into `camera_drop`).

use crate::errors::Refused;
use crate::math::cell_x87::PlainX87;
use crate::math::x87;
use crate::math::x87_float::to_int;
use crate::math::x87_float::{int, ld};
use crate::physics::car_store::Car;
use crate::physics::figures::{SPEC_DEFAULT_BA0, SPEC_DEFAULT_BA8};
use crate::physics::gear_store::GearFigures;
use crate::physics::tables_store::PhysicsTables;
use crate::race::car_specs_store::CarSpec;
use crate::race::car_specs_store::CarSpecs;
use crate::race::numbers_store::Numbers;
use crate::race::owner_course::Course;
use rc2k_core::physics::car_specs::{OWN_FIGURES_FROM, check_drive, gear_count, record_of};
use std::cmp::Ordering;

/// `a` is below `b`, or one of them is not a number.
fn below(a: f32, b: f32) -> bool {
    !matches!(a.partial_cmp(&b), Some(Ordering::Greater | Ordering::Equal))
}

/// The record of the work car's kind (`record_of` holds it to the last).
fn record<'a>(car_specs: &'a CarSpecs, car: &Car) -> &'a CarSpec {
    &car_specs.cars[record_of(car.car_kind, car_specs.cars.len())]
}

/// The whole-number steps both versions share, after the floats: the torque curve, the
/// gear count (held), the words copied.
fn words(tables: &mut PhysicsTables, spec: &CarSpec) {
    for (to, from) in tables.spec_torque.iter_mut().zip(&spec.torque_curve) {
        *to = *from;
    }
    tables.ride_height_handling_scale = spec.ride_height_handling_scale;
    tables.gear_count = gear_count(spec.gear_count);
    tables.spec_surface[0] = spec.surface[0];
    tables.spec_surface[1] = spec.surface[1];
    tables.grip_scale = spec.grip_scale;
    tables.side_grip_scale = spec.side_grip_scale;
    tables.spec_surface[2] = spec.surface[2];
}

/// The exact version, for `physics::car_physics_step` and `physics::acceleration_figures`.
pub fn load_car_specs(
    car_specs: &CarSpecs,
    course: &Course,
    physics_tables: &mut PhysicsTables,
    car: &mut Car,
    gear_figures: &mut GearFigures,
) -> Result<(), Refused> {
    // The constants a model below `OWN_FIGURES_FROM` takes are its own: a new car takes its
    // model's.
    let kind = crate::race::active_cars::model_of(car.car_kind);
    let spec = record(car_specs, car);
    let drive = check_drive(spec.drive_kind)?;
    car.drive_kind = drive;
    load_figures_and_shift_points(car, physics_tables, &course.numbers, gear_figures, spec);
    if below(car.engine_speed_limit, course.numbers.thousand.get()) {
        car.engine_speed_limit = x87::loaded(course.numbers.thousand);
    }
    for figure in &mut gear_figures.figures {
        if below(*figure, course.numbers.eight.get()) {
            *figure = x87::loaded(course.numbers.eight);
        }
    }
    words(physics_tables, spec);
    scale_record_ratios(physics_tables, &course.numbers, spec);
    if kind < OWN_FIGURES_FROM {
        scale_default_ratios(physics_tables, &course.numbers);
    }
    physics_tables.spec_grip = SPEC_DEFAULT_BA0;
    physics_tables.spec_wheel = SPEC_DEFAULT_BA8;
    scale_record_grips(physics_tables, spec);
    physics_tables.downforce_spec = spec.downforce;
    set_rev_limits(physics_tables, &course.numbers, drive as usize);
    Ok(())
}

// ---- the x87 arithmetic ----

/// The gear figures, the engine's speed limit, the shift points and the rev limits from the car's
/// spec: the four whole-number figures as floats, the shift-up point (and its ratio figure), the
/// two shift-down points (a tenth above their spec figures), the drive torque figure (the over-top
/// figure x `rev_limit_scale` over the speed limit) and `rev_limit` (the speed limit x
/// `rev_top_scale`).
fn load_figures_and_shift_points(
    car: &mut Car,
    tables: &mut PhysicsTables,
    numbers: &Numbers,
    gear_figures: &mut GearFigures,
    s: &CarSpec,
) {
    for (figure, whole) in gear_figures.figures.iter_mut().zip(s.figures) {
        figure.st(int(whole as i32));
    }
    car.engine_speed_limit.st(int(s.engine_top as i32));
    car.spec_scale_copy.st(numbers.spec_scale_1b8.ld());
    let shift_up = ld(s.shift_points[0]);
    gear_figures.shift_up_point.st(shift_up);
    gear_figures
        .shift_ratio_figure
        .st(shift_up * numbers.spec_scale_a4.ld());
    gear_figures
        .shift_down_point
        .st(ld(s.shift_points[1]) + numbers.tenths[0].ld());
    gear_figures
        .shift_down_clutch_point
        .st(ld(s.shift_points[2]) + numbers.tenths[0].ld());
    let over_top = int(s.over_top as i32) * numbers.rev_limit_scale.ld();
    gear_figures
        .drive_torque_figure
        .st(over_top / car.engine_speed_limit.ld());
    tables
        .rev_limit
        .st(car.engine_speed_limit.ld() * numbers.rev_top_scale.ld());
}

/// A whole-number ratio figure x 65536 over a thousand, to a whole number.
fn ratio_in_65536ths(numbers: &Numbers, figure: u32) -> u32 {
    to_int(int(figure as i32) * numbers.k65536.ld() / numbers.thousand.ld()) as u32
}

/// The three `spec_ints` from the spec's three whole-number figures.
fn scale_record_ratios(tables: &mut PhysicsTables, numbers: &Numbers, s: &CarSpec) {
    for (ratio, figure) in tables.spec_ints.iter_mut().zip(s.whole_figures) {
        *ratio = ratio_in_65536ths(numbers, figure);
    }
}

/// The three `spec_ints` from the default figures.
fn scale_default_ratios(tables: &mut PhysicsTables, numbers: &Numbers) {
    for (ratio, figure) in tables.spec_ints.iter_mut().zip(tables.spec_default_bc0) {
        *ratio = ratio_in_65536ths(numbers, figure);
    }
}

/// The two `spec_drive` figures: the spec's weights x `gravity`.
fn scale_record_grips(tables: &mut PhysicsTables, s: &CarSpec) {
    for (drive, weight) in tables.spec_drive.iter_mut().zip(s.weights) {
        drive.st(ld(weight) * tables.gravity.ld());
    }
}

/// `k` is the drive kind (0 .. 2): kind 2 reads past the two rev limits into `camera_drop` (a slip
/// kept as is). The idle engine speed is that limit; the stall speed a hundred above it.
fn set_rev_limits(tables: &mut PhysicsTables, numbers: &Numbers, k: usize) {
    let limit = [
        tables.rev_limits[0].to_bits(),
        tables.rev_limits[1].to_bits(),
        tables.camera_drop.to_bits(),
    ][k];
    let idle = ld(limit);
    tables.idle_engine_speed.st(idle);
    tables.stall_engine_speed.st(idle + numbers.hundred.ld());
}

#[cfg(test)]
mod tests;
