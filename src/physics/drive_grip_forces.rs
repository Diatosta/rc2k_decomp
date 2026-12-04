//! The driven wheels' grip forces for the step. In order: `lever_share` = 1 - `wall_hit_timer`
//! / 50, held to 0 ..= 1; `grip_forces[0]` = the steer's sine (`steer_angle` >> 20 into
//! the sine table) x speed / `spec_grip` (applied twice); when moving: the slip limit `grip_limit`
//! (a grip figure x `gravity` x a drive-kind factor x `grip_scale` / speed, absolute value),
//! `grip_forces[0]` held to its limit, 0 below `grip_slow_speed` with the drive speed not; with
//! bit 12 of `input_keys` the `steering` scaled by `grip_forces[0]`'s share of what it was (held
//! 0 ..= 1), or 0; `grip_forces[0]` x `grip_rear_drive` / the next table figure with
//! `parts_state` 1; the drive-kind 0 lean force `grip_forces[3]`; the engine braking
//! `grip_forces[1]` (by drive kind, the counts at `brake`, `throttle` and `handbrake`, scaled,
//! x `side_grip_share` against `grip_forces[0]`'s sign, x `grip_front_drive` / the next with
//! `parts_state` -1); the drive-kind 1 yaw force `grip_forces[2]` (speed's share of
//! `grip_slip_limit`, `drive_slip_speed` held to +-`grip_force_limit`); `grip_force_sum` the sum
//! of the four; force records 19 and 20 are 0, or with the wheels on the ground the yaw twist is
//! eased toward `grip_force_sum` by `grip_ease_step` (`grip_change`) and split over the rear
//! wheels' places (`probe_point_z`).
//!
//! The flow, the compares and the integer steps are Rust; each straight x87 run is plain Rust
//! over `X` in the named helpers below.

use crate::math::cell_x87::CellX87;
use crate::math::cell_x87::PlainX87;
use crate::math::engine_tables::EngineTablesRef;
use crate::math::x87;
use crate::math::x87::mul_status;
use crate::math::x87_float::int;
use crate::math::x87_float::ld;
use crate::math::x87_float::to_int;
use crate::math::x87_float::{X, stf};
use crate::memory::plain_floats::FloatRow;
use crate::physics::car_store::Car;
use crate::physics::figures::{
    GRIP_EASE_STEP, GRIP_FACTOR, GRIP_FRONT_DRIVE, GRIP_REAR_DRIVE, GRIP_SLOW_SPEED,
    SIDE_GRIP_SHARE,
};
use crate::physics::flow::{
    ZERO_BITS as ZERO, abs_below_or_unordered, c3, ease_zero, hold_high, hold_high_plain,
    hold_low_plain, negate, negated,
};
use crate::physics::tables_store::PhysicsTables;
use crate::race::numbers_store::Numbers;
use rc2k_core::physics::parts::PartsLeft;

/// The wall-hit timer's span the lever share is measured against.
const WALL_HIT_SPAN: i32 = 50;

/// The steer angle's table index (the angle >> 20).
fn steer_index(car: &Car) -> u32 {
    car.steer_angle >> 20
}

/// `a b` is below `c`, or one of them is not a number (the compare's C0).
fn product_below(a: u32, b: u32, c: u32) -> bool {
    x87::status_below(mul_status(a, b, c))
}

pub fn drive_grip_forces(
    car: &mut Car,
    tables: &mut PhysicsTables,
    numbers: &Numbers,
    grip_change: &crate::memory::session::PlainFloat,
    engine_tables: EngineTablesRef,
) {
    let kind = car.drive_kind;
    // The share of `wall_hit_timer` out of 50, from 1, held 0 ..= 1.
    lever_share_from_timer(car, tables, numbers, WALL_HIT_SPAN);
    hold_low_plain(&mut tables.lever_share, f32::from_bits(ZERO));
    hold_high_plain(&mut tables.lever_share, numbers.one.get());
    car.grip_forces[0] = 0.0;
    if !car.front_wheels_off {
        steer_sine_force(car, tables, engine_tables, steer_index(car) as usize);
    }
    // The force is taken a second time over.
    steer_sine_force(car, tables, engine_tables, steer_index(car) as usize);
    if !c3(car.local_velocity.bits_at(2), ZERO) {
        // The slip limit, by the drive kind's factor.
        let factor = if kind == 1 {
            GRIP_FACTOR[1]
        } else {
            GRIP_FACTOR[0]
        };
        grip_limit_for(car, tables, factor);
        let steer_force_before_limit = car.grip_forces[0];
        // The first grip force held to +-the limit (the value negated in place between).
        hold_high(&mut car.grip_forces[0], &tables.grip_limit);
        negate(&mut car.grip_forces[0]);
        hold_high(&mut car.grip_forces[0], &tables.grip_limit);
        negate(&mut car.grip_forces[0]);
        let slow = |v: &f32| abs_below_or_unordered(v, GRIP_SLOW_SPEED);
        if !abs_below_or_unordered(car.local_velocity.bits_at(2), GRIP_SLOW_SPEED)
            && slow(&car.drive_speed_a)
        {
            car.grip_forces[0] = 0.0;
        }
        if car.input_keys & 0x1000 != 0 {
            if steer_force_before_limit.to_bits() == 0 {
                car.steering = 0;
            } else {
                let mut kept_share = divide(car.grip_forces[0], steer_force_before_limit);
                hold_high_plain(&mut kept_share, numbers.one.get());
                hold_low_plain(&mut kept_share, f32::from_bits(ZERO));
                scale_steering(car, kept_share);
            }
        }
    }
    if car.parts_state == PartsLeft::FirstSetShort {
        let k = if kind == 1 {
            GRIP_REAR_DRIVE[0]
        } else {
            GRIP_REAR_DRIVE[1]
        };
        car.grip_forces[0] = x87::mul(car.grip_forces[0], k);
    }
    car.grip_forces[3] = 0.0;
    if kind == 0 {
        let mut speed_over_ground = ground_speed(car);
        hold_high_plain(&mut speed_over_ground, numbers.grip_ramp.get());
        lean_force(
            car,
            numbers,
            engine_tables,
            steer_index(car) as usize,
            speed_over_ground,
        );
    }
    // The engine braking.
    let braking_word = if kind != 0 {
        let braking_count = braking_count_geared(car, tables, numbers);
        ((car.brake.wrapping_sub(car.throttle) as i32 >> 1) as u32)
            .wrapping_add(0x80)
            .wrapping_add(braking_count)
            .wrapping_add(car.handbrake)
    } else {
        let braking_count = braking_count_neutral(car, tables);
        0x100u32
            .wrapping_sub(car.throttle)
            .wrapping_add(braking_count)
            .wrapping_add(car.handbrake)
    };
    tables.grip_drive_word = braking_word as i32;
    engine_braking_force(car, tables, numbers);
    if product_below(
        car.grip_forces[1].to_bits(),
        car.grip_forces[0].to_bits(),
        ZERO,
    ) {
        car.grip_forces[1] = x87::mul(car.grip_forces[1], SIDE_GRIP_SHARE);
    }
    if car.parts_state == PartsLeft::SecondSetShort {
        let k = if kind == 1 {
            GRIP_FRONT_DRIVE[0]
        } else {
            GRIP_FRONT_DRIVE[1]
        };
        car.grip_forces[1] = x87::mul(car.grip_forces[1], k);
    }
    car.grip_forces[2] = 0.0;
    if kind == 1 {
        let mut speed_along = abs_speed(car);
        hold_high_plain(&mut speed_along, numbers.grip_slip_limit.get());
        let slip_limit_share = yaw_share_from_limit(numbers, speed_along);
        let mut slip_speed = x87::loaded(car.drive_slip_speed);
        // Held to ±`grip_force_limit`.
        hold_high_plain(&mut slip_speed, numbers.grip_force_limit.get());
        hold_low_plain(&mut slip_speed, negated(numbers.grip_force_limit.get()));
        let slip_share = divide(slip_speed, numbers.grip_force_limit.get());
        yaw_force(
            car,
            tables,
            numbers,
            engine_tables,
            steer_index(car) as usize,
            slip_limit_share,
            slip_share,
        );
    }
    // The sum, and the yaw twist on the rear wheels.
    sum_grip_forces(car);
    tables.forces[19].force[0] = 0.0;
    tables.forces[20].force[0] = 0.0;
    if car.all_wheels_off {
        return;
    }
    car.eased_yaw_spin = x87::loaded(car.spin.bits_at(1));
    let old = car.eased_yaw_spin.to_bits();
    grip_change.set(x87::sub(old, car.grip_force_sum));
    ease_zero(grip_change, GRIP_EASE_STEP);
    ease_yaw_twist(car, tables, numbers, grip_change, old);
}

// ---- the x87 arithmetic ----

/// The steer's sine at table index `e`.
fn sine_at(engine_tables: EngineTablesRef, e: usize) -> X {
    ld(crate::math::engine_tables::sine(engine_tables, e))
}

/// The steering force `grip_forces[0]`: the steer's sine x the speed along the car, over `spec_grip`.
fn steer_sine_force(
    car: &mut Car,
    tables: &mut PhysicsTables,
    engine_tables: EngineTablesRef,
    e: usize,
) {
    let force = sine_at(engine_tables, e) * car.local_velocity.ld(2) / tables.spec_grip.ld();
    car.grip_forces[0].st(force);
}

/// `lever_share` = 1 less the wall-hit timer over `span`, negated.
fn lever_share_from_timer(car: &Car, tables: &mut PhysicsTables, numbers: &Numbers, span: i32) {
    let timer_share = int(car.wall_hit_timer as i32) / int(span);
    tables.lever_share.st(-(timer_share - numbers.one.ld()));
}

/// The slip limit `grip_limit`: the centre wheel's grip x `gravity` x `f` x `grip_scale`, over the
/// speed along the car, as a size.
fn grip_limit_for(car: &Car, tables: &mut PhysicsTables, f: f32) {
    let limit = tables.wheel_grips[4].ld() * tables.gravity.ld() * ld(f) * tables.grip_scale.ld()
        / car.local_velocity.ld(2);
    tables.grip_limit.st(limit.abs());
}

/// `numerator` over `denominator`, as a float.
fn divide(numerator: f32, denominator: f32) -> f32 {
    stf(ld(numerator) / ld(denominator))
}

/// The steering scaled by `share`, to a whole number.
fn scale_steering(car: &mut Car, share: f32) {
    let scaled = ld(share) * int(car.steering as i32);
    car.steering = to_int(scaled) as u32;
}

/// The car's speed over the ground: the length of the sideways and the forward speed.
fn ground_speed(car: &Car) -> f32 {
    stf(car
        .local_velocity
        .ld(0)
        .root_of_squares(car.local_velocity.ld(2)))
}

/// The lean force `grip_forces[3]`: how far `ground_speed` is below `grip_ramp` (as a share of it) x the
/// steer's sine x `handbrake` / 256 x the front drive speed x `grip_ramp_share` x `throttle` / 256.
fn lean_force(
    car: &mut Car,
    numbers: &Numbers,
    engine_tables: EngineTablesRef,
    e: usize,
    ground_speed: f32,
) {
    let ramp = numbers.grip_ramp.ld();
    let below_ramp = (ramp - ld(ground_speed)) / numbers.grip_ramp.ld();
    let handbrake_lean =
        below_ramp * sine_at(engine_tables, e) * int(car.handbrake as i32) / numbers.k256.ld();
    let force = handbrake_lean
        * car.drive_speed_a.ld()
        * numbers.grip_ramp_share.ld()
        * int(car.throttle as i32)
        / numbers.k256.ld();
    car.grip_forces[3].st(force);
}

/// The braking count in gear: the rear handling x `brake` x `one_and_a_half`, to a whole number.
fn braking_count_geared(car: &Car, tables: &mut PhysicsTables, numbers: &Numbers) -> u32 {
    let count = tables.handling[1].ld() * int(car.brake as i32) * numbers.one_and_a_half.ld();
    to_int(count) as u32
}

/// The braking count in neutral: twice the rear handling x `brake`, to a whole number.
fn braking_count_neutral(car: &Car, tables: &mut PhysicsTables) -> u32 {
    let braking = tables.handling[1].ld() * int(car.brake as i32);
    to_int(braking + braking) as u32
}

/// The engine braking force `grip_forces[1]`: minus the drive word over 256 x the held side
/// speed, x `side_force_scale` x `side_grip_scale`.
fn engine_braking_force(car: &mut Car, tables: &mut PhysicsTables, numbers: &Numbers) {
    let drive_share = int(tables.grip_drive_word) / numbers.k256.ld();
    let force = -(drive_share * car.side_speed_held.ld())
        * numbers.side_force_scale.ld()
        * tables.side_grip_scale.ld();
    car.grip_forces[1].st(force);
}

/// The size of the speed along the car, as a float.
fn abs_speed(car: &Car) -> f32 {
    stf(car.local_velocity.ld(2).abs())
}

/// The share of `grip_slip_limit` that `speed_along` leaves: (limit less it) over limit, as a float.
fn yaw_share_from_limit(numbers: &Numbers, speed_along: f32) -> f32 {
    stf((numbers.grip_slip_limit.ld() - ld(speed_along)) / numbers.grip_slip_limit.ld())
}

/// The yaw force `grip_forces[2]`: the steer's sine over `spec_grip` x `throttle` / 256 x
/// `slip_share` x `slip_limit_share` x `grip_slide_scale`.
fn yaw_force(
    car: &mut Car,
    tables: &mut PhysicsTables,
    numbers: &Numbers,
    engine_tables: EngineTablesRef,
    e: usize,
    slip_limit_share: f32,
    slip_share: f32,
) {
    let force = sine_at(engine_tables, e) / tables.spec_grip.ld() * int(car.throttle as i32)
        / numbers.k256.ld()
        * ld(slip_share)
        * ld(slip_limit_share)
        * numbers.grip_slide_scale.ld();
    car.grip_forces[2].st(force);
}

/// `grip_force_sum`: the four grip forces added in order.
fn sum_grip_forces(car: &mut Car) {
    let sum = car.grip_forces[0].ld()
        + car.grip_forces[1].ld()
        + car.grip_forces[2].ld()
        + car.grip_forces[3].ld();
    car.grip_force_sum.st(sum);
}

/// The yaw twist eased toward `grip_force_sum` (`eased_yaw_spin` = `grip_change` + the sum); its
/// gap to `o` (negated) over `step_time`, halved and over the inertia, as the
/// sideways force of record 19 and (negated) of 20, which get the points 1 and -1 along the
/// car; both are then spread over the rear wheels' places (`probe_point_z` 0 and 3).
fn ease_yaw_twist(
    car: &mut Car,
    tables: &mut PhysicsTables,
    numbers: &Numbers,
    grip_change: &crate::memory::session::PlainFloat,
    o: u32,
) {
    let eased = grip_change.ld() + car.grip_force_sum.ld();
    car.eased_yaw_spin.st(eased);
    let gap = stf(-(ld(o) - car.eased_yaw_spin.ld()));
    let twist = ld(gap) / numbers.step_time.ld() * numbers.half.ld() / numbers.inertia[1].ld();
    tables.forces[19].force[0].st(twist);
    tables.forces[20].force[0].st(-twist);
    let point = X(1.0);
    tables.forces[19].point[2].st(point);
    tables.forces[20].point[2].st(-point);
    let front_force = tables.forces[19].force[0].ld() / car.probe_point_z[0].ld();
    tables.forces[19].force[0].st(front_force);
    let front_point = tables.forces[19].point[2].ld() * car.probe_point_z[0].ld();
    tables.forces[19].point[2].st(front_point);
    let rear_force = -(tables.forces[20].force[0].ld() / car.probe_point_z[3].ld());
    tables.forces[20].force[0].st(rear_force);
    let rear_point = -(tables.forces[20].point[2].ld() * car.probe_point_z[3].ld());
    tables.forces[20].point[2].st(rear_point);
}

#[cfg(test)]
mod tests;
