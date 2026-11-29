//! `low_speed_share` = 1.0; when |car speed| is below `low_speed_limit` (20; an unordered
//! compare counts as below), `low_speed_share` = (|speed| / `low_speed_limit` +
//! `low_speed_add`) x `low_speed_scale` and the two `drive_forces` are multiplied by it.

use crate::math::cell_x87::PlainX87;
use crate::math::x87;
use crate::math::x87::abs_compare;
use crate::memory::plain_floats::FloatRow;
use crate::physics::car_store::Car;
use crate::physics::figures::{LOW_SPEED_ADD, LOW_SPEED_LIMIT, LOW_SPEED_SCALE};
use crate::physics::tables_store::PhysicsTables;
use crate::physics::wheel_work::WheelWork;
use std::cell::RefCell;

/// The factor, the speed and the two forces; the exact version, for
/// `physics::drive_wheels_step`.
pub(super) fn ease_low_speed_forces(
    car: &Car,
    tables: &mut PhysicsTables,
    work: &RefCell<WheelWork>,
) {
    let speed = car.local_velocity.bits_at(2);
    tables.low_speed_share = 1.0;
    let limit = LOW_SPEED_LIMIT;
    if !x87::status_below(abs_compare(speed, limit)) {
        return;
    }
    // The product is rounded to a float where it is stored.
    tables
        .low_speed_share
        .st((crate::math::x87_float::ld(speed).abs()
            / crate::math::x87_float::ld(LOW_SPEED_LIMIT)
            + crate::math::x87_float::ld(LOW_SPEED_ADD))
            * crate::math::x87_float::ld(LOW_SPEED_SCALE));
    let factor = tables.low_speed_share;
    for f in &mut work.borrow_mut().drive_forces {
        *f = x87::mul(*f, factor).to_bits();
    }
}
