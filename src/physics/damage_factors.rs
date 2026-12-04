//! The damage model's figures for this step (`physics/damage_model.rs`).
//!
//! From the car block it works out, in the damage model: the ride-height, stiffness and brake
//! shares; per wheel the stiffness and ride height that follow the suspension damage (a wheel
//! at the top of the gauge is worn out); the engine's and the car's speed shares against their
//! limits;
//! the switches `wheels_down`, `brake_share` and `DamageModel.engine_over_limit` (the engine
//! past its limit); the copies of the gear, tyre kind and surface; the side hit
//! (`DamageModel.hit_side`, 1 .. 4) and its size; the four wheels' loads; and the hit time.

use crate::memory::plain_floats::FloatRow;
use crate::physics::car_store::Car;
use crate::physics::damage_model::{
    figure, figure_is_set, held_high, held_low, is_set, lerp_table, store, value, whole,
};
use crate::physics::flow::{
    abs_below_or_unordered, below_or_unordered, equal_or_unordered, hold_high_to, hold_low_to,
};
use crate::physics::store::DamageModel;
use core::cmp::Ordering;
use rc2k_core::physics::gearbox::GearChange;
use rc2k_core::words::optional_to_word;

/// The damage model's figures for this step.
pub fn steps(car: &mut Car, damage: &mut DamageModel) {
    scale_car_figures(car, damage);
    // Per wheel: the stiffness and ride height follow the suspension damage; at the top
    // of the gauge the wheel is worn out.
    for wheel in 0..4 {
        let suspension = car.suspension_damage[wheel];
        let stiffness = &mut car.wheel_stiffness[wheel];
        let lerp = lerp_table(suspension, &damage.lerp_tables[2], damage.gauge_low);
        damage.wheel_stiffness_lerp[wheel] = lerp;
        *stiffness = wheel_stiffness_from_share(damage, lerp);
        hold_low_to(&mut *stiffness, damage.gauge_low);
        hold_high_to(&mut *stiffness, damage.gauge_top);
        car.wheel_ride_height[wheel] = wheel_ride_height_from_share(damage);
        if equal_or_unordered(suspension, damage.gauge_top) {
            let worn_out = worn_out_wheel(damage);
            car.wheel_stiffness[wheel] = worn_out.stiffness;
            car.wheel_ride_height[wheel] = worn_out.ride_height;
        }
    }
    let mut engine_speed = means_and_engine_speed(car, damage);
    held_high(&mut engine_speed, car.engine_speed_limit);
    let mut forward_speed = engine_speed_share_step(car, damage, engine_speed);
    // The speed gaps are each held to `speed_range` before their share is taken.
    held_high(&mut forward_speed, damage.speed_range);
    let mut gap_to_drive_a = speed_share_step(car, damage, forward_speed);
    held_high(&mut gap_to_drive_a, damage.speed_range);
    let mut gap_to_drive_b = drive_a_slip_step(car, damage, gap_to_drive_a);
    held_high(&mut gap_to_drive_b, damage.speed_range);
    damage.drive_b_slip_share = speed_gap_share(damage, gap_to_drive_b);
    let mut drive_a_extrapolated_gap =
        extrapolated_gap(car, damage, &car.drive_speed_a, &car.drive_speed_a);
    held_high(&mut drive_a_extrapolated_gap, damage.speed_range);
    damage.drive_a_extrapolated_share = speed_gap_share(damage, drive_a_extrapolated_gap);
    let mut drive_b_extrapolated_gap =
        extrapolated_gap(car, damage, &car.drive_speed_b, &car.drive_speed_b);
    held_high(&mut drive_b_extrapolated_gap, damage.speed_range);
    finish_shares(damage, drive_b_extrapolated_gap);
    if !car.all_wheels_off {
        damage.wheels_down = 1.0;
    }
    damage.brake_share = 0.0;
    if !abs_below_or_unordered(car.local_velocity.bits_at(2), damage.grade_high)
        && (car.brake.wrapping_sub(0x10) as i32) >= 0
    {
        brake_share_step(car, damage);
    }
    // 1 when the engine's speed is above the limit times `DamageModel.engine_limit_factor`.
    damage.engine_over_limit = if engine_over_limit(car, damage) {
        1.0
    } else {
        0.0
    };
    damage.gear_changed = GearChange::word(car.gear_changed) as i32;
    damage.gear = car.gear;
    damage.tyre_kind = optional_to_word(car.tyre_kind);
    let surface = car.wheel_surface_a[4];
    damage.surface = surface;
    damage.on_surface_5 = 0.0;
    if surface == 5 {
        damage.on_surface_5 = 1.0;
    }
    damage.surface_blend = car.surface_blend;
    damage.hit_side = side_hit(car, damage);
    let mut dive = hit_size_and_dive(car, damage);
    held_low(&mut dive, damage.gauge_low);
    held_high(&mut dive, damage.dive_top);
    let dive_load = square_dive(damage, dive);
    // A wheel that has just touched down carries the dive's load.
    for wheel in 0..4 {
        damage.wheel_loads[wheel] = 0.0;
        // Word tests: a squeeze of -0.0 counts as touching.
        if !is_set(&car.wheel_squeeze_last[wheel]) && is_set(&car.wheel_squeeze[wheel]) {
            damage.wheel_loads[wheel] =
                (value(&car.wheel_squeeze[wheel]) * figure(dive_load)) as f32;
        }
    }
    blend_wheel_loads(damage);
    if figure_is_set(damage.hit_size) && car.hit_cooldown != 0 {
        damage.hit_size = 0.0;
        car.hit_cooldown = 0x64;
    }
}

/// Where the car was hit: 0 for no contact, else 1 .. 4 by the side of the contact point.
fn side_hit(car: &Car, damage: &DamageModel) -> u32 {
    if !is_set(&car.contact_depth) {
        return 0;
    }
    let mut hit = 1;
    if !below_or_unordered(car.contact_point.bits_at(0), damage.gauge_low) {
        hit += 1;
    }
    if below_or_unordered(car.contact_point.bits_at(2), damage.gauge_low) {
        hit += 2;
    }
    hit
}

// ---- the arithmetic ----

/// The ride height, stiffness and brake balance of the car, which it holds as whole numbers
/// over 256, as shares.
fn scale_car_figures(car: &Car, m: &mut DamageModel) {
    let scale = figure(m.fixed_point_scale);
    m.ride_height_share = (whole(&car.ride_height) / scale) as f32;
    m.stiffness_share = (whole(&car.suspension_stiffness) / scale) as f32;
    m.brake_balance_share = (whole(&car.brake_balance) / scale) as f32;
}

/// A wheel's stiffness: the stiffness share times the top of the gauge, less the lerp of its
/// suspension damage.
fn wheel_stiffness_from_share(m: &DamageModel, lerp: f32) -> f32 {
    (figure(m.stiffness_share) * figure(m.gauge_top) - figure(lerp)) as f32
}

/// A wheel's ride height: the ride height share times the top of the gauge.
fn wheel_ride_height_from_share(m: &DamageModel) -> f32 {
    (figure(m.ride_height_share) * figure(m.gauge_top)) as f32
}

/// The figures of a wheel that is worn out.
struct WornOutWheel {
    stiffness: f32,
    ride_height: f32,
}

/// A worn-out wheel: full stiffness, no ride height.
fn worn_out_wheel(m: &DamageModel) -> WornOutWheel {
    WornOutWheel {
        stiffness: figure(m.gauge_top) as f32,
        ride_height: figure(m.gauge_low) as f32,
    }
}

/// The means of the wheels' ride heights and stiffnesses and the drive kind; returns the
/// engine's speed made positive.
fn means_and_engine_speed(car: &mut Car, m: &mut DamageModel) -> f32 {
    let quarter = figure(m.quarter);
    let [h0, h1, h2, h3] = &car.wheel_ride_height;
    store(
        &mut car.ride_height_mean,
        (value(h0) + value(h1) + value(h2) + value(h3)) * quarter,
    );
    let [s0, s1, s2, s3] = &car.wheel_stiffness;
    store(
        &mut car.stiffness_mean,
        (value(s0) + value(s1) + value(s2) + value(s3)) * quarter,
    );
    // The car's whole number passes through the x87 as a float, which gives back the same bits.
    m.drive_kind = car.drive_kind;
    value(&car.engine_speed).abs() as f32
}

/// The engine's speed (`engine_speed`, held to its limit) over its limit as a share of the
/// gauge; returns the forward speed made positive.
fn engine_speed_share_step(car: &Car, m: &mut DamageModel, engine_speed: f32) -> f32 {
    m.engine_speed_share =
        (figure(engine_speed) / value(&car.engine_speed_limit) * figure(m.gauge_top)) as f32;
    f64::from(car.local_velocity.at(2)).abs() as f32
}

/// The forward speed (`forward_speed`, held to the speed range) over the speed range as a share
/// of the gauge, the surface wear factor copied; returns the gap between the forward speed and
/// the first drive speed.
fn speed_share_step(car: &Car, m: &mut DamageModel, forward_speed: f32) -> f32 {
    m.speed_share = (figure(forward_speed) / figure(m.speed_range) * figure(m.gauge_top)) as f32;
    m.point_surface_copy = value(&car.point_wear_factor[4]) as f32;
    (f64::from(car.local_velocity.at(2)) - value(&car.drive_speed_a)).abs() as f32
}

/// The first drive's slip share from `gap_to_drive_a`; returns the gap between the forward
/// speed and the second drive speed.
fn drive_a_slip_step(car: &Car, m: &mut DamageModel, gap_to_drive_a: f32) -> f32 {
    m.drive_a_slip_share = speed_gap_share(m, gap_to_drive_a);
    (f64::from(car.local_velocity.at(2)) - value(&car.drive_speed_b)).abs() as f32
}

/// A speed gap (held to the speed range) as a share of the speed range.
fn speed_gap_share(m: &DamageModel, gap: f32) -> f32 {
    (figure(gap) / figure(m.speed_range)) as f32
}

/// The next gap: the drive speed's distance from the forward speed, carried on by the
/// extrapolation figure.
fn extrapolated_gap(car: &Car, m: &DamageModel, drive_speed: &f32, carried: &f32) -> f32 {
    ((value(drive_speed) - f64::from(car.local_velocity.at(2))) * figure(m.figures[31])
        + value(carried))
    .abs() as f32
}

/// The last share (from `gap`), and no wheel down yet.
fn finish_shares(m: &mut DamageModel, gap: f32) {
    m.drive_b_extrapolated_share = speed_gap_share(m, gap);
    m.wheels_down = 0.0;
}

/// The brake pedal, a whole number over 256, as a share.
fn brake_share_step(car: &Car, m: &mut DamageModel) {
    m.brake_share = (whole(&car.brake) / figure(m.fixed_point_scale)) as f32;
}

/// Whether the engine's speed is above its limit times `engine_limit_factor` (also when
/// either is no number).
fn engine_over_limit(car: &Car, m: &DamageModel) -> bool {
    let limit = value(&car.engine_speed_limit) * figure(m.engine_limit_factor);
    !matches!(
        limit.partial_cmp(&value(&car.engine_speed)),
        Some(Ordering::Greater | Ordering::Equal)
    )
}

/// The size of the hit: the contact depth squared over the divisor over the speed range;
/// returns the vertical speed's fall less the dive rate.
fn hit_size_and_dive(car: &Car, m: &mut DamageModel) -> f32 {
    let depth = value(&car.contact_depth);
    m.hit_size = (depth * depth / figure(m.hit_divisor) / figure(m.speed_range)) as f32;
    (-f64::from(car.local_velocity.at(1)) - figure(m.gauge_rates[21])) as f32
}

/// The dive (held to 0 ..= `dive_top`) squared times its rate: the load of a wheel that just
/// touched down.
fn square_dive(m: &DamageModel, dive: f32) -> f32 {
    let dive = figure(dive);
    (dive * dive * figure(m.gauge_rates[20])) as f32
}

/// The wheels' loads: their mean, and each load halved with half the mean added.
fn blend_wheel_loads(m: &mut DamageModel) {
    // No wheel just landed (the usual step): the four loads are +0.0, so the sum, the mean
    // (`quarter` 0.25) and the half-mean (`half` 0.5, both constants of the model) are +0.0 in
    // every rounding mode, and each load is +0.0 x 0.5 + +0.0 = +0.0: set the results at once.
    if m.wheel_loads.iter().all(|&load| !figure_is_set(load)) {
        m.wheel_load_mean = 0.0;
        return;
    }
    let [l0, l1, l2, l3] = m.wheel_loads;
    m.wheel_load_mean =
        ((figure(l0) + figure(l1) + figure(l2) + figure(l3)) * figure(m.quarter)) as f32;
    let half_mean = (figure(m.wheel_load_mean) * figure(m.half)) as f32;
    for load in &mut m.wheel_loads {
        *load = (figure(*load) * figure(m.half) + figure(half_mean)) as f32;
    }
}

/// `blend_wheel_loads`, with the half-mean it works through left in the model's `scratch` (the
/// place the original held it, which the proofs compare); at rest it is 0.
#[cfg(test)]
fn blend_wheel_loads_noting_half_mean(m: &mut DamageModel) {
    let at_rest = m.wheel_loads.iter().all(|&load| !figure_is_set(load));
    blend_wheel_loads(m);
    m.scratch = if at_rest {
        0.0
    } else {
        (figure(m.wheel_load_mean) * figure(m.half)) as f32
    };
}

#[cfg(test)]
mod reference_vectors_tests;

#[cfg(test)]
mod plain_matches_x87_tests;
