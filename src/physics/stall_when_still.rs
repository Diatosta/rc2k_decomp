//! The length of the motion kept by `physics::keep_motion` (`physics::vector_length`, rounded); when
//! not 0, `stall_figure` = the motion dot it (`physics::dot_product`) over the
//! length twice. Then, unless the length's size is below `stall_speed`, with `stall_figure` below
//! `stall_share` and `no_auto_neutral` 0: gear 0 and both drive speeds 0. Probably the engine
//! stalling when the car is stopped or turned back on itself: the motion's dot product against its
//! own length.

use crate::math::matrix3::rounded_value;
use crate::math::x87::{abs_compare, compare_full, ext_div2, status_below, status_equal};
use crate::physics::car_store::Car;
use crate::physics::dot_product::dot_product;
use crate::physics::figures::{STALL_SHARE, STALL_SPEED};
use crate::physics::flow::ZERO_BITS as ZERO;
use crate::physics::tables_store::PhysicsTables;
use crate::physics::vector_length::vector_length;

pub(super) fn stall_when_still(car: &mut Car, tables: &mut PhysicsTables) {
    let kept = tables.kept_motion;
    let length = rounded_value(vector_length(&kept));
    if !status_equal(compare_full(length, ZERO)) {
        tables.stall_figure = ext_div2(dot_product(&car.local_velocity, &kept), length, length);
    }
    if status_below(abs_compare(length, STALL_SPEED)) {
        return;
    }
    if !status_below(compare_full(tables.stall_figure, STALL_SHARE)) {
        return;
    }
    if tables.no_auto_neutral != 0 {
        return;
    }
    car.gear = 0;
    car.drive_speed_a = 0.0;
    car.drive_speed_b = 0.0;
}
