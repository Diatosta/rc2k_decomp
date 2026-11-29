//! Applies one force record (its first three floats) to a car block. The force is scaled by the
//! physics step, turned into the world by the crash matrix and added to the car's motion; the
//! motion is then turned by the car's inverse matrix into the car-frame speed.

use crate::math::matrix3::{extended, rounded_value};
use crate::math::x87;
use crate::memory::plain_floats::FloatRow;
use crate::memory::plain_floats::FloatRowMut;
use crate::physics::car_store::Car;
use crate::physics::scale_vector::scale_vector;
use crate::physics::tables_store::ForceRecord;
use crate::physics::turn_by_car_matrix::turn_by_car_matrix;
use crate::race::numbers_store::Numbers;
use crate::scene::rotate_point::rotate_point;

/// The exact version, for `physics::apply_forces`: `rec` on the car block `car`.
pub fn apply_force(car: &mut Car, numbers: &Numbers, rec: &ForceRecord) {
    // The push in the car's frame, worked out on the spot (the fourth dword stays 0).
    let mut work = [rec.force[0], rec.force[1], rec.force[2]];
    let dt = extended(numbers.step_time.get());
    scale_vector(&mut work, dt);
    // The work car's crash matrix, whichever block it is.
    turn_by_car_matrix(car, &mut work);
    for (k, w) in work.into_iter().enumerate() {
        car.velocity.set_at(k, x87::add(w, car.velocity.bits_at(k)));
    }
    let p = car.velocity.map(extended);
    let out = rotate_point(&car.car_inverse_matrix, p);
    for (k, e) in out.into_iter().enumerate() {
        car.local_velocity.set_at(k, rounded_value(e));
    }
}
