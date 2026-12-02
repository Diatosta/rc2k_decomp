//! Mud thrown up by the car's speed: adds to the per-texture mud amounts (`mud_thrown_in`,
//! `mud_splashes_in`) that `race::update_mud_texture` reads and empties.
//!
//! Only cars whose kind is a car of the tables and flagged in `kind_gets_mud` take part. With no wheel off
//! the ground, the drive speed (clamped at 0) times the scale pair is added to the four thrown
//! amounts; the drive speed less the car speed (clamped at 0) times the second pair is added to
//! the four splash amounts.

use crate::math::x87;
use crate::memory::session::PlainFloat;
use crate::physics::car_store::Car;
use crate::physics::flow::ZERO_BITS as ZERO;
use crate::race::kind_store::KindTables;
use crate::race::vars_store::RaceVars;
use std::cmp::Ordering;

/// Whether `s` is below zero or unordered.
fn below(s: u32, zero: u32) -> bool {
    !matches!(
        f32::from_bits(s).partial_cmp(&f32::from_bits(zero)),
        Some(Ordering::Greater | Ordering::Equal)
    )
}

/// One half: `speed` (None with the switch set) held, scaled, added to the four at `to`.
fn add_mud(speed: Option<u32>, f1: &PlainFloat, f2: &PlainFloat, to: &[PlainFloat; 4]) {
    let mut held = 0;
    if let Some(s) = speed {
        held = s;
        if below(held, ZERO) {
            held = x87::loaded(ZERO).to_bits();
        }
    }
    let scaled = x87::mul2(held, f1, f2).to_bits();
    for cell in to {
        cell.set(x87::add(cell, scaled));
    }
}

/// The exact version, for `physics::car_physics_step`.
pub fn accumulate_mud(car: &Car, vars: &RaceVars, kinds: &KindTables) {
    let kind = car.car_kind.get();
    if kind as usize >= rc2k_core::race::car_def::MAX_CARS
        || kinds.kind_gets_mud[kind as usize] == 0
    {
        return;
    }
    let still = car.all_wheels_off.get() != 0;
    let drive = || x87::loaded(&car.drive_speed_a).to_bits();
    let v = &vars;
    add_mud(
        (!still).then(drive),
        &v.mud_scale_a[0],
        &v.mud_scale_b[0],
        &v.mud_thrown_in,
    );
    let slip = || x87::sub(&car.drive_speed_a, car.local_velocity.bits_at(2)).to_bits();
    add_mud(
        (!still).then(slip),
        &v.mud_scale_a[1],
        &v.mud_scale_b[1],
        &v.mud_splashes_in,
    );
}
